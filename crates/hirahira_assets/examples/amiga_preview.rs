//! Previews of the Amiga assets, read back from the written files (`.hhp`, `.hhs`, `.metrics`) and
//! decoded with the game's decoder, as the screen would show them:
//!
//! - `<painting>.png`: the hires 640 × 512 screen, with the copper colours line by line, the field
//!   half full (the scene of `board.json`), a frost, the previews in the niches and the
//!   score 640. The Mediterranean one has the spring flowers;
//! - `<painting>-4x3.png`: the same as on a 4:3 PAL monitor, with pixels 16/15 wide;
//! - `frost-<season>.png`: on the field's veil, the six open flowers, the old frost (the white
//!   spring bud in neutral greys) and the current one, 6×.
//!
//! `cargo run --release -p hirahira_assets --example amiga_preview -- <art> <amiga assets>
//! <board.json> <out>`

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    reason = "coordinates of small previews"
)]

use std::path::{Path, PathBuf};

use hirahira_assets::amiga::blossoms::{BUD, Backing, COLUMNS, SHOWN};
use hirahira_assets::amiga::colour::{Lab, Rgb, lab, oklab};
use hirahira_assets::amiga::copper::row;
use hirahira_assets::amiga::layout::{CELL_HEIGHT, CELL_WIDTH, FIELD, FLOWER, FLOWER_INSET, PREVIEWS, SCORE};
use hirahira_assets::amiga::masters::Masters;
use hirahira_assets::amiga::{BLOSSOM_CELL, BLOSSOM_FILTER, seasons};
use image::RgbImage;
use image::imageops::{self, FilterType};

#[path = "../../../amiga/hirahira-amiga/src/coded.rs"]
#[allow(dead_code, reason = "unpack_all is enough here")]
mod coded;
#[path = "../../../amiga/hirahira-amiga/src/unpack.rs"]
#[allow(dead_code, reason = "unpack is enough here: unpack_slices is for the game and is tested in pack.rs")]
mod unpack;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const WIDTH: usize = 640;
const HEIGHT: usize = 512;

fn word(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_be_bytes([bytes[at], bytes[at + 1]]))
}

fn long(bytes: &[u8], at: usize) -> usize {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize
}

/// A painting read back: colours 0–23, the sets and the indices.
struct Painting {
    statics: Vec<Rgb>,
    sets: Vec<Vec<Rgb>>,
    pixels: Vec<u8>,
}

impl Painting {
    fn read(path: &Path) -> Result<Self> {
        let file = std::fs::read(path)?;
        if &file[..4] != b"HHPN" || word(&file, 4) != 2 {
            return Err(format!("{}: not an HHPN 2", path.display()).into());
        }
        let colour = |at: usize| [file[at], file[at + 1], file[at + 2]];
        let statics = (0..24).map(|index| colour(24 + 3 * index)).collect();
        let sets = (0..word(&file, 14))
            .map(|set| (0..16).map(|index| colour(96 + 3 * (16 * set + index))).collect())
            .collect();
        let length = long(&file, 20);
        let pixels = coded::unpack_all(&file[912..912 + length])
            .filter(|pixels| pixels.len() == WIDTH * HEIGHT)
            .ok_or_else(|| format!("{}: the stream does not decode", path.display()))?;
        Ok(Self { statics, sets, pixels })
    }

    /// The 64 colours of line `y`.
    fn colours(&self, y: usize) -> Vec<Rgb> {
        let mut colours = self.statics.clone();
        colours.resize(32, [0; 3]);
        for set in row(y).0 {
            colours.extend(&self.sets[set]);
        }
        colours
    }
}

/// A sheet read back: the cell, the columns and the indices (0xFF transparent).
struct Sheet {
    cell: (usize, usize),
    columns: usize,
    pixels: Vec<u8>,
}

impl Sheet {
    fn read(path: &Path) -> Result<Self> {
        let file = std::fs::read(path)?;
        if &file[..4] != b"HHSH" || word(&file, 4) != 1 {
            return Err(format!("{}: not an HHSH 1", path.display()).into());
        }
        let (cell, columns, rows) = ((word(&file, 6), word(&file, 8)), word(&file, 10), word(&file, 12));
        let mut pixels = vec![0; cell.0 * columns * cell.1 * rows];
        if unpack::unpack(&file[20..20 + long(&file, 16)], &mut pixels) != Some(pixels.len()) {
            return Err(format!("{}: the stream does not decode", path.display()).into());
        }
        Ok(Self { cell, columns, pixels })
    }

