//! The finish of the Amiga flowers: at 40 × 40 pixels the petals of the masters melt into one
//! another, so here they get more relief, and an outline of their own colour. The mask does not
//! change: the same pixels are drawn, in other colours.
//!
//! - **The relief** ([`Relief`]): each pixel moves away from the lightness around it, so a petal
//!   parts from the next, and the light comes from the top left, whatever the flower's turn. The
//!   pale flowers have no room above: they come down a little and get more of it.
//! - **The outline** ([`outline`]): each pixel is the petal next to it, much darker. The darkest tones
//!   of the whole flower, as in the plain cells, can be those of the heart or of the stem: they gave
//!   a white daffodil an orange outline.
//!
//! The sizes are in pixels of the cell. The MSX version reads the plain cells: this is only for the
//! Amiga's own files.

use super::blossoms::colour;
use super::colour::{from_oklab, oklab};
use super::resample::Linear;

/// How far around a pixel its lightness is compared, as the deviation of a Gaussian.
const AROUND: f32 = 2.2;
/// How much of the difference from the lightness around is added.
const CONTRAST: f32 = 0.65;
/// The most difference that counts, so that a stamen does not burn.
const MOST: f32 = 0.12;
/// How much lighter the top left corner is than the centre, in lightness.
const LIGHT: f32 = 0.05;
/// How much more light the light flowers get, those at least as light as [`LIGHT_FLOWER`].
const LIGHTER: f32 = 1.6;
/// The mean lightness of a light flower.
const LIGHT_FLOWER: f32 = 0.9;
/// The mean lightness from which a flower is pale.
const PALE: f32 = 0.93;
/// The mean lightness a pale flower comes down to, and how much its differences grow.
const PALE_TO: (f32, f32) = (0.945, 1.5);
/// How far below the mean the differences of a pale flower grow: its petals, not its heart.
const PETALS: f32 = 0.1;
/// How much stronger the colours are.
const CHROMA: f32 = 1.06;
/// The coverage of the pixels that count for the mean lightness.
const FULL: f32 = 0.9;
/// The deviation of the Gaussian that carries a petal's colour to its outline.
const REACH: f32 = 1.6;
/// The outline's lightness, as a share of the petal's, and its limits.
const OUTLINE: (f32, f32, f32) = (0.52, 0.26, 0.46);
/// The outline's colour strength, as a share of the petal's.
const OUTLINE_CHROMA: f32 = 0.75;

/// The Gaussian blur of `values`, square, of side `side`, with nothing outside.
#[allow(clippy::cast_precision_loss, reason = "small distances")]
fn blur<const N: usize>(values: &[[f32; N]], side: usize, deviation: f32) -> Vec<[f32; N]> {
    let weight = |distance: usize| (-((distance * distance) as f32) / (2.0 * deviation * deviation)).exp();
    let weights: Vec<f32> = (0..side).map(weight).collect();
    let total = 2.0 * (1..64).map(weight).sum::<f32>() + 1.0;
    let pass = |values: &[[f32; N]], step: usize, line: usize| -> Vec<[f32; N]> {
        (0..side * side)
            .map(|at| {
                let (place, start) = (at / step % side, at / line * line + at % line % step);
                let mut sum = [0.0; N];
                for other in 0..side {
                    let weight = weights[place.abs_diff(other)] / total;
                    for (sum, value) in sum.iter_mut().zip(values[start + other * step]) {
                        *sum += value * weight;
                    }
                }
                sum
            })
            .collect()
    };
    pass(&pass(values, 1, side), side, side * side)
}

/// The relief of a flower: the same for all its frames, so that it does not change tone while it
/// opens, turns or sways.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Relief {
    /// The mean lightness of the flower.
    mean: f32,
}

impl Relief {
    /// The relief of the flower with frames `frames`.
    #[must_use]
    #[allow(clippy::cast_precision_loss, reason = "pixel counts")]
    pub fn of(frames: &[Vec<Linear>]) -> Self {
        let full = frames.iter().flatten().filter(|pixel| pixel[3] > FULL);
        let (sum, count) =
            full.fold((0.0, 0_u32), |(sum, count), pixel| (sum + colour(*pixel)[0], count + 1));
        Self { mean: sum / count.max(1) as f32 }
    }

    /// The frame `pixels`, of side `side`, with the relief: the coverage stays the same.
    #[must_use]
    #[allow(clippy::cast_precision_loss, reason = "small coordinates")]
    #[allow(clippy::many_single_char_names, reason = "coordinates and channels")]
    pub fn apply(self, pixels: &[Linear], side: usize) -> Vec<Linear> {
        let labs: Vec<_> = pixels.iter().map(|pixel| colour(*pixel)).collect();
        let weighted: Vec<[f32; 2]> =
            pixels.iter().zip(&labs).map(|(pixel, lab)| [lab[0] * pixel[3], pixel[3]]).collect();
        let around = blur(&weighted, side, AROUND);
        let light = if self.mean < LIGHT_FLOWER { LIGHT } else { LIGHT * LIGHTER };
        let middle = (side as f32 - 1.0) / 2.0;
        (0..pixels.len())
            .map(|at| {
                let (alpha, [lightness, a, b]) = (pixels[at][3], labs[at]);
                let (x, y) = ((at % side) as f32 - middle, (at / side) as f32 - middle);
                let detail = lightness - around[at][0] / around[at][1].max(1e-3);
                let slope = -(0.7 * x + y) / (1.4 * middle);
                let lightness = lightness + CONTRAST * detail.clamp(-MOST, MOST) + light * slope;
                let lightness = if self.mean > PALE {
                    let (to, more) = PALE_TO;
                    let away = lightness - self.mean;
                    to + away + (more - 1.0) * away.max(-PETALS)
                } else {
                    lightness
                };
                let shown = from_oklab([lightness.clamp(0.0, 1.0), a * CHROMA, b * CHROMA]);
                let [r, g, b] = shown.map(|channel| channel.clamp(0.0, 1.0) * alpha);
                [r, g, b, alpha]
            })
            .collect()
    }
}

