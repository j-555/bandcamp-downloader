mod common;

use common::*;
use std::io::Write;
use std::net::TcpListener;
use std::process::Command;
use std::{fs, thread};

fn partial_server(listener: TcpListener, root: String) {
    let page = request(&listener, "GET /album/demo ");
    let data = r#"{"artist":"demo","current":{"title":"record"},
        "trackinfo":[{"title":"song","track_num":1,"file":{"mp3-128":"ROOT/audio"}}]}"#;
    let escaped = data.replace("ROOT", &root).replace('"', "&quot;");
    let html = format!(r#"<div data-tralbum="{escaped}"></div>"#);
    reply(page, "200 OK", html.len(), html.as_bytes());
    let mut stream = request(&listener, "GET /audio ");
    let n = AUDIO.len();
    write!(stream, "HTTP/1.1 206 Partial Content\r\n").unwrap();
    write!(stream, "Content-Range: bytes 5-{}/{n}\r\n", n - 1).unwrap();
    write!(
        stream,
        "Content-Length: {}\r\nConnection: close\r\n\r\n",
        n - 5
    )
    .unwrap();
    stream.write_all(&AUDIO[5..]).unwrap();
}

#[test]
fn events_separate_resumed_bytes_from_network_bytes() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let root = format!("http://{addr}");
    let dir = std::path::PathBuf::from(format!("target/resume-{}", addr.port()));
    let album = dir.join("demo/record");
    fs::create_dir_all(&album).unwrap();
    fs::write(album.join("01 demo - song.mp3.part"), &AUDIO[..5]).unwrap();
    let url = format!("{root}/album/demo");
    let server = thread::spawn(move || partial_server(listener, root));
    let out = Command::new(EXE)
        .args([
            "--events",
            "--proxy=none",
            "--max-tries=1",
            "--no-size",
            "--out",
        ])
        .arg(&dir)
        .arg(url)
        .output()
        .unwrap();
    server.join().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let events = String::from_utf8(out.stdout).unwrap();
    let n = AUDIO.len();
    assert!(events.contains(&format!("\tread\t5\t{n}\t0\t")));
    assert!(events.contains(&format!("\tsaved\t{n}\t{n}\t{}\t", n - 5)));
    assert!(fs::read(album.join("01 demo - song.mp3"))
        .unwrap()
        .ends_with(AUDIO));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn resume_requests_range_and_completes() {
    let (out, dir) = run_mock(
        |listener, root| {
            let page = request(&listener, "GET /album/demo ");
            let tracks = format!("[{}]", track_json("song", 1, &format!("{root}/audio")));
            reply_page(page, &album_html(&root, "demo", "record", &tracks));
            let (stream, headers) = request_full(&listener, "GET /audio ");
            assert_eq!(range_of(&headers), Some(5), "headers: {headers:?}");
            let n = AUDIO.len();
            reply_headed(
                stream,
                "206 Partial Content",
                &format!("Content-Range: bytes 5-{}/{n}\r\n", n - 1),
                n - 5,
                &AUDIO[5..],
            );
        },
        &["-max-tries=3"],
        &|dir| {
            let album = dir.join("demo/record");
            fs::create_dir_all(&album).unwrap();
            fs::write(album.join("01 demo - song.mp3.part"), &AUDIO[..5]).unwrap();
        },
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let album = dir.join("demo/record");
    assert_eq!(
        audio_of(&fs::read(album.join("01 demo - song.mp3")).unwrap()),
        AUDIO
    );
    assert!(!album.join("01 demo - song.mp3.part").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn range_ignored_restarts_from_zero() {
    let (out, dir) = run_mock(
        |listener, root| {
            let page = request(&listener, "GET /album/demo ");
            let tracks = format!("[{}]", track_json("song", 1, &format!("{root}/audio")));
            reply_page(page, &album_html(&root, "demo", "record", &tracks));
            let (stream, headers) = request_full(&listener, "GET /audio ");
            assert_eq!(range_of(&headers), Some(5), "headers: {headers:?}");
            reply(stream, "200 OK", AUDIO.len(), AUDIO);
        },
        &["-max-tries=3"],
        &|dir| {
            let album = dir.join("demo/record");
            fs::create_dir_all(&album).unwrap();
            fs::write(album.join("01 demo - song.mp3.part"), &AUDIO[..5]).unwrap();
        },
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let file = dir.join("demo/record/01 demo - song.mp3");
    assert_eq!(audio_of(&fs::read(file).unwrap()), AUDIO);
    fs::remove_dir_all(dir).unwrap();
}
