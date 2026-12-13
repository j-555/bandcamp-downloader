use crate::parser::{Album, Track};
use std::{cell::RefCell, path::Path, time::Instant};

// event mode runs serially so a retry can replace the current file's partial credit
thread_local! {
    static METER: RefCell<Option<Meter>> = const { RefCell::new(None) };
}

#[derive(Default)]
struct Meter {
    seq: u64,
    count: usize,
    index: usize,
    skips: usize,
    total: u64,
    unknown: usize,
    complete: u64,
    current: u64,
    expected: u64,
    wire: u64,
    start: Option<Instant>,
    last: Option<Instant>,
    active: bool,
    labels: String,
}

fn clean(s: &str) -> String {
    s.chars()
        .take(512)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}
fn update(f: impl FnOnce(&mut Meter)) {
    METER.with_borrow_mut(|slot| {
        if let Some(m) = slot {
            f(m)
        }
    })
}
impl Meter {
    fn size(&mut self, size: u64) {
        if self.expected == 0 {
            self.unknown = self.unknown.saturating_sub(1)
        }
        self.total = self.total - self.expected + size;
        self.expected = size;
    }
    fn report(&mut self, phase: &str) {
        let now = Instant::now();
        self.last = Some(now);
        self.seq += 1;
        let elapsed = self.start.map_or(0, |s| now.duration_since(s).as_millis());
        let pos = self.complete + self.current;
        let total = if self.unknown == 0 && pos <= self.total {
            self.total
        } else {
            0
        };
        println!(
            "bc1\t{}\t{phase}\t{pos}\t{total}\t{}\t{elapsed}\t{}\t{}\t{}\t{}",
            self.seq, self.wire, self.index, self.count, self.skips, self.labels
        );
    }
}

pub fn begin(albums: &[Album]) {
    let mut m = Meter::default();
    for t in albums.iter().flat_map(|a| &a.tracks) {
        m.count += 1;
        m.total += t.size as u64;
        m.unknown += usize::from(t.size == 0);
    }
    METER.with_borrow_mut(|slot| *slot = Some(m));
}

pub fn track(a: &Album, t: &Track, path: &Path) {
    update(|m| {
        m.index += 1;
        m.expected = t.size as u64;
        m.current = 0;
        m.labels = format!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            clean(&t.title),
            clean(&a.artist),
            clean(&a.title),
            clean(&a.parent),
            clean(&path.to_string_lossy()),
            clean(&a.source)
        );
        m.report("fetch");
    })
}
pub fn attempt() {
    update(|m| {
        m.current = 0;
        m.active = true;
    })
}
pub fn response(code: u32, range: &str, len: Option<usize>) {
    update(|m| {
        if !m.active {
            return;
        }
        let base = if code == 206 {
            let Some(n) = range
                .strip_prefix("bytes ")
                .and_then(|s| s.split_once('-'))
                .and_then(|(s, _)| s.parse::<u64>().ok())
            else {
                return;
            };
            n
        } else {
            0
        };
        if let Some(n) = len
            .and_then(|n| base.checked_add(n as u64))
            .filter(|&n| n > 0)
        {
            m.size(n)
        }
        m.current = base;
        m.start.get_or_insert_with(Instant::now);
        m.report("read");
    })
}
pub fn bytes(n: usize) {
    update(|m| {
        if !m.active {
            return;
        }
        m.current += n as u64;
        m.wire += n as u64;
        if m.last.is_none_or(|t| t.elapsed().as_millis() >= 100) {
            m.report("read")
        }
    })
}
pub fn finish(size: usize, skipped: bool) {
    update(|m| {
        m.active = false;
        m.size(size as u64);
        m.complete += size as u64;
        m.current = 0;
        m.skips += usize::from(skipped);
        m.report(if skipped { "skip" } else { "saved" })
    })
}
pub fn stop_reading() {
    update(|m| {
        m.active = false;
        m.current = 0;
    })
}
pub fn reason(msg: &str) {
    if METER.with_borrow(Option::is_some) {
        failure(msg)
    }
}
pub fn failure(msg: &str) {
    println!("error\t{}", clean(msg))
}