    /// Pastes cell (`column`, `row`) with its corner at (`x`, `y`) into the indices `screen`.
    fn paste(&self, screen: &mut [Option<u8>], column: usize, row: usize, x: usize, y: usize) {
        let width = self.cell.0 * self.columns;
        for dy in 0..self.cell.1 {
            for dx in 0..self.cell.0 {
                let pixel = self.pixels[(row * self.cell.1 + dy) * width + column * self.cell.0 + dx];
                if pixel != 0xFF {
                    screen[(y + dy) * WIDTH + x + dx] = Some(pixel);
                }
            }
        }
    }
}

/// The spring scene of `board.json`: the cells (place, frame) from the top and the
/// previews. Two cells without a frame take the open violet, the ghosts are dropped.
/// The field cells, row by row, with the place and the frame.
type Board = Vec<Vec<Option<(usize, usize)>>>;
/// The two previews, each with the upper and the lower flower.
type Previews = Vec<[(usize, usize); 2]>;

fn scene(path: &Path) -> Result<(Board, Previews)> {
    let text = std::fs::read_to_string(path)?;
    let spring = &text[text.find("\"spring\"").ok_or("spring is missing")?..];
    let numbers = |from: &str| -> Result<Vec<Option<usize>>> {
        let start = spring.find(from).ok_or("a key is missing")? + from.len();
        let mut values = Vec::new();
        let mut token = String::new();
        for character in spring[start..].chars() {
            if character.is_ascii_alphanumeric() {
                token.push(character);
            } else if !token.is_empty() {
                values.push(token.parse().ok());
                token.clear();
            }
            if character == '}' {
                break;
            }
        }
        Ok(values)
    };
    let board_values = numbers("\"board\"")?;
    let mut board: Vec<Vec<Option<(usize, usize)>>> = board_values[..12 * 6 * 3]
        .chunks(3)
        .map(|entry| match (entry[0], entry[1]) {
            (Some(slot), Some(frame)) if frame < 6 => Some((slot, frame)),
            _ => None,
        })
        .collect::<Vec<_>>()
        .chunks(6)
        .map(<[_]>::to_vec)
        .collect();
    board[10][0] = Some((5, 0));
    board[11][5] = Some((5, 0));
    let preview_values = numbers("\"previews\"")?;
    let previews = preview_values
        .chunks(6)
        .take(2)
        .map(|pair| {
            [(pair[0].unwrap_or(0), pair[1].unwrap_or(0)), (pair[3].unwrap_or(0), pair[4].unwrap_or(0))]
        })
        .collect();
    Ok((board, previews))
}

/// The composed screen: painting, flowers, a frost, previews and score.
fn compose(
    painting: &Painting,
    blossoms: &Sheet,
    digits: &Sheet,
    metrics: &[u8],
    board: &[Vec<Option<(usize, usize)>>],
    previews: &[[(usize, usize); 2]],
) -> RgbImage {
    let mut screen: Vec<Option<u8>> = vec![None; WIDTH * HEIGHT];
    let (left, top, cell) = ((FIELD.x + FLOWER_INSET) as usize, FIELD.y as usize, FLOWER as usize);
    let (wide, high) = (CELL_WIDTH as usize, CELL_HEIGHT as usize);
    for (y, line) in board.iter().enumerate() {
        for (x, entry) in line.iter().enumerate() {
            if let Some((slot, frame)) = entry {
                blossoms.paste(&mut screen, *slot, *frame, left + x * wide, top + y * high);
            }
        }
    }
    // A frost in an empty cell.
    blossoms.paste(&mut screen, usize::from(COLUMNS) - 1, usize::from(BUD), left + 5 * wide, top + 3 * high);
    for ((x, y), pair) in PREVIEWS.iter().zip(previews) {
        for (at, (slot, frame)) in pair.iter().enumerate() {
            blossoms.paste(&mut screen, *slot, *frame, *x as usize, *y as usize + at * cell);
        }
    }
    let (pad, advance) = (word(metrics, 16), word(metrics, 20) as f32 / 16.0);
    let text = "640";
    let width = advance * (text.len() - 1) as f32 + (digits.cell.0 - 2 * pad) as f32;
    let mut pen = f32::from(SCORE.0) - width / 2.0;
    for digit in text.bytes().map(|byte| usize::from(byte - b'0')) {
        let x = pen.round() as usize - pad;
        digits.paste(&mut screen, digit, 0, x, SCORE.1 as usize - pad);
        pen += advance;
    }
    RgbImage::from_fn(WIDTH as u32, HEIGHT as u32, |x, y| {
        let at = y as usize * WIDTH + x as usize;
        let index = screen[at].unwrap_or(painting.pixels[at]);
        image::Rgb(painting.colours(y as usize)[usize::from(index)])
    })
}

/// The screen as on a 4:3 monitor: enlarged to whole pixels, then reduced to 1280 × 960.
fn four_by_three(screen: &RgbImage) -> RgbImage {
    let big = imageops::resize(screen, screen.width() * 4, screen.height() * 4, FilterType::Nearest);
    imageops::resize(&big, 1280, 960, FilterType::Triangle)
}

