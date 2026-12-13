mod common;

use common::*;
use std::fs;

#[test]
fn missing_track_file_is_skipped() {
    let (out, dir) = run_mock(
        |listener, root| {
            let page = request(&listener, "GET /album/demo ");
            let ghost = r#"{"title":"ghost","track_num":2}"#;
            let tracks = format!(
                "[{},{},{}]",
                track_json("song", 1, &format!("{root}/audio1")),
                ghost,
                track_json("song2", 3, &format!("{root}/audio2"))
            );
            reply_page(page, &album_html(&root, "demo", "record", &tracks));
            reply(
                request(&listener, "GET /audio1 "),
                "200 OK",
                AUDIO.len(),
                AUDIO,
            );
            reply(
                request(&listener, "GET /audio2 "),
                "200 OK",
                AUDIO.len(),
                AUDIO,
            );
        },
        &["-max-tries=1", "-playlist=m3u"],
        &|_| {},
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let album = dir.join("demo/record");
    assert!(album.join("01 demo - song.mp3").exists());
    assert!(album.join("03 demo - song2.mp3").exists());
    assert!(!album.join("02 demo - ghost.mp3").exists());
    let names: Vec<String> = fs::read_dir(&album)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".mp3"))
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    let list = fs::read_to_string(album.join("record.m3u")).unwrap();
    assert!(list.contains("01 demo - song.mp3"), "{list}");
    assert!(list.contains("03 demo - song2.mp3"), "{list}");
    assert!(!list.contains("ghost"), "{list}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn hostile_filenames_stay_inside_output() {
    let (out, dir) = run_mock(
        |listener, root| {
            let page = request(&listener, "GET /album/demo ");
            let tracks = format!(
                "[{}]",
                track_json("../../evil", 1, &format!("{root}/audio"))
            );
            reply_page(page, &album_html(&root, "a/b\\c:d*e", "..", &tracks));
            reply(
                request(&listener, "GET /audio "),
                "200 OK",
                AUDIO.len(),
                AUDIO,
            );
        },
        &["-max-tries=1"],
        &|_| {},
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let expected = dir.join("a_b_c_d_e/untitled/01 a_b_c_d_e - .._.._evil.mp3");
    assert_eq!(audio_of(&fs::read(&expected).unwrap()), AUDIO);
    let mut files = vec![];
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.push(path);
            }
        }
    }
    walk(&dir, &mut files);
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(files[0].starts_with(&dir), "{files:?}");
    assert!(!std::path::Path::new("target/evil.mp3").exists());
    assert!(!dir.parent().unwrap().join("evil.mp3").exists());
    fs::remove_dir_all(dir).unwrap();
}
