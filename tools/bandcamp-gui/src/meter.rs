use std::path::PathBuf;

#[derive(Clone, Default, Debug)]
pub struct Meter {
    pub seq: u64,
    pub bytes: u64,
    pub total: u64,
    wire: u64,
    ms: u64,
    pub index: u32,
    pub count: u32,
    pub skipped: u32,
    pub phase: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub parent: String,
    pub folder: PathBuf,
    pub source: String,
}

impl Meter {
    pub fn parse(line: &str) -> Option<Self> {
        let mut p = line.split('\t');
        if p.next()? != "bc1" {
            return None;
        }
        let m = Self {
            seq: p.next()?.parse().ok()?,
            phase: p.next()?.into(),
            bytes: p.next()?.parse().ok()?,
            total: p.next()?.parse().ok()?,
            wire: p.next()?.parse().ok()?,
            ms: p.next()?.parse().ok()?,
            index: p.next()?.parse().ok()?,
            count: p.next()?.parse().ok()?,
            skipped: p.next()?.parse().ok()?,
            title: p.next()?.into(),
            artist: p.next()?.into(),
            album: p.next()?.into(),
            parent: p.next()?.into(),
            folder: p.next()?.into(),
            source: p.next()?.into(),
        };
        if p.next().is_some()
            || m.index == 0
            || m.index > m.count
            || m.skipped > m.index
            || m.seq == 0
            || m.total > 0 && m.bytes > m.total
            || !m.folder.is_absolute()
            || !matches!(m.phase.as_str(), "fetch" | "read" | "saved" | "skip")
        {
            return None;
        }
        Some(m)
    }
    pub fn accept(&mut self, next: Self) -> bool {
        if next.seq <= self.seq
            || next.index < self.index
            || next.wire < self.wire
            || next.ms < self.ms
            || next.skipped < self.skipped
            || self.seq > 0 && self.count != next.count
        {
            return false;
        }
        // a restarted range may legitimately lower credited bytes, never network bytes
        *self = next;
        true
    }
    pub fn fraction(&self) -> Option<f32> {
        (self.total > 0).then(|| self.bytes as f32 / self.total as f32)
    }
    fn rate(&self) -> Option<f64> {
        (self.ms > 0 && self.wire > 0).then(|| self.wire as f64 * 1000. / self.ms as f64)
    }
    pub fn summary(&self) -> String {
        let mut text = amount(self.bytes as f64);
        if self.total > 0 {
            text += &format!(" / {}", amount(self.total as f64));
        }
        if let Some(rate) = self.rate() {
            text += &format!("   ·   {}/s", amount(rate));
            if self.total > self.bytes {
                let seconds = ((self.total - self.bytes) as f64 / rate).ceil() as u64;
                text += &format!("   ·   {}:{:02} left", seconds / 60, seconds % 60)
            }
        }
        text
    }
}
fn amount(bytes: f64) -> String {
    if bytes < 1024. {
        format!("{bytes:.0} B")
    } else if bytes < 1048576. {
        format!("{:.0} KiB", bytes / 1024.)
    } else {
        format!("{:.1} MiB", bytes / 1048576.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(data: &str) -> Meter {
        Meter::parse(&format!(
            "bc1\t{data}\t1\t2\t0\tsong\tartist\tep\t\tC:\\Music\thttps://a.bandcamp.com/ep"
        ))
        .unwrap()
    }
    #[test]
    fn resumed() {
        let m = event("3\tread\t750\t1000\t250\t500");
        assert_eq!(m.fraction(), Some(0.75));
        assert_eq!(m.rate(), Some(500.));
        assert!(m.summary().contains("0:01 left"));
    }
    #[test]
    fn unknown() {
        let m = event("1\tread\t200\t0\t200\t100");
        assert!(m.fraction().is_none());
        assert!(!m.summary().contains("left"));
    }
    #[test]
    fn stale_and_malformed() {
        let mut m = event("4\tread\t60\t100\t60\t100");
        assert!(!m.accept(event("2\tread\t20\t100\t20\t30")));
        assert!(!m.accept(event("5\tread\t20\t100\t20\t200")));
        assert!(m.accept(event("6\tread\t10\t100\t70\t300")));
        for bad in [
            "",
            "bc1\t2",
            "error\tmissing",
            "bc1\t7\tread\t40\t10\t70\t50\t1\t2\t0\ts\ta\tb\t\tC:\\out",
        ] {
            assert!(Meter::parse(bad).is_none())
        }
    }
}
