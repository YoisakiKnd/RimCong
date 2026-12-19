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
    Undo,
    Redo,
    SaveStrict,
    SetEnabled(Vec<PackageId>, bool),
    CompleteDependencies,
    Inspect(PackageId),
    PreviewSort,
    PreviewChanges,
    CompareSave(PathBuf),
    CompareBackup(String),
    RestoreBackup(String),
    ExportProfile(String, PathBuf),
    ImportProfile(String, PathBuf),
    DeleteProfile(String),
    CompareProfiles(String, String),
    EditRule(PackageId, PackageId, RuleChange),
    ImportRules(PathBuf),
    LaunchPreview,
    Discover,
    Switch(String),
    Register(String, PathBuf, PathBuf, Option<PathBuf>),
    Favorite(PackageId),
    Preferences(bool, bool),
    Download(String),
    Install(Archive),
    Collection(String),
    Unregister(String),
    SetDefault(String),
    Organize(Vec<PackageId>, Action),
    Stage(Vec<PackageId>, bool),
    ReadList(Input),
    StoreList(String, Profile),
    ApplyList(Profile),
    ExportList(Format, String, Option<PathBuf>),
    AnalyzeLog(PathBuf),
    Textures(Option<bool>),
}
#[derive(Default)]
pub(crate) struct History {
    undo: std::collections::VecDeque<Edit>,
    redo: Vec<Edit>,
}
#[derive(Clone, PartialEq)]
struct Edit {
    active: Vec<PackageId>,
    staged: HashSet<PackageId>,
}
#[derive(Clone, Default)]
pub struct Snapshot {
    pub organization: Arc<Organization>,
    pub staged: HashSet<PackageId>,
    pub preferences: (bool, bool),
    pub undo: usize,
    pub redo: usize,
    pub blocked: bool,
    pub explanation: Vec<String>,
    pub rules: Vec<(PackageId, PackageId)>,
    pub community_count: usize,
    pub backups: Vec<String>,
    pub instance: Option<InstanceConfig>,
    pub favorites: HashSet<PackageId>,
    pub hits: usize,
    pub mods: Arc<Vec<ModRecord>>,
    pub active: Vec<PackageId>,
    pub warnings: Vec<String>,
    pub profiles: Vec<String>,
    pub label: String,
    pub version: String,
    pub config: Option<PathBuf>,
    pub dirty: bool,
    pub notice: String,
}
pub enum AppEvent {
    CatalogUpdated(Arc<Snapshot>),
    Matches(Option<HashSet<PackageId>>),
    Message(String),
    Report(String, Vec<String>),
    Instances(
        Vec<(String, InstanceConfig)>,
        Vec<InstanceConfig>,
        Option<String>,
    ),
    Downloaded(Vec<String>),
    ListPreview(Profile, String, Vec<String>),
    Clipboard(String),
    Collection(Vec<String>),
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
    fn snapshot(&self, notice: String) -> Result<AppEvent> {
        let mut warnings = self.warnings.clone();
        let report = self.report();
        warnings.extend(report.warnings);
        let copies = self
            .instance
            .as_ref()
            .map(backups)
            .transpose()
            .unwrap_or_else(|err| {
                warnings.push(format!("无法读取备份 · {err}"));
                None
            })
            .unwrap_or_default();
        let label = match &self.instance {
            Some(i) => format!(
                "{} · {} 个模组 · {} 条告警 · {}",
                self.version,
                self.mods.len(),
                warnings.len(),
                i.config.display()
            ),
            None => "演示模式 · 未写入游戏 · 2,000 个模组".into(),
        };
        Ok(AppEvent::CatalogUpdated(Arc::new(Snapshot {
            mods: self.mods.clone(),
            preferences: self.store.desktop_settings()?,
            organization: self.organization.clone(),
            staged: self.staged.clone(),
            undo: self.history.undo.len(),
            redo: self.history.redo.len(),
            blocked: report.blocked,
            explanation: report.explanation,
            rules: self.user.edges().to_vec(),
            community_count: self.community.edges().len(),
            instance: self.instance.clone(),
            backups: copies,
            hits: self.hits,
            favorites: self.store.favorites()?,
            version: self.version.clone(),
            config: self.instance.as_ref().map(|i| i.config.clone()),
            active: self.active.clone(),
            profiles: self.store.profiles()?,
            dirty: self.instance.is_some() && parse_config(&self.original)?.active != self.active,
            notice,
            warnings,
            label,
        })))
    }
    pub fn handle(&mut self, c: AppCommand) -> Result<AppEvent> {
        use AppCommand::*;
        let mut notice = String::new();
        let remember = !matches!(c, Undo | Redo | RescanMods | RestoreBackup(_) | Switch(_));
        let before = Edit {
            active: self.active.clone(),
            staged: self.staged.clone(),
        };
        match c {
            AnalyzeLog(path) => return self.analyze_log(&path),
            Textures(mode) => return self.textures(mode),
            Organize(ids, op) => notice = self.organize(ids, op)?,
            Stage(ids, stage) => {
                ensure!(!ids.is_empty(), "请先选择模组");
                if stage {
                    ensure!(
                        !ids.iter().any(|id| id.as_str() == "ludeon.rimworld"),
                        "Core 不能暂存"
                    );
                    self.staged.extend(ids);
                    self.active.retain(|id| !self.staged.contains(id));
                } else {
                    for id in ids {
                        self.staged.remove(&id);
                    }
                }
                notice = format!("本次会话暂存 {} 项", self.staged.len());
            }
            ReadList(src) => {
                let p = self.load_list(src)?;
                let AppEvent::Report(title, lines) =
                    self.comparison(&format!("外部清单 · {} 项", p.active.len()), p.clone())
                else {
                    unreachable!()
                };
                return Ok(AppEvent::ListPreview(p, title, lines));
            }
            StoreList(name, p) => {
                self.store.save_profile(&name, &p)?;
                notice = format!("已导入方案 · {name}");
            }
            ApplyList(p) => {
                self.check_allowed(&p.active)?;
                self.active = p.active;
                notice = "已载入外部清单，保存配置后生效".into();
            }
            ExportList(format, title, path) => {
                let text = self.render_list(format, &title)?;
                if let Some(path) = path {
                    rimcong_storage::save_document(&path, None, text.as_bytes())?;
                    notice = format!("已导出到 {}", path.display());
                } else {
                    return Ok(AppEvent::Clipboard(text));
                }
            }
            Undo => {
                let prev = self.history.undo.pop_back().context("暂无可撤销的操作")?;
                self.history.redo.push(before.clone());
                self.active = prev.active;
                self.staged = prev.staged;
            }
            Redo => {
                let next = self.history.redo.pop().context("暂无可重做的操作")?;
                self.history.undo.push_back(before.clone());
                self.active = next.active;
                self.staged = next.staged;
            }
            Favorite(id) => self.store.toggle_favorite(&id)?,
            Preferences(strict, dense) => {
                self.store.save_desktop_settings(strict, dense)?;
                notice = "偏好已保存到当前实例".into();
            }
            Install(source) => {
                return Ok(AppEvent::Message(sources::install(
                    &self.real()?.root,
                    &self.version,
                    &self.mods,
                    source,
                )?));
            }
            Collection(raw) => return sources::collection(&raw),
            Download(raw) => return Ok(AppEvent::Downloaded(workshop::run(&raw)?)),
            Unregister(name) => return change_registry(&name, true),
            SetDefault(name) => return change_registry(&name, false),
            Inspect(id) => {
                return Ok(AppEvent::Report(
                    format!("依赖树 · {id}"),
                    self.dependency_tree(&id),
                ));
            }
            CompleteDependencies => {
                let catalog: HashMap<_, _> = self.mods.iter().map(|m| (&m.id, m)).collect();
                let mut enabled: HashSet<_> = self.active.iter().cloned().collect();
                let mut pending = self.active.clone();
                let mut added = vec![];
                let mut missing = vec![];
                while let Some(id) = pending.pop() {
                    if let Some(m) = catalog.get(&id) {
                        for dep in &m.requires {
                            if enabled.insert(dep.clone()) {
                                if catalog.contains_key(dep) {
                                    pending.push(dep.clone());
                                    added.push(dep.clone())
                                } else {
                                    missing.push(dep.to_string())
                                }
                            }
                        }
                    }
                }
                notice = format!(
                    "已补齐 {} 个前置，仍缺 {} 个 · 请检查排序",
                    added.len(),
                    missing.len()
                );
                self.check_allowed(&added)?;
                self.active.extend(added);
            }
            SetEnabled(ids, enable) => {
                if enable {
                    self.check_allowed(&ids)?;
                    let mut seen: HashSet<_> = self.active.iter().cloned().collect();
                    let installed: HashSet<_> = self.mods.iter().map(|m| &m.id).collect();
                    self.active.extend(
                        ids.into_iter()
                            .filter(|id| installed.contains(id) && seen.insert(id.clone())),
                    );
                } else {
                    let remove: HashSet<_> = ids.into_iter().collect();
                    self.active
                        .retain(|id| id.as_str() == "ludeon.rimworld" || !remove.contains(id));
                }
                notice = format!(
                    "已调整 {} 项，保留 Core",
                    before.active.len().abs_diff(self.active.len())
                );
            }
            PreviewChanges => {
                let disk = parse_config(&self.original).context("没有磁盘配置")?;
                return Ok(AppEvent::Report(
                    "磁盘配置 → 当前编辑".into(),
                    Self::diff_ids(&disk.active, &self.current()),
                ));
            }
            PreviewSort => {
                let r = self.report();
                ensure!(!r.blocked, "无法排序 · {}", r.warnings.join(" / "));
                return Ok(self.comparison(
                    "自动排序预览",
                    Profile {
                        active: r.ordered,
                        ..self.current()
                    },
                ));
            }
            CompareSave(path) => return Ok(self.comparison("存档对比", extract(&path)?)),
            CompareBackup(id) => {
                return Ok(
                    self.comparison("备份对比", parse_config(&backup_xml(self.real()?, &id)?)?)
                );
            }
            RestoreBackup(id) => {
                let i = self.real()?;
                ensure!(
                    parse_config(&self.original)?.active == self.active,
                    "请先保存或撤销编辑"
                );
                let xml = backup_xml(i, &id)?;
                let profile = parse_config(&xml)?;
                self.check_allowed(&profile.active)?;
                atomic_write(&i.config, self.original.as_bytes(), xml.as_bytes())?;
                self.active = profile.active;
                self.original = xml;
                self.history = History::default();
                notice = "已恢复配置，原文件已备份".into();
            }
            ExportProfile(name, path) => {
                self.export_profile(&name, &path)?;
                notice = format!("已导出到 {}", path.display());
            }
            ImportProfile(name, path) => {
                self.import_profile(&name, &path)?;
                notice = format!("已导入方案 · {name}");
            }
            DeleteProfile(name) => {
                self.delete_profile(&name)?;
                notice = format!("已删除方案 · {name}");
            }
            CompareProfiles(a, b) => {
                return Ok(AppEvent::Report(
                    format!("{a} → {b}"),
                    Self::diff_ids(&self.profile(&a)?.active, &self.profile(&b)?),
                ));
            }
            EditRule(a, b, change) => {
                edit_rule(self.real()?, &a, &b, change)?;
                self.reload_rules()?;
                notice = "已更新用户规则 · 可预览排序结果".into();
            }
            ImportRules(dir) => {
                let names = import_rules(self.real()?, &dir)?;
                self.reload_rules()?;
                notice = format!("已导入 {}", names.join("、"));
            }
            LaunchPreview => {
                let cmd = launch(self.real()?, &[])?;
                return Ok(AppEvent::Report(
                    "启动预览 · 未启动游戏".into(),
                    vec![format!("{cmd:?}")],
                ));
            }
            Discover => return installations(),
            Register(name, root, config, workshop) => {
                return register(name, root, config, workshop);
            }
            Switch(name) => {
                ensure!(
                    self.instance.is_none() || parse_config(&self.original)?.active == self.active,
                    "请先保存或撤销编辑"
                );
                *self = Session::open(Registry::load()?.named(&name)?)?;
                notice = format!("已切换到 {name}");
            }
            RescanMods => {
                *self = match self.instance.clone() {
                    Some(i) => Self::open(i)?,
                    None => Self::demo()?,
                };
                notice = "已重新扫描".into();
            }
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
                    self.check_allowed(std::slice::from_ref(&id))?;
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
            AutoSort => {
                let before = self.active.clone();
                self.sort()?;
                notice = if self.active == before {
                    "顺序无需调整"
                } else {
                    "已自动排序，保存后生效"
                }
                .into();
            }
            SaveModsConfig | SaveStrict => {
                self.save_checked(matches!(c, SaveStrict))?;
                notice = "已保存 ModsConfig.xml".into();
            }
            SaveProfile(name) => {
                self.save_profile(&name)?;
                notice = format!("已保存方案 · {name}");
            }
            ApplyProfile(name) => {
                let p = self.profile(&name)?;
                self.check_allowed(&p.active)?;
                self.active = p.active;
                notice = format!("已应用到内存 · {name}");
            }
            DiffProfile(name) => {
                return Ok(self.comparison(&format!("方案 · {name}"), self.profile(&name)?));
            }
            ExtractProfileFromSave(path) => {
                let p = extract(&path)?;
                self.check_allowed(&p.active)?;
                self.active = p.active;
                notice = format!("已提取 {} 个启用项，保存后生效", self.active.len());
            }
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
        for id in &self.active {
            self.staged.remove(id);
        }
        if remember && (before.active != self.active || before.staged != self.staged) {
            if self.history.undo.len() >= 50 {
                self.history.undo.pop_front();
            }
            self.history.undo.push_back(before);
            self.history.redo.clear();
        }
        self.snapshot(notice)
    }
    fn real(&self) -> Result<&InstanceConfig> {
        self.instance.as_ref().context("请先打开游戏实例")
    }
    fn reload_rules(&mut self) -> Result<()> {
        let dir = self
            .real()?
            .config
            .parent()
            .context("缺少配置目录")?
            .join(".rimcong");
        let user = rules(&dir.join("userRules.json"))?;
        let community = rules(&dir.join("communityRules.json"))?;
        self.user = user;
        self.community = community;
        Ok(())
    }
    fn comparison(&self, title: &str, other: Profile) -> AppEvent {
        let installed: HashSet<_> = self.mods.iter().map(|m| &m.id).collect();
        let mut lines: Vec<_> = other
            .active
            .iter()
            .filter(|id| !installed.contains(id))
            .map(|id| format!("未安装 · {id}"))
            .collect();
        let diff = self.diff(&other);
        let title = format!("{title} · {} 项变化 · {} 项缺失", diff.len(), lines.len());
        if !other.version.is_empty() && major_minor(&other.version) != self.version {
            lines.insert(
                0,
                format!("版本不同 · 当前 {} / 目标 {}", self.version, other.version),
            );
        }
        lines.extend(diff);
        AppEvent::Report(title, lines)
    }
}
fn register(
    name: String,
    root: PathBuf,
    config: PathBuf,
    workshop: Option<PathBuf>,
) -> Result<AppEvent> {
    let mut reg = Registry::load()?;
    let key = name.trim();
    ensure!(
        !key.is_empty() && !reg.instances.contains_key(key),
        "名称为空或已被使用"
    );
    ensure!(
        root.is_absolute()
            && root.join("Data").is_dir()
            && config.is_absolute()
            && config.is_file(),
        "请检查游戏根目录和配置文件的绝对路径"
    );
    ensure!(
        workshop
            .as_ref()
            .is_none_or(|p| p.is_absolute() && p.is_dir()),
        "请检查工坊目录"
    );
    parse_config(&fs::read_to_string(&config)?)?;
    let mut i = discover()?
        .into_iter()
        .find(|i| i.root == root)
        .unwrap_or_else(|| instance(root, config.clone(), workshop.clone()));
    i.config = config;
    i.workshop = workshop;
    reg.instances.insert(key.into(), i);
    reg.persist()?;
    installations()
}
fn change_registry(name: &str, remove: bool) -> Result<AppEvent> {
    let mut reg = Registry::load()?;
    reg.named(name)?;
    if remove {
        reg.instances.remove(name);
        if reg.default.as_deref() == Some(name) {
            reg.default = None;
        }
    } else {
        reg.default = Some(name.into());
    }
    reg.persist()?;
    installations()
}
fn installations() -> Result<AppEvent> {
    let reg = Registry::load()?;
    Ok(AppEvent::Instances(
        reg.instances.into_iter().collect(),
        discover()?,
        reg.default,
    ))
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
                let mut session: Option<Session> = None;
                let mut download: Option<std::thread::JoinHandle<()>> = None;
                while let Some(command) = rx.recv().await {
                    let result = match (&mut session, command) {
                        (_, AppCommand::Discover) => installations(),
                        (Some(s), cmd @ (AppCommand::Install(_) | AppCommand::Collection(_))) => {
                            if download.as_ref().is_some_and(|job| !job.is_finished()) {
                                Ok(AppEvent::Message("请等待当前下载任务完成".into()))
                            } else {
                                let result = out.clone();
                                let root = s.instance.as_ref().map(|i| i.root.clone());
                                let version = s.version.clone();
                                let mods = s.mods.clone();
                                download = Some(std::thread::spawn(move || {
                                    let event = match cmd {
                                        AppCommand::Install(source) => root
                                            .context("需要真实例")
                                            .and_then(|dir| {
                                                sources::install(&dir, &version, &mods, source)
                                            })
                                            .map(AppEvent::Message),
                                        AppCommand::Collection(raw) => sources::collection(&raw),
                                        _ => unreachable!(),
                                    };
                                    let _ = result.send(event.unwrap_or_else(|err| {
                                        AppEvent::Message(format!("{err:#}"))
                                    }));
                                }));
                                Ok(AppEvent::Message("已提交后台任务".into()))
                            }
                        }
                        (_, AppCommand::Download(raw)) => {
                            if download.as_ref().is_some_and(|job| !job.is_finished()) {
                                Ok(AppEvent::Message("下载任务仍在执行".into()))
                            } else {
                                let result = out.clone();
                                download = Some(std::thread::spawn(move || {
                                    let lines = workshop::run(&raw)
                                        .unwrap_or_else(|err| vec![format!("{err:#}")]);
                                    let _ = result.send(AppEvent::Downloaded(lines));
                                }));
                                Ok(AppEvent::Message("已提交 SteamCMD 任务，可继续编辑".into()))
                            }
                        }
                        (_, AppCommand::Unregister(name)) => change_registry(&name, true),
                        (_, AppCommand::SetDefault(name)) => change_registry(&name, false),
                        (None, AppCommand::Switch(name)) => Registry::load()
                            .and_then(|r| r.named(&name))
                            .and_then(Session::open)
                            .and_then(|s| {
                                let event = s.snapshot(String::new())?;
                                session = Some(s);
                                Ok(event)
                            }),
                        (_, AppCommand::Register(name, root, config, workshop)) => {
                            register(name, root, config, workshop)
                        }
                        (None, AppCommand::RescanMods) => init().and_then(|s| {
                            let event = s.snapshot(String::new())?;
                            session = Some(s);
                            Ok(event)
                        }),
                        (None, _) => Err(anyhow::anyhow!("请先在设置中选择实例")),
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
