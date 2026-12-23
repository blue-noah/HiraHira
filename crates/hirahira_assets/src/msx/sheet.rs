//! What the proof of concept draws over the painting at run time: the blossoms and the texts, as
//! stamps for the command engine's `LMMM` copies with `TIMP` from page 1 of the VRAM.
//!
//! A stamp is one byte a pixel, a palette index ([`super::epal`]); 0 is transparent, and the copy
//! leaves the painting there. A blossom's pixels are the nearest colours of the painting's
//! palette, a letter's the inks.

use super::super::amiga::colour::{from_linear, lab, to_linear};
use super::super::amiga::font::{Font, Style, line, tone, weight};
use super::super::amiga::resample::{Filter, Linear, Mapping, resample};
use super::epal::{INK_HALF_INDEX, INK_INDEX, LIGHT_INDEX, Rgb5, labs, nearest_index};
use super::scene::{CELL, PIXEL_ASPECT, WIDTH};
use super::{DIGIT, DIGIT_EM};

/// The blossoms of the proof: the six places of the season, open.
pub const BLOSSOMS: usize = 6;
/// A pixel belongs to the blossom from this coverage.
pub const COVERED: f32 = 0.5;

/// A blossom reduced to the cell: 16 × 16 pixels in linear light with premultiplied alpha.
pub type Cell = Vec<Linear>;

/// The [`BLOSSOMS`] of the first row of the Amiga's sheet, reduced to the cell.
#[must_use]
pub fn blossoms(sheet: &image::RgbaImage, side: u32) -> Vec<Cell> {
    (0..u32::try_from(BLOSSOMS).unwrap_or(0)).map(|place| cell(sheet, side, (place, 0))).collect()
}

/// The cell at (column, row) `place` of the Amiga's sheet, whose cells are `side` pixels wide,
/// reduced to [`CELL`]: premultiplied linear colours.
#[must_use]
pub fn cell(sheet: &image::RgbaImage, side: u32, place: (u32, u32)) -> Cell {
    reduced(sheet, side, place, CELL)
}

/// The same cell on `dots` dots a side.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "cell sizes")]
pub fn reduced(sheet: &image::RgbaImage, side: u32, place: (u32, u32), dots: usize) -> Cell {
    let pixels: Vec<Linear> = (0..side * side)
        .map(|at| {
            let [r, g, b, a] = sheet.get_pixel(place.0 * side + at % side, place.1 * side + at / side).0;
            let alpha = f32::from(a) / 255.0;
            let [r, g, b] = [r, g, b].map(|c| to_linear(f32::from(c) / 255.0) * alpha);
            [r, g, b, alpha]
        })
        .collect();
    let step = side as f32 / dots as f32;
    resample(&pixels, side as usize, (dots, dots), Mapping::uniform(step), Filter::Area)
}

/// The colour of a pixel of a cell, in 8 bits: over `backing` by its coverage.
#[must_use]
pub fn over([r, g, b, alpha]: Linear, backing: [u8; 3]) -> [u8; 3] {
    let under = backing.map(|c| to_linear(f32::from(c) / 255.0));
    let mut out = [0; 3];
    for (channel, (value, under)) in out.iter_mut().zip([r, g, b].into_iter().zip(under)) {
        *channel = super::eight(from_linear((value + under * (1.0 - alpha)).clamp(0.0, 1.0)));
    }
    out
}

/// A blossom or a text for a `TIMP` copy: its palette indices, row by row, 0 where it is not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    /// The width and the height.
    pub width: usize,
    pub height: usize,
    /// The indices.
    pub bytes: Vec<u8>,
}

/// The blossom `cell` as a stamp: its pixels over `backing` in the nearest colours of `palette`.
#[must_use]
pub fn stamp(cell: &Cell, backing: [u8; 3], palette: &[Rgb5]) -> Stamp {
    let labs = labs(palette);
    let bytes = cell
        .iter()
        .map(|&dot| if dot[3] >= COVERED { nearest_index(&labs, lab(over(dot, backing))) } else { 0 })
        .collect();
    Stamp { width: CELL, height: CELL, bytes }
}

