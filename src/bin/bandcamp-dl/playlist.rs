use crate::{parser::Album, Res};
fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('\n', "&#10;")
        .replace('\r', "&#13;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
fn line(s: &str) -> String {
    s.replace(['\r', '\n'], " ").trim().into()
}
pub fn make(a: &Album, f: &str, ext: bool) -> Res<String> {
    let mut out = header(a, f, ext)?;
    for (i, t) in a.tracks.iter().enumerate() {
        let n = i + 1;
        let name = &t.name;
        let d = t.seconds;
        match f {
            "m3u" => {
                if ext {
                    out += &format!("#EXTINF:{d},{} - {}\n", line(&a.artist), line(&t.title))
                }
                out += &format!("{name}\n")
            }
            "pls" => {
                out += &format!(
                    "File{n}={name}\nTitle{n}={}\nLength{n}={d}\n",
                    line(&t.title)
                )
            }
            _ => {
                out += &format!("<media src=\"{}\"", xml(name));
                if f == "zpl" {
                    out += &format!(
                        " album=\"{}\" artist=\"{}\" title=\"{}\"",
                        xml(&a.title),
                        xml(&a.artist),
                        xml(&t.title)
                    )
                }
                out += "/>\n"
            }
        }
        if out.len() > 16 << 20 {
            return Err("playlist too large".into());
        }
    }
    match f {
        "pls" => out += &format!("NumberOfEntries={}\nVersion=2\n", a.tracks.len()),
        "wpl" => out += "</seq>\n</body>\n</smil>\n",
        "zpl" => out += "</seq>\n</body>\n</playlist>\n",
        _ => (),
    }
    Ok(out)
}

fn header(a: &Album, f: &str, ext: bool) -> Res<String> {
    let mut out = match f {
        "m3u" if ext => "#EXTM3U\n",
        "m3u" => "",
        "pls" => "[playlist]\n",
        "wpl" => "<?wpl version=\"1.0\"?>\n<smil>\n",
        "zpl" => "<?xml version=\"1.0\"?>\n<playlist>\n",
        _ => return Err("unsupported playlist".into()),
    }
    .to_string();
    if matches!(f, "wpl" | "zpl") {
        out += &format!(
            "<head>\n<title>{}</title>\n</head>\n<body>\n<seq>\n",
            xml(&a.title)
        );
    }
    Ok(out)
}
