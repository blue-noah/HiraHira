//! Gli asset dell'Amiga 1200 AGA: `hirahira-assets amiga <art> <uscita>`.
//!
//! Lo schermo è hires interlacciato PAL, 640 × 512 a 6 piani e 64 colori, e il copper ne
//! ricarica 32 a fasce ([`palette`], [`copper`]); è disposto come dice [`layout`]. Lo strumento
//! scrive in `<uscita>`:
//!
//! - `<dipinto>.hhp`: ogni dipinto di `<art>/backgrounds`, a tutto schermo, con il velo sotto il
//!   campo e sopra il kakejiku e l'ema, quantizzati insieme sui colori del copper, in chunky
//!   compresso ([`backdrop`], [`mount`], [`copper`], [`pack`]). I colori 3–23 sono i fiori della
//!   stagione del dipinto (`garden-autumn` → autunno; la prima stagione se il nome non ne dice
//!   una). Se in `<art>/amiga` c'è `<dipinto>.png` o `<dipinto>.jpeg`, per esempio una versione
//!   già in 4:3, si usa quella; `<art>/amiga/crop.txt` sposta il taglio di un dipinto
//!   ([`backdrop::shifts`]);
//! - `blossoms-<stagione>.hhs`: i fiori del giardino giapponese, dai modelli di `<art>/amiga`, in
//!   celle di 40 pixel, sui colori 0–23 della stagione, con il contorno e la brina ([`blossoms`],
//!   [`planar`]);
//! - `sprites-<stagione>.hhb`: gli stessi fiori per gli sprite, ognuno con il suo banco di 15
//!   colori a 24 bit e i fotogrammi a piani, compressi ([`banks`]);
//! - `digits.hhs` e `.metrics`: le cifre del punteggio, a pennello ([`digits`]);
//! - `font-<misura>.planes` e `.metrics`: EB Garamond in due misure ([`font`]).
//!
//! Tutto è deterministico: gli stessi file in ingresso danno gli stessi byte.

pub mod backdrop;
pub mod banks;
pub mod blossoms;
pub mod colour;
pub mod copper;
pub mod digits;
pub mod font;
pub mod layout;
pub mod mount;
pub mod pack;
pub mod palette;
pub mod planar;
pub mod quantize;

use std::fmt;
use std::path::{Path, PathBuf};

use hirahira_garden::{Dress, JAPANESE_GARDEN, Season};
use image::{ImageError, RgbImage};

use self::blossoms::{Shrunk, shrink};
use self::colour::{Lab, Rgb, lab, rgb_of};

/// Il lato delle celle dei fiori: 40 pixel, come le celle del campo ([`layout::CELL`]).
pub const BLOSSOM_CELL: u16 = layout::CELL.cast_unsigned();
/// Le misure del font, in pixel per em.
pub const FONT_SIZES: [u16; 2] = [12, 18];

