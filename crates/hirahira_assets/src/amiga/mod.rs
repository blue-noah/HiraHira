//! The Amiga 1200 AGA assets: `hirahira-assets amiga <art> <out>`.
//!
//! The screen is PAL hires interlaced, 640 × 512 with 6 planes and 64 colours, and the copper
//! reloads 32 of them in bands ([`palette`], [`copper`]); it is laid out as [`layout`] says. The
//! tool writes in `<out>`:
//!
//! - `<painting>.hhp`: each painting of `<art>/backgrounds`, full screen, with the veil under the
//!   field and the kakejiku and the ema on top, quantized together on the copper colours, in
//!   packed chunky ([`backdrop`], [`mount`], [`copper`], [`pack`]). Colours 3–23 are the flowers
//!   of the painting's season (`garden-autumn` → autumn; the first season if the name does not
//!   name one). If `<art>/amiga` has `<painting>.png` or `<painting>.jpeg`, for example a version
//!   already in 4:3, that one is used; `<art>/amiga/crop.txt` shifts the crop of a painting
//!   ([`backdrop::shifts`]);
//! - `blossoms-<season>.hhs`: the flowers of the Japanese garden, from the full-quality masters of
//!   `<art>/amiga/masters` ([`masters`]) reduced straight to the 40-pixel cell ([`resample`]), on
//!   the season's colours 0–23, with the outline and the frost ([`blossoms`], [`planar`]);
//! - `blossoms-<season>.hhc`: the cells of the same sheet that the game draws, each on its palette
//!   of 16 and in nibbles, 30 KB instead of 66 once unpacked ([`blossoms::drawn_cells`],
//!   [`planar::Sheet::cells`]): the game keeps them in Chip RAM, and the `.hhs` stays the readable
//!   sheet of the tools and the tests;
//! - `cells/blossoms-<season>.png`: the same cells before the choice of colours, at full colour
//!   with the mask ([`blossoms::Cells`]), and below them the sway frames: the intermediate step from
//!   which other colours can be chosen, for example the banks of each flower;
//! - `sprites-<season>.hhb`: the same flowers for the sprites, read from the cells of `cells/`,
//!   each with its bank of 15 24-bit colours and the planar frames, packed ([`banks`]);
//! - `extras.hhx`: the extras of the optional second disk, `HiraHira.ext` on the disk
//!   `HiraHiraExtra`, with a table of contents by season and kind of section ([`extras`]): today the
//!   sway frames of the falling pair, in the banks of the `.hhb` ([`banks::sway`]);
//! - `sounds.hha`: the music, the effects, the ambience and their instruments, played by Paula
//!   ([`sounds`]), and the loader's theme: on the first disk, next to the executable, the first file
//!   the game reads;
//! - `loader.hhl`: the pictures, the shapes and the ensō of the loader, Hana-fubuki ([`loader`]),
//!   with the Latin text drawn by the fonts' rasteriser ([`font`]) and the Japanese from the
//!   outlines of `assets/fonts/loader-glyphs.txt` ([`outline`]);
//! - `digits.hhs` and `.metrics`: the brushed score digits ([`digits`]);
//! - `font-<size>.planes` and `.metrics`: EB Garamond in two sizes, filled from the variable font
//!   at the weight of each size ([`font`]);
//! - `service.hhe`: the words and digits of the service ema, the debug tablet ([`service`]).
//!
//! Everything is deterministic: the same input files give the same bytes.

pub mod backdrop;
pub mod banks;
pub mod blossoms;
pub mod colour;
pub mod copper;
pub mod crunch;
pub mod digits;
pub mod extras;
pub mod font;
pub mod layout;
pub mod loader;
pub mod masters;
pub mod mount;
pub mod outline;
pub mod pack;
pub mod palette;
pub mod planar;
pub mod quantize;
pub mod resample;
pub mod service;
pub mod sounds;

use std::fmt;
use std::path::{Path, PathBuf};

use hirahira_garden::{Dress, JAPANESE_GARDEN, Season};
use image::{ImageError, RgbImage};

use self::blossoms::{Backing, Cells};
use self::colour::{Lab, Rgb, lab, rgb_of};
use self::masters::{Frost, Masters};
use self::resample::Filter;

