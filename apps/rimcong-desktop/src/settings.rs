use super::*;
use tools::{block, choose, title};

pub fn workshop_id(m: &ModRecord) -> Option<u64> {
    m.workshop_id()
}
fn workshop_url(query: &str) -> String {
    if let Ok(id) = query.trim().parse::<u64>() {
        return format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}");
    }
    let encoded = query
        .trim()
        .bytes()
        .map(|c| format!("%{c:02X}"))
        .collect::<String>();
    format!("https://steamcommunity.com/workshop/browse/?appid=294100&searchtext={encoded}")
}
pub fn open_workshop(s: State, q: &str) {
    let url = workshop_url(q);
    spawn(async move {
        if !open_url(url).await {
            s.message.set("无法打开浏览器".into())
        }
    });
}
pub fn workshop(s: State) -> View {
    let m = s.model.get();
    let installed: HashSet<_> = m.mods.iter().map(|m| &m.id).collect();
    let missing: std::collections::BTreeSet<_> = m
        .active
        .iter()
        .chain(
            m.mods
                .iter()
                .filter(|v| m.active.contains(&v.id))
                .flat_map(|v| &v.requires),
        )
        .filter(|id| !installed.contains(id))
        .collect();
    title(
        "Steam 创意工坊",
        "输入关键词或数字工坊 ID，在 Steam 官方页面订阅。下载完成后点击重新扫描。",
    )
    .child(
        row(8.)
            .child(field_box().child(icon(SEARCH, SOFT, 17.)).child(field(
                "模组名称或工坊 ID",
                s.workshop,
                |_| {},
            )))
            .child(button("打开工坊", GLOBE, true, move || {
                open_workshop(s, &s.workshop.get())
            })),
    )
    .child(source_panel(s))
    .child(block().child(heading("SteamCMD 批量下载",16.)).child(label("在上方输入数字 ID，用逗号分隔。需要 PATH 中的 steamcmd。匿名下载到 SteamCMD 自己的库，不会自动安装到游戏目录。",14.,SOFT))
        .child(row(8.).flex_wrap().child(button("提交下载",ADD,false,move||{let raw=s.workshop.get();s.ask(format!("使用 SteamCMD 匿名下载这些项目？ {raw}"),Cmd::Download(raw))}))
        .child(dynamic(move||(!s.downloads.get().is_empty()).then(||button("任务结果","",false,move||s.show("SteamCMD 输出",s.downloads.get())))))))
    .child(
        block()
            .child(heading(
                format!("缺失的模组和前置  ·  {}", missing.len()),
                16.,
            ))
            .when(missing.is_empty(), |v| {
                v.child(label("启用清单及其直接前置均已安装", 14., MINT))
            })
            .children(missing.into_iter().map(|id| {
                let query = id.to_string();
                row(8.)
                    .child(label(query.clone(), 14., INK).flex_1())
                    .child(button("搜索", SEARCH, false, move || {
                        open_workshop(s, &query)
                    }))
            })),
    )
    .child(
        block()
            .child(heading(
                format!(
                    "本地工坊模组  ·  {}",
                    m.mods
                        .iter()
                        .filter(|v| v.source == Source::Workshop)
                        .count()
                ),
                16.,
            ))
            .child(
                row(8.)
                    .flex_wrap()
                    .child(button("浏览已安装", PACKAGE, false, move || {
                        s.go(Page::Mods);
                        s.search("");
                        s.filter.set(Filter::All);
                        s.source.set(ScopeFilter::Workshop)
                    }))
                    .child(button("重新扫描", SCAN, false, move || s.reload())),
            ),
    )
}
fn source_panel(s: State) -> View {
    use rimcong_service::Archive;
    let m = s.model.get();
    let known: HashSet<_> = m
        .mods
        .iter()
        .filter_map(ModRecord::workshop_id)
        .map(|n| n.to_string())
        .collect();
    let items = s.collection.get();
    let pending: Vec<_> = items
        .iter()
        .filter(|v| !known.contains(*v))
        .cloned()
        .collect();
    let dest = m
        .instance
        .as_ref()
        .map(|i| i.root.join("Mods").display().to_string())
        .unwrap_or_default();
    let confirm = move |src: Archive| {
        s.ask(
            format!("仅安装可信来源。写入所有共享此游戏目录的实例 {dest}，不覆盖已有模组，继续？"),
            Cmd::Install(src),
        )
    };
    let local = confirm.clone();
    let mut v=block().child(heading("合集与外部来源",16.)).child(label("上方可填 Steam 合集 ID、GitHub / GitLab 仓库主页或 HTTPS ZIP 链接。仓库安装默认分支快照。",13.,SOFT)).child(row(6.).flex_wrap().child(button("解析合集","",false,move||s.send(Cmd::Collection(s.workshop.get())))).child(button("安装链接","",false,move||confirm(Archive::Url(s.workshop.get())))).child(button("本地 ZIP",FOLDER,false,move||{let ask=local.clone();choose(s,"zip",move|p|ask(Archive::File(p)))})));
    if !items.is_empty() {
        v = v.child(
            row(6.)
                .flex_wrap()
                .child(badge(
                    format!("共 {} · 缺失 {}", items.len(), pending.len()),
                    BLUE,
                ))
                .child(button("查看全部", "", false, move || {
                    s.show("工坊合集", items.clone())
                }))
                .children(pending.chunks(50).enumerate().map(|(i, chunk)| {
                    let ids = chunk.join(",");
                    button(format!("填入缺失项 {}", i + 1), "", false, move || {
                        s.workshop.set(ids.clone())
                    })
                })),
        );
    }
    v
}
fn path_line(s: State, title: &'static str, p: &std::path::Path) -> View {
    let path = p.to_path_buf();
    row(9.)
        .child(
            view()
                .flex_1()
                .gap(px(4.))
                .child(label(title, 12., SOFT))
                .child(label(path.display().to_string(), 14., INK)),
        )
        .child(button("复制", "", false, move || {
            s.copy(path.display().to_string());
        }))
}
fn toggle(name: &'static str, value: Signal<bool>, action: impl Fn() + Copy + 'static) -> View {
    row(8.)
        .child(label(name, 14., INK).flex_1())
        .child(dynamic(move || {
            button(
                if value.get() {
                    "已开启"
                } else {
                    "已关闭"
                },
                "",
                value.get(),
                action,
            )
        }))
}
pub fn settings(s: State) -> View {
    let m = s.model.get();
    let options = s.installations.get();
    let mut page = title(
        "实例与设置",
        "显示偏好和严格模式保存在当前实例中。切换实例不会更改默认值。",
    )
    .child(
        block()
            .child(toggle(
                "严格模式 · 有告警时阻止写入",
                s.strict,
                move || s.send(Cmd::Preferences(!s.strict.get(), s.dense.get())),
            ))
            .child(toggle(
                "紧凑列表 · 每行显示一个模组名称",
                s.dense,
                move || s.send(Cmd::Preferences(s.strict.get(), !s.dense.get())),
            )),
    )
    .child(block().child(heading("键盘操作", 16.)).child(label(
        "Ctrl+S   保存配置      Ctrl+R   重新扫描      Esc   返回或取消",
        14.,
        SOFT,
    )));
    if let Some(i) = &m.instance {
        page = page.child(
            block()
                .child(heading("当前实例", 16.))
                .child(label(
                    format!(
                        "{:?}  /  {:?}   ·   {} 个模组   ·   {} 个缓存命中",
                        i.platform,
                        i.launcher,
                        m.mods.len(),
                        m.hits
                    ),
                    13.,
                    BLUE,
                ))
                .child(path_line(s, "游戏目录", &i.root))
                .child(path_line(s, "配置文件", &i.config))
                .when_some(i.workshop.as_ref(), |v, p| {
                    v.child(path_line(s, "工坊目录", p))
                })
                .child(row(8.).child(button("预览启动命令", PLAY, false, move || {
                    s.send(Cmd::LaunchPreview)
                }))),
        );
    }
    page = page
        .child(heading("已注册实例", 17.))
        .when(options.registered.is_empty(), |v| {
            v.child(label("尚未注册实例", 14., SOFT))
        });
    for (name, i) in options.registered {
        let path = i.config.display().to_string();
        let current = m.config.as_ref() == Some(&i.config);
        let default = options.default.as_ref() == Some(&name);
        let set = name.clone();
        let remove = name.clone();
        page = page.child(
            block()
                .child(
                    row(9.)
                        .child(heading(name.clone(), 15.).flex_1())
                        .child(if default {
                            badge("默认", BLUE)
                        } else {
                            button("设为默认", "", false, move || {
                                s.ask(
                                    format!("将 {set} 设为默认实例？"),
                                    Cmd::SetDefault(set.clone()),
                                )
                            })
                        })
                        .when(!current, |v| {
                            v.child(button("移除", "", false, move || {
                                s.ask(
                                    format!("移除注册项 {remove}？将保留全部文件。"),
                                    Cmd::Unregister(remove.clone()),
                                )
                            }))
                        })
                        .child(if current {
                            badge("使用中", MINT)
                        } else {
                            button("切换", "", false, move || {
                                s.ask(
                                    format!("切换到 {name}？后续保存将写入 {path}"),
                                    Cmd::Switch(name.clone()),
                                )
                            })
                        }),
                )
                .child(label(i.config.display().to_string(), 13., SOFT)),
        );
    }
    let [name, root, config, workshop] = s.registration;
    page = page.child(heading("注册本地实例", 17.)).child(label(
        "可从发现结果填入路径。仅注册，不切换当前实例。",
        14.,
        SOFT,
    ));
    for i in options.found {
        page = page.child(
            row(10.)
                .child(label(i.config.display().to_string(), 13., BLUE).flex_1())
                .child(button("填入路径", "", false, move || {
                    root.set(i.root.display().to_string());
                    config.set(i.config.display().to_string());
                    workshop.set(
                        i.workshop
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default(),
                    )
                })),
        );
    }
    let mut form = block().child(row(8.).child(field_box().child(field("实例名称", name, |_| {}))));
    for (hint, val, ext) in [
        ("游戏目录", root, ""),
        ("ModsConfig.xml", config, "xml"),
        ("工坊目录（可选）", workshop, ""),
    ] {
        form = form.child(
            row(8.)
                .child(field_box().child(field(hint, val, |_| {})))
                .child(button("浏览", FOLDER, false, move || {
                    choose(s, ext, move |p| val.set(p.display().to_string()))
                })),
        );
    }
    page.child(
        form.child(row(8.).child(button("注册实例", ADD, true, move || {
            s.send(Cmd::Register(
                name.get(),
                root.get().into(),
                config.get().into(),
                (!workshop.get().is_empty()).then(|| workshop.get().into()),
            ))
        }))),
    )
}
#[cfg(test)]
#[test]
fn workshop_targets() {
    assert!(workshop_url("123").ends_with("?id=123"));
    assert!(workshop_url("汉&").ends_with("%E6%B1%89%26"));
}
