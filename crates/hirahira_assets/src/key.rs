//! Toglie lo sfondo blu: alfa dalla quantità di blu in eccesso, colore premoltiplicato.

use image::{Rgb, RgbImage, Rgba, RgbaImage};

/// Sotto questo eccesso di blu il pixel è del tutto opaco: lascia passare viola e glicine.
const OPAQUE_SPILL: f32 = 70.0;
/// Sopra questo eccesso di blu il pixel è sfondo.
const CLEAR_SPILL: f32 = 210.0;
/// Il lato del quadrato nell'angolo in alto a sinistra da cui si legge il colore dello sfondo.
const SAMPLE: u32 = 8;

/// La tavola senza sfondo, con alfa premoltiplicato.
#[must_use]
pub fn key(sheet: &RgbImage) -> RgbaImage {
    let background = background(sheet);
    RgbaImage::from_fn(sheet.width(), sheet.height(), |x, y| unmix(*sheet.get_pixel(x, y), background))
}

/// Il colore medio dell'angolo in alto a sinistra, che è sempre sfondo.
fn background(sheet: &RgbImage) -> [f32; 3] {
    let (width, height) = (SAMPLE.min(sheet.width()), SAMPLE.min(sheet.height()));
    let mut sum = [0.0; 3];
    for y in 0..height {
        for x in 0..width {
            for (total, channel) in sum.iter_mut().zip(sheet.get_pixel(x, y).0) {
                *total += f32::from(channel);
            }
        }
    }
    let count = (1..=width * height).fold(0.0, |count: f32, _| count + 1.0).max(1.0);
    sum.map(|total| total / count)
}

/// Il pixel è un misto di sprite e sfondo: toglie la parte di sfondo.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "valori limitati tra 0 e 255")]
fn unmix(Rgb([red, green, blue]): Rgb<u8>, background: [f32; 3]) -> Rgba<u8> {
    let spill = f32::from(blue) - f32::from(red.max(green));
    let alpha = ((CLEAR_SPILL - spill) / (CLEAR_SPILL - OPAQUE_SPILL)).clamp(0.0, 1.0);
    let premultiplied = |channel: u8, background: f32| {
        (f32::from(channel) - (1.0 - alpha) * background).clamp(0.0, alpha * 255.0).round() as u8
    };
    Rgba([
        premultiplied(red, background[0]),
        premultiplied(green, background[1]),
        premultiplied(blue, background[2]),
        (alpha * 255.0).round() as u8,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLUE: Rgb<u8> = Rgb([10, 5, 240]);

    fn sheet(pixel: Rgb<u8>) -> RgbImage {
        let mut sheet = RgbImage::from_pixel(16, 16, BLUE);
        sheet.put_pixel(12, 12, pixel);
        sheet
    }

    fn keyed(pixel: Rgb<u8>) -> Rgba<u8> {
        *key(&sheet(pixel)).get_pixel(12, 12)
    }

    #[test]
    fn the_background_becomes_transparent() {
        assert_eq!(*key(&sheet(BLUE)).get_pixel(0, 0), Rgba([0, 0, 0, 0]));
    }

    #[test]
    fn blossoms_stay_opaque_even_when_purple() {
        assert_eq!(keyed(Rgb([244, 166, 192])), Rgba([244, 166, 192, 255]));
        assert_eq!(keyed(Rgb([154, 114, 217])), Rgba([154, 114, 217, 255]));
        assert_eq!(keyed(Rgb([235, 240, 245])), Rgba([235, 240, 245, 255]));
    }

    #[test]
    fn edges_lose_the_blue_they_mixed_with() {
        // Un quarto di rosa e tre quarti di sfondo.
        let edge = Rgb([68, 45, 228]);
        let Rgba([red, green, blue, alpha]) = keyed(edge);
        assert!((40..=160).contains(&alpha), "alfa {alpha}");
        assert!(blue <= alpha && red <= alpha && green <= alpha);
        assert!(red > green && blue < 228);
    }

    #[test]
    fn a_tiny_sheet_is_sampled_whole() {
        let tiny = RgbImage::from_pixel(2, 2, BLUE);
        assert_eq!(key(&tiny).get_pixel(1, 1).0[3], 0);
        let empty = RgbImage::new(0, 0);
        assert_eq!(key(&empty).width(), 0);
    }
}
