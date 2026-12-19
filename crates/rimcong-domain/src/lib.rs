//! Shared values. No filesystem or UI dependencies.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct PackageId(String);
impl TryFrom<String> for PackageId {
    type Error = &'static str;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        let s = value.trim();
        if s.is_empty()
            || s.chars()
                .any(|c| c.is_whitespace() || c.is_control() || "<>&".contains(c))
        {
            return Err("invalid packageId");
        }
        Ok(Self(s.to_lowercase()))
    }
}
impl PackageId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl std::fmt::Display for PackageId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    Official,
    Local,
    Workshop,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModRecord {
    pub id: PackageId,
    pub name: String,
    pub author: String,
    #[serde(default)]
    pub description: String,
    pub path: PathBuf,
    pub source: Source,
    pub supported: Vec<String>,
    pub requires: Vec<PackageId>,
    pub incompatible: Vec<PackageId>,
    pub before: Vec<PackageId>,
    pub after: Vec<PackageId>,
    pub force_before: Vec<PackageId>,
    pub force_after: Vec<PackageId>,
    pub load_folders: Vec<String>,
    pub preview: Option<PathBuf>,
    #[serde(default)]
    pub published_file_id: Option<u64>,
}
impl ModRecord {
    /// Official packages may omit the localized name in About.xml.
    pub fn workshop_id(&self) -> Option<u64> {
        self.published_file_id.filter(|v| *v > 0).or_else(|| {
            if self.source == Source::Workshop {
                self.path.file_name()?.to_str()?.parse().ok()
            } else {
                None
            }
        })
    }
    pub fn display_name(&self) -> &str {
        if !self.name.trim().is_empty() {
            return &self.name;
        }
        if self.source == Source::Official
            && let Some(name) = self.path.file_name().and_then(|s| s.to_str())
        {
            return name;
        }
        self.id.as_str()
    }
}
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub version: String,
    pub active: Vec<PackageId>,
    pub names: Vec<String>,
    pub steam_ids: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceConfig {
    pub root: PathBuf,
    pub config: PathBuf,
    pub workshop: Option<PathBuf>,
    pub log: Option<PathBuf>,
    pub executable: Option<PathBuf>,
    #[serde(default)]
    pub platform: Platform,
    #[serde(default)]
    pub launcher: Launcher,
    #[serde(default)]
    pub wrapper: Vec<String>,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Platform {
    #[default]
    Custom,
    Macos,
    LinuxNative,
    LinuxProton,
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Launcher {
    #[default]
    Direct,
    Steam,
    Flatpak,
}
