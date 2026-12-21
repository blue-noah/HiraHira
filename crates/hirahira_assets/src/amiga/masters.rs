//! The full-quality flower masters, the source of flowers and frost: the `amiga` example of
//! `hirahira_render` draws them in `<art>/amiga/masters`, and here they are read and reduced to the cell.
//!
//! The folder has a manifest, `masters.txt` ([`Manifest`]), and one square tile per file, round
//! (not squeezed for the PAL pixels), in 16-bit RGBA PNG in linear light with premultiplied
//! alpha:
//!
//! - `<season>/<frame>-<place>.png`: the six places in the six frames of the sheet (0 open,
//!   1 open by 2/3, 2 by 1/3, 3 bud, 4 turned by 30°, 5 by 60°) and then, from frame 6, in the
//!   sway frames: the open flower turned by each angle of the manifest's `sway` line, in order;
//! - `frost.png`: the bud with the frost, the same in every season;
//! - `frost-simple.png`: the simple frost, if it is chosen ([`Frost::Simple`]).
//!
//! A tile stands for a screen cell: its height goes into the 40 rows of the cell, its width into
//! 40 pixels that are 16/15 wide ([`mapping`]). So the reduction squeezes the flower by 15/16
//! horizontally in the same pass, along the screen's horizontal even in the turned frames.

use std::path::{Path, PathBuf};

use super::backdrop::PIXEL_ASPECT;
use super::blossoms::{FRAMES, SLOTS, Shrunk};
use super::resample::{Filter, Linear, Mapping, resample};
use super::{Error, seasons};

/// The name of the format, in the first useful line of `masters.txt`.
pub const FORMAT: &str = "hirahira-amiga-masters";
/// The version of the format that can be read: 2 has the sway frames.
pub const VERSION: u32 = 2;
/// The pixel encoding that can be read.
pub const PIXELS: &str = "png rgba16 linear premultiplied";
/// The name of the manifest in the masters folder.
pub const MANIFEST: &str = "masters.txt";

/// The manifest of the masters: the side of the tiles, how much larger they were drawn and the
/// angles of the sway frames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    /// The side of a tile, in pixels.
    pub tile: u32,
    /// How much larger it was drawn before being reduced to the tile.
    pub supersampling: u32,
    /// The sway frames, after the six of the sheet: how far each turns the open flower, in
    /// degrees, the same way as frames 4 and 5 (clockwise on the screen).
    pub sway: Vec<i16>,
}

impl Manifest {
    /// The manifest from the text of `masters.txt`: lines `<key> <value>`, with `#` for comments.
    /// `format`, `tile`, `supersampling`, `pixels` and `sway` are required; `sway` has the angles
    /// separated by spaces, and can have none.
    ///
    /// # Errors
    ///
    /// The format is not [`FORMAT`] at version [`VERSION`], the pixels are not [`PIXELS`], a
    /// measurement is missing or is not a positive number, or the sway angles are missing or are
    /// not whole degrees.
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        let value = |key: &str| {
            text.lines()
                .map(str::trim)
                .filter(|line| !line.starts_with('#'))
                .find_map(|line| {
                    line.strip_prefix(key).filter(|rest| rest.is_empty() || rest.starts_with(' '))
                })
                .map(str::trim)
        };
        if value("format") != Some(&format!("{FORMAT} {VERSION}")) {
            return Err("not the masters manifest at version 2: redo them with `make masters`");
        }
        if value("pixels") != Some(PIXELS) {
            return Err("the pixels are not 16-bit RGBA PNG in premultiplied linear light");
        }
        let number =
            |key: &str| value(key).and_then(|text| text.parse::<u32>().ok()).filter(|&value| value > 0);
        let (Some(tile), Some(supersampling)) = (number("tile"), number("supersampling")) else {
            return Err("the tile side or the supersampling is missing");
        };
        let sway = value("sway")
            .ok_or("the sway angles are missing")?
            .split_whitespace()
            .map(|angle| angle.parse::<i16>().map_err(|_| "a sway angle is not whole degrees"))
            .collect::<Result<_, _>>()?;
        Ok(Self { tile, supersampling, sway })
    }
}

/// Which frost goes into the sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Frost {
    /// The game's frost, `Image::Frost`, retouched so that it reads in a small cell
    /// ([`retouch`](super::blossoms::retouch)).
    #[default]
    Retouched,
    /// The simple frost, `FROST_SIMPLE` of the `amiga` example: a few flat tones, already those of
    /// the ice, and no retouching.
    Simple,
}

