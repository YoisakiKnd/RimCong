//! RimCong native desktop workspace.
use nsh_core::{
    drag::{DragEvent, DragValue},
    element::{ImageSrc, desktop::window as app_window, input},
    prelude::*,
};
use rimcong_domain::{InstanceConfig, ModRecord, PackageId, Source};
use rimcong_service::{AppCommand as Cmd, AppEvent, Sender, Snapshot};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
mod widgets;
use widgets::*;
mod exchange;
mod library;
mod organize;
use rimcong_domain::Profile;
use rimcong_service::{Action, Format, Input as ListInput, Note};
mod settings;
mod tools;

#[native_module("rimcong/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Mods,
    Profiles,
    Saves,
    Rules,
    Health,
    Backups,
    Workshop,
    Settings,
}
#[derive(Clone, Copy, PartialEq)]
enum Filter {
    Active,
    Inactive,
    All,
}
#[derive(Clone, Copy, PartialEq, Default)]
enum ScopeFilter {
    #[default]
    Any,
    Favorite,
    Local,
    Workshop,
    Official,
    Warning,
    Staged,
    Excluded,
    Linked,
    Annotated,
}
#[derive(Default, Clone)]
struct Installations {
    default: Option<String>,
    registered: Vec<(String, InstanceConfig)>,
    found: Vec<InstanceConfig>,
}
#[derive(Clone)]
struct Confirmation {
    title: String,
    command: Option<Cmd>,
}
#[derive(Clone, Copy)]
struct State {
    tx: Stored<Sender>,
    model: Signal<Arc<Snapshot>>,
    selected: Signal<Option<PackageId>>,
    matches: Signal<Option<HashSet<PackageId>>>,
    message: Signal<String>,
    page: Signal<Page>,
    filter: Signal<Filter>,
    source: Signal<ScopeFilter>,
    query: Signal<String>,
    profile: Signal<String>,
    save: Signal<String>,
    detail: Signal<bool>,
    width: Signal<f32>,
    pending: Signal<Option<Confirmation>>,
    report: Signal<Option<(String, Arc<Vec<String>>)>>,
    strict: Signal<bool>,
    dense: Signal<bool>,
    installations: Signal<Installations>,
    rule_a: Signal<String>,
    rule_b: Signal<String>,
    workshop: Signal<String>,
    registration: [Signal<String>; 4],
    compare: Signal<String>,
    opened: Signal<bool>,
    downloads: Signal<Vec<String>>,
    collection: Signal<Vec<String>>,
    incoming: Signal<Option<Profile>>,
    marked: Signal<Vec<PackageId>>,
    ordering: Signal<usize>,
    batch: Signal<String>,
}
impl State {
    fn send(self, cmd: Cmd) {
        self.pending.set(None);
        if self.tx.with(|tx| tx.send(cmd).is_err()) {
            self.message.set("后台服务已停止".into())
        }
    }
    fn ask(self, title: impl Into<String>, cmd: Cmd) {
        self.pending.set(Some(Confirmation {
            title: title.into(),
            command: Some(cmd),
        }));
    }
    fn confirm(self) {
        if let Some(action) = self.pending.get() {
            self.pending.set(None);
            match action.command {
                Some(cmd) => self.send(cmd),
                None => self.opened.set(false),
            }
        }
    }
    fn copy(self, value: String) {
        spawn(async move {
            self.message.set(
                match set_clipboard_text(value).await {
                    ClipboardWrite::Failed => "系统拒绝写入剪贴板",
                    _ => "已发送到剪贴板",
                }
                .into(),
            )
        });
    }
    fn save_edits(self) {
        if self.pending.get().is_none() {
            self.send(if self.strict.get() {
                Cmd::SaveStrict
            } else {
                Cmd::SaveModsConfig
            })
        }
    }
    fn search(self, q: &str) {
        self.query.set(q.into());
        self.send(Cmd::Search(q.into()));
    }
    fn reload(self) {
        if self.model.get().dirty {
            self.ask("重新扫描将丢弃未保存的更改，继续吗？", Cmd::RescanMods)
        } else {
            self.send(Cmd::RescanMods)
        }
    }
    fn go(self, page: Page) {
        self.pending.set(None);
        self.report.set(None);
        self.message.set(String::new());
        self.detail.set(false);
        self.marked.set(vec![]);
        self.page.set(page);
        if page == Page::Settings {
            self.send(Cmd::Discover)
        }
    }
    fn locate(self, id: PackageId) {
        self.go(Page::Mods);
        self.source.set(ScopeFilter::Any);
        self.filter.set(Filter::All);
        self.search(id.as_str());
        self.selected.set(Some(id));
        self.detail.set(true);
    }
    fn show(self, title: impl Into<String>, lines: Vec<String>) {
        self.message.set(String::new());
        self.report.set(Some((title.into(), Arc::new(lines))));
    }
}
fn compact(s: State) -> bool {
    s.width.get() < 740.
}
fn banner(s: State) -> View {
    row(9.)
        .relative()
        .h(move || px(if window().height.0 < 740. { 72. } else { 96. }))
        .px(px(20.))
        .flex_none()
        .child(
            svg(ImageSrc::svg_markup(include_str!("horizon.svg")))
                .absolute()
                .left(px(0.))
                .top(px(0.))
                .size_full()
                .object_fit(ResizeMode::Stretch),
        )
        .child(
            view()
                .gap(px(3.))
                .flex_1()
                .min_w(px(0.))
                .child(heading("RimCong", 27.).letter_spacing(px(0.6)))
                .child(
                    label(
                        move || {
                            let m = s.model.get();
                            if m.label.is_empty() {
                                "等待连接实例".into()
                            } else if let Some(path) = &m.config {
                                let name = path
                                    .parent()
                                    .and_then(std::path::Path::parent)
                                    .and_then(|dir| dir.file_name())
                                    .unwrap_or_default();
                                format!("RimWorld  {}   /   {}", m.version, name.to_string_lossy())
                            } else {
                                "演示模式  /  不写入游戏".into()
                            }
                        },
                        13.,
                        0xd5e1f0,
                    )
                    .truncate(),
                ),
        )
        .child(
            button("", SCAN, false, move || s.reload())
                .label("重新扫描")
                .tooltip(badge("重新扫描  Ctrl+R", INK))
                .test_id("reload"),
        )
        .child(dynamic(move || {
            let dirty = s.model.get().dirty;
            button(
                if s.width.get() < 500. {
                    ""
                } else if dirty {
                    "保存更改"
                } else {
                    "保存配置"
                },
                SAVE,
                dirty,
                move || s.save_edits(),
            )
            .label("保存配置")
            .test_id("save")
        }))
        .child(dynamic(move || {
            button(
                if s.width.get() < 500. {
                    ""
                } else {
                    "启动游戏"
                },
                PLAY,
                !s.model.get().dirty,
                move || s.send(Cmd::LaunchGame),
            )
            .label("启动游戏")
        }))
}
fn navigation(s: State) -> View {
    row(3.)
        .flex_none()
        .flex_wrap()
        .p(px(9.))
        .bg(rgb(PANEL))
        .border_b_1()
        .border_color(rgb(EDGE))
        .children(
            [
                (Page::Mods, "模组库", PACKAGE),
                (Page::Profiles, "方案", STACK),
                (Page::Saves, "存档", FOLDER),
                (Page::Rules, "规则", SORT),
                (Page::Health, "诊断", PULSE),
                (Page::Backups, "备份", HISTORY),
                (Page::Workshop, "工坊", GLOBE),
                (Page::Settings, "设置", SETTINGS),
            ]
            .into_iter()
            .map(move |(page, title, path)| {
                dynamic(move || {
                    let active = s.page.get() == page;
                    let color = if active { PEACH } else { SOFT };
                    row(6.)
                        .h(px(34.))
                        .px(px(if compact(s) { 7. } else { 10. }))
                        .rounded(px(7.))
                        .cursor_pointer()
                        .bg(rgb(if active { 0x392e2c } else { PANEL }))
                        .hover(|v| v.bg(rgb(EDGE)))
                        .role(AccessibilityRole::Button)
                        .label(title)
                        .on_press(move || s.go(page))
                        .when(!compact(s), |v| v.child(icon(path, color, 16.)))
                        .child(label(title, 14., color).font_weight(FontWeight::SEMIBOLD))
                        .when(page == Page::Health && s.width.get() > 540., |v| {
                            v.child(label(
                                move || s.model.get().warnings.len().to_string(),
                                12.,
                                PEACH,
                            ))
                        })
                })
            }),
        )
}
fn status(s: State) -> View {
    row(9.)
        .h(px(35.))
        .flex_none()
        .px(px(14.))
        .border_t_1()
        .border_color(rgb(EDGE))
        .bg(rgb(PANEL))
        .child(dynamic(move || {
            let m = s.model.get();
            let (title, color) = if m.blocked {
                ("写入受阻", RED)
            } else if m.dirty {
                ("未保存", PEACH)
            } else if m.config.is_some() {
                ("已同步", MINT)
            } else {
                ("未连接游戏", SOFT)
            };
            row(7.)
                .child(view().size(px(7.)).rounded_full().bg(rgb(color)))
                .child(label(title, 12., color))
        }))
        .child(
            label(
                move || {
                    s.model
                        .get()
                        .config
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default()
                },
                12.,
                SOFT,
            )
            .truncate()
            .flex_1(),
        )
        .child(label(
            move || if s.strict.get() { "严格模式" } else { "" },
            12.,
            PEACH,
        ))
        .child(label(concat!("v", env!("CARGO_PKG_VERSION")), 12., SOFT))
}
fn report_page(s: State, title: String, lines: Arc<Vec<String>>) -> View {
    let copy = lines.clone();
    let count = lines.len();
    let sorting = title.starts_with("自动排序预览");
    view().flex_1().p(px(15.)).child(
        card()
            .flex_1()
            .child(
                row(10.)
                    .p(px(14.))
                    .child(button("返回", BACK, false, move || s.report.set(None)))
                    .child(heading(title, 16.).flex_1())
                    .child(button("复制", "", false, move || {
                        s.copy(copy.join("\n"));
                    }))
                    .when(sorting, |v| {
                        v.child(button("自动排序", SORT, true, move || {
                            s.report.set(None);
                            s.send(Cmd::AutoSort)
                        }))
                    }),
            )
            .child(
                list(count, move |at| {
                    let data = lines.clone();
                    dynamic(move || {
                        let line = data.get(at.index())?.clone();
                        let color = if line.starts_with('+') {
                            MINT
                        } else if line.starts_with(['−', '未']) {
                            RED
                        } else {
                            INK
                        };
                        Some(
                            row(12.)
                                .px(px(16.))
                                .py(px(9.))
                                .border_b_1()
                                .border_color(rgb(EDGE))
                                .child(label(format!("{:02}", at.index() + 1), 12., SOFT))
                                .child(label(line, 14., color).flex_1()),
                        )
                    })
                })
                .estimated_item_size(px(40.))
                .scrollbar(true)
                .flex_1()
                .empty(label("    没有差异或可显示的记录", 14., MINT)),
            ),
    )
}
fn workspace(s: State) -> impl IntoElement {
    on_key("mod+s", move |_| s.save_edits());
    on_key("mod+r", move |_| {
        if s.pending.get().is_none() {
            s.reload()
        }
    });
    on_key("escape", move |_| {
        if s.pending.get().is_some() {
            s.pending.set(None)
        } else if s.report.get().is_some() {
            s.report.set(None)
        } else if s.detail.get() && compact(s) {
            s.detail.set(false)
        } else {
            s.message.set(String::new())
        }
    });
    view()
        .flex_1()
        .bg(rgb(BASE))
        .text_color(rgb(INK))
        .on_layout(move |frame: &Bounds<Points>| s.width.set(frame.size.width.0))
        .child(banner(s))
        .child(navigation(s))
        .child(dynamic(move || {
            let msg = s.message.get();
            (!msg.is_empty()).then(|| {
                row(8.)
                    .bg(rgb(0x26354a))
                    .px(px(14.))
                    .py(px(6.))
                    .child(
                        scroll()
                            .flex_1()
                            .max_h(px(110.))
                            .child(label(msg, 14., INK)),
                    )
                    .child(
                        button("", CLOSE, false, move || s.message.set(String::new()))
                            .label("关闭提示"),
                    )
            })
        }))
        .child(dynamic(move || {
            if let Some((title, lines)) = s.report.get() {
                return report_page(s, title, lines);
            }
            match s.page.get() {
                Page::Mods => library::library(s),
                page => tools::tools(s, page),
            }
        }))
        .child(status(s))
        .child(dynamic(move || {
            s.pending.get().map(|action| {
                view()
                    .absolute()
                    .top(px(0.))
                    .left(px(0.))
                    .size_full()
                    .p(px(20.))
                    .items_center()
                    .justify_center()
                    .bg(rgb(BASE).alpha(0.78))
                    .on_press(|| {})
                    .child(
                        card()
                            .w_full()
                            .max_w(px(450.))
                            .p(px(22.))
                            .gap(px(18.))
                            .child(heading("确认操作", 18.))
                            .child(label(action.title, 15., INK))
                            .child(
                                row(9.)
                                    .justify_end()
                                    .child(button("取消", "", false, move || s.pending.set(None)))
                                    .child(
                                        button("确认", "", true, move || s.confirm())
                                            .test_id("confirm"),
                                    ),
                            ),
                    )
            })
        }))
}
#[cfg(test)]
mod tests;
#[component]
pub fn App() -> impl IntoElement {
    #[cfg(not(test))]
    let (tx, mut events) = rimcong_service::start();
    #[cfg(test)]
    let (tx, mut events) = rimcong_service::start_with(rimcong_service::Session::demo);
    let s = State {
        tx: stored(tx),
        model: signal_with(Arc::new(Snapshot::default()), SignalEquals::Never),
        selected: signal(None),
        matches: signal(None),
        message: signal(String::new()),
        page: signal(Page::Mods),
        filter: signal(Filter::Active),
        source: signal(ScopeFilter::Any),
        query: signal(String::new()),
        profile: signal(String::new()),
        save: signal(String::new()),
        detail: signal(false),
        width: signal(1180.),
        pending: signal_with(None, SignalEquals::Never),
        report: signal(None),
        strict: signal(false),
        dense: signal(false),
        installations: signal_with(Installations::default(), SignalEquals::Never),
        rule_a: signal(String::new()),
        rule_b: signal(String::new()),
        workshop: signal(String::new()),
        compare: signal(String::new()),
        registration: std::array::from_fn(|_| signal(String::new())),
        opened: signal(true),
        downloads: signal(Vec::new()),
        collection: signal(vec![]),
        incoming: signal(None),
        marked: signal(vec![]),
        ordering: signal(0),
        batch: signal(String::new()),
    };
    spawn(async move {
        while let Some(event) = events.recv().await {
            match event {
                AppEvent::CatalogUpdated(model) => {
                    let previous = s.model.get();
                    if previous.config != model.config {
                        s.selected.set(None);
                        s.incoming.set(None);
                        s.marked.set(vec![]);
                        s.batch.set(String::new());
                        s.workshop.set(String::new());
                        s.ordering.set(0);
                        s.search("");
                        s.filter.set(Filter::Active);
                        s.source.set(ScopeFilter::Any);
                        s.rule_a.set(String::new());
                        s.rule_b.set(String::new());
                        s.compare.set(String::new());
                        s.profile.set(String::new());
                        s.save.set(String::new());
                    } else if !Arc::ptr_eq(&previous.mods, &model.mods)
                        || (!s.query.get().is_empty()
                            && previous.organization != model.organization)
                    {
                        s.search(&s.query.get());
                    }
                    s.strict.set(model.preferences.0);
                    s.dense.set(model.preferences.1);
                    if !model.profiles.contains(&s.compare.get()) {
                        s.compare.set(String::new());
                    }
                    s.message.set(model.notice.clone());
                    s.model.set(model);
                }
                AppEvent::Clipboard(text) => s.copy(text),
                AppEvent::ListPreview(p, title, lines) => {
                    s.incoming.set(Some(p));
                    s.show(title, lines);
                }
                AppEvent::Matches(ids) => s.matches.set(ids),
                AppEvent::Message(msg) => s.message.set(msg),
                AppEvent::Report(title, lines) => s.show(title, lines),
                AppEvent::Collection(ids) => {
                    s.message.set(format!("已解析 {} 个工坊项目", ids.len()));
                    s.collection.set(ids);
                }
                AppEvent::Downloaded(lines) => {
                    s.downloads.set(lines);
                    s.message
                        .set("SteamCMD 任务结束，请在工坊页查看结果".into());
                }
                AppEvent::Instances(registered, found, default) => {
                    s.installations.set(Installations {
                        registered,
                        found,
                        default,
                    })
                }
            }
        }
    });
    let mut attrs = nsh_core::desktop::WindowAttributes::default();
    attrs.close_on_press = Some(false);
    app_window()
        .id("main")
        .attributes(attrs)
        .open(s.opened)
        .on_close_press(move |_| {
            if s.model.get().dirty {
                s.pending.set(Some(Confirmation {
                    title: "退出将丢弃未保存的清单，确认退出？".into(),
                    command: None,
                }))
            } else {
                s.opened.set(false)
            }
        })
        .title(move || {
            format!(
                "RimCong  {}{}",
                env!("CARGO_PKG_VERSION"),
                if s.model.get().dirty { "  •" } else { "" }
            )
        })
        .default_size(nsh_core::Size::new(px(1180.), px(760.)))
        .content(move || workspace(s))
}
