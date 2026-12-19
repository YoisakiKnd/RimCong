use super::*;
use nsh_core::file_dialog::{FileFilter, OpenDialog, SaveDialog};
fn export(s: State, f: Format, file: &'static str) {
    spawn(async move {
        match pick_save_path(SaveDialog::new().file_name(file)).await {
            Ok(Some(p)) => s.send(Cmd::ExportList(f, s.profile.get(), Some(p))),
            Err(e) => s.message.set(e),
            _ => (),
        }
    });
}
fn load(s: State, src: ListInput) {
    s.incoming.set(None);
    s.send(Cmd::ReadList(src))
}
pub fn panel(s: State) -> View {
    let mut v=tools::block().child(heading("与 RimCrow 交换清单",16.))
 .child(label("支持 RC / RMM1 分享码、XML、RML、JSON、存档、包名或已安装的工坊 ID。先预览差异，再决定是否应用。",13.,SOFT))
 .child(row(7.).flex_wrap().child(button("从剪贴板预览","",false,move||{spawn(async move{load(s,ListInput::Text(clipboard_text().await))});}))
 .child(button("选择清单",FOLDER,false,move||{spawn(async move{
 let dialog=OpenDialog::files().filter(FileFilter::new("加载清单",["xml","json","rml","txt","rws"]));match pick_paths(dialog).await{Ok(Some(mut files))=>if let Some(p)=files.pop(){load(s,ListInput::File(p))},Err(e)=>s.message.set(e),_=>()}
 });}))
 .child(button("复制分享码","",true,move||s.send(Cmd::ExportList(Format::Code,s.profile.get(),None)))));
    if let Some(p) = s.incoming.get() {
        let data = p.clone();
        let m = s.model.get();
        let installed: HashSet<_> = m.mods.iter().map(|m| &m.id).collect();
        let ids = p
            .active
            .iter()
            .zip(&p.steam_ids)
            .filter(|(id, ws)| {
                !installed.contains(id) && !ws.is_empty() && ws.parse::<u64>().is_ok()
            })
            .map(|(_, ws)| ws.clone())
            .collect::<Vec<_>>()
            .join(",");
        v = v.child(
            row(6.)
                .flex_wrap()
                .child(badge(format!("待导入 · {} 项", p.active.len()), MINT))
                .child(button("应用清单", "", true, move || {
                    s.ask(
                        "用导入清单替换当前编辑？可以撤销。",
                        Cmd::ApplyList(p.clone()),
                    )
                }))
                .child(button("另存方案", "", false, move || {
                    let name = s.profile.get().trim().to_owned();
                    if name.is_empty() {
                        s.message.set("请先填写上方方案名称".into());
                        return;
                    }
                    tools::save_named(s, Cmd::StoreList(name.clone(), data.clone()), &name)
                }))
                .when(!ids.is_empty(), |v| {
                    v.child(button("缺失项转工坊", "", false, move || {
                        s.workshop.set(ids.clone());
                        s.go(Page::Workshop)
                    }))
                })
                .child(button("清除预览", "", false, move || {
                    s.incoming.set(None)
                })),
        );
    }
    v.child(
        row(6.)
            .flex_wrap()
            .child(label("导出当前清单", 13., SOFT))
            .children(
                [
                    ("配置 XML", Format::Config, "ModsConfig.xml"),
                    ("ModList", Format::ModList, "ModList.xml"),
                    ("RML", Format::Rml, "RimCong.rml"),
                    ("包名", Format::Text, "Packages.txt"),
                    ("工坊 ID", Format::Workshop, "Workshop.txt"),
                    ("Markdown", Format::Markdown, "RimCong.md"),
                ]
                .into_iter()
                .map(move |(name, f, file)| {
                    button(name, "", false, move || export(s, f, file)).h(px(29.))
                }),
            ),
    )
}
pub fn diagnostics(s: State) -> View {
    tools::block().child(heading("日志排错与贴图优化",16.)).child(label("本地聚合 Player.log 或 HugsLib 日志。贴图检查仅扫描启用的非官方模组，转换需要 todds。",13.,SOFT))
 .child(row(6.).flex_wrap().child(button("分析日志",FOLDER,false,move||tools::choose(s,"log",move|p|s.send(Cmd::AnalyzeLog(p)))))
 .child(button("检查贴图","",false,move||{s.message.set("正在检查 PNG 和 DDS…".into());s.send(Cmd::Textures(None))}))
 .children([("高质量 BC7",false),("紧凑 BC1",true)].into_iter().map(move|(name,compact)|button(name,"",false,move||s.ask(format!("用 {name} 在启用的本地和工坊模组目录生成 DDS？保留 PNG 和已有 DDS。"),Cmd::Textures(Some(compact)))))))
}
