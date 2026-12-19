use super::*;
use anyhow::{Context, ensure};
use keyring::Entry;
use std::{fs, process::Command};

fn discover(home: &Path) -> Result<Vec<InstanceConfig>> {
    let support = home.join("Library/Application Support");
    let steam = support.join("Steam");
    let mut libs = vec![steam.clone()];
    let vdf = steam.join("steamapps/libraryfolders.vdf");
    if vdf.is_file() {
        let xml = fs::read_to_string(vdf)?;
        let tree = keyvalues_parser::parse(&xml)?;
        if let Some(folders) = tree.value.get_obj() {
            for (key, values) in folders.iter() {
                if key.parse::<u32>().is_err() {
                    continue;
                }
                for item in values {
                    if let Some(path) = item
                        .get_str()
                        .or_else(|| item.get_obj()?.get("path")?.first()?.get_str())
                        && Path::new(path).is_absolute()
                    {
                        libs.push(path.into());
                    }
                }
            }
        }
    }
    let config = ["RimWorld", "Ludeon Studios/RimWorld by Ludeon Studios"]
        .map(|p| support.join(p).join("Config/ModsConfig.xml"));
    let config = config.iter().find(|p| p.is_file()).unwrap_or(&config[0]);
    let mut result = vec![];
    for lib in libs {
        let apps = lib.join("steamapps");
        let bundle = apps.join("common/RimWorld/RimWorldMac.app");
        if !bundle.is_dir() {
            continue;
        }
        let mut found = instance(
            bundle,
            config.clone(),
            Some(apps.join("workshop/content/294100")),
        );
        found.log =
            Some(home.join("Library/Logs/Ludeon Studios/RimWorld by Ludeon Studios/Player.log"));
        if !result.iter().any(|i: &InstanceConfig| i.root == found.root) {
            result.push(found);
        }
    }
    Ok(result)
}
const SERVICE: &str = "org.rimcong.desktop";
impl RimSystemBridge for Native {
    fn discover_installations(&self) -> Result<Vec<InstanceConfig>> {
        discover(&PathBuf::from(std::env::var_os("HOME").context("HOME")?))
    }
    fn reveal_path(&self, path: &Path) -> Result<()> {
        ensure!(
            Command::new("/usr/bin/open")
                .arg("-R")
                .arg(path.canonicalize()?)
                .status()?
                .success(),
            "Finder failed"
        );
        Ok(())
    }
    fn open_external_uri(&self, uri: &str) -> Result<()> {
        ensure!(
            uri.strip_prefix("steam://url/CommunityFilePage/")
                .is_some_and(|id| id.parse::<u64>().is_ok())
                || uri.starts_with("https://"),
            "unsupported URI"
        );
        ensure!(
            Command::new("/usr/bin/open").arg(uri).status()?.success(),
            "open failed"
        );
        Ok(())
    }
    fn save_secret(&self, key: &str, secret: &str) -> Result<()> {
        Ok(Entry::new(SERVICE, key)?.set_password(secret)?)
    }
    fn load_secret(&self, key: &str) -> Result<Option<String>> {
        match Entry::new(SERVICE, key)?.get_password() {
            Ok(s) => Ok(Some(s)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    fn spawn_game(&self, i: &InstanceConfig) -> Result<Child> {
        crate::spawn(i, &[])
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn external_library_and_launch() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let apps = home.join("Library/Application Support/Steam/steamapps");
        fs::create_dir_all(&apps).unwrap();
        let library = home.join("Second Library");
        fs::write(
            apps.join("libraryfolders.vdf"),
            format!(
                r#""libraryfolders" {{ "1" {{ "path" "{}" }} }}"#,
                library.display()
            ),
        )
        .unwrap();
        let bundle = library.join("steamapps/common/RimWorld/RimWorldMac.app/Contents");
        fs::create_dir_all(bundle.join("Resources/Data")).unwrap();
        fs::create_dir_all(bundle.join("MacOS")).unwrap();
        fs::write(bundle.join("MacOS/RimWorldMac"), []).unwrap();
        let found = discover(home).unwrap();
        assert_eq!(found.len(), 1);
        let i = &found[0];
        assert_eq!(i.root, bundle.join("Resources"));
        fs::create_dir_all(i.config.parent().unwrap()).unwrap();
        let cmd = launch(i, &[]).unwrap();
        assert!(
            cmd.get_args()
                .next()
                .unwrap()
                .to_string_lossy()
                .ends_with("Application Support/RimWorld")
        );
    }
}
