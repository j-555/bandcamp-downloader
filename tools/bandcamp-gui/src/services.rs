use crate::error::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Track,
    Album,
    Artist,
    Mixed,
}
impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Track => "track",
            Self::Album => "album",
            Self::Artist => "discography",
            Self::Mixed => "mixed links",
        }
    }
}

const INVALID: Error = Error::Invalid("use a bandcamp track, album or artist link");
const SOON: Error = Error::Invalid("spotify · coming soon");
fn spotify(host: &str) -> bool {
    [
        "spotify.com",
        "spotify.link",
        "spotify.app.link",
        "spoti.fi",
    ]
    .iter()
    .any(|domain| {
        host == *domain || host.strip_suffix(domain).is_some_and(|s| s.ends_with('.'))
    })
}

fn classify(url: &str) -> Result<Kind> {
    if url.len() > 4096 || url.contains(['\\', '\0']) {
        return Err(INVALID);
    }
    let address = url.split(['?', '#']).next().ok_or(INVALID)?;
    let rest = address
        .strip_prefix("https://")
        .or_else(|| address.strip_prefix("http://"));
    let host_path = rest.map_or(address, |s| s);
    let (host, path) = host_path.split_once('/').unwrap_or((host_path, ""));
    let lower = host.to_ascii_lowercase();
    if spotify(&lower) || lower.starts_with("spotify:") {
        return Err(SOON);
    }
    let artist = lower.strip_suffix(".bandcamp.com").ok_or(INVALID)?;
    if rest.is_none()
        || artist.is_empty()
        || artist == "www"
        || !artist
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(INVALID);
    }
    let path = path.trim_end_matches('/');
    if matches!(path, "" | "music") {
        return Ok(Kind::Artist);
    }
    let (kind, slug) = path.split_once('/').ok_or(INVALID)?;
    if slug.is_empty() || slug.contains('/') {
        return Err(INVALID);
    }
    match kind {
        "track" => Ok(Kind::Track),
        "album" => Ok(Kind::Album),
        _ => Err(INVALID),
    }
}

pub fn normalize(text: &str) -> String {
    text.split_whitespace()
        .map(|token| {
            let (scheme, rest) = token.split_once("://").unwrap_or(("https", token));
            let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
            let host = rest[..end].to_ascii_lowercase();
            if !host.ends_with(".bandcamp.com") && !spotify(&host) {
                return token.to_owned();
            }
            format!("{}://{}{}", scheme.to_ascii_lowercase(), host, &rest[end..])
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn links(input: &str) -> Result<Vec<(&str, Kind)>> {
    let mut batch = Vec::new();
    for url in input.split_whitespace() {
        if batch.len() == 64 {
            return Err(Error::Invalid("queue limit is 64 links"));
        }
        batch.push((url, classify(url)?))
    }
    if batch.is_empty() {
        return Err(Error::Invalid("paste a bandcamp link"));
    }
    Ok(batch)
}

pub fn detected(batch: &[(&str, Kind)]) -> Option<Kind> {
    let first = batch.first()?.1;
    Some(if batch.iter().all(|(_, k)| *k == first) {
        first
    } else {
        Kind::Mixed
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paste_formats() {
        let input = normalize("DJ.bandcamp.com/track/A?ref=x\nHTTPS://dj.bandcamp.com/music/");
        let urls = links(&input).unwrap();
        assert_eq!(
            urls[0],
            ("https://dj.bandcamp.com/track/A?ref=x", Kind::Track)
        );
        assert_eq!(urls[1].1, Kind::Artist);
        assert_eq!(detected(&urls), Some(Kind::Mixed));
        assert_eq!(
            classify("https://dj.bandcamp.com?from=album").unwrap(),
            Kind::Artist
        );
        assert_eq!(
            classify("https://dj.bandcamp.com/album/ab/#songs").unwrap(),
            Kind::Album
        );
    }
    #[test]
    fn unavailable_services() {
        for link in [
            "https://open.spotify.com/track/a",
            "spotify:album:ab",
            "spotify.link/s",
        ] {
            assert_eq!(links(link).unwrap_err().to_string(), SOON.to_string());
        }
        for link in [
            "https://spotify.com.invalid/",
            "https://www.bandcamp.com",
            "https://dj.bandcamp.com@wrong.com/music",
            "https://dj.bandcamp.com/album/",
        ] {
            assert_eq!(links(link).unwrap_err().to_string(), INVALID.to_string());
        }
    }
}
