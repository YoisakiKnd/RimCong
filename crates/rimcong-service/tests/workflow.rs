use rimcong_domain::{InstanceConfig, PackageId};
use rimcong_service::{AppCommand, Session, instance};
use std::{fs, path::Path};
use tempfile::tempdir;
fn id(s: &str) -> PackageId {
    s.to_string().try_into().unwrap()
}
fn write(dir: &Path, name: &str, data: &str) {
    let file = dir.join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, data).unwrap()
}
fn game(root: &Path) -> InstanceConfig {
    write(
        root,
        "Data/Core/About/About.xml",
        "<ModMetaData><name>Core</name><packageId>ludeon.rimworld</packageId></ModMetaData>",
    );
    write(
        root,
        "Mods/A/about/about.xml",
        "<ModMetaData><name>中文扩展</name><packageId>Mod.A</packageId><modDependenciesByVersion><v1.6><li><packageId>mod.b</packageId></li></v1.6></modDependenciesByVersion></ModMetaData>",
    );
    write(
        root,
        "Workshop/123/About/About.xml",
        "<ModMetaData><name>B</name><packageId>MOD.B</packageId></ModMetaData>",
    );
    write(
        root,
        "Mods/A/LoadFolders.xml",
        "<loadFolders><v1.6><li>Common</li></v1.6></loadFolders>",
    );
    write(root, "Mods/Broken/About/About.xml", "<bad>");
    write(
        root,
        "Config/ModsConfig.xml",
        "<ModsConfigData><version>1.6.4200</version><activeMods><li>mod.a</li><li>mod.b</li><li>ludeon.rimworld</li></activeMods><other>keep</other></ModsConfigData>",
    );
    instance(
        root.into(),
        root.join("Config/ModsConfig.xml"),
        Some(root.join("Workshop")),
    )
}
#[test]
fn scan_cache_search_and_save() {
    let tmp = tempdir().unwrap();
    let i = game(tmp.path());
    let mut s = Session::open(i.clone()).unwrap();
    assert_eq!(s.mods.len(), 3);
    assert_eq!(s.warnings.len(), 1);
    assert_eq!(s.hits, 0);
    assert_eq!(s.search("文扩").unwrap(), [id("mod.a")]);
    assert!(s.search("\" OR *").unwrap().is_empty());
    assert_eq!(
        s.mods
            .iter()
            .find(|m| m.id == id("mod.a"))
            .unwrap()
            .load_folders,
        ["Common"]
    );
    s.sort().unwrap();
    assert_eq!(s.active, [id("ludeon.rimworld"), id("mod.b"), id("mod.a")]);
    s.save().unwrap();
    let xml = fs::read_to_string(&i.config).unwrap();
    assert!(xml.contains("<other>keep</other>"));
    assert_eq!(Session::open(i.clone()).unwrap().hits, 3);
    write(
        tmp.path(),
        "Mods/A/LoadFolders.xml",
        "<loadFolders><v1.6><li>Second</li></v1.6></loadFolders>",
    );
    assert_eq!(Session::open(i.clone()).unwrap().hits, 2);
    fs::write(&i.config, "external edit").unwrap();
    assert!(s.save().is_err());
    assert_eq!(fs::read_to_string(i.config).unwrap(), "external edit");
}
#[test]
fn explain_cycles_and_break_with_override() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let i = game(root);
    write(
        root,
        "Config/.rimcong/communityRules.json",
        r#"{"rules":{"mod.a":{"loadBefore":{"ludeon.rimworld":{},"bad target":{}}},"ludeon.rimworld":{"loadBefore":{"mod.b":{}}}}}"#,
    );
    let mut s = Session::open(i.clone()).unwrap();
    let old = s.active.clone();
    let r = s.report();
    assert_eq!(r.cycles.len(), 1);
    assert!(r.cycles[0].iter().any(|v| v.contains("Community")));
    assert!(r.warnings.iter().any(|w| w.contains("bad target")));
    assert!(s.sort().is_err());
    assert_eq!(s.active, old);
    assert!(s.save().is_err());
    write(
        root,
        "Config/.rimcong/userRules.json",
        r#"{"mod.a":{"loadAfter":{"ludeon.rimworld":{}}}}"#,
    );
    let mut s = Session::open(i).unwrap();
    s.sort().unwrap();
    assert_eq!(s.active[0], id("ludeon.rimworld"));
}
#[test]
fn profile_diff_and_save_extraction() {
    let tmp = tempdir().unwrap();
    let i = game(tmp.path());
    let mut s = Session::open(i.clone()).unwrap();
    s.save_profile("a").unwrap();
    let old = s.active.clone();
    write(
        tmp.path(),
        "test.rws",
        "<savegame><meta><modIds><li>Mod.A</li><li>Missing</li></modIds></meta>",
    );
    s.handle(AppCommand::ExtractProfileFromSave(
        tmp.path().join("test.rws"),
    ))
    .unwrap();
    assert!(s.report().blocked);
    assert!(s.save().is_err());
    assert!(!s.diff(&s.profile("a").unwrap()).is_empty());
    s.handle(AppCommand::ApplyProfile("a".into())).unwrap();
    assert_eq!(old, s.active);
    assert_eq!(Session::open(i).unwrap().profile("a").unwrap().active, old);
}
#[test]
fn strict_save_checks_report_and_profile_rolls_back_on_external_edit() {
    let tmp = tempdir().unwrap();
    let i = game(tmp.path());
    fs::remove_dir_all(tmp.path().join("Mods/Broken")).unwrap();
    let mut s = Session::open(i.clone()).unwrap();
    assert!(s.warnings.is_empty());
    s.active.retain(|v| v != &id("mod.b"));
    let original = fs::read(&i.config).unwrap();
    assert!(s.save_checked(true).is_err());
    assert_eq!(fs::read(&i.config).unwrap(), original);
    fs::write(&i.config, "external edit").unwrap();
    assert!(s.save_with_profile(false, Some("partial")).is_err());
    assert!(s.profiles().unwrap().is_empty());
    assert_eq!(fs::read_to_string(&i.config).unwrap(), "external edit");
}
#[test]
fn lowercase_mod_metadata_is_scanned_and_searchable() {
    let tmp = tempdir().unwrap();
    let i = game(tmp.path());
    write(
        tmp.path(),
        "Mods/Translation/About/About.xml",
        "<modMetaData><name>汉化</name><packageId>test.zh</packageId></modMetaData>",
    );
    let s = Session::open(i).unwrap();
    assert_eq!(s.search("汉化").unwrap(), [id("test.zh")]);
}
#[test]
fn core_prerequisites_run_before_unrelated_mods() {
    let tmp = tempdir().unwrap();
    let i = game(tmp.path());
    write(
        tmp.path(),
        "Mods/Pre/About/About.xml",
        "<ModMetaData><name>ZZZ</name><packageId>pre</packageId><loadBefore><li>ludeon.rimworld</li></loadBefore><modDependencies><li><packageId>mod.b</packageId></li></modDependencies></ModMetaData>",
    );
    let mut s = Session::open(i).unwrap();
    s.active.push(id("pre"));
    s.sort().unwrap();
    assert_eq!(
        s.active,
        [id("mod.b"), id("pre"), id("ludeon.rimworld"), id("mod.a")]
    );
}
#[test]
fn ambiguous_package_blocks_save() {
    let tmp = tempdir().unwrap();
    let i = game(tmp.path());
    write(
        tmp.path(),
        "Mods/Copy/About/About.xml",
        "<ModMetaData><packageId>mod.b</packageId></ModMetaData>",
    );
    let mut s = Session::open(i).unwrap();
    assert!(s.report().blocked);
    assert!(s.save().is_err());
}
#[test]
fn desktop_reports_unsaved_state_and_saved_config_path() {
    use rimcong_service::AppEvent;
    let tmp = tempdir().unwrap();
    let i = game(tmp.path());
    let mut s = Session::open(i.clone()).unwrap();
    let AppEvent::CatalogUpdated(preview) = s.handle(AppCommand::AutoSort).unwrap() else {
        panic!()
    };
    assert!(preview.dirty);
    assert!(preview.label.contains(i.config.to_str().unwrap()));
    let AppEvent::CatalogUpdated(saved) = s.handle(AppCommand::SaveModsConfig).unwrap() else {
        panic!()
    };
    assert!(!saved.dirty);
    assert!(saved.notice.contains("已保存"));
}
#[test]
fn history_dependencies_and_favorites_survive_rescan() {
    use AppCommand::*;
    let temp = tempdir().unwrap();
    let i = game(temp.path());
    let mut s = Session::open(i.clone()).unwrap();
    let original = s.active.clone();
    s.handle(SetEnabled(vec![id("mod.b"), id("ludeon.rimworld")], false))
        .unwrap();
    assert_eq!(s.active, [id("mod.a"), id("ludeon.rimworld")]);
    s.handle(CompleteDependencies).unwrap();
    assert!(s.active.contains(&id("mod.b")));
    s.handle(Undo).unwrap();
    assert!(!s.active.contains(&id("mod.b")));
    s.handle(Redo).unwrap();
    s.handle(Undo).unwrap();
    s.handle(Undo).unwrap();
    assert_eq!(s.active, original);
    s.handle(Toggle(id("mod.a"))).unwrap();
    assert!(s.handle(Redo).is_err());
    s.handle(Favorite(id("mod.a"))).unwrap();
    s.handle(Preferences(true, true)).unwrap();
    let rimcong_service::AppEvent::CatalogUpdated(m) = s.handle(RescanMods).unwrap() else {
        panic!()
    };
    assert_eq!(m.undo, 0);
    assert_eq!(m.preferences, (true, true));
    assert!(m.favorites.contains(&id("mod.a")));
    assert_eq!(m.active, original);
}
#[test]
fn desktop_backup_protects_disk_and_dirty_edits() {
    use AppCommand::*;
    let temp = tempdir().unwrap();
    let i = game(temp.path());
    let mut s = Session::open(i.clone()).unwrap();
    let original = fs::read(&i.config).unwrap();
    s.handle(AutoSort).unwrap();
    assert!(s.handle(SaveStrict).is_err());
    assert_eq!(fs::read(&i.config).unwrap(), original);
    s.handle(SaveModsConfig).unwrap();
    let sorted = fs::read(&i.config).unwrap();
    assert_ne!(sorted, original);
    let key = rimcong_service::backups(&i).unwrap()[0].clone();
    s.handle(CompareBackup(key.clone())).unwrap();
    s.handle(Undo).unwrap();
    assert!(s.handle(RestoreBackup(key.clone())).is_err());
    s.handle(Redo).unwrap();
    fs::write(&i.config, "external").unwrap();
    assert!(s.handle(RestoreBackup(key.clone())).is_err());
    assert_eq!(fs::read_to_string(&i.config).unwrap(), "external");
    fs::write(&i.config, sorted).unwrap();
    s.handle(RestoreBackup(key)).unwrap();
    assert_eq!(fs::read(&i.config).unwrap(), original);
    assert!(s.handle(Undo).is_err());
}
#[test]
fn desktop_rules_profiles_and_reports() {
    use AppCommand::*;
    use rimcong_service::{AppEvent, RuleChange};
    let temp = tempdir().unwrap();
    let i = game(temp.path());
    let mut s = Session::open(i.clone()).unwrap();
    let file = temp.path().join("out.json");
    s.handle(SaveProfile("首份".into())).unwrap();
    s.handle(ExportProfile("首份".into(), file.clone()))
        .unwrap();
    s.handle(ImportProfile("副本".into(), file)).unwrap();
    assert!(
        matches!(s.handle(CompareProfiles("首份".into(),"副本".into())).unwrap(),AppEvent::Report(_,lines) if lines.is_empty())
    );
    s.handle(DeleteProfile("副本".into())).unwrap();
    assert_eq!(s.profiles().unwrap(), ["首份"]);
    s.handle(Toggle(id("mod.a"))).unwrap();
    let edits = s.active.clone();
    let AppEvent::CatalogUpdated(m) = s
        .handle(EditRule(
            id("mod.b"),
            id("ludeon.rimworld"),
            RuleChange::Before,
        ))
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(m.rules.len(), 1);
    assert!(
        s.report()
            .explanation
            .iter()
            .any(|line| line.contains("(User)"))
    );
    s.handle(PreviewSort).unwrap();
    s.handle(PreviewChanges).unwrap();
    assert_eq!(edits, s.active);
    s.handle(EditRule(
        id("mod.b"),
        id("ludeon.rimworld"),
        RuleChange::Remove,
    ))
    .unwrap();
    assert_eq!(s.active, edits);
    write(
        temp.path(),
        "test.rws",
        "<savegame><meta><gameVersion>1.5</gameVersion><modIds><li>mod.missing</li></modIds></meta></savegame>",
    );
    let AppEvent::Report(_, lines) = s.handle(CompareSave(temp.path().join("test.rws"))).unwrap()
    else {
        panic!()
    };
    assert!(lines.iter().any(|l| l.contains("未安装")));
    assert_eq!(edits, s.active);
}
#[test]
fn external_lists_and_rimcrow_codes() {
    use rimcong_service::{AppEvent, Format, Input};
    let root = tempdir().unwrap();
    let mut session = Session::open(game(root.path())).unwrap();
    let original = session.active.clone();
    let foreign = "RC-185A1139-eNqLNtRRera1-8X6qUo6SoZ6Zko60Uo5pSmp-Xl6RZm55flFOSkgodz8FL0kkAojYyD5ZMfaZ9PalWKBEr7-LnpOUIlYHbC6RKXYWAA09xx1";
    for code in [foreign.to_string(), foreign.replacen("RC-", "RMM1-", 1)] {
        let p = session.load_list(Input::Text(code)).unwrap();
        assert_eq!(p.active, [id("ludeon.rimworld"), id("mod.b"), id("mod.a")]);
        assert_eq!(p.names[1], "中文");
        assert_eq!(p.steam_ids[1], "123");
    }
    assert!(
        session
            .load_list(Input::Text(foreign.replace("185A", "1234")))
            .is_err()
    );
    for f in [
        Format::Code,
        Format::ModList,
        Format::Config,
        Format::Rml,
        Format::Text,
    ] {
        let text = session.render_list(f, "a&b").unwrap();
        let p = session.load_list(Input::Text(text)).unwrap();
        assert_eq!(original, p.active);
    }
    let AppEvent::ListPreview(p, _, _) = session
        .handle(AppCommand::ReadList(Input::Text(
            r#"{"mods":[{"packageId":"Mod.B","workshopId":123}]}"#.into(),
        )))
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(p.steam_ids, ["123"]);
    assert_eq!(session.active, original);
    session.handle(AppCommand::ApplyList(p)).unwrap();
    session.handle(AppCommand::Undo).unwrap();
    assert_eq!(session.active, original);
    assert_eq!(
        session.load_list(Input::Text("123".into())).unwrap().active,
        [id("mod.b")]
    );
}
#[test]
fn organize_and_interlock() {
    use rimcong_service::{Action, AppCommand::*, AppEvent, Note};
    let root = tempdir().unwrap();
    let config = game(root.path());
    let mut s = Session::open(config.clone()).unwrap();
    let a = id("mod.a");
    let b = id("mod.b");
    s.handle(Organize(
        vec![a.clone()],
        Action::Annotate(Note {
            alias: "别名".into(),
            tags: "农业".into(),
            ..Default::default()
        }),
    ))
    .unwrap();
    s.handle(Stage(vec![a.clone()], true)).unwrap();
    assert!(!s.active.contains(&a));
    s.handle(Undo).unwrap();
    assert!(s.active.contains(&a));
    s.handle(Redo).unwrap();
    let AppEvent::CatalogUpdated(m) = s
        .handle(Organize(vec![a.clone()], Action::Exclude(true)))
        .unwrap()
    else {
        panic!()
    };
    assert!(m.staged.contains(&a));
    assert!(s.handle(Toggle(a.clone())).is_err());
    s = Session::open(config).unwrap();
    assert!(s.report().blocked);
    assert_eq!(s.search("农业").unwrap(), std::slice::from_ref(&a));
    s.handle(Organize(vec![a.clone()], Action::Exclude(false)))
        .unwrap();
    s.handle(Organize(vec![a.clone(), b.clone()], Action::Link))
        .unwrap();
    assert!(s.sort().is_err());
    s.handle(Organize(vec![a.clone()], Action::Unlink)).unwrap();
    s.handle(Organize(vec![b.clone(), a.clone()], Action::Link))
        .unwrap();
    s.sort().unwrap();
    assert!(s.active.windows(2).any(|w| w == [b.clone(), a.clone()]));
}
#[test]
fn log_and_texture_inspection_are_read_only() {
    use rimcong_service::{AppCommand::*, AppEvent};
    let root = tempdir().unwrap();
    let mut s = Session::open(game(root.path())).unwrap();
    write(
        root.path(),
        "Player.log",
        "Error mod.a\nError mod.a\ninfo\n",
    );
    let AppEvent::Report(_, lines) = s
        .handle(AnalyzeLog(root.path().join("Player.log")))
        .unwrap()
    else {
        panic!()
    };
    assert!(lines[1].contains("×2") && lines[1].contains("中文扩展"));
    write(root.path(), "Mods/A/1.6/Textures/test.png", "test");
    let AppEvent::Report(title, _) = s.handle(Textures(None)).unwrap() else {
        panic!()
    };
    assert!(title.contains("1 张待转换"));
    assert!(!root.path().join("Mods/A/1.6/Textures/test.dds").exists());
}
#[test]
fn zip_install_is_staged_and_never_overwrites() {
    use rimcong_service::{AppCommand::Install, Archive};
    let dir = tempdir().unwrap();
    let config = game(dir.path());
    let mut session = Session::open(config.clone()).unwrap();
    let script = r#"import zipfile
with zipfile.ZipFile('valid.zip','w') as z:
    z.writestr('repo-main/About/About.xml','<ModMetaData><packageId>example.install</packageId><name>Demo</name></ModMetaData>')
with zipfile.ZipFile('rejected.zip','w') as z:
    z.writestr('About/About.xml','<ModMetaData><packageId>example.rejected</packageId></ModMetaData>')
    z.writestr('../outside','invalid')"#;
    assert!(
        std::process::Command::new("python3")
            .args(["-I", "-c", script])
            .current_dir(dir.path())
            .status()
            .unwrap()
            .success()
    );
    let cmd = |file: &str| Install(Archive::File(dir.path().join(file)));
    assert!(session.handle(cmd("rejected.zip")).is_err());
    session.handle(cmd("valid.zip")).unwrap();
    let target = dir.path().join("Mods/RimCong-example.install");
    write(&target, "Changes.txt", "retain");
    assert!(session.handle(cmd("valid.zip")).is_err());
    assert_eq!(
        fs::read_to_string(target.join("Changes.txt")).unwrap(),
        "retain"
    );
    assert_eq!(
        Session::open(config)
            .unwrap()
            .search("example.install")
            .unwrap(),
        [id("example.install")]
    );
    assert!(!dir.path().join("Mods/outside").exists());
}
#[test]
fn demo_search_and_reorder() {
    let mut s = Session::demo().unwrap();
    assert_eq!(s.mods.len(), 2000);
    assert_eq!(s.search("医疗").unwrap().len(), 400);
    let first = s.active[0].clone();
    s.handle(AppCommand::Move(first.clone(), s.active[999].clone()))
        .unwrap();
    assert_eq!(s.active[999], first);
    assert!(s.save().is_err());
    assert!(s.handle(AppCommand::LaunchGame).is_err());
}