/// The colour an outline pixel takes at each place of the frame `pixels`, of side `side`, in linear
/// light: the petals around it, much darker.
#[must_use]
pub fn outline(pixels: &[Linear], side: usize) -> Vec<[f32; 3]> {
    let (share, darkest, lightest) = OUTLINE;
    blur(pixels, side, REACH)
        .into_iter()
        .map(|[r, g, b, alpha]| {
            let alpha = alpha.max(1e-4);
            let [lightness, a, b] =
                oklab([r / alpha, g / alpha, b / alpha].map(|channel| channel.clamp(0.0, 1.0)));
            let dark = [(lightness * share).clamp(darkest, lightest), a * OUTLINE_CHROMA, b * OUTLINE_CHROMA];
            from_oklab(dark).map(|channel| channel.clamp(0.0, 1.0))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::colour::{Lab, linear};
    use super::*;

    const SIDE: usize = 16;

    /// A frame with the square 3–12 full: colour `one` on its left, `other` on its right.
    #[allow(clippy::many_single_char_names, reason = "coordinates and channels")]
    fn frame(one: [u8; 3], other: [u8; 3]) -> Vec<Linear> {
        (0..SIDE * SIDE)
            .map(|at| {
                let (x, y) = (at % SIDE, at / SIDE);
                let [r, g, b] = linear(if x < 8 { one } else { other });
                if (3..13).contains(&x) && (3..13).contains(&y) { [r, g, b, 1.0] } else { [0.0; 4] }
            })
            .collect()
    }

    fn at(frame: &[Linear], x: usize, y: usize) -> Lab {
        colour(frame[y * SIDE + x])
    }

    #[test]
    fn the_blur_keeps_the_total_and_goes_both_ways() {
        let mut values = vec![[0.0]; SIDE * SIDE];
        values[8 * SIDE + 7] = [1.0];
        let blurred = blur(&values, SIDE, 1.0);
        assert!((blurred.iter().map(|value| value[0]).sum::<f32>() - 1.0).abs() < 1e-3);
        let near = |x: usize, y: usize| blurred[y * SIDE + x][0];
        assert!(near(7, 8) > near(8, 8) && near(8, 8) > near(9, 8));
        assert!((near(8, 8) - near(7, 9)).abs() < 1e-6);
    }

    #[test]
    fn the_relief_parts_two_petals_lights_the_top_left_and_keeps_the_coverage() {
        let plain = frame([200, 80, 100], [170, 60, 80]);
        let relief = Relief::of(std::slice::from_ref(&plain));
        let done = relief.apply(&plain, SIDE);
        assert!(plain.iter().zip(&done).all(|(before, after)| before[3].to_bits() == after[3].to_bits()));
        let step = |frame: &[Linear]| at(frame, 7, 8)[0] - at(frame, 8, 8)[0];
        let (before, after) = (step(&plain), step(&done));
        assert!(after > before * 1.5, "{before} {after}");
        assert!(at(&done, 3, 3)[0] > at(&plain, 3, 3)[0] && at(&done, 12, 12)[0] < at(&plain, 12, 12)[0]);
    }

    #[test]
    fn a_white_flower_comes_down_to_have_room_for_its_petals() {
        let plain = frame([255, 255, 255], [246, 246, 246]);
        let done = Relief::of(std::slice::from_ref(&plain)).apply(&plain, SIDE);
        assert!(at(&done, 7, 8)[0] < 0.99);
        assert!(at(&done, 7, 8)[0] - at(&done, 8, 8)[0] > 2.0 * (at(&plain, 7, 8)[0] - at(&plain, 8, 8)[0]));
    }

    #[test]
    fn the_heart_of_a_pale_flower_does_not_burn() {
        let mut plain = frame([255, 255, 255], [250, 250, 250]);
        let [r, g, b] = linear([230, 180, 40]);
        plain[8 * SIDE + 8] = [r, g, b, 1.0];
        let done = Relief::of(std::slice::from_ref(&plain)).apply(&plain, SIDE);
        let (before, after) = (at(&plain, 8, 8), at(&done, 8, 8));
        assert!(after[0] > before[0] - 0.2, "{before:?} {after:?}");
    }

    #[test]
    fn the_outline_is_the_petal_next_to_it_much_darker() {
        // A white petal and a yellow one: the white one's outline is grey, the other's a dark yellow.
        let shades = outline(&frame([250, 250, 250], [250, 200, 40]), SIDE);
        let [white, yellow] = [(2, 8), (13, 8)].map(|(x, y): (usize, usize)| oklab(shades[y * SIDE + x]));
        assert!(white[0] < 0.5 && white[1].hypot(white[2]) < 0.02, "{white:?}");
        assert!(yellow[0] < 0.5 && yellow[2] > 0.05, "{yellow:?}");
    }
}
