use crate::{
    Desktop,
    settings::LISTS,
    theme::{Theme, row},
};
use gpui::{prelude::*, *};

impl Desktop {
    pub fn folder(&self, t: Theme, cx: &mut Context<Self>) -> Div {
        row()
            .gap(px(10.))
            .text_size(px(11.))
            .text_color(rgb(t.hint))
            .child(
                div()
                    .id("folder")
                    .cursor_pointer()
                    .max_w(px(420.))
                    .truncate()
                    .child(self.options.folder.display().to_string())
                    .hover(|d| d.underline())
                    .on_click(cx.listener(|s, _, _, cx| s.choose(cx))),
            )
            .child(
                div()
                    .id("choose")
                    .cursor_pointer()
                    .underline()
                    .child("change")
                    .on_click(cx.listener(|s, _, _, cx| s.choose(cx))),
            )
            .child(div().w(px(1.)).h(px(14.)).bg(rgb(t.line)))
            .child(self.services(t, cx))
    }
    pub fn settings(&self, t: Theme, cx: &mut Context<Self>) -> Div {
        let cover = self.options.cover;
        t.panel()
            .p(px(24.))
            .gap(px(16.))
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .child("settings"),
            )
            .child("filename template")
            .child(self.input(t, true, cx))
            .child(
                row().justify_between().child("cover art").child(
                    t.button("cover", if cover { "on" } else { "off" }, cover)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.options.cover = !cover;
                            s.persist(cx);
                            cx.notify()
                        })),
                ),
            )
            .child(self.lists(t, cx))
            .child(
                t.button("apply", "save settings", true)
                    .h(px(42.))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.apply(cx);
                        cx.notify()
                    })),
            )
    }
    fn lists(&self, t: Theme, cx: &mut Context<Self>) -> Div {
        row()
            .justify_between()
            .child("playlist")
            .child(
                row()
                    .gap(px(4.))
                    .children(LISTS.iter().enumerate().map(|(i, name)| {
                        t.button(
                            i,
                            if i == 0 { "off" } else { *name },
                            i == self.options.playlist,
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.options.playlist = i;
                            s.persist(cx);
                            cx.notify()
                        }))
                    })),
            )
    }
}
