use super::*;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
#[derive(Debug, Clone)]
pub enum AppCommand {
    RescanMods,
    Search(String),
    Toggle(PackageId),
    Move(PackageId, PackageId),
    AutoSort,
    SaveModsConfig,
    SaveProfile(String),
    ApplyProfile(String),
    DiffProfile(String),
    ExtractProfileFromSave(PathBuf),
    LaunchGame,
    Reveal(PackageId),
}
#[derive(Clone, Default)]
pub struct Snapshot {
    pub mods: Arc<Vec<ModRecord>>,
    pub active: Vec<PackageId>,
    pub warnings: Vec<String>,
    pub profiles: Vec<String>,
    pub label: String,
}
pub enum AppEvent {
    CatalogUpdated(Arc<Snapshot>),
    Matches(Option<HashSet<PackageId>>),
    Message(String),
}
pub type Sender = UnboundedSender<AppCommand>;

fn open() -> Result<Session> {
    let path = |name: &str| std::env::var_os(name).map(PathBuf::from);
    if path("RIMCONG_DEMO").is_some() {
        return Session::demo();
    }
    if let Some(root) = path("RIMCONG_ROOT") {
        return Session::open(instance(
            root,
            path("RIMCONG_CONFIG").context("请设置 RIMCONG_CONFIG")?,
            path("RIMCONG_WORKSHOP"),
        ));
    }
    let registry = Registry::load()?;
    if std::env::var_os("RIMCONG_INSTANCE").is_none()
        && registry.default.is_none()
        && discover()?.is_empty()
    {
        return Session::demo();
    }
    Session::open(resolve_instance(None)?)
}
impl Session {
    fn snapshot(&self) -> Result<AppEvent> {
        let mut warnings = self.warnings.clone();
        warnings.extend(self.report().warnings);
        let label = match &self.instance {
            Some(i) => format!(
                "{} · 缓存 {} · {}",
                self.version,
                self.hits,
                i.root.display()
            ),
            None => "演示模式 · 未写入游戏 · 2,000 个模组".into(),
        };
        Ok(AppEvent::CatalogUpdated(Arc::new(Snapshot {
            mods: self.mods.clone(),
            active: self.active.clone(),
            profiles: self.store.profiles()?,
            warnings,
            label,
        })))
    }
    pub fn handle(&mut self, c: AppCommand) -> Result<AppEvent> {
        use AppCommand::*;
        match c {
            RescanMods => *self = open()?,
            Search(q) => {
                return Ok(AppEvent::Matches(if q.trim().is_empty() {
                    None
                } else {
                    Some(self.search(&q)?.into_iter().collect())
                }));
            }
            Toggle(id) => {
                if self.active.contains(&id) {
                    self.active.retain(|v| v != &id)
                } else {
                    self.active.push(id)
                }
            }
            Move(from, to) => {
                let pos = |id: &PackageId| {
                    self.active
                        .iter()
                        .position(|x| x == id)
                        .context("仅能调整已启用模组的顺序")
                };
                let a = pos(&from)?;
                let b = pos(&to)?;
                self.active.remove(a);
                self.active.insert(b, from);
            }
            AutoSort => self.sort()?,
            SaveModsConfig => {
                self.save()?;
                return Ok(AppEvent::Message("已保存 ModsConfig.xml".into()));
            }
            SaveProfile(name) => self.save_profile(&name)?,
            ApplyProfile(name) => self.active = self.profile(&name)?.active,
            DiffProfile(name) => {
                let diff = self.diff(&self.profile(&name)?);
                return Ok(AppEvent::Message(format!(
                    "方案差异 · {} 项\n{}",
                    diff.len(),
                    diff.join("\n")
                )));
            }
            ExtractProfileFromSave(path) => self.active = extract(&path)?.active,
            LaunchGame => {
                let i = self.instance.as_ref().context("演示模式无法启动游戏")?;
                ensure!(
                    parse_config(&self.original)?.active == self.active,
                    "请先保存更改"
                );
                ensure!(
                    fs::read_to_string(&i.config)? == self.original,
                    "请先重新扫描"
                );
                let mut child = Native.spawn_game(i)?;
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                return Ok(AppEvent::Message("已请求启动 RimWorld".into()));
            }
            Reveal(id) => {
                let m = self
                    .mods
                    .iter()
                    .find(|m| m.id == id)
                    .context("未找到模组")?;
                ensure!(!m.path.as_os_str().is_empty(), "演示模式没有文件");
                Native.reveal_path(&m.path)?;
            }
        }
        self.snapshot()
    }
}
/// One owner for SQLite and edits. NSH awaits events on its own executor.
pub fn start() -> (Sender, UnboundedReceiver<AppEvent>) {
    start_with(open)
}

pub fn start_with(init: fn() -> Result<Session>) -> (Sender, UnboundedReceiver<AppEvent>) {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let (out, events) = mpsc::unbounded_channel();
    std::thread::spawn(move || {
        let mut run = || -> Result<()> {
            let runtime = tokio::runtime::Builder::new_current_thread().build()?;
            runtime.block_on(async {
                let mut session = None;
                while let Some(command) = rx.recv().await {
                    let result = match (&mut session, command) {
                        (None, _) | (_, AppCommand::RescanMods) => init().and_then(|s| {
                            let event = s.snapshot()?;
                            session = Some(s);
                            Ok(event)
                        }),
                        (Some(s), c) => s.handle(c),
                    };
                    if out
                        .send(result.unwrap_or_else(|e| AppEvent::Message(format!("{e:#}"))))
                        .is_err()
                    {
                        break;
                    }
                }
                Ok(())
            })
        };
        if let Err(e) = run() {
            let _ = out.send(AppEvent::Message(e.to_string()));
        }
    });
    let _ = tx.send(AppCommand::RescanMods);
    (tx, events)
}
