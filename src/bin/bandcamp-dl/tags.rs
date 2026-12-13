use crate::{
    config::Config,
    parser::{Album, Track},
    Res,
};

pub fn split(raw: &[u8]) -> (&[u8], &[u8]) {
    let off = audio_offset(raw, raw.len() as u64);
    let head = if off == 0 { &[][..] } else { &raw[10..off] };
    (head, &raw[off..])
}
// offset where audio starts in a file of len bytes whose first bytes are in first
pub fn audio_offset(first: &[u8], len: u64) -> usize {
    if len >= 10 && first.len() >= 10 && first.starts_with(b"ID3") {
        let n = first[6..10]
            .iter()
            .fold(0usize, |a, b| (a << 7) | *b as usize);
        if n + 10 <= len as usize {
            return n + 10;
        }
    }
    0
}
fn frames(mut old: &[u8]) -> Vec<(&str, &[u8])> {
    let mut v = vec![];
    while old.len() >= 10 && v.len() < 4096 {
        let Ok(id) = std::str::from_utf8(&old[..4]) else {
            break;
        };
        if !id
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            break;
        }
        let n = old[4..8].iter().fold(0usize, |a, b| (a << 8) | *b as usize);
        if n > old.len() - 10 {
            break;
        }
        v.push((id, &old[10..10 + n]));
        old = &old[10 + n..];
    }
    v
}
fn emit(buf: &mut Vec<u8>, id: &str, data: &[u8]) {
    buf.extend(id.as_bytes());
    buf.extend((data.len() as u32).to_be_bytes());
    buf.extend([0, 0]);
    buf.extend(data)
}
fn text(id: &str, s: &str) -> Vec<u8> {
    let mut v = vec![1];
    if matches!(id, "USLT" | "COMM") {
        v.extend(b"eng\0\0")
    }
    v.extend([255, 254]);
    v.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
    v
}
fn picture(img: &[u8]) -> Vec<u8> {
    let mime = if img.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if img.starts_with(b"GIF") {
        "gif"
    } else {
        "jpeg"
    };
    let mut v = format!("\0image/{mime}\0\x03\0").into_bytes();
    v.extend(img);
    v
}
#[cfg(test)]
pub fn tag(c: &Config, a: &Album, t: &Track, img: &[u8], raw: &[u8]) -> Res<Vec<u8>> {
    let (head, audio) = split(raw);
    let mut out = header(c, a, t, img, head)?;
    out.extend(audio);
    Ok(out)
}
// the ID3 segment tag() would prepend to head's audio, without the audio itself
pub fn header(c: &Config, a: &Album, t: &Track, img: &[u8], head: &[u8]) -> Res<Vec<u8>> {
    let old = frames(head);
    let mut out = b"ID3\x03\0\0\0\0\0\0".to_vec();
    let get = |id: &str| old.iter().find(|p| p.0 == id).map(|p| p.1);
    if c.yes("modify-tags") {
        for (id, key, v) in [
            ("TPE1", "artist", &a.artist),
            ("TPE2", "albumartist", &a.artist),
            ("TALB", "album", &a.title),
            ("TYER", "year", &a.date.0.to_string()),
            ("TRCK", "tracknum", &t.n.to_string()),
            ("TIT2", "title", &t.title),
            ("USLT", "lyrics", &t.lyrics),
            ("COMM", "comments", &String::new()),
        ] {
            match c.get(&format!("tag-{key}")) {
                "empty" => emit(&mut out, id, &text(id, "")),
                "modify" if id != "COMM" => emit(&mut out, id, &text(id, v)),
                _ => {
                    if let Some(b) = get(id) {
                        emit(&mut out, id, b)
                    }
                }
            }
        }
    } else {
        for &(id, b) in &old {
            if id != "APIC" {
                emit(&mut out, id, b)
            }
        }
    }
    if c.yes("cover-in-tags") && !img.is_empty() {
        emit(&mut out, "APIC", &picture(img))
    } else if let Some(b) = get("APIC") {
        emit(&mut out, "APIC", b)
    }
    let size = out.len() - 10;
    if size >= 1 << 28 {
        return Err("tag too large".into());
    }
    for i in 0..4 {
        out[9 - i] = ((size >> (i * 7)) & 127) as u8
    }
    Ok(out)
}