/// The side of the flower cells: 40 pixels, the side of a flower in the field ([`layout::FLOWER`]).
pub const BLOSSOM_CELL: u16 = layout::FLOWER.cast_unsigned();
/// The font sizes, in pixels per em.
pub const FONT_SIZES: [u16; 2] = [14, 18];

/// An error while preparing the Amiga assets.
#[derive(Debug)]
pub enum Error {
    /// A file or a folder cannot be read or written.
    Io(PathBuf, std::io::Error),
    /// An image does not decode.
    Image(PathBuf, ImageError),
    /// A master or a text is not as it should be.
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

/// The names of the Japanese garden's seasons, as in the files: `spring`, `summer`...
#[must_use]
pub fn seasons() -> Vec<String> {
    JAPANESE_GARDEN.seasons.iter().map(|season| season.name.to_lowercase()).collect()
}

/// The filter the flower masters are reduced to the cell with: the exact area with a quarter of
/// unsharp mask, the best in the measures of the quality campaign (`docs/plans/amiga-quality.md`).
/// The frost has its own ([`Frost::filter`]).
pub const BLOSSOM_FILTER: Filter = Filter::Sharpened(0.25);

/// The options of the `amiga` command.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Which frost goes into the flower sheets.
    pub frost: Frost,
}

impl Options {
    /// The options from the arguments after the folders: nothing, or `--frost retouched` or
    /// `--frost simple`.
    ///
    /// # Errors
    ///
    /// An unknown argument.
    pub fn parse(arguments: &[String]) -> Result<Self, &'static str> {
        match arguments {
            [] => Ok(Self::default()),
            [flag, name] if flag == "--frost" => {
                Frost::named(name).map(|frost| Self { frost }).ok_or("--frost wants retouched or simple")
            }
            _ => Err("the only option is --frost retouched|simple"),
        }
    }
}

/// The full-colour cells of each season from the masters `masters` (those of
/// [`masters_folder`]), over the season's background `backings` (in the order of [`seasons`]),
/// with the frost `frost`.
///
/// # Errors
///
/// A master is missing or is not as it should be.
pub fn blossom_cells(
    masters: &Masters,
    backings: &[Backing],
    frost: Frost,
) -> Result<Vec<(String, Cells)>, Error> {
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

/// The folder of the flower masters: `<art>/amiga/masters`.
#[must_use]
pub fn masters_folder(art: &Path) -> PathBuf {
    art.join("amiga").join("masters")
}

/// The fixed colours 0–23 of each season, in the order of `cells`: ink and paper, then the 21
/// flower colours, ice included ([`palette::season_flowers`]), chosen on the season's full-colour
/// cells.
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

/// The place of the season of painting `name` among the garden's seasons: the one the name ends
/// with, or the first.
#[must_use]
pub fn season_of(name: &str) -> usize {
    seasons().iter().position(|season| name.ends_with(&format!("-{season}"))).unwrap_or(0)
}

/// The dress of the catalogue season that has the painting `name`; that of the garden's first
/// season if the painting is not in the catalogue.
#[must_use]
pub fn dress(name: &str) -> Dress {
    Season::all()
        .find(|season| season.set().backdrop.file == name)
        .map_or_else(palette::first_dress, |season| season.set().dress)
}

/// The painting `name` to use on the Amiga: the version in `<art>/amiga` if there is one, in PNG
/// or JPEG, otherwise `path`.
///
/// # Errors
///
/// The painting cannot be read.
pub fn painting(art: &Path, name: &str, path: &Path) -> Result<RgbImage, Error> {
    let own = ["png", "jpeg"].map(|extension| art.join("amiga").join(format!("{name}.{extension}")));
    let chosen = own.iter().find(|candidate| candidate.exists()).map_or(path, PathBuf::as_path);
    Ok(image::open(chosen).map_err(|source| Error::Image(chosen.into(), source))?.into_rgb8())
}

/// The crop shifts from `<art>/amiga/crop.txt`, if it is there.
///
/// # Errors
///
/// The file is there but cannot be read.
pub fn shifts(art: &Path) -> Result<Vec<(String, f32)>, Error> {
    let path = art.join("amiga").join("crop.txt");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&path).map_err(|source| Error::Io(path.clone(), source))?;
    backdrop::shifts(&text).map_err(|problem| Error::Data(path, problem))
}

/// The paintings of `<art>/backgrounds`, in name order.
///
/// # Errors
///
/// The folder cannot be read.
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

