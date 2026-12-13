use crate::{Desktop, Page, art, process::command};
use gpui::{prelude::*, *};
use std::{collections::HashMap, io::BufRead, ops::Range, sync::Arc};

#[derive(Default)]
pub struct Thumb {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub image: Option<Arc<RenderImage>>,
}
fn load(url: &str) -> Option<Thumb> {
    let out = command()
        .ok()?
        .args(["--thumbnail", "--max-tries=1", url])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let mut data = out.stdout.as_slice();
    let mut label = || {
        let mut s = String::new();
        data.read_line(&mut s).ok()?;
        Some(s.trim().to_owned())
    };
    Some(Thumb {
        title: label()?,
        artist: label()?,
        album: label()?,
        image: art::thumbnail(data),
    })
}

#[derive(Default)]
pub struct Cache {
    pub items: HashMap<String, Thumb>,
    visible: Vec<String>,
    busy: bool,
}
pub struct Visible(pub WeakEntity<Desktop>);
impl UniformListDecoration for Visible {
    fn compute(
        &self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: Point<Pixels>,
        _: Pixels,
        _: usize,
        w: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        // measuring row zero does not mean it is visible
        let view = self.0.clone();
        w.defer(cx, move |w, cx| {
            let _ = view.update(cx, |s, cx| s.visible(range, w, cx));
        });
        div().into_any_element()
    }
}
impl Desktop {
    pub fn visible(&mut self, range: Range<usize>, w: &mut Window, cx: &mut Context<Self>) {
        let mut urls = vec![];
        if self.page == Page::Queue {
            for job in range.filter_map(|i| self.queue.0.get(i)).take(16) {
                let url = job.cover_key();
                if url == self.preview_url
                    && self.release.as_ref().is_some_and(|r| r.art.is_some())
                {
                    continue;
                }
                if !urls.iter().any(|u| u == url) {
                    urls.push(url.to_owned())
                }
            }
        }
        let cache = &mut self.thumbs;
        if cache.visible == urls {
            return;
        }
        cache.items.retain(|u, thumb| {
            if urls.contains(u) {
                return true;
            }
            if let Some(i) = thumb.image.take() {
                cx.drop_image(i, Some(w))
            }
            false
        });
        cache.visible = urls;
        self.next_thumb(cx);
    }
    fn next_thumb(&mut self, cx: &mut Context<Self>) {
        let cache = &mut self.thumbs;
        if cache.busy || !self.ready {
            return;
        }
        let Some(url) = cache
            .visible
            .iter()
            .find(|u| !cache.items.contains_key(*u))
            .cloned()
        else {
            return;
        };
        cache.busy = true;
        let task = cx.background_spawn(async move {
            let data = load(&url);
            (url, data)
        });
        cx.spawn(async move |this, cx| {
            let (url, item) = task.await;
            let _ = this.update(cx, |s, cx| {
                s.thumbs.busy = false;
                if s.thumbs.visible.contains(&url) {
                    s.thumbs.items.insert(url, item.unwrap_or_default());
                    cx.notify()
                }
                s.next_thumb(cx)
            });
        })
        .detach()
    }
}
