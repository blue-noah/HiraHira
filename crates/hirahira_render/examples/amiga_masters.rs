//! The catalogue flowers at full quality, to measure where the Amiga loses quality (the
//! `amiga_quality` example of `hirahira_assets`, `assets/build/amiga-quality/README.md`).
//!
//! Like the masters of the `amiga` example, but in tiles of [`SIDE`] pixels, sixteen times the
//! 40-pixel cell of the hires screen, and with the desktop's rigs: it is the ideal reference. Each
//! flower is drawn on its own with the brush stroke shader, [`SUPER`] times the tile, on a black
//! painting and on a white one: the alpha comes from the difference ([`amiga::unmix`]); then it
//! is reduced by [`SUPER`] by averaging in linear light with premultiplied alpha. The tiles are
//! **round**, like the masters of the `amiga` example: the 15/16 squeeze of the PAL pixels is done
//! while reducing to the cell. 8-bit sRGB, straight alpha. Writes into `<out>`:
//!
//! - `blossoms-<season>-catalogue.png`: the catalogue flowers, the desktop's, in the masters
//!   sheet: one column per place and one row per frame (open, open by 2/3 and by 1/3, bud, turned
//!   by 30° and by 60°); the last row has only the frost, and only in the first season, because
//!   it is the same in all of them;
//! - `blossoms-<season>-amiga.png`: the flowers with the rigs simplified for the Amiga
//!   ([`amiga::small`]), only for the seasons that have any: the other tiles are empty;
//! - `ghosts-<season>.png`: the desktop's landing ghosts, one per place, in a row;
//! - `frost-simple-catalogue.png`: the simple frost ([`amiga::FROST_SIMPLE`]).
//!
//! `cargo run --release -p hirahira_render --example amiga_masters -- assets/build/amiga-quality/masters`
//!
//! Everything is deterministic: the same renderer gives the same bytes.

#[path = "amiga.rs"]
#[allow(dead_code, reason = "of amiga.rs only the rigs, the drawing and the alpha extraction are needed")]
pub(crate) mod amiga;

use std::path::{Path, PathBuf};

use hirahira_core::Variety;
use hirahira_game::Image;
use hirahira_garden::{Blossom, Rig, Season};
use hirahira_render::Rigs;

#[allow(unused_imports, reason = "`Frame` is needed by `amiga_vector`, which includes this file")]
pub(crate) use amiga::{FRAMES, Frame, Tile, window};

/// The side of a reference tile: sixteen times the Amiga cell.
const SIDE: u32 = 16 * amiga::CELL;
/// How much larger it is drawn, before reducing.
const SUPER: u32 = 2;
/// The ratio between height and width of an interlaced PAL hires pixel on a 4:3 screen:
/// 640 × 512 pixels fill a 4:3, so a pixel is (4/3) / (640/512) = 16/15 of its height wide.
pub(crate) const PAL_SQUEEZE: f32 = 15.0 / 16.0;
/// The side of a tile as the GPU draws it.
const DRAWN: u32 = SIDE * SUPER;

/// A sheet being built: 8-bit RGBA, straight alpha.
struct Sheet {
    columns: u32,
    pixels: Vec<u8>,
}

impl Sheet {
    fn new(columns: u32, rows: u32) -> Self {
        Self { columns, pixels: vec![0; (4 * SIDE * columns * SIDE * rows) as usize] }
    }

    fn put(&mut self, column: u32, row: u32, tile: &[u8]) {
        let width = SIDE * self.columns;
        for y in 0..SIDE {
            let from = (y * SIDE * 4) as usize;
            let to = (((row * SIDE + y) * width + column * SIDE) * 4) as usize;
            self.pixels[to..to + (SIDE * 4) as usize]
                .copy_from_slice(&tile[from..from + (SIDE * 4) as usize]);
        }
    }

