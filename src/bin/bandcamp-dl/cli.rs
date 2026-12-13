use crate::{
    config::{normalize, Config, FIELDS},
    Error, Res,
};
use std::{env, path::PathBuf};

pub fn help() {
    let name = env::args().next().unwrap_or_default();
    let out = format!("{:?}", Config::default().get("out"));
    eprintln!(
        "Usage of {name}:\n{}",
        HELP.replace('\t', "    \t").replace("%OUT%", &out)
    )
}
fn value(k: &str, t: &str, v: &str) -> Result<String, Error> {
    let bad = || {
        Error::Usage(if t == "boolean" {
            format!("invalid boolean value {v:?} for -{k}: parse error")
        } else {
            format!("invalid value {v:?} for flag -{k}: parse error")
        })
    };
    match t {
        "boolean" => match v {
            "true" | "True" | "TRUE" | "1" | "t" | "T" => Ok("true".into()),
            "false" | "False" | "FALSE" | "0" | "f" | "F" => Ok("false".into()),
            _ => Err(bad()),
        },
        "number" if matches!(k, "albums" | "tracks" | "max-tries") => {
            v.parse::<i64>().map(|x| x.to_string()).map_err(|_| bad())
        }
        "number" => v.parse::<f64>().map(|x| x.to_string()).map_err(|_| bad()),
        _ => Ok(v.into()),
    }
}
fn flags(args: Vec<String>, urls: &mut Vec<String>) -> Result<Config, Error> {
    let mut c = Config(Default::default());
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        if a == "--" {
            break;
        }
        if !a.starts_with('-') || a == "-" {
            urls.push(a);
            break;
        }
        let s = a.strip_prefix("--").unwrap_or(&a[1..]);
        let (k, v) = s.split_once('=').map_or((s, None), |(k, v)| (k, Some(v)));
        let kind = match k {
            "h" | "help" => return Err(Error::Usage(String::new())),
            "config" | "url" | "urls-file" => "string",
            "save-config" | "preview" | "events" | "thumbnail" => "boolean",
            _ => FIELDS
                .iter()
                .find(|f| f.0 == k && k != "create")
                .map(|f| f.2)
                .ok_or_else(|| Error::Usage(format!("flag provided but not defined: -{k}")))?,
        };
        let raw = match v {
            Some(v) => v.into(),
            None if kind == "boolean" => "true".into(),
            None => it
                .next()
                .ok_or_else(|| Error::Usage(format!("flag needs an argument: -{k}")))?,
        };
        if k == "url" {
            urls.push(raw)
        } else {
            c.set(k, &value(k, kind, &raw)?)
        }
    }
    urls.extend(it);
    Ok(c)
}
fn settings(opts: Config) -> Res<Config> {
    let mut c = Config::default();
    let file = opts.get("config").trim();
    let path = if file.is_empty() {
        env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("bandcamp-dl.json")
    } else {
        PathBuf::from(file)
    };
    if path.exists() {
        c.load(&path)?
    } else if !file.is_empty() && !opts.yes("save-config") {
        return Err(format!("config file not found: {file}"));
    }
    for (k, mut v) in opts.0 {
        if k == "out" {
            v = normalize(&v)
        }
        if k == "playlist" {
            v.make_ascii_lowercase();
            c.set("create", if v.is_empty() { "false" } else { "true" })
        }
        if k.starts_with("tag-") {
            v.make_ascii_lowercase();
            if !matches!(
                v.as_str(),
                "modify" | "empty" | "keep" | "do-not-modify" | "donotmodify"
            ) {
                return Err(format!("invalid tag action {v:?} (modify|empty|keep)"));
            }
            if matches!(v.as_str(), "do-not-modify" | "donotmodify") {
                v = "keep".into()
            }
        }
        c.set(&k, &v)
    }
    c.validate()
        .map_err(|e| format!("invalid configuration: {e}"))?;
    if c.yes("save-config") {
        c.save(&path)?;
        println!("saved config to {}", path.display())
    }
    Ok(c)
}
pub fn run() -> Result<(), Error> {
    let args = env::args_os()
        .skip(1)
        .map(|v| v.into_string().map_err(|_| String::from("invalid unicode")))
        .collect::<Res<Vec<_>>>()?;
    let mut urls = vec![];
    let flags = flags(args, &mut urls)?;
    let events = flags.yes("events");
    let mut c = settings(flags).inspect_err(|e| {
        if events {
            crate::events::failure(e)
        }
    })?;
    if c.yes("events") {
        c.set("albums", "1");
        c.set("tracks", "1");
        c.set("no-progress", "true");
    }
    if c.yes("preview") || c.yes("thumbnail") {
        return Ok(crate::preview::show(&c, urls)?);
    }
    if !c.get("urls-file").is_empty() {
        let file = crate::read(c.get("urls-file").as_ref(), 1 << 20)?;
        urls.extend(
            file.lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from),
        );
    }
    if urls.is_empty() {
        if c.yes("save-config") {
            return Ok(());
        }
        return Ok(crate::interactive::prompt(c)?);
    }
    let result = crate::download::run(&c, urls);
    if c.yes("events") {
        if let Err(e) = &result {
            crate::events::failure(e)
        }
    }
    Ok(result?)
}
const HELP: &str = r#"  -albums int
	max concurrent album downloads (default 1)
  -allowed-diff float
	skip download if existing file is within this size fraction (default 0.05)
  -config string
	config file path (default bandcamp-dl.json next to the exe)
  -cooldown float
	base retry cooldown in seconds (default 0.2)
  -cover-in-folder
	save cover art image in album folder (default true)
  -cover-in-tags
	embed cover art in mp3 tags (default true)
  -cover-name string
	cover art filename template (no ext) (default "{album}")
  -discography
	download whole artist discography via /music page
  -exponent float
	retry cooldown exponent (default 4)
  -filename string
	track filename template (default "{tracknum} {artist} - {title}.mp3")
  -m3u-extended
	write extended m3u (#extm3u/#extinf) (default true)
  -max-tries int
	max download attempts per file (default 7)
  -modify-tags
	write id3 tags into mp3s (default true)
  -no-color
	disable colored output
  -no-progress
	disable live progress line
  -no-size
	skip head size prefetch (disables progress totals + skip-if-exists)
  -out string
	output folder template ({artist}/{album} added if missing) (default %OUT%)
  -playlist string
	create playlist: m3u, pls, wpl, zpl (empty = none)
  -playlist-name string
	playlist filename template (no ext) (default "{album}")
  -proxy string
	proxy: system|none|host:port (default "system")
  -preview
    print release metadata and thumbnail without downloading tracks
  -save-config
	save current settings to the config file
  -tag-album string
	album tag: modify|empty|keep (default "modify")
  -tag-albumartist string
	album artist tag: modify|empty|keep (default "modify")
  -tag-artist string
	artist tag: modify|empty|keep (default "modify")
  -tag-comments string
	comments tag: empty|keep (default "empty")
  -tag-lyrics string
	lyrics tag: modify|empty|keep (default "modify")
  -tag-title string
	title tag: modify|empty|keep (default "modify")
  -tag-tracknum string
	track number tag: modify|empty|keep (default "modify")
  -tag-year string
	year tag: modify|empty|keep (default "modify")
  -tracks int
	max concurrent track downloads (default 10)
  -url value
	bandcamp url (repeatable)
  -urls-file string
	file with one url per line
  -verbose
	verbose logging"#;
