//! Interchange formats documented by RimCrow. Parsing never changes a session.
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use flate2::{
    Compression,
    read::{ZlibDecoder, ZlibEncoder},
};
use serde_json::{Value, json};
use std::io::Read;
const LIMIT: u64 = 8 * 1024 * 1024;
#[derive(Clone, Copy, Debug)]
pub enum Format {
    Code,
    ModList,
    Config,
    Rml,
    Text,
    Markdown,
    Workshop,
}
#[derive(Clone, Debug)]
pub enum Input {
    Text(String),
    File(PathBuf),
}
fn read_limited(r: impl Read) -> Result<String> {
    let mut buf = String::new();
    r.take(LIMIT + 1).read_to_string(&mut buf)?;
    ensure!(buf.len() <= LIMIT as usize, "加载清单超过 8 MiB");
    Ok(buf)
}
fn steam(value: &str) -> String {
    value
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|v| *v > 0)
        .map(|v| v.to_string())
        .unwrap_or_default()
}
fn append(p: &mut Profile, id: &str, name: &str, workshop: &str) -> Result<()> {
    ensure!(p.active.len() < 20000 && id.len() < 512, "清单或包名过长");
    p.active
        .push(PackageId::try_from(id.to_owned()).map_err(anyhow::Error::msg)?);
    p.names.push(name.trim().to_owned());
    p.steam_ids.push(steam(workshop));
    Ok(())
}
fn json_list(value: Value, share: bool) -> Result<Profile> {
    let mut p = Profile::default();
    let rows = if share {
        ensure!(value[0] == 1, "不支持的 RimCrow 分享码版本");
        p.version = value[2].as_str().unwrap_or_default().into();
        value[3].as_array()
    } else {
        p.version = value["version"].as_str().unwrap_or_default().into();
        value.as_array().or_else(|| {
            [
                "active",
                "mods",
                "active_mods",
                "activeMods",
                "mod_list",
                "modList",
                "modlist",
                "package_ids",
            ]
            .iter()
            .find_map(|k| value[*k].as_array())
        })
    }
    .context("未识别清单 JSON")?;
    for (i, v) in rows.iter().enumerate() {
        let first = |keys: &[&str]| keys.iter().find_map(|k| v.get(*k));
        let (id, ws, name) = if v.is_string() {
            (v, &value["steam_ids"][i], &value["names"][i])
        } else if share && v.is_array() {
            (&v[0], &v[1], &v[2])
        } else {
            (
                first(&["packageId", "package_id", "id"]).context("缺少包名")?,
                first(&["workshopId", "workshop_id", "steamId"]).unwrap_or(&Value::Null),
                first(&["name", "displayName"]).unwrap_or(&Value::Null),
            )
        };
        let ws = ws
            .as_str()
            .map(String::from)
            .or_else(|| ws.as_u64().map(|n| n.to_string()))
            .unwrap_or_default();
        append(
            &mut p,
            id.as_str().context("无效的包名")?,
            name.as_str().unwrap_or_default(),
            &ws,
        )?;
    }
    Ok(p)
}
fn decode(s: &str) -> Result<Profile> {
    let raw: String = s.split_whitespace().collect();
    let raw = raw
        .strip_prefix("share://")
        .map(|v| v.replacen('/', "-", 1))
        .unwrap_or(raw);
    let (sum, data) = raw
        .strip_prefix("RC-")
        .or_else(|| raw.strip_prefix("RMM1-"))
        .and_then(|v| v.split_once('-'))
        .context("无效的 RimCrow 分享码")?;
    let bytes = URL_SAFE_NO_PAD.decode(data.trim_end_matches('='))?;
    ensure!(
        sum.eq_ignore_ascii_case(&format!("{:08X}", crc32fast::hash(&bytes))),
        "分享码校验失败，请重新复制"
    );
    json_list(
        serde_json::from_str(&read_limited(ZlibDecoder::new(bytes.as_slice()))?)?,
        true,
    )
}
fn xml(s: &str) -> Result<Profile> {
    let doc = roxmltree::Document::parse(s)?;
    let list = |keys: &[&str]| {
        doc.descendants()
            .find(|n| keys.iter().any(|k| n.has_tag_name(*k)))
            .into_iter()
            .flat_map(|n| n.children())
            .filter(|n| n.has_tag_name("li"))
            .map(|n| n.text().unwrap_or_default())
            .collect::<Vec<_>>()
    };
    let mut p = Profile {
        version: doc
            .descendants()
            .find(|n| n.has_tag_name("version") || n.has_tag_name("gameVersion"))
            .and_then(|n| n.text())
            .unwrap_or_default()
            .to_owned(),
        ..Default::default()
    };
    let ids = list(&["activeMods", "modIds", "ids"]);
    let names = list(&["modNames", "names"]);
    let steam = list(&["modSteamWorkshopIds", "modSteamIds"]);
    for (i, id) in ids.iter().enumerate() {
        append(
            &mut p,
            id,
            names.get(i).unwrap_or(&""),
            steam.get(i).unwrap_or(&""),
        )?;
    }
    if p.active.is_empty() {
        for n in doc
            .descendants()
            .filter(|n| n.tag_name().name().eq_ignore_ascii_case("mod") || n.has_tag_name("li"))
        {
            let get = |keys: &[&str]| {
                keys.iter()
                    .find_map(|k| {
                        n.attribute(*k).or_else(|| {
                            n.children()
                                .find(|c| c.tag_name().name().eq_ignore_ascii_case(k))
                                .and_then(|c| c.text())
                        })
                    })
                    .unwrap_or_default()
            };
            let id = get(&["packageId", "id"]);
            if !id.is_empty() {
                append(
                    &mut p,
                    id,
                    get(&["name"]),
                    get(&["workshopId", "steamId", "publishedFileId"]),
                )?;
            }
        }
    }
    Ok(p)
}
impl Session {
    pub fn load_list(&self, source: Input) -> Result<Profile> {
        let raw = match source {
            Input::File(path)
                if path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("rws")) =>
            {
                return extract(&path);
            }
            Input::File(path) => read_limited(fs::File::open(path)?)?,
            Input::Text(text) => text,
        };
        ensure!(raw.len() <= LIMIT as usize, "加载清单超过 8 MiB");
        let s = raw.trim_start_matches('\u{feff}').trim();
        let p = if s.starts_with(['{', '[']) {
            json_list(serde_json::from_str(s)?, false)?
        } else if s.starts_with('<') {
            xml(s)?
        } else if ["RC-", "RMM1-", "share://"]
            .iter()
            .any(|k| s.starts_with(k))
        {
            decode(s)?
        } else {
            let mut p = Profile::default();
            for line in s.lines().map(str::trim).filter(|v| !v.starts_with('#')) {
                for tok in line
                    .split(|c: char| c.is_whitespace() || c == ',' || c == '，')
                    .filter(|v| !v.is_empty())
                {
                    let tok = tok
                        .split_once("?id=")
                        .map(|(_, v)| v.split('&').next().unwrap_or_default())
                        .unwrap_or(tok);
                    if let Ok(id) = tok.parse::<u64>() {
                        let m = self
                            .mods
                            .iter()
                            .find(|m| m.workshop_id() == Some(id))
                            .with_context(|| format!("工坊 {id} 未安装，先到工坊页补齐"))?;
                        append(&mut p, m.id.as_str(), m.display_name(), tok)?;
                    } else {
                        ensure!(
                            tok.contains('.') && !tok.contains('/'),
                            "无法识别包名 · {tok}"
                        );
                        append(&mut p, tok, "", "")?;
                    }
                }
            }
            p
        };
        let mut clean = Profile {
            version: p.version,
            ..Default::default()
        };
        let mut seen = HashSet::new();
        for (i, id) in p.active.iter().enumerate() {
            if seen.insert(id) {
                append(
                    &mut clean,
                    id.as_str(),
                    p.names.get(i).map_or("", String::as_str),
                    p.steam_ids.get(i).map_or("", String::as_str),
                )?;
            }
        }
        ensure!(!clean.active.is_empty(), "清单中没有可用模组");
        Ok(clean)
    }
    pub fn render_list(&self, format: Format, title: &str) -> Result<String> {
        ensure!(!self.active.is_empty(), "启用清单为空");
        let catalog: HashMap<_, _> = self.mods.iter().map(|m| (&m.id, m)).collect();
        let mut names = vec![];
        let mut ids = vec![];
        let mut workshops = vec![];
        let mut lines = vec![];
        let mut entries = vec![];
        for id in &self.active {
            let m = catalog.get(id);
            let name = m.map_or(id.as_str(), |m| m.display_name());
            let ws = m
                .and_then(|m| m.workshop_id())
                .map(|n| n.to_string())
                .unwrap_or_default();
            entries.push(json!([id, ws, name]));
            ids.push(id.as_str());
            names.push(name);
            let safe = name.replace(['\n', '\r', '[', ']', '<', '>'], " ");
            lines.push(if ws.is_empty(){format!("1. {safe} · `{id}`")}else{format!("1. [{safe}](https://steamcommunity.com/sharedfiles/filedetails/?id={ws}) · `{id}`")});
            workshops.push(ws);
        }
        let esc = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        };
        let list = |values: &[&str]| {
            values
                .iter()
                .map(|v| format!("<li>{}</li>", esc(v)))
                .collect::<String>()
        };
        let v = esc(&self.version);
        let title = if title.trim().is_empty() {
            "RimCong"
        } else {
            title.trim()
        };
        Ok(match format {
            Format::Code => {
                let raw = serde_json::to_vec(&json!([1, title, self.version, entries]))?;
                ensure!(raw.len() <= LIMIT as usize, "分享码过长");
                let mut bytes = vec![];
                ZlibEncoder::new(raw.as_slice(), Compression::best()).read_to_end(&mut bytes)?;
                format!(
                    "RC-{:08X}-{}",
                    crc32fast::hash(&bytes),
                    URL_SAFE_NO_PAD.encode(bytes)
                )
            }
            Format::Text => ids.join("\n"),
            Format::Markdown => format!("# {title} · RimWorld {v}\n\n{}\n", lines.join("\n")),
            Format::Workshop => {
                workshops.retain(|w| !w.is_empty());
                ensure!(!workshops.is_empty(), "没有可导出的工坊 ID");
                workshops.join("\n")
            }
            Format::Config => format!(
                "<ModsConfigData><version>{v}</version><activeMods>{}</activeMods></ModsConfigData>",
                list(&ids)
            ),
            Format::ModList | Format::Rml => {
                let ids = list(&ids);
                let names = list(&names);
                let ws = list(&workshops.iter().map(String::as_str).collect::<Vec<_>>());
                if matches!(format, Format::ModList) {
                    format!(
                        "<ModList><Name>{}</Name><modIds>{ids}</modIds><modNames>{names}</modNames><modSteamWorkshopIds>{ws}</modSteamWorkshopIds></ModList>",
                        esc(title)
                    )
                } else {
                    format!(
                        "<savedmodlist><meta><gameVersion>{v}</gameVersion><modIds>{ids}</modIds><modNames>{names}</modNames><modSteamIds>{ws}</modSteamIds></meta><modList><ids>{ids}</ids><names>{names}</names></modList></savedmodlist>"
                    )
                }
            }
        })
    }
}
