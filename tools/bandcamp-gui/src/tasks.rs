use crate::{
    Desktop, Page, art,
    error::Result,
    meter::Meter,
    process::Control,
    services::{Kind, detected, links},
    settings,
    state::Status,
};
use gpui::{prelude::*, *};
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};

// one replaceable progress slot keeps the worker independent of the frame rate
#[derive(Default)]
struct Events {
    progress: Option<Meter>,
    result: Option<Result<Meter>>,
    wake: Option<Waker>,
}
impl Events {
    fn publish(&mut self, progress: Option<Meter>, result: Option<Result<Meter>>) {
        self.progress = progress;
        self.result = result;
        if let Some(w) = self.wake.take() {
            w.wake()
        }
    }
}

impl Desktop {
    pub fn clear(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(a) = self.release.take().and_then(|r| r.art) {
            cx.drop_image(a.cover, Some(w));
            cx.drop_image(a.glow, Some(w));
        }
        self.pending = None;
        self.detected = None;
        if self.ready {
            self.message.clear()
        }
    }
    pub fn preview(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.clear(w, cx);
        if !self.ready {
            return;
        }
        match links(&self.draft.text) {
            Ok(batch) => {
                self.detected = detected(&batch);
                if batch.len() == 1 && !self.discography && self.detected != Some(Kind::Artist)
                {
                    self.pending = Some(batch[0].0.to_owned());
                    self.fetch(cx);
                }
            }
            Err(e) => self.message = e.to_string(),
        }
    }
    fn fetch(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        let Some(url) = self.pending.take() else {
            return;
        };
        self.loading = true;
        let task = cx.background_spawn(async move { art::fetch(url) });
        let source = self.draft.text.clone();
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |s, cx| {
                s.loading = false;
                if source == s.draft.text && !s.discography && s.pending.is_none() {
                    match res {
                        Ok(release) => {
                            s.preview_url = source.trim().to_owned();
                            s.release = Some(release)
                        }
                        Err(e) => s.message = e.to_string(),
                    }
                }
                s.fetch(cx);
                cx.notify()
            });
        })
        .detach()
    }
    pub fn download(&mut self, cx: &mut Context<Self>) {
        if !self.ready {
            return;
        }
        match self
            .queue
            .add(&self.draft.text, &self.options, self.discography)
        {
            Ok(()) => {
                self.message.clear();
                self.page = Page::Queue;
                self.start(cx)
            }
            Err(e) => self.message = e.to_string(),
        }
    }
    pub fn toggle(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.queue.toggle(i) {
            if let Some(c) = self.active.clone() {
                let task = cx.background_spawn(async move { c.cancel() });
                cx.spawn(async move |this, cx| {
                    if let Err(e) = task.await {
                        let _ = this.update(cx, |s, cx| {
                            s.message = e.to_string();
                            cx.notify()
                        });
                    }
                })
                .detach()
            }
        } else {
            self.start(cx)
        }
    }
    pub fn start(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.queue.start() else {
            return;
        };
        let control = Arc::new(Control::default());
        self.active = Some(control.clone());
        let events = Arc::new(Mutex::new(Events::default()));
        Self::dispatch(events.clone(), control, job, cx);
        cx.spawn(async move |this, cx| {
            loop {
                let (message, result) = std::future::poll_fn(|ctx| {
                    let Ok(mut e) = events.lock() else {
                        return Poll::Ready((None, None));
                    };
                    if e.progress.is_none() && e.result.is_none() {
                        e.wake = Some(ctx.waker().clone());
                        return Poll::Pending;
                    }
                    Poll::Ready((e.progress.take(), e.result.take()))
                })
                .await;
                let done = result.is_some() || message.is_none();
                let _ = this.update(cx, |s, cx| {
                    if let Some(result) = result {
                        s.active = None;
                        if s.removing {
                            s.queue
                                .0
                                .retain(|j| !matches!(j.status, Status::Running(_)));
                            s.removing = false;
                        } else {
                            s.queue.finish(result);
                        }
                        s.start(cx);
                    } else if let (Some(job), Some(msg)) = (s.queue.running(), message) {
                        job.meter = msg;
                        job.status = Status::Running("downloading".into());
                    }
                    cx.notify();
                });
                if done {
                    break;
                }
            }
        })
        .detach()
    }

    pub fn apply(&mut self, cx: &mut Context<Self>) {
        if self.filename.text.trim().is_empty() {
            self.message = "enter a filename template".into();
            return;
        }
        self.options.template = self.filename.text.clone();
        self.page = Page::Save;
        self.persist(cx)
    }
    pub fn persist(&mut self, cx: &mut Context<Self>) {
        if !self.ready {
            return;
        }
        if self.saving {
            self.dirty = true;
            return;
        }
        self.saving = true;
        let options = self.options.clone();
        let task = cx.background_spawn(async move { options.save(&settings::file()?) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |s, cx| {
                s.saving = false;
                if let Err(e) = res {
                    s.message = e.to_string();
                    cx.notify()
                }
                if s.dirty {
                    s.dirty = false;
                    s.persist(cx)
                }
            });
        })
        .detach()
    }

    pub fn choose(&mut self, cx: &mut Context<Self>) {
        let task = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("choose folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |s, cx| {
                match res {
                    Ok(Ok(Some(mut paths))) => {
                        if let Some(path) = paths.pop() {
                            s.options.folder = path;
                            s.persist(cx)
                        }
                    }
                    Ok(Ok(None)) => (),
                    _ => s.message = "unable to open folder picker".into(),
                }
                cx.notify()
            });
        })
        .detach()
    }
    pub fn open_path(&self, folder: std::path::PathBuf, cx: &mut Context<Self>) {
        let task = cx
            .background_spawn(async move { std::fs::create_dir_all(&folder).map(|_| folder) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |s, cx| match res {
                Ok(folder) => cx.open_with_system(&folder),
                Err(e) => {
                    s.message = e.to_string();
                    cx.notify()
                }
            });
        })
        .detach()
    }
}

impl Desktop {
    fn dispatch(
        events: Arc<Mutex<Events>>,
        control: Arc<Control>,
        job: crate::state::Job,
        cx: &mut Context<Self>,
    ) {
        let worker = events;
        cx.background_spawn(async move {
            let result = control.run(job, |msg| {
                if let Ok(mut e) = worker.lock() {
                    e.publish(Some(msg), None)
                }
            });
            if let Ok(mut e) = worker.lock() {
                e.publish(None, Some(result))
            }
        })
        .detach();
    }
}
