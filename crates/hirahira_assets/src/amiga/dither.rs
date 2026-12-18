//! Da colori a indici di una tavolozza, con o senza retinatura.
//!
//! - [`Dither::None`]: il colore più vicino, in Oklab.
//! - [`Dither::Diffusion`]: Floyd–Steinberg a serpentina, con l'errore in Oklab moltiplicato per la
//!   forza: ridotto, non spande la "neve" nelle zone lisce.
//! - [`Dither::Ordered`]: Bayer 8 × 8 sulla sola luminosità, ampio quanto la distanza media tra i
//!   colori vicini della tavolozza per la forza.

use super::colour::{Lab, distance, nearest};

/// Come si sceglie il colore di ogni pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dither {
    /// Il colore più vicino, senza retinatura.
    None,
    /// Floyd–Steinberg con l'errore moltiplicato per la forza, da 0 a 1.
    Diffusion(f32),
    /// Bayer 8 × 8 con la forza data, da 0 a 1.
    Ordered(f32),
}

/// La matrice di Bayer 8 × 8, valori da 0 a 63.
const BAYER: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

/// Gli indici in `palette` dei pixel di `image`, riga per riga, larga `width` pixel.
///
/// # Panics
///
/// Se la tavolozza ha più di 256 colori.
#[must_use]
pub fn remap(image: &[Lab], width: usize, palette: &[Lab], dither: Dither) -> Vec<u8> {
    assert!(palette.len() <= 256, "al più 256 colori");
    let index = |colour: Lab| u8::try_from(nearest(palette, colour)).unwrap_or(u8::MAX);
    match dither {
        Dither::None => image.iter().map(|colour| index(*colour)).collect(),
        Dither::Ordered(strength) => {
            let step = spacing(palette) * strength;
            image
                .iter()
                .enumerate()
                .map(|(at, colour)| {
                    let (x, y) = (at % width.max(1), at / width.max(1));
                    let threshold = (f32::from(BAYER[y % 8][x % 8]) + 0.5) / 64.0 - 0.5;
                    index([colour[0] + threshold * step, colour[1], colour[2]])
                })
                .collect()
        }
        Dither::Diffusion(strength) => diffuse(image, width.max(1), palette, strength),
    }
}

/// Floyd–Steinberg a serpentina: le righe pari da sinistra, le dispari da destra.
fn diffuse(image: &[Lab], width: usize, palette: &[Lab], strength: f32) -> Vec<u8> {
    let height = image.len() / width;
    let mut work = image.to_vec();
    let mut out = vec![0_u8; image.len()];
    for y in 0..height {
        let forward = y % 2 == 0;
        for step in 0..width {
            let x = if forward { step } else { width - 1 - step };
            let at = y * width + x;
            let colour = work[at];
            let chosen = nearest(palette, colour);
            out[at] = u8::try_from(chosen).unwrap_or(u8::MAX);
            let error = [0, 1, 2].map(|axis| (colour[axis] - palette[chosen][axis]) * strength);
            // Avanti, poi sotto: indietro, dritto, avanti.
            let ahead =
                if forward { x.checked_add(1).filter(|&next| next < width) } else { x.checked_sub(1) };
            let behind =
                if forward { x.checked_sub(1) } else { x.checked_add(1).filter(|&next| next < width) };
            let mut spread = |target: Option<usize>, row: usize, share: f32| {
                if let Some(column) = target.filter(|_| row < height) {
                    let cell = &mut work[row * width + column];
                    for axis in 0..3 {
                        cell[axis] += error[axis] * share;
                    }
                }
            };
            spread(ahead, y, 7.0 / 16.0);
            spread(behind, y + 1, 3.0 / 16.0);
            spread(Some(x), y + 1, 5.0 / 16.0);
            spread(ahead, y + 1, 1.0 / 16.0);
        }
    }
    out
}

/// La distanza media tra ogni colore della tavolozza e il suo vicino più prossimo; zero con meno
/// di due colori.
#[must_use]
pub fn spacing(palette: &[Lab]) -> f32 {
    if palette.len() < 2 {
        return 0.0;
    }
    let mut total = 0.0;
    for (at, colour) in palette.iter().enumerate() {
        let closest = palette
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != at)
            .map(|(_, other)| distance(*colour, *other))
            .fold(f32::INFINITY, f32::min);
        total += closest.sqrt();
    }
    #[allow(clippy::cast_precision_loss, reason = "al più 256 colori")]
    let count = palette.len() as f32;
    total / count
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: Lab = [0.0, 0.0, 0.0];
    const WHITE: Lab = [1.0, 0.0, 0.0];
    const GREY: Lab = [0.5, 0.0, 0.0];

    #[test]
    fn without_dithering_every_pixel_takes_the_nearest_colour() {
        let image = [[0.1, 0.0, 0.0], [0.9, 0.0, 0.0]];
        assert_eq!(remap(&image, 2, &[BLACK, WHITE], Dither::None), vec![0, 1]);
    }

    #[test]
    fn full_diffusion_turns_a_mid_grey_into_half_black_and_half_white() {
        let image = vec![GREY; 64];
        let out = remap(&image, 8, &[BLACK, WHITE], Dither::Diffusion(1.0));
        let whites: usize = out.iter().map(|&index| usize::from(index)).sum();
        assert!((28..=36).contains(&whites), "{whites}");
    }

    #[test]
    fn diffusion_without_strength_is_the_nearest_colour() {
        let image = vec![[0.4, 0.0, 0.0]; 12];
        assert_eq!(remap(&image, 4, &[BLACK, WHITE], Dither::Diffusion(0.0)), vec![0; 12]);
    }

    #[test]
    fn diffusion_runs_right_to_left_on_odd_rows() {
        // Sulla seconda riga l'errore va verso sinistra: l'ultimo pixel decide per primo.
        let image = [GREY, GREY, GREY, GREY, [0.45, 0.0, 0.0], [0.7, 0.0, 0.0]];
        let out = remap(&image, 3, &[BLACK, WHITE], Dither::Diffusion(1.0));
        assert_eq!(out.len(), 6);
        assert_eq!(out[5], 1);
    }

    #[test]
    fn ordered_dithering_alternates_around_a_mid_grey() {
        let image = vec![GREY; 64];
        let out = remap(&image, 8, &[BLACK, WHITE], Dither::Ordered(1.0));
        let whites: usize = out.iter().map(|&index| usize::from(index)).sum();
        assert_eq!(whites, 32);
        assert_eq!(remap(&image, 8, &[BLACK, WHITE], Dither::Ordered(0.0)), vec![0; 64]);
    }

    #[test]
    fn the_spacing_is_the_mean_distance_to_the_closest_colour() {
        assert!((spacing(&[BLACK, GREY, WHITE]) - 0.5).abs() < 1e-6);
        assert!(spacing(&[GREY]).abs() < f32::EPSILON);
    }

    #[test]
    #[should_panic(expected = "al più 256 colori")]
    fn a_palette_of_more_than_256_colours_is_refused() {
        let _ = remap(&[GREY], 1, &[GREY; 257], Dither::None);
    }
}
