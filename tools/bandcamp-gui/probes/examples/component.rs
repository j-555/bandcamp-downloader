#![windows_subsystem = "windows"]

use gpui::{prelude::*, *};
use gpui_component::{
    Root,
    input::{Input, InputState},
};

struct Field(Entity<InputState>);

impl Render for Field {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(0x101010))
            .p_4()
            .child(Input::new(&self.0))
    }
}

fn main() {
    gpui_platform::application().run(|cx| {
        gpui_component::init(cx);
        gpui_component::Theme::update(cx, |theme| {
            theme.cursor_blink = gpui_component::input::CursorBlink::steady();
        });
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(960.), px(640.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value("https://artist.bandcamp.com/track/music")
            });
            input.focus_handle(cx).focus(window, cx);
            let field = cx.new(|_| Field(input));
            cx.new(|cx| Root::new(field, window, cx))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
