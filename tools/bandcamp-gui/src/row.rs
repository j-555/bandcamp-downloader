use crate::{
    Desktop,
    state::{Job, Status},
    theme::{Theme, col, row},
};
use gpui::{prelude::*, *};

impl Job {
    fn color(&self, t: Theme) -> u32 {
        match self.status {
            Status::Failed(_) => t.error,
            Status::Done => {
                if t.dark {
                    0x90dbb4
                } else {
                    0x226c50
                }
            }
            Status::Running(_) => {
                if t.dark {
                    0xa9d6ff
                } else {
                    0x265c95
                }
            }
            _ => t.muted,
        }
    }
    fn badge(&self, t: Theme) -> Div {
        let label = match &self.status {
            Status::Failed(_) => "failed",
            Status::Running(_) if self.meter.phase == "fetch" => "fetching",
            status => status.text(),
        };
        let color = self.color(t);
        row()
            .gap(px(6.))
            .text_size(px(11.))
            .text_color(rgb(color))
            .child(div().size(px(6.)).rounded_full().bg(rgb(color)))
            .child(label.to_string())
    }
    fn detail(&self) -> String {
        let m = &self.meter;
        match &self.status {
            Status::Failed(e) => {
                if let Some((code, rest)) = e.split_once(" for http") {
                    let reason = rest.rsplit_once(": ").map_or("request failed", |(_, r)| r);
                    return format!("{code} · {reason}");
                }
                e.clone()
            }
            Status::Waiting => "waiting for a turn".into(),
            Status::Running(_) if m.index == 0 => "reading release details…".into(),
            Status::Cancelled => "download stopped".into(),
            Status::Skipped => "already in folder".into(),
            Status::Done if m.skipped > 0 => {
                format!("{} saved · {} skipped", m.count - m.skipped, m.skipped)
            }
            Status::Done if m.count > 1 => format!("{} tracks saved", m.count),
            Status::Done => "track saved".into(),
            _ => format!("{}/{}   {}", m.index, m.count, m.title),
        }
    }
    fn bar(&self, t: Theme) -> Div {
        let ratio = if self.status.finished() {
            Some(1.)
        } else {
            self.meter.fraction()
        };
        let track = row()
            .flex_1()
            .h(px(5.))
            .rounded_full()
            .overflow_hidden()
            .bg(rgb(t.line));
        let tint = self.color(t);
        let active = matches!(self.status, Status::Running(_));
        let track = match ratio {
            Some(value) => track.child(
                div()
                    .rounded_full()
                    .bg(rgb(tint))
                    .h_full()
                    .w(relative(value)),
            ),
            None if active => track.justify_between().children(
                (0..30).map(|_| div().rounded_full().h_full().w(px(8.)).bg(rgb(t.edge))),
            ),
            None => track,
        };
        row()
            .w_full()
            .gap(px(10.))
            .child(track)
            .when_some(ratio, |d, f| {
                d.child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(tint))
                        .child(format!("{}%", (100. * f).floor() as u32)),
                )
            })
            .when(active && ratio.is_none(), |d| {
                d.child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(t.muted))
                        .child("size unknown"),
                )
            })
    }
}

impl Desktop {
    fn art_tile(&self, j: &Job, t: Theme) -> Div {
        let url = j.cover_key();
        let thumb = self.thumbs.items.get(url).and_then(|t| t.image.clone());
        let cover = thumb.or_else(|| {
            if self.preview_url != url {
                return None;
            }
            Some(self.release.as_ref()?.art.as_ref()?.cover.clone())
        });
        row()
            .size(px(80.))
            .flex_shrink_0()
            .justify_center()
            .rounded(px(13.))
            .bg(rgb(t.rail))
            .when_else(
                cover.is_some(),
                |d| {
                    d.when_some(cover, |d, img_data| {
                        d.child(img(img_data).size_full().rounded(px(13.)))
                    })
                },
                |d| {
                    d.child(
                        div()
                            .text_size(px(26.))
                            .text_color(rgb(t.hint))
                            .font_family("Segoe UI Symbol")
                            .child("♫"),
                    )
                },
            )
    }
    fn labels(&self, j: &Job) -> (String, String) {
        let key = j.cover_key();
        let m = &j.meter;
        let preview = self.release.as_ref().filter(|_| key == self.preview_url);
        let thumb = self.thumbs.items.get(key);
        let (title, artist, parent) = if !m.album.is_empty() {
            (&m.album, &m.artist, &m.parent)
        } else if let Some(v) = thumb.filter(|v| !v.title.is_empty()) {
            (&v.title, &v.artist, &v.album)
        } else if let Some(r) = preview {
            (&r.title, &r.artist, &m.parent)
        } else {
            let path = j.url.trim_end_matches('/');
            let slug = path.rsplit('/').next().map_or(path, |s| s);
            return (slug.replace('-', " "), j.url.clone());
        };
        let subtitle = if !parent.is_empty() {
            format!("{artist} · {parent}")
        } else if j.discography {
            format!("{artist} · discography")
        } else if j.url.contains("/album/") {
            format!("{artist} · album")
        } else {
            format!("{artist} · single")
        };
        (title.clone(), subtitle)
    }
    fn info(&self, j: &Job, t: Theme, i: usize, cx: &mut Context<Self>) -> Div {
        let (title, by) = self.labels(j);
        let detail = j.detail();
        let reason = j.status.text().to_owned();
        col()
            .min_w_0()
            .flex_1()
            .gap(px(6.))
            .child(
                row()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_size(px(16.))
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    )
                    .child(j.badge(t)),
            )
            .child(div().text_color(rgb(t.muted)).truncate().child(by))
            .child(
                div()
                    .id(("detail", i))
                    .truncate()
                    .text_size(px(12.))
                    .text_color(rgb(j.color(t)))
                    .child(detail.clone())
                    .when(matches!(j.status, Status::Failed(_)), |d| {
                        d.cursor_pointer()
                            .hover(|d| d.underline())
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.message = reason.clone();
                                cx.notify()
                            }))
                    }),
            )
    }
    pub fn job(&self, t: Theme, i: usize, cx: &mut Context<Self>) -> Option<Div> {
        let j = self.queue.0.get(i)?;
        let info = self.info(j, t, i, cx);
        let stats = if j.meter.seq == 0
            || matches!(
                j.status,
                Status::Skipped | Status::Failed(_) | Status::Cancelled
            ) {
            String::new()
        } else {
            j.meter.summary()
        };
        Some(
            div().w_full().h(px(168.)).pb(px(12.)).child(
                t.panel()
                    .shadow_none()
                    .p(px(14.))
                    .gap(px(3.))
                    .child(row().gap(px(16.)).child(self.art_tile(j, t)).child(info))
                    .child(j.bar(t))
                    .child(
                        row()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .text_color(rgb(t.muted))
                                    .text_size(px(11.))
                                    .truncate()
                                    .child(stats),
                            )
                            .child(self.actions(i, t, cx)),
                    ),
            ),
        )
    }
}
