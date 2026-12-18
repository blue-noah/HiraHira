//! The font of the Amiga menu: EB Garamond, printable ASCII only, on the fixed colours 0–2.
//!
//! The master is written by the `amiga` example of `hirahira_render`: a grid of 16 × 6 cells, from
//! space to tilde, with the coverage of each pixel from 0 to 255, and a text with the pen origin
//! in the cell and the advance of each letter. Here the coverage becomes three ink tones, meant
//! for the washi paper, each on the nearest of the three fixed screen colours ([`TEXT_INKS`]: the
//! tone at 1/3 falls on the paper), and the mask.
//!
//! The `.metrics` file, all numbers 16-bit big-endian:
//!
//! | byte | content |
//! |------|---------|
//! | 0    | `HHFM` |
//! | 4    | version, 1 |
//! | 6    | the first character, 32, and how many there are, 95 |
//! | 10   | width and height of a cell, columns of the grid, 16 |
//! | 16   | the x of the pen in the cell and the row of the baseline |
//! | 20   | for each character: the advance in sixteenths of a pixel and the width of the ink from the left edge of the cell |
//!
//! The letter of character `c` sits in cell `c − 32`, column `(c − 32) % 16`, row
//! `(c − 32) / 16`; it is drawn with the cell's corner at `pen − origin`.

use image::GrayImage;

use super::palette::TEXT_INKS;
use super::planar::Sheet;

/// The first character: the space.
pub const FIRST: u8 = 0x20;
/// The characters: up to the tilde.
pub const COUNT: u8 = 95;
/// The columns of the grid.
pub const COLUMNS: u16 = 16;
/// The rows of the grid.
pub const ROWS: u16 = 6;
/// The coverages from which a pixel takes the full ink, the ink at 2/3 and at 1/3; below the last
/// one it stays transparent.
pub const LEVELS: [u8; 3] = [191, 115, 51];

/// The pen origin in the cell and the advance of each character, in pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Metrics {
    /// The x of the pen in the cell.
    pub origin: u16,
    /// The row of the baseline in the cell.
    pub baseline: u16,
    /// The advance of each character from the space to the tilde.
    pub advances: Vec<f32>,
}

/// Reads the master's text: a line `origin <x> <baseline>`, then a line `<code> <advance>` per
/// character, in order.
///
/// # Errors
///
/// A line cannot be read, or some characters are missing.
pub fn metrics(text: &str) -> Result<Metrics, &'static str> {
    let mut lines = text.lines();
    let origin: Vec<&str> = lines.next().unwrap_or_default().split_whitespace().collect();
    let [_, x, baseline] = origin.as_slice() else { return Err("the origin line is missing") };
    let origin = x.parse().map_err(|_| "invalid origin")?;
    let baseline = baseline.parse().map_err(|_| "invalid baseline")?;
    let mut advances = Vec::new();
    for (line, code) in lines.zip(FIRST..FIRST + COUNT) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [number, advance] = fields.as_slice() else { return Err("invalid character line") };
        if number.parse::<u8>() != Ok(code) {
            return Err("characters out of order");
        }
        advances.push(advance.parse().map_err(|_| "invalid advance")?);
    }
    if advances.len() != usize::from(COUNT) {
        return Err("some characters are missing");
    }
    Ok(Metrics { origin, baseline, advances })
}

/// The sheet of the letters: ink in three tones where the coverage reaches [`LEVELS`].
///
/// # Errors
///
/// The master is not a grid of 16 × 6 cells.
pub fn sheet(master: &GrayImage) -> Result<Sheet, &'static str> {
    let (width, height) = (master.width(), master.height());
    if width == 0 || height == 0 || width % u32::from(COLUMNS) != 0 || height % u32::from(ROWS) != 0 {
        return Err("the master is not a grid of 16 × 6 cells");
    }
    let cell = (
        u16::try_from(width / u32::from(COLUMNS)).map_err(|_| "cells too large")?,
        u16::try_from(height / u32::from(ROWS)).map_err(|_| "cells too large")?,
    );
    let mut sheet = Sheet::new(cell, (COLUMNS, ROWS));
    for (at, pixel) in master.pixels().enumerate() {
        if let Some(level) = LEVELS.iter().position(|&level| pixel.0[0] >= level) {
            sheet.pixels[at] = TEXT_INKS[level + 1];
            sheet.mask[at] = true;
        }
    }
    Ok(sheet)
}

