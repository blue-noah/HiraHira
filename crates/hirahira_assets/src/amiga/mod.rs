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
//! - `blossoms-<stagione>.hhs`: i fiori del giardino giapponese, dai modelli in massima qualità di
//!   `<art>/amiga/masters` ([`masters`]) ridotti direttamente alla cella di 40 pixel
//!   ([`resample`]), sui colori 0–23 della stagione, con il contorno e la brina ([`blossoms`],
//!   [`planar`]);
//! - `cells/blossoms-<stagione>.png`: le stesse celle prima della scelta dei colori, a pieno colore
//!   con la maschera ([`blossoms::Cells`]): il passaggio intermedio da cui si possono scegliere
//!   altri colori, per esempio i banchi di ogni fiore;
//! - `sprites-<stagione>.hhb`: gli stessi fiori per gli sprite, letti dalle celle di `cells/`,
//!   ognuno con il suo banco di 15 colori a 24 bit e i fotogrammi a piani, compressi ([`banks`]);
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
pub mod masters;
pub mod mount;
pub mod pack;
pub mod palette;
pub mod planar;
pub mod quality;
pub mod quantize;
pub mod resample;

use std::fmt;
use std::path::{Path, PathBuf};

use hirahira_garden::{Dress, JAPANESE_GARDEN, Season};
use image::{ImageError, RgbImage};

use self::blossoms::{Backing, Cells};
use self::colour::{Lab, Rgb, lab, rgb_of};
use self::masters::{Frost, Masters};
use self::resample::Filter;

/// Il lato delle celle dei fiori: 40 pixel, il lato di un fiore nel campo ([`layout::FLOWER`]).
pub const BLOSSOM_CELL: u16 = layout::FLOWER.cast_unsigned();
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

/// Il filtro con cui i modelli dei fiori si riducono alla cella: l'area esatta con un quarto di
/// maschera di contrasto, il migliore nelle misure di `amiga_choice`. La brina ha il suo
/// ([`Frost::filter`]).
pub const BLOSSOM_FILTER: Filter = Filter::Sharpened(0.25);

/// Le scelte del comando `amiga`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Quale brina va nelle tavole dei fiori.
    pub frost: Frost,
}

impl Options {
    /// Le scelte dagli argomenti dopo le cartelle: niente, o `--frost retouched` o
    /// `--frost simple`.
    ///
    /// # Errors
    ///
    /// Un argomento che non si conosce.
    pub fn parse(arguments: &[String]) -> Result<Self, &'static str> {
        match arguments {
            [] => Ok(Self::default()),
            [flag, name] if flag == "--frost" => {
                Frost::named(name).map(|frost| Self { frost }).ok_or("--frost vuole retouched o simple")
            }
            _ => Err("l'unica scelta è --frost retouched|simple"),
        }
    }
}

/// Le celle a pieno colore di ogni stagione dai modelli di `<art>/amiga/masters`, sopra lo sfondo
/// della stagione `backings` (nell'ordine di [`seasons`]), con la brina `frost`.
///
/// # Errors
///
/// I modelli mancano o non sono come devono essere.
pub fn blossom_cells(art: &Path, backings: &[Backing], frost: Frost) -> Result<Vec<(String, Cells)>, Error> {
    let masters = Masters::open(&art.join("amiga").join("masters"))?;
    let shrunk = masters.shrink(BLOSSOM_CELL, BLOSSOM_FILTER, frost)?;
    let frost_cell = shrunk.first().map(|(_, cells)| cells.frost()).unwrap_or_default();
    let tones = match frost {
        Frost::Retouched => blossoms::retouch(&frost_cell, BLOSSOM_CELL),
        Frost::Simple => blossoms::plain_frost(&frost_cell),
    };
    Ok(shrunk
        .into_iter()
        .zip(backings)
        .map(|((season, cells), backing)| (season, cells.cells(&tones, backing)))
        .collect())
}

/// I colori fissi 0–23 di ogni stagione, nell'ordine di `cells`: inchiostro e carta, poi i 21
/// colori dei fiori, ghiaccio compreso ([`palette::season_flowers`]), scelti sulle celle a pieno
/// colore della stagione.
#[must_use]
pub fn statics(cells: &[(String, Cells)]) -> Vec<Vec<Rgb>> {
    cells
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

/// Legge dipinti e modelli da `art` e scrive gli asset dell'Amiga in `out`, con le scelte
/// `options`.
///
/// # Errors
///
/// Un file manca, non si decodifica o non si scrive.
pub fn build(art: &Path, out: &Path, options: Options) -> Result<(), Error> {
    std::fs::create_dir_all(out.join("cells")).map_err(|source| Error::Io(out.into(), source))?;
    // I dipinti ridotti e velati, prima dei fiori: il campo velato è lo sfondo dei fiori.
    let shifts = shifts(art)?;
    let mut screens = Vec::new();
    for path in paintings(art)? {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let image = painting(art, &name, &path)?;
        let shift = shifts.iter().find(|(painting, _)| *painting == name).map_or(0.0, |(_, shift)| *shift);
        let dress = dress(&name);
        screens.push((name, backdrop::screen(&image, shift, &dress), dress));
    }
    let backings: Vec<Backing> = seasons()
        .iter()
        .zip(JAPANESE_GARDEN.seasons)
        .map(|(season, set)| {
            screens
                .iter()
                .find(|(name, ..)| *name == format!("garden-{season}"))
                .map_or_else(|| Backing::plain(set.dress.veil), |(_, screen, _)| Backing::field(screen))
        })
        .collect();
    let cells = blossom_cells(art, &backings, options.frost)?;
    let statics = statics(&cells);
    for ((season, cells), statics) in cells.iter().zip(&statics) {
        let colours: Vec<Lab> = statics.iter().map(|colour| lab(*colour)).collect();
        let image = cells.image();
        // I banchi degli sprite dalle celle come sono nel file intermedio, a 8 bit.
        let read = Cells::from_image(&image, BLOSSOM_CELL);
        let banked: Vec<_> = banks::flowers(read.as_ref().unwrap_or(cells)).iter().map(banks::bank).collect();
        let path = out.join("cells").join(format!("blossoms-{season}.png"));
        image.save(&path).map_err(|source| Error::Image(path.clone(), source))?;
        let files = [
            (format!("blossoms-{season}.hhs"), cells.sheet(&colours).chunky()),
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
    // I dipinti per ultimi: la quantizzazione è il lavoro più lungo.
    for (name, screen, dress) in &screens {
        let painting = backdrop::quantized(screen, dress, statics[season_of(name)].clone());
        write(&out.join(format!("{name}.hhp")), &painting.encode())?;
    }
    Ok(())
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    std::fs::write(path, bytes).map_err(|source| Error::Io(path.into(), source))
}