/// Un errore nel preparare gli asset dell'Amiga.
#[derive(Debug)]
pub enum Error {
    /// Un file o una cartella non si legge o non si scrive.
    Io(PathBuf, std::io::Error),
    /// Un'immagine non si decodifica.
    Image(PathBuf, ImageError),
    /// Un modello o un testo non è come deve essere.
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

/// I modelli dei fiori di tutte le stagioni, ridotti a celle di [`BLOSSOM_CELL`] pixel.
///
/// # Errors
///
/// Un modello manca o non è come deve essere.
pub fn blossom_masters(art: &Path) -> Result<Vec<(String, Shrunk)>, Error> {
    let mut shrunk = Vec::new();
    for season in seasons() {
        let path = art.join("amiga").join(format!("blossoms-{season}.png"));
        let master = image::open(&path).map_err(|source| Error::Image(path.clone(), source))?.into_rgba8();
        let cells = shrink(&master, BLOSSOM_CELL).map_err(|problem| Error::Data(path.clone(), problem))?;
        shrunk.push((season, cells));
    }
    Ok(shrunk)
}

/// I colori fissi 0–23 di ogni stagione, nell'ordine di `masters`: inchiostro e carta, poi i 21
/// colori dei fiori, ghiaccio compreso ([`palette::season_flowers`]), scelti sui fotogrammi della
/// stagione.
#[must_use]
pub fn statics(masters: &[(String, Shrunk)]) -> Vec<Vec<Rgb>> {
    masters
        .iter()
        .map(|(_, cells)| {
            let flowers = palette::season_flowers(&cells.samples());
            palette::screen_inks().into_iter().chain(flowers.into_iter().map(rgb_of)).collect()
        })
        .collect()
}

/// Il posto della stagione del dipinto `name` tra le stagioni del giardino: quella con cui il nome
/// finisce, o la prima.
#[must_use]
pub fn season_of(name: &str) -> usize {
    seasons().iter().position(|season| name.ends_with(&format!("-{season}"))).unwrap_or(0)
}

/// Il vestito della stagione del catalogo che ha il dipinto `name`; quello della prima stagione
/// del giardino se il dipinto non è nel catalogo.
#[must_use]
pub fn dress(name: &str) -> Dress {
    Season::all()
        .find(|season| season.set().backdrop.file == name)
        .map_or_else(palette::first_dress, |season| season.set().dress)
}

/// Il dipinto `name` da usare sull'Amiga: la versione di `<art>/amiga` se c'è, in PNG o JPEG,
/// altrimenti `path`.
///
/// # Errors
///
/// Il dipinto non si legge.
pub fn painting(art: &Path, name: &str, path: &Path) -> Result<RgbImage, Error> {
    let own = ["png", "jpeg"].map(|extension| art.join("amiga").join(format!("{name}.{extension}")));
    let chosen = own.iter().find(|candidate| candidate.exists()).map_or(path, PathBuf::as_path);
    Ok(image::open(chosen).map_err(|source| Error::Image(chosen.into(), source))?.into_rgb8())
}

/// Gli spostamenti del taglio da `<art>/amiga/crop.txt`, se c'è.
///
/// # Errors
///
/// Il file c'è ma non si legge.
pub fn shifts(art: &Path) -> Result<Vec<(String, f32)>, Error> {
    let path = art.join("amiga").join("crop.txt");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&path).map_err(|source| Error::Io(path.clone(), source))?;
    backdrop::shifts(&text).map_err(|problem| Error::Data(path, problem))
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
    let statics = statics(&masters);
    // La brina è uguale in tutti i modelli: si prende dal primo.
    let frost = blossoms::retouch(&masters[0].1.frost(), BLOSSOM_CELL);
    for ((season, cells), statics) in masters.iter().zip(&statics) {
        let colours: Vec<Lab> = statics.iter().map(|colour| lab(*colour)).collect();
        let banked: Vec<_> = banks::flowers(cells, &frost).iter().map(banks::bank).collect();
        let files = [
            (format!("blossoms-{season}.hhs"), cells.sheet(&frost, &colours).chunky()),
            (format!("sprites-{season}.hhb"), banks::encode(&banked, usize::from(BLOSSOM_CELL))),
        ];
        for (name, bytes) in files {
            write(&out.join(name), &bytes)?;
        }
    }
    let height = layout::DIGIT_HEIGHT.cast_unsigned();
    let numbers = digits::sheet(height);
    write(&out.join("digits.hhs"), &numbers.chunky())?;
    write(&out.join("digits.metrics"), &digits::encode(&numbers, height))?;
    for size in FONT_SIZES {
        let master = art.join("amiga").join(format!("font-{size}.png"));
        let coverage =
            image::open(&master).map_err(|source| Error::Image(master.clone(), source))?.into_luma8();
        let letters = font::sheet(&coverage).map_err(|problem| Error::Data(master.clone(), problem))?;
        let text = art.join("amiga").join(format!("font-{size}.txt"));
        let content = std::fs::read_to_string(&text).map_err(|source| Error::Io(text.clone(), source))?;
        let metrics = font::metrics(&content).map_err(|problem| Error::Data(text.clone(), problem))?;
        write(&out.join(format!("font-{size}.planes")), &letters.encode())?;
        write(&out.join(format!("font-{size}.metrics")), &font::encode(&metrics, &letters))?;
    }
    // I dipinti per ultimi: sono il lavoro più lungo.
    let shifts = shifts(art)?;
    for path in paintings(art)? {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let image = painting(art, &name, &path)?;
        let shift = shifts.iter().find(|(painting, _)| *painting == name).map_or(0.0, |(_, shift)| *shift);
        let painting = backdrop::backdrop(&image, shift, &dress(&name), statics[season_of(&name)].clone());
        write(&out.join(format!("{name}.hhp")), &painting.encode())?;
    }
    Ok(())
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    std::fs::write(path, bytes).map_err(|source| Error::Io(path.into(), source))
}