impl Frost {
    /// The filter its master is reduced to the cell with: the one that measures best for it
    /// (`docs/plans/amiga-quality.md`). The retouched frost loses least with Lanczos, the simple
    /// one, with flat tones, with the exact area and a little contrast.
    #[must_use]
    pub const fn filter(self) -> Filter {
        match self {
            Self::Retouched => Filter::Lanczos3,
            Self::Simple => Filter::Sharpened(0.25),
        }
    }

    /// The frost from a name: `retouched` or `simple`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "retouched" => Some(Self::Retouched),
            "simple" => Some(Self::Simple),
            _ => None,
        }
    }
}

/// The masters folder, with its manifest already read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Masters {
    folder: PathBuf,
    /// The manifest.
    pub manifest: Manifest,
}

impl Masters {
    /// Opens the masters folder `folder` and reads its manifest.
    ///
    /// # Errors
    ///
    /// The manifest is missing (the masters are not there: they are made with `make masters`) or
    /// is not valid.
    pub fn open(folder: &Path) -> Result<Self, Error> {
        let path = folder.join(MANIFEST);
        if !path.exists() {
            return Err(Error::Data(path, "the flower masters are missing: make them with `make masters`"));
        }
        let text = std::fs::read_to_string(&path).map_err(|source| Error::Io(path.clone(), source))?;
        let manifest = Manifest::parse(&text).map_err(|problem| Error::Data(path, problem))?;
        Ok(Self { folder: folder.to_path_buf(), manifest })
    }

    /// The path of the tile of place `slot` in frame `frame` of season `season`.
    #[must_use]
    pub fn blossom_path(&self, season: &str, frame: u16, slot: u16) -> PathBuf {
        self.folder.join(season).join(format!("{frame}-{slot}.png"))
    }

    /// The path of the tile of the chosen frost.
    #[must_use]
    pub fn frost_path(&self, frost: Frost) -> PathBuf {
        self.folder.join(match frost {
            Frost::Retouched => "frost.png",
            Frost::Simple => "frost-simple.png",
        })
    }

    /// A tile, in linear light with premultiplied alpha.
    ///
    /// # Errors
    ///
    /// The tile is missing, does not decode, is not 16-bit or is not of the manifest's side.
    pub fn tile(&self, path: &Path) -> Result<Vec<Linear>, Error> {
        let image = image::open(path).map_err(|source| Error::Image(path.into(), source))?;
        let image::DynamicImage::ImageRgba16(image) = image else {
            return Err(Error::Data(path.into(), "the tile is not 16-bit RGBA"));
        };
        if image.width() != self.manifest.tile || image.height() != self.manifest.tile {
            return Err(Error::Data(path.into(), "the tile is not of the side written in masters.txt"));
        }
        Ok(image.pixels().map(|pixel| pixel.0.map(|channel| f32::from(channel) / 65535.0)).collect())
    }

    /// The masters of each season reduced to cells of `cell` pixels with the filter `filter`, in
    /// the layout of [`Shrunk`]: one column per place, one row per frame, in the frost row, in the
    /// first column, the frost `frost` reduced with its own filter ([`Frost::filter`]), and after
    /// it one row per sway frame.
    ///
    /// # Errors
    ///
    /// A tile is missing or is not as it should be.
    pub fn shrink(&self, cell: u16, filter: Filter, frost: Frost) -> Result<Vec<(String, Shrunk)>, Error> {
        let reduced_frost =
            shrink_tile(&self.tile(&self.frost_path(frost))?, self.manifest.tile, cell, frost.filter());
        let mut all = Vec::new();
        for season in seasons() {
            let side = usize::from(cell);
            let width = side * usize::from(SLOTS);
            let rows = usize::from(FRAMES) + self.manifest.sway.len();
            let mut pixels = vec![[0.0; 4]; width * side * rows];
            let mut put = |slot: u16, frame: u16, cell_pixels: &[Linear]| {
                for (at, pixel) in cell_pixels.iter().enumerate() {
                    let (x, y) =
                        (usize::from(slot) * side + at % side, usize::from(frame) * side + at / side);
                    pixels[y * width + x] = *pixel;
                }
            };
            // The masters' frames: the sheet's, then the sway frames, after the frost row.
            let frames = (0..FRAMES - 1)
                .map(|frame| (frame, frame))
                .chain((FRAMES..).zip(FRAMES - 1..).take(self.manifest.sway.len()));
            for (row, frame) in frames {
                for slot in 0..SLOTS {
                    let tile = self.tile(&self.blossom_path(&season, frame, slot))?;
                    put(slot, row, &shrink_tile(&tile, self.manifest.tile, cell, filter));
                }
            }
            put(0, FRAMES - 1, &reduced_frost);
            all.push((season, Shrunk { cell, pixels }));
        }
        Ok(all)
    }
}

