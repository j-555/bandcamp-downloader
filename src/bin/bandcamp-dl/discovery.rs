use crate::{
    config::Config,
    html,
    http::{self, Client},
    parser::{self, Album},
    retry, Res,
};
use std::collections::HashSet;
fn expand_urls(c: &Config, h: &Client, urls: Vec<String>) -> Res<Vec<String>> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    for raw in urls {
        let u = raw.trim();
        if u.is_empty() || !seen.insert(u.to_string()) {
            continue;
        }
        let root = match http::root(u) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipping invalid url {u:?}: {e}");
                continue;
            }
        };
        if c.yes("discography") {
            eprintln!("retrieving artist discography from {u}");
            let music = format!("{root}/music");
            let Some(page) = page(c, h, &music) else {
                continue;
            };
            match html::links(&page) {
                Ok(links) => {
                    for l in links {
                        let url = format!("{root}{l}");
                        if !out.contains(&url) {
                            out.push(url)
                        }
                    }
                }
                Err(e) => eprintln!("no referred album found on {music}: {e}"),
            }
        } else {
            out.push(u.to_string())
        }
        if out.len() > 512 {
            return Err("too many urls".into());
        }
    }
    if out.is_empty() {
        return Err("no urls to download".into());
    }
    Ok(out)
}
fn page(c: &Config, h: &Client, u: &str) -> Option<String> {
    match retry::fetch(c, h, u, None) {
        Ok(r) => Some(String::from_utf8_lossy(&r.body).into_owned()),
        Err(e) => {
            if c.yes("events") {
                crate::events::failure(&e)
            }
            eprintln!("could not retrieve data for {u}: {e}");
            None
        }
    }
}
pub fn albums(c: &Config, h: &Client, urls: Vec<String>) -> Res<Vec<Album>> {
    let mut out = vec![];
    let mut total = 0;
    for u in expand_urls(c, h, urls)? {
        eprintln!("retrieving album data for {u}");
        let Some(s) = page(c, h, &u) else { continue };
        total += s.len();
        if total > 64 << 20 {
            return Err("metadata limit".into());
        }
        match parser::parse(&s) {
            Ok(a) if a.tracks.is_empty() => {
                eprintln!("no tracks found for {u}, album will not be downloaded")
            }
            Ok(mut a) => {
                a.source = u;
                out.push(a)
            }
            Err(e) => eprintln!("could not retrieve album info for {u}: {e}"),
        }
    }
    if out.is_empty() {
        return Err("no albums with tracks found".into());
    }
    Ok(out)
}
