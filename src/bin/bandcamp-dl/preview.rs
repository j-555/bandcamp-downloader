use crate::{config::Config, discovery, http::Client, Res};
use std::io::{self, Write};

fn label(raw: &str) -> String {
    raw.chars()
        .take(256)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

pub fn show(c: &Config, urls: Vec<String>) -> Res<()> {
    if urls.len() != 1 || c.yes("discography") {
        return Err("preview needs one release url".into());
    }
    let h = Client::new(c)?;
    let a = discovery::albums(c, &h, urls)?
        .pop()
        .ok_or("missing release")?;
    let mut header = if c.yes("thumbnail") {
        format!(
            "{}\n{}\n{}\n",
            label(&a.title),
            label(&a.artist),
            label(&a.parent)
        )
    } else {
        format!(
            "{}\n{}\n{}\n",
            label(&a.title),
            label(&a.artist),
            a.tracks.len()
        )
    };
    if !c.yes("thumbnail") {
        for t in a.tracks {
            header.push_str(&label(&t.title));
            header.push('\n');
        }
    }
    let mut out = io::stdout().lock();
    out.write_all(header.as_bytes())
        .map_err(|e| e.to_string())?;
    // a missing thumbnail should not prevent downloading the release
    if let Some(base) = a.art.strip_suffix("_0.jpg") {
        let variant = if c.yes("thumbnail") { 3 } else { 7 };
        if let Ok(r) = h.request(&format!("{base}_{variant}.jpg"), false, 0, 512 << 10) {
            if r.code == 200 {
                out.write_all(&r.body).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}
