use super::*;
use Key::*;
use ratatui::{Terminal, backend::TestBackend};
fn press(app: &mut Workspace, key: Key) -> bool {
    app.key(KeyEvent::from(key)).unwrap()
}
fn screen(app: &Workspace, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|f| app.draw(f)).unwrap();
    let buf = terminal.backend().buffer();
    buf.content
        .chunks(width.into())
        .map(|line| {
            line.iter()
                .map(|c| c.symbol().trim_end())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}
#[test]
fn chinese_search_and_responsive_panels() {
    let mut app = Workspace::new(None, false, false).unwrap();
    for k in [Char('/'), Char('医'), Char('疗'), Enter] {
        press(&mut app, k);
    }
    assert_eq!(app.rows.each_ref().map(Vec::len), [200, 200]);
    for (w, h) in [(80, 24), (120, 36)] {
        let view = screen(&app, w, h);
        assert!(
            view.contains("医疗扩展")
                && view.contains("demo.mod1002")
                && view.contains("demo.mod0002")
        );
        assert_eq!(view.contains("详情"), w == 120);
    }
    press(&mut app, BackTab);
    assert!(screen(&app, 80, 24).contains("详情"));
    press(&mut app, Tab);
    press(&mut app, Esc);
    assert_eq!(app.rows[0].len(), 1000);
    for _ in 0..50 {
        press(&mut app, Down);
    }
    assert!(screen(&app, 80, 24).contains("demo.mod1050"));
}
#[test]
fn short_inactive_list_leaves_room_for_load_order() {
    let mut app = Workspace::new(None, true, false).unwrap();
    app.rows[0].truncate(2);
    app.rows[1].truncate(131);
    for width in [80, 120] {
        let rendered = screen(&app, width, 24);
        assert!(rendered.lines().nth(1).unwrap().contains("未启用·2"));
        assert!(rendered.lines().nth(5).unwrap().contains("已启用·131"));
        assert!(rendered.contains("demo.mod0013"));
    }
}
#[test]
fn keyboard_edit_profiles_and_discard() {
    let mut app = Workspace::new(None, true, false).unwrap();
    let old = app.session.active.clone();
    for k in [Tab, Char('j'), Up, Char('J')] {
        press(&mut app, k);
    }
    assert_eq!(old[0], app.session.active[1]);
    press(&mut app, Char('K'));
    assert_eq!(old, app.session.active);
    for k in [
        Char('p'),
        Char('n'),
        Char('甲'),
        Enter,
        Esc,
        Char(' '),
        Char('p'),
        Char('d'),
    ] {
        press(&mut app, k);
    }
    assert!(app.notes.contains("甲") && app.dirty());
    for k in [Esc, Char('p'), Enter] {
        press(&mut app, k);
    }
    assert!(!app.dirty());
    for k in [Enter, Char('q'), Char('n'), Char('r'), Char('y')] {
        assert!(!press(&mut app, k));
    }
    assert_eq!(old, app.session.active);
    assert!(press(&mut app, Char('q')));
}
