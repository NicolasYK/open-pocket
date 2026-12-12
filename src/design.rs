use gpui::*;

use std::borrow::Cow;

pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        macro_rules! icons { ($($name:literal),*) => {
            match path { $($name => Some(Cow::Borrowed(include_bytes!(concat!("../assets/", $name, ".svg")).as_slice())),)* _ => None }
        } }
        Ok(icons!(
            "pocket", "home", "expenses", "category", "repeat", "settings", "about", "notes",
            "basket", "transit", "wifi", "meal", "coffee", "health", "leisure"
        ))
    }
    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
pub fn icon(name: &'static str, size: f32, color: u32) -> Svg {
    svg()
        .path(name)
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}
#[derive(Clone, Copy)]
pub struct Colors {
    pub bg: u32,
    pub card: u32,
    pub ink: u32,
    pub sub: u32,
    pub line: u32,
    pub wash: u32,
    pub accent: u32,
}
impl Colors {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0x142321,
                card: 0x1d302d,
                ink: 0xf0f6f2,
                sub: 0xb5c8c1,
                line: 0x39504a,
                wash: 0x2b4540,
                accent: 0x9adbc6,
            }
        } else {
            Self {
                bg: 0xf5f7f5,
                card: 0xffffff,
                ink: 0x173635,
                sub: 0x526862,
                line: 0xdce5e0,
                wash: 0xe5f2eb,
                accent: 0x11685c,
            }
        }
    }
    pub fn panel(self) -> Div {
        col()
            .min_w_0()
            .bg(rgb(self.card))
            .border_1()
            .border_color(rgb(self.line))
            .rounded(px(12.))
            .p(px(24.))
            .gap(px(16.))
    }
    pub fn note(self, s: impl Into<SharedString>) -> Div {
        label(s, 14., self.sub)
    }
    pub fn title(self, s: impl Into<SharedString>) -> Div {
        label(s, 21., self.ink).font_weight(FontWeight::BOLD)
    }
}
pub fn col() -> Div {
    div().flex().flex_col()
}
pub fn row() -> Div {
    div().flex().flex_row().items_center()
}
pub fn label(s: impl Into<SharedString>, n: f32, color: u32) -> Div {
    div()
        .text_size(px(n))
        .line_height(px(n * 1.25))
        .text_color(rgb(color))
        .child(s.into())
}
pub fn bar(fraction: f32, color: u32, track: u32, height: f32) -> Div {
    div()
        .w_full()
        .h(px(height))
        .rounded_full()
        .bg(rgb(track))
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(fraction.clamp(0., 1.)))
                .rounded_full()
                .bg(rgb(color)),
        )
}
pub fn button<T: 'static>(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    primary: bool,
    c: Colors,
    cx: &mut Context<T>,
    handler: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    let handler = std::rc::Rc::new(handler);
    let click = handler.clone();
    row()
        .id(id)
        .tab_stop(true)
        .cursor_pointer()
        .rounded(px(8.))
        .px(px(14.))
        .min_h(px(40.))
        .justify_center()
        .bg(rgb(if primary { 0x11685c } else { c.wash }))
        .text_color(rgb(if primary { 0xffffff } else { c.accent }))
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(14.))
        .child(title.into())
        .hover(move |s| s.bg(rgb(if primary { 0x0d574e } else { c.line })))
        .focus(|s| s.border_2().border_color(rgb(0x80b99d)))
        .on_click(cx.listener(move |v, _, w, cx| click(v, w, cx)))
        .on_key_down(cx.listener(move |v, e: &KeyDownEvent, w, cx| {
            if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                handler(v, w, cx);
                cx.stop_propagation();
            }
        }))
}
