//! I dipinti sullo schermo dell'Amiga: interi, in 16:9, con le bande sopra e sotto.
//!
//! Lo schermo PAL lowres è 320 × 256 e riempie un 4:3, quindi un pixel è largo 16/15 della sua
//! altezza. Un dipinto 16:9 largo 320 pixel è alto `320 × 9/16 × 16/15 = 192` righe: restano due
//! bande di 32 righe, del nero caldo [`BAND`](super::palette::BAND). Il dipinto si riduce in luce
//! lineare con Lanczos, poi si riduce a 192 colori suoi, in ordine di luminosità.

use image::imageops::{self, FilterType};
use image::{Rgb32FImage, RgbImage};

use super::colour::{Lab, Rgb, oklab, rgb_of, to_linear};
use super::dither::{Dither, remap};
use super::ilbm::{PAL_LORES, Picture};
use super::palette::{BAND, PAINTING, PAINTING_START};
use super::quantize::palette;

/// La larghezza dello schermo.
pub const SCREEN_WIDTH: u16 = 320;
/// L'altezza dello schermo PAL.
pub const SCREEN_HEIGHT: u16 = 256;
/// Quanto è largo un pixel PAL lowres rispetto alla sua altezza: (4/3) / (320/256).
pub const PIXEL_ASPECT: f32 = 16.0 / 15.0;
/// I giri di k-means dopo il median cut.
pub const ROUNDS: usize = 12;
/// La retinatura dei dipinti: Floyd–Steinberg a metà forza.
pub const DITHER: Dither = Dither::Diffusion(0.5);

/// Le righe che il dipinto occupa sullo schermo, largo quanto lo schermo e con il suo aspetto.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "misure piccole"
)]
pub fn rows(width: u32, height: u32) -> u16 {
    let rows = f32::from(SCREEN_WIDTH) * height as f32 / width.max(1) as f32 * PIXEL_ASPECT;
    (rows.round() as u16).clamp(1, SCREEN_HEIGHT)
}

/// Il dipinto ridotto a `width` × `height` pixel, in luce lineare, con Lanczos.
#[must_use]
pub fn reduce(image: &RgbImage, width: u32, height: u32) -> Vec<[f32; 3]> {
    let linear = Rgb32FImage::from_fn(image.width(), image.height(), |x, y| {
        image::Rgb(image.get_pixel(x, y).0.map(|channel| to_linear(f32::from(channel) / 255.0)))
    });
    let reduced = imageops::resize(&linear, width, height, FilterType::Lanczos3);
    reduced.pixels().map(|pixel| pixel.0.map(|channel| channel.clamp(0.0, 1.0))).collect()
}

/// Un dipinto ridotto a colori indicizzati: i colori in ordine di luminosità e gli indici dei
/// pixel, da 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Indexed {
    /// I colori, al più [`PAINTING`].
    pub colours: Vec<Rgb>,
    /// L'indice di ogni pixel nei colori.
    pub pixels: Vec<u8>,
}

/// Il dipinto `linear`, largo `width`, in al più `count` colori, con la retinatura `dither`.
#[must_use]
pub fn index(linear: &[[f32; 3]], width: usize, count: usize, dither: Dither) -> Indexed {
    let colours: Vec<Lab> = linear.iter().map(|pixel| oklab(*pixel)).collect();
    let chosen = palette(&colours, count, ROUNDS);
    let pixels = remap(&colours, width, &chosen, dither);
    Indexed { colours: chosen.iter().map(|colour| rgb_of(*colour)).collect(), pixels }
}

