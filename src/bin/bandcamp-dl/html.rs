use crate::Res;
use std::collections::HashSet;

pub fn decode(s: &str) -> String {
    let mut parts = s.split('&');
    let mut out = String::from(parts.next().unwrap_or_default());
    for p in parts {
        let entity = p.split_once(';').and_then(|(k, v)| {
            let c = match k {
                "quot" => '"',
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "apos" => '\'',
                "nbsp" => '\u{a0}',
                _ => {
                    let n = k.strip_prefix('#')?;
                    let code = if let Some(h) = n.strip_prefix(['x', 'X']) {
                        u32::from_str_radix(h, 16).ok()?
                    } else {
                        n.parse().ok()?
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, v))
        });
        if let Some((c, v)) = entity {
            out.push(c);
            out.push_str(v);
        } else {
            out.push('&');
            out.push_str(p);
        }
    }
    out
}
pub fn blob(page: &str) -> Res<String> {
    let missing = "could not retrieve album data in html code";
    let (_, tail) = page.split_once("data-tralbum=\"{").ok_or(missing)?;
    let (body, _) = tail.split_once("}\"").ok_or(missing)?;
    Ok(repair(&decode(&format!("{{{body}}}"))))
}
pub fn repair(mut s: &str) -> String {
    let mut out = String::new();
    while let Some((a, b)) = s.split_once("url: \"") {
        out.push_str(a);
        out.push_str("url: \"");
        s = b;
        let Some((left, right)) = s.split_once("\" + \"") else {
            break;
        };
        if left.contains('\n') || !right.contains("\",") {
            break;
        }
        out.push_str(left);
        out.push('"');
        s = right;
    }
    out + s
}
pub fn lyrics(page: &str, n: i32) -> String {
    let key = format!("id=\"lyrics_row_{n}\"");
    let Some(i) = page.find(&key) else {
        return String::new();
    };
    let end = page.floor_char_boundary((i + 20000).min(page.len()));
    let Some((_, inner)) = page[i..end].split_once('>') else {
        return String::new();
    };
    let mut text = String::new();
    let mut tag = false;
    for c in inner.split("</div>").next().unwrap_or_default().chars() {
        if c == '<' {
            tag = true
        }
        if !tag {
            text.push(c)
        }
        if c == '>' {
            tag = false
        }
    }
    decode(&text).trim().into()
}
pub fn links(page: &str) -> Res<Vec<String>> {
    let single = page.contains("div id=\"discography\"");
    let mut seen = HashSet::new();
    let mut urls = vec![];
    for line in page.lines() {
        let line = if single {
            line.to_owned()
        } else {
            line.replace("&quot;", "\"")
        };
        let mut start = 0;
        for (i, _) in line.match_indices('/') {
            if i < start {
                continue;
            }
            let s = &line[i..];
            if single && !line[..i].ends_with("href=\"") {
                continue;
            }
            if !(s.starts_with("/album/") || !single && s.starts_with("/track/")) {
                continue;
            }
            let Some((url, _)) = s.split_once('"') else {
                break;
            };
            start = i + url.len() + 1;
            let u = if single { url.into() } else { decode(url) };
            if seen.insert(u.clone()) {
                urls.push(u)
            }
            if urls.len() > 512 {
                return Err("too many links".into());
            }
        }
    }
    if single && urls.len() != 1 {
        return Err(format!(
            "expected exactly one album url, found {}",
            urls.len()
        ));
    }
    if urls.is_empty() {
        return Err("no album found on music page".into());
    }
    Ok(urls)
}
