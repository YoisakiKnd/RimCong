use super::*;
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_core::{Point, Size};
use nsh_engine::EngineConfig;
use nsh_testing::{DragOptions, Headless};

fn desktop() -> Result<Headless, String> {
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
    app.wait_for("text:已启用  1000")?;
    Ok(app)
}

#[test]
fn library_search_and_reorder() -> Result<(), String> {
    let mut app = desktop()?;
    let first = "星际运输 · 0000";
    let second = "殖民地 · 0001";
    app.wait_for(&format!("id:list >> text:{first}"))?;
    assert!(app.screen().texts().len() < 300);
    app.drag(
        &format!("id:list >> text:{first}"),
        Point::new(px(0.), px(58.)),
        DragOptions::default(),
    )?;
    app.type_text("id:search", "医疗")?;
    app.wait_for("text:已启用  200")?;
    app.clear("id:search")?;
    app.wait_for("text:已启用  1000")?;
    let shown = app.screen().texts();
    let pos = |label: &str| shown.iter().position(|t| *t == label).unwrap();
    assert!(pos(second) < pos(first));
    Ok(())
}

#[test]
fn editing_and_management_pages() -> Result<(), String> {
    let mut app = desktop()?;
    app.set_viewport(Size::new(px(838.), px(1009.)))?;
    app.press("id:favorite")?;
    app.wait_for("text:取消收藏")?;
    app.press("id:toggle")?;
    app.wait_for("text:已启用  999")?;
    app.press("text:撤销")?;
    app.wait_for("text:已启用  1000")?;
    app.press("text:重做")?;
    app.wait_for("text:已启用  999")?;
    app.press("text:方案")?;
    app.type_text("id:profile-name", "测试")?;
    app.press("text:存为方案")?;
    app.wait_for("text:删除")?;
    app.press("text:删除")?;
    app.wait_for("id:confirm")?;
    app.press("text:取消")?;
    app.press("text:对比")?;
    app.wait_for("text:返回")?;
    app.press("text:返回")?;
    app.press("text:删除")?;
    app.press("id:confirm")?;
    app.wait_for("text:已删除方案 · 测试")?;
    for (page, heading) in [
        ("规则", "加载规则"),
        ("备份", "配置备份"),
        ("工坊", "Steam 创意工坊"),
        ("设置", "实例与设置"),
    ] {
        app.press(&format!("text:{page}"))?;
        app.wait_for(&format!("text:{heading}"))?;
    }
    Ok(())
}
#[test]
fn library_notes_and_staging() -> Result<(), String> {
    let mut app = desktop()?;
    app.set_viewport(Size::new(px(838.), px(1009.)))?;
    app.press("id:annotate")?;
    app.type_text("id:别名", "改名测试")?;
    app.press("text:保存标注")?;
    app.wait_for("id:list >> text:改名测试")?;
    app.press("id:stage")?;
    app.wait_for("text:已启用  999")?;
    app.press("text:撤销")?;
    app.wait_for("text:已启用  1000")?;
    app.press("text:方案")?;
    app.wait_for("text:复制分享码")?;
    app.press("text:诊断")?;
    app.wait_for("text:分析日志")?;
    Ok(())
}
#[test]
fn filters_tools_and_compact_details() -> Result<(), String> {
    let mut app = desktop()?;
    app.set_viewport(Size::new(px(838.), px(1009.)))?;
    app.press("text:未启用  1000")?;
    app.wait_for("text:启用")?;
    app.press("id:toggle")?;
    app.wait_for("text:已启用  1001")?;
    app.press("text:方案")?;
    app.wait_for("text:存为方案")?;
    app.press("text:存档")?;
    app.wait_for("text:提取清单")?;
    app.press("text:诊断")?;
    app.wait_for("text:模组诊断")?;
    app.press("text:模组库")?;
    app.set_viewport(Size::new(px(560.), px(700.)))?;
    app.press("text:已启用  1001")?;
    app.press("text:星际运输 · 0000")?;
    app.wait_for("text:返回列表")?;
    app.press("text:返回列表")?;
    app.wait_for("id:search")?;
    Ok(())
}
