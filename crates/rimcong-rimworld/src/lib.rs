//! Native RimWorld XML formats and parallel catalog scan.
mod scan;
use anyhow::{Context, Result, bail, ensure};
use quick_xml::{Reader, Writer, events::Event};
use rimcong_domain::{PackageId, Profile};
use roxmltree::{Document, Node};
pub use scan::*;
use std::io::BufRead;

fn child<'a, 'b>(n: Node<'a, 'b>, name: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|x| x.has_tag_name(name))
}
fn field(n: Node, name: &str) -> String {
    child(n, name)
        .and_then(|x| x.text())
        .unwrap_or_default()
        .trim()
        .into()
}
fn list(n: Node, name: &str) -> Vec<String> {
    child(n, name)
        .into_iter()
        .flat_map(|x| x.children())
        .filter(|x| x.has_tag_name("li"))
        .map(|x| x.text().unwrap_or_default().trim().into())
        .collect()
}
fn id(s: String) -> Result<PackageId> {
    PackageId::try_from(s).map_err(anyhow::Error::msg)
}
fn ids(n: Node, key: &str) -> Result<Vec<PackageId>> {
    let section = child(n, key).context("missing mod list")?;
    ensure!(
        section.children().all(|x| x.is_comment()
            || x.has_tag_name("li")
            || (x.is_text() && x.text().unwrap_or_default().trim().is_empty())),
        "unexpected mod list format"
    );
    list(n, key).into_iter().map(id).collect()
}

pub fn parse_config(xml: &str) -> Result<Profile> {
    let doc = Document::parse(xml)?;
    let root = doc.root_element();
    ensure!(
        root.has_tag_name("ModsConfigData")
            && root
                .children()
                .filter(|n| n.has_tag_name("activeMods"))
                .count()
                == 1,
        "invalid ModsConfigData"
    );
    Ok(Profile {
        version: field(root, "version"),
        active: ids(root, "activeMods")?,
        ..Default::default()
    })
}

/// Replace only the list so private/unknown fields and DLC flags survive.
pub fn update_config(xml: &str, active: &[PackageId]) -> Result<String> {
    parse_config(xml)?;
    let doc = Document::parse(xml)?;
    let range = child(doc.root_element(), "activeMods").unwrap().range();
    let mut out = xml.to_owned();
    let mut body = "<activeMods>".to_owned();
    for item in active {
        body.push_str(&format!("\n    <li>{item}</li>"));
    }
    body.push_str("\n  </activeMods>");
    out.replace_range(range, &body);
    ensure!(
        parse_config(&out)?.active == active,
        "config roundtrip failed"
    );
    Ok(out)
}

/// Stop at the end of the direct meta child. Bound memory even for broken saves.
pub fn extract_save(input: impl BufRead) -> Result<Profile> {
    let mut reader = Reader::from_reader(input.take(8 * 1024 * 1024));
    let mut buf = Vec::new();
    let mut writer = Writer::new(Vec::new());
    let mut depth = 0usize;
    loop {
        let event = reader.read_event_into(&mut buf)?;
        match &event {
            Event::Start(e) => {
                if depth == 0 {
                    ensure!(e.name().as_ref() == b"savegame", "invalid savegame")
                }
                if depth == 1 {
                    ensure!(e.name().as_ref() == b"meta", "missing meta")
                }
                depth += 1;
                if depth >= 2 {
                    writer.write_event(event)?;
                }
            }
            Event::End(_) => {
                ensure!(depth >= 2, "missing meta");
                writer.write_event(event)?;
                depth -= 1;
                if depth == 1 {
                    break;
                }
            }
            Event::Eof | Event::DocType(_) => bail!("invalid or oversized save metadata"),
            _ if depth >= 2 => writer.write_event(event)?,
            _ => {}
        }
        buf.clear();
    }
    let xml = String::from_utf8(writer.into_inner())?;
    let doc = Document::parse(&xml)?;
    let meta = doc.root_element();
    Ok(Profile {
        version: field(meta, "gameVersion"),
        active: ids(meta, "modIds")?,
        names: list(meta, "modNames"),
        steam_ids: list(meta, "modSteamIds"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_config() {
        let xml =
            "<ModsConfigData><activeMods/><knownExpansions>xyz</knownExpansions></ModsConfigData>";
        let out = update_config(xml, &[id(" Foo.BAR ".into()).unwrap()]).unwrap();
        assert!(out.contains("<li>foo.bar</li>"));
        assert!(out.ends_with("<knownExpansions>xyz</knownExpansions></ModsConfigData>"));
        assert!(update_config("<bad/>", &[]).is_err());
    }
    #[test]
    fn early_stop() {
        let mut data=&b"<savegame><meta><gameVersion>1.6</gameVersion><modIds><li>Core</li></modIds><modNames><li>A &amp; B</li></modNames></meta><bad"[..];
        let profile = extract_save(&mut data).unwrap();
        assert_eq!(profile.names, ["A & B"]);
        assert_eq!(data, b"<bad");
        assert!(extract_save(&b"<savegame><meta>"[..]).is_err());
    }
}
