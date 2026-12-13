use crate::{
    http::{Client, Streamed},
    parser::Track,
    retry, Res,
};
use std::{
    fs,
    io::{Seek, SeekFrom, Write},
    path::Path,
};
pub const LIMIT: usize = 128 << 20;
// streams the track body into the .part file (raw audio only) and returns its size
pub fn retrieve(h: &Client, t: &Track, path: &Path, delay: &mut f64) -> Res<usize> {
    let part = path.with_file_name(format!("{}.part", t.name));
    let mut offset = partial_size(&part)?;
    if offset > LIMIT || path.exists() || t.size != 0 && offset >= t.size {
        offset = 0;
    }
    let write_err = |e: std::io::Error| format!("write {}: {e}", path.display());
    let mut file = open_part(&part, offset, path)?;
    let mut first = true;
    let r = h
        .download(&t.url, offset, LIMIT, &mut |code, chunk| {
            if first {
                first = false;
                if code == 200 && offset > 0 {
                    // server ignored the range request; restart from the beginning
                    file.set_len(0).map_err(write_err)?;
                    file.seek(SeekFrom::Start(0)).map_err(write_err)?;
                }
            }
            file.write_all(chunk).map_err(write_err)
        })
        .map_err(|e| {
            if e == "unexpected EOF" {
                format!("write {}: {e}", path.display())
            } else {
                e
            }
        })?;
    *delay = r.delay;
    if r.written == 0 && matches!(r.code, 200 | 206) {
        return Err("empty response".into());
    }
    match r.code {
        200 => Ok(r.written),
        206 => resumed_size(&r, offset, t, &part, file),
        code => {
            if matches!(code, 404 | 416) {
                drop(file);
                let _ = fs::remove_file(&part);
            }
            Err(retry::status(code, &t.url))
        }
    }
}

fn open_part(part: &Path, offset: usize, path: &Path) -> Res<fs::File> {
    let write_err = |e: std::io::Error| format!("write {}: {e}", path.display());
    if offset > 0 {
        fs::OpenOptions::new()
            .write(true)
            .open(part)
            .and_then(|mut f| {
                f.seek(SeekFrom::Start(offset as u64))?;
                Ok(f)
            })
            .map_err(write_err)
    } else {
        fs::File::create(part).map_err(write_err)
    }
}

fn resumed_size(
    r: &Streamed,
    offset: usize,
    t: &Track,
    part: &Path,
    file: fs::File,
) -> Res<usize> {
    let n = offset + r.written;
    if n > LIMIT
        || r.range != format!("bytes {offset}-{}/{n}", n - 1)
        || t.size != 0 && n != t.size
    {
        drop(file);
        let _ = fs::remove_file(part);
        return Err(format!("range mismatch for {}", t.url));
    }
    Ok(n)
}

fn partial_size(p: &Path) -> Res<usize> {
    use std::os::windows::fs::MetadataExt;
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_file() && m.file_attributes() & 0x400 == 0 => Ok(m.len() as usize),
        Ok(_) => Err("invalid partial file".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(e) => Err(e.to_string()),
    }
}
