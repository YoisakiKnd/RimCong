//! Shared commands for the native UI and headless CLI.
mod instances;
mod management;
mod worker;
use anyhow::{Context, Result, ensure};
pub use instances::*;
pub use management::*;
use rimcong_domain::{InstanceConfig, ModRecord, PackageId, Profile, Source};
pub use rimcong_nshm::instance;
use rimcong_nshm::{Native, RimSystemBridge};
pub use rimcong_nshm::{launch, linux, spawn};
pub use rimcong_rimworld::{find, parse_config as check_config};
use rimcong_rimworld::{major_minor, parse_config, scan, update_config};
use rimcong_rules::{Report, Rules};
use rimcong_storage::{Store, atomic_write};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
pub use worker::*;

pub fn extract(path: &Path) -> Result<Profile> {
    rimcong_rimworld::extract_save(std::io::BufReader::new(fs::File::open(path)?))
}
pub fn discover() -> Result<Vec<InstanceConfig>> {
    Native.discover_installations()
}
fn rules(path: &Path) -> Result<Rules> {
    if !path.try_exists()? {
        return Ok(Rules::default());
    }
    Rules::parse(&fs::read_to_string(path)?).with_context(|| path.display().to_string())
}

pub struct Session {
    pub instance: Option<InstanceConfig>,
    pub mods: Arc<Vec<ModRecord>>,
    pub active: Vec<PackageId>,
    pub warnings: Vec<String>,
    pub hits: usize,
    original: String,
    version: String,
    community: Rules,
    user: Rules,
    store: Store,
}
impl Session {
    pub fn open(i: InstanceConfig) -> Result<Self> {
        let original =
            fs::read_to_string(&i.config).with_context(|| i.config.display().to_string())?;
        let config = parse_config(&original)?;
        let version = major_minor(
            &rimcong_rimworld::find(&i.root, "Version.txt")
                .and_then(|p| fs::read_to_string(p).ok())
                .unwrap_or(config.version),
        );
        let dir = i
            .config
            .parent()
            .context("missing config directory")?
            .join(".rimcong");
        fs::create_dir_all(&dir)?;
        let mut store = Store::open(&dir.join("catalog.sqlite"))?;
        let cache = store.cache()?;
        let scan = scan(&i, &version, &cache);
        if scan.hits != scan.entries.len() || scan.entries.len() != cache.len() {
            store.index(&scan.entries)?;
        }
        let mods = Arc::new(scan.entries.into_iter().map(|(_, m)| m).collect());
        Ok(Self {
            instance: Some(i),
            mods,
            active: config.active,
            warnings: scan.warnings,
            hits: scan.hits,
            original,
            version,
            community: rules(&dir.join("communityRules.json"))?,
            user: rules(&dir.join("userRules.json"))?,
            store,
        })
    }
    pub fn demo() -> Result<Self> {
        let mut store = Store::open(Path::new(":memory:"))?;
        let items: Vec<_> = (0..2000)
            .map(|n| {
                let id = PackageId::try_from(format!("demo.mod{n:04}")).unwrap();
                (
                    String::new(),
                    ModRecord {
                        id,
                        name: format!(
                            "{} · {n:04}",
                            ["星际运输", "殖民地", "医疗扩展", "工坊工具", "生态环境"][n % 5]
                        ),
                        author: "RimCong".into(),
                        source: Source::Local,
                        path: PathBuf::new(),
                        supported: vec!["1.6".into()],
                        requires: vec![],
                        incompatible: vec![],
                        before: vec![],
                        after: vec![],
                        force_before: vec![],
                        force_after: vec![],
                        load_folders: vec![],
                        preview: None,
                        published_file_id: None,
                    },
                )
            })
            .collect();
        let mods: Arc<Vec<_>> = Arc::new(items.into_iter().map(|(_, m)| m).collect());
        let active = mods.iter().take(1000).map(|m| m.id.clone()).collect();
        store.index(
            &mods
                .iter()
                .map(|m| {
                    let mut m = m.clone();
                    m.path = m.id.as_str().into();
                    (String::new(), m)
                })
                .collect::<Vec<_>>(),
        )?;
        Ok(Self {
            mods,
            active,
            instance: None,
            store,
            version: "1.6".into(),
            community: Rules::default(),
            user: Rules::default(),
            warnings: vec![],
            hits: 0,
            original: String::new(),
        })
    }
    pub fn report(&self) -> Report {
        let mut report = rimcong_rules::sort(
            &self.mods,
            &self.active,
            &self.version,
            &self.community,
            &self.user,
        );
        if self.instance.is_some()
            && !self
                .active
                .iter()
                .any(|id| id.as_str() == "ludeon.rimworld")
        {
            report.blocked = true;
            report.warnings.push("需要启用 RimWorld Core".into());
        }
        report
    }
    pub fn search(&self, query: &str) -> Result<Vec<PackageId>> {
        self.store.search(query)
    }
    pub fn sort(&mut self) -> Result<()> {
        let r = self.report();
        ensure!(!r.blocked, "{}", r.warnings.join(" / "));
        self.active = r.ordered;
        Ok(())
    }
    pub fn save(&mut self) -> Result<()> {
        let i = self.instance.as_ref().context("演示模式无法保存游戏配置")?;
        let r = self.report();
        ensure!(!r.blocked, "{}", r.warnings.join(" / "));
        ensure!(
            self.active.iter().any(|v| v.as_str() == "ludeon.rimworld"),
            "需要启用 RimWorld Core"
        );
        let xml = update_config(&self.original, &self.active)?;
        atomic_write(&i.config, self.original.as_bytes(), xml.as_bytes())?;
        self.original = xml;
        Ok(())
    }
    pub fn save_profile(&self, name: &str) -> Result<()> {
        self.store.save_profile(
            name,
            &Profile {
                version: self.version.clone(),
                active: self.active.clone(),
                ..Default::default()
            },
        )
    }
    pub fn profile(&self, name: &str) -> Result<Profile> {
        self.store.profile(name)
    }
    pub fn diff(&self, other: &Profile) -> Vec<String> {
        Self::diff_ids(&self.active, other)
    }
    pub fn diff_ids(active: &[PackageId], other: &Profile) -> Vec<String> {
        let old: HashMap<_, _> = active.iter().enumerate().map(|(i, id)| (id, i)).collect();
        let new: HashSet<_> = other.active.iter().collect();
        let mut changes = vec![];
        for (i, id) in other.active.iter().enumerate() {
            match old.get(id) {
                None => changes.push(format!("+ {id}")),
                Some(j) if *j != i => changes.push(format!("{id} · {} → {}", j + 1, i + 1)),
                _ => {}
            }
        }
        changes.extend(
            active
                .iter()
                .filter(|id| !new.contains(id))
                .map(|id| format!("− {id}")),
        );
        changes
    }
}