/// The old frost: the white bud of spring place 3 in neutral greys, on the colours
/// of the season, with the outline, taken from a sheet made on purpose.
fn old_frost(art: &Path, colours: &[Lab]) -> Result<Vec<Option<u8>>> {
    let masters = Masters::open(&art.join("amiga").join("masters"))?;
    let all = masters.shrink(BLOSSOM_CELL, BLOSSOM_FILTER)?;
    let spring = &all[0].1;
    let cell = usize::from(BLOSSOM_CELL);
    let width = 6 * cell;
    let grey: Vec<Option<Lab>> = (0..cell * cell)
        .map(|at| {
            let pixel = spring.pixels[(3 * cell + at / cell) * width + 3 * cell + at % cell];
            (pixel[3] >= SHOWN).then(|| {
                let colour = oklab([0, 1, 2].map(|channel| (pixel[channel] / pixel[3]).clamp(0.0, 1.0)));
                [colour[0], 0.0, 0.0]
            })
        })
        .collect();
    let sheet = spring.cells(&grey, &Backing::plain([60, 70, 50])).sheet(colours);
    let sheet_width = usize::from(sheet.width());
    Ok((0..cell * cell)
        .map(|at| {
            let target = (3 * cell + at / cell) * sheet_width + 6 * cell + at % cell;
            sheet.mask[target].then_some(sheet.pixels[target])
        })
        .collect())
}

/// On the veil: the six open flowers, the old frost and the current one, enlarged `scale` times.
fn frost_strip(painting: &Painting, blossoms: &Sheet, old: &[Option<u8>], scale: u32) -> RgbImage {
    let cell = FLOWER as usize;
    let (left, top) = (FIELD.x as usize + 2, FIELD.y as usize + 6 * cell);
    let width = 8 * cell + 7 * 4;
    let strip = RgbImage::from_fn(width as u32, cell as u32, |x, y| {
        let (x, y) = (x as usize, y as usize);
        let (tile, dx) = (x / (cell + 4), x % (cell + 4));
        // The veiled painting behind, taken from the field, in pieces as wide as the field.
        let (sx, sy) = (left + (x % (FIELD.width as usize - 4)), top + y);
        let colours = painting.colours(sy);
        let under = colours[usize::from(painting.pixels[sy * WIDTH + sx])];
        if dx >= cell {
            return image::Rgb(under);
        }
        let index = match tile {
            0..6 => {
                let pixel = blossoms.pixels[y * blossoms.cell.0 * blossoms.columns + tile * cell + dx];
                (pixel != 0xFF).then_some(pixel)
            }
            6 => old[y * cell + dx],
            _ => {
                let row = usize::from(BUD) * cell + y;
                let pixel = blossoms.pixels[row * blossoms.cell.0 * blossoms.columns + 6 * cell + dx];
                (pixel != 0xFF).then_some(pixel)
            }
        };
        image::Rgb(index.map_or(under, |index| colours[usize::from(index)]))
    });
    imageops::resize(&strip, strip.width() * scale, strip.height() * scale, FilterType::Nearest)
}

fn main() -> Result<()> {
    let arguments: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let [art, assets, board, out] = arguments.as_slice() else {
        return Err("usage: amiga_preview <art> <amiga assets> <board.json> <out>".into());
    };
    std::fs::create_dir_all(out)?;
    let (board, previews) = scene(board)?;
    let digits = Sheet::read(&assets.join("digits.hhs"))?;
    let metrics = std::fs::read(assets.join("digits.metrics"))?;
    let names = seasons();
    let mut paintings: Vec<String> = std::fs::read_dir(assets)?
        .filter_map(std::result::Result::ok)
        .filter_map(|entry| entry.file_name().to_string_lossy().strip_suffix(".hhp").map(str::to_owned))
        .collect();
    paintings.sort();
    for name in paintings {
        let season = &names[hirahira_assets::amiga::season_of(&name)];
        let painting = Painting::read(&assets.join(format!("{name}.hhp")))?;
        let blossoms = Sheet::read(&assets.join(format!("blossoms-{season}.hhs")))?;
        let screen = compose(&painting, &blossoms, &digits, &metrics, &board, &previews);
        screen.save(out.join(format!("{name}.png")))?;
        four_by_three(&screen).save(out.join(format!("{name}-4x3.png")))?;
        if name == format!("garden-{season}") {
            let colours: Vec<Lab> = painting.statics.iter().map(|colour| lab(*colour)).collect();
            let old = old_frost(art, &colours)?;
            frost_strip(&painting, &blossoms, &old, 6).save(out.join(format!("frost-{season}.png")))?;
        }
        println!("{name}");
    }
    Ok(())
}
