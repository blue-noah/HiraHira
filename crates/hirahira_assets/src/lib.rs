//! Prepara gli asset del gioco dalle tavole generate (ADR 0007).
//!
//! Ogni tavola ha 5 colonne e 2 righe di sprite su sfondo blu. L'atlante mette le righe delle
//! tavole una sotto l'altra, nell'ordine di [`SHEETS`], in tessere quadrate di [`TILE`] pixel,
//! con alfa premoltiplicato. Gli sfondi vengono ridotti a [`BACKGROUND_WIDTH`] ×
//! [`BACKGROUND_HEIGHT`]. Tutto è salvato in QOI, che il gioco decodifica da sé.

mod key;
mod sheet;

use std::fmt;
use std::path::{Path, PathBuf};

use image::imageops::{self, FilterType};
use image::{ImageError, RgbImage, RgbaImage};

pub use key::key;
pub use sheet::{COLUMNS, ROWS, tile};

/// Le tavole, nell'ordine delle righe dell'atlante.
pub const SHEETS: [&str; 6] = [
    "blossom-sakura",
    "blossom-camellia",
    "blossom-wisteria",
    "blossom-forsythia",
    "blossom-jade",
    "shared-frost-sparkle-wind-petals",
];
/// Gli sfondi, uno per stagione.
pub const BACKGROUNDS: [&str; 4] = ["garden-spring", "garden-summer", "garden-autumn", "garden-winter"];
/// Il lato di una tessera dell'atlante, in pixel.
pub const TILE: u32 = 192;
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

/// Legge le tavole e gli sfondi da `art` e scrive `atlas.qoi` e gli sfondi in `out`.
///
/// # Errors
///
/// Un file manca, non si decodifica o non si scrive.
pub fn build(art: &Path, out: &Path) -> Result<(), Error> {
    let sheets = SHEETS
        .iter()
        .map(|name| read(&art.join("sprites").join(format!("{name}.jpeg"))))
        .collect::<Result<Vec<_>, _>>()?;
    std::fs::create_dir_all(out).map_err(|source| Error { path: out.into(), source: source.into() })?;
    write(&atlas(&sheets), &out.join("atlas.qoi"))?;
    for name in BACKGROUNDS {
        let background = read(&art.join("backgrounds").join(format!("{name}.jpeg")))?;
        write(&self::background(&background), &out.join(format!("{name}.qoi")))?;
    }
    Ok(())
}

/// L'atlante: per ogni tavola, le sue due righe di tessere.
#[must_use]
pub fn atlas(sheets: &[RgbImage]) -> RgbaImage {
    let rows = u32::try_from(sheets.len()).unwrap_or(0) * ROWS;
    let mut atlas = RgbaImage::new(COLUMNS * TILE, rows * TILE);
    for (index, sheet) in (0..).zip(sheets) {
        let keyed = key(sheet);
        let span = sheet::span(&keyed);
        for row in 0..ROWS {
            for column in 0..COLUMNS {
                let tile = tile(&keyed, column, row, span, TILE);
                imageops::replace(
                    &mut atlas,
                    &tile,
                    i64::from(column * TILE),
                    i64::from((index * ROWS + row) * TILE),
                );
            }
        }
    }
    atlas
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
