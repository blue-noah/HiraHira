//! Prepares the game's backgrounds from the paintings (ADR 0007): scales them down to
//! [`BACKGROUND_WIDTH`] × [`BACKGROUND_HEIGHT`] and saves them in QOI, which the game decodes by
//! itself. Everything else is vector and drawn by the code (ADR 0010).
//!
//! Also prepares the assets of the Amiga 1200 AGA: paintings, blossoms and font in indexed colours, in
//! IFF ILBM and in raw planes ([`amiga`]).
//!
//! And the assets of the MSX2++ proof of concept on the V9968: the painting on SCREEN 8 with the
//! extended palette, the blossoms and the texts for the command engine, the sprites of mode 3
//! and the measures of the colours ([`msx`]).
//!
//! And what the website needs from the game: its data and the blossoms as SVG ([`site`]).

pub mod amiga;
pub mod msx;
pub mod site;

use std::fmt;
use std::path::{Path, PathBuf};

use image::imageops::{self, FilterType};
use image::{ImageError, RgbImage, RgbaImage};

/// The backgrounds, one per season of each arena in the catalogue, with the name the catalogue gives
/// them (ADR 0022): a new arena brings its own without changing the tool.
pub fn backgrounds() -> impl Iterator<Item = &'static str> {
    hirahira_garden::Season::all().map(|season| season.set().backdrop.file)
}
/// The width of the backgrounds, in pixels.
pub const BACKGROUND_WIDTH: u32 = 1280;
/// The height of the backgrounds, in pixels.
pub const BACKGROUND_HEIGHT: u32 = 720;

/// An error while preparing the assets.
#[derive(Debug)]
pub struct Error {
    path: PathBuf,
    source: ImageError,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path.display(), self.source)
    }
}

impl std::error::Error for Error {}

/// Reads the backgrounds from `art/backgrounds` and writes them to `out`.
///
/// # Errors
///
/// A file is missing, cannot be decoded or cannot be written.
pub fn build(art: &Path, out: &Path) -> Result<(), Error> {
    std::fs::create_dir_all(out).map_err(|source| Error { path: out.into(), source: source.into() })?;
    for name in backgrounds() {
        let background = read(&art.join("backgrounds").join(format!("{name}.jpeg")))?;
        write(&self::background(&background), &out.join(format!("{name}.qoi")))?;
    }
    Ok(())
}

/// The background scaled down to the game's size.
#[must_use]
pub fn background(image: &RgbImage) -> RgbaImage {
    let rgba = image::DynamicImage::ImageRgb8(image.clone()).into_rgba8();
    imageops::resize(&rgba, BACKGROUND_WIDTH, BACKGROUND_HEIGHT, FilterType::Lanczos3)
}

fn read(path: &Path) -> Result<RgbImage, Error> {
    image::open(path)
        .map(image::DynamicImage::into_rgb8)
        .map_err(|source| Error { path: path.into(), source })
}

fn write(image: &RgbaImage, path: &Path) -> Result<(), Error> {
    image.save(path).map_err(|source| Error { path: path.into(), source })
}