/// Lo schermo del dipinto: i colori `fixed` e quelli del dipinto da [`PAINTING_START`], il
/// dipinto al centro e le bande sopra e sotto.
#[must_use]
pub fn screen(fixed: &[Rgb], painting: &Indexed) -> Picture {
    let width = usize::from(SCREEN_WIDTH);
    let height = painting.pixels.len() / width;
    let top = (usize::from(SCREEN_HEIGHT) - height) / 2;
    let mut colours = fixed.to_vec();
    colours.resize(usize::from(PAINTING_START), [0; 3]);
    colours.extend(&painting.colours);
    colours.resize(usize::from(PAINTING_START) + PAINTING, [0; 3]);
    let mut pixels = vec![BAND; width * usize::from(SCREEN_HEIGHT)];
    for (at, &pixel) in painting.pixels.iter().enumerate() {
        pixels[top * width + at] = PAINTING_START + pixel;
    }
    Picture {
        width: SCREEN_WIDTH,
        height: SCREEN_HEIGHT,
        depth: 8,
        colours,
        pixels,
        transparent: None,
        mode: PAL_LORES,
    }
}

/// Il dipinto pronto per lo schermo: ridotto, a [`PAINTING`] colori, con le bande.
#[must_use]
pub fn backdrop(image: &RgbImage, fixed: &[Rgb], dither: Dither) -> Picture {
    let height = rows(image.width(), image.height());
    let linear = reduce(image, u32::from(SCREEN_WIDTH), u32::from(height));
    screen(fixed, &index(&linear, usize::from(SCREEN_WIDTH), PAINTING, dither))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amiga::colour::rgb;
    use crate::amiga::ilbm::{decode, encode};

    #[test]
    fn a_sixteen_by_nine_painting_takes_192_rows_of_a_pal_screen() {
        assert_eq!(rows(2720, 1530), 192);
        assert_eq!(rows(1920, 1080), 192);
        assert_eq!(rows(4, 3), 256, "un 4:3 riempie lo schermo");
        assert_eq!(rows(1, 10), 256, "mai oltre lo schermo");
    }

    #[test]
    fn the_reduction_keeps_a_flat_colour() {
        let image = RgbImage::from_pixel(64, 36, image::Rgb([200, 120, 40]));
        let reduced = reduce(&image, 32, 18);
        assert_eq!(reduced.len(), 32 * 18);
        assert!(reduced.iter().all(|pixel| rgb(*pixel) == [200, 120, 40]));
    }

    #[test]
    fn a_painting_is_centred_between_two_bands_with_its_colours_after_the_fixed_ones() {
        let image = RgbImage::from_fn(160, 90, |x, _| {
            if x < 80 { image::Rgb([30, 60, 90]) } else { image::Rgb([220, 200, 160]) }
        });
        let fixed = vec![[1, 2, 3]; 64];
        let picture = backdrop(&image, &fixed, DITHER);
        assert_eq!((picture.width, picture.height, picture.depth), (320, 256, 8));
        assert_eq!(picture.colours.len(), 256);
        assert_eq!(picture.colours[0], [1, 2, 3]);
        let row = |y: usize| &picture.pixels[y * 320..(y + 1) * 320];
        assert!(row(31).iter().all(|&pixel| pixel == BAND));
        assert!(row(224).iter().all(|&pixel| pixel == BAND));
        assert!(row(32).iter().chain(row(223)).all(|&pixel| pixel >= PAINTING_START));
        let dark = usize::from(row(100)[10]);
        let light = usize::from(row(100)[300]);
        assert_eq!(picture.colours[dark], [30, 60, 90]);
        assert_eq!(picture.colours[light], [220, 200, 160]);
        assert!(dark < light, "i colori del dipinto vanno dal più scuro");
        assert_eq!(decode(&encode(&picture)), Ok(picture));
    }

    #[test]
    fn fewer_fixed_or_painting_colours_are_padded_with_black() {
        let painting = Indexed { colours: vec![[9, 9, 9]], pixels: vec![0; 320 * 192] };
        let picture = screen(&[[1, 1, 1]], &painting);
        assert_eq!(picture.colours.len(), 256);
        assert_eq!(picture.colours[1], [0, 0, 0]);
        assert_eq!(picture.colours[64], [9, 9, 9]);
        assert_eq!(picture.colours[255], [0, 0, 0]);
    }
}
