//! The screen of the proof of concept, 256 × 212 on the V9968: where field and ema are, and the
//! painting with them painted on top, before it is encoded for SCREEN 11 or SCREEN 8.
//!
//! The MSX pixel is wider than it is tall: at 256 pixels per line the dot clock is 5.37 MHz, and a
//! square pixel on NTSC would take 6.14, so a pixel is about 8/7 of its height wide
//! ([`PIXEL_ASPECT`]). The painting is cropped to the screen's shape with that in mind and
//! reduced with Lanczos in linear light, as on the Amiga.
//!
//! The field is 6 × 12 cells of 16 pixels, 96 × 192, on a 4-pixel boundary so that a cell is
//! whole YJK groups. Under it the painting shows through washi paper ([`PAPER`], [`PAPER_SHARE`]),
//! inside a silk border of the season with lacquered rods above and below, as a kakejiku; the ema
//! is a board of light wood on the right, with a roof.

use hirahira_garden::Dress;
use image::RgbImage;

use super::super::amiga::colour::{from_linear, lab, mix, rgb_of, to_linear};
use super::super::amiga::resample::{Filter, Linear, Mapping, convolve};

/// The screen's width.
pub const WIDTH: usize = 256;
/// The screen's height: 212 lines.
pub const HEIGHT: usize = 212;
/// How much wider than tall an MSX pixel is.
pub const PIXEL_ASPECT: f32 = 8.0 / 7.0;
/// The side of a cell.
pub const CELL: usize = 16;

/// A rectangle of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    /// The left column and the top row.
    pub x: usize,
    pub y: usize,
    /// The width and the height.
    pub width: usize,
    pub height: usize,
}

impl Rect {
    /// Whether the pixel `(x, y)` is inside.
    #[must_use]
    pub const fn contains(&self, x: usize, y: usize) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /// The rectangle grown by `by` on every side.
    #[must_use]
    pub const fn grown(&self, by: usize) -> Self {
        Self { x: self.x - by, y: self.y - by, width: self.width + 2 * by, height: self.height + 2 * by }
    }
}

/// The field: 6 × 12 cells.
pub const FIELD: Rect = Rect { x: 32, y: 10, width: 6 * CELL, height: 12 * CELL };
/// The silk around the field.
pub const SILK: usize = 3;
/// The rods above and below the silk: how tall, and how far past the silk on each side.
pub const ROD: (usize, usize) = (3, 4);
/// The ema's board.
pub const EMA: Rect = Rect { x: 156, y: 40, width: 84, height: 96 };
/// The ema's roof, above the board: how tall, and how far past the board on each side.
pub const ROOF: (usize, usize) = (8, 6);

/// The washi paper, as on the Amiga.
pub const PAPER: [u8; 3] = [242, 235, 217];
/// The ink, as on the Amiga.
pub const INK: [u8; 3] = [38, 28, 23];
/// How much of the paper covers the painting in the field.
pub const PAPER_SHARE: f32 = 0.62;
/// The wood of the ema: the board, its rim and the roof.
pub const WOOD: [[u8; 3]; 3] = [[206, 188, 163], [115, 82, 64], [84, 61, 46]];
/// The lacquer of the rods.
pub const LACQUER: [u8; 3] = [77, 56, 46];

/// The part of the `width` × `height` painting that fills the screen, centred: x, y, width, height.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "image measurements"
)]
pub fn crop(width: u32, height: u32) -> (u32, u32, u32, u32) {
    let aspect = WIDTH as f32 * PIXEL_ASPECT / HEIGHT as f32;
    let wide = (height as f32 * aspect).round() as u32;
    if wide <= width {
        return ((width - wide) / 2, 0, wide, height);
    }
    let tall = (width as f32 / aspect).round() as u32;
    (0, (height - tall) / 2, width, tall)
}

/// The painting cropped and reduced to the screen, in 8-bit colours.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "image measurements")]
pub fn reduce(image: &RgbImage) -> Vec<[u8; 3]> {
    let (left, top, width, height) = crop(image.width(), image.height());
    let cut: Vec<Linear> = (top..top + height)
        .flat_map(|row| (left..left + width).map(move |column| (column, row)))
        .map(|(column, row)| {
            let [r, g, b] = image.get_pixel(column, row).0.map(|c| to_linear(f32::from(c) / 255.0));
            [r, g, b, 1.0]
        })
        .collect();
    let mapping =
        Mapping { step: [width as f32 / WIDTH as f32, height as f32 / HEIGHT as f32], shift: [0.0, 0.0] };
    convolve(&cut, width as usize, (WIDTH, HEIGHT), mapping, Filter::Lanczos3)
        .into_iter()
        .map(|[r, g, b, alpha]| {
            [r, g, b].map(|c| super::eight(from_linear((c / alpha.max(f32::EPSILON)).clamp(0.0, 1.0))))
        })
        .collect()
}

