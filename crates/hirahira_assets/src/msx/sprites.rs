//! The sprites of the V9968's sprite mode 3: the falling pair and the petals, 16 × 16, with a
//! colour of their own in every dot.
//!
//! **The patterns** are tiles of a sheet 256 dots wide at 4 bits a dot, the left dot in the high
//! nibble: 128 bytes a line, from the address of R#6. Tile `PX, PY` is the 16 × 16 at dot
//! `(PX × 16, PY × 16)`. A season has [`TILE_ROWS`] rows of tiles, all of them full:
//!
//! - its six blossoms in tiles 0–5;
//! - the petals, half as big, [`TURNS`] turns for each blossom from [`FIRST_PETAL`], and for the frost
//!   from [`FROST_PETAL`];
//! - the frames of the falling pair, [`FRAMES`] for each blossom from [`FIRST_FRAME`]: those of the
//!   Amiga's sheet in [`FRAME_ROWS`];
//! - the frosted bud in [`FROST_TILE`], and in [`SQUARE_TILE`] the square of where a blossom will land;
//! - the rare blossom in [`RARE_TILE`], and in [`POLLEN_TILE`] its golden petal;
//! - the blossoms that burst, 32 × 32 dots: a pattern is always 16 wide, so each is two of 16 × 32, the
//!   left and the right one, from [`FIRST_BLOOM`].
//!
//! The proof has a row of its own: the blossoms and a cherry petal in [`PETAL_FRAMES`] turns from tile
//! [`PETAL_TILE`].
//!
//! **The colours.** A dot's colour is palette entry `set × 16 + code`, the set chosen sprite by
//! sprite; code 0 is transparent. Each blossom has a set of its own, 15 colours chosen with
//! k-means in Oklab among its dots, and its petals take the [`PETAL_SHADES`] it uses most, from light
//! above to deep below. The last set has the four colours of the rare blossom's petals, and then the
//! frosted bud in the entries left, whose whites are also the rare blossom's. In the proof's it has a
//! petal instead, a gradient of as many pinks. The sets are the last ones, from [`FIRST_SET`]: the painting and the
//! sprites share the 256 entries, and the painting keeps the first 144.

use super::super::amiga::colour::{Lab, lab, mix, nearest, rgb_of};
use super::super::amiga::quantize;
use super::epal::{ROUNDS, Rgb5, five};
use super::rare::SHADES;
use super::scene::CELL;
use super::sheet::{BLOSSOMS, COVERED, Cell, over};

/// The width of the pattern sheet in bytes.
pub const SHEET_LINE: usize = 128;
/// The tile of the first turn of the petal.
pub const PETAL_TILE: usize = BLOSSOMS;
/// How many turned petals there are.
pub const PETAL_FRAMES: usize = 8;
/// The palette set of the first blossom; the others follow.
pub const FIRST_SET: usize = 9;
/// The palette set of the petals.
pub const PETAL_SET: usize = FIRST_SET + BLOSSOMS;
/// The petal's light and deep pinks.
pub const PETAL_COLOURS: [[u8; 3]; 2] = [[250, 214, 222], [226, 128, 160]];
/// How many shades a petal has, from light to deep.
pub const PETAL_SHADES: usize = 4;
/// The colours of the frosted bud, after the pinks in the last set.
const FROST_COLOURS: usize = 15 - PETAL_SHADES;
/// The tiles in a row of the sheet.
const ROW_TILES: usize = SHEET_LINE * 2 / CELL;
/// The first of the game's petals: those of the first blossom, then of the others.
pub const FIRST_PETAL: usize = BLOSSOMS;
/// The turns of a petal of the game, over half a circle.
pub const TURNS: usize = 4;
/// The first of the pair's frames: those of the first blossom, then of the others.
pub const FIRST_FRAME: usize = FIRST_PETAL + BLOSSOMS * TURNS;
/// The tile of the frosted bud.
pub const FROST_TILE: usize = FIRST_FRAME + BLOSSOMS * FRAMES;
/// The tile of the square of where a blossom will land, in the set of the blossom.
pub const SQUARE_TILE: usize = FROST_TILE + 1;
/// The tile of the rare blossom, in the set of the frosted bud, and that of its petal, which does not turn.
pub const RARE_TILE: usize = SQUARE_TILE + 1;
pub const POLLEN_TILE: usize = RARE_TILE + 1;
/// The code of the pollen: the rare blossom's third colour, the sun's.
const POLLEN_CODE: u8 = 3;
/// The first of the frost's petals, under the two before.
pub const FROST_PETAL: usize = FROST_TILE + ROW_TILES;
/// The left half of the first blossom that bursts; then its right half and the others, two rows tall.
pub const FIRST_BLOOM: usize = POLLEN_TILE + 1;
/// The side of a blossom that bursts, in dots.
pub const BLOOM: usize = 2 * CELL;
/// The code of the square: from the darkest of 15 to the lightest, a tone that shows on the light
/// paper.
const SQUARE_CODE: u8 = 10;
/// The rows of the pair's frames in the Amiga's sheet: the bud and the blossom open by a third and by
/// two; the blossom turned by 30° and 60°; the blossom that leans by −15°, −10°, −6°, 6°, 10° and 15°.
/// On 16 dots the 3° in between do not show.
pub const FRAME_ROWS: [u32; 11] = [3, 2, 1, 4, 5, 8, 9, 10, 13, 14, 15];
/// The frames of a blossom of the pair.
pub const FRAMES: usize = FRAME_ROWS.len();
/// The frame of a blossom bent by the wind, by 15°.
pub const BENT: usize = FRAMES - 1;
/// The rows of tiles of a season: 16 KB.
pub const TILE_ROWS: usize = (FIRST_BLOOM + BLOSSOMS * 2) / ROW_TILES + 1;

