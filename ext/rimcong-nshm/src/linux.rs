//! Linux layouts and launch planning are testable without a running Steam client.
use super::*;
use anyhow::{Context, ensure};
use rimcong_rimworld::find;
use std::{collections::HashSet, fs, process::Command};

fn resolve(dir: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(dir.to_path_buf(), |base, name| {
        find(&base, name).unwrap_or_else(|| base.join(name))
    })
}
pub fn binary(root: &Path) -> Option<PathBuf> {
    ["RimWorld", "RimWorldLinux", "run_rimworld.sh"]
        .into_iter()
        .filter_map(|n| find(root, n))
        .find(|p| p.is_file())
}
const GAME_DATA: &str = "Ludeon Studios/RimWorld by Ludeon Studios";
pub fn steam_roots(home: &Path) -> Vec<(PathBuf, bool)> {
    [
        ".local/share/Steam",
        ".steam/steam",
        ".steam/debian-installation",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ]
    .into_iter()
    .map(|p| (resolve(home, p), p.contains(".var/")))
    .collect()
}
fn libraries(root: &Path) -> Vec<PathBuf> {
    let mut libraries = vec![root.to_owned()];
    if let Ok(text) = fs::read_to_string(resolve(root, "steamapps/libraryfolders.vdf"))
        && let Ok(doc) = keyvalues_parser::parse(text.trim_start_matches('\u{feff}'))
        && let Some(folders) = doc.value.get_obj()
    {
        for (_, values) in folders.iter().filter(|(k, _)| k.parse::<u32>().is_ok()) {
            for v in values {
                if let Some(p) = v
                    .get_str()
                    .or_else(|| v.get_obj()?.get("path")?.first()?.get_str())
                    && Path::new(p).is_absolute()
                {
                    libraries.push(p.into());
                }
            }
        }
    }
    libraries
}
pub fn discover(home: &Path, xdg: &Path) -> Vec<InstanceConfig> {
    let mut seen = HashSet::new();
    let mut found = vec![];
    for (steam, flatpak) in steam_roots(home) {
        let libs = libraries(&steam);
        let apps: Vec<_> = libs
            .iter()
            .map(|lib| {
                let apps = resolve(lib, "steamapps");
                apps.canonicalize().unwrap_or(apps)
            })
            .collect();
        for library in &apps {
            let root = resolve(library, "common/RimWorld");
            let Ok(root) = root.canonicalize() else {
                continue;
            };
            if !root.is_dir() {
                continue;
            }
            let workshop = std::iter::once(library)
                .chain(&apps)
                .map(|lib| resolve(lib, "workshop/content/294100"))
                .find(|p| p.is_dir());
            let exe = binary(&root);
            let launcher = if flatpak {
                Launcher::Flatpak
            } else {
                Launcher::Steam
            };
            let mut register = |base: PathBuf, platform: Platform, launcher: Launcher| {
                let config = resolve(&base, "Config/ModsConfig.xml");
                let key = config.canonicalize().unwrap_or_else(|_| config.clone());
                if seen.insert((root.clone(), key)) {
                    found.push(InstanceConfig {
                        root: root.clone(),
                        config,
                        platform,
                        launcher,
                        wrapper: vec![],
                        workshop: workshop.clone(),
                        log: Some(resolve(&base, "Player.log")),
                        executable: if platform == Platform::LinuxNative {
                            exe.clone()
                        } else {
                            None
                        },
                    })
                }
            };
            let classic = resolve(xdg, &format!("unity3d/{GAME_DATA}"));
            let sandbox = resolve(
                home,
                &format!(".var/app/com.valvesoftware.Steam/config/unity3d/{GAME_DATA}"),
            );
            let native = if flatpak && (sandbox.exists() || !classic.exists()) {
                sandbox
            } else {
                classic
            };
            let prefix = resolve(library, "compatdata/294100/pfx");
            if exe.is_some() || native.exists() || !prefix.is_dir() {
                register(
                    native,
                    Platform::LinuxNative,
                    if flatpak || exe.is_none() {
                        launcher
                    } else {
                        Launcher::Direct
                    },
                );
            }
            if prefix.is_dir() {
                let proton = resolve(
                    &prefix,
                    &format!("drive_c/users/steamuser/AppData/LocalLow/{GAME_DATA}"),
                );
                // Steam may have created an unused prefix for a native installation.
                if exe.is_none() || proton.is_dir() || find(&root, "RimWorldWin64.exe").is_some() {
                    register(proton, Platform::LinuxProton, launcher);
                }
            }
        }
    }
    found
}

/// Check the game-visible layout without restricting offline configuration editing.
pub fn save_directory(i: &InstanceConfig) -> Result<PathBuf> {
    let dir = i
        .config
        .parent()
        .and_then(Path::parent)
        .context("missing save directory")?;
    let expected = resolve(dir, "Config/ModsConfig.xml");
    ensure!(
        expected == i.config
            || expected
                .canonicalize()
                .is_ok_and(|p| i.config.canonicalize().is_ok_and(|actual| actual == p)),
        "启动配置路径不一致 · 编辑 {} · 游戏读取 {}",
        i.config.display(),
        expected.display()
    );
    Ok(std::path::absolute(dir)?)
}

