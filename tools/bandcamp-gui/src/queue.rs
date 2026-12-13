use crate::{
    Desktop, Page,
    state::Status,
    theme::{Theme, col, row},
    thumbs::Visible,
};
use gpui::{prelude::*, *};

impl Desktop {
    fn header(&self, t: Theme, cx: &mut Context<Self>) -> Div {
        let jobs = &self.queue.0;
        let pending = jobs.iter().filter(|j| j.status.pending()).count();
        let failed = jobs.iter().any(|j| matches!(j.status, Status::Failed(_)));
        let finished = jobs.iter().any(|j| j.status.finished());
        row()
            .w_full()
            .gap(px(8.))
            .mb(px(18.))
            .child(
                col()
                    .flex_1()
                    .gap(px(7.))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(23.))
                            .child("queue"),
                    )
                    .child(
                        div()
                            .text_color(rgb(t.muted))
                            .text_size(px(12.))
                            .child(format!("{pending} pending   ·   {} total", jobs.len())),
                    ),
            )
            .when(failed, |d| {
                d.child(
                    t.button("retry-all", "retry failed", false)
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.retry_all(cx);
                            cx.notify();
                        })),
                )
            })
            .when(finished, |d| {
                d.child(
                    t.button("clear", "clear finished", false)
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.queue.0.retain(|j| !j.status.finished());
                            s.message.clear();
                            cx.notify()
                        })),
                )
            })
    }
    fn empty(&self, t: Theme, cx: &mut Context<Self>) -> Div {
        col()
            .items_center()
            .pt(px(56.))
            .gap(px(14.))
            .child(t.cat(116))
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .child("no downloads yet"),
            )
            .child(
                div()
                    .text_color(rgb(t.muted))
                    .child("paste a track, an album or several links"),
            )
            .child(
                t.button("add", "add music   ctrl+l", true)
                    .mt(px(10.))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.page = Page::Save;
                        cx.notify()
                    })),
            )
    }
    pub fn jobs(&self, t: Theme, h: f32, cx: &mut Context<Self>) -> Div {
        let n = self.queue.0.len();
        if n == 0 {
            return self.empty(t, cx);
        }
        col().child(self.header(t, cx)).child(
            uniform_list(
                "jobs",
                n,
                cx.processor(move |s, range: std::ops::Range<usize>, _, cx| {
                    range.filter_map(|i| s.job(t, i, cx)).collect::<Vec<_>>()
                }),
            )
            .with_decoration(Visible(cx.weak_entity()))
            .w_full()
            .h(px((h * 0.9 - 154.).min(n as f32 * 168.))),
        )
    }
    pub fn actions(&self, i: usize, t: Theme, cx: &mut Context<Self>) -> Div {
        let job = &self.queue.0[i];
        let path = if job.meter.folder.as_os_str().is_empty() || job.discography {
            job.options.folder.clone()
        } else {
            job.meter.folder.clone()
        };
        let action = if job.status.pending() {
            "cancel"
        } else {
            "retry"
        };
        let button = |name: &'static str| {
            t.button((name, i), name, false)
                .h(px(26.))
                .px(px(9.))
                .text_size(px(11.))
                .rounded(px(8.))
        };
        row()
            .gap(px(5.))
            .flex_shrink_0()
            .child(
                button("folder")
                    .on_click(cx.listener(move |s, _, _, cx| s.open_path(path.clone(), cx))),
            )
            .when(!job.status.finished(), |d| {
                d.child(button(action).on_click(cx.listener(move |s, _, _, cx| {
                    s.toggle(i, cx);
                    cx.notify()
                })))
            })
            .child(button("remove").on_click(cx.listener(move |s, _, _, cx| {
                s.remove(i, cx);
                cx.notify()
            })))
    }
    fn remove(&mut self, i: usize, cx: &mut Context<Self>) {
        if self
            .queue
            .0
            .get(i)
            .is_some_and(|j| matches!(j.status, Status::Running(_)))
        {
            self.removing = true;
            self.toggle(i, cx);
        } else {
            self.queue.0.remove(i);
        }
        self.message.clear();
    }
}

impl Desktop {
    fn retry_all(&mut self, cx: &mut Context<Self>) {
        for j in &mut self.queue.0 {
            if matches!(j.status, Status::Failed(_)) {
                j.status = Status::Waiting
            }
        }
        self.start(cx);
    }
}
