//! Le anteprime degli asset dell'Amiga, rilette dai file scritti (`.hhp`, `.hhs`, `.metrics`) e
//! decodificate con il decodificatore del gioco, come le vedrebbe lo schermo:
//!
//! - `<dipinto>.png`: lo schermo hires 640 × 512, con i colori del copper riga per riga, il campo
//!   pieno per metà (la scena di `board.json`), una brina, le anteprime nelle nicchie e il
//!   punteggio 640. Il mediterraneo ha i fiori della primavera;
//! - `<dipinto>-4x3.png`: lo stesso come su un monitor PAL 4:3, con i pixel larghi 16/15;
//! - `brina-<stagione>.png`: sul velo del campo, i sei fiori aperti, la brina di prima (il bocciolo
//!   bianco della primavera in grigi neutri) e quella di adesso, 6×.
//!
//! `cargo run --release -p hirahira_assets --example amiga_preview -- <art> <asset amiga>
//! <board.json> <uscita>`

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    reason = "coordinate di anteprime piccole"
)]

use std::path::{Path, PathBuf};

use hirahira_assets::amiga::blossoms::{BUD, Backing, COLUMNS, SHOWN};
use hirahira_assets::amiga::colour::{Lab, Rgb, lab, oklab};
use hirahira_assets::amiga::copper::row;
use hirahira_assets::amiga::layout::{CELL_HEIGHT, CELL_WIDTH, FIELD, FLOWER, FLOWER_INSET, PREVIEWS, SCORE};
use hirahira_assets::amiga::masters::{Frost, Masters};
use hirahira_assets::amiga::{BLOSSOM_CELL, BLOSSOM_FILTER, seasons};
use image::RgbImage;
use image::imageops::{self, FilterType};

#[path = "../../../amiga/hirahira-amiga/src/unpack.rs"]
#[allow(dead_code, reason = "qui basta unpack: unpack_rows serve al gioco e si prova in pack.rs")]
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

/// Un dipinto riletto: i colori 0–23, gli insiemi e gli indici.
struct Painting {
    statics: Vec<Rgb>,
    sets: Vec<Vec<Rgb>>,
    pixels: Vec<u8>,
}

impl Painting {
    fn read(path: &Path) -> Result<Self> {
        let file = std::fs::read(path)?;
        if &file[..4] != b"HHPN" || word(&file, 4) != 1 {
            return Err(format!("{}: non è un HHPN 1", path.display()).into());
        }
        let colour = |at: usize| [file[at], file[at + 1], file[at + 2]];
        let statics = (0..24).map(|index| colour(24 + 3 * index)).collect();
        let sets = (0..word(&file, 14))
            .map(|set| (0..16).map(|index| colour(96 + 3 * (16 * set + index))).collect())
            .collect();
        let mut pixels = vec![0; WIDTH * HEIGHT];
        let length = long(&file, 20);
        if unpack::unpack(&file[912..912 + length], &mut pixels) != Some(pixels.len()) {
            return Err(format!("{}: il flusso non si decodifica", path.display()).into());
        }
        Ok(Self { statics, sets, pixels })
    }

    /// I 64 colori della riga `y`.
    fn colours(&self, y: usize) -> Vec<Rgb> {
        let mut colours = self.statics.clone();
        colours.resize(32, [0; 3]);
        for set in row(y).0 {
            colours.extend(&self.sets[set]);
        }
        colours
    }
}

/// Una tavola riletta: la cella, le colonne e gli indici (0xFF trasparente).
struct Sheet {
    cell: (usize, usize),
    columns: usize,
    pixels: Vec<u8>,
}

impl Sheet {
    fn read(path: &Path) -> Result<Self> {
        let file = std::fs::read(path)?;
        if &file[..4] != b"HHSH" || word(&file, 4) != 1 {
            return Err(format!("{}: non è un HHSH 1", path.display()).into());
        }
        let (cell, columns, rows) = ((word(&file, 6), word(&file, 8)), word(&file, 10), word(&file, 12));
        let mut pixels = vec![0; cell.0 * columns * cell.1 * rows];
        if unpack::unpack(&file[20..20 + long(&file, 16)], &mut pixels) != Some(pixels.len()) {
            return Err(format!("{}: il flusso non si decodifica", path.display()).into());
        }
        Ok(Self { cell, columns, pixels })
    }

    /// Incolla la cella (`column`, `row`) con l'angolo in (`x`, `y`) negli indici `screen`.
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

/// La scena della primavera di `board.json`: le celle (posto, fotogramma) dall'alto e le
/// anteprime. Due celle senza fotogramma prendono il viola aperto, le sagome si tolgono.
/// Le celle del campo, riga per riga, con il posto e il fotogramma.
type Board = Vec<Vec<Option<(usize, usize)>>>;
/// Le due anteprime, ognuna con il fiore di sopra e quello di sotto.
type Previews = Vec<[(usize, usize); 2]>;

fn scene(path: &Path) -> Result<(Board, Previews)> {
    let text = std::fs::read_to_string(path)?;
    let spring = &text[text.find("\"spring\"").ok_or("manca spring")?..];
    let numbers = |from: &str| -> Result<Vec<Option<usize>>> {
        let start = spring.find(from).ok_or("manca una chiave")? + from.len();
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

/// Lo schermo composto: dipinto, fiori, una brina, anteprime e punteggio.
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
    // Una brina in una cella vuota.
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

/// Lo schermo come su un monitor 4:3: ingrandito a pixel pieni, poi ridotto a 1280 × 960.
fn four_by_three(screen: &RgbImage) -> RgbImage {
    let big = imageops::resize(screen, screen.width() * 4, screen.height() * 4, FilterType::Nearest);
    imageops::resize(&big, 1280, 960, FilterType::Triangle)
}

/// La brina di prima: il bocciolo bianco del posto 3 della primavera in grigi neutri, sui colori
/// della stagione, con il contorno, tolto da una tavola fatta apposta.
fn old_frost(art: &Path, colours: &[Lab]) -> Result<Vec<Option<u8>>> {
    let masters = Masters::open(&art.join("amiga").join("masters"))?;
    let all = masters.shrink(BLOSSOM_CELL, BLOSSOM_FILTER, Frost::Retouched)?;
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

/// Sul velo: i sei fiori aperti, la brina di prima e quella di adesso, ingranditi `scale` volte.
fn frost_strip(painting: &Painting, blossoms: &Sheet, old: &[Option<u8>], scale: u32) -> RgbImage {
    let cell = FLOWER as usize;
    let (left, top) = (FIELD.x as usize + 2, FIELD.y as usize + 6 * cell);
    let width = 8 * cell + 7 * 4;
    let strip = RgbImage::from_fn(width as u32, cell as u32, |x, y| {
        let (x, y) = (x as usize, y as usize);
        let (tile, dx) = (x / (cell + 4), x % (cell + 4));
        // Il dipinto velato dietro, preso dal campo, a pezzi larghi quanto il campo.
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
        return Err("uso: amiga_preview <art> <asset amiga> <board.json> <uscita>".into());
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
            frost_strip(&painting, &blossoms, &old, 6).save(out.join(format!("brina-{season}.png")))?;
        }
        println!("{name}");
    }
    Ok(())
}
