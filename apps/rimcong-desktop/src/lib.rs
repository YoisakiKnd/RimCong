//! RimCong native desktop workspace.
use nsh_base::{DataTableCell, DataTableColumn, DataTableRows, data_table, theme};
use nsh_core::{
    drag::{DragEvent, DragValue},
    element::{ImageSrc, desktop::window as app_window, input},
    prelude::*,
};
use rimcong_domain::PackageId;
use rimcong_service::{AppCommand as Cmd, AppEvent, Sender, Snapshot};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

#[native_module("rimcong/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

#[derive(Clone, Copy)]
struct State {
    tx: Stored<Sender>,
    model: Signal<Arc<Snapshot>>,
    selected: Signal<Option<PackageId>>,
    matches: Signal<Option<HashSet<PackageId>>>,
    message: Signal<String>,
}
impl State {
    fn send(self, cmd: Cmd) {
        if self.tx.with(|tx| tx.send(cmd)).is_err() {
            self.message.set("后台服务已停止".into())
        }
    }
    fn action(self, label: &'static str, f: impl Fn() -> Cmd + 'static) -> impl IntoElement {
        button(label, move || self.send(f()))
    }
    fn rows(self, enabled: bool) -> Vec<(PackageId, String)> {
        let model = self.model.get();
        let names: HashMap<_, _> = model
            .mods
            .iter()
            .map(|m| (&m.id, m.name.as_str()))
            .collect();
        let active: HashSet<_> = model.active.iter().collect();
        self.matches.with(|matches| {
            let visible = |id: &PackageId| matches.as_ref().is_none_or(|set| set.contains(id));
            if enabled {
                model
                    .active
                    .iter()
                    .filter(|id| visible(id))
                    .map(|id| {
                        (
                            id.clone(),
                            names.get(id).copied().unwrap_or("⚠ 未安装").to_owned(),
                        )
                    })
                    .collect()
            } else {
                model
                    .mods
                    .iter()
                    .filter(|m| !active.contains(&m.id) && visible(&m.id))
                    .map(|m| (m.id.clone(), m.name.clone()))
                    .collect()
            }
        })
    }
}
fn button(label: &'static str, press: impl Fn() + 'static) -> impl IntoElement {
    view()
        .px_3()
        .py_2()
        .rounded(px(7.))
        .bg(move || theme().secondary)
        .active(|s| s.opacity(0.6))
        .on_press(press)
        .child(text(label).text_size(px(13.)))
}
fn panel(s: State, enabled: bool) -> impl IntoElement {
    let rows = computed(move || s.rows(enabled));
    let title = if enabled { "已启用" } else { "可用模组" };
    let mut col = DataTableColumn::default();
    col.key = "name".into();
    col.title = Some(
        if enabled {
            "拖动调整顺序"
        } else {
            "点选查看详情"
        }
        .into(),
    );
    col.grow = Some(1.);
    view()
        .flex_1()
        .gap_2()
        .child(text(move || format!("{title}  ·  {}", rows.with(Vec::len))).text_size(px(17.)))
        .child(
            data_table()
                .flex_1()
                .columns(vec![col])
                .stripe(true)
                .row_height(px(40.))
                .data(move || {
                    rows.with(|list| {
                        DataTableRows::new(list.len()).texts(
                            "name",
                            list.iter().map(|(id, name)| format!("{name}  ·  {id}")),
                        )
                    })
                })
                .render_cell(move |cell: &DataTableCell| {
                    let id = rows
                        .with_untracked(|list| list.get(cell.row as usize).map(|r| r.0.clone()));
                    let source = id.clone();
                    let target = id.clone();
                    let selected = id.clone();
                    view()
                        .flex_1()
                        .justify_center()
                        .px_2()
                        .drag_value(DragValue::new(source))
                        .on_drop(move |event: &DragEvent| {
                            if enabled
                                && let Some(Some(from)) =
                                    event.value.downcast_ref::<Option<PackageId>>()
                                && let Some(to) = &target
                            {
                                s.send(Cmd::Move(from.clone(), to.clone()));
                            }
                        })
                        .on_press(move || s.selected.set(id.clone()))
                        .child(text(cell.text.to_string()).text_size(px(13.)).text_color(
                            move || {
                                if s.selected.get() == selected {
                                    theme().primary
                                } else {
                                    theme().foreground
                                }
                            },
                        ))
                }),
        )
}
fn inspector(s: State) -> impl IntoElement {
    let current = move || {
        let id = s.selected.get()?;
        s.model.get().mods.iter().find(|m| m.id == id).cloned()
    };
    view()
        .w(px(258.))
        .gap_3()
        .child(text("模组详情").text_size(px(17.)))
        .child(
            view()
                .flex_row()
                .gap_2()
                .child(button("启用 / 停用", move || {
                    if let Some(id) = s.selected.get() {
                        s.send(Cmd::Toggle(id))
                    }
                }))
                .child(button("Finder", move || {
                    if let Some(id) = s.selected.get() {
                        s.send(Cmd::Reveal(id))
                    }
                })),
        )
        .child(
            scroll().flex_1().child(
                view()
                    .gap_3()
                    .child(dynamic(move || {
                        current().and_then(|m| m.preview).map(|p| {
                            image(ImageSrc::from(format!("file://{}", p.display()))).h(px(134.))
                        })
                    }))
                    .child(text(move || {
                        let Some(m) = current() else {
                            return s
                                .selected
                                .get()
                                .map(|id| format!("未安装 · {id}"))
                                .unwrap_or_else(|| "在列表中选择一个模组".into());
                        };
                        let ids = |v: &[PackageId]| {
                            v.iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join("\n  ")
                        };
                        format!(
                            "{}\n{}\n{} · {:?}\n\n依赖\n  {}\n冲突\n  {}\n\n{}",
                            m.name,
                            m.id,
                            m.author,
                            m.source,
                            ids(&m.requires),
                            ids(&m.incompatible),
                            m.path.display()
                        )
                    }))
                    .child(text(move || s.message.get()).text_color(move || theme().primary))
                    .child(
                        text(move || s.model.get().warnings.join("\n"))
                            .text_color(move || theme().destructive),
                    ),
            ),
        )
}
fn workspace(s: State) -> impl IntoElement {
    let profile = signal(String::new());
    let save = signal(String::new());
    let query = signal(String::new());
    view()
        .flex_1()
        .p_4()
        .gap_4()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(text("RimCong").text_size(px(23.)))
                .child(
                    input()
                        .flex_1()
                        .test_id("search")
                        .placeholder("搜索名称、作者、packageId")
                        .on_change(move |v: &str| {
                            query.set(v.into());
                            s.send(Cmd::Search(v.into()))
                        }),
                )
                .child(button("重新扫描", move || {
                    s.send(Cmd::RescanMods);
                    s.send(Cmd::Search(query.get()))
                }))
                .child(s.action("自动排序", || Cmd::AutoSort))
                .child(s.action("保存配置", || Cmd::SaveModsConfig))
                .child(s.action("启动游戏", || Cmd::LaunchGame)),
        )
        .child(
            text(move || s.model.get().label.clone()).text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .gap_4()
                .flex_1()
                .child(panel(s, false))
                .child(panel(s, true))
                .child(inspector(s)),
        )
        .child(
            text(move || format!("已存方案  ·  {}", s.model.get().profiles.join("  /  ")))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    input()
                        .flex_1()
                        .placeholder("方案名称")
                        .on_change(move |v: &str| profile.set(v.into())),
                )
                .child(s.action("存为方案", move || Cmd::SaveProfile(profile.get())))
                .child(s.action("对比", move || Cmd::DiffProfile(profile.get())))
                .child(s.action("应用", move || Cmd::ApplyProfile(profile.get())))
                .child(
                    input()
                        .flex_1()
                        .placeholder(".rws 存档路径")
                        .on_change(move |v: &str| save.set(v.into())),
                )
                .child(s.action("提取清单", move || {
                    Cmd::ExtractProfileFromSave(save.get().into())
                })),
        )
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
        message: signal("正在扫描…".to_owned()),
    };
    spawn(async move {
        while let Some(event) = events.recv().await {
            match event {
                AppEvent::CatalogUpdated(model) => {
                    s.model.set(model);
                    s.message.set(String::new())
                }
                AppEvent::Matches(ids) => s.matches.set(ids),
                AppEvent::Message(msg) => s.message.set(msg),
            }
        }
    });
    app_window()
        .id("main")
        .default_size(nsh_core::Size::new(px(1180.), px(760.)))
        .content(move || workspace(s))
}