/// Draws `stamp` into the screen bytes `screen` at `(x, y)` as a `TIMP` copy does: its zeros
/// leave the screen as it is.
pub fn draw(screen: &mut [u8], x: usize, y: usize, stamp: &Stamp) {
    for row in 0..stamp.height {
        for column in 0..stamp.width {
            let byte = stamp.bytes[row * stamp.width + column];
            if byte != 0 {
                screen[(y + row) * WIDTH + x + column] = byte;
            }
        }
    }
}

/// The ten digits of the scores, each in a cell of [`DIGIT`] and as `ink` makes it.
#[must_use]
pub fn digits(ink: impl Fn(Stamp) -> Stamp) -> Stamp {
    let (width, height) = (10 * DIGIT.0, DIGIT.1);
    let mut bytes = vec![0; width * height];
    for digit in 0..10 {
        let stamp = ink(text(&digit.to_string(), DIGIT_EM));
        let left = digit * DIGIT.0 + DIGIT.0.saturating_sub(stamp.width) / 2;
        let top = height.saturating_sub(stamp.height);
        let across = stamp.width.min(DIGIT.0);
        for (row, line) in stamp.bytes.chunks_exact(stamp.width).take(height).enumerate() {
            let at = (top + row) * width + left;
            bytes[at..at + across].copy_from_slice(&line[..across]);
        }
    }
    Stamp { width, height, bytes }
}

/// The same `stamp` in the light inks, for the dark field, with a dark shadow a dot to the right and
/// below: a dot larger on both sides.
#[must_use]
pub fn light(stamp: &Stamp) -> Stamp {
    let (width, height) = (stamp.width + 1, stamp.height + 1);
    let ink = |x: usize, y: usize| {
        if x < stamp.width && y < stamp.height { stamp.bytes[y * stamp.width + x] } else { 0 }
    };
    let bytes = (0..width * height)
        .map(|at| {
            let (x, y) = (at % width, at / width);
            match ink(x, y) {
                0 if x > 0 && y > 0 && ink(x - 1, y - 1) != 0 => INK_INDEX,
                0 => 0,
                dark => dark + LIGHT_INDEX - INK_INDEX,
            }
        })
        .collect();
    Stamp { width, height, bytes }
}