/// How a tile of side `tile` goes into a cell of `cell` rows: vertically `tile / cell` tile
/// pixels per row, horizontally 16/15 more, because the PAL pixels are wide.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "image measurements")]
pub fn mapping(tile: u32, cell: u16) -> Mapping {
    let step = tile as f32 / f32::from(cell);
    Mapping { step: [step * PIXEL_ASPECT, step], shift: [0.0, 0.0] }
}

/// A tile of side `tile` reduced to a cell of `cell` pixels with the filter `filter`.
#[must_use]
pub fn shrink_tile(pixels: &[Linear], tile: u32, cell: u16, filter: Filter) -> Vec<Linear> {
    let side = usize::from(cell);
    resample(pixels, tile as usize, (side, side), mapping(tile, cell), filter)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "# comment\nformat hirahira-amiga-masters 2\ntile 80\nsupersampling 2\n\
                        pixels png rgba16 linear premultiplied\nsway -6 3\n";

    #[test]
    fn the_manifest_reads_and_refuses_what_it_does_not_know() {
        assert_eq!(Manifest::parse(GOOD), Ok(Manifest { tile: 80, supersampling: 2, sway: vec![-6, 3] }));
        assert_eq!(
            Manifest::parse(&GOOD.replace("sway -6 3", "sway")).map(|manifest| manifest.sway),
            Ok(vec![])
        );
        assert!(Manifest::parse(&GOOD.replace("masters 2", "masters 1")).unwrap_err().contains("version"));
        assert!(Manifest::parse(&GOOD.replace("rgba16", "rgba8")).unwrap_err().contains("16-bit"));
        assert!(Manifest::parse(&GOOD.replace("tile 80", "tile 0")).unwrap_err().contains("side"));
        assert!(Manifest::parse(&GOOD.replace("supersampling 2", "")).unwrap_err().contains("side"));
        assert!(Manifest::parse(&GOOD.replace("sway -6 3", "")).unwrap_err().contains("sway"));
        assert!(Manifest::parse(&GOOD.replace("sway -6 3", "swaying 3")).unwrap_err().contains("sway"));
        assert!(Manifest::parse(&GOOD.replace("-6", "-6.5")).unwrap_err().contains("whole degrees"));
        assert!(Manifest::parse("# format hirahira-amiga-masters 2\n").is_err(), "a comment does not count");
    }

    #[test]
    fn frost_names() {
        assert_eq!(Frost::named("simple"), Some(Frost::Simple));
        assert_eq!(Frost::named("retouched"), Some(Frost::Retouched));
        assert_eq!(Frost::named("other"), None);
        assert_eq!(Frost::default(), Frost::Retouched);
    }

    #[test]
    #[allow(clippy::cast_precision_loss, reason = "pixels of a small tile")]
    fn a_round_disc_becomes_fifteen_sixteenths_as_wide_as_it_is_tall() {
        // A full disc of radius 32 in a tile of 80, reduced to a cell of 20.
        let tile = 80_u32;
        let pixels: Vec<Linear> = (0..tile * tile)
            .map(|at| {
                let (x, y) = ((at % tile) as f32 + 0.5 - 40.0, (at / tile) as f32 + 0.5 - 40.0);
                if x.hypot(y) < 32.0 { [1.0; 4] } else { [0.0; 4] }
            })
            .collect();
        let cell = shrink_tile(&pixels, tile, 20, Filter::Area);
        let row: f32 = (0..20).map(|x| cell[10 * 20 + x][3]).sum();
        let column: f32 = (0..20).map(|y| cell[y * 20 + 10][3]).sum();
        assert!((row / column - 15.0 / 16.0).abs() < 0.02, "{row} {column}");
        assert_eq!(mapping(1280, 40), Mapping { step: [32.0 * 16.0 / 15.0, 32.0], shift: [0.0, 0.0] });
    }
}