/// A wrapper and every argument are separate argv entries, never shell text.
pub fn launch(i: &InstanceConfig, args: &[String]) -> Result<Command> {
    let dir = save_directory(i)?;
    ensure!(
        !args
            .iter()
            .any(|v| v.to_ascii_lowercase().starts_with("-savedatafolder")),
        "use the instance save directory"
    );
    let mut argv = i.wrapper.clone();
    match i.launcher {
        Launcher::Direct => {
            ensure!(i.platform != Platform::LinuxProton, "Proton requires Steam");
            let exe = i.executable.as_ref().context("game executable not found")?;
            argv.push(
                std::path::absolute(exe)?
                    .to_str()
                    .context("non UTF-8 executable path")?
                    .into(),
            );
        }
        Launcher::Steam => argv.extend(["steam", "-applaunch", "294100"].map(String::from)),
        Launcher::Flatpak => argv.extend(
            [
                "flatpak",
                "run",
                "com.valvesoftware.Steam",
                "-applaunch",
                "294100",
            ]
            .map(String::from),
        ),
    }
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..]).current_dir(&i.root);
    let path = dir.to_str().context("non UTF-8 save directory")?;
    let data = if i.platform == Platform::LinuxProton {
        format!("Z:{}", path.replace('/', "\\"))
    } else {
        path.into()
    };
    cmd.arg(format!("-savedatafolder={data}"));
    if i.platform == Platform::Macos
        && let Some(log) = &i.log
    {
        cmd.arg("-logfile").arg(log);
    }
    cmd.args(args);
    Ok(cmd)
}
/// Pure policy, independent of the test runner's display, D-Bus and environment.
#[derive(Debug, PartialEq)]
pub enum OpenTarget {
    Print(String),
    Reveal(PathBuf),
    Uri(String),
}
pub fn reveal_target(path: &Path, desktop: bool) -> Result<OpenTarget> {
    let path = std::path::absolute(path)?;
    Ok(if desktop {
        OpenTarget::Reveal(path)
    } else {
        OpenTarget::Print(path.display().to_string())
    })
}
pub fn uri_target(uri: &str, desktop: bool) -> Result<OpenTarget> {
    ensure!(
        !uri.chars().any(char::is_control)
            && matches!(url::Url::parse(uri)?.scheme(), "https" | "steam"),
        "unsupported URI"
    );
    Ok(if desktop {
        OpenTarget::Uri(uri.into())
    } else {
        OpenTarget::Print(uri.into())
    })
}
pub fn ensure_display(desktop: bool) -> Result<()> {
    ensure!(
        desktop,
        "无 X11 / Wayland 图形会话，请使用 launch --dry-run"
    );
    Ok(())
}
pub fn read_secret(
    key: &str,
    dbus: bool,
    store: impl FnOnce() -> Option<String>,
    env: impl FnOnce(&str) -> Option<String>,
) -> Option<String> {
    if dbus && let Some(value) = store() {
        return Some(value);
    }
    env(&format!("RIMCONG_{}", key.to_ascii_uppercase()))
}
#[cfg(target_os = "linux")]
mod system {
    use super::*;
    use keyring::Entry;
    use std::env;
    fn available(key: &str) -> bool {
        env::var_os(key).is_some_and(|v| !v.is_empty())
    }
    pub fn desktop() -> bool {
        available("DISPLAY") || available("WAYLAND_DISPLAY")
    }
    fn open(value: &std::ffi::OsStr) -> Result<()> {
        ensure!(
            Command::new("xdg-open").arg(value).status()?.success(),
            "xdg-open failed"
        );
        Ok(())
    }
    impl RimSystemBridge for Native {
        fn discover_installations(&self) -> Result<Vec<InstanceConfig>> {
            let home = PathBuf::from(env::var_os("HOME").context("HOME")?);
            let xdg = env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home.join(".config"));
            Ok(discover(&home, &xdg))
        }
        fn reveal_path(&self, path: &Path) -> Result<()> {
            let path = match reveal_target(path, desktop())? {
                OpenTarget::Reveal(p) => p,
                OpenTarget::Print(s) => {
                    eprintln!("无桌面会话 · {s}");
                    return Ok(());
                }
                _ => unreachable!(),
            };
            let uri =
                url::Url::from_file_path(&path).map_err(|_| anyhow::anyhow!("invalid path"))?;
            if Command::new("gdbus")
                .args([
                    "call",
                    "--session",
                    "--dest",
                    "org.freedesktop.FileManager1",
                    "--object-path",
                    "/org/freedesktop/FileManager1",
                    "--method",
                    "org.freedesktop.FileManager1.ShowItems",
                ])
                .arg(format!("[\"{uri}\"]"))
                .arg("")
                .output()
                .is_ok_and(|r| r.status.success())
            {
                return Ok(());
            }
            open(path.parent().unwrap_or(&path).as_os_str())
        }
        fn open_external_uri(&self, uri: &str) -> Result<()> {
            match uri_target(uri, desktop())? {
                OpenTarget::Print(s) => {
                    eprintln!("{s}");
                    Ok(())
                }
                OpenTarget::Uri(url) => open(url.as_ref()),
                _ => unreachable!(),
            }
        }
        fn save_secret(&self, key: &str, secret: &str) -> Result<()> {
            ensure!(
                available("DBUS_SESSION_BUS_ADDRESS"),
                "Secret Service unavailable, use RIMCONG_{}",
                key.to_ascii_uppercase()
            );
            Ok(Entry::new("org.rimcong.desktop", key)?.set_password(secret)?)
        }
        fn load_secret(&self, key: &str) -> Result<Option<String>> {
            Ok(read_secret(
                key,
                available("DBUS_SESSION_BUS_ADDRESS"),
                || {
                    Entry::new("org.rimcong.desktop", key)
                        .ok()?
                        .get_password()
                        .ok()
                },
                |name| env::var(name).ok(),
            ))
        }
        fn spawn_game(&self, i: &InstanceConfig) -> Result<Child> {
            crate::spawn(i, &[])
        }
    }
}
#[cfg(target_os = "linux")]
pub use system::desktop;
