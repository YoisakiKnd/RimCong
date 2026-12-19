use super::*;
use rimcong_storage::{backup_files, save_document};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, env};

#[derive(Default, Serialize, Deserialize)]
pub struct Registry {
    pub default: Option<String>,
    #[serde(default)]
    pub instances: BTreeMap<String, InstanceConfig>,
    #[serde(skip)]
    file: PathBuf,
    #[serde(skip)]
    original: Option<Vec<u8>>,
}
pub fn optional_read(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
impl Registry {
    pub fn load() -> Result<Self> {
        let base = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .context("missing HOME or XDG_CONFIG_HOME")?;
        Self::from_path(base.join("rimcong/instances.toml"))
    }
    pub fn from_path(file: PathBuf) -> Result<Self> {
        let original = optional_read(&file)?;
        let mut r: Self = match &original {
            Some(data) => toml::from_str(std::str::from_utf8(data)?)?,
            None => Self::default(),
        };
        r.file = file;
        r.original = original;
        Ok(r)
    }
    pub fn persist(&mut self) -> Result<()> {
        let bytes = toml::to_string_pretty(self)?.into_bytes();
        save_document(&self.file, self.original.as_deref(), &bytes)?;
        self.original = Some(bytes);
        Ok(())
    }
    pub fn named(&self, name: &str) -> Result<InstanceConfig> {
        self.instances
            .get(name)
            .cloned()
            .with_context(|| format!("unknown instance {name}"))
    }
}
pub fn resolve_instance(name: Option<&str>) -> Result<InstanceConfig> {
    let reg = Registry::load()?;
    let env_name = env::var("RIMCONG_INSTANCE").ok();
    if let Some(key) = name.or(env_name.as_deref()).or(reg.default.as_deref()) {
        return reg.named(key);
    }
    let mut all = discover()?;
    ensure!(
        all.len() == 1,
        "发现 {} 个实例，请使用 --instance 或 --root 与 --config",
        all.len()
    );
    Ok(all.remove(0))
}

pub fn backups(i: &InstanceConfig) -> Result<Vec<String>> {
    Ok(backup_files(&i.config)?
        .iter()
        .filter_map(|p| {
            p.file_stem()?
                .to_str()?
                .rsplit('.')
                .next()
                .map(String::from)
        })
        .collect())
}
pub fn restore(i: &InstanceConfig, id: &str) -> Result<()> {
    let original = optional_read(&i.config)?;
    let xml = backup_xml(i, id)?;
    save_document(&i.config, original.as_deref(), xml.as_bytes())
}
pub(crate) fn backup_xml(i: &InstanceConfig, id: &str) -> Result<String> {
    let files = backup_files(&i.config)?;
    let path = files
        .iter()
        .find(|p| {
            id == "latest"
                || p.file_stem()
                    .and_then(|x| x.to_str())
                    .and_then(|s| s.rsplit('.').next())
                    == Some(id)
        })
        .context("backup not found")?;
    let xml = fs::read_to_string(path)?;
    let profile = parse_config(&xml)?;
    ensure!(
        profile
            .active
            .iter()
            .any(|id| id.as_str() == "ludeon.rimworld"),
        "backup missing Core"
    );
    Ok(xml)
}
