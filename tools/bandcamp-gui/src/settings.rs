use crate::error::{Error, Result};
use std::{
    fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

pub const LISTS: [&str; 5] = ["", "m3u", "pls", "wpl", "zpl"];

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub folder: PathBuf,
    pub template: String,
    pub cover: bool,
    pub playlist: usize,
    pub dark: bool,
}
impl Default for Settings {
    fn default() -> Self {
        let home = std::env::var_os("USERPROFILE").map_or_else(PathBuf::new, PathBuf::from);
        Self {
            folder: home.join("Music").join("Bandcamp"),
            template: "{tracknum} {artist} - {title}.mp3".into(),
            cover: true,
            playlist: 0,
            dark: false,
        }
    }
}

pub fn file() -> Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name("bandcamp-gui.settings"))
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self> {
        let mut data = String::new();
        match fs::File::open(path) {
            Ok(f) => {
                f.take(32769).read_to_string(&mut data)?;
            }
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        }
        let bad = || Error::Invalid("invalid settings file");
        let mut lines = data.lines();
        let folder = PathBuf::from(lines.next().ok_or_else(bad)?);
        let template = lines.next().ok_or_else(bad)?.to_owned();
        let cover = lines.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;
        let playlist = lines.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;
        let dark = lines.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;
        if data.len() > 32768
            || playlist >= LISTS.len()
            || template.is_empty()
            || !folder.is_absolute()
            || lines.next().is_some()
        {
            return Err(bad());
        }
        Ok(Self {
            folder,
            template,
            cover,
            playlist,
            dark,
        })
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let folder = self.folder.display();
        let Self {
            template,
            cover,
            playlist,
            dark,
            ..
        } = self;
        if template.trim().is_empty() || template.contains(['\n', '\r']) {
            return Err(Error::Invalid("enter a filename template"));
        }
        let tmp = path.with_extension("settings.tmp");
        fs::write(
            &tmp,
            format!("{folder}\n{template}\n{cover}\n{playlist}\n{dark}\n"),
        )?;
        fs::rename(tmp, path)?;
        Ok(())
    }
}

#[test]
fn round_trip() {
    let path = PathBuf::from("target").join(format!("bc-{}.txt", std::process::id()));
    let s = Settings {
        dark: true,
        playlist: 3,
        ..Default::default()
    };
    s.save(&path).unwrap();
    assert_eq!(Settings::load(&path).unwrap(), s);
    fs::write(&path, "broken").unwrap();
    assert!(Settings::load(&path).is_err());
    fs::remove_file(path).unwrap();
}
