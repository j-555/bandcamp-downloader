use crate::{
    error::{Error, Result},
    meter::Meter,
    services::{Kind, links},
    settings::Settings,
};
use std::collections::VecDeque;

#[derive(Clone)]
pub struct Job {
    pub meter: Meter,
    pub url: String,
    pub options: Settings,
    pub discography: bool,
    pub status: Status,
}
impl Job {
    pub fn cover_key(&self) -> &str {
        if self.discography && !self.meter.source.is_empty() {
            &self.meter.source
        } else {
            &self.url
        }
    }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    Waiting,
    Running(String),
    Done,
    Skipped,
    Cancelled,
    Failed(String),
}
impl Status {
    pub fn finished(&self) -> bool {
        matches!(self, Self::Done | Self::Skipped)
    }
    pub fn text(&self) -> &str {
        match self {
            Self::Waiting => "queued",
            Self::Running(s) | Self::Failed(s) => s,
            Self::Done => "done",
            Self::Skipped => "skipped",
            Self::Cancelled => "cancelled",
        }
    }
    pub fn pending(&self) -> bool {
        matches!(self, Self::Waiting | Self::Running(_))
    }
}

#[derive(Default)]
pub struct Queue(pub VecDeque<Job>);
impl Queue {
    pub fn add(&mut self, input: &str, options: &Settings, discography: bool) -> Result<()> {
        let mut urls = Vec::new();
        for (url, kind) in links(input)? {
            let mode = discography || kind == Kind::Artist;
            if !urls.contains(&(url, mode))
                && !self.0.iter().any(|j| {
                    j.url == url
                        && j.options == *options
                        && j.discography == mode
                        && j.status.pending()
                })
            {
                urls.push((url, mode))
            }
        }
        if urls.is_empty() {
            return Err(Error::Invalid("already in the queue"));
        }
        if self.0.iter().filter(|j| j.status.pending()).count() + urls.len() > 64 {
            return Err(Error::Invalid("queue limit is 64"));
        }
        while self.0.len() + urls.len() > 64 {
            if let Some(i) = self.0.iter().position(|j| !j.status.pending()) {
                self.0.remove(i);
            }
        }
        self.0
            .extend(urls.into_iter().map(|(url, discography)| Job {
                meter: Meter::default(),
                url: url.into(),
                options: options.clone(),
                discography,
                status: Status::Waiting,
            }));
        Ok(())
    }
    pub fn start(&mut self) -> Option<Job> {
        if self.running().is_some() {
            return None;
        }
        let job = self.0.iter_mut().find(|j| j.status == Status::Waiting)?;
        job.meter = Meter::default();
        job.status = Status::Running("fetching".into());
        Some(job.clone())
    }
    pub fn running(&mut self) -> Option<&mut Job> {
        self.0
            .iter_mut()
            .find(|j| matches!(j.status, Status::Running(_)))
    }
    pub fn finish(&mut self, result: Result<Meter>) {
        if let Some(job) = self.running() {
            job.status = match result {
                Ok(m) => {
                    let skipped = m.count > 0 && m.count == m.skipped;
                    job.meter = m;
                    if skipped {
                        Status::Skipped
                    } else {
                        Status::Done
                    }
                }
                Err(Error::Cancelled) => Status::Cancelled,
                Err(e) => Status::Failed(e.to_string()),
            };
        }
    }
    pub fn toggle(&mut self, i: usize) -> bool {
        if let Some(job) = self.0.get_mut(i) {
            match job.status {
                Status::Running(_) => return true,
                Status::Waiting => job.status = Status::Cancelled,
                Status::Cancelled | Status::Failed(_) => job.status = Status::Waiting,
                _ => (),
            }
        }
        false
    }
}

#[test]
fn transitions() {
    let mut q = Queue::default();
    q.add(
        "https://example.bandcamp.com/track/a",
        &Settings::default(),
        false,
    )
    .unwrap();
    assert!(q.start().is_some() && q.start().is_none());
    assert!(q.toggle(0));
    q.finish(Err(Error::Cancelled));
    assert_eq!(q.0[0].status, Status::Cancelled);
    q.toggle(0);
    assert!(q.start().is_some());
    q.finish(Ok(Meter::default()));
    assert_eq!(q.0[0].status, Status::Done);
    assert!(links("--out=bad").is_err());
}

#[test]
fn full_queue_keeps_active_job() {
    let mut q = Queue::default();
    let url = "https://example.bandcamp.com/track/b";
    let s = Settings::default();
    q.add(
        &(0..64).map(|i| format!("{url}{i} ")).collect::<String>(),
        &s,
        false,
    )
    .unwrap();
    assert!(q.start().is_some());
    assert!(q.add(url, &s, false).is_err());
    q.toggle(1);
    q.add(url, &s, false).unwrap();
    assert_eq!(q.0.len(), 64);
    assert!(q.running().is_some());
    q.finish(Err(Error::Invalid("test")));
    assert!(matches!(q.0[0].status, Status::Failed(_)));
    q.toggle(0);
    assert_eq!(q.0[0].status, Status::Waiting);
}

#[test]
fn duplicates_and_skips() {
    let mut q = Queue::default();
    let url = "https://example.bandcamp.com/album/record";
    let settings = Settings::default();
    q.add(&format!("{url} {url}"), &settings, false).unwrap();
    assert_eq!(q.0.len(), 1);
    assert!(q.add(url, &settings, false).is_err());
    q.start();
    let mut m = Meter::default();
    m.count = 2;
    m.skipped = 2;
    q.finish(Ok(m));
    assert_eq!(q.0[0].status, Status::Skipped);
    assert!(q.add(url, &settings, false).is_ok());
}

#[test]
fn auto_detect_each_job() {
    let mut q = Queue::default();
    let s = Settings::default();
    q.add(
        "https://a.bandcamp.com/music https://b.bandcamp.com/track/x",
        &s,
        false,
    )
    .unwrap();
    assert!(q.0[0].discography);
    assert!(!q.0[1].discography);
    let mixed = "https://c.bandcamp.com/album/test https://open.spotify.com/album/id";
    assert!(q.add(mixed, &s, false).is_err());
    assert_eq!(q.0.len(), 2);
}
