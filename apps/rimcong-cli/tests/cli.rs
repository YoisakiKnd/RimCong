use serde_json::Value;
use std::{fs, process::Command};
struct Game(tempfile::TempDir);
impl Game {
    fn new() -> Self {
        let game = Self(tempfile::tempdir().unwrap());
        let d = game.0.path();
        for sub in ["Data/Core/About", "Mods/Test/about", "config"] {
            fs::create_dir_all(d.join(sub)).unwrap()
        }
        fs::write(
            d.join("Data/Core/About/About.xml"),
            "<ModMetaData><name>Core</name><packageId>Ludeon.RimWorld</packageId></ModMetaData>",
        )
        .unwrap();
        fs::write(d.join("Mods/Test/about/about.xml"),"\u{feff}<ModMetaData><name>医疗扩展</name><packageId>Demo.Mod</packageId><authors><li>A</li><li>乙</li></authors><supportedVersions><li>1.6</li></supportedVersions><modDependencies><li><packageId>ludeon.rimworld</packageId></li></modDependencies></ModMetaData>").unwrap();
        fs::write(
            d.join("Mods/Test/about/publishedfileid.TXT"),
            "\u{feff}123456\n",
        )
        .unwrap();
        fs::write(d.join("version.TXT"), "\u{feff}1.6.1").unwrap();
        fs::write(d.join("RimWorldLinux"), []).unwrap();
        fs::write(d.join("config/modsconfig.xml"),"<ModsConfigData><version>1.4</version><activeMods><li>demo.mod</li><li>ludeon.rimworld</li></activeMods></ModsConfigData>").unwrap();
        fs::write(
            d.join("test.rws"),
            "<savegame><meta><modIds><li>ludeon.rimworld</li></modIds></meta>",
        )
        .unwrap();
        game
    }
    fn cmd(&self) -> Command {
        let d = self.0.path();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_rimcong"));
        cmd.current_dir(d)
            .env("HOME", d)
            .env("XDG_CONFIG_HOME", d.join("xdg"))
            .env_remove("RIMCONG_INSTANCE")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY");
        cmd
    }
    fn run(&self, args: &[&str], status: i32) -> Value {
        let out = self.cmd().arg("--json").args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(status), "{args:?} {out:?}");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["exit_code"], status);
        v["data"].clone()
    }
    fn setup(&self) {
        self.run(
            &[
                "instance",
                "add",
                "main",
                "--root",
                ".",
                "--savedatafolder",
                ".",
                "--default",
            ],
            0,
        );
    }
}
#[test]
fn registry_and_metadata() {
    let g = Game::new();
    g.run(&["mods", "list"], 2);
    g.run(&["instance", "discover"], 0);
    g.setup();
    g.run(&["instance", "use", "main"], 0);
    g.run(&["doctor"], 0);
    g.run(&["instance", "list"], 0);
    g.run(&["instance", "show"], 0);
    let info = g.run(&["mods", "info", "DEMO.mod"], 0);
    assert_eq!(info["author"], "A, 乙");
    assert_eq!(info["published_file_id"], 123456);
    assert_eq!(
        g.run(&["mods", "search", "医疗"], 0)["matches"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        g.run(&["mods", "tree", "demo.mod"], 0)
            .as_array()
            .unwrap()
            .len(),
        2
    );
    g.run(&["sort", "--strict", "--dry-run", "--explain"], 0);
    let launch = g.run(
        &[
            "launch",
            "--dry-run",
            "--wrapper",
            "gamemoderun",
            "--",
            "-quicktest",
            "one arg",
        ],
        0,
    );
    assert_eq!(launch["program"], "gamemoderun");
    assert_eq!(
        launch["args"].as_array().unwrap().last().unwrap(),
        "one arg"
    );
    let res = g
        .cmd()
        .env("RIMCONG_INSTANCE", "missing")
        .args(["--instance", "main", "mods", "list", "--active"])
        .output()
        .unwrap();
    assert!(res.status.success());
    assert!(!res.stdout.contains(&27));
    g.run(&["instance", "remove", "main"], 0);
    g.run(&["mods", "list"], 2);
}
#[test]
fn mutations_backups_status() {
    let g = Game::new();
    g.setup();
    let path = g.0.path().join("config/modsconfig.xml");
    let initial = fs::read(&path).unwrap();
    g.run(
        &["mods", "move", "demo.mod", "--after", "ludeon.rimworld"],
        0,
    );
    g.run(&["mods", "disable", "ludeon.rimworld", "--write"], 3);
    assert_eq!(fs::read(&path).unwrap(), initial);
    g.run(&["sort", "--write"], 0);
    assert_ne!(fs::read(&path).unwrap(), initial);
    let ids = g.run(&["backup", "list"], 0);
    assert_eq!(ids.as_array().unwrap().len(), 1);
    g.run(&["backup", "restore", "latest"], 2);
    g.run(&["backup", "restore", "../foo", "--yes"], 3);
    g.run(&["backup", "restore", "latest", "--yes"], 0);
    assert_eq!(fs::read(&path).unwrap(), initial);
    g.run(&["mods", "disable", "demo.mod", "--write"], 0);
    g.run(&["mods", "enable", "demo.mod", "--write"], 0);
    g.run(&["sort", "--dry-run", "--write"], 2);
    g.run(&["extract", "missing"], 1);
    fs::write(g.0.path().join("version.TXT"), "1.5.2").unwrap();
    g.run(&["sort", "--strict"], 4);
}
#[test]
fn rules_profiles_and_save() {
    let g = Game::new();
    g.setup();
    g.run(&["rules", "add-before", "demo.mod", "ludeon.rimworld"], 0);
    g.run(&["rules", "list"], 0);
    g.run(&["rules", "add-after", "demo.mod", "ludeon.rimworld"], 0);
    g.run(&["rules", "remove", "demo.mod", "ludeon.rimworld"], 0);
    fs::write(g.0.path().join("communityRules.json"), r#"{"rules":{}}"#).unwrap();
    g.run(&["rules", "import-rimsort", "."], 0);
    for args in [
        vec!["profile", "save", "a"],
        vec!["profile", "export", "a", "a.json"],
        vec!["profile", "import", "b", "a.json"],
        vec!["profile", "diff", "a", "b"],
        vec!["save", "compare", "test.rws"],
        vec!["save", "extract", "test.rws"],
        vec!["save", "apply", "test.rws", "--write"],
        vec!["profile", "apply", "a", "--write"],
        vec!["profile", "delete", "b"],
        vec!["completions", "zsh"],
    ] {
        g.run(&args, 0);
    }
}
#[cfg(unix)]
#[test]
fn alias_and_dangling_link() {
    use std::os::unix::fs::symlink;
    let g = Game::new();
    g.setup();
    let dir = g.0.path().join("Mods");
    symlink("Test", dir.join("alias")).unwrap();
    symlink("gone", dir.join("broken")).unwrap();
    assert_eq!(g.run(&["scan"], 0)["mods"], 2);
}
#[test]
fn scan_checks_profile_before_writing_xml() {
    let g = Game::new();
    g.setup();
    let xml = g.0.path().join("config/modsconfig.xml");
    let original = fs::read(&xml).unwrap();
    g.run(&["scan", "--sort", "--write", "--profile", " "], 1);
    assert_eq!(fs::read(&xml).unwrap(), original);
    assert_eq!(g.run(&["backup", "list"], 0), serde_json::json!([]));
    let scan = g.run(&["scan", "--sort", "--write", "--profile", "sorted"], 0);
    assert_eq!(scan["written"], true);
    assert_eq!(
        g.run(&["profile", "diff", "sorted"], 0),
        serde_json::json!([])
    );
}
#[test]
fn explicit_dependency_override_requires_non_strict_mode() {
    let g = Game::new();
    g.setup();
    g.run(&["sort", "--write"], 0);
    let xml = g.0.path().join("config/modsconfig.xml");
    let sorted = fs::read(&xml).unwrap();
    g.run(&["rules", "add-before", "demo.mod", "ludeon.rimworld"], 0);
    assert_eq!(g.run(&["sort", "--strict", "--write"], 4)["written"], false);
    assert_eq!(fs::read(&xml).unwrap(), sorted);
    assert_eq!(g.run(&["sort", "--write"], 0)["active"][0], "demo.mod");
}
#[test]
fn launch_rejects_mismatched_config_but_allows_offline_scan() {
    let g = Game::new();
    g.setup();
    fs::create_dir(g.0.path().join("other")).unwrap();
    fs::copy(
        g.0.path().join("config/modsconfig.xml"),
        g.0.path().join("other/ModsConfig.xml"),
    )
    .unwrap();
    g.run(&["--config", "other/ModsConfig.xml", "doctor"], 1);
    g.run(
        &["--config", "other/ModsConfig.xml", "launch", "--dry-run"],
        1,
    );
    g.run(&["--config", "other/ModsConfig.xml", "scan"], 0);
}
#[cfg(unix)]
#[test]
fn rule_import_preflights_both_files() {
    let g = Game::new();
    g.setup();
    let root = g.0.path();
    let dest = root.join("config/.rimcong");
    fs::create_dir_all(&dest).unwrap();
    fs::write(root.join("communityRules.json"), r#"{"demo.mod":{}}"#).unwrap();
    fs::write(root.join("userRules.json"), "{}").unwrap();
    fs::write(dest.join("communityRules.json"), "{}").unwrap();
    let user = dest.join("userRules.json");
    std::os::unix::fs::symlink(root.join("userRules.json"), &user).unwrap();
    g.run(&["rules", "import-rimsort", "."], 1);
    assert_eq!(
        fs::read_to_string(dest.join("communityRules.json")).unwrap(),
        "{}"
    );
    fs::remove_file(&user).unwrap();
    g.run(&["rules", "import-rimsort", "."], 0);
    assert!(user.is_file());
    assert!(g.run(&["rules", "list"], 0)["communityRules.json"]["demo.mod"].is_object());
}
#[test]
fn strict_and_missing_config_restore() {
    let g = Game::new();
    g.setup();
    let path = g.0.path().join("config/modsconfig.xml");
    let initial = fs::read(&path).unwrap();
    fs::write(g.0.path().join("version.TXT"), "1.5.2").unwrap();
    g.run(&["mods", "list", "--active", "--warnings"], 2);
    g.run(&["mods", "list", "--strict"], 4);
    let preview = g.run(&["sort", "--strict", "--write"], 4);
    assert_eq!(preview["written"], false);
    assert_eq!(fs::read(&path).unwrap(), initial);
    g.run(&["sort", "--write"], 0);
    fs::remove_file(&path).unwrap();
    g.run(&["backup", "restore", "latest", "--yes"], 0);
    assert_eq!(fs::read(&path).unwrap(), initial);
    #[cfg(target_os = "linux")]
    g.run(&["launch"], 1);
}
