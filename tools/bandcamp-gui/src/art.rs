use crate::{
    error::{Error, Result},
    process::command,
};
use gpui::RenderImage;
use image::{
    Frame, RgbaImage,
    imageops::{self, FilterType},
};
use std::{
    io::{BufRead, Cursor},
    sync::Arc,
};

pub struct Release {
    pub title: String,
    pub artist: String,
    pub tracks: Vec<String>,
    pub art: Option<Artwork>,
}

pub struct Artwork {
    pub cover: Arc<RenderImage>,
    pub glow: Arc<RenderImage>,
}

fn render(mut pixels: RgbaImage) -> Arc<RenderImage> {
    // gpui uploads bgra pixels
    for p in pixels.pixels_mut() {
        p.0.swap(0, 2);
    }
    Arc::new(RenderImage::new([Frame::new(pixels)]))
}

fn decode(bytes: &[u8]) -> Option<RgbaImage> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(512);
    limits.max_image_height = Some(512);
    reader.limits(limits);
    Some(reader.decode().ok()?.into_rgba8())
}
pub fn thumbnail(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    Some(render(imageops::resize(
        &decode(bytes)?,
        80,
        80,
        FilterType::Triangle,
    )))
}
fn artwork(bytes: &[u8]) -> Option<Artwork> {
    let img = decode(bytes)?;
    let cover = render(imageops::resize(&img, 112, 112, FilterType::Triangle));
    // model the web card's 742px background, 20% vertical position and 70px blur at 1:8
    let small = imageops::resize(&img, 93, 93, FilterType::Triangle);
    let mut glow = imageops::blur(&small, 8.75);
    let mut glow = imageops::crop(&mut glow, 8, 20, 78, 35).to_image();
    for (_, y, p) in glow.enumerate_pixels_mut() {
        let [r, g, b, _] = p.0.map(f32::from);
        let gray = 0.213 * r + 0.715 * g + 0.072 * b;
        for c in &mut p.0[..3] {
            *c = (f32::from(*c) * 1.5 - gray * 0.5) as u8;
        }
        p.0[3] = (255. * (1. - y as f32 / 34.).powf(0.8)) as u8;
    }
    Some(Artwork {
        cover,
        glow: render(glow),
    })
}

pub fn fetch(url: String) -> Result<Release> {
    let out = command()?
        .args(["--preview", "--max-tries=1", &url])
        .output()?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr);
        return Err(Error::Child(
            msg.lines()
                .nth(1)
                .map_or("preview failed", |m| m)
                .chars()
                .take(240)
                .collect(),
        ));
    }
    let mut data = out.stdout.as_slice();
    let mut line = || -> Result<String> {
        let mut s = String::new();
        if data.read_line(&mut s)? == 0 {
            return Err(Error::Invalid("missing preview data"));
        }
        Ok(s.trim().to_owned())
    };
    let title = line()?;
    let artist = line()?;
    let count = line()?
        .parse::<usize>()
        .map_err(|_| Error::Invalid("invalid track count"))?;
    if count > 1024 {
        return Err(Error::Invalid("too many tracks"));
    }
    let tracks = (0..count).map(|_| line()).collect::<Result<_>>()?;
    Ok(Release {
        title,
        artist,
        tracks,
        art: artwork(data),
    })
}

#[test]
fn glow_depends_on_cover() {
    use image::{ImageFormat, Rgba};
    fn sample(color: [u8; 4]) -> Arc<RenderImage> {
        let img = RgbaImage::from_pixel(32, 32, Rgba(color));
        let mut buf = Cursor::new(Vec::new());
        img.write_to(&mut buf, ImageFormat::Png).unwrap();
        artwork(buf.get_ref()).unwrap().glow
    }
    let a = sample([255, 0, 0, 255]);
    let b = sample([0, 0, 255, 255]);
    assert_ne!(a.as_bytes(0), b.as_bytes(0));
    assert!(artwork(b"not an image").is_none());
}
