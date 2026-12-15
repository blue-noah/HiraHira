//! Prepara gli sfondi del gioco dai dipinti (ADR 0007): li riduce a [`BACKGROUND_WIDTH`] ×
//! [`BACKGROUND_HEIGHT`] e li salva in QOI, che il gioco decodifica da sé. Tutto il resto è
//! vettoriale e disegnato dal codice (ADR 0010).
//!
//! Prepara anche gli asset dell'Amiga 1200 AGA: dipinti, fiori e font a colori indicizzati, in
//! IFF ILBM e in piani grezzi ([`amiga`]).

pub mod amiga;

use std::fmt;
use std::path::{Path, PathBuf};

use image::imageops::{self, FilterType};
use image::{ImageError, RgbImage, RgbaImage};

/// Gli sfondi, uno per stagione di ogni arena del catalogo, con il nome che dà loro il catalogo
/// (ADR 0022): un'arena nuova porta i suoi senza cambiare lo strumento.
pub fn backgrounds() -> impl Iterator<Item = &'static str> {
    hirahira_garden::Season::all().map(|season| season.set().backdrop.file)
}
/// La larghezza degli sfondi, in pixel.
pub const BACKGROUND_WIDTH: u32 = 1280;
/// L'altezza degli sfondi, in pixel.
pub const BACKGROUND_HEIGHT: u32 = 720;

/// Un errore nel preparare gli asset.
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

/// Legge gli sfondi da `art/backgrounds` e li scrive in `out`.
///
/// # Errors
///
/// Un file manca, non si decodifica o non si scrive.
pub fn build(art: &Path, out: &Path) -> Result<(), Error> {
    std::fs::create_dir_all(out).map_err(|source| Error { path: out.into(), source: source.into() })?;
    for name in backgrounds() {
        let background = read(&art.join("backgrounds").join(format!("{name}.jpeg")))?;
        write(&self::background(&background), &out.join(format!("{name}.qoi")))?;
    }
    Ok(())
}

/// Lo sfondo ridotto alla misura del gioco.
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
