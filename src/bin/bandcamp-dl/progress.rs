use crate::{config::Config, parser::Album};
use std::{io::IsTerminal, sync::Mutex, time::Instant};

static STATE: Mutex<Option<Meter>> = Mutex::new(None);
struct Meter {
    total: usize,
    expected: u64,
    done: usize,
    bytes: u64,
    start: Instant,
    last: Instant,
    width: usize,
}
fn eta(sec: u64) -> String {
    match sec {
        0..60 => format!("{sec}s"),
        60..3600 => format!("{}m{:02}s", sec / 60, sec % 60),
        _ => format!("{}h{:02}m", sec / 3600, sec / 60 % 60),
    }
}
impl Meter {
    fn draw(&mut self) {
        let mb = self.bytes as f64 / 1048576.;
        let expected = self.expected as f64 / 1048576.;
        let mut line = format!(
            "{}/{} files {mb:.1}/{expected:.1} mb",
            self.done, self.total
        );
        if let Some(value) = (100 * self.bytes).checked_div(self.expected) {
            let pct = value.min(100);
            line += &format!(" {pct}%")
        }
        if self.bytes > 0 {
            let speed = mb / self.start.elapsed().as_secs_f64().max(0.000001);
            line += &format!(" {speed:.1} mb/s");
            if self.expected > 0 {
                let seconds = ((expected - mb) / speed).round() as u64;
                line += &format!(" eta {}", eta(seconds))
            }
        }
        eprint!("\r{line:width$}", width = self.width);
        self.width = line.len();
        self.last = Instant::now()
    }
    fn clear(&mut self) {
        if self.width > 0 {
            eprint!("\r{}\r", " ".repeat(self.width))
        }
        self.width = 0
    }
}
pub struct Monitor;
impl Drop for Monitor {
    fn drop(&mut self) {
        if let Ok(mut state) = STATE.lock() {
            if let Some(mut m) = state.take() {
                m.clear()
            }
        }
    }
}
pub fn begin(c: &Config, list: &[Album], expected: u64) -> Monitor {
    if !c.yes("no-progress") {
        let total = list
            .iter()
            .map(|a| a.tracks.len() + usize::from(!a.art.is_empty()))
            .sum();
        let mut m = Meter {
            total,
            expected,
            start: Instant::now(),
            last: Instant::now(),
            done: 0,
            bytes: 0,
            width: 0,
        };
        m.draw();
        if let Ok(mut state) = STATE.lock() {
            *state = Some(m)
        }
    }
    Monitor
}
pub fn update(n: usize, done: bool) {
    if let Ok(mut guard) = STATE.lock() {
        if let Some(m) = guard.as_mut() {
            m.bytes += n as u64;
            m.done += usize::from(done);
            if m.last.elapsed().as_millis() >= 200 {
                m.draw()
            }
        }
    }
}
pub fn log(msg: String) {
    let mut state = STATE.lock().ok();
    if let Some(m) = state.as_deref_mut().and_then(Option::as_mut) {
        m.clear()
    }
    eprintln!("{msg}")
}
pub fn color(c: &Config, msg: String, code: u8) {
    let enabled = code != 0
        && !c.yes("no-color")
        && std::io::stderr().is_terminal()
        && std::env::var("NO_COLOR").unwrap_or_default().is_empty()
        && !std::env::var("TERM").is_ok_and(|s| s.eq_ignore_ascii_case("dumb"));
    log(if enabled {
        format!("\x1b[{code}m{msg}\x1b[0m")
    } else {
        msg
    })
}
