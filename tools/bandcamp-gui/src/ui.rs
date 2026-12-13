use crate::{
    Desktop, Page,
    theme::{Theme, col, icon, row},
};
use gpui::{prelude::*, *};

impl Desktop {
    fn theme(&mut self, cx: &mut Context<Self>) {
        self.options.dark = !self.options.dark;
        self.persist(cx);
        cx.notify()
    }
    fn rail_item(
        &self,
        t: Theme,
        cx: &mut Context<Self>,
        page: Page,
        label: &'static str,
        symbol: &'static str,
    ) -> Stateful<Div> {
        let on = self.page == page;
        let color = if on { t.bg } else { t.muted };
        col()
            .id(label)
            .w(px(70.))
            .h(px(51.))
            .items_center()
            .justify_center()
            .rounded(px(14.))
            .gap(px(3.))
            .cursor_pointer()
            .text_size(px(10.))
            .text_color(rgb(color))
            .when(on, |d| d.bg(rgb(t.ink)).font_weight(FontWeight::BOLD))
            .when(!on, |d| d.hover(move |d| d.bg(rgb(t.line))))
            .when_else(
                page == Page::Save,
                |d| d.child(icon("save", 20., color)),
                |d| {
                    d.child(
                        div()
                            .text_size(px(18.))
                            .font_family("Segoe UI Symbol")
                            .child(symbol),
                    )
                },
            )
            .child(label)
            .on_click(cx.listener(move |s, _, _, cx| {
                if page == Page::Save && s.page == Page::Queue {
                    s.draft.select_all();
                }
                s.page = page;
                if s.ready {
                    s.message.clear()
                }
                cx.notify()
            }))
    }
    fn rail(&self, t: Theme, cx: &mut Context<Self>) -> Div {
        col()
            .w(px(92.))
            .h_full()
            .flex_shrink_0()
            .items_center()
            .py(px(16.))
            .border_r_1()
            .border_color(rgb(t.line))
            .bg(rgb(t.rail))
            .gap(px(7.))
            .child(
                div()
                    .id("theme")
                    .cursor_pointer()
                    .mb(px(12.))
                    .child(t.cat(36))
                    .on_click(cx.listener(|s, _, _, cx| s.theme(cx))),
            )
            .child(self.rail_item(t, cx, Page::Save, "save", ""))
            .child(self.rail_item(t, cx, Page::Queue, "queue", "☰"))
            .child(div().flex_1())
            .child(self.rail_item(t, cx, Page::Settings, "settings", "⚙"))
    }

    pub fn can_download(&self) -> bool {
        self.release.is_some()
            || self.detected == Some(crate::services::Kind::Artist)
            || self.discography
            || self.draft.text.split_whitespace().count() > 1
    }

