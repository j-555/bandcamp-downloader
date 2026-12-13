# bandcamp-dl

a windows fork of [otiel/bandcampdownloader](https://github.com/otiel/bandcampdownloader).
ported to go, then to rust.

it saves publicly streamable tracks, albums or whole discographies as 128 kbps mp3s,
with id3 tags, plus artwork and lyrics when there are any. playlists too: m3u, pls, wpl, zpl.
networking is plain winhttp. the cli has no third-party crates.

## build it

you need [rust](https://rustup.rs/) (stable, x64 msvc), the microsoft build tools and the
windows sdk. from the repo root:

```powershell
cargo build --release --locked
.\target\release\bandcamp-dl.exe -h
```

## gui

optional, built with gpui.

```powershell
.\tools\bandcamp-gui\build.ps1
```

run `tools\bandcamp-gui\target\release\bandcamp-gui.exe`, with `bandcamp-dl.exe` next to it.

from a release download: unzip, then double-click `bandcamp-gui.exe` (keep `bandcamp-dl.exe`
beside it). no install or admin rights needed, just a folder the app can write to, since
settings are saved beside the exe. the exes are unsigned, so windows smartscreen may warn on
first launch: click "more info", then "run anyway".

![gui previewing an album](images/gui.png)

![gui queue in dark mode](images/gui-dark.png)

paste a link (or type it and hit enter), check the track list, hit download. paste several
at once to queue them. pick discography for a whole artist.

- `ctrl+j` shows the queue, `ctrl+l` goes back to the link box.
- a segmented progress bar means the total size isn't known.
- each row can cancel, retry, open its folder or be removed. click a failure to see why.
- "clear finished" only tidies the queue. your files stay put.
- the same link with the same settings won't queue twice while it's pending.
- change the output folder from the bottom row.
- click either cat to switch light/dark.
- spotify links are recognised but not supported yet.

settings live in `bandcamp-gui.settings` beside the app.

## cli

run it with no arguments, paste one link per line, then enter on a blank line.

or pass links directly. **options go before the first link.**

```powershell
# one track, default desktop folder
.\bandcamp-dl.exe https://artist.bandcamp.com/track/song

# album + playlist
.\bandcamp-dl.exe -out "d:\music" -playlist m3u https://artist.bandcamp.com/album/record

# everything by an artist
.\bandcamp-dl.exe -discography https://artist.bandcamp.com

# a text file of links, one per line
.\bandcamp-dl.exe -urls-file .\urls.txt
```

| option | what it does |
| --- | --- |
| `-out <folder>` | output folder or template |
| `-playlist <format>` | write an m3u, pls, wpl or zpl playlist |
| `-cover-in-folder=false` | no separate cover image |
| `-cover-in-tags=false` | don't embed artwork |
| `-tracks 4` | up to four tracks at once per album |
| `-no-color -no-progress` | clean logs for scripts |
| `-h` | everything else |

`-save-config` writes your options to `bandcamp-dl.json` next to the exe. anything you pass
later overrides it for that run.

```powershell
.\bandcamp-dl.exe -out "d:\music" -playlist m3u -save-config
```

files that already exist are skipped if their size is within 5% of the remote one. it's
only a size check, so changing embedded art can affect it.

tracks stream to a `.part` file as they download, so an interrupted track resumes where it
left off. a disk write failure stops that track straight away instead of retrying.

interactive mode keys:

| key | does |
| --- | --- |
| `p` | pick a playlist format |
| `o` | set the output folder, optionally save it |
| `d` | list likely duplicates (deletes nothing) |
| `clear` | clear the screen and queued links |
| `q` | quit |

## where files go

give it a plain folder and you get `artist\album` under it:

```text
d:\music\
└── artist\
    └── record\
        ├── 01 artist - song.mp3
        ├── 02 artist - another song.mp3
        ├── record.jpg
        └── record.m3u
```

want something else? folders take `{artist}`, `{album}`, `{year}`, `{month}` and `{day}`.
filenames also take `{tracknum}` and `{title}`.

```powershell
.\bandcamp-dl.exe -out "d:\music\{artist}\{year} - {album}" -filename "{tracknum} {title}.mp3"
```

## memory

idle, median of three launches on one pc, six seconds after start:

| | working set | private bytes |
| --- | ---: | ---: |
| [original c# app, v1.5.2][original] | 259.6 MiB | 147.2 MiB |
| this gui | 53.4 MiB | 52.1 MiB |

that's 79% less working set and 65% fewer private bytes. don't add the columns, they overlap.

the c# app was the official windows release (its third run read 261.4 / 142.4 after a
minute). both used their default window sizes. drivers and launch order move these numbers,
and a cold first launch can read higher, so 53 isn't a ceiling.

[original]: https://github.com/Otiel/BandcampDownloader/releases/tag/v1.5.2

## hacking on it

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- --deny warnings
cargo test --locked
```

tests use fake data and a local server. nothing hits bandcamp.

## credits

original windows app by [otiel](https://github.com/otiel). this is an independent fork.
most of the code was written by gpt 6.3 astra and muse spark, with about 10% written by me.
[mit license](license).

only download music you're allowed to. and buy the records, artists need the money.