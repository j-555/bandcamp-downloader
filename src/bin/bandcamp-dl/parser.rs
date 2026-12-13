use crate::{
    dates, html,
    json::{self, Json},
    Res,
};

#[derive(Default)]
pub struct Track {
    pub title: String,
    pub n: i32,
    pub seconds: i32,
    pub lyrics: String,
    pub url: String,
    pub name: String,
    pub size: usize,
}
#[derive(Default)]
pub struct Album {
    pub title: String,
    pub artist: String,
    pub parent: String,
    pub source: String,
    pub art: String,
    pub date: dates::Date,
    pub tracks: Vec<Track>,
}
fn track(page: &str, j: &Json) -> Res<Option<Track>> {
    let mut url = j.field("file").field("mp3-128").string()?.to_owned();
    if url.is_empty() {
        return Ok(None);
    }
    if url.starts_with("//") {
        url.insert_str(0, "https:")
    }
    let n = j.field("track_num").number(1)?;
    let mut lyrics = html::lyrics(page, n);
    if lyrics.is_empty() {
        lyrics = j.field("lyrics").string()?.into()
    }
    let seconds = j.field("duration").number(0f64)? + 0.5;
    if !seconds.is_finite() || seconds.abs() > 1e9 {
        return Err("invalid duration".into());
    }
    Ok(Some(Track {
        url,
        n,
        lyrics,
        seconds: seconds as i32,
        title: j.field("title").string()?.into(),
        ..Default::default()
    }))
}
pub fn parse(page: &str) -> Res<Album> {
    let blob = html::blob(page)?;
    let j = json::parse(&blob).map_err(|e| format!("json decode: {e}"))?;
    let cur = j.field("current");
    let date = [
        j.field("album_release_date"),
        cur.field("release_date"),
        cur.field("publish_date"),
    ]
    .iter()
    .find_map(|v| dates::parse(v.string().ok()?))
    .unwrap_or((1, 1, 1));
    let mut a = Album {
        parent: page
            .split_once(r#"class="fromAlbum">"#)
            .and_then(|(_, tail)| tail.split_once('<'))
            .map_or_else(String::new, |(title, _)| html::decode(title)),
        artist: j.field("artist").string()?.into(),
        title: cur.field("title").string()?.into(),
        date,
        ..Default::default()
    };
    if !matches!(j.field("art_id"), Json::Null) {
        let id = j.field("art_id").number(0i64)?;
        a.art = format!("https://f4.bcbits.com/img/a{id:010}_0.jpg");
    }
    match j.field("trackinfo") {
        Json::List(items) => {
            if items.len() > 1024 {
                return Err("too many tracks".into());
            }
            for item in items {
                if let Some(t) = track(page, item)? {
                    a.tracks.push(t)
                }
            }
        }
        Json::Null => (),
        _ => return Err("invalid trackinfo".into()),
    }
    Ok(a)
}
