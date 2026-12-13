mod common;

use common::*;
use std::fs;
use std::io::Write;
use std::process::Output;

#[test]
fn write_error_fails_without_retrying() {
    let saved = std::sync::Mutex::new(None);
    let (out, dir) = run_mock(
        |listener, root| {
            let page = request(&listener, "GET /album/demo ");
            let tracks = format!("[{}]", track_json("song", 1, &format!("{root}/audio")));
            reply_page(page, &album_html(&root, "demo", "record", &tracks));
        },
        &["-max-tries=3"],
        &|dir| {
            let album = dir.join("demo/record");
            fs::create_dir_all(&album).unwrap();
            let part = album.join("01 demo - song.mp3.part");
            fs::write(&part, &AUDIO[..5]).unwrap();
            let perms = fs::metadata(&part).unwrap().permissions();
            *saved.lock().unwrap() = Some(perms.clone());
            let mut perms = perms;
            perms.set_readonly(true);
            fs::set_permissions(&part, perms).unwrap();
        },
    );
    let album = dir.join("demo/record");
    let part = album.join("01 demo - song.mp3.part");
    if let Some(perms) = saved.into_inner().unwrap() {
        fs::set_permissions(&part, perms).unwrap();
    }
    assert_eq!(out.status.code(), Some(1), "{}", stderr_of(&out));
    let err = stderr_of(&out);
    assert_eq!(err.matches("unable to download track").count(), 1, "{err}");
    assert!(err.contains("(try 1 of 3)"), "{err}");
    assert!(err.contains("write "), "{err}");
    assert!(!album.join("01 demo - song.mp3").exists());
    assert_eq!(fs::read(&part).unwrap(), &AUDIO[..5]);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn audio_404_fails_track_and_discards_part() {
    let (out, dir) = run_mock(
        |listener, root| {
            let page = request(&listener, "GET /album/demo ");
            let tracks = format!(
                "[{},{}]",
                track_json("song", 1, &format!("{root}/audio1")),
                track_json("gone", 2, &format!("{root}/audio2"))
            );
            reply_page(page, &album_html(&root, "demo", "record", &tracks));
            reply(
                request(&listener, "GET /audio1 "),
                "200 OK",
                AUDIO.len(),
                AUDIO,
            );
            reply(request(&listener, "GET /audio2 "), "404 Not Found", 0, b"");
        },
        &["-max-tries=3"],
        &|dir| {
            let album = dir.join("demo/record");
            fs::create_dir_all(&album).unwrap();
            fs::write(album.join("02 demo - gone.mp3.part"), &AUDIO[..5]).unwrap();
        },
    );
    let album = dir.join("demo/record");
    assert_eq!(out.status.code(), Some(1), "{}", stderr_of(&out));
    assert!(stderr_of(&out).contains("http 404"), "{}", stderr_of(&out));
    assert_eq!(
        audio_of(&fs::read(album.join("01 demo - song.mp3")).unwrap()),
        AUDIO
    );
    assert!(!album.join("02 demo - gone.mp3").exists());
    assert!(!album.join("02 demo - gone.mp3.part").exists());
    fs::remove_dir_all(dir).unwrap();
}

fn status_then_success(status: &str) -> (Output, std::path::PathBuf) {
    let status = status.to_owned();
    run_mock(
        move |listener, root| {
            let page = request(&listener, "GET /album/demo ");
            let tracks = format!("[{}]", track_json("song", 1, &format!("{root}/audio")));
            reply_page(page, &album_html(&root, "demo", "record", &tracks));
            reply(request(&listener, "GET /audio "), &status, 0, b"");
            reply(
                request(&listener, "GET /audio "),
                "200 OK",
                AUDIO.len(),
                AUDIO,
            );
        },
        &["-max-tries=3"],
        &|_| {},
    )
}

#[test]
fn audio_429_then_success() {
    let (out, dir) = status_then_success("429 Too Many Requests");
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(
        stderr_of(&out).contains("(try 1 of 3)"),
        "{}",
        stderr_of(&out)
    );
    assert!(stderr_of(&out).contains("http 429"), "{}", stderr_of(&out));
    let file = dir.join("demo/record/01 demo - song.mp3");
    assert_eq!(audio_of(&fs::read(file).unwrap()), AUDIO);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn audio_500_then_success() {
    let (out, dir) = status_then_success("500 Internal Server Error");
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(
        stderr_of(&out).contains("(try 1 of 3)"),
        "{}",
        stderr_of(&out)
    );
    assert!(stderr_of(&out).contains("http 500"), "{}", stderr_of(&out));
    let file = dir.join("demo/record/01 demo - song.mp3");
    assert_eq!(audio_of(&fs::read(file).unwrap()), AUDIO);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn truncated_body_resumes_on_retry() {
    let (out, dir) = run_mock(
        |listener, root| {
            let page = request(&listener, "GET /album/demo ");
            let tracks = format!("[{}]", track_json("song", 1, &format!("{root}/audio")));
            reply_page(page, &album_html(&root, "demo", "record", &tracks));
            let mut stream = request(&listener, "GET /audio ");
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                AUDIO.len()
            )
            .unwrap();
            stream.write_all(&AUDIO[..11]).unwrap();
            drop(stream);
            let (stream, headers) = request_full(&listener, "GET /audio ");
            assert_eq!(range_of(&headers), Some(11), "headers: {headers:?}");
            let n = AUDIO.len();
            reply_headed(
                stream,
                "206 Partial Content",
                &format!("Content-Range: bytes 11-{}/{n}\r\n", n - 1),
                n - 11,
                &AUDIO[11..],
            );
        },
        &["-max-tries=3"],
        &|_| {},
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let file = dir.join("demo/record/01 demo - song.mp3");
    assert_eq!(audio_of(&fs::read(file).unwrap()), AUDIO);
    assert!(!dir.join("demo/record/01 demo - song.mp3.part").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn audio_redirect_is_followed() {
    let (out, dir) = run_mock(
        |listener, root| {
            let page = request(&listener, "GET /album/demo ");
            let tracks = format!("[{}]", track_json("song", 1, &format!("{root}/audio")));
            reply_page(page, &album_html(&root, "demo", "record", &tracks));
            reply_headed(
                request(&listener, "GET /audio "),
                "301 Moved Permanently",
                "Location: /audio-final\r\n",
                0,
                b"",
            );
            reply(
                request(&listener, "GET /audio-final "),
                "200 OK",
                AUDIO.len(),
                AUDIO,
            );
        },
        &["-max-tries=1"],
        &|_| {},
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let file = dir.join("demo/record/01 demo - song.mp3");
    assert_eq!(audio_of(&fs::read(file).unwrap()), AUDIO);
    fs::remove_dir_all(dir).unwrap();
}
