//! Platform operations. UI callers go through the service worker.
use anyhow::Result;
use rimcong_domain::{InstanceConfig, Launcher, Platform};
use std::{
    path::{Path, PathBuf},
    process::Child,
};

pub trait RimSystemBridge: Send + Sync {
    fn discover_installations(&self) -> Result<Vec<InstanceConfig>>;
    fn reveal_path(&self, path: &Path) -> Result<()>;
    fn open_external_uri(&self, uri: &str) -> Result<()>;
    fn save_secret(&self, key: &str, secret: &str) -> Result<()>;
    fn load_secret(&self, key: &str) -> Result<Option<String>>;
    fn spawn_game(&self, instance: &InstanceConfig) -> Result<Child>;
}
pub struct Native;
pub use linux::launch;
pub fn spawn(i: &InstanceConfig, args: &[String]) -> Result<Child> {
    #[cfg(target_os = "linux")]
    linux::ensure_display(linux::desktop())?;
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    anyhow::ensure!(false, "launch unsupported");
    use std::process::Stdio;
    Ok(launch(i, args)?
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?)
}
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod fallback;
pub mod linux;
#[cfg(target_os = "macos")]
mod macos;

pub fn instance(root: PathBuf, config: PathBuf, workshop: Option<PathBuf>) -> InstanceConfig {
    let resources = root.join("Contents/Resources");
    let root = if resources.join("Data").is_dir() {
        resources
    } else {
        root
    };
    let executable = root
        .parent()
        .map(|p| p.join("MacOS/RimWorldMac"))
        .filter(|p| p.is_file());
    let platform = if executable.is_some() {
        Platform::Macos
    } else {
        Platform::Custom
    };
    let executable = executable.or_else(|| linux::binary(&root));
    InstanceConfig {
        root,
        config,
        workshop,
        executable,
        log: None,
        platform,
        launcher: Launcher::Direct,
        wrapper: vec![],
    }
}
