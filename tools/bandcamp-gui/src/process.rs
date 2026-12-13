use crate::{
    error::{Error, Result},
    meter::Meter,
    settings::LISTS,
    state::Job,
};
use std::{
    io::{BufReader, Read},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub fn command() -> Result<Command> {
    let path = std::env::current_exe()?.with_file_name("bandcamp-dl.exe");
    let mut cmd = Command::new(path);
    cmd.creation_flags(0x08000000).stdin(Stdio::null());
    Ok(cmd)
}
fn arguments(j: &Job) -> Vec<String> {
    let s = &j.options;
    vec![
        "--no-color".into(),
        "--events".into(),
        format!("--out={}", s.folder.display()),
        format!("--filename={}", s.template),
        format!("--cover-in-folder={}", s.cover),
        format!("--cover-in-tags={}", s.cover),
        format!("--playlist={}", LISTS[s.playlist]),
        format!("--discography={}", j.discography),
        j.url.clone(),
    ]
}

#[derive(Default)]
pub struct Control {
    cancelled: AtomicBool,
    child: Mutex<Option<Child>>,
}
impl Control {
    pub fn cancel(&self) -> Result<()> {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(c) = self
            .child
            .lock()
            .map_err(|_| Error::Invalid("lost child"))?
            .as_mut()
        {
            c.kill()?;
        }
        Ok(())
    }
    pub fn run(&self, j: Job, send: impl Fn(Meter)) -> Result<Meter> {
        let pipe = {
            let mut slot = self
                .child
                .lock()
                .map_err(|_| Error::Invalid("lost child"))?;
            if self.cancelled.load(Ordering::SeqCst) {
                return Err(Error::Cancelled);
            }
            let mut child = command()?
                .args(arguments(&j))
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?;
            let pipe = child
                .stdout
                .take()
                .ok_or(Error::Invalid("missing progress pipe"))?;
            *slot = Some(child);
            pipe
        };
        let output = monitor(pipe, send);
        let mut child = self
            .child
            .lock()
            .map_err(|_| Error::Invalid("lost child"))?
            .take()
            .ok_or(Error::Invalid("lost child"))?;
        if output.is_err() {
            let _ = child.kill();
        }
        let status = child.wait()?;
        if self.cancelled.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let (last, meter) = output?;
        if !status.success() {
            return Err(Error::Child(if last.is_empty() {
                status.to_string()
            } else {
                last
            }));
        }
        if meter.seq == 0 || !matches!(meter.phase.as_str(), "skip" | "saved") {
            return Err(Error::Invalid(
                "missing final progress · check bandcamp-dl.exe version",
            ));
        }
        Ok(meter)
    }
}

pub type Active = Arc<Control>;

fn monitor(pipe: impl Read, send: impl Fn(Meter)) -> Result<(String, Meter)> {
    let mut last = String::new();
    let mut buf = Vec::with_capacity(1024);
    let mut sent = None;
    let mut meter = Meter::default();
    for b in BufReader::new(pipe).bytes() {
        let b = b?;
        if b != b'\n' {
            if buf.len() <= 16384 {
                buf.push(b)
            }
            continue;
        }
        if buf.len() <= 16384 {
            let line = String::from_utf8_lossy(&buf);
            if let Some(reason) = line.strip_prefix("error\t") {
                if last.is_empty() {
                    last = reason.trim().to_owned()
                }
            } else if let Some(next) = Meter::parse(line.trim_end_matches('\r'))
                && meter.accept(next)
                && sent.is_none_or(|t: Instant| t.elapsed() >= Duration::from_millis(100))
            {
                send(meter.clone());
                sent = Some(Instant::now());
            }
        }
        buf.clear();
    }
    Ok((last, meter))
}

#[test]
fn parse_output() {
    let bytes = b"bad\nerror\tno song\nerror\tsummary\n";
    let (reason, m) = monitor(&bytes[..], |_| panic!()).unwrap();
    assert_eq!(reason, "no song");
    assert_eq!(m.seq, 0);
}
#[test]
fn flags_first() {
    let j = Job {
        url: "https://example.bandcamp.com/album/a".into(),
        options: Default::default(),
        discography: true,
        status: crate::state::Status::Waiting,
        meter: Default::default(),
    };
    let args = arguments(&j);
    assert_eq!(args.last(), Some(&j.url));
    assert!(args.contains(&"--discography=true".into()));
    assert!(args.contains(&format!("--filename={}", j.options.template)));
}
