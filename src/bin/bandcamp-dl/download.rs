use crate::{
    config::Config,
    discovery::albums,
    filename::*,
    http::Client,
    parser::{Album, Track},
    playlist, retry, Res,
};
use crate::{events, progress};
mod save;

use std::{collections::HashSet, fs, path::Path, time::Instant};

use crate::resume::{retrieve, LIMIT};
// local disk failures are terminal; unexpected EOF is a truncated transfer and resumes
pub fn write_failed(e: &str) -> bool {
    e.starts_with("write ") && !e.ends_with(": unexpected EOF")
}
struct Job<'a> {
    c: &'a Config,
    h: &'a Client,
    a: &'a Album,
    dir: &'a Path,
    art: &'a [u8],
}
impl Job<'_> {
    fn skip(&self, t: &Track, path: &Path) -> bool {
        let c = self.c;
        if let Ok(m) = path.metadata() {
            if t.size > 0
                && (m.len() as usize).abs_diff(t.size) as f64
                    <= t.size as f64 * c.num("allowed-diff")
            {
                progress::update(0, true);
                progress::log(format!(
                    "track already exists within allowed size range, skipping: {}",
                    path.display()
                ));
                return true;
            }
        }
        false
    }
    fn track(&self, t: &Track) -> Res<Option<usize>> {
        let c = self.c;
        let path = self.dir.join(&t.name);
        let title = &t.title;
        let tries = c.num("max-tries") as i32;
        events::track(self.a, t, self.dir);
        if self.skip(t, &path) {
            events::finish(t.size, true);
            return Ok(None);
        }
        for i in 1..=tries {
            let mut delay = 0.;
            events::attempt();
            match retrieve(self.h, t, &path, &mut delay) {
                Ok(n) => {
                    events::stop_reading();
                    self.save(t, &path)?;
                    events::finish(n, false);
                    let msg =
                        format!("downloaded track {title:?} from album {:?}", self.a.title);
                    progress::update(0, true);
                    progress::color(c, msg, if i > 1 { 32 } else { 0 });
                    return Ok(Some(n));
                }
                Err(e) => {
                    events::stop_reading();
                    let msg =
                        format!("unable to download track {title:?} (try {i} of {tries}): {e}");
                    progress::color(c, msg, 31);
                    if i == tries
                        || write_failed(&e)
                        || e.starts_with("http 4") && !e.starts_with("http 429")
                    {
                        events::reason(&e);
                        return Err(String::new());
                    }
                    retry::sleep(c, i, delay)
                }
            }
        }
        Err("no attempts".into())
    }
}
#[derive(Default)]
struct Stats {
    done: usize,
    total: usize,
    bytes: usize,
    expected: u64,
}
fn cover(c: &Config, h: &Client, a: &Album, dir: &Path, s: &mut Stats) -> Res<Vec<u8>> {
    let mut art = vec![];
    let title = &a.title;
    if !a.art.is_empty() {
        match retry::fetch(c, h, &a.art, None) {
            Ok(r) => {
                art = r.body;
                s.done += 1;
                s.bytes += art.len();
                progress::update(0, true);
                progress::log(format!("downloaded artwork for album {title:?}"));
                if c.yes("cover-in-folder") {
                    let name = expand(c.get("cover-name"), a, None)? + ".jpg";
                    atomic(&dir.join(file(dir, &name)?), &art)?
                }
            }
            Err(e) => eprintln!("could not download artwork for {title:?}: {e}"),
        }
    }
    Ok(art)
}
fn album(c: &Config, h: &Client, a: &Album, s: &mut Stats) -> Res<()> {
    let dir = folder(c, a)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    sweep_temps(&dir);
    let art = cover(c, h, a, &dir, s)?;
    let results = crate::workers::map(&a.tracks, c.num("tracks") as usize, |t| {
        Job {
            c,
            h,
            a,
            dir: &dir,
            art: &art,
        }
        .track(t)
    })?;
    let (mut n, mut skip, mut fail) = (0, 0, 0);
    for result in results {
        match result {
            Ok(Some(b)) => {
                n += 1;
                s.bytes += b
            }
            Ok(None) => skip += 1,
            Err(e) => {
                fail += 1;
                if !e.is_empty() {
                    events::reason(&e);
                    eprintln!("{e}")
                }
            }
        }
    }
    s.done += n + skip;
    summary(c, a, &dir, n, skip, fail)
}
fn summary(c: &Config, a: &Album, dir: &Path, n: usize, skip: usize, fail: usize) -> Res<()> {
    let title = &a.title;
    let total = a.tracks.len();
    if c.yes("create") {
        let f = c.get("playlist");
        let name = expand(c.get("playlist-name"), a, None)? + "." + f;
        let data = playlist::make(a, f, c.yes("m3u-extended"))?;
        atomic(&dir.join(file(dir, &name)?), data.as_bytes())?;
        eprintln!("saved playlist for album {title:?}");
    }
    if fail > 0 {
        let counts = format!("{n} downloaded, {skip} skipped, {fail} failed");
        return Err(format!("finished album with {counts} of {total} tracks"));
    }
    if n == total {
        eprintln!("successfully downloaded album {title:?}")
    } else {
        eprintln!("finished album {title:?}: {n}/{total} tracks downloaded ({skip} skipped)")
    }
    Ok(())
}
pub fn run(c: &Config, urls: Vec<String>) -> Res<()> {
    if urls.len() > 512 {
        return Err("too many urls".into());
    }
    let h = Client::new(c)?;
    let mut list = albums(c, &h, urls)?;
    let mut s = Stats::default();
    prepare(c, &h, &mut list, &mut s)?;
    if c.yes("events") {
        events::begin(&list)
    }
    let start = Instant::now();
    let monitor = progress::begin(c, &list, s.expected);
    let mut errors = vec![];
    let results = crate::workers::map(&list, c.num("albums") as usize, |a| {
        let mut part = Stats::default();
        let result = album(c, &h, a, &mut part);
        (part, result)
    })?;
    for (a, (part, result)) in list.iter().zip(results) {
        s.bytes += part.bytes;
        s.done += part.done;
        if let Err(e) = result {
            let msg = format!("album {:?}: {e}", a.title);
            eprintln!("{msg}");
            errors.push(msg);
        }
    }
    drop(monitor);
    let secs = start.elapsed().as_secs_f64().round();
    let mb = s.bytes as f64 / 1048576.;
    eprintln!(
        "done: {}/{} files, {mb:.2} mb received in {secs}s",
        s.done, s.total
    );
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

fn prepare(c: &Config, h: &Client, list: &mut [Album], s: &mut Stats) -> Res<()> {
    let mut seen = HashSet::new();
    for a in list {
        let dir = folder(c, a)?;
        if !c.yes("cover-in-folder") && !c.yes("cover-in-tags") {
            a.art.clear()
        }
        if !a.art.is_empty() {
            let art = retry::size(c, h, &a.art, &format!("cover art for {}", a.title));
            s.expected += art.min(10 << 20) as u64;
            s.total += 1;
        }
        let mut reserve = |name: &str| -> Res<()> {
            let path = dir.join(name).to_string_lossy().to_lowercase();
            if !seen.insert(path) {
                return Err("duplicate output path".into());
            }
            Ok(())
        };
        if !a.art.is_empty() && c.yes("cover-in-folder") {
            reserve(&file(
                &dir,
                &(expand(c.get("cover-name"), a, None)? + ".jpg"),
            )?)?
        }
        if c.yes("create") {
            let raw = expand(c.get("playlist-name"), a, None)? + "." + c.get("playlist");
            reserve(&file(&dir, &raw)?)?
        }
        for i in 0..a.tracks.len() {
            let t = &a.tracks[i];
            let name = file(&dir, &expand(c.get("filename"), a, Some(t))?)?;
            reserve(&name)?;
            reserve(&format!("{name}.part"))?;
            let size = retry::size(c, h, &t.url, &t.title);
            a.tracks[i].name = name;
            a.tracks[i].size = size;
            s.expected += size.min(LIMIT) as u64;
            s.total += 1;
        }
    }
    Ok(())
}
