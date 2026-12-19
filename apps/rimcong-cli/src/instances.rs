use super::*;
use rimcong_domain::Launcher;
use std::{
    env, fs,
    path::{Path, PathBuf},
};
fn abs(path: &Path) -> Result<PathBuf> {
    Ok(std::path::absolute(path)?)
}
impl Options {
    pub fn resolve(&self, from: Option<usize>) -> Result<InstanceConfig> {
        ensure!(
            from.is_none() || self.root.is_none(),
            "choose --from or --root"
        );
        let mut i = if let Some(n) = from {
            svc::discover()?
                .into_iter()
                .nth(n.checked_sub(1).context("--from starts at 1")?)
                .context("unknown discovery index")?
        } else if let Some(root) = &self.root {
            let config = self
                .config
                .clone()
                .or_else(|| {
                    self.savedatafolder
                        .as_ref()
                        .map(|p| p.join("Config/ModsConfig.xml"))
                })
                .context("--root requires --config or --savedatafolder")?;
            svc::instance(abs(root)?, abs(&config)?, None)
        } else {
            svc::resolve_instance(self.instance.as_deref())?
        };
        if let Some(folder) = &self.savedatafolder {
            ensure!(self.config.is_none(), "choose --config or --savedatafolder");
            let folder = abs(folder)?;
            let dir = svc::find(&folder, "Config").unwrap_or_else(|| folder.join("Config"));
            i.config =
                svc::find(&dir, "ModsConfig.xml").unwrap_or_else(|| dir.join("ModsConfig.xml"));
            i.log = Some(folder.join("Player.log"));
        }
        if let Some(config) = &self.config {
            i.config = abs(config)?;
            i.log = i
                .config
                .parent()
                .and_then(Path::parent)
                .map(|d| d.join("Player.log"));
        }
        if let Some(workshop) = &self.workshop {
            i.workshop = Some(abs(workshop)?)
        }
        if let Some(mode) = self.launcher {
            i.launcher = match mode {
                Mode::Direct => Launcher::Direct,
                Mode::Steam => Launcher::Steam,
                Mode::Flatpak => Launcher::Flatpak,
            }
        }
        if !self.wrapper.is_empty() {
            i.wrapper = self.wrapper.clone()
        }
        Ok(i)
    }
}
pub fn discover() -> Result<Output> {
    let rows = svc::discover()?
        .into_iter()
        .enumerate()
        .map(|(n, i)| {
            let mut v = json!(i);
            v["index"] = json!(n + 1);
            v
        })
        .collect::<Vec<_>>();
    Ok(Output::new(json!(rows)))
}
pub fn manage(o: &Options, command: Instance) -> Result<Output> {
    if matches!(command, Instance::Discover) {
        return discover();
    }
    let mut reg = svc::Registry::load()?;
    let value = match command {
        Instance::Discover => unreachable!(),
        Instance::List => return Ok(Output::new(json!(reg))),
        Instance::Show { name } => {
            return Ok(Output::new(json!(if let Some(key) = name {
                reg.named(&key)?
            } else {
                o.resolve(None)?
            })));
        }
        Instance::Add {
            name,
            from,
            default,
        } => {
            ensure!(
                !name.trim().is_empty() && !reg.instances.contains_key(&name),
                "invalid or existing name"
            );
            let i = o.resolve(from)?;
            ensure!(
                i.root.is_dir() && i.config.is_file(),
                "missing game root or ModsConfig.xml"
            );
            let data = json!({"name":name,"instance":i});
            if default {
                reg.default = Some(name.clone())
            }
            reg.instances.insert(name, i);
            data
        }
        Instance::Use { name } => {
            reg.named(&name)?;
            reg.default = Some(name);
            json!({"default":reg.default})
        }
        Instance::Remove { name } => {
            reg.instances.remove(&name).context("unknown instance")?;
            if reg.default.as_ref() == Some(&name) {
                reg.default = None
            }
            json!({"removed":name})
        }
    };
    reg.persist()?;
    Ok(Output::new(value))
}
pub fn doctor(o: &Options) -> Result<Output> {
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let roots = svc::linux::steam_roots(&home)
        .into_iter()
        .map(|(path, flatpak)| json!({"path":path,"exists":path.is_dir(),"flatpak":flatpak}))
        .collect::<Vec<_>>();
    let todds = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .map(|p| p.join("todds"))
        .find(|p| p.is_file());
    let mut out =
        Output::new(json!({"steam_roots":roots,"discovered":svc::discover()?,"todds":todds}));
    if todds.is_none() {
        out.warnings.push("未找到可选的 todds".into())
    }
    let i = match o.resolve(None) {
        Ok(i) => i,
        Err(e) => {
            out.code = 2;
            out.warnings.push(e.to_string());
            return Ok(out);
        }
    };
    let writable = fs::OpenOptions::new().write(true).open(&i.config).is_ok();
    let directory_writable = i
        .config
        .parent()
        .is_some_and(|p| tempfile::NamedTempFile::new_in(p).is_ok());
    let valid = fs::read_to_string(&i.config)
        .map_err(anyhow::Error::from)
        .and_then(|s| svc::check_config(&s));
    if let Err(e) = &valid {
        out.warnings.push(format!("ModsConfig.xml · {e}"));
        out.code = 1
    }
    if let Err(e) = svc::linux::save_directory(&i) {
        out.code = 1;
        out.warnings.push(e.to_string());
    }
    if !writable || !directory_writable {
        out.warnings.push("游戏配置或目录不可写".into())
    }
    if !i.root.is_dir() {
        out.code = 1;
        out.warnings.push("游戏根目录不存在".into())
    }
    if i.workshop.as_ref().is_some_and(|p| !p.is_dir()) {
        out.warnings.push("Workshop 目录不存在".into())
    }
    if i.launcher == Launcher::Direct && !i.executable.as_ref().is_some_and(|p| p.is_file()) {
        out.warnings.push("未找到游戏可执行文件".into())
    }
    out.data["selected"] = json!(i);
    out.data["checks"] = json!({
        "readable": fs::File::open(&i.config).is_ok(),
        "config_valid": valid.is_ok(),
        "config_writable": writable,
        "directory_writable": directory_writable,
        "backups": svc::backups(&i)?.len()
    });
    Ok(out)
}