    pub fn input(&self, t: Theme, filename: bool, cx: &mut Context<Self>) -> Div {
        let (field, hint) = if filename {
            (&self.filename, "filename template")
        } else {
            (&self.draft, "paste the link here")
        };
        row()
            .w_full()
            .h(px(38.))
            .border_1()
            .border_color(rgb(t.ink))
            .px(px(15.))
            .rounded(px(14.))
            .bg(rgb(t.field))
            .shadow_md()
            .gap(px(9.))
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    let origin = (f32::from(w.viewport_size().width) + 92. - 622.) / 2.;
                    let x = f32::from(e.position.x) - origin - if filename { 40. } else { 41. };
                    let f = if filename {
                        &mut s.filename
                    } else {
                        &mut s.draft
                    };
                    f.place(x);
                    cx.notify()
                }),
            )
            .when(!filename, |d| d.child(icon("link", 16., t.hint)))
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_size(px(14.))
                    .text_color(rgb(if field.text.is_empty() { t.hint } else { t.ink }))
                    .when(field.selected(), |d| d.bg(rgb(t.ink)).text_color(rgb(t.bg)))
                    .child(field.display(hint)),
            )
    }

    fn modes(&self, t: Theme, cx: &mut Context<Self>) -> Div {
        let auto = self.detected.map_or("auto", |k| k.label());
        let mode = |disc, label: &'static str| {
            let on = disc == self.discography;
            t.button(label, label, on)
                .h(px(26.))
                .px(px(10.))
                .rounded(px(9.))
                .border_0()
                .on_click(cx.listener(move |s, _, w, cx| {
                    s.discography = disc;
                    if !s.draft.text.is_empty() {
                        s.preview(w, cx)
                    }
                    cx.notify()
                }))
        };
        row()
            .mt(px(10.))
            .justify_between()
            .child(
                row()
                    .gap(px(2.))
                    .p(px(3.))
                    .bg(rgb(t.panel))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(rgb(t.line))
                    .child(mode(false, auto))
                    .when(auto != "discography", |d| {
                        d.child(mode(true, "discography"))
                    }),
            )
            .child(
                t.button("paste", "paste", false)
                    .flex_row_reverse()
                    .child(icon("paste", 14., t.ink))
                    .on_click(cx.listener(|s, _, w, cx| s.paste(true, w, cx))),
            )
    }
    fn mascot(&self, t: Theme, h: f32, cx: &mut Context<Self>) -> Div {
        let compact = h < 720.;
        col().child(
            row()
                .justify_center()
                .mb(px(if compact { 14. } else { 24. }))
                .child(
                    div()
                        .id("mascot")
                        .cursor_pointer()
                        .child(t.cat(if compact { 74 } else { 116 }))
                        .on_click(cx.listener(|s, _, _, cx| s.theme(cx))),
                ),
        )
    }
    fn save(&self, t: Theme, h: f32, cx: &mut Context<Self>) -> Div {
        let count = self.draft.text.split_whitespace().count();
        let batch = self.can_download();
        self.mascot(t, h, cx)
            .child(self.input(t, false, cx))
            .child(self.modes(t, cx))
            .when_some(self.release.as_ref(), |d, r| {
                d.child(self.card(t, r, h, cx))
            })
            .when(
                self.release.is_none()
                    && count > 0
                    && (self.detected.is_some() || self.message.is_empty()),
                |d| {
                    let text = if batch {
                        if count == 1 {
                            "download discography".into()
                        } else {
                            format!("download · {count} links")
                        }
                    } else if self.loading {
                        "loading preview…".into()
                    } else {
                        "preview".into()
                    };
                    d.child(
                        t.button("preview", text, batch)
                            .mt(px(28.))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                if batch {
                                    s.download(cx)
                                } else if !s.loading {
                                    s.preview(w, cx)
                                }
                                cx.notify()
                            })),
                    )
                },
            )
    }
}
impl Render for Desktop {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::new(self.options.dark);
        let h = f32::from(w.viewport_size().height);
        let top = if h < 720. { 18. } else { h * 0.09 };
        if self.page != Page::Queue || self.queue.0.is_empty() {
            self.visible(0..0, w, cx)
        }
        let page = match self.page {
            Page::Save => self.save(t, h, cx),
            Page::Settings => self.settings(t, cx),
            Page::Queue => self.jobs(t, h, cx),
        };
        row()
            .size_full()
            .bg(rgb(t.bg))
            .text_color(rgb(t.ink))
            .font_family("Consolas")
            .text_size(px(13.))
            .line_height(px(18.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(self.rail(t, cx))
            .child(
                col()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .pt(px(top))
                    .pb(px(12.))
                    .child(
                        col()
                            .w(px(622.))
                            .child(page)
                            .when(!self.message.is_empty(), |d| {
                                d.child(
                                    div()
                                        .mt(px(12.))
                                        .text_color(rgb(t.error))
                                        .child(self.message.clone()),
                                )
                            }),
                    )
                    .child(div().flex_1())
                    .child(self.folder(t, cx)),
            )
    }
}
