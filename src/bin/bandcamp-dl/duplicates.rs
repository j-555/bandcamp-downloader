use crate::{tags, Res};
use std::{
    collections::{hash_map::DefaultHasher, BTreeMap},
    fs,
    hash::{Hash, Hasher},
    io::Read,
    path::{Path, PathBuf},
};

pub fn root(template: &str) -> &str {
    let s = template
        .split('{')
        .next()
        .unwrap_or_default()
        .trim()
        .trim_end_matches(['/', '\\']);
    if s.is_empty() {
        "."
    } else {
        s
    }
}
pub fn key(path: &Path) -> Res<u64> {
    let mut data = vec![];
    fs::File::open(path)
        .and_then(|f| f.take((128 << 20) + 1).read_to_end(&mut data))
        .map_err(|e| e.to_string())?;
    let audio = tags::split(&data).1;
    if audio.is_empty() || data.len() > 128 << 20 {
        return Err("invalid audio size".into());
    }
    let mut h = DefaultHasher::new();
    audio.hash(&mut h);
    Ok(h.finish())
}
fn files(dir: &str) -> Res<BTreeMap<u64, Vec<PathBuf>>> {
    use std::os::windows::fs::MetadataExt;
    let mut pending = vec![PathBuf::from(dir)];
    let mut groups = BTreeMap::new();
    let mut count = 0;
    while let Some(p) = pending.pop() {
        let Ok(entries) = fs::read_dir(p) else {
            continue;
        };
        for item in entries.flatten() {
            count += 1;
            if count > 100000 {
                return Err("scan limit exceeded".into());
            }
            let Ok(m) = item.metadata() else { continue };
            if m.file_attributes() & 0x400 != 0 {
                continue;
            }
            let path = item.path();
            if m.is_dir() {
                pending.push(path)
            } else if path
                .extension()
                .is_some_and(|v| v.eq_ignore_ascii_case("mp3"))
            {
                groups.entry(m.len()).or_insert_with(Vec::new).push(path)
            }
        }
    }
    Ok(groups)
}
pub fn scan(template: &str) -> Res<()> {
    let dir = root(template);
    let mut groups = vec![];
    for (size, paths) in files(dir)? {
        if paths.len() < 2 {
            continue;
        }
        let mut index = BTreeMap::new();
        for path in paths {
            if let Ok(k) = key(&path) {
                index.entry(k).or_insert_with(Vec::new).push(path)
            }
        }
        for mut group in index.into_values().filter(|v| v.len() > 1) {
            group.sort();
            groups.push((size, group))
        }
    }
    groups.sort_by_key(|(n, v)| std::cmp::Reverse(n * v.len() as u64));
    let mut extra = 0;
    let mut wasted = 0;
    for (n, v) in groups {
        extra += v.len() - 1;
        wasted += n * (v.len() - 1) as u64;
        println!("\n{} files, {:.1} mb each:", v.len(), n as f64 / 1048576.);
        for p in v {
            println!("  {}", p.display())
        }
    }
    if extra == 0 {
        println!("no duplicates found in {dir}")
    } else {
        let mb = wasted as f64 / 1048576.;
        println!("\n{extra} duplicate files wasting {mb:.1} mb in {dir}")
    }
    Ok(())
}
