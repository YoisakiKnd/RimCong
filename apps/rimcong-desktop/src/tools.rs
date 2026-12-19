use super::*;
use nsh_core::file_dialog::{FileFilter, OpenDialog, SaveDialog};
use rimcong_service::RuleChange;
use std::path::PathBuf;

pub fn choose(s: State, ext: &'static str, action: impl FnOnce(PathBuf) + 'static) {
    spawn(async move {
        let dialog = if ext.is_empty() {
            OpenDialog::folders()
        } else if ext == "log" {
            OpenDialog::files()
        } else {
            OpenDialog::files().filter(FileFilter::new(ext, [ext]))
        };
        match pick_paths(dialog).await {
            Ok(Some(paths)) => {
                if let Some(p) = paths.into_iter().next() {
                    action(p)
                }
            }
            Ok(None) => (),
            Err(err) => s.message.set(err),
        }
    });
}
fn export(s: State, name: String) {
    spawn(async move {
        let dialog = SaveDialog::new()
            .file_name("RimCong.json")
            .filter(FileFilter::new("JSON", ["json"]));
        match pick_save_path(dialog).await {
            Ok(Some(path)) => s.send(Cmd::ExportProfile(name, path)),
            Err(e) => s.message.set(e),
            _ => (),
        }
    });
}
pub fn block() -> View {
    view()
        .gap(px(10.))
        .p(px(15.))
        .rounded(px(9.))
        .bg(rgb(HOVER))
}
pub fn title(text: &'static str, hint: &'static str) -> View {
    view()
        .gap(px(14.))
        .child(heading(text, 22.))
        .child(label(hint, 14., SOFT))
}
pub fn save_named(s: State, cmd: Cmd, name: &str) {
    if s.model.get().profiles.iter().any(|p| p == name) {
        s.ask(format!("覆盖已有方案「{name}」？"), cmd)
    } else {
        s.send(cmd)
    }
}
fn profiles(s: State) -> View {
    let model = s.model.get();
    title(
        "模组方案",
        "保存当前加载顺序，或从 JSON 导入。应用后可以撤销，保存配置后生效。",
    )
    .child(
        row(8.)
            .child(field_box().child(field("方案名称", s.profile, |_| {}).test_id("profile-name")))
            .child(button("存为方案", SAVE, true, move || {
                let name = s.profile.get().trim().to_owned();
                save_named(s, Cmd::SaveProfile(name.clone()), &name)
            }))
            .child(button("导入", FOLDER, false, move || {
                choose(s, "json", move |path| {
                    let mut name = s.profile.get().trim().to_owned();
                    if name.is_empty() {
                        name = path
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    }
                    save_named(s, Cmd::ImportProfile(name.clone(), path), &name)
                })
            })),
    )
    .child(exchange::panel(s))
    .child(dynamic(move || {
        let base = s.compare.get();
        (!base.is_empty()).then(|| {
            row(8.)
                .child(label(format!("对比基准  ·  {base}"), 14., BLUE).flex_1())
                .child(button("清除", CLOSE, false, move || {
                    s.compare.set(String::new())
                }))
        })
    }))
    .when(model.profiles.is_empty(), |v| {
        v.child(block().child(label("尚未保存方案 · 输入名称保存第一份清单", 14., SOFT)))
    })
    .children(model.profiles.iter().map(|name| {
        let [apply, diff, base, out, del] = std::array::from_fn(|_| name.clone());
        block()
            .child(
                row(9.)
                    .child(icon(STACK, BLUE, 18.))
                    .child(heading(name.clone(), 16.).flex_1())
                    .child(button("应用", "", false, move || {
                        s.send(Cmd::ApplyProfile(apply.clone()))
                    })),
            )
            .child(
                row(8.)
                    .flex_wrap()
                    .child(button("对比", "", false, move || {
                        let a = s.compare.get();
                        s.send(if a.is_empty() {
                            Cmd::DiffProfile(diff.clone())
                        } else {
                            Cmd::CompareProfiles(a, diff.clone())
                        })
                    }))
                    .child(button("设为基准", "", false, move || {
                        s.compare.set(base.clone())
                    }))
                    .child(button("导出", "", false, move || export(s, out.clone())))
                    .child(button("删除", "", false, move || {
                        s.ask(
                            format!("永久删除方案「{del}」？"),
                            Cmd::DeleteProfile(del.clone()),
                        )
                    })),
            )
    }))
}
fn saves(s: State) -> View {
    title(
        "从存档提取模组",
        "读取 .rws 文件的开头，先对比版本和缺失项，再提取到编辑区。不会写入存档。",
    )
    .child(
        block()
            .child(
                row(10.)
                    .child(field_box().child(field("选择文件或粘贴 .rws 路径", s.save, |_| {})))
                    .child(button("浏览", FOLDER, false, move || {
                        choose(s, "rws", move |p| s.save.set(p.display().to_string()))
                    })),
            )
            .child(
                row(8.)
                    .flex_wrap()
                    .child(button("对比当前清单", STACK, true, move || {
                        s.send(Cmd::CompareSave(s.save.get().into()))
                    }))
                    .child(button("提取清单", "", false, move || {
                        s.ask(
                            "用存档中的清单替换当前编辑？",
                            Cmd::ExtractProfileFromSave(s.save.get().into()),
                        )
                    })),
            ),
    )
}
fn backups(s: State) -> View {
    let m = s.model.get();
    title(
        "配置备份",
        "写入时自动保留最近 20 个旧版本。恢复会直接写入 ModsConfig.xml，请先关闭游戏。",
    )
    .when(m.backups.is_empty(), |v| {
        v.child(block().child(label("当前实例还没有配置备份", 14., SOFT)))
    })
    .children(m.backups.iter().enumerate().map(|(index, id)| {
        let [compare, restore] = [id.clone(), id.clone()];
        let date = id
            .parse::<i64>()
            .map(|ns| {
                chrono::DateTime::from_timestamp_nanos(ns)
                    .with_timezone(&chrono::Local)
                    .format("%Y-%m-%d  %H:%M:%S")
                    .to_string()
            })
            .unwrap_or_default();
        block()
            .child(
                row(10.)
                    .flex_wrap()
                    .child(icon(HISTORY, BLUE, 18.))
                    .child(heading(date, 16.))
                    .when(index == 0, |v| v.child(badge("最新", MINT)))
                    .child(view().flex_1())
                    .child(button("对比", "", false, move || {
                        s.send(Cmd::CompareBackup(compare.clone()))
                    }))
                    .child(button("恢复", "", false, move || {
                        s.ask(
                            format!("确认恢复备份 {restore}？将直接写入当前实例。"),
                            Cmd::RestoreBackup(restore.clone()),
                        )
                    })),
            )
            .child(label(id.clone(), 12., SOFT))
    }))
}
fn edit(s: State, change: RuleChange) {
    let parse = |s: Signal<String>| PackageId::try_from(s.get());
    if let (Ok(a), Ok(b)) = (parse(s.rule_a), parse(s.rule_b)) {
        s.send(Cmd::EditRule(a, b, change))
    } else {
        s.message.set("请填写两个有效的包名".into())
    }
}
fn rules(s: State) -> View {
    let m = s.model.get();
    let edges = m.explanation.clone();
    title(
        "加载规则",
        "用户规则将立即写入当前实例。顺序调整可在预览后应用。",
    )
    .child(
        row(8.)
            .flex_wrap()
            .child(badge(format!("用户顺序规则  {}", m.rules.len()), PEACH))
            .child(badge(format!("社区顺序规则  {}", m.community_count), BLUE))
            .child(button("预览排序", SORT, true, move || {
                s.send(Cmd::PreviewSort)
            }))
            .child(button("排序依据", "", false, move || {
                s.show("生效和忽略的约束", edges.clone())
            })),
    )
    .child(
        block()
            .child(heading("指定两个模组的顺序", 16.))
            .child(
                row(8.)
                    .child(label("A", 14., PEACH))
                    .child(field_box().child(
                        field("第一个模组的 packageId", s.rule_a, |_| {}).test_id("rule-a"),
                    )),
            )
            .child(
                row(8.)
                    .child(label("B", 14., BLUE))
                    .child(field_box().child(
                        field("第二个模组的 packageId", s.rule_b, |_| {}).test_id("rule-b"),
                    )),
            )
            .child(
                row(8.)
                    .flex_wrap()
                    .child(button("A 在 B 之前", "", false, move || {
                        edit(s, RuleChange::Before)
                    }))
                    .child(button("A 在 B 之后", "", false, move || {
                        edit(s, RuleChange::After)
                    }))
                    .child(button("调换", "", false, move || {
                        let a = s.rule_a.get();
                        s.rule_a.set(s.rule_b.get());
                        s.rule_b.set(a)
                    })),
            ),
    )
    .child(
        block()
            .child(heading("导入 RimSort 规则", 16.))
            .child(label(
                "选择包含 communityRules.json 或 userRules.json 的文件夹。",
                14.,
                SOFT,
            ))
            .child(row(8.).child(button("选择目录", FOLDER, false, move || {
                choose(s, "", move |p| {
                    s.ask(
                        format!("从 {} 导入并替换同名规则文件？", p.display()),
                        Cmd::ImportRules(p),
                    )
                })
            }))),
    )
    .children(m.rules.iter().map(|(a, b)| {
        let (a, b) = (a.clone(), b.clone());
        row(9.)
            .child(label(format!("{a}  →  {b}"), 14., INK).flex_1())
            .child(button("移除", "", false, move || {
                s.ask(
                    "删除这两个模组之间的用户顺序规则？",
                    Cmd::EditRule(a.clone(), b.clone(), RuleChange::Remove),
                )
            }))
    }))
}
fn health(s: State) -> View {
    let m = s.model.get();
    let (version, other): (Vec<_>, Vec<_>) =
        m.warnings.iter().partition(|w| w.contains(" 未声明支持 "));
    let mut page = title(
        "模组诊断",
        "补齐前置会递归启用已安装的依赖。缺失的模组需要先安装，再重新扫描。",
    )
    .child(
        row(8.)
            .flex_wrap()
            .child(if m.blocked {
                badge("存在阻断项", RED)
            } else {
                badge("无阻断项", MINT)
            })
            .child(button("补齐前置", ADD, false, move || {
                s.send(Cmd::CompleteDependencies)
            }))
            .child(button("预览排序", SORT, false, move || {
                s.send(Cmd::PreviewSort)
            })),
    );
    page = page.child(exchange::diagnostics(s));
    for (title, lines, color) in [("需要检查", other, RED), ("未声明版本支持", version, PEACH)]
    {
        page = page.child(
            label(format!("{title}   {}", lines.len()), 16., color)
                .font_weight(FontWeight::SEMIBOLD),
        );
        if color == PEACH && !lines.is_empty() {
            page = page.child(label(
                "作者没有列出当前游戏版本，模组仍有可能正常运行。",
                14.,
                SOFT,
            ));
        }
        for line in lines {
            let id = line
                .split_whitespace()
                .find_map(|word| m.active.iter().find(|id| id.as_str() == word))
                .cloned();
            let mut item = row(10.)
                .py(px(5.))
                .child(view().size(px(6.)).rounded_full().bg(rgb(color)))
                .child(label(line.clone(), 14., INK).flex_1());
            if let Some(id) = id {
                item =
                    item.child(button("定位", "", false, move || s.locate(id.clone())).h(px(29.)));
            }
            page = page.child(item);
        }
    }
    page
}
pub fn tools(s: State, page: Page) -> View {
    view()
        .flex_1()
        .p(px(14.))
        .child(
            card()
                .flex_1()
                .child(scroll().flex_1().child(view().p(px(20.)).child(dynamic(
                    move || match page {
                        Page::Profiles => profiles(s),
                        Page::Saves => saves(s),
                        Page::Health => health(s),
                        Page::Rules => rules(s),
                        Page::Backups => backups(s),
                        Page::Settings => settings::settings(s),
                        Page::Workshop => settings::workshop(s),
                        Page::Mods => unreachable!(),
                    },
                )))),
        )
}
