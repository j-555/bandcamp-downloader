use crate::{
    Desktop,
    theme::{Theme, col, row},
};
use gpui::{prelude::*, *};

impl Desktop {
    pub fn services(&self, t: Theme, cx: &mut Context<Self>) -> Div {
        let open = self.services_open;
        let pill = t
            .button("services", "supported services", open)
            .rounded_full()
            .h(px(30.))
            .text_size(px(11.))
            .child(div().text_size(px(13.)).child(if open { "−" } else { "+" }))
            .on_click(cx.listener(|s, _, _, cx| {
                s.services_open = !s.services_open;
                cx.notify()
            }));
        col()
            .relative()
            .items_end()
            .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                if s.services_open {
                    s.services_open = false;
                    cx.notify()
                }
            }))
            .child(pill)
            .when(open, |d| d.child(services_panel(t)))
    }
}

fn services_panel(t: Theme) -> Div {
    let dot = |color| div().size(px(7.)).rounded_full().bg(rgb(color));
    t.panel()
        .absolute()
        .bottom(px(38.))
        .right(px(0.))
        .occlude()
        .w(px(250.))
        .rounded(px(14.))
        .p(px(15.))
        .gap(px(11.))
        .text_size(px(12.))
        .child(
            row()
                .gap(px(9.))
                .child(dot(0x299eb1))
                .child(div().font_weight(FontWeight::BOLD).child("bandcamp"))
                .child(div().flex_1())
                .child(div().text_color(rgb(t.muted)).child("available")),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(rgb(t.muted))
                .child("tracks, albums & discographies"),
        )
        .child(
            row()
                .border_t_1()
                .border_color(rgb(t.line))
                .pt(px(11.))
                .gap(px(9.))
                .child(dot(0x1db954))
                .child("spotify")
                .child(div().flex_1())
                .child(div().text_color(rgb(t.muted)).child("coming soon")),
        )
}
