use super::*;
use std::process::Command;
#[derive(Clone, Debug)]
pub enum Archive {
    File(PathBuf),
    Url(String),
}
fn curl() -> Command {
    let mut c = Command::new("curl");
    c.args([
        "-q",
        "-fsSL",
        "--proto",
        "=https",
        "--max-redirs",
        "5",
        "--max-time",
        "120",
    ]);
    c
}
fn archive_url(url: &str) -> Result<String> {
    let url = url.trim().trim_end_matches('/');
    let host = url.strip_prefix("https://").context("仅支持 HTTPS 地址")?;
    if url
        .split('?')
        .next()
        .unwrap_or_default()
        .to_lowercase()
        .ends_with(".zip")
    {
        return Ok(url.into());
    }
    let parts: Vec<_> = host.trim_end_matches(".git").split('/').collect();
    ensure!(
        parts.len() == 3
            && parts[1..].iter().all(|p| !p.is_empty()
                && *p != ".."
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))),
        "请输入公开仓库主页或 ZIP 链接"
    );
    Ok(match parts[0] {
        "github.com" => format!(
            "https://codeload.github.com/{}/{}/zip/HEAD",
            parts[1], parts[2]
        ),
        "gitlab.com" => format!(
            "https://gitlab.com/{}/{}/-/archive/HEAD/{}-HEAD.zip",
            parts[1], parts[2], parts[2]
        ),
        _ => anyhow::bail!("仓库只支持 GitHub 或 GitLab，其他站点请使用 ZIP 地址"),
    })
}
pub(crate) fn install(
    root: &Path,
    version: &str,
    mods: &[ModRecord],
    source: Archive,
) -> Result<String> {
    let dir = find(root, "Mods").context("缺少 Mods 目录")?;
    let staging = tempfile::Builder::new()
        .prefix(".rimcong-install-")
        .tempdir_in(&dir)?;
    let archive = match source {
        Archive::File(path) => path,
        Archive::Url(url) => {
            let path = staging.path().join("mod.zip");
            let result = curl()
                .args(["--max-filesize", "536870912", "-o"])
                .arg(&path)
                .arg(archive_url(&url)?)
                .output()?;
            ensure!(
                result.status.success(),
                "下载失败 · {}",
                String::from_utf8_lossy(&result.stderr)
            );
            path
        }
    };
    let meta = archive.metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= 536870912,
        "需要不超过 512 MiB 的 ZIP"
    );
    let content = staging.path().join("content");
    let output = Command::new("python3")
        .args(["-I", "-c", include_str!("archive.py")])
        .arg(archive)
        .arg(&content)
        .output()
        .context("解包需要 Python 3")?;
    ensure!(
        output.status.success(),
        "无法解包 · {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let record = rimcong_rimworld::inspect_local(content.clone(), version)?;
    ensure!(
        !mods.iter().any(|m| m.id == record.id),
        "已安装相同包名 · {}",
        record.id
    );
    let id = record.id.as_str();
    ensure!(
        id.len() < 210 && id.chars().all(|c| c.is_alphanumeric() || "._-".contains(c)),
        "包名不能用作目录名"
    );
    let dest = dir.join(format!("RimCong-{id}"));
    ensure!(dest.symlink_metadata().is_err(), "安装目录已存在");
    fs::rename(&content, &dest)?;
    Ok(format!("已安装 {id} · 重新扫描后可启用"))
}
fn children(data: &[u8]) -> Result<Vec<String>> {
    let v: serde_json::Value = serde_json::from_slice(data)?;
    let items = v["response"]["collectiondetails"][0]["children"]
        .as_array()
        .context("未找到公开合集")?;
    let mut seen = HashSet::new();
    let ids: Vec<_> = items
        .iter()
        .filter(|v| v["filetype"] != 2)
        .filter_map(|v| {
            let id = &v["publishedfileid"];
            id.as_u64().or_else(|| id.as_str()?.parse().ok())
        })
        .filter(|id| *id > 0 && seen.insert(*id))
        .map(|id| id.to_string())
        .collect();
    ensure!(!ids.is_empty(), "该合集没有可用项目");
    Ok(ids)
}
pub(crate) fn collection(raw: &str) -> Result<AppEvent> {
    let raw = raw.trim();
    let id = raw
        .split_once("?id=")
        .map_or(raw, |(_, id)| id.split('&').next().unwrap_or_default())
        .parse::<u64>()
        .context("请填写合集数字 ID 或链接")?;
    let out = curl()
        .args([
            "--max-filesize",
            "4194304",
            "--data",
            &format!("collectioncount=1&publishedfileids[0]={id}"),
            "https://api.steampowered.com/ISteamRemoteStorage/GetCollectionDetails/v1/",
        ])
        .output()?;
    ensure!(
        out.status.success(),
        "Steam API 请求失败 · {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(AppEvent::Collection(children(&out.stdout)?))
}
#[test]
fn collection_and_repository() {
    assert_eq!(children(br#"{"response":{"collectiondetails":[{"children":[{"publishedfileid":"12"},{"publishedfileid":12},{"publishedfileid":"88","filetype":2},{"publishedfileid":34}]}]}}"#).unwrap(),["12","34"]);
    assert!(archive_url("file:///tmp/foo.zip").is_err());
    assert!(
        archive_url("https://github.com/user/mod.git")
            .unwrap()
            .ends_with("user/mod/zip/HEAD")
    );
}
