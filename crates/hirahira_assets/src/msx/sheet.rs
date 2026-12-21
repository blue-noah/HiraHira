//! What the proof of concept draws over the painting at run time on SCREEN 11: the blossoms and the
//! text, as pairs of colour and mask for the command engine, and the 16-colour palette.
//!
//! **Drawing over YJK.** A blossom or a letter is drawn with two `LMMM` copies from page 1: the
//! mask with `AND`, then the colour with `OR`. In a group of four pixels the flower covers
//! entirely, the mask is `0x00` and the colour is the flower in YJK, with its own chroma: rich
//! colours. In a group it covers only in part, the flower's pixels become palette pixels (YAE):
//! the mask `0x07` keeps the chroma bits of the painting underneath, which its other pixels still
//! need, and the colour adds the palette index and the YAE bit. Elsewhere the mask is `0xFF` and
//! the colour `0x00`: the painting stays.
//!
//! **The palette** has 16 colours of 5 bits per channel, the V9968's extended palette
//! ([`palette`]): 0 is left black, 1 and 2 are the ink and the ink on the wood at half, and 3–15
//! the rims of the blossoms, chosen with k-means in Oklab among the pixels that will be palette
//! pixels.

use super::super::amiga::colour::{Lab, from_linear, lab, mix, rgb_of, to_linear};
use super::super::amiga::font::{Font, Style, line, tone, weight};
use super::super::amiga::quantize;
use super::super::amiga::resample::{Filter, Linear, Mapping, resample};
use super::scene::{CELL, INK, PIXEL_ASPECT, WOOD};
use super::yjk::{ATTRIBUTE, Mode, Rgb5, Table, eight5, encode_group, five};

/// The blossoms of the proof: the six places of the season, open.
pub const BLOSSOMS: usize = 6;
/// The palette index of the ink.
pub const INK_INDEX: u8 = 1;
/// The palette index of the ink at half on the wood.
pub const INK_HALF_INDEX: u8 = 2;
/// The first palette index of the blossoms' rims.
pub const RIM_START: u8 = 3;
/// A pixel belongs to the blossom from this coverage.
pub const COVERED: f32 = 0.5;
/// The k-means rounds of the palettes.
pub const ROUNDS: usize = 10;

/// A blossom reduced to the cell: 16 × 16 pixels in linear light with premultiplied alpha.
pub type Cell = Vec<Linear>;

/// The six open blossoms from the full-colour cells of the Amiga (`cells/blossoms-<season>.png`),
/// `side` pixels per cell, the places in the columns of the first row, reduced to [`CELL`].
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "cell sizes")]
pub fn blossoms(sheet: &image::RgbaImage, side: u32) -> Vec<Cell> {
    (0..u32::try_from(BLOSSOMS).unwrap_or(0))
        .map(|place| {
            let pixels: Vec<Linear> = (0..side * side)
                .map(|at| {
                    let [r, g, b, a] = sheet.get_pixel(place * side + at % side, at / side).0;
                    let alpha = f32::from(a) / 255.0;
                    let [r, g, b] = [r, g, b].map(|c| to_linear(f32::from(c) / 255.0) * alpha);
                    [r, g, b, alpha]
                })
                .collect();
            let step = side as f32 / CELL as f32;
            resample(&pixels, side as usize, (CELL, CELL), Mapping::uniform(step), Filter::Area)
        })
        .collect()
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

/// Whether each group of four pixels of a cell row is covered entirely by the blossom.
fn whole(cell: &Cell, row: usize, group: usize) -> bool {
    (0..4).all(|x| cell[row * CELL + group * 4 + x][3] >= COVERED)
}

/// The pixels of the cells that will be palette pixels: in groups covered only in part.
#[must_use]
pub fn rims(cells: &[Cell], backing: [u8; 3]) -> Vec<Lab> {
    let mut colours = Vec::new();
    for cell in cells {
        for row in 0..CELL {
            for group in (0..CELL / 4).filter(|&group| !whole(cell, row, group)) {
                let pixels = &cell[row * CELL + group * 4..row * CELL + group * 4 + 4];
                colours.extend(pixels.iter().filter(|p| p[3] >= COVERED).map(|&p| lab(over(p, backing))));
            }
        }
    }
    colours
}

/// The two inks: the ink and the ink at half on the ema's wood.
#[must_use]
pub fn inks() -> [Rgb5; 2] {
    [five(INK), five(rgb_of(mix(lab(INK), lab(WOOD[0]), 0.5)))]
}

/// The palette: black, the inks and the rims of `rims`.
#[must_use]
pub fn palette(rims: &[Lab]) -> [Rgb5; 16] {
    let mut palette = [[0; 3]; 16];
    let [ink, half] = inks();
    palette[usize::from(INK_INDEX)] = ink;
    palette[usize::from(INK_HALF_INDEX)] = half;
    let count = palette.len() - usize::from(RIM_START);
    for (slot, colour) in
        palette[usize::from(RIM_START)..].iter_mut().zip(quantize::palette(rims, count, ROUNDS))
    {
        *slot = five(rgb_of(colour));
    }
    palette
}

/// A blossom for the command engine: the mask and the colour, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    /// The width and the height.
    pub width: usize,
    pub height: usize,
    /// The bytes `AND`ed into the screen.
    pub mask: Vec<u8>,
    /// The bytes then `OR`ed into it.
    pub colour: Vec<u8>,
}

