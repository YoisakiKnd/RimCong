//! Keyboard-first terminal workspace, sharing all game operations with the desktop.
#[cfg(test)]
mod tests;
mod view;
const HELP: &str = concat!(
    "快捷键\n",
    "j/k 或 ↑↓ 移动    Tab / Shift+Tab 切换栏\n",
    "Space / Enter 启停    J/K 调整已启用顺序\n",
    "/ 搜索，Enter 确认，Esc 清除    s 排序预览    w 保存\n",
    "p 方案    e 提取存档    d 诊断    r 重扫    l 启动\n",
    "q 退出    Esc 返回"
);
use anyhow::{Context, Result, ensure};
use crossterm::event::{self, Event, KeyCode as Key, KeyEvent, KeyEventKind, KeyModifiers as Mod};
use rimcong_domain::{InstanceConfig, PackageId};
use rimcong_service::{AppCommand, AppEvent, Session};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Browse,
    Search,
    Extract,
    Profiles,
    NewProfile,
    Notes,
    Quit,
    Reload,
}
struct Workspace {
    session: Session,
    original: Vec<PackageId>,
    names: HashMap<PackageId, usize>,
    rows: [Vec<PackageId>; 2],
    cursor: [usize; 2],
    pane: usize,
    last: usize,
    mode: Mode,
    input: String,
    query: String,
    profiles: Vec<String>,
    profile: usize,
    notes: String,
    scroll: u16,
    status: String,
    color: bool,
    strict: bool,
}
impl Workspace {
    fn new(i: Option<InstanceConfig>, color: bool, strict: bool) -> Result<Self> {
        let session = if let Some(i) = i {
            Session::open(i)?
        } else {
            Session::demo()?
        };
        let mut app = Self {
            original: session.active.clone(),
            session,
            names: HashMap::new(),
            rows: Default::default(),
            cursor: [0, 0],
            pane: 0,
            last: 0,
            mode: Mode::Browse,
            input: String::new(),
            query: String::new(),
            profiles: vec![],
            profile: 0,
            notes: String::new(),
            scroll: 0,
            status: "按 ? 查看快捷键".into(),
            color,
            strict,
        };
        app.names = app
            .session
            .mods
            .iter()
            .enumerate()
            .map(|(idx, m)| (m.id.clone(), idx))
            .collect();
        app.refresh()?;
        Ok(app)
    }
    fn dirty(&self) -> bool {
        self.session.active != self.original
    }
    fn refresh(&mut self) -> Result<()> {
        let filter = if self.query.trim().is_empty() {
            None
        } else {
            Some(
                self.session
                    .search(&self.query)?
                    .into_iter()
                    .collect::<HashSet<_>>(),
            )
        };
        let visible = |key: &PackageId| filter.as_ref().is_none_or(|f| f.contains(key));
        let active: HashSet<_> = self.session.active.iter().collect();
        self.rows[0] = self
            .session
            .mods
            .iter()
            .filter(|m| !active.contains(&m.id) && visible(&m.id))
            .map(|m| m.id.clone())
            .collect();
        self.rows[1] = self
            .session
            .active
            .iter()
            .filter(|key| visible(key))
            .cloned()
            .collect();
        for (cursor, rows) in self.cursor.iter_mut().zip(&self.rows) {
            *cursor = (*cursor).min(rows.len().saturating_sub(1))
        }
        Ok(())
    }
    fn selected(&self) -> Option<&PackageId> {
        self.rows[self.last].get(self.cursor[self.last])
    }
    fn show(&mut self, text: String) {
        self.notes = text;
        self.scroll = 0;
        self.mode = Mode::Notes;
    }
    fn focus(&mut self, pane: usize) {
        self.pane = pane;
        self.scroll = 0;
        if pane < 2 {
            self.last = pane
        }
    }
    fn prompt(&mut self, mode: Mode) {
        self.mode = mode;
        self.input.clear()
    }
    fn reload(&mut self) -> Result<()> {
        if self.session.instance.is_none() {
            self.session.active.clone_from(&self.original);
            self.refresh()?;
            self.mode = Mode::Browse;
            self.status = "演示模式保留内存方案".into()
        } else {
            *self = Self::new(self.session.instance.clone(), self.color, self.strict)?;
        }
        Ok(())
    }
    fn switch_profile(&mut self) -> Result<()> {
        self.profiles = self.session.profiles()?;
        self.profile = 0;
        self.mode = Mode::Profiles;
        Ok(())
    }
    fn input_key(&mut self, key: Key) -> Result<()> {
        match key {
            Key::Esc => self.mode = Mode::Browse,
            Key::Char(c) if !c.is_control() => self.input.push(c),
            Key::Backspace => {
                self.input.pop();
            }
            Key::Enter => {
                let mode = self.mode;
                self.mode = Mode::Browse;
                match mode {
                    Mode::Search => {
                        self.query = self.input.clone();
                        self.cursor = [0, 0];
                        self.focus(self.last);
                        self.refresh()?
                    }
                    Mode::Extract => {
                        self.session.handle(AppCommand::ExtractProfileFromSave(
                            self.input.clone().into(),
                        ))?;
                        self.focus(1);
                        self.refresh()?;
                        self.status = "已提取到内存，w 保存".into()
                    }
                    Mode::NewProfile => {
                        self.session.save_profile(&self.input)?;
                        self.switch_profile()?
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn key(&mut self, event: KeyEvent) -> Result<bool> {
        use Key::*;
        let key = event.code;
        if event.modifiers.contains(Mod::CONTROL) && key == Char('c') {
            if !self.dirty() {
                return Ok(true);
            }
            self.mode = Mode::Quit;
            return Ok(false);
        }
        if key == Esc && self.mode != Mode::Browse {
            self.mode = Mode::Browse;
            self.scroll = 0;
            return Ok(false);
        }
        match self.mode {
            Mode::Search | Mode::Extract | Mode::NewProfile => self.input_key(key)?,
            Mode::Quit | Mode::Reload => {
                if key == Char('y') {
                    if self.mode == Mode::Quit {
                        return Ok(true);
                    }
                    self.reload()?
                } else {
                    self.mode = Mode::Browse
                }
            }
            Mode::Notes => match key {
                Down | Char('j') => self.scroll = self.scroll.saturating_add(1),
                Up | Char('k') => self.scroll = self.scroll.saturating_sub(1),
                _ => {
                    self.mode = Mode::Browse;
                    self.scroll = 0;
                }
            },
            Mode::Profiles => match key {
                Down | Char('j') => {
                    self.profile = (self.profile + 1).min(self.profiles.len().saturating_sub(1))
                }
                Up | Char('k') => self.profile = self.profile.saturating_sub(1),
                Char('n') => self.prompt(Mode::NewProfile),
                Enter | Char('d') => {
                    let name = self.profiles.get(self.profile).context("按 n 新建方案")?;
                    let other = self.session.profile(name)?;
                    if key == Enter {
                        self.session.active = other.active;
                        self.refresh()?;
                        self.mode = Mode::Browse;
                        self.status = "已应用到内存，w 保存".into()
                    } else {
                        let diff = self.session.diff(&other);
                        self.show(format!(
                            "方案 {name} · {} 项变化\n{}",
                            diff.len(),
                            diff.join("\n")
                        ))
                    }
                }
                _ => {}
            },
            Mode::Browse => match key {
                Char('q') => {
                    if !self.dirty() {
                        return Ok(true);
                    }
                    self.mode = Mode::Quit
                }
                Char('r') => {
                    if self.dirty() {
                        self.mode = Mode::Reload
                    } else {
                        self.reload()?
                    }
                }
                Tab => self.focus((self.pane + 1) % 3),
                BackTab => self.focus((self.pane + 2) % 3),
                Up | Down | Char('j' | 'k') => {
                    let down = matches!(key, Down | Char('j'));
                    if self.pane == 2 {
                        self.scroll = self.scroll.saturating_add_signed(if down { 1 } else { -1 })
                    } else {
                        let j = &mut self.cursor[self.pane];
                        *j = j
                            .saturating_add_signed(if down { 1 } else { -1 })
                            .min(self.rows[self.pane].len().saturating_sub(1))
                    }
                }
                Char('J' | 'K') => {
                    ensure!(self.pane == 1, "请先切换到已启用栏");
                    let j = self.cursor[1];
                    let to = j.saturating_add_signed(if key == Char('J') { 1 } else { -1 });
                    if let (Some(a), Some(b)) = (self.rows[1].get(j), self.rows[1].get(to)) {
                        self.session
                            .handle(AppCommand::Move(a.clone(), b.clone()))?;
                        self.cursor[1] = to;
                        self.refresh()?
                    }
                }
                Char(' ') | Enter => {
                    let id = self.selected().context("当前列表为空")?.clone();
                    self.session.handle(AppCommand::Toggle(id))?;
                    self.refresh()?
                }
                Char('/') => self.prompt(Mode::Search),
                Esc => {
                    self.query.clear();
                    self.refresh()?
                }
                Char('s') => {
                    let old = self.session.active.clone();
                    self.session.sort()?;
                    let diff = Session::diff_ids(&old, &self.session.current());
                    self.refresh()?;
                    self.show(format!(
                        "排序预览 · {} 项变化 · Esc 返回，w 保存\n{}",
                        diff.len(),
                        diff.join("\n")
                    ))
                }
                Char('d') => {
                    let mut messages = self.session.warnings.clone();
                    messages.extend(self.session.report().warnings);
                    self.show(format!(
                        "诊断 · {} 项\n{}",
                        messages.len(),
                        messages.join("\n")
                    ))
                }
                Char('p') => self.switch_profile()?,
                Char('e') => self.prompt(Mode::Extract),
                Char('w') => {
                    self.session.save_checked(self.strict)?;
                    self.original = self.session.active.clone();
                    self.status = "已保存 ModsConfig.xml".into()
                }
                Char('l') => {
                    if let AppEvent::Message(message) =
                        self.session.handle(AppCommand::LaunchGame)?
                    {
                        self.status = message
                    }
                }
                Char('?') => self.show(HELP.into()),
                _ => {}
            },
        };
        Ok(false)
    }
}
pub fn run(instance: Option<InstanceConfig>, no_color: bool, strict: bool) -> Result<()> {
    let mut app = Workspace::new(
        instance,
        !no_color && std::env::var_os("NO_COLOR").is_none(),
        strict,
    )?;
    let mut terminal = ratatui::try_init()?;
    let result = (|| -> Result<()> {
        loop {
            terminal.draw(|frame| app.draw(frame))?;
            if let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                match app.key(key) {
                    Ok(true) => break,
                    Ok(false) => {}
                    Err(e) => {
                        app.mode = Mode::Browse;
                        app.status = format!("{e:#}")
                    }
                }
            }
        }
        Ok(())
    })();
    ratatui::restore();
    result
}