/// The `.metrics` file of the font.
#[must_use]
pub fn encode(metrics: &Metrics, sheet: &Sheet) -> Vec<u8> {
    let mut file = b"HHFM".to_vec();
    let header = [
        1,
        u16::from(FIRST),
        u16::from(COUNT),
        sheet.cell.0,
        sheet.cell.1,
        COLUMNS,
        metrics.origin,
        metrics.baseline,
    ];
    for value in header {
        file.extend_from_slice(&value.to_be_bytes());
    }
    let width = usize::from(sheet.width());
    let (cell_width, cell_height) = (usize::from(sheet.cell.0), usize::from(sheet.cell.1));
    for (index, advance) in metrics.advances.iter().enumerate() {
        let (left, top) = ((index % 16) * cell_width, (index / 16) * cell_height);
        let ink = (0..cell_width)
            .filter(|x| (0..cell_height).any(|y| sheet.mask[(top + y) * width + left + x]))
            .max()
            .map_or(0, |x| x + 1);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "small advances")]
        let sixteenths = (advance * 16.0).round().clamp(0.0, f32::from(u16::MAX)) as u16;
        file.extend_from_slice(&sixteenths.to_be_bytes());
        file.extend_from_slice(&u16::try_from(ink).unwrap_or(u16::MAX).to_be_bytes());
    }
    file
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    fn text() -> String {
        let mut text = String::from("origin 2 17\n");
        for code in FIRST..FIRST + COUNT {
            writeln!(text, "{code} {}.5", code % 7).unwrap();
        }
        text
    }

    #[test]
    fn the_metrics_text_gives_origin_baseline_and_advances() {
        let metrics = metrics(&text()).unwrap();
        assert_eq!((metrics.origin, metrics.baseline), (2, 17));
        assert_eq!(metrics.advances.len(), 95);
        assert!((metrics.advances[0] - 4.5).abs() < f32::EPSILON, "32 % 7 = 4");
    }

    #[test]
    fn a_broken_metrics_text_is_reported() {
        let cases = [
            ("", "the origin line is missing"),
            ("origin x 1", "invalid origin"),
            ("origin 1 y", "invalid baseline"),
            ("origin 1 1\n32", "invalid character line"),
            ("origin 1 1\n33 1", "characters out of order"),
            ("origin 1 1\n32 z", "invalid advance"),
            ("origin 1 1\n32 1", "some characters are missing"),
        ];
        for (text, error) in cases {
            assert_eq!(metrics(text), Err(error), "{text:?}");
        }
    }

    #[test]
    fn coverage_becomes_three_inks_and_the_mask() {
        let master = GrayImage::from_fn(32, 12, |x, _| image::Luma([[255, 150, 80, 20][(x % 4) as usize]]));
        let sheet = sheet(&master).unwrap();
        assert_eq!((sheet.cell, sheet.grid), ((2, 2), (16, 6)));
        assert_eq!(&sheet.pixels[0..4], &[0, 1, 2, 0], "the tone at 1/3 falls on the paper");
        assert_eq!(&sheet.mask[0..4], &[true, true, true, false]);
    }

    #[test]
    fn a_master_that_is_not_a_grid_is_refused() {
        let error = Err("the master is not a grid of 16 × 6 cells");
        assert_eq!(sheet(&GrayImage::new(30, 12)), error);
        assert_eq!(sheet(&GrayImage::new(32, 13)), error);
        assert_eq!(sheet(&GrayImage::new(0, 0)), error);
        assert_eq!(sheet(&GrayImage::new(16 * 70_000, 6)), Err("cells too large"));
        assert_eq!(sheet(&GrayImage::new(16, 6 * 70_000)), Err("cells too large"));
    }

    #[test]
    fn the_metrics_file_has_the_header_and_advance_and_ink_width_of_each_letter() {
        let master = GrayImage::from_fn(64, 24, |x, y| image::Luma([if x == 1 && y < 4 { 255 } else { 0 }]));
        let sheet = sheet(&master).unwrap();
        let metrics = metrics(&text()).unwrap();
        let file = encode(&metrics, &sheet);
        let words: Vec<u16> =
            file[4..].chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
        assert_eq!(&file[0..4], b"HHFM");
        assert_eq!(&words[0..8], &[1, 32, 95, 4, 4, 16, 2, 17]);
        assert_eq!(words.len(), 8 + 2 * 95);
        assert_eq!(&words[8..10], &[72, 2], "the space advances 4.5 pixels; the ink reaches column 1");
        assert_eq!(words[11], 0, "the second cell is empty");
    }
}
