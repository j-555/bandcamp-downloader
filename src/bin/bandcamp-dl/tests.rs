use crate::{config::Config, filename::*, parser::Album, *};
use std::path::Path;

fn sample() -> Album {
    let page = concat!(
        "<div data-tralbum=\"{&quot;artist&quot;:&quot;test artist&quot;,&quot",
        ";art_id&quot;:123,&quot;album_release_date&quot;:&quot;01 Jan 2020 0",
        "0:00:00 GMT&quot;,&quot;current&quot;:{&quot;title&quot;:&quot;test ",
        "album&quot;},&quot;trackinfo&quot;:[{&quot;title&quot;:&quot;song on",
        "e&quot;,&quot;track_num&quot;:1,&quot;duration&quot;:200.5,&quot;fil",
        "e&quot;:{&quot;mp3-128&quot;:&quot;//example.com/song.mp3&quot;}},{&",
        "quot;title&quot;:&quot;prerelease&quot;}]}\"junk><div id=\"lyrics_row_",
        "1\"><div>hello <b>world</b></div></div>",
    );
    assert!(html::blob(page)
        .unwrap()
        .contains("\"artist\":\"test artist\""));
    parser::parse(page).unwrap()
}
#[test]
fn parsing() {
    let a = sample();
    assert_eq!(a.artist, "test artist");
    assert_eq!(a.title, "test album");
    assert!(a.art.ends_with("a0000000123_0.jpg"));
    assert_eq!(a.tracks.len(), 1);
    let t = &a.tracks[0];
    assert_eq!(t.title, "song one");
    assert_eq!(t.n, 1);
    assert_eq!(t.lyrics, "hello world");
    assert!(t.url.starts_with("https:"));
    assert_eq!(a.date.0, 2020);
    for p in ["<html></html>", r#"data-tralbum="{not json}""#] {
        assert!(parser::parse(p).is_err())
    }
    let p = r#"data-tralbum="{&quot;trackinfo&quot;:[]}""#;
    assert!(parser::parse(p).unwrap().tracks.is_empty());
    let raw = r#"{url: "http://a/" + "b", url: "http://c/" + "d",}"#;
    assert!(!html::repair(raw).contains('+'));
    assert_eq!(html::repair(raw).matches("http://").count(), 2);
}
#[test]
fn strict() {
    for s in [
        "[1,]",
        "01",
        "1.",
        "+1",
        "true false",
        r#""\ud800""#,
        r#""\udfff""#,
        "1e",
    ] {
        assert!(json::parse(s).is_err())
    }
    assert!(json::parse(&"[".repeat(100)).is_err());
    assert_eq!(
        json::parse(r#""\ud83c\udfb5""#).unwrap().string().unwrap(),
        "🎵"
    )
}
#[test]
fn links() {
    let html = r#"<a href="/album/foo">x</a><a href="/track/bar">y</a>"#;
    assert_eq!(html::links(html).unwrap(), ["/album/foo", "/track/bar"]);
    let single = r#"<div id="discography"><a href="/album/only">"#;
    assert_eq!(html::links(single).unwrap(), ["/album/only"]);
    assert!(html::links("").is_err());
    for s in ["", "ftp://x/y", "https://", "notaurl"] {
        assert!(http::root(s).is_err())
    }
    assert_eq!(
        http::root("  https://foo.bandcamp.com/album/x  ").unwrap(),
        "https://foo.bandcamp.com"
    );
}
#[test]
fn names() {
    for (s, want) in [
        ("a:b*c?d", "a_b_c_d"),
        ("a/b\\c", "a_b_c"),
        ("a<b>c\"d|e", "a_b_c_d_e"),
        ("album...", "album"),
        ("album   ", "album"),
        ("a  \t b", "a _ b"),
        ("", "untitled"),
        (".", "untitled"),
        ("..", "untitled"),
        ("...", "untitled"),
        ("   ", "untitled"),
        ("...   ", "untitled"),
        ("con", "_con"),
        ("con.mp3", "_con.mp3"),
        ("NUL", "_NUL"),
        ("com1", "_com1"),
        ("aux.mp3", "_aux.mp3"),
        ("con.foo.mp3", "_con.foo.mp3"),
        ("héllo 世界 🎵", "héllo 世界 🎵"),
        ("01 artist - title.mp3", "01 artist - title.mp3"),
        ("normal name", "normal name"),
        ("a\x01\x1fb", "a__b"),
    ] {
        assert_eq!(safe(s), want)
    }
}
#[test]
fn paths() {
    let mut a = sample();
    let mut c = Config::default();
    c.set("out", "/dl/{artist}/{album}/{year}/{month}/{day}");
    for s in ["..", "../..", "..\\..", ".", "a/b", "a\\b"] {
        a.artist = s.into();
        let p = folder(&c, &a).unwrap();
        assert!(!p.iter().any(|x| x == ".."));
        assert!(p.ends_with("2020/01/01"));
        let name = file(&p, &("é".repeat(300) + ".mp3")).unwrap();
        assert!(name.ends_with(".mp3") && p.join(name).as_os_str().len() < 260)
    }
    a.tracks[0].n = 7;
    assert_eq!(expand("{tracknum}", &a, Some(&a.tracks[0])).unwrap(), "07");
    assert!(config::normalize("").is_empty());
    assert_eq!(
        config::normalize("d:\\music"),
        "d:\\music\\{artist}\\{album}"
    );
    assert_eq!(config::normalize("d:\\{artist}"), "d:\\{artist}");
}
#[test]
fn tagging() {
    let mut a = sample();
    let mut c = Config::default();
    let old = tags::tag(&c, &a, &a.tracks[0], b"GIF", b"AUDIO").unwrap();
    let (head, audio) = tags::split(&old);
    assert_eq!(audio, b"AUDIO");
    for f in [b"TIT2", b"TPE1", b"TALB", b"USLT", b"APIC"] {
        assert!(head.windows(4).any(|w| w == f))
    }
    a.tracks[0].title = "new".into();
    c.set("tag-title", "keep");
    assert_eq!(tags::tag(&c, &a, &a.tracks[0], &[], &old).unwrap(), old);
    for raw in [b"ID3\xff\xffgarbage".as_slice(), b"RAWAUDIO"] {
        let v = tags::tag(&c, &a, &a.tracks[0], &[], raw).unwrap();
        assert_eq!(tags::split(&v).1, raw);
        assert_ne!(tags::split(&v).1, audio)
    }
    assert!(std::fs::read(Path::new("target/nonexistent.mp3")).is_err())
}
#[test]
fn lists() {
    let mut a = sample();
    a.tracks[0].title = "evil\nFile2=http://x".into();
    for f in ["m3u", "pls", "wpl", "zpl"] {
        let s = playlist::make(&a, f, true).unwrap();
        assert!(!s.is_empty() && !s.contains("\nFile2=http://x"))
    }
    assert!(playlist::make(&a, "ogg", false).is_err())
}

#[test]
fn duplicate_tests() {
    assert_eq!(duplicates::root(""), ".");
    assert_eq!(duplicates::root("d:/music/{artist}/{album}"), "d:/music");
    let p = std::env::current_dir()
        .unwrap()
        .join(format!("target/{}.mp3", std::process::id()));
    let mut a = sample();
    let c = Config::default();
    let write = |data: &[u8]| {
        atomic(&p, data).unwrap();
        duplicates::key(&p).unwrap()
    };
    let k = write(b"AUDIO");
    assert_eq!(
        k,
        write(&tags::tag(&c, &a, &a.tracks[0], &[], b"AUDIO").unwrap())
    );
    a.tracks[0].title = "different".into();
    assert_eq!(
        k,
        write(&tags::tag(&c, &a, &a.tracks[0], &[], b"AUDIO").unwrap())
    );
    assert_ne!(k, write(b"OTHER"));
    std::fs::remove_file(&p).unwrap();
    assert!(duplicates::key(&p).is_err());
}
#[test]
fn write_errors_fail_fast_but_truncation_retries() {
    assert!(download::write_failed(
        "write target\\a.mp3: Access is denied. (os error 5)"
    ));
    assert!(download::write_failed(
        "write target\\a.mp3: No space left on device. (os error 28)"
    ));
    assert!(!download::write_failed(
        "write target\\a.mp3: unexpected EOF"
    ));
    assert!(!download::write_failed("http 500 for https://x/audio"));
    assert!(!download::write_failed("winhttp: OS Error 12029"));
}
