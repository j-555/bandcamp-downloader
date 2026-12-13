mod cli;
mod config;
mod dates;
mod discovery;
mod download;
mod duplicates;
mod events;
mod filename;
mod html;
mod http;
mod interactive;
mod json;
mod parser;
mod playlist;
mod preview;
mod progress;
mod resume;
mod retry;
mod tags;
#[cfg(test)]
mod tests;
mod workers;

use std::{fs::File, io::Read, path::Path, process::ExitCode};

type Res<T> = Result<T, String>;
enum Error {
    Usage(String),
    Failure(String),
}
impl From<String> for Error {
    fn from(s: String) -> Self {
        Self::Failure(s)
    }
}
fn read(path: &Path, limit: u64) -> Res<String> {
    let mut s = String::new();
    File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_string(&mut s))
        .map_err(|e| format!("read {}: {e}", path.display()))?;
    if s.len() as u64 > limit {
        return Err("file too large".into());
    }
    Ok(s)
}

fn main() -> ExitCode {
    match cli::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(Error::Usage(e)) => {
            if !e.is_empty() {
                eprintln!("{e}")
            }
            cli::help();
            ExitCode::from(if e.is_empty() { 0 } else { 2 })
        }
        Err(Error::Failure(e)) => {
            eprintln!("bandcamp-dl: {e}");
            ExitCode::FAILURE
        }
    }
}
