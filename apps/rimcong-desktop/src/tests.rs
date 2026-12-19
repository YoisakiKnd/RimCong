use super::*;
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_core::{Point, Size};
use nsh_engine::EngineConfig;
use nsh_testing::{DragOptions, Headless};
#[test]
fn native_tables_search_and_reorder() -> Result<(), String> {
    let config = EngineConfig {
        environment: Environment {
            idiom: Idiom::Desktop,
            os: Os::MacOs,
            ..Default::default()
        },
        viewport: Size::new(px(1180.), px(760.)),
        ..EngineConfig::new(nsh_testing::windowed_root::<App>())
    };
    let mut app = Headless::start(config).map_err(|e| e.to_string())?;
    app.first_render()?;
    app.wait_for("text:已启用  ·  1000")?;
    let first = "星际运输 · 0000  ·  demo.mod0000";
    let second = "殖民地 · 0001  ·  demo.mod0001";
    app.wait_for(&format!("text:{first}"))?;
    assert!(app.screen().texts().len() < 300);
    app.drag(
        &format!("text:{first}"),
        Point::new(px(0.), px(40.)),
        DragOptions::default(),
    )?;
    app.wait_for("text:已启用  ·  1000")?;
    app.type_text("id:search", "医疗")?;
    app.wait_for("text:已启用  ·  200")?;
    app.clear("id:search")?;
    app.wait_for("text:已启用  ·  1000")?;
    let shown = app.screen().texts();
    let pos = |label: &str| shown.iter().position(|t| *t == label).unwrap();
    assert!(pos(second) < pos(first));
    Ok(())
}
