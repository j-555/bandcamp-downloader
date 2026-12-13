use crate::{
    config::{normalize, Config},
    download, duplicates, Res,
};
use std::{
    env,
    io::{self, BufRead, Read, Write},
};

fn banner() {
    println!("bandcamp-dl | rust fork of otiel/bandcampdownloader");
    println!();
    println!("paste one url per line. press enter on a blank line to download.");
    println!("p playlist   o output folder   d duplicates   clear reset   q quit");
}
fn ask(input: &mut impl BufRead, msg: &str) -> Res<Option<String>> {
    print!("{msg}");
    io::stdout().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    if input.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
        return Ok(None);
    }
    Ok(Some(line.trim().into()))
}
fn pick(c: &mut Config, input: &mut impl BufRead) -> Res<()> {
    let Some(s) = ask(input, "playlist (none/m3u/pls/wpl/zpl)> ")? else {
        return Ok(());
    };
    let value = s.to_lowercase();
    let label = match value.as_str() {
        "none" | "" => {
            c.set("create", "false");
            c.set("playlist", "");
            "playlist: "
        }
        "m3u" | "pls" | "wpl" | "zpl" => {
            c.set("create", "true");
            c.set("playlist", &value);
            "playlist: "
        }
        _ => "unknown format, keeping ",
    };
    println!(
        "{label}{}",
        if c.yes("create") {
            c.get("playlist")
        } else {
            "none"
        }
    );
    Ok(())
}
fn output(c: &mut Config, input: &mut impl BufRead) -> Res<()> {
    let msg = format!("output folder [{}]> ", c.get("out"));
    let Some(v) = ask(input, &msg)? else {
        return Ok(());
    };
    if v.is_empty() {
        return Ok(());
    }
    c.set("out", &normalize(&v));
    println!("output: {}", c.get("out"));
    if ask(input, "save as default? (y/n)> ")?.is_some_and(|s| s.eq_ignore_ascii_case("y")) {
        let p = env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("bandcamp-dl.json");
        match c.validate().and_then(|_| c.save(&p)) {
            Ok(()) => println!("saved config to {}", p.display()),
            Err(e) => println!("could not save config: {e}"),
        }
    }
    Ok(())
}
pub fn prompt(mut c: Config) -> Res<()> {
    let mut input = io::BufReader::new(io::stdin().take(1 << 20));
    let mut urls = vec![];
    banner();
    loop {
        let line = ask(&mut input, "> ")?;
        match line.as_deref() {
            Some("q") => return Ok(()),
            Some("p") => pick(&mut c, &mut input)?,
            Some("o") => output(&mut c, &mut input)?,
            Some("d") => duplicates::scan(c.get("out"))?,
            Some("clear" | "cls") => {
                urls.clear();
                print!("\x1b[H\x1b[2J");
                banner()
            }
            Some("") | None => {
                if !urls.is_empty() {
                    if let Err(e) = download::run(&c, std::mem::take(&mut urls)) {
                        eprintln!("bandcamp-dl: {e}")
                    }
                }
                if line.is_none() {
                    return Ok(());
                }
            }
            Some(u) => urls.push(u.into()),
        }
        if urls.len() > 512 {
            return Err("too many urls".into());
        }
    }
}