    fn save(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let width = SIDE * self.columns;
        let height = u32::try_from(self.pixels.len())? / 4 / width;
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        let encoder = image::codecs::png::PngEncoder::new_with_quality(
            file,
            image::codecs::png::CompressionType::Best,
            image::codecs::png::FilterType::Adaptive,
        );
        image::ImageEncoder::write_image(
            encoder,
            &self.pixels,
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )?;
        println!("{}", path.display());
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("missing folder")?);
    std::fs::create_dir_all(&out)?;
    let (width, height) = window(DRAWN);
    for (index, season) in Season::all().filter(|season| season.arena_index() == 0).enumerate() {
        let name = season.set().name.to_lowercase();
        let mut tiles = Vec::new();
        for (row, frame) in (0_u32..).zip(FRAMES) {
            for (column, variety) in (0_u32..).zip(Variety::ALL) {
                tiles.push(Tile { image: Image::Blossom(variety), frame, column, row });
            }
        }
        if index == 0 {
            tiles.push(Tile { image: Image::Frost, frame: FRAMES[0], column: 0, row: 6 });
        }
        let catalogue = draw(season, hirahira_render::catalogue, &tiles, (width, height))?;
        let mut sheet = Sheet::new(6, 7);
        for (tile, pixels) in tiles.iter().zip(&catalogue) {
            sheet.put(tile.column, tile.row, pixels);
        }
        sheet.save(&out.join(format!("blossoms-{name}-catalogue.png")))?;
        // The flowers simplified for the Amiga: only those that change.
        let simplified: Vec<Tile> = tiles
            .iter()
            .copied()
            .filter(|tile| match tile.image {
                Image::Blossom(variety) => {
                    let blossom = Blossom::new(season, variety);
                    !core::ptr::eq::<Rig>(amiga::small(blossom), hirahira_render::catalogue(blossom))
                }
                _ => false,
            })
            .collect();
        if !simplified.is_empty() {
            let drawn = draw(season, amiga::small, &simplified, (width, height))?;
            let mut sheet = Sheet::new(6, 7);
            for (tile, pixels) in simplified.iter().zip(&drawn) {
                sheet.put(tile.column, tile.row, pixels);
            }
            sheet.save(&out.join(format!("blossoms-{name}-amiga.png")))?;
        }
        let ghosts: Vec<Tile> = (0_u32..)
            .zip(Variety::ALL)
            .map(|(column, variety)| Tile { image: Image::Ghost(variety), frame: FRAMES[0], column, row: 0 })
            .collect();
        let drawn = draw(season, hirahira_render::catalogue, &ghosts, (width, height))?;
        let mut sheet = Sheet::new(6, 1);
        for (tile, pixels) in ghosts.iter().zip(&drawn) {
            sheet.put(tile.column, tile.row, pixels);
        }
        sheet.save(&out.join(format!("ghosts-{name}.png")))?;
    }
    // The simple frost, a proposal the game uses only if it is chosen.
    let season = Season::all().next().ok_or("no season")?;
    let open = [Tile { image: Image::Blossom(Variety::First), frame: FRAMES[0], column: 0, row: 0 }];
    let master = draw(season, amiga::frost_simple, &open, (width, height))?;
    let mut sheet = Sheet::new(1, 1);
    sheet.put(0, 0, &master[0]);
    sheet.save(&out.join("frost-simple-catalogue.png"))?;
    Ok(())
}

/// The season's tiles `tiles`, drawn with the rigs `rigs`, two per snapshot: 8-bit RGBA of
/// [`SIDE`] pixels a side, round, straight alpha.
fn draw(
    season: Season,
    rigs: Rigs,
    tiles: &[Tile],
    window: (u32, u32),
) -> Result<Vec<Vec<u8>>, Box<dyn std::error::Error>> {
    let drawn = amiga::draw_linear(season, rigs, tiles, window, (SIDE, SUPER), 1.0)?;
    Ok(drawn.iter().map(|tile| straight(tile)).collect())
}

/// Like [`draw`], with tiles of `side` pixels drawn `factor` times larger and squeezed by 15/16
/// before turning them, like the old 160-pixel masters (for `amiga_vector`).
#[allow(dead_code, reason = "used by `amiga_vector`, which includes this file")]
pub(crate) fn draw_at(
    season: Season,
    rigs: Rigs,
    tiles: &[Tile],
    window: (u32, u32),
    (side, factor): (u32, u32),
) -> Result<Vec<Vec<u8>>, Box<dyn std::error::Error>> {
    let drawn = amiga::draw_linear(season, rigs, tiles, window, (side, factor), PAL_SQUEEZE)?;
    Ok(drawn.iter().map(|tile| straight(tile)).collect())
}

/// A tile in linear light with premultiplied alpha into 8-bit sRGB with straight alpha.
fn straight(tile: &[amiga::Linear]) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(tile.len() * 4);
    for pixel in tile {
        let alpha = pixel[3];
        if alpha < 0.5 / 255.0 {
            pixels.extend([0; 4]);
            continue;
        }
        for channel in &pixel[..3] {
            pixels.push(byte(from_linear(channel / alpha)));
        }
        pixels.push(byte(alpha));
    }
    pixels
}

fn from_linear(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.003_130_8 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "between 0 and 255")]
fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}
