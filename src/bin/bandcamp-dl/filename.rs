use crate::{
    config::Config,
    parser::{Album, Track},
    Res,
};
use std::{
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
};

pub fn safe(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c == ' ' && out.ends_with(' ') {
            continue;
        }
        out.push(if c < ' ' || "<>:\"/\\|?*".contains(c) {
            '_'
        } else {
            c
        })
    }
    let s = out.trim().trim_end_matches([' ', '.']);
    if s.is_empty() {
        return "untitled".into();
    }
    let base = s
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_lowercase();
    let device = base
        .strip_prefix("com")
        .or_else(|| base.strip_prefix("lpt"))
        .is_some_and(|n| n.chars().count() == 1 && "123456789¹²³".contains(n));
    if device
        || matches!(
            base.as_str(),
            "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
        )
    {
        return format!("_{s}");
    }
    s.into()
}
pub fn expand(s: &str, a: &Album, t: Option<&Track>) -> Res<String> {
    let (y, m, d) = a.date;
    let mut out = String::new();
    for (i, p) in s.split('{').enumerate() {
        if i == 0 {
            out.push_str(p);
            continue;
        }
        let (k, end) = p.split_once('}').unwrap_or(("", p));
        let v = match (k, t) {
            ("year", _) => y.to_string(),
            ("month", _) => format!("{m:02}"),
            ("day", _) => format!("{d:02}"),
            ("artist", _) => a.artist.clone(),
            ("album", _) => a.title.clone(),
            ("title", Some(t)) => t.title.clone(),
            ("tracknum", Some(t)) => format!("{:02}", t.n),
            _ => {
                out.push('{');
                out.push_str(p);
                continue;
            }
        };
        if out.len() + v.len() > 65536 {
            return Err("expanded path too long".into());
        }
        out.push_str(&v);
        out.push_str(end);
    }
    Ok(out)
}
pub fn folder(c: &Config, a: &Album) -> Res<PathBuf> {
    let mut dir = PathBuf::new();
    for part in Path::new(c.get("out")).components() {
        match part {
            Component::Normal(s) => {
                let raw = s.to_str().ok_or("bad path")?;
                let mut name = expand(raw, a, None)?;
                if raw.contains('{') {
                    let budget = 248usize.saturating_sub(dir.as_os_str().len() + 1);
                    if budget == 0 {
                        return Err("album path too long".into());
                    }
                    name.truncate(name.floor_char_boundary(budget));
                    name = safe(&name)
                }
                dir.push(name);
            }
            Component::ParentDir => return Err("parent path rejected".into()),
            _ => dir.push(part),
        }
        if let Ok(m) = fs::symlink_metadata(&dir) {
            use std::os::windows::fs::MetadataExt;
            if m.file_attributes() & 0x400 != 0 {
                return Err("reparse point rejected".into());
            }
        }
    }
    Ok(dir)
}
pub fn file(dir: &Path, s: &str) -> Res<String> {
    let name = safe(s);
    let ext = name.rfind('.').map_or("", |i| &name[i..]);
    let budget = 258usize.saturating_sub(dir.as_os_str().len() + ext.len());
    if budget == 0 {
        return Err("path too long".into());
    }
    let stem = &name[..name.len() - ext.len()];
    Ok(safe(&format!(
        "{}{ext}",
        &stem[..stem.floor_char_boundary(budget)]
    )))
}
pub fn temp_file(dir: &Path) -> PathBuf {
    dir.join(format!(
        ".dl-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ))
}
// clear temp files orphaned by a killed run; this process's own temps stay
pub fn sweep_temps(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let name = file_name.to_string_lossy();
            if let Some(rest) = name.strip_prefix(".dl-") {
                if rest.split('-').next() != Some(&std::process::id().to_string()) {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }
}
pub fn atomic(path: &Path, data: &[u8]) -> Res<()> {
    let dir = path.parent().ok_or("missing parent")?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = temp_file(dir);
    let mut f = fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
    let result = f.write_all(data).and_then(|_| f.sync_all());
    drop(f);
    result.and_then(|_| fs::rename(&tmp, path)).map_err(|e| {
        let _ = fs::remove_file(tmp);
        format!("write {}: {e}", path.display())
    })
}
