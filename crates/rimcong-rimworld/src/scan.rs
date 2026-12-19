use super::*;
use rayon::prelude::*;
use rimcong_domain::{InstanceConfig, ModRecord, Source};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

pub type Cache = HashMap<PathBuf, (String, ModRecord)>;
#[derive(Default)]
pub struct Scan {
    pub entries: Vec<(String, ModRecord)>,
    pub warnings: Vec<String>,
    pub hits: usize,
}

pub fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    let p = dir.join(name);
    if p.exists() {
        return Some(p);
    }
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().eq_ignore_ascii_case(name) && e.path().exists())
        .min_by_key(|e| e.file_name())
        .map(|e| e.path())
}
pub fn major_minor(version: &str) -> String {
    version
        .trim_start_matches('﻿')
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .split('.')
        .take(2)
        .collect::<Vec<_>>()
        .join(".")
}

pub fn inspect_local(path: PathBuf, version: &str) -> Result<ModRecord> {
    Ok(read_mod(path, Source::Local, version, &Cache::default())?.1)
}
fn read_mod(
    path: PathBuf,
    source: Source,
    version: &str,
    cache: &Cache,
) -> Result<(String, ModRecord, bool)> {
    let about = find(&path, "About").context("missing About")?;
    let file = find(&about, "About.xml").context("missing About.xml")?;
    let xml = fs::read_to_string(&file)?;
    let xml = xml.trim_start_matches('﻿');
    let published_file_id = find(&about, "PublishedFileId.txt")
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| s.trim_start_matches('﻿').trim().parse::<u64>().ok())
        .filter(|&id| id > 0);
    let folders = find(&path, "LoadFolders.xml")
        .map(fs::read_to_string)
        .transpose()?;
    let mut hash = blake3::Hasher::new();
    hash.update(b"v3")
        .update(&published_file_id.unwrap_or_default().to_le_bytes());
    hash.update(version.as_bytes())
        .update(&[0])
        .update(xml.as_bytes())
        .update(&[0]);
    if let Some(f) = &folders {
        hash.update(f.as_bytes());
    }
    let fingerprint = hash.finalize().to_string();
    let preview = ["Preview.png", "Preview.jpg", "Preview.jpeg", "Preview.webp"]
        .iter()
        .find_map(|filename| find(&about, filename));
    if let Some((key, record)) = cache.get(&path)
        && *key == fingerprint
        && record.source == source
        && record.preview == preview
    {
        return Ok((fingerprint, record.clone(), true));
    }
    let doc = Document::parse(xml)?;
    let root = doc.root_element();
    ensure!(
        root.tag_name().name().eq_ignore_ascii_case("ModMetaData"),
        "expected ModMetaData"
    );
    let tag = format!("v{version}");
    let read = |key: &str| -> Result<Vec<PackageId>> {
        let by_version = child(root, &format!("{key}ByVersion")).and_then(|x| child(x, &tag));
        by_version
            .or_else(|| child(root, key))
            .into_iter()
            .flat_map(|x| x.children())
            .filter(|x| x.has_tag_name("li"))
            .map(|x| {
                let text = if key == "modDependencies" {
                    field(x, "packageId")
                } else {
                    x.text().unwrap_or_default().to_owned()
                };
                id(text)
            })
            .collect()
    };
    let mut load_folders = vec![];
    if let Some(f) = folders {
        let tree = Document::parse(&f)?;
        let top = tree.root_element();
        load_folders = list(top, &tag);
        if load_folders.is_empty() {
            load_folders = list(top, "default")
        }
    }
    let record = ModRecord {
        id: id(field(root, "packageId"))?,
        name: field(root, "name"),
        description: field(root, "description").chars().take(12000).collect(),
        author: match list(root, "authors") {
            v if !v.is_empty() => v.join(", "),
            _ => field(root, "author"),
        },
        published_file_id,
        path,
        source,
        supported: list(root, "supportedVersions"),
        requires: read("modDependencies")?,
        incompatible: read("incompatibleWith")?,
        before: read("loadBefore")?,
        after: read("loadAfter")?,
        force_before: read("forceLoadBefore")?,
        force_after: read("forceLoadAfter")?,
        load_folders,
        preview,
    };
    Ok((fingerprint, record, false))
}

pub fn scan(instance: &InstanceConfig, game_version: &str, cache: &Cache) -> Scan {
    let version = major_minor(game_version);
    let mut scan = Scan::default();
    let mut paths = Vec::new();
    let roots = [
        (find(&instance.root, "Data"), Source::Official),
        (find(&instance.root, "Mods"), Source::Local),
        (instance.workshop.clone(), Source::Workshop),
    ];
    for (dir, source) in roots {
        let Some(dir) = dir else { continue };
        match fs::read_dir(&dir) {
            Ok(entries) => {
                for item in entries {
                    match item {
                        Ok(e)
                            if e.path().is_dir()
                                && !e.file_name().to_string_lossy().starts_with('.') =>
                        {
                            paths.push((e.path(), source))
                        }
                        Err(err) => scan.warnings.push(err.to_string()),
                        _ => {}
                    }
                }
            }
            Err(err) => scan.warnings.push(format!("{}: {err}", dir.display())),
        }
    }
    paths.sort_by(|a, b| a.0.cmp(&b.0));
    let mut seen = std::collections::HashSet::new();
    paths.retain(|(path, _)| seen.insert(path.canonicalize().unwrap_or_else(|_| path.clone())));
    let results: Vec<_> = paths
        .into_par_iter()
        .map(|(path, src)| {
            read_mod(path.clone(), src, &version, cache).with_context(|| path.display().to_string())
        })
        .collect();
    for item in results {
        match item {
            Ok((key, m, hit)) => {
                scan.hits += usize::from(hit);
                scan.entries.push((key, m))
            }
            Err(e) => scan.warnings.push(format!("{e:#}")),
        }
    }
    scan
}
