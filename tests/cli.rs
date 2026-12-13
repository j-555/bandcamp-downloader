mod common;

use common::*;
use std::net::TcpListener;
use std::process::{Command, Output};
use std::{fs, thread};

fn serve(listener: TcpListener, root: String, album: bool) {
    let page = request(&listener, "GET /album/demo ");
    if !album {
        reply(page, "404 Not Found", 0, b"");
        return;
    }
    let json = r#"{"artist":"demo","current":{"title":"record"},
            "trackinfo":[{"title":"song","track_num":1,"file":{"mp3-128":"ROOT/audio"}}]}"#;
    let escaped = json.replace("ROOT", &root).replace('"', "&quot;");
    let html = format!(r#"<div data-tralbum="{escaped}"></div>"#);
    reply(page, "200 OK", html.len(), html.as_bytes());
    reply(
        request(&listener, "HEAD /audio "),
        "200 OK",
        AUDIO.len(),
        b"",
    );
    reply(
        request(&listener, "GET /audio "),
        "200 OK",
        AUDIO.len(),
        AUDIO,
    );
}

fn run(album: bool) -> (Output, std::path::PathBuf) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let root = format!("http://{}", listener.local_addr().unwrap());
    let port = listener.local_addr().unwrap().port();
    let output = std::path::PathBuf::from(format!("target/test-{}-{port}", std::process::id()));
    fs::create_dir(&output).unwrap();
    let url = format!("{root}/album/demo");
    let server = thread::spawn(move || serve(listener, root, album));

    let result = Command::new(EXE)
        .arg("-out")
        .arg(&output)
        .args([
            "-proxy=none",
            "-no-color",
            "-no-progress",
            "-max-tries=1",
            "-playlist=m3u",
        ])
        .arg(url)
        .output()
        .unwrap();
    server.join().unwrap();
    (result, output)
}

#[test]
fn album_writes_tagged_audio_and_relative_playlist() {
    let (result, dir) = run(true);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let album = dir.join("demo/record");
    let name = "01 demo - song.mp3";
    let audio = fs::read(album.join(name)).unwrap();
    assert!(audio.starts_with(b"ID3") && audio.ends_with(AUDIO));
    let list = fs::read_to_string(album.join("record.m3u")).unwrap();
    assert_eq!(list.lines().last(), Some(name));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn missing_album_fails_without_publishing_files() {
    let (result, dir) = run(false);
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("http 404"));
    fs::remove_dir(dir).unwrap();
}

#[test]
fn help_and_usage_errors_have_distinct_exit_codes() {
    for (arg, code) in [("-h", 0), ("-unknown", 2), ("-tracks=bad", 2)] {
        let result = Command::new(EXE).arg(arg).output().unwrap();
        assert_eq!(result.status.code(), Some(code));
        assert!(String::from_utf8_lossy(&result.stderr).contains("-discography"));
    }
}

#[test]
fn preview_does_not_fetch_audio() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let root = format!("http://{}", listener.local_addr().unwrap());
    let url = format!("{root}/track/demo");
    let server = thread::spawn(move || {
        let stream = request(&listener, "GET /track/demo ");
        let data = r#"{"artist":"demo","current":{"title":"test\ntrack"},
            "trackinfo":[{"title":"song","file":{"mp3-128":"ROOT/audio"}}]}"#;
        let escaped = data.replace("ROOT", &root).replace('"', "&quot;");
        let html = format!(r#"<div data-tralbum="{escaped}"></div>"#);
        reply(stream, "200 OK", html.len(), html.as_bytes());
    });
    let out = Command::new(EXE)
        .args(["--preview", "--proxy=none", "--max-tries=1", &url])
        .output()
        .unwrap();
    server.join().unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout, b"test track\ndemo\n1\nsong\n");
}