/// The screen: the painting `screen` with the field's paper, the kakejiku and the ema of `dress`.
#[must_use]
pub fn dress(screen: &[[u8; 3]], dress: &Dress) -> Vec<[u8; 3]> {
    let silk = FIELD.grown(SILK);
    let rods = [
        Rect { x: silk.x - ROD.1, y: silk.y - ROD.0, width: silk.width + 2 * ROD.1, height: ROD.0 },
        Rect { x: silk.x - ROD.1, y: silk.y + silk.height, width: silk.width + 2 * ROD.1, height: ROD.0 },
    ];
    let roof = Rect { x: EMA.x - ROOF.1, y: EMA.y - ROOF.0, width: EMA.width + 2 * ROOF.1, height: ROOF.0 };
    let paper = lab(PAPER);
    screen
        .iter()
        .enumerate()
        .map(|(at, &pixel)| {
            let (x, y) = (at % WIDTH, at / WIDTH);
            if FIELD.contains(x, y) {
                rgb_of(mix(lab(pixel), paper, PAPER_SHARE))
            } else if silk.contains(x, y) {
                dress.silk
            } else if rods.iter().any(|rod| rod.contains(x, y)) {
                LACQUER
            } else if EMA.contains(x, y) {
                let rim = !(EMA.x + 2..EMA.x + EMA.width - 2).contains(&x) || y >= EMA.y + EMA.height - 2;
                if rim { WOOD[1] } else { WOOD[0] }
            } else if roof.contains(x, y) {
                // A roof that narrows upwards: one pixel per row on each side.
                let inset = ROOF.0 - (y - roof.y);
                if x >= roof.x + inset && x < roof.x + roof.width - inset { WOOD[2] } else { pixel }
            } else {
                pixel
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hirahira_garden::JAPANESE_GARDEN;

    #[test]
    fn the_crop_keeps_the_screen_s_shape_from_wide_and_tall_paintings() {
        let (x, y, width, height) = crop(1280, 720);
        assert_eq!((y, height), (0, 720));
        assert_eq!(x, (1280 - width) / 2);
        assert!((f64::from(width) / 720.0 - 256.0 * 8.0 / 7.0 / 212.0).abs() < 0.01);
        let (x, y, width, height) = crop(100, 400);
        assert_eq!((x, width), (0, 100));
        assert_eq!(y, (400 - height) / 2);
    }

    #[test]
    fn the_field_cells_are_whole_yjk_groups_and_everything_fits() {
        assert_eq!(FIELD.x % 4, 0);
        assert_eq!(CELL % 4, 0);
        let silk = FIELD.grown(SILK);
        assert!(silk.y >= ROD.0 && silk.y + silk.height + ROD.0 <= HEIGHT);
        assert!(silk.x + silk.width + ROD.1 < EMA.x - ROOF.1);
        assert!(EMA.x + EMA.width + ROOF.1 <= WIDTH && EMA.y >= ROOF.0);
    }

    #[test]
    fn a_flat_painting_is_reduced_flat() {
        let image = RgbImage::from_pixel(64, 36, image::Rgb([90, 140, 200]));
        let screen = reduce(&image);
        assert_eq!(screen.len(), WIDTH * HEIGHT);
        assert!(screen.iter().all(|pixel| pixel.iter().zip([90, 140, 200]).all(|(a, b)| a.abs_diff(b) <= 1)));
        let tall = reduce(&RgbImage::from_pixel(20, 60, image::Rgb([10, 20, 30])));
        assert_eq!(tall.len(), WIDTH * HEIGHT);
    }

    #[test]
    fn the_dress_puts_paper_silk_rods_and_ema_in_their_places() {
        let dress_of = JAPANESE_GARDEN.seasons[0].dress;
        let screen = dress(&vec![[0, 0, 0]; WIDTH * HEIGHT], &dress_of);
        let at = |x: usize, y: usize| screen[y * WIDTH + x];
        let field = at(FIELD.x + 10, FIELD.y + 10);
        assert!(field[0] > 100, "paper over the black painting: {field:?}");
        assert_eq!(at(FIELD.x - 1, FIELD.y + 50), dress_of.silk);
        assert_eq!(at(FIELD.x + 20, FIELD.y - SILK - 1), LACQUER);
        assert_eq!(at(FIELD.x + 20, FIELD.y + FIELD.height + SILK), LACQUER);
        assert_eq!(at(EMA.x + 20, EMA.y + 20), WOOD[0]);
        assert_eq!(at(EMA.x, EMA.y + 20), WOOD[1]);
        assert_eq!(at(EMA.x + 20, EMA.y - 1), WOOD[2]);
        assert_eq!(at(EMA.x - ROOF.1, EMA.y - ROOF.0), [0, 0, 0], "the roof's corner is cut");
        assert_eq!(at(250, 200), [0, 0, 0], "the painting elsewhere");
    }
}
