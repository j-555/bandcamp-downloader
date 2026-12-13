use crate::{
    json::{self, Json},
    Res,
};
use std::{collections::BTreeMap, path::Path};

pub const FIELDS: &[(&str, &str, &str, &str)] = &[
    (
        "allowed-diff",
        "allowedFileSizeDifference",
        "number",
        "0.05",
    ),
    ("out", "downloadsPath", "string", ""),
    (
        "filename",
        "fileNameFormat",
        "string",
        "{tracknum} {artist} - {title}.mp3",
    ),
    ("cover-name", "coverArtFileNameFormat", "string", "{album}"),
    (
        "playlist-name",
        "playlistFileNameFormat",
        "string",
        "{album}",
    ),
    ("playlist", "playlistFormat", "string", ""),
    ("m3u-extended", "m3uExtended", "boolean", "true"),
    ("create", "createPlaylist", "boolean", "false"),
    (
        "discography",
        "downloadArtistDiscography",
        "boolean",
        "false",
    ),
    ("max-tries", "downloadMaxTries", "number", "7"),
    ("cooldown", "downloadRetryCooldown", "number", "0.2"),
    ("exponent", "downloadRetryExponent", "number", "4"),
    ("albums", "maxConcurrentAlbums", "number", "1"),
    ("tracks", "maxConcurrentTracks", "number", "10"),
    ("no-size", "retrieveFilesSize", "boolean", "false"),
    ("cover-in-folder", "saveCoverArtInFolder", "boolean", "true"),
    ("cover-in-tags", "saveCoverArtInTags", "boolean", "true"),
    ("modify-tags", "modifyTags", "boolean", "true"),
    ("tag-artist", "tagArtist", "string", "modify"),
    ("tag-albumartist", "tagAlbumArtist", "string", "modify"),
    ("tag-album", "tagAlbumTitle", "string", "modify"),
    ("tag-year", "tagYear", "string", "modify"),
    ("tag-tracknum", "tagTrackNumber", "string", "modify"),
    ("tag-title", "tagTitle", "string", "modify"),
    ("tag-lyrics", "tagLyrics", "string", "modify"),
    ("tag-comments", "tagComments", "string", "empty"),
    ("verbose", "verbose", "boolean", "false"),
    ("proxy", "proxy", "string", "system"),
    ("no-progress", "showProgress", "boolean", "false"),
    ("no-color", "noColor", "boolean", "false"),
];
#[derive(Clone)]
pub struct Config(pub BTreeMap<String, String>);
impl Config {
    pub fn default() -> Self {
        let mut c = Self(BTreeMap::new());
        for &(flag, _, _, value) in FIELDS {
            c.set(flag, value)
        }
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        c.set("out", &normalize(&format!("{home}\\Desktop")));
        c
    }
    pub fn set(&mut self, k: &str, s: &str) {
        self.0.insert(k.into(), s.into());
    }
    pub fn get(&self, k: &str) -> &str {
        self.0.get(k).map_or("", String::as_str)
    }
    pub fn yes(&self, k: &str) -> bool {
        self.get(k) == "true"
    }
    pub fn num(&self, k: &str) -> f64 {
        self.get(k).parse().unwrap_or_default()
    }
    pub fn load(&mut self, path: &Path) -> Res<()> {
        let data = crate::read(path, 1 << 20)?;
        let j = json::parse(&data)?;
        for &(flag, key, kind, _) in FIELDS {
            let value = match (j.field(key), kind) {
                (Json::Bool(v), "boolean") => (*v ^ inverted(flag)).to_string(),
                (Json::Str(s), "string") | (Json::Num(s), "number") => s.clone(),
                (Json::Null, "boolean") => inverted(flag).to_string(),
                (Json::Null, "string") => String::new(),
                (Json::Null, _) => "0".into(),
                _ => return Err(format!("bad config field {key}")),
            };
            self.set(flag, &value)
        }
        self.validate()
    }
    pub fn save(&self, path: &Path) -> Res<()> {
        let mut lines = vec![];
        for &(flag, key, kind, _) in FIELDS {
            let value = match kind {
                "boolean" => (self.yes(flag) ^ inverted(flag)).to_string(),
                "number" => self.num(flag).to_string(),
                _ => quote(self.get(flag)),
            };
            lines.push(format!("  \"{key}\": {value}"));
        }
        crate::filename::atomic(path, format!("{{\n{}\n}}\n", lines.join(",\n")).as_bytes())
    }
    pub fn validate(&self) -> Res<()> {
        for (key, label, min, max) in [
            ("max-tries", "max tries", 1., 10.),
            ("tracks", "tracks concurrency", 1., 16.),
            ("albums", "albums concurrency", 1., 4.),
            ("cooldown", "cooldown", 0., 30.),
            ("exponent", "exponent", 1., 5.),
            ("allowed-diff", "allowed diff", 0., 0.5),
        ] {
            let n = self.num(key);
            if !(min..=max).contains(&n) || min == 1. && key != "exponent" && n.fract() != 0. {
                return Err(format!("{label} {n} out of range [{min},{max}]"));
            }
        }
        for (k, l) in [
            ("out", "downloads path"),
            ("filename", "filename format"),
            ("cover-name", "cover art filename format"),
            ("playlist-name", "playlist filename format"),
        ] {
            if self.get(k).trim().is_empty() {
                return Err(format!("{l} is empty"));
            }
        }
        let p = self.get("playlist");
        if self.yes("create") && !matches!(p, "m3u" | "pls" | "wpl" | "zpl") {
            return Err(format!("unsupported playlist format {p:?}"));
        }
        for (k, v) in &self.0 {
            if k.starts_with("tag-") && !matches!(v.as_str(), "modify" | "empty" | "keep") {
                return Err(format!("invalid tag action {v:?}"));
            }
            if v.len() > 8192 || v.contains('\0') {
                return Err("setting too long".into());
            }
        }
        let proxy = self.get("proxy");
        if !matches!(proxy, "system" | "none" | "") {
            let u = if proxy.contains("://") {
                proxy.into()
            } else {
                format!("http://{proxy}")
            };
            crate::http::root(&u)?;
        }
        Ok(())
    }
}
fn inverted(k: &str) -> bool {
    matches!(k, "no-size" | "no-progress")
}
pub fn normalize(s: &str) -> String {
    if s.trim().is_empty()
        || ["{artist}", "{album}", "{year}", "{month}", "{day}"]
            .iter()
            .any(|p| s.contains(p))
    {
        return s.into();
    }
    Path::new(s)
        .join("{artist}")
        .join("{album}")
        .display()
        .to_string()
}
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' | '>' | '&' | '\0'..='\x1f' => out.push_str(&format!("\\u{:04x}", c as u32)),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
