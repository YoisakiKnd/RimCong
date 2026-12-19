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
