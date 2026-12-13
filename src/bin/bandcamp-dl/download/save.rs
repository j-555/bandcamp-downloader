use super::Job;
use crate::filename::temp_file;
use crate::parser::Track;
use crate::{tags, Res};
use std::{
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

impl Job<'_> {
    pub fn save(&self, t: &Track, path: &Path) -> Res<()> {
        let c = self.c;
        let part = self.dir.join(format!("{}.part", t.name));
        let write_err = |e: std::io::Error| format!("write {}: {e}", path.display());
        if !(c.yes("modify-tags") || c.yes("cover-in-tags") && !self.art.is_empty()) {
            let file = fs::OpenOptions::new()
                .append(true)
                .open(&part)
                .map_err(write_err)?;
            file.sync_all().map_err(write_err)?;
            drop(file);
            return fs::rename(&part, path).map_err(write_err);
        }
        self.save_tagged(t, path, &part)
    }

    fn save_tagged(&self, t: &Track, path: &Path, part: &Path) -> Res<()> {
        let write_err = |e: std::io::Error| format!("write {}: {e}", path.display());
        let mut src = fs::File::open(part).map_err(write_err)?;
        let len = src.metadata().map_err(write_err)?.len();
        let head = read_head(&mut src, len, path)?;
        let header = tags::header(self.c, self.a, t, self.art, &head)?;
        let tmp = temp_file(self.dir);
        let _ = fs::remove_file(&tmp);
        let mut out = fs::File::create_new(&tmp).map_err(write_err)?;
        let streamed = copy_tagged(&mut src, &mut out, &header);
        drop(src);
        drop(out);
        streamed
            .and_then(|()| fs::rename(&tmp, path))
            .map_err(|e| {
                let _ = fs::remove_file(&tmp);
                write_err(e)
            })?;
        let _ = fs::remove_file(part);
        Ok(())
    }
}

fn read_head(src: &mut fs::File, len: u64, path: &Path) -> Res<Vec<u8>> {
    let write_err = |e: std::io::Error| format!("write {}: {e}", path.display());
    let mut first = [0u8; 10];
    if len >= 10 {
        src.read_exact(&mut first).map_err(write_err)?;
    }
    let head_len = tags::audio_offset(&first, len);
    let mut head = vec![];
    if head_len > 0 {
        head.resize(head_len - 10, 0);
        src.read_exact(&mut head).map_err(write_err)?;
    } else {
        src.seek(SeekFrom::Start(0)).map_err(write_err)?;
    }
    Ok(head)
}

fn copy_tagged(src: &mut fs::File, out: &mut fs::File, header: &[u8]) -> std::io::Result<()> {
    out.write_all(header)?;
    let mut buf = [0u8; 32768];
    loop {
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
    }
    out.sync_all()
}
