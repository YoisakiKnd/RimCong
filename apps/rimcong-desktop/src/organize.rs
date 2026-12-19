use super::*;
pub fn editor(s: State, id: PackageId) -> View {
    let model = s.model.get();
    let n = model
        .organization
        .notes
        .get(&id)
        .cloned()
        .unwrap_or_default();
    let staged = model.staged.contains(&id);
    let excluded = model.organization.excluded.contains(&id);
    let [alias, group, tags, memo] = [n.alias, n.group, n.tags, n.memo].map(signal);
    let color = signal(n.color);
    let open = signal(false);
    let a = id.clone();
    let b = id.clone();
    let chain = model
        .organization
        .links
        .iter()
        .find(|l| l.contains(&id))
        .map(|l| {
            l.iter()
                .map(PackageId::as_str)
                .collect::<Vec<_>>()
                .join(" → ")
        });
    view()
        .gap(px(7.))
        .child(
            row(6.)
                .flex_wrap()
                .child(button("标注", "", false, move || open.set(!open.get())).test_id("annotate"))
                .child(
                    button(
                        if staged { "取消暂存" } else { "暂存" },
                        "",
                        false,
                        move || s.send(Cmd::Stage(vec![a.clone()], !staged)),
                    )
                    .test_id("stage"),
                )
                .child(button(
                    if excluded { "解禁" } else { "禁用" },
                    "",
                    false,
                    move || {
                        s.ask(
                            "更改当前实例的启用限制？不会移动模组文件。",
                            Cmd::Organize(vec![b.clone()], Action::Exclude(!excluded)),
                        )
                    },
                )),
        )
        .when(chain.is_some(), |v| {
            v.child(label(format!("联锁 · {}", chain.unwrap()), 12., MINT))
        })
        .when(!memo.get().is_empty(), |v| {
            v.child(label(memo.get(), 13., SOFT))
        })
        .child(when(open, move || {
            let id = id.clone();
            view()
                .gap(px(6.))
                .children(
                    [
                        ("别名", alias),
                        ("分组", group),
                        ("标签", tags),
                        ("备注", memo),
                    ]
                    .into_iter()
                    .map(|(k, v)| {
                        row(6.)
                            .child(label(k, 12., SOFT))
                            .child(field_box().child(field(k, v, |_| {}).test_id(k)))
                    }),
                )
                .child(
                    row(7.).children([0, PEACH, MINT, BLUE, RED].into_iter().map(move |c| {
                        dynamic(move || {
                            view()
                                .size(px(23.))
                                .rounded_full()
                                .border_1()
                                .border_color(rgb(if color.get() == c { INK } else { EDGE }))
                                .bg(rgb(if c == 0 { BASE } else { c }))
                                .cursor_pointer()
                                .on_press(move || color.set(c))
                        })
                    })),
                )
                .child(button("保存标注", SAVE, true, move || {
                    open.set(false);
                    s.send(Cmd::Organize(
                        vec![id.clone()],
                        Action::Annotate(Note {
                            alias: alias.get().trim().into(),
                            group: group.get().trim().into(),
                            tags: tags.get().trim().into(),
                            memo: memo.get().trim().into(),
                            color: color.get(),
                        }),
                    ))
                }))
        }))
}
pub fn batch(s: State) -> View {
    let ids = s.marked.get();
    let count = ids.len();
    view()
        .p(px(9.))
        .gap(px(6.))
        .bg(rgb(BASE))
        .child(
            row(6.)
                .child(badge(format!("已选 {count}"), MINT))
                .child(field_box().child(field("分组名或标签", s.batch, |_| {})))
                .children(
                    [("分组", true), ("标签", false)]
                        .into_iter()
                        .map(move |(k, g)| {
                            button(k, "", false, move || {
                                let text = s.batch.get();
                                s.ask(
                                    format!("覆盖选中的 {count} 项{k}？"),
                                    Cmd::Organize(
                                        s.marked.get(),
                                        if g {
                                            Action::Group(text)
                                        } else {
                                            Action::Tags(text)
                                        },
                                    ),
                                )
                            })
                        }),
                )
                .child(button("", CLOSE, false, move || s.marked.set(vec![]))),
        )
        .child(
            row(5.).flex_wrap().children(
                [
                    ("启用", Cmd::SetEnabled(ids.clone(), true)),
                    ("停用", Cmd::SetEnabled(ids.clone(), false)),
                    ("暂存选中", Cmd::Stage(ids.clone(), true)),
                    ("按选择顺序联锁", Cmd::Organize(ids.clone(), Action::Link)),
                    ("解除联锁", Cmd::Organize(ids, Action::Unlink)),
                ]
                .into_iter()
                .map(move |(k, cmd)| {
                    button(k, "", false, move || {
                        s.ask(format!("{k} · 共 {count} 项？"), cmd.clone())
                    })
                    .px(px(7.))
                    .h(px(28.))
                }),
            ),
        )
}
