#![windows_subsystem = "windows"]

use gpui::{prelude::*, *};

struct Field {
    focus: FocusHandle,
    value: String,
}

impl Field {
    fn key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let insert = match k.key.as_str() {
            "backspace" => {
                self.value.pop();
                None
            }
            "v" if k.modifiers.control => cx.read_from_clipboard().and_then(|i| i.text()),
            "space" => Some(" ".into()),
            _ if !k.modifiers.control => k.key_char.clone(),
            _ => return,
        };
        if let Some(s) = insert {
            self.value
                .extend(s.chars().take(2048usize.saturating_sub(self.value.len())));
        }
        cx.notify();
    }
}

impl Render for Field {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(0x101010))
            .p_4()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(
                div()
                    .border_1()
                    .border_color(rgb(0x888888))
                    .text_color(rgb(0xffffff))
                    .child(format!("{}|", self.value)),
            )
    }
}

fn main() {
    gpui_platform::application().run(|cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(960.), px(640.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                focus.focus(window, cx);
                Field {
                    focus,
                    value: "https://artist.bandcamp.com/track/music".to_owned(),
                }
            })
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