/// The sprites: the pattern sheet and the palette sets from [`FIRST_SET`], 16 entries each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprites {
    /// [`TILE_ROWS`] rows of [`SHEET_LINE`] × 16 bytes.
    pub sheet: Vec<u8>,
    /// The proof's, one row.
    pub proof: Vec<u8>,
    /// The colours of the sets, entry 0 of each (transparent) included.
    pub palette: Vec<Rgb5>,
    /// The same with the pinks of the proof's petal.
    pub proof_palette: Vec<Rgb5>,
}

/// A cell in `count` colours at most: them, from the darkest, and for each dot 0 or 1 + its colour.
fn reduced(cell: &Cell, backing: [u8; 3], count: usize) -> (Vec<Lab>, Vec<u8>) {
    let colours: Vec<Option<Lab>> =
        cell.iter().map(|&dot| (dot[3] >= COVERED).then(|| lab(over(dot, backing)))).collect();
    let present: Vec<Lab> = colours.iter().flatten().copied().collect();
    let set = quantize::palette(&present, count, ROUNDS);
    let codes = colours
        .iter()
        .map(|colour| colour.map_or(0, |colour| 1 + u8::try_from(nearest(&set, colour)).unwrap_or(0)))
        .collect();
    (set, codes)
}

/// The codes of `cell`, another frame of a blossom, in the colours `set` of the open one.
fn frame_codes(cell: &Cell, backing: [u8; 3], set: &[Lab]) -> Vec<u8> {
    let code = |dot| 1 + u8::try_from(nearest(set, lab(over(dot, backing)))).unwrap_or(0);
    cell.iter().map(|&dot| if dot[3] >= COVERED { code(dot) } else { 0 }).collect()
}

/// The outline of the square of where a blossom will land, without its corners, in `code`: as the
/// Amiga's, 9/10 of the cell tall and as wide on the screen, whose dots are 8/7 as wide as tall.
fn square(code: u8) -> Vec<u8> {
    const COLUMNS: (usize, usize) = (2, 13);
    const ROWS: (usize, usize) = (1, 14);
    (0..CELL * CELL)
        .map(|at| {
            let (x, y) = (at % CELL, at / CELL);
            let side = (x == COLUMNS.0 || x == COLUMNS.1) && y > ROWS.0 && y < ROWS.1;
            let end = (y == ROWS.0 || y == ROWS.1) && x > COLUMNS.0 && x < COLUMNS.1;
            if side || end { code } else { 0 }
        })
        .collect()
}

/// The [`PETAL_SHADES`] codes that `codes` uses most, or all if they are fewer, the lightest first: the higher the code, the
/// lighter the colour.
fn shades(codes: &[u8]) -> Vec<u8> {
    let mut counts = [0; 16];
    for &code in codes {
        counts[usize::from(code)] += 1;
    }
    let mut shades: Vec<u8> = (1..16).filter(|&code| counts[usize::from(code)] > 0).collect();
    shades.sort_by_key(|&code| core::cmp::Reverse(counts[usize::from(code)]));
    shades.truncate(PETAL_SHADES);
    shades.sort_unstable_by_key(|&code| core::cmp::Reverse(code));
    shades
}

