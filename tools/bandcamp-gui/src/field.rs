use crate::{Desktop, Page};
use gpui::{prelude::*, *};

#[derive(Default)]
pub struct Field {
    pub text: String,
    cursor: usize,
    all: bool,
}

impl Field {
    pub fn new(text: String) -> Self {
        Self {
            cursor: text.len(),
            text,
            all: false,
        }
    }
    pub fn insert(&mut self, s: &str, limit: usize) -> bool {
        let size = if self.all { 0 } else { self.text.len() };
        if size + s.len() > limit {
            return false;
        }
        if self.all {
            *self = Self::default()
        }
        let clean = s.replace(['\r', '\n', '\t'], " ");
        self.text.insert_str(self.cursor, &clean);
        self.cursor += clean.len();
        true
    }
    fn edit(&mut self, k: &Keystroke, limit: usize) -> bool {
        let prev = self.text[..self.cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i);
        let next = self.text[self.cursor..]
            .chars()
            .next()
            .map_or(self.cursor, |c| self.cursor + c.len_utf8());
        match k.key.as_str() {
            "backspace" | "delete" if self.all => *self = Self::default(),
            "backspace" => {
                self.text.replace_range(prev..self.cursor, "");
                self.cursor = prev;
            }
            "delete" => self.text.replace_range(self.cursor..next, ""),
            "left" => self.cursor = prev,
            "right" => self.cursor = next,
            "home" => self.cursor = 0,
            "end" => self.cursor = self.text.len(),
            "space" => return self.insert(" ", limit),
            _ => return k.key_char.as_ref().is_some_and(|c| self.insert(c, limit)),
        }
        self.all = false;
        true
    }
    pub fn display(&self, hint: &str) -> String {
        if self.text.is_empty() {
            return hint.into();
        }
        let left = &self.text[..self.cursor];
        let start = left.char_indices().rev().nth(59).map_or(0, |(i, _)| i);
        format!(
            "{}│{}",
            &left[start..],
            self.text[self.cursor..]
                .chars()
                .take(62)
                .collect::<String>()
        )
    }
    pub fn place(&mut self, x: f32) {
        let left = self.text[..self.cursor].chars().count().saturating_sub(60);
        let index = left + (x / 7.7).round() as usize;
        self.cursor = self
            .text
            .char_indices()
            .nth(index)
            .map_or(self.text.len(), |(i, _)| i);
        self.all = false;
    }
    pub fn select_all(&mut self) {
        self.all = !self.text.is_empty()
    }
    pub fn selected(&self) -> bool {
        self.all
    }
}

impl Desktop {
    pub fn paste(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = cx.read_from_clipboard().and_then(|i| i.text()) else {
            self.message = "clipboard has no text".into();
            cx.notify();
            return;
        };
        let filename = self.page == Page::Settings;
        let f = if filename {
            &mut self.filename
        } else {
            &mut self.draft
        };
        if s.len() > 32768 {
            self.message = "pasted text is too long".into();
            cx.notify();
            return;
        }
        let s = if filename {
            s
        } else {
            crate::services::normalize(&s)
        };
        if replace || !filename && (s.contains("://") || s.starts_with("spotify:")) {
            f.all = true
        }
        if !f.insert(s.trim(), if filename { 512 } else { 32768 }) {
            self.message = "pasted text is too long".into();
        } else if !filename {
            self.discography = false;
            self.services_open = false;
            self.preview(window, cx)
        }
        cx.notify();
    }

    fn navigate(&mut self, k: &Keystroke, cx: &mut Context<Self>) -> bool {
        if k.modifiers.control && matches!(k.key.as_str(), "l" | "j") {
            self.page = if k.key == "l" {
                self.draft.select_all();
                Page::Save
            } else {
                Page::Queue
            };
            cx.notify();
            return true;
        }
        false
    }
    pub fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if self.services_open {
            self.services_open = false;
            cx.notify();
            if k.key == "escape" {
                return;
            }
        }
        if self.navigate(k, cx) {
            return;
        }
        if self.page == Page::Queue {
            return;
        }
        let filename = self.page == Page::Settings;
        let f = if filename {
            &mut self.filename
        } else {
            &mut self.draft
        };
        if k.modifiers.control {
            match k.key.as_str() {
                "v" => self.paste(false, window, cx),
                "a" => f.select_all(),
                "c" | "x" if f.all => {
                    cx.write_to_clipboard(ClipboardItem::new_string(f.text.clone()));
                    if k.key == "x" {
                        *f = Field::default();
                        if !filename {
                            self.clear(window, cx)
                        }
                    }
                }
                _ => return,
            }
        } else if k.key == "enter" {
            self.enter(filename, window, cx)
        } else {
            let old = f.text.clone();
            f.edit(k, if filename { 512 } else { 32768 });
            if !filename && old != f.text {
                self.discography = false;
                self.clear(window, cx)
            }
        }
        cx.notify();
    }

    fn enter(&mut self, filename: bool, window: &mut Window, cx: &mut Context<Self>) {
        if filename {
            self.apply(cx)
        } else if self.can_download() {
            self.download(cx)
        } else {
            self.preview(window, cx)
        }
    }
}
