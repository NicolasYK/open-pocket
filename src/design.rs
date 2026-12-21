use gpui::*;

use std::borrow::Cow;

pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        macro_rules! icons { ($($name:literal),*) => {
            match path { $($name => Some(Cow::Borrowed(include_bytes!(concat!("../assets/", $name, ".svg")).as_slice())),)* _ => None }
        } }
        Ok(icons!(
            "pocket",
            "home",
            "expenses",
            "category",
            "repeat",
            "settings",
            "about",
            "notes",
            "basket",
            "transit",
            "wifi",
            "meal",
            "coffee",
            "health",
            "leisure",
            "reports",
            "calendar",
            "left",
            "right",
            "plus",
            "other",
            "income",
            "check",
            "down",
            "trash",
            "custom",
            "guide",
            "house",
            "edit",
            "bank",
            "download",
            "close",
            "pet",
            "gift",
            "service",
            "education",
            "care"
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
    pub interactive: bool,
    pub dark: bool,
    pub bg: u32,
    pub card: u32,
    pub ink: u32,
    pub sub: u32,
    pub line: u32,
    pub wash: u32,
    pub accent: u32,
    pub negative: u32,
    pub income: u32,
    pub expense: u32,
    pub balance: u32,
    pub control: u32,
}
impl Colors {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                interactive: true,
                dark,
                bg: 0x141a20,
                card: 0x1d252d,
                ink: 0xf1f5f7,
                sub: 0xb1c1cc,
                line: 0x35414c,
                wash: 0x1b4037,
                accent: 0x74d8af,
                negative: 0xf29072,
                income: 0x56bf98,
                expense: 0xf29072,
                balance: 0x96a6ff,
                control: 0x8196a6,
            }
        } else {
            Self {
                interactive: true,
                dark,
                bg: 0xf5f6f8,
                card: 0xffffff,
                ink: 0x17242d,
                sub: 0x576575,
                line: 0xdfe3e9,
                wash: 0xe4f2ec,
                accent: 0x106b51,
                negative: 0xad422e,
                income: 0x168461,
                expense: 0xcf6045,
                balance: 0x495dbc,
                control: 0x72808b,
            }
        }
    }
    pub fn tinted(mut self, palette: crate::finance::Palette) -> Self {
        use crate::finance::Palette::*;
        let dark = self.dark;
        if palette == Retro {
            return if dark {
                Self {
                    bg: 0x102d31,
                    card: 0x193c40,
                    ink: 0xfff5de,
                    sub: 0xb7cfca,
                    control: 0x85aba6,
                    line: 0x35575a,
                    wash: 0x6b4f28,
                    accent: 0xffc66b,
                    income: 0x7bddc5,
                    expense: 0xff9879,
                    negative: 0xffa68c,
                    balance: 0xffcf79,
                    ..self
                }
            } else {
                Self {
                    bg: 0xf6efdb,
                    card: 0xfffcf1,
                    ink: 0x18383b,
                    sub: 0x506460,
                    control: 0x73847b,
                    line: 0xdad7bc,
                    wash: 0xffe6aa,
                    accent: 0x85440d,
                    income: 0x117263,
                    expense: 0xbc4a2c,
                    negative: 0x9e371f,
                    balance: 0x99540f,
                    ..self
                }
            };
        }
        (self.bg, self.wash, self.accent, self.balance) = match (palette, dark) {
            (Jade | Retro, _) => return self,
            (Oceano, false) => (0xf2f6fb, 0xe0eefc, 0x175ea2, 0x2259a5),
            (Oceano, true) => (0x101b27, 0x203f5d, 0x91caff, 0x91caff),
            (Iris, false) => (0xf7f5fb, 0xeee7fc, 0x68409c, 0x7145ae),
            (Iris, true) => (0x1c1825, 0x403051, 0xd6b5ff, 0xd6b5ff),
        };
        self
    }
    pub fn panel(self) -> Div {
        col()
            .min_w_0()
            .bg(rgb(self.card))
            .border_1()
            .border_color(rgb(self.line))
            .rounded(px(12.))
            .p(px(22.))
            .gap(px(16.))
    }
    pub fn note(self, s: impl Into<SharedString>) -> Div {
        label(s, 15., self.sub)
    }
    pub fn title(self, s: impl Into<SharedString>) -> Div {
        label(s, 20., self.ink).font_weight(FontWeight::BOLD)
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
    let title = title.into();
    row()
        .id(id)
        .tab_index(0)
        .tab_stop(c.interactive)
        .cursor_pointer()
        .rounded(px(9.))
        .px(px(14.))
        .min_h(px(40.))
        .justify_center()
        .border_1()
        .border_color(rgb(if primary { c.accent } else { c.control }))
        .bg(rgb(if primary { c.accent } else { c.card }))
        .text_color(rgb(if primary { c.card } else { c.ink }))
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(15.))
        .children((!title.is_empty()).then_some(title))
        .hover(move |s| s.bg(rgb(if primary { c.ink } else { c.wash })))
        .focus(move |s| s.border_color(rgb(c.ink)))
        .on_click(cx.listener(move |v, _, w, cx| click(v, w, cx)))
        .on_key_down(cx.listener(move |v, e: &KeyDownEvent, w, cx| {
            if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                handler(v, w, cx);
                cx.stop_propagation();
            }
        }))
}

pub fn brand(size: f32) -> Img {
    use std::sync::{Arc, OnceLock};
    static LOGO: OnceLock<Arc<RenderImage>> = OnceLock::new();
    let data = LOGO.get_or_init(|| {
        let mut pixels = image::load_from_memory(include_bytes!("../assets/pocket.png"))
            .expect("Logo PNG")
            .into_rgba8();
        for p in pixels.pixels_mut() {
            p.0.swap(0, 2)
        }
        Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
    });
    img(data.clone()).size(px(size))
}
