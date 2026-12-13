use crate::{
    Desktop,
    art::Release,
    theme::{Theme, col, icon, row},
};
use gpui::{prelude::*, *};

impl Desktop {
    fn meta(&self, t: Theme, r: &Release) -> Div {
        row()
            .gap(px(17.))
            .items_start()
            .h(px(112.))
            .when_some(r.art.as_ref(), |d, a| {
                d.child(
                    img(a.cover.clone())
                        .size(px(112.))
                        .flex_shrink_0()
                        .rounded(px(16.))
                        .shadow_lg(),
                )
            })
            .child(
                col()
                    .pt(px(4.))
                    .gap(px(5.))
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(r.title.clone()),
                    )
                    .child(
                        div()
                            .text_color(rgb(t.muted))
                            .truncate()
                            .child(r.artist.clone()),
                    ),
            )
    }
    fn tracks(&self, t: Theme, n: usize, h: f32, cx: &mut Context<Self>) -> Div {
        let height = (n as f32 * 22.).min(if h < 720. {
            66.
        } else {
            (h * 0.91 - 575.).clamp(44., 154.)
        });
        div()
            .border_t_1()
            .border_color(rgb(t.line))
            .mt(px(16.))
            .pt(px(8.))
            .child(
                uniform_list(
                    "tracks",
                    n,
                    cx.processor(move |s, range: std::ops::Range<usize>, _, _| {
                        range
                            .filter_map(|i| {
                                let title = s.release.as_ref()?.tracks.get(i)?;
                                Some(
                                    row()
                                        .w_full()
                                        .h(px(22.))
                                        .text_size(px(11.))
                                        .text_color(rgb(t.hint))
                                        .child(
                                            div()
                                                .w(px(35.))
                                                .text_right()
                                                .mr(px(10.))
                                                .child((i + 1).to_string()),
                                        )
                                        .child(div().truncate().child(title.clone())),
                                )
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .h(px(height)),
            )
    }
    fn caption(&self, n: usize) -> String {
        let kind = if self.draft.text.contains("/track/") {
            "track"
        } else {
            "album"
        };
        let suffix = if n == 1 { "" } else { "s" };
        format!("{kind} · {n} track{suffix} · mp3")
    }
    pub fn card(&self, t: Theme, r: &Release, h: f32, cx: &mut Context<Self>) -> Div {
        let n = r.tracks.len();
        t.panel()
            .mt(px(31.))
            .relative()
            .when_some(r.art.as_ref(), |d, a| {
                d.child(
                    img(a.glow.clone())
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .h(px(280.))
                        .rounded(px(17.))
                        .object_fit(ObjectFit::Fill)
                        .opacity(if t.dark { 0.30 } else { 0.22 }),
                )
            })
            .child(
                col()
                    .relative()
                    .p(px(16.))
                    .pb(px(13.))
                    .child(self.meta(t, r))
                    .child(self.tracks(t, n, h, cx))
                    .child(
                        t.button("download", "download", true)
                            .mt(px(14.))
                            .h(px(49.))
                            .rounded(px(14.))
                            .text_size(px(13.))
                            .flex_row_reverse()
                            .shadow_md()
                            .child(icon("save", 16., t.bg))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.download(cx);
                                cx.notify()
                            })),
                    )
                    .child(
                        div()
                            .text_center()
                            .mt(px(6.))
                            .text_color(rgb(t.hint))
                            .text_size(px(11.))
                            .child(self.caption(n)),
                    ),
            )
    }
}
