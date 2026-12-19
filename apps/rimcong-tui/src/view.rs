use super::*;
use ratatui::{
    Frame,
    layout::{
        Constraint::{Length, Min, Percentage},
        Layout, Rect,
    },
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, List, ListItem, ListState, Paragraph, Wrap},
};

impl Workspace {
    fn accent(&self) -> Style {
        let s = Style::default().add_modifier(Modifier::BOLD);
        if self.color {
            s.fg(Color::Rgb(255, 175, 120))
        } else {
            s
        }
    }
    fn muted(&self) -> Style {
        if self.color {
            Style::default().fg(Color::Rgb(146, 165, 192))
        } else {
            Style::default()
        }
    }
    fn selection(&self) -> Style {
        if self.color {
            Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(37, 53, 74))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::REVERSED)
        }
    }
    fn panel(&self, title: String, pane: usize) -> Block<'static> {
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(self.muted())
            .title(title);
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
                    .map(|idx| self.session.mods[*idx].display_name())
                    .unwrap_or("[缺失]");
                let order = if pane == 1 && !self.query.is_empty() {
                    self.session
                        .active
                        .iter()
                        .position(|key| key == id)
                        .unwrap_or(i)
                } else {
                    i
                };
                ListItem::new(Line::from(vec![
                    Span::styled(format!("{:>3}  ", order + 1), self.muted()),
                    Span::raw(label),
                    Span::styled(format!("  {id}"), self.muted()),
                ]))
            });
        let name = if pane == 0 { "未启用" } else { "已启用" };
        let block = self.panel(format!(" {name} · {} ", rows.len()), pane);
        if rows.is_empty() {
            f.render_widget(
                Paragraph::new("  暂无模组")
                    .style(self.muted())
                    .block(block),
                area,
            );
            return;
        }
        let list = List::new(items)
            .block(block)
            .highlight_symbol("› ")
            .highlight_style(self.selection());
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
                    m.display_name(),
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
    fn lists(&self, f: &mut Frame, area: Rect) {
        let [inactive, active] = self.rows.each_ref().map(Vec::len);
        let short = inactive.min(active);
        if short <= 4 && inactive.max(active) > short + 4 && area.height >= 12 {
            let height = Length(short.max(1) as u16 + 2);
            let [upper, lower] = Layout::vertical(if inactive <= active {
                [height, Min(4)]
            } else {
                [Min(4), height]
            })
            .areas(area);
            self.list(f, upper, 0);
            self.list(f, lower, 1);
        } else {
            let [left, right] = Layout::horizontal([Percentage(50), Percentage(50)]).areas(area);
            self.list(f, left, 0);
            self.list(f, right, 1);
        }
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
        let mut segments = vec![
            Span::styled(" RimCong  ", self.accent()),
            Span::styled(format!("{mode}   "), self.muted()),
            Span::raw(format!(
                "启用 {} / {}",
                self.session.active.len(),
                self.session.mods.len()
            )),
        ];
        if self.dirty() {
            segments.push(Span::styled("   ● 未保存", self.accent()));
        }
        if !self.query.is_empty() {
            segments.push(Span::styled(
                format!("   搜索  {}", self.query),
                self.accent(),
            ));
        }
        f.render_widget(Paragraph::new(Line::from(segments)), header);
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
                let [lists, info] =
                    Layout::horizontal([Percentage(68), Percentage(32)]).areas(body);
                self.lists(f, lists);
                self.details(f, info)
            }
            _ if self.pane == 2 => self.details(f, body),
            _ if area.width < 72 => self.list(f, body, self.pane),
            _ => self.lists(f, body),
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
            Paragraph::new(match self.mode {
                Mode::Profiles => " Enter 应用   d 对比   n 新建   Esc 返回",
                Mode::Notes => " j/k 滚动   Esc 返回",
                Mode::Quit | Mode::Reload => " y 确认   n 取消",
                Mode::Search | Mode::Extract | Mode::NewProfile => " Enter 确认   Esc 取消",
                _ if area.width < 72 => " Tab 切栏  / 搜索  ? 帮助  q 退出",
                _ => " ? 帮助  Tab 切栏  j/k 移动  Space 启停  / 搜索  s 排序  w 保存  q 退出",
            })
            .style(self.muted()),
            hints,
        );
    }
}
