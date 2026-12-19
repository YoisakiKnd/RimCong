use super::*;

pub const BASE: u32 = 0x0e1521;
pub const PANEL: u32 = 0x151f2e;
pub const EDGE: u32 = 0x273449;
pub const HOVER: u32 = 0x202e42;
pub const INK: u32 = 0xf0f4fb;
pub const SOFT: u32 = 0xa1b1c8;
pub const PEACH: u32 = 0xffaf78;
pub const MINT: u32 = 0x70debf;
pub const BLUE: u32 = 0x97c6ff;
pub const RED: u32 = 0xff9999;

pub const HISTORY: &str = "M3 12a9 9 0 1 1 3 7M3 6v6h6M12 7v5l4 3";
pub const GLOBE: &str = "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M3 12h18M12 3q-8 9 0 18 8-9 0-18";
pub const SETTINGS: &str = "M3 6h4m4 0h10M3 18h10m4 0h4M7 3h4v6H7zM13 15h4v6h-4z";
pub const PLAY: &str = "M6 4l14 8-14 8Z";
pub const SAVE: &str = "M4 3h12l5 5v13H3V3h1M8 3v6h8V3M7 21v-7h10v7";
pub const SORT: &str = "M3 6h12M3 12h8M3 18h5M18 9v12m-4-4 4 4 4-4";
pub const SCAN: &str = "M21 10a9 9 0 1 0-2 8M21 4v6h-6";
pub const SEARCH: &str = "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0M15 15l6 6";
pub const PACKAGE: &str = "M3 7l9-5 9 5v10l-9 5-9-5ZM3 7l9 5 9-5M12 12v10M8 4l9 5";
pub const STACK: &str = "M2 7l10-5 10 5-10 5ZM2 12l10 5 10-5M2 17l10 5 10-5";
pub const FOLDER: &str = "M2 5h7l3 3h10v12H2ZM2 11h20";
pub const PULSE: &str = "M2 12h5l3-9 4 18 3-9h5";
pub const CLOSE: &str = "M6 6l12 12M6 18 18 6";
pub const REMOVE: &str = "M5 12h14";
pub const ADD: &str = "M5 12h14M12 5v14";
pub const BACK: &str = "M10 5l-7 7 7 7M4 12h17";
pub const GRIP: &str = "M9 6v.5m0 5v.5m0 5v.5M15 6v.5m0 5v.5m0 5v.5";

pub fn icon(path: &str, color: u32, width: f32) -> impl IntoElement {
    let markup = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="{path}" stroke="#{color:06x}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"##
    );
    svg(ImageSrc::svg_markup(&markup))
        .size(px(width))
        .flex_none()
}
pub fn row(gap: f32) -> View {
    view().flex_row().items_center().gap(px(gap))
}
pub fn label(value: impl IntoReactive<SharedString>, size: f32, color: u32) -> Text {
    text(value).text_size(px(size)).text_color(rgb(color))
}
pub fn heading(value: impl IntoReactive<SharedString>, size: f32) -> Text {
    label(value, size, INK).font_weight(FontWeight::BOLD)
}
pub fn badge(value: impl IntoReactive<SharedString>, color: u32) -> View {
    view()
        .rounded(px(5.))
        .bg(rgb(color).alpha(0.1))
        .px(px(7.))
        .py(px(3.))
        .child(label(value, 12., color).truncate())
}
pub fn button(
    title: impl Into<String>,
    path: &'static str,
    primary: bool,
    action: impl Fn() + 'static,
) -> View {
    let title = title.into();
    let (bg, fg, over) = if primary {
        (PEACH, BASE, 0xffc397)
    } else {
        (EDGE, INK, 0x334663)
    };
    row(6.)
        .h(px(35.))
        .justify_center()
        .rounded(px(7.))
        .bg(rgb(bg))
        .px(px(11.))
        .hover(move |v| v.bg(rgb(over)))
        .active(|v| v.opacity(0.7))
        .cursor_pointer()
        .role(AccessibilityRole::Button)
        .label(title.clone())
        .on_press(action)
        .when(!path.is_empty(), |v| v.child(icon(path, fg, 16.)))
        .when(!title.is_empty(), |v| {
            v.child(label(title, 13., fg).font_weight(FontWeight::SEMIBOLD))
        })
}
pub fn field(
    title: &'static str,
    value: Signal<String>,
    changed: impl Fn(&str) + 'static,
) -> Input {
    input()
        .flex_1()
        .min_w(px(0.))
        .h(px(36.))
        .text_size(px(14.))
        .text_color(rgb(INK))
        .placeholder(title)
        .placeholder_color(Hsla::from(rgb(SOFT)))
        .caret_color(Hsla::from(rgb(PEACH)))
        .value(value)
        .on_change(move |v: &str| {
            value.set(v.into());
            changed(v)
        })
}
pub fn field_box() -> View {
    row(8.)
        .flex_1()
        .min_w(px(0.))
        .h(px(38.))
        .px(px(10.))
        .bg(rgb(BASE))
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(EDGE))
}
pub fn card() -> View {
    view()
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(EDGE))
        .rounded(px(12.))
        .overflow_hidden()
}