/// The dots of the petal `shape`, in the codes `shades` from above.
fn petal_codes(shape: &[bool], shades: &[u8]) -> Vec<u8> {
    let code = |row: usize| shades.get(row * shades.len() / CELL).copied().unwrap_or(0);
    (0..CELL * CELL).map(|at| if shape[at] { code(at / CELL) } else { 0 }).collect()
}

/// The sprites of the six blossoms `cells`, of their `frames`, those of [`FRAME_ROWS`] for each, of the
/// same blossoms on [`BLOOM`] dots, `blooms`, and of the frosted bud and the `rare` blossom, their rims over `backing`, and of
/// the petals.
#[must_use]
pub fn sprites(
    cells: &[Cell],
    frames: &[Vec<Cell>],
    blooms: &[Cell],
    [frost, rare]: [&Cell; 2],
    backing: [u8; 3],
) -> Sprites {
    let mut sheet = vec![0; SHEET_LINE * CELL * TILE_ROWS];
    let mut proof = vec![0; SHEET_LINE * CELL];
    let petals = |sheet: &mut [u8], first: usize, shades: &[u8]| {
        for turn in 0..TURNS {
            let codes = petal_codes(&small_petal(petal_turn(turn * PETAL_FRAMES / TURNS)), shades);
            put(sheet, first + turn, &codes);
        }
    };
    let mut palette = Vec::new();
    for (tile, cell) in cells.iter().enumerate() {
        let (set, codes) = reduced(cell, backing, 15);
        put(&mut sheet, tile, &codes);
        put(&mut proof, tile, &codes);
        petals(&mut sheet, FIRST_PETAL + tile * TURNS, &shades(&codes));
        let first = FIRST_FRAME + tile * FRAMES;
        for (frame, cell) in frames[tile].iter().enumerate() {
            put(&mut sheet, first + frame, &frame_codes(cell, backing, &set));
        }
        let codes = frame_codes(&blooms[tile], backing, &set);
        for (at, half) in codes.chunks(CELL).enumerate() {
            put_row(&mut sheet, FIRST_BLOOM + tile * 2 + at % 2, at / 2, half);
        }
        palette.extend(entries(set.iter().map(|&colour| five(rgb_of(colour)))));
    }
    for frame in 0..PETAL_FRAMES {
        let codes = petal_codes(&petal(petal_turn(frame)), &[1, 2, 3, 4]);
        put(&mut proof, PETAL_TILE + frame, &codes);
    }
    put(&mut sheet, SQUARE_TILE, &square(SQUARE_CODE));
    let (light, deep) = (lab(PETAL_COLOURS[0]), lab(PETAL_COLOURS[1]));
    #[allow(clippy::cast_precision_loss, reason = "a few shades")]
    let pinks = (0..PETAL_SHADES).map(|shade| mix(light, deep, shade as f32 / (PETAL_SHADES - 1) as f32));
    let (set, mut codes) = reduced(frost, backing, FROST_COLOURS);
    for code in codes.iter_mut().filter(|code| **code != 0) {
        *code += u8::try_from(PETAL_SHADES).unwrap_or(0);
    }
    put(&mut sheet, FROST_TILE, &codes);
    petals(&mut sheet, FROST_PETAL, &shades(&codes));
    let shared: Vec<Lab> = SHADES.map(lab).into_iter().chain(set.iter().copied()).collect();
    put(&mut sheet, RARE_TILE, &frame_codes(rare, backing, &shared));
    put(&mut sheet, POLLEN_TILE, &petal_codes(&small_petal(petal_turn(1)), &[POLLEN_CODE]));
    let mut proof_palette = palette.clone();
    proof_palette.extend(entries(pinks.chain(set).map(|colour| five(rgb_of(colour)))));
    palette.extend(entries(shared.into_iter().map(|colour| five(rgb_of(colour)))));
    Sprites { sheet, proof, palette, proof_palette }
}

/// A palette set: transparent black, the colours, black up to 16.
fn entries(colours: impl Iterator<Item = Rgb5>) -> Vec<Rgb5> {
    let mut set = vec![[0; 3]];
    set.extend(colours.take(15));
    set.resize(16, [0; 3]);
    set
}

/// Writes the 16 × 16 colour codes `codes` into tile `tile` of the sheet.
fn put(sheet: &mut [u8], tile: usize, codes: &[u8]) {
    for (row, codes) in codes.chunks(CELL).enumerate() {
        put_row(sheet, tile, row, codes);
    }
}