/// `text` in EB Garamond with an em of `size` pixels, for the MSX's wide pixels, as a stamp in
/// the inks: full ink where it covers from 3/4, the ink at half from 1/4. Cropped to the ink.
#[must_use]
pub fn text(text: &str, size: u16) -> Stamp {
    let font = Font::garamond(Style { size, weight: weight(size), squeeze: 1.0 / PIXEL_ASPECT });
    let coverage = line(&font, text);
    let tones: Vec<Option<u8>> = coverage.values.iter().map(|&value| tone(value, 3)).collect();
    let inked = |x: usize, y: usize| tones[y * coverage.width + x].is_some();
    let columns: Vec<usize> =
        (0..coverage.width).filter(|&x| (0..coverage.height).any(|y| inked(x, y))).collect();
    let rows: Vec<usize> =
        (0..coverage.height).filter(|&y| (0..coverage.width).any(|x| inked(x, y))).collect();
    let (Some(&left), Some(&right), Some(&top), Some(&bottom)) =
        (columns.first(), columns.last(), rows.first(), rows.last())
    else {
        return Stamp { width: 0, height: 0, bytes: Vec::new() };
    };
    let (width, height) = (right + 1 - left, bottom + 1 - top);
    let bytes = (0..width * height)
        .map(|at| match tones[(top + at / width) * coverage.width + left + at % width] {
            Some(0) => INK_INDEX,
            Some(_) => INK_HALF_INDEX,
            None => 0,
        })
        .collect();
    Stamp { width, height, bytes }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    /// A sheet of `side`-pixel cells: in place `p` a square of side `side / 2 + p`, centred, in
    /// a colour of its own; transparent around.
    fn sheet(side: u32) -> RgbaImage {
        RgbaImage::from_fn(side * 7, side * 2, |x, y| {
            let (place, (cx, cy)) = (x / side, (x % side, y));
            let half = u32::midpoint(side / 2, place);
            let inside = y < side
                && cx + half >= side / 2
                && cx < side / 2 + half
                && cy + half >= side / 2
                && cy < side / 2 + half;
            let shade = u8::try_from(40 * place).unwrap();
            if inside { Rgba([200, shade, 255 - shade, 255]) } else { Rgba([0, 0, 0, 0]) }
        })
    }

    #[test]
    fn the_blossoms_are_reduced_to_the_cell() {
        let cells = blossoms(&sheet(40), 40);
        assert_eq!(cells.len(), BLOSSOMS);
        assert!(cells.iter().all(|cell| cell.len() == CELL * CELL));
        assert!(cells[0][8 * CELL + 8][3] > 0.99, "the centre is covered");
        assert!(cells[0][0][3] < 0.01, "the corner is empty");
    }

    #[test]
    fn a_pixel_is_laid_over_the_backing_by_its_coverage() {
        assert_eq!(over([1.0, 0.0, 0.0, 1.0], [0, 0, 255]), [255, 0, 0]);
        assert_eq!(over([0.0, 0.0, 0.0, 0.0], [10, 20, 30]), [10, 20, 30]);
    }

    #[test]
    fn a_blossom_takes_the_nearest_colours_and_is_drawn_without_its_zeros() {
        let mut cell: Cell = vec![[0.0; 4]; CELL * CELL];
        cell[CELL + 1] = [0.0, 0.0, 0.0, 1.0];
        let palette = vec![[0, 0, 0], [31, 31, 31], [0, 0, 1]];
        let stamp = stamp(&cell, [255, 255, 255], &palette);
        assert_eq!((stamp.width, stamp.height), (CELL, CELL));
        assert_eq!(stamp.bytes[CELL + 1], 2, "black is the nearest, entry 0 left out");
        assert_eq!(stamp.bytes.iter().filter(|&&byte| byte != 0).count(), 1);
        let mut screen = vec![7; WIDTH * CELL];
        draw(&mut screen, 3, 0, &stamp);
        assert_eq!(screen[WIDTH + 4], 2);
        assert_eq!(screen.iter().filter(|&&byte| byte != 7).count(), 1, "the zeros are left out");
    }

    #[test]
    fn the_text_is_cropped_to_its_ink_in_two_inks() {
        let stamp = text("HiraHira", 16);
        assert!(
            stamp.width > 30 && stamp.width < 90 && stamp.height <= 16,
            "{}×{}",
            stamp.width,
            stamp.height
        );
        assert!(stamp.bytes.iter().all(|&byte| [0, INK_INDEX, INK_HALF_INDEX].contains(&byte)));
        assert!(stamp.bytes.contains(&INK_INDEX) && stamp.bytes.contains(&INK_HALF_INDEX));
        assert_eq!(text(" ", 12).width, 0, "a blank text has no ink");
    }

    #[test]
    fn the_light_text_has_a_shadow_and_the_digits_keep_their_cells() {
        let dot = Stamp { width: 1, height: 1, bytes: vec![INK_INDEX] };
        let light_dot = light(&dot);
        assert_eq!((light_dot.width, light_dot.height), (2, 2));
        assert_eq!(light_dot.bytes, [LIGHT_INDEX, 0, 0, INK_INDEX]);
        for digits in [digits(|stamp| stamp), digits(|stamp| light(&stamp))] {
            assert_eq!((digits.width, digits.height), (10 * DIGIT.0, DIGIT.1));
            for digit in 0..10 {
                let drawn = |at: &usize| (at % digits.width) / DIGIT.0 == digit && digits.bytes[*at] != 0;
                assert!((0..digits.bytes.len()).filter(drawn).count() > 8, "{digit}");
            }
        }
    }
}
