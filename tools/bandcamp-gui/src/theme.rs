use gpui::{prelude::*, *};
use std::borrow::Cow;

pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: &[u8] = match path {
            "cat-36" => include_bytes!("../assets/cat-36.svg"),
            "cat-74" => include_bytes!("../assets/cat-74.svg"),
            "cat-116" => include_bytes!("../assets/cat-116.svg"),
            "save" => include_bytes!("../assets/save.svg"),
            "paste" => include_bytes!("../assets/paste.svg"),
            "link" => include_bytes!("../assets/link.svg"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: u32,
    pub panel: u32,
    pub field: u32,
    pub rail: u32,
    pub line: u32,
    pub edge: u32,
    pub ink: u32,
    pub hint: u32,
    pub muted: u32,
    pub error: u32,
    pub dark: bool,
}
impl Theme {
    // share the monochrome icon atlas until a release actually needs colour
    pub fn cat(self, height: u16) -> Svg {
        let (name, width, height) = match height {
            36 => ("cat-36", 32., 36.),
            74 => ("cat-74", 66., 74.),
            _ => ("cat-116", 104., 116.),
        };
        svg()
            .path(name)
            .w(px(width))
            .h(px(height))
            .text_color(rgb(self.ink))
    }
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0,
                panel: 0x0b0b0b,
                field: 0x0e0e0e,
                rail: 0x050505,
                line: 0x232323,
                edge: 0x333333,
                ink: 0xf2f2f2,
                hint: 0x969696,
                muted: 0xaaaaaa,
                error: 0xff9999,
                dark,
            }
        } else {
            Self {
                bg: 0xf4f4f3,
                panel: 0xffffff,
                field: 0xffffff,
                rail: 0xececea,
                line: 0xd9d9d6,
                edge: 0xc4c4c0,
                ink: 0x111111,
                hint: 0x787874,
                muted: 0x55554f,
                error: 0xa62727,
                dark,
            }
        }
    }
    pub fn button(
        self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        on: bool,
    ) -> Stateful<Div> {
        row()
            .id(id)
            .justify_center()
            .gap(px(6.))
            .cursor_pointer()
            .h(px(32.))
            .px(px(12.))
            .rounded(px(11.))
            .text_size(px(12.))
            .border_1()
            .border_color(rgb(if on { self.ink } else { self.line }))
            .bg(rgb(if on { self.ink } else { self.panel }))
            .text_color(rgb(if on { self.bg } else { self.ink }))
            .when(on, |d| d.font_weight(FontWeight::BOLD))
            .hover(move |d| d.border_color(rgb(self.ink)).opacity(0.85))
            .child(label.into())
    }
    pub fn panel(self) -> Div {
        col()
            .w_full()
            .rounded(px(18.))
            .bg(rgb(self.panel))
            .border_1()
            .border_color(rgb(self.edge))
            .shadow_lg()
            .overflow_hidden()
    }
}
pub fn row() -> Div {
    div().flex().items_center()
}
pub fn col() -> Div {
    div().flex().flex_col()
}
pub fn icon(name: &'static str, size: f32, color: u32) -> Svg {
    svg().path(name).size(px(size)).text_color(rgb(color))
}