/// Writes 16 codes in row `row` from the top of tile `tile`.
fn put_row(sheet: &mut [u8], tile: usize, row: usize, codes: &[u8]) {
    let start = (tile / ROW_TILES * CELL + row) * SHEET_LINE + tile % ROW_TILES * CELL / 2;
    for (byte, pair) in sheet[start..].iter_mut().zip(codes.chunks(2)) {
        *byte = pair[0] << 4 | pair[1] & 0x0F;
    }
}

/// The turn of petal frame `frame`: eight turns over half a circle.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "a few frames")]
pub fn petal_turn(frame: usize) -> f32 {
    frame as f32 / PETAL_FRAMES as f32 / 2.0
}

/// A petal of the game turned by `turn`: 8 × 8 dots, each twice as wide and tall, because the game shows
/// it at half the size. So small the cherry's notch would make it an arrow: it is an oval.
#[must_use]
pub fn small_petal(turn: f32) -> Vec<bool> {
    let (sin, cos) = (turn * core::f32::consts::TAU).sin_cos();
    let centre = |at: usize| f32::from(u8::try_from(at / 2 * 2).unwrap_or(0)) - 7.0;
    (0..CELL * CELL)
        .map(|at| {
            let (x, y) = (centre(at % CELL), centre(at / CELL));
            let (u, v) = ((x * cos + y * sin) / 7.6, (-x * sin + y * cos) / 4.4);
            u * u + v * v <= 1.0
        })
        .collect()
}