/// Reads paintings and masters from `art` and writes the Amiga assets in `out`, with the options
/// `options`.
///
/// # Errors
///
/// A file is missing, does not decode or cannot be written.
pub fn build(art: &Path, out: &Path, options: Options) -> Result<(), Error> {
    std::fs::create_dir_all(out.join("cells")).map_err(|source| Error::Io(out.into(), source))?;
    // The reduced and veiled paintings, before the flowers: the veiled field is the flowers' background.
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
    let masters = Masters::open(&masters_folder(art))?;
    let cells = blossom_cells(&masters, &backings, options.frost)?;
    let sway = &masters.manifest.sway;
    let statics = statics(&cells);
    let mut sections = Vec::new();
    for (index, ((season, cells), statics)) in (0..).zip(cells.iter().zip(&statics)) {
        let colours: Vec<Lab> = statics.iter().map(|colour| lab(*colour)).collect();
        let image = cells.image();
        // The sprite banks from the cells as they are in the intermediate file, at 8 bits.
        let read = Cells::from_image(&image, BLOSSOM_CELL);
        let banked: Vec<_> = banks::flowers(read.as_ref().unwrap_or(cells)).iter().map(banks::bank).collect();
        let path = out.join("cells").join(format!("blossoms-{season}.png"));
        image.save(&path).map_err(|source| Error::Image(path.clone(), source))?;
        let side = usize::from(BLOSSOM_CELL);
        let sprites = banks::encode(&banked, side);
        sections.push(extras::Section {
            season: index,
            kind: extras::SWAY,
            base: extras::fingerprint(&sprites),
            bytes: banks::sway(&banked, side, sway),
        });
        let sheet = cells.sheet(&colours);
        let files = [
            (format!("blossoms-{season}.hhs"), sheet.chunky()),
            (format!("blossoms-{season}.hhc"), sheet.cells(&blossoms::drawn_cells())),
            (format!("sprites-{season}.hhb"), sprites),
        ];
        for (name, bytes) in files {
            write(&out.join(name), &bytes)?;
        }
    }
    write(&out.join("sounds.hha"), &sounds::sounds().file)?;
    write(&out.join("extras.hhx"), &extras::encode(&sections))?;
    write_loader(&out.join("loader.hhl"), loader::GLYPHS)?;
    let height = layout::DIGIT_HEIGHT.cast_unsigned();
    let numbers = digits::sheet(height);
    write(&out.join("digits.hhs"), &numbers.chunky())?;
    write(&out.join("digits.metrics"), &digits::encode(&numbers, height))?;
    for size in FONT_SIZES {
        let glyphs = font::glyphs(&font::Font::garamond(font::Style::new(size)));
        let letters = font::sheet(&glyphs, font::SCREEN_TONES);
        write(&out.join(format!("font-{size}.planes")), &letters.encode())?;
        write(&out.join(format!("font-{size}.metrics")), &font::encode(&glyphs.metrics, &letters))?;
    }
    write(&out.join("service.hhe"), &service::encode(&service::pieces()))?;
    // The paintings last: the quantization is the longest work.
    for (name, screen, dress) in &screens {
        let painting = backdrop::quantized(screen, dress, statics[season_of(name)].clone());
        write(&out.join(format!("{name}.hhp")), &painting.encode())?;
    }
    Ok(())
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    std::fs::write(path, bytes).map_err(|source| Error::Io(path.into(), source))
}

/// `loader.hhl` at `path`, from the outlines in `glyphs` ([`loader::file`]).
fn write_loader(path: &Path, glyphs: &str) -> Result<(), Error> {
    let bytes = loader::file(glyphs)
        .map_err(|problem| Error::Data("assets/fonts/loader-glyphs.txt".into(), problem))?;
    write(path, &bytes)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_loader_is_written_from_its_outlines() {
        let path = std::env::temp_dir().join(format!("hirahira-loader-{}.hhl", std::process::id()));
        super::write_loader(&path, super::loader::GLYPHS).unwrap();
        assert!(std::fs::read(&path).unwrap().starts_with(b"HHLD"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn broken_outlines_name_their_file() {
        let problem = super::write_loader(std::path::Path::new("unused"), "face").unwrap_err().to_string();
        assert_eq!(problem, "assets/fonts/loader-glyphs.txt: invalid line");
    }
}
