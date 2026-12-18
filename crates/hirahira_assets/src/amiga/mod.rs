//! Gli asset dell'Amiga 1200 AGA: `hirahira-assets amiga <art> <uscita>`.
//!
//! Lo schermo è un Intuition PAL lowres, 320 × 256 a 256 colori ([`palette`]). Lo strumento
//! scrive in `<uscita>`:
//!
//! - `<dipinto>.iff`: ogni dipinto di `<art>/backgrounds`, intero in 16:9 tra due bande, a 192
//!   colori suoi più i 64 fissi ([`backdrop`]);
//! - `blossoms-<lato>-<stagione>.iff` e `.planes`: i fiori del giardino giapponese, dai modelli di
//!   `<art>/amiga`, in celle di 20 e di 16 pixel, sui colori fissi e con la maschera
//!   ([`blossoms`], [`planar`]);
//! - `font-<misura>.iff`, `.planes` e `.metrics`: EB Garamond in due misure ([`font`]).
//!
//! Gli ILBM ([`ilbm`]) si leggono con `datatypes.library`. Tutto è deterministico: gli stessi
//! file in ingresso danno gli stessi byte.

pub mod backdrop;
pub mod blossoms;
pub mod colour;
pub mod dither;
pub mod font;
pub mod ilbm;
pub mod palette;
pub mod planar;
pub mod quantize;

use std::fmt;
use std::path::{Path, PathBuf};

use hirahira_garden::JAPANESE_GARDEN;
use image::ImageError;

use self::blossoms::{Shrunk, shrink};
use self::colour::Rgb;
use self::planar::Sheet;

/// I lati delle celle dei fiori: 20 pixel, quelli del campo; 16, per un campo alto quanto il
/// dipinto.
pub const BLOSSOM_SIZES: [u16; 2] = [20, 16];
/// Le misure del font, in pixel per em.
pub const FONT_SIZES: [u16; 2] = [12, 18];

/// Un errore nel preparare gli asset dell'Amiga.
#[derive(Debug)]
pub enum Error {
    /// Un file o una cartella non si legge o non si scrive.
    Io(PathBuf, std::io::Error),
    /// Un'immagine non si decodifica.
    Image(PathBuf, ImageError),
    /// Un modello non è come deve essere.
    Data(PathBuf, &'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(path, source) => write!(formatter, "{}: {source}", path.display()),
            Self::Image(path, source) => write!(formatter, "{}: {source}", path.display()),
            Self::Data(path, problem) => write!(formatter, "{}: {problem}", path.display()),
        }
    }
}

impl std::error::Error for Error {}

/// I nomi delle stagioni del giardino giapponese, come nei file: `spring`, `summer`...
#[must_use]
pub fn seasons() -> Vec<String> {
    JAPANESE_GARDEN.seasons.iter().map(|season| season.name.to_lowercase()).collect()
}

/// I modelli dei fiori di tutte le stagioni, ridotti a ogni lato di [`BLOSSOM_SIZES`].
///
/// # Errors
///
/// Un modello manca o non è come deve essere.
pub fn blossom_masters(art: &Path) -> Result<Vec<(String, u16, Shrunk)>, Error> {
    let mut shrunk = Vec::new();
    for season in seasons() {
        let path = art.join("amiga").join(format!("blossoms-{season}.png"));
        let master = image::open(&path).map_err(|source| Error::Image(path.clone(), source))?.into_rgba8();
        for size in BLOSSOM_SIZES {
            let cells = shrink(&master, size).map_err(|problem| Error::Data(path.clone(), problem))?;
            shrunk.push((season.clone(), size, cells));
        }
    }
    Ok(shrunk)
}

/// I 64 colori fissi, con i colori dei fiori rifiniti sui pixel dei modelli a 20 pixel.
#[must_use]
pub fn fixed_palette(masters: &[(String, u16, Shrunk)]) -> Vec<Rgb> {
    let samples: Vec<_> = masters
        .iter()
        .filter(|(_, size, _)| *size == BLOSSOM_SIZES[0])
        .flat_map(|(_, _, cells)| cells.samples())
        .collect();
    palette::fixed(&quantize::refine(&samples, palette::flower_seeds(), backdrop::ROUNDS))
}

/// I dipinti di `<art>/backgrounds`, in ordine di nome.
///
/// # Errors
///
/// La cartella non si legge.
pub fn paintings(art: &Path) -> Result<Vec<PathBuf>, Error> {
    let folder = art.join("backgrounds");
    let entries = std::fs::read_dir(&folder).map_err(|source| Error::Io(folder.clone(), source))?;
    let mut paintings: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "jpeg"))
        .collect();
    paintings.sort();
    Ok(paintings)
}

/// Legge dipinti e modelli da `art` e scrive gli asset dell'Amiga in `out`.
///
/// # Errors
///
/// Un file manca, non si decodifica o non si scrive.
pub fn build(art: &Path, out: &Path) -> Result<(), Error> {
    std::fs::create_dir_all(out).map_err(|source| Error::Io(out.into(), source))?;
    let masters = blossom_masters(art)?;
    let fixed = fixed_palette(&masters);
    for path in paintings(art)? {
        let painting = image::open(&path).map_err(|source| Error::Image(path.clone(), source))?.into_rgb8();
        let picture = backdrop::backdrop(&painting, &fixed, backdrop::DITHER);
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        write(&out.join(format!("{name}.iff")), &ilbm::encode(&picture))?;
    }
    for (season, size, cells) in &masters {
        sheet(out, &format!("blossoms-{size}-{season}"), &cells.sheet(&fixed), &fixed)?;
    }
    for size in FONT_SIZES {
        let master = art.join("amiga").join(format!("font-{size}.png"));
        let coverage =
            image::open(&master).map_err(|source| Error::Image(master.clone(), source))?.into_luma8();
        let letters = font::sheet(&coverage).map_err(|problem| Error::Data(master.clone(), problem))?;
        let text = art.join("amiga").join(format!("font-{size}.txt"));
        let content = std::fs::read_to_string(&text).map_err(|source| Error::Io(text.clone(), source))?;
        let metrics = font::metrics(&content).map_err(|problem| Error::Data(text.clone(), problem))?;
        let name = format!("font-{size}");
        sheet(out, &name, &letters, &fixed)?;
        write(&out.join(format!("{name}.metrics")), &font::encode(&metrics, &letters))?;
    }
    Ok(())
}

/// Scrive una tavola come ILBM e come piani con la maschera.
fn sheet(out: &Path, name: &str, sheet: &Sheet, fixed: &[Rgb]) -> Result<(), Error> {
    write(&out.join(format!("{name}.iff")), &ilbm::encode(&sheet.picture(fixed)))?;
    write(&out.join(format!("{name}.planes")), &sheet.encode())
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    std::fs::write(path, bytes).map_err(|source| Error::Io(path.into(), source))
}
