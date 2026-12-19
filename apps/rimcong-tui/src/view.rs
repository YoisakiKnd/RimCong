use super::*;
use ratatui::{
    Frame,
    layout::{
        Constraint::{Length, Min, Percentage},
        Layout, Rect,
    },
    style::{Color, Modifier, Style},
    widgets::{Block, List, ListItem, ListState, Paragraph, Wrap},
};

impl Workspace {
    fn accent(&self) -> Style {
        let s = Style::default().add_modifier(Modifier::BOLD);
        if self.color { s.fg(Color::Cyan) } else { s }
    }
    fn panel(&self, title: String, pane: usize) -> Block<'static> {
        let block = Block::bordered().title(title);
        if self.pane == pane {
            block.border_style(self.accent())
        } else {
            block
        }
    }
    fn list(&self, f: &mut Frame, area: Rect, pane: usize) {
        let rows = &self.rows[pane];
        let cursor = self.cursor[pane];
        let top = cursor.saturating_sub(usize::from(area.height.saturating_sub(3)));
        let items = rows
            .iter()
            .enumerate()
            .skip(top)
            .take(area.height.into())
            .map(|(i, id)| {
                let label = self
                    .names
                    .get(id)
                    .map(|idx| self.session.mods[*idx].name.as_str())
                    .unwrap_or("[缺失]");
                ListItem::new(format!("{} {label}  {id}", i + 1))
            });
        let name = if pane == 0 { "可用" } else { "已启用" };
        let block = self.panel(format!(" {name} · {} ", rows.len()), pane);
        let list = List::new(items)
            .block(block)
            .highlight_symbol("› ")
            .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
        let mut state =
            ListState::default().with_selected((pane == self.last).then_some(cursor - top));
        f.render_stateful_widget(list, area, &mut state)
    }
    fn details(&self, f: &mut Frame, area: Rect) {
        let mut text = String::new();
        if let Some(id) = self.selected() {
            text = id.to_string();
            if let Some(idx) = self.names.get(id) {
                let m = &self.session.mods[*idx];
                text = format!(
                    "{}\n{id}\n{}\n{:?} · {}\n\n依赖\n{}\n\n{}",
                    m.name,
                    m.author,
                    m.source,
                    m.supported.join(" / "),
                    self.session.dependency_tree(id).join("\n"),
                    m.path.display()
                )
            }
        }
        f.render_widget(
            Paragraph::new(text)
                .wrap(Wrap { trim: false })
                .scroll((if self.pane == 2 { self.scroll } else { 0 }, 0))
                .block(self.panel(" 详情 ".into(), 2)),
            area,
        )
    }
    pub(super) fn draw(&self, f: &mut Frame) {
        let area = f.area();
        let [header, body, status, hints] =
            Layout::vertical([Length(1), Min(1), Length(1), Length(1)]).areas(area);
        let mode = if self.session.instance.is_none() {
            "DEMO"
        } else {
            "RimWorld"
        };
        let dirty = if self.dirty() { " *" } else { "" };
        f.render_widget(
            Paragraph::new(format!(
                " RimCong · {mode}{dirty}   {}/{}   /{}",
                self.session.active.len(),
                self.session.mods.len(),
                self.query
            ))
            .style(self.accent()),
            header,
        );
        match self.mode {
            Mode::Profiles => {
                let mut state = ListState::default().with_selected(Some(self.profile));
                let list = List::new(self.profiles.iter().cloned())
                    .block(Block::bordered().title(" 方案 · Enter 应用  d 对比  n 新建  Esc 返回 "))
                    .highlight_symbol("› ")
                    .highlight_style(self.accent());
                f.render_stateful_widget(list, body, &mut state)
            }
            Mode::Notes => f.render_widget(
                Paragraph::new(self.notes.as_str())
                    .wrap(Wrap { trim: false })
                    .scroll((self.scroll, 0))
                    .block(Block::bordered().title(" j/k 滚动 · Esc 返回 ")),
                body,
            ),
            _ if area.width >= 110 => {
                let [left, right, info] =
                    Layout::horizontal([Percentage(34), Percentage(34), Percentage(32)])
                        .areas(body);
                self.list(f, left, 0);
                self.list(f, right, 1);
                self.details(f, info)
            }
            _ if self.pane == 2 => self.details(f, body),
            _ if area.width < 72 => self.list(f, body, self.pane),
            _ => {
                let [left, right] =
                    Layout::horizontal([Percentage(50), Percentage(50)]).areas(body);
                self.list(f, left, 0);
                self.list(f, right, 1)
            }
        }
        let prompt = match self.mode {
            Mode::Search => format!("搜索 / {}▏", self.input),
            Mode::Extract => format!(".rws 路径 > {}▏", self.input),
            Mode::NewProfile => format!("方案名（同名覆盖） > {}▏", self.input),
            Mode::Quit => "放弃编辑并退出？ y / n".into(),
            Mode::Reload => "放弃编辑并重扫？ y / n".into(),
            _ => self.status.clone(),
        };
        f.render_widget(Paragraph::new(prompt).style(self.accent()), status);
        f.render_widget(
            Paragraph::new(
                "? 帮助  Tab 切栏  j/k 移动  Space 启停  / 搜索  s 排序  w 保存  q 退出",
            ),
            hints,
        );
    }
}