/// The blossom `cell` as a stamp, its whole groups in YJK over `backing`, the others on
/// `palette`'s rims.
#[must_use]
pub fn stamp(table: &Table, cell: &Cell, backing: [u8; 3], palette: &[Rgb5; 16]) -> Stamp {
    let rims: Vec<Lab> = palette[usize::from(RIM_START)..].iter().map(|&c| lab(eight5(c))).collect();
    let mut mask = vec![0xFF; CELL * CELL];
    let mut colour = vec![0; CELL * CELL];
    for row in 0..CELL {
        for group in 0..CELL / 4 {
            let at = row * CELL + group * 4;
            if whole(cell, row, group) {
                let targets = [0, 1, 2, 3].map(|x| over(cell[at + x], backing).map(f32::from));
                let (bytes, _) = encode_group(table, Mode::Yae, targets);
                mask[at..at + 4].fill(0);
                colour[at..at + 4].copy_from_slice(&bytes);
                continue;
            }
            for x in (0..4).filter(|&x| cell[at + x][3] >= COVERED) {
                let rim = super::super::amiga::colour::nearest(&rims, lab(over(cell[at + x], backing)));
                let index = RIM_START + u8::try_from(rim).unwrap_or(0);
                mask[at + x] = 0x07;
                colour[at + x] = (index << 4) | ATTRIBUTE;
            }
        }
    }
    Stamp { width: CELL, height: CELL, mask, colour }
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
        return Stamp { width: 0, height: 0, mask: Vec::new(), colour: Vec::new() };
    };
    let (width, height) = (right + 1 - left, bottom + 1 - top);
    let mut stamp =
        Stamp { width, height, mask: vec![0xFF; width * height], colour: vec![0; width * height] };
    for y in 0..height {
        for x in 0..width {
            if let Some(shade) = tones[(top + y) * coverage.width + left + x] {
                let index = if shade == 0 { INK_INDEX } else { INK_HALF_INDEX };
                stamp.mask[y * width + x] = 0x07;
                stamp.colour[y * width + x] = (index << 4) | ATTRIBUTE;
            }
        }
    }
    stamp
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
    fn whole_groups_are_yjk_and_rims_are_palette_pixels_that_keep_the_chroma() {
        let cells = blossoms(&sheet(40), 40);
        let backing = [230, 220, 200];
        let rims = rims(&cells, backing);
        assert!(!rims.is_empty());
        let palette = palette(&rims);
        assert_eq!(palette[0], [0, 0, 0]);
        assert_eq!(palette[usize::from(INK_INDEX)], inks()[0]);
        let table = Table::new();
        let stamp = stamp(&table, &cells[5], backing, &palette);
        assert_eq!((stamp.width, stamp.height), (CELL, CELL));
        let (centre, corner) = (8 * CELL + 8, 0);
        assert_eq!((stamp.mask[centre], stamp.colour[centre] & ATTRIBUTE), (0x00, 0), "YJK inside");
        assert_eq!((stamp.mask[corner], stamp.colour[corner]), (0xFF, 0x00), "the painting stays");
        let rim = (0..CELL * CELL).find(|&at| stamp.mask[at] == 0x07).expect("a rim pixel");
        assert!(stamp.colour[rim] & ATTRIBUTE != 0 && stamp.colour[rim] >> 4 >= RIM_START);
        assert_eq!(stamp.colour[rim] & 0x07, 0, "the chroma bits come from the screen");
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
        assert!(stamp.mask.iter().all(|&mask| mask == 0x07 || mask == 0xFF));
        let indices: Vec<u8> = stamp.colour.iter().filter(|&&c| c != 0).map(|c| c >> 4).collect();
        assert!(indices.contains(&INK_INDEX) && indices.contains(&INK_HALF_INDEX));
        assert_eq!(text(" ", 12).width, 0, "a blank text has no ink");
    }
}
