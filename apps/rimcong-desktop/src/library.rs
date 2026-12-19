use super::*;

#[derive(Clone, PartialEq)]
struct Entry {
    id: PackageId,
    index: Option<usize>,
    order: Option<usize>,
}
fn entries(model: &Snapshot, matches: Option<&HashSet<PackageId>>) -> Vec<Entry> {
    let visible = |id: &PackageId| matches.is_none_or(|set| set.contains(id));
    let mut installed: HashMap<_, _> = model
        .mods
        .iter()
        .enumerate()
        .map(|(i, m)| (&m.id, i))
        .collect();
    let mut rows = Vec::new();
    for (i, id) in model.active.iter().enumerate() {
        let index = installed.remove(id);
        if visible(id) {
            rows.push(Entry {
                id: id.clone(),
                index,
                order: Some(i + 1),
            });
        }
    }
    for (i, m) in model.mods.iter().enumerate() {
        if installed.get(&m.id) == Some(&i) && visible(&m.id) {
            rows.push(Entry {
                id: m.id.clone(),
                index: Some(i),
                order: None,
            });
        }
    }
    rows
}
fn name(m: &ModRecord) -> String {
    m.display_name().to_owned()
}
fn source(m: &ModRecord) -> &'static str {
    match m.source {
        Source::Official => "官方",
        Source::Workshop => "创意工坊",
        Source::Local => "本地",
    }
}
fn cover(m: Option<&ModRecord>, large: bool) -> View {
    let mut frame = view()
        .flex_none()
        .bg(rgb(BASE))
        .rounded(px(7.))
        .overflow_hidden()
        .items_center()
        .justify_center();
    frame = if large {
        frame.w_full().aspect_ratio(1.85)
    } else {
        frame.w(px(56.)).h(px(36.))
    };
    frame.child(icon(PACKAGE, SOFT, 20.)).child(dynamic({
        let src = m
            .and_then(|m| m.preview.as_ref())
            .map(|p| p.to_string_lossy().to_string());
        move || {
            src.clone().map(|path| {
                image(ImageSrc::from(path))
                    .absolute()
                    .size_full()
                    .object_fit(if large {
                        ResizeMode::Contain
                    } else {
                        ResizeMode::Cover
                    })
            })
        }
    }))
}
fn item(s: State, entry: Entry, selected: bool, rows: Memo<Vec<Entry>>) -> View {
    let model = s.model.get();
    let record = entry.index.and_then(|i| model.mods.get(i));
    let id = entry.id.clone();
    let target = id.clone();
    let note = model.organization.notes.get(&id);
    let marked = s.marked.with(|ids| ids.contains(&id));
    let title = note
        .filter(|n| !n.alias.is_empty())
        .map(|n| n.alias.clone())
        .or_else(|| record.map(name))
        .unwrap_or_else(|| id.to_string());
    let mut subtitle = record
        .map(|m| {
            if m.author.is_empty() {
                m.id.to_string()
            } else {
                m.author.clone()
            }
        })
        .unwrap_or_else(|| "未安装".into());
    if let Some(n) = note {
        subtitle = [n.group.clone(), n.tags.clone(), subtitle]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
    }
    let color = if marked {
        MINT
    } else if selected {
        PEACH
    } else {
        SOFT
    };
    let stripe = note
        .map(|n| n.color)
        .filter(|c| *c != 0)
        .unwrap_or(if selected { PEACH } else { PANEL });
    let draggable = entry.order.is_some()
        && s.ordering.get() == 0
        && s.source.get() == ScopeFilter::Any
        && s.query.get().is_empty();
    row(10.)
        .h(px(if s.dense.get() { 38. } else { 58. }))
        .bg(rgb(if marked {
            0x1b393f
        } else if selected {
            0x25354a
        } else {
            PANEL
        }))
        .border_b_1()
        .border_color(rgb(EDGE))
        .pr(px(12.))
        .when(!selected, |v| v.hover(|v| v.bg(rgb(HOVER))))
        .when(draggable, |v| {
            v.drag_value(DragValue::new(id.clone()))
                .on_drop(move |e: &DragEvent| {
                    if let Some(from) = e.value.downcast_ref::<PackageId>()
                        && from != &target
                    {
                        s.send(Cmd::Move(from.clone(), target.clone()));
                    }
                })
        })
        .cursor_pointer()
        .on_press(move |e: &PressEvent| {
            let add = e.modifiers.ctrl || e.modifiers.cmd;
            if e.modifiers.shift || add {
                let mut ids = if add { s.marked.get() } else { vec![] };
                if e.modifiers.shift {
                    let anchor = s.selected.get();
                    rows.with(|v| {
                        let idx = v.iter().position(|r| r.id == id).unwrap_or_default();
                        let anchor = v
                            .iter()
                            .position(|r| Some(&r.id) == anchor.as_ref())
                            .unwrap_or(idx);
                        for r in &v[anchor.min(idx)..=anchor.max(idx)] {
                            if !ids.contains(&r.id) {
                                ids.push(r.id.clone());
                            }
                        }
                    });
                } else if ids.contains(&id) {
                    ids.retain(|x| x != &id);
                } else {
                    ids.push(id.clone());
                }
                s.marked.set(ids);
                s.selected.set(Some(id.clone()));
                return;
            }
            s.marked.set(vec![]);
            if e.clicks == 2 && s.selected.get().as_ref() == Some(&id) {
                s.send(Cmd::Toggle(id.clone()));
                return;
            }
            s.selected.set(Some(id.clone()));
            s.detail.set(true);
        })
        .child(view().h_full().w(px(3.)).bg(rgb(stripe)))
        .child(
            label(
                entry
                    .order
                    .map(|i| format!("{i:02}"))
                    .unwrap_or_else(|| "—".into()),
                13.,
                color,
            )
            .w(px(32.))
            .text_center(),
        )
        .when(!s.dense.get(), |v| v.child(cover(record, false)))
        .when(model.favorites.contains(&entry.id), |v| {
            v.child(label("★", 14., PEACH))
        })
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .gap(px(3.))
                .child(heading(title, 14.).truncate())
                .when(!s.dense.get(), |v| {
                    v.child(
                        label(subtitle, 12., if record.is_some() { SOFT } else { RED }).truncate(),
                    )
                }),
        )
        .when(s.width.get() > 960. && record.is_some(), |v| {
            v.child(label(source(record.unwrap()), 12., SOFT).w(px(62.)))
        })
        .when(model.staged.contains(&entry.id), |v| {
            v.child(label("暂存", 12., BLUE))
        })
        .when(model.organization.excluded.contains(&entry.id), |v| {
            v.child(label("禁用", 12., RED))
        })
        .child(if draggable {
            icon(GRIP, SOFT, 19.)
        } else {
            icon("M9 5l7 7-7 7", BLUE, 18.)
        })
}
fn inspector(s: State, entry: Entry) -> View {
    let model = s.model.get();
    let record = entry.index.and_then(|i| model.mods.get(i));
    let id = entry.id;
    let toggle = id.clone();
    let reveal = id.clone();
    let enabled = entry.order.is_some();
    let [favorite, inspect, a, b, copy] = std::array::from_fn(|_| id.clone());
    let workshop = record
        .and_then(settings::workshop_id)
        .map(|v| v.to_string())
        .unwrap_or_else(|| id.to_string());
    let mut body = view()
        .gap(px(13.))
        .p(px(16.))
        .when(compact(s), |v| {
            v.child(button("返回列表", BACK, false, move || {
                s.detail.set(false)
            }))
        })
        .child(cover(record, true))
        .child(
            row(7.)
                .child(if let Some(i) = entry.order {
                    badge(format!("已启用  ·  {i:02}"), MINT)
                } else {
                    badge("未启用", SOFT)
                })
                .when(record.is_some(), |v| {
                    v.child(badge(source(record.unwrap()), BLUE))
                }),
        )
        .child(
            view()
                .gap(px(5.))
                .child(heading(
                    record.map(name).unwrap_or_else(|| "未安装".into()),
                    20.,
                ))
                .child(label(id.to_string(), 13., SOFT)),
        )
        .child(
            row(8.)
                .child(
                    button(
                        if enabled { "停用" } else { "启用" },
                        if enabled { REMOVE } else { ADD },
                        !enabled,
                        move || s.send(Cmd::Toggle(toggle.clone())),
                    )
                    .flex_1()
                    .test_id("toggle"),
                )
                .when(record.is_some(), |v| {
                    v.child(
                        button("打开目录", FOLDER, false, move || {
                            s.send(Cmd::Reveal(reveal.clone()))
                        })
                        .flex_1(),
                    )
                }),
        )
        .child(
            row(6.)
                .flex_wrap()
                .child(
                    button(
                        if model.favorites.contains(&id) {
                            "取消收藏"
                        } else {
                            "收藏"
                        },
                        "",
                        false,
                        move || s.send(Cmd::Favorite(favorite.clone())),
                    )
                    .test_id("favorite"),
                )
                .child(button("工坊", GLOBE, false, move || {
                    settings::open_workshop(s, &workshop)
                }))
                .child(button("复制 ID", "", false, move || {
                    s.copy(copy.to_string());
                })),
        )
        .child(view().h(px(1.)).bg(rgb(EDGE)));
    if let Some(pos) = entry.order {
        let mut positions = row(6.).flex_wrap();
        for (title, to) in [
            ("置顶", 0),
            ("上移", pos.saturating_sub(2)),
            ("下移", pos.min(model.active.len() - 1)),
            ("置底", model.active.len() - 1),
        ] {
            let (from, target) = (id.clone(), model.active[to].clone());
            positions = positions.child(
                button(title, "", false, move || {
                    s.send(Cmd::Move(from.clone(), target.clone()))
                })
                .px(px(7.))
                .h(px(29.)),
            );
        }
        body = body.child(positions);
    }
    body = body.child(
        row(6.)
            .flex_wrap()
            .child(button("依赖树", "", false, move || {
                s.send(Cmd::Inspect(inspect.clone()))
            }))
            .child(button("设为 A", "", false, move || {
                s.rule_a.set(a.to_string());
                s.message.set(format!("规则 A  ·  {a}"))
            }))
            .child(button("设为 B", "", false, move || {
                s.rule_b.set(b.to_string());
                s.go(Page::Rules)
            })),
    );
    body = body.child(organize::editor(s, id.clone()));
    if let Some(m) = record {
        for (title, info) in [
            ("作者", m.author.clone()),
            ("支持版本", m.supported.join("   ")),
        ] {
            body = body.child(
                view()
                    .gap(px(4.))
                    .child(label(title, 12., SOFT))
                    .child(label(
                        if info.is_empty() {
                            "未声明".into()
                        } else {
                            info
                        },
                        14.,
                        INK,
                    )),
            );
        }
        if !m.description.trim().is_empty() {
            let description = m.description.clone();
            let expanded = signal(false);
            body = body
                .child(label("模组简介", 12., SOFT))
                .child(dynamic(move || {
                    view()
                        .gap(px(6.))
                        .child(
                            label(description.clone(), 13., INK)
                                .when(!expanded.get(), |v| v.number_of_lines(5)),
                        )
                        .when(
                            description.chars().count() > 70 || description.lines().count() > 4,
                            |v| {
                                v.child(
                                    button(
                                        if expanded.get() {
                                            "收起简介"
                                        } else {
                                            "展开简介"
                                        },
                                        "",
                                        false,
                                        move || expanded.set(!expanded.get()),
                                    )
                                    .h(px(28.)),
                                )
                            },
                        )
                }));
        }
        for (title, refs) in [
            ("前置依赖", &m.requires),
            ("不兼容", &m.incompatible),
            ("在这些模组之后加载", &m.after),
            ("在这些模组之前加载", &m.before),
            ("强制在其之后加载", &m.force_after),
            ("强制在其之前加载", &m.force_before),
        ] {
            if refs.is_empty() {
                continue;
            }
            body = body.child(label(title, 12., SOFT));
            for other in refs {
                let active = model.active.contains(other);
                let related = model.mods.iter().find(|r| r.id == *other);
                let color = if active == (title == "不兼容") {
                    PEACH
                } else {
                    MINT
                };
                let link = other.clone();
                let installed = related.is_some();
                body = body.child(
                    row(6.)
                        .cursor_pointer()
                        .hover(|v| v.bg(rgb(EDGE)))
                        .on_press(move || {
                            if installed {
                                s.locate(link.clone())
                            } else {
                                settings::open_workshop(s, link.as_str())
                            }
                        })
                        .child(
                            label(
                                related.map(name).unwrap_or_else(|| other.to_string()),
                                13.,
                                INK,
                            )
                            .flex_1(),
                        )
                        .child(label(
                            if active {
                                "已启用"
                            } else if related.is_some() {
                                "未启用"
                            } else {
                                "未安装"
                            },
                            12.,
                            color,
                        )),
                );
            }
        }
    } else {
        body = body.child(label(
            "在当前模组目录中找不到此项。安装后重新扫描，或从启用清单中移除。",
            14.,
            SOFT,
        ));
    }
    card().flex_1().child(scroll().flex_1().child(body))
}
fn empty(title: &'static str) -> View {
    view()
        .p(px(30.))
        .gap(px(12.))
        .items_center()
        .child(icon(SEARCH, SOFT, 24.))
        .child(label(title, 14., SOFT))
}
pub fn library(s: State) -> View {
    let expanded = signal(false);
    let all = computed(move || {
        let model = s.model.get();
        let filter = s.source.get();
        let mut items = s.matches.with(|set| entries(&model, set.as_ref()));
        let warnings: HashSet<_> = model
            .warnings
            .iter()
            .flat_map(|w| w.split_whitespace())
            .collect();
        items.retain(|e| match filter {
            ScopeFilter::Any => true,
            ScopeFilter::Staged => model.staged.contains(&e.id),
            ScopeFilter::Excluded => model.organization.excluded.contains(&e.id),
            ScopeFilter::Annotated => model.organization.notes.contains_key(&e.id),
            ScopeFilter::Linked => model.organization.links.iter().any(|l| l.contains(&e.id)),
            ScopeFilter::Favorite => model.favorites.contains(&e.id),
            ScopeFilter::Warning => warnings.contains(e.id.as_str()),
            _ => e.index.is_some_and(|i| {
                matches!(
                    (model.mods[i].source, filter),
                    (Source::Local, ScopeFilter::Local)
                        | (Source::Official, ScopeFilter::Official)
                        | (Source::Workshop, ScopeFilter::Workshop)
                )
            }),
        });
        items
    });
    let active = computed(move || all.with(|v| v.partition_point(|e| e.order.is_some())));
    let rows = computed(move || {
        let mut list = all.with(|v| match s.filter.get() {
            Filter::Active => v[..active.get()].to_vec(),
            Filter::Inactive => v[active.get()..].to_vec(),
            Filter::All => v.clone(),
        });
        let mode = s.ordering.get();
        if mode != 0 {
            let m = s.model.get();
            list.sort_by_cached_key(|e| {
                let record = e.index.map(|i| &m.mods[i]);
                let n = m.organization.notes.get(&e.id);
                let original = record.map_or(e.id.as_str(), |r| r.display_name());
                match mode {
                    1 | 2 => n
                        .filter(|n| !n.alias.is_empty())
                        .map_or(original, |n| &n.alias),
                    3 => original,
                    4 => n.map_or("", |n| &n.group),
                    _ => record.map_or("", |r| &r.author),
                }
                .to_lowercase()
            });
            if mode == 2 {
                list.reverse();
            }
        }
        list
    });
    let current = computed(move || {
        rows.with(|v| {
            let selected = s.selected.get();
            v.iter()
                .find(|e| Some(&e.id) == selected.as_ref())
                .or_else(|| v.first())
                .cloned()
        })
    });
    let filters = row(6.)
        .h(px(46.))
        .px(px(10.))
        .border_b_1()
        .border_color(rgb(EDGE))
        .children(
            [
                (Filter::Active, "已启用"),
                (Filter::Inactive, "未启用"),
                (Filter::All, "全部"),
            ]
            .into_iter()
            .map(move |(filter, title)| {
                dynamic(move || {
                    let chosen = filter == s.filter.get();
                    let count = match filter {
                        Filter::Active => active.get(),
                        Filter::Inactive => all.with(Vec::len) - active.get(),
                        Filter::All => all.with(Vec::len),
                    };
                    row(5.)
                        .h(px(30.))
                        .px(px(9.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .bg(rgb(if chosen { EDGE } else { PANEL }))
                        .hover(|v| v.bg(rgb(HOVER)))
                        .on_press(move || {
                            s.filter.set(filter);
                            s.marked.set(vec![]);
                            s.detail.set(false);
                        })
                        .child(label(
                            format!("{title}  {count}"),
                            13.,
                            if chosen { INK } else { SOFT },
                        ))
                })
            }),
        );
    let table = list(
        move || rows.with(Vec::len),
        move |pos| {
            dynamic(move || {
                let entry = rows.with(|v| v.get(pos.index()).cloned())?;
                Some(item(
                    s,
                    entry.clone(),
                    current.with(|e| e.as_ref() == Some(&entry)),
                    rows,
                ))
            })
        },
    )
    .keys(move || rows.with(|v| v.iter().map(|e| e.id.clone()).collect::<Vec<_>>()))
    .test_id("list")
    .estimated_item_size(move || px(if s.dense.get() { 38. } else { 58. }))
    .scrollbar(true)
    .flex_1()
    .empty(empty("当前筛选下没有模组"));
    let browser = card()
        .flex_1()
        .min_w(px(0.))
        .child(
            row(9.)
                .px(px(13.))
                .pt(px(13.))
                .child(
                    field_box()
                        .child(icon(SEARCH, SOFT, 17.))
                        .child(
                            field("搜索模组、作者、标签或 ID", s.query, move |q| {
                                s.marked.set(vec![]);
                                s.send(Cmd::Search(q.into()))
                            })
                            .test_id("search"),
                        )
                        .child(when(
                            move || !s.query.get().is_empty(),
                            move || {
                                view()
                                    .cursor_pointer()
                                    .on_press(move || s.search(""))
                                    .child(icon(CLOSE, SOFT, 18.))
                            },
                        )),
                )
                .child(button("自动排序", SORT, false, move || {
                    s.send(Cmd::AutoSort)
                })),
        )
        .child(filters.child(view().flex_1()).child(dynamic(move || {
            button(
                if expanded.get() {
                    "收起"
                } else if s.source.get() != ScopeFilter::Any {
                    "已筛选"
                } else {
                    "筛选"
                },
                SETTINGS,
                s.source.get() != ScopeFilter::Any,
                move || expanded.set(!expanded.get()),
            )
            .h(px(28.))
        })))
        .child(when(expanded, move || {
            view()
                .p(px(10.))
                .gap(px(9.))
                .bg(rgb(BASE))
                .child(
                    row(6.).flex_wrap().children(
                        [
                            (ScopeFilter::Any, "不限"),
                            (ScopeFilter::Favorite, "收藏"),
                            (ScopeFilter::Official, "官方"),
                            (ScopeFilter::Local, "本地"),
                            (ScopeFilter::Workshop, "工坊"),
                            (ScopeFilter::Warning, "有告警"),
                            (ScopeFilter::Staged, "暂存区"),
                            (ScopeFilter::Excluded, "已禁用"),
                            (ScopeFilter::Linked, "联锁"),
                            (ScopeFilter::Annotated, "有标注"),
                        ]
                        .into_iter()
                        .map(move |(kind, title)| {
                            dynamic(move || {
                                button(title, "", s.source.get() == kind, move || {
                                    s.marked.set(vec![]);
                                    if matches!(
                                        kind,
                                        ScopeFilter::Staged
                                            | ScopeFilter::Excluded
                                            | ScopeFilter::Annotated
                                            | ScopeFilter::Linked
                                    ) {
                                        s.filter.set(Filter::All);
                                    }
                                    s.source.set(kind)
                                })
                                .h(px(29.))
                            })
                        }),
                    ),
                )
                .child(
                    row(6.)
                        .flex_wrap()
                        .child(dynamic(move || {
                            let i = s.ordering.get();
                            button(
                                ["加载顺序", "名称 ↑", "名称 ↓", "原名 ↑", "分组 ↑", "作者 ↑"][i],
                                SORT,
                                i != 0,
                                move || s.ordering.set((i + 1) % 6),
                            )
                            .h(px(29.))
                        }))
                        .child(
                            button("全选结果", "", false, move || {
                                s.marked
                                    .set(rows.with(|v| v.iter().map(|e| e.id.clone()).collect()));
                                expanded.set(false)
                            })
                            .h(px(29.)),
                        )
                        .child(label("Ctrl 多选 · Shift 连选", 12., SOFT)),
                )
                .child(
                    row(6.).flex_wrap().children(
                        [(true, "启用筛选结果"), (false, "停用筛选结果")]
                            .into_iter()
                            .map(move |(enable, title)| {
                                button(title, "", false, move || {
                                    let ids: Vec<_> = rows.with(|v| {
                                        v.iter()
                                            .filter(|e| {
                                                e.order.is_none() == enable
                                                    && (enable
                                                        || e.id.as_str() != "ludeon.rimworld")
                                            })
                                            .map(|e| e.id.clone())
                                            .collect()
                                    });
                                    if ids.is_empty() {
                                        s.message.set("没有符合条件的模组".into())
                                    } else {
                                        s.ask(
                                            format!(
                                                "{title} · 共 {} 项，保存配置后生效",
                                                ids.len()
                                            ),
                                            Cmd::SetEnabled(ids, enable),
                                        )
                                    }
                                })
                            }),
                    ),
                )
        }))
        .child(dynamic(move || {
            (!s.marked.with(Vec::is_empty)).then(|| organize::batch(s))
        }))
        .child(table)
        .child(
            row(6.)
                .flex_wrap()
                .p(px(9.))
                .border_t_1()
                .border_color(rgb(EDGE))
                .child(dynamic(move || {
                    button("撤销", "", false, move || s.send(Cmd::Undo))
                        .opacity(if s.model.get().undo == 0 { 0.55 } else { 1. })
                        .h(px(30.))
                }))
                .child(dynamic(move || {
                    button("重做", "", false, move || s.send(Cmd::Redo))
                        .opacity(if s.model.get().redo == 0 { 0.55 } else { 1. })
                        .h(px(30.))
                }))
                .child(view().flex_1())
                .child(
                    button("查看更改", "", false, move || {
                        s.send(Cmd::PreviewChanges)
                    })
                    .h(px(30.)),
                )
                .child(button("预览排序", "", false, move || s.send(Cmd::PreviewSort)).h(px(30.))),
        );
    view()
        .flex_row()
        .flex_1()
        .min_h(px(0.))
        .p(px(14.))
        .gap(px(14.))
        .child(dynamic(move || {
            (!compact(s) || !s.detail.get() || current.get().is_none()).then(|| browser.clone())
        }))
        .child(dynamic(move || {
            if compact(s) && !s.detail.get() {
                return None;
            }
            let entry = current.get()?;
            let width = (s.width.get() * 0.32).clamp(264., 380.);
            Some(
                if compact(s) {
                    view().flex_1()
                } else {
                    view().w(px(width))
                }
                .child(inspector(s, entry)),
            )
        }))
}
