#![allow(dead_code)]
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Output};
use std::time::{Duration, Instant};
use std::{fs, thread};

pub const EXE: &str = env!("CARGO_BIN_EXE_bandcamp-dl");
pub const AUDIO: &[u8] = b"synthetic audio payload";

pub fn request(listener: &TcpListener, expected: &str) -> TcpStream {
    let deadline = Instant::now() + Duration::from_secs(10);
    let stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(
                    Instant::now() < deadline,
                    "timed out waiting for {expected}"
                );
                thread::sleep(Duration::from_millis(5));
            }
            Err(e) => panic!("{e}"),
        }
    };
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
    assert!(lines.next().unwrap().starts_with(expected));
    let mut agent = false;
    for line in lines.take(100) {
        if line.is_empty() {
            assert!(agent);
            return stream;
        }
        agent |= line.eq_ignore_ascii_case("user-agent: BandcampDownloader");
    }
    panic!("incomplete request")
}

pub fn reply(mut stream: TcpStream, status: &str, size: usize, data: &[u8]) {
    write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {size}\r\n").unwrap();
    stream.write_all(b"Connection: close\r\n\r\n").unwrap();
    stream.write_all(data).unwrap();
}

pub fn request_full(listener: &TcpListener, expected: &str) -> (TcpStream, Vec<String>) {
    let deadline = Instant::now() + Duration::from_secs(10);
    let stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(
                    Instant::now() < deadline,
                    "timed out waiting for {expected}"
                );
                thread::sleep(Duration::from_millis(5));
            }
            Err(e) => panic!("{e}"),
        }
    };
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
    assert!(lines.next().unwrap().starts_with(expected));
    let mut agent = false;
    let mut headers = vec![];
    for line in lines.take(100) {
        if line.is_empty() {
            break;
        }
        agent |= line.eq_ignore_ascii_case("user-agent: BandcampDownloader");
        headers.push(line);
    }
    assert!(agent);
    (stream, headers)
}

pub fn range_of(headers: &[String]) -> Option<usize> {
    headers
        .iter()
        .find(|h| h.to_ascii_lowercase().starts_with("range:"))
        .and_then(|h| {
            h.split("bytes=")
                .nth(1)?
                .split('-')
                .next()?
                .trim()
                .parse()
                .ok()
        })
}

pub fn reply_page(stream: TcpStream, html: &[u8]) {
    reply(stream, "200 OK", html.len(), html);
}

pub fn reply_headed(
    mut stream: TcpStream,
    status: &str,
    headers: &str,
    size: usize,
    data: &[u8],
) {
    write!(stream, "HTTP/1.1 {status}\r\n{headers}").unwrap();
    write!(
        stream,
        "Content-Length: {size}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    stream.write_all(data).unwrap();
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn album_html(_root: &str, artist: &str, album: &str, tracks: &str) -> Vec<u8> {
    let json = format!(
        r#"{{"artist":"{}","current":{{"title":"{}"}},"trackinfo":{tracks}}}"#,
        esc(artist),
        esc(album)
    );
    let escaped = json.replace('"', "&quot;");
    format!(r#"<div data-tralbum="{escaped}"></div>"#).into_bytes()
}

pub fn track_json(title: &str, num: i32, url: &str) -> String {
    format!(
        r#"{{"title":"{}","track_num":{num},"file":{{"mp3-128":"{url}"}}}}"#,
        esc(title)
    )
}

pub fn run_mock<F>(
    server: F,
    args: &[&str],
    setup: &dyn Fn(&std::path::Path),
) -> (Output, std::path::PathBuf)
where
    F: FnOnce(TcpListener, String) + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let root = format!("http://{addr}");
    let dir = std::path::PathBuf::from(format!("target/mock-{}", addr.port()));
    fs::create_dir(&dir).unwrap();
    setup(&dir);
    let url = format!("{root}/album/demo");
    let thread = thread::spawn(move || server(listener, root));
    let result = Command::new(EXE)
        .arg("-out")
        .arg(&dir)
        .args([
            "-proxy=none",
            "-no-color",
            "-no-progress",
            "-no-size",
            "-tracks=1",
            "-exponent=1",
            "-cooldown=0.01",
        ])
        .args(args)
        .arg(url)
        .output()
        .unwrap();
    thread.join().unwrap();
    (result, dir)
}

pub fn audio_of(bytes: &[u8]) -> &[u8] {
    if bytes.len() >= 10 && bytes.starts_with(b"ID3") {
        let n = bytes[6..10]
            .iter()
            .fold(0usize, |a, b| (a << 7) | *b as usize);
        if n + 10 <= bytes.len() {
            return &bytes[n + 10..];
        }
    }
    bytes
}

pub fn stderr_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}
