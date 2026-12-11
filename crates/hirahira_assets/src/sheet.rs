//! Divide una tavola in tessere: ogni sprite sta al centro della sua cella.

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};

/// Le colonne di sprite di una tavola.
pub const COLUMNS: u32 = 5;
/// Le righe di sprite di una tavola.
pub const ROWS: u32 = 2;
/// La tessera è più grande dello sprite di base, per far stare petali e vento: il gioco la
/// disegna larga altrettante celle.
pub const TILE_SPAN: f32 = 1.6;
/// Un pixel conta come sprite sopra questa opacità.
const SOLID: u8 = 128;

/// Il lato in pixel del quadrato da ritagliare per ogni sprite: lo sprite di base (prima colonna,
/// prima riga) occupa una cella del campo, la tessera [`TILE_SPAN`] celle.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "misure in pixel"
)]
pub fn span(sheet: &RgbaImage) -> u32 {
    let (width, height) = cell(sheet);
    let mut size = 0;
    let (mut left, mut right, mut bottom, mut top) = (u32::MAX, 0, u32::MAX, 0);
    for y in 0..height {
        for x in 0..width {
            if sheet.get_pixel(x, y).0[3] > SOLID {
                (left, right, bottom, top) = (left.min(x), right.max(x), bottom.min(y), top.max(y));
                size = (right - left + 1).max(top - bottom + 1);
            }
        }
    }
    ((size as f32 * TILE_SPAN).round() as u32).max(1)
}

/// La tessera dello sprite in (colonna, riga): il quadrato di lato `span` centrato nella sua cella,
/// ridotto a `tile` pixel. Ciò che esce dalla tavola è trasparente.
#[must_use]
pub fn tile(sheet: &RgbaImage, column: u32, row: u32, span: u32, tile: u32) -> RgbaImage {
    let (width, height) = cell(sheet);
    let centre_x = i64::from(column * width + width / 2);
    let centre_y = i64::from(row * height + height / 2);
    let mut square = RgbaImage::from_pixel(span, span, Rgba([0, 0, 0, 0]));
    let half = i64::from(span / 2);
    imageops::replace(&mut square, sheet, half - centre_x, half - centre_y);
    imageops::resize(&square, tile, tile, FilterType::Lanczos3)
}

fn cell(sheet: &RgbaImage) -> (u32, u32) {
    (sheet.width() / COLUMNS, sheet.height() / ROWS)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOLID_PINK: Rgba<u8> = Rgba([244, 166, 192, 255]);

    /// Una tavola 100×40: celle 20×20, con un quadrato pieno di `size` al centro della prima.
    fn sheet(size: u32) -> RgbaImage {
        let mut sheet = RgbaImage::new(100, 40);
        let start = 10 - size / 2;
        for y in start..start + size {
            for x in start..start + size {
                sheet.put_pixel(x, y, SOLID_PINK);
            }
        }
        sheet
    }

    #[test]
    fn the_span_grows_the_base_sprite_by_the_tile_span() {
        assert_eq!(span(&sheet(10)), 16);
        assert_eq!(span(&sheet(5)), 8);
        assert_eq!(span(&RgbaImage::new(100, 40)), 1);
    }

    #[test]
    fn the_span_measures_the_wider_side() {
        let mut tall = RgbaImage::new(100, 40);
        for y in 2..18 {
            tall.put_pixel(10, y, SOLID_PINK);
            tall.put_pixel(11, y, SOLID_PINK);
        }
        assert_eq!(span(&tall), 26);
    }

    #[test]
    fn a_tile_centres_its_sprite() {
        let tile = tile(&sheet(10), 0, 0, 20, 20);
        assert_eq!(tile.dimensions(), (20, 20));
        assert_eq!(*tile.get_pixel(10, 10), SOLID_PINK);
        assert_eq!(tile.get_pixel(1, 1).0[3], 0);
    }

    #[test]
    fn tiles_follow_their_cell() {
        let mut sheet = RgbaImage::new(100, 40);
        sheet.put_pixel(70, 30, SOLID_PINK);
        let tile = tile(&sheet, 3, 1, 4, 4);
        assert_eq!(*tile.get_pixel(2, 2), SOLID_PINK);
        assert_eq!(tile.pixels().filter(|pixel| pixel.0[3] > 0).count(), 1);
    }

    #[test]
    fn tiles_are_scaled_to_the_requested_size() {
        let tile = tile(&sheet(10), 0, 0, 20, 8);
        assert_eq!(tile.dimensions(), (8, 8));
        assert_eq!(tile.get_pixel(4, 4).0[3], 255);
    }
}