/// A cherry petal turned by `turn` (in turns, 0–1): which of the 16 × 16 dots it covers, row by row.
#[must_use]
pub fn petal(turn: f32) -> Vec<bool> {
    let (sin, cos) = (turn * core::f32::consts::TAU).sin_cos();
    let inside = |x: f32, y: f32| {
        // Along the petal u, across it v; the notch at the tip.
        let (u, v) = ((x * cos + y * sin) / 7.0, (-x * sin + y * cos) / 4.2);
        let body = u * u + v * v * (1.0 + 0.6 * u).max(0.4) <= 1.0;
        let notch = u > 0.72 && v.abs() < 0.18;
        body && !notch
    };
    (0..CELL * CELL)
        .map(|at| {
            let (column, row) = (
                f32::from(u8::try_from(at % CELL).unwrap_or(0)),
                f32::from(u8::try_from(at / CELL).unwrap_or(0)),
            );
            let hits = (0..16u8)
                .filter(|sample| {
                    let x = column + (f32::from(sample % 4) + 0.5) / 4.0 - 8.0;
                    let y = row + (f32::from(sample / 4) + 0.5) / 4.0 - 8.0;
                    inside(x, y)
                })
                .count();
            hits >= 8
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A blossom cell: covered in a square of side `side` from the corner, two colours by rows.
    fn cell(side: usize) -> Cell {
        (0..CELL * CELL)
            .map(|at| {
                let (x, y) = (at % CELL, at / CELL);
                if x < side && y < side {
                    if y < side / 2 { [1.0, 0.0, 0.0, 1.0] } else { [0.0, 0.0, 1.0, 1.0] }
                } else {
                    [0.0; 4]
                }
            })
            .collect()
    }

    #[test]
    fn the_sheet_has_the_blossoms_and_the_petals_in_their_tiles_and_sets() {
        let cells: Vec<Cell> = (0..BLOSSOMS).map(|place| cell(6 + place)).collect();
        let frames = vec![vec![cell(4); FRAME_ROWS.len()]; BLOSSOMS];
        // Red on the left half, blue on the right.
        let half = |at: usize| if at % BLOOM < CELL { [1.0, 0.0, 0.0, 1.0] } else { [0.0, 0.0, 1.0, 1.0] };
        let blooms = vec![(0..BLOOM * BLOOM).map(half).collect::<Cell>(); BLOSSOMS];
        let sprites = sprites(&cells, &frames, &blooms, [&cell(9), &cell(9)], [200, 200, 200]);
        assert_eq!(sprites.sheet.len(), 16 * 1024, "a bank a season");
        // The first frame of the pair is in the colours of its blossom, four dots wide.
        let tile = |tile: usize, x: usize, y: usize| {
            let byte = sprites.sheet[tile / 16 * SHEET_LINE * CELL + y * SHEET_LINE + tile % 16 * 8 + x / 2];
            if x.is_multiple_of(2) { byte >> 4 } else { byte & 0x0F }
        };
        assert_eq!((tile(FIRST_FRAME, 0, 0), tile(FIRST_FRAME, 4, 0)), (sprites.sheet[0] >> 4, 0));
        let square = [(2, 1), (3, 1), (2, 2), (7, 7)].map(|(x, y)| tile(SQUARE_TILE, x, y));
        assert_eq!(square, [0, SQUARE_CODE, SQUARE_CODE, 0], "without its corners");
        assert_eq!(sprites.palette.len(), (BLOSSOMS + 1) * 16);
        assert_eq!(PETAL_SET, 15, "the petals take the last set");
        // Blossom 0: red above, blue below, two codes; dot (0, 0) is the high nibble of byte 0.
        let red = sprites.sheet[0] >> 4;
        let blue = sprites.sheet[5 * SHEET_LINE] >> 4;
        assert!(red != 0 && blue != 0 && red != blue);
        assert_eq!(sprites.palette[usize::from(red)], [31, 0, 0]);
        assert_eq!(sprites.palette[usize::from(blue)], [0, 0, 31]);
        // The blossoms that burst: the last half ends the sheet.
        for (half, code) in [(0, red), (1, blue)] {
            let first = FIRST_BLOOM + half;
            assert_eq!([tile(first, 0, 0), tile(first, 15, 31)], [code; 2]);
        }
        assert!(sprites.sheet.last().is_some_and(|&byte| byte != 0));
        assert_eq!(sprites.palette[0], [0, 0, 0], "code 0 is transparent");
        assert_eq!(sprites.sheet[15 * SHEET_LINE + 7], 0, "outside the blossom");
        // Blossom 5 starts at byte 40: its square is 11 dots wide, so byte 45's low nibble is dot 11.
        assert_ne!(sprites.sheet[5 * 8] >> 4, 0);
        assert_eq!(sprites.sheet[5 * 8 + 5] & 0x0F, 0);
        // The petals: lighter codes above, deeper below, in the petals' set.
        let petal = &sprites.proof[PETAL_TILE * 8..];
        let codes: Vec<u8> = (0..CELL)
            .flat_map(|y| {
                (0..8).flat_map(move |x| [petal[y * SHEET_LINE + x] >> 4, petal[y * SHEET_LINE + x] & 0x0F])
            })
            .collect();
        let (top, bottom) = (codes.iter().find(|&&c| c != 0), codes.iter().rev().find(|&&c| c != 0));
        assert!(top < bottom, "{top:?} {bottom:?}");
        let pinks = &sprites.proof_palette[BLOSSOMS * 16..];
        let shared = &sprites.palette[BLOSSOMS * 16..];
        assert_eq!(shared[1..=PETAL_SHADES], SHADES.map(five));
        assert_eq!(shared[PETAL_SHADES + 1..], pinks[PETAL_SHADES + 1..]);
        assert!(tile(RARE_TILE, 0, 0) != 0 && tile(POLLEN_TILE, 7, 7) == POLLEN_CODE);
        assert_eq!(pinks[1], five(PETAL_COLOURS[0]));
        assert_eq!(pinks[PETAL_SHADES], five(PETAL_COLOURS[1]));
        // The frosted bud, in the same set after the pinks.
        let frost = usize::from(tile(FROST_TILE, 0, 0));
        assert!(frost > PETAL_SHADES);
        assert_eq!(pinks[frost], [31, 0, 0]);
        // The game's petals are in the colours of their blossom: these have two.
        let codes: Vec<u8> =
            (0..CELL * CELL).map(|at| tile(FIRST_PETAL + 2 * TURNS, at % CELL, at / CELL)).collect();
        assert!(codes.contains(&red) && codes.contains(&blue), "{codes:?}");
    }

    #[test]
    fn the_petal_turns() {
        let shapes: Vec<Vec<bool>> = (0..PETAL_FRAMES).map(|frame| petal(petal_turn(frame))).collect();
        let counts: Vec<usize> =
            shapes.iter().map(|shape| shape.iter().filter(|&&dot| dot).count()).collect();
        assert!(counts.iter().all(|count| (40..120).contains(count)), "{counts:?}");
        assert_ne!(shapes[0], shapes[2]);
        let small = small_petal(0.0);
        assert!(small[7 * CELL + 2] && !small[2 * CELL + 7], "lying flat too");
        assert_ne!(small, small_petal(0.125));
        assert!(shapes[0][7 * CELL + 8] && !shapes[0][0], "lying flat, through the middle");
    }
}
