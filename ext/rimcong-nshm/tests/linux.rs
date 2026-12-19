use rimcong_domain::{Launcher, Platform};
use rimcong_nshm::linux::*;
use std::{fs, path::Path};
fn touch(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, []).unwrap();
}
#[test]
fn libraries_native_proton_and_wrapper() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path();
    let xdg = home.join("custom XDG");
    let steam = home.join(".steam/debian-installation/steamapps");
    let extra = home.join("Steam Library");
    let apps = extra.join("steamapps");
    let root = apps.join("common/RimWorld");
    let vdf = steam.join("libraryfolders.vdf");
    touch(&vdf);
    let path = extra.to_string_lossy().replace('\\', "/");
    fs::write(
        &vdf,
        format!(r#""libraryfolders" {{ "1" {{ "path" "{path}" }} "2" "{path}" }}"#),
    )
    .unwrap();
    touch(&root.join("rimworldlinux"));
    let workshop = steam.join("workshop/content/294100");
    fs::create_dir_all(&workshop).unwrap();
    let config =
        xdg.join("unity3d/Ludeon Studios/RimWorld by Ludeon Studios/config/modsconfig.xml");
    touch(&config);
    let prefix = apps.join("compatdata/294100/pfx");
    fs::create_dir_all(prefix.join(
        "drive_c/users/steamuser/AppData/LocalLow/Ludeon Studios/RimWorld by Ludeon Studios",
    ))
    .unwrap();
    let all = discover(home, &xdg);
    assert_eq!(all.len(), 2);
    let mut native = all[0].clone();
    assert_eq!(native.platform, Platform::LinuxNative);
    assert_eq!(native.workshop.as_ref(), Some(&workshop));
    assert_eq!(
        native.config.canonicalize().unwrap(),
        config.canonicalize().unwrap()
    );
    assert_eq!(native.launcher, Launcher::Direct);
    native.wrapper = vec!["gamemoderun".into(), "mangohud".into()];
    let c = launch(&native, &["a b".into()]).unwrap();
    assert_eq!(c.get_program(), "gamemoderun");
    let args: Vec<_> = c.get_args().collect();
    assert_eq!(args[0], "mangohud");
    assert_eq!(args[3], "a b");
    assert!(args[2].to_string_lossy().contains("custom XDG"));
    assert!(launch(&native, &["-savedatafolder=/tmp".into()]).is_err());
    let proton = &all[1];
    assert!(proton.config.ends_with("pfx/drive_c/users/steamuser/AppData/LocalLow/Ludeon Studios/RimWorld by Ludeon Studios/Config/ModsConfig.xml"));
    assert_eq!(proton.platform, Platform::LinuxProton);
    let c = launch(proton, &[]).unwrap();
    assert_eq!(c.get_program(), "steam");
    assert_eq!(c.get_args().nth(1).unwrap(), "294100");
    assert!(
        c.get_args()
            .nth(2)
            .unwrap()
            .to_string_lossy()
            .starts_with("-savedatafolder=Z:")
    );
}
#[cfg(unix)]
#[test]
fn native_17_ignores_empty_prefix_and_steam_aliases() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path();
    let steam = home.join(".local/share/Steam");
    let apps = steam.join("steamapps");
    let exe = apps.join("common/RimWorld/RimWorld");
    touch(&exe);
    fs::create_dir_all(apps.join("compatdata/294100/pfx")).unwrap();
    fs::create_dir_all(home.join(".steam")).unwrap();
    std::os::unix::fs::symlink(&steam, home.join(".steam/steam")).unwrap();
    let all = discover(home, &home.join(".config"));
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].launcher, Launcher::Direct);
    assert_eq!(
        all[0].executable.as_ref().unwrap(),
        &exe.canonicalize().unwrap()
    );
    fs::remove_file(exe).unwrap();
    let all = discover(home, &home.join(".config"));
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].platform, Platform::LinuxProton);
}
#[test]
fn flatpak_and_invalid_vdf() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path();
    let base = home.join(".var/app/com.valvesoftware.Steam");
    let steam = base.join(".local/share/Steam/steamapps");
    touch(&steam.join("common/RimWorld/run_rimworld.sh"));
    fs::write(steam.join("libraryfolders.vdf"), "{{").unwrap();
    let found = discover(home, &home.join(".config"));
    assert_eq!(found.len(), 1);
    let i = &found[0];
    assert!(i.config.starts_with(base.join("config")));
    assert_eq!(i.launcher, Launcher::Flatpak);
    assert_eq!(launch(i, &[]).unwrap().get_program(), "flatpak");
}
#[test]
fn ssh_no_external_process_or_keyring() {
    assert!(
        ensure_display(false)
            .unwrap_err()
            .to_string()
            .contains("--dry-run")
    );
    assert!(ensure_display(true).is_ok());
    let path = Path::new("Mods");
    assert_eq!(
        reveal_target(path, false).unwrap(),
        OpenTarget::Print(std::path::absolute(path).unwrap().display().to_string())
    );
    let url = "steam://url/CommunityFilePage/123";
    assert_eq!(
        uri_target(url, false).unwrap(),
        OpenTarget::Print(url.into())
    );
    assert!(uri_target("file:///tmp", true).is_err());
    assert!(uri_target("https://test/\x1b", false).is_err());
    assert_eq!(
        read_secret("test", false, || panic!(), |k| Some(k.to_owned())),
        Some("RIMCONG_TEST".into())
    );
    assert_eq!(read_secret("test", true, || None, |_| None), None);
}
#[cfg(target_os = "linux")]
#[test]
fn native_no_display() {
    use rimcong_nshm::{Native, RimSystemBridge};
    if !desktop() {
        Native.reveal_path(Path::new(".")).unwrap();
        Native.open_external_uri("https://example.org").unwrap();
        assert!(
            Native
                .spawn_game(&rimcong_nshm::instance(
                    ".".into(),
                    "config.xml".into(),
                    None
                ))
                .is_err()
        );
    }
}
