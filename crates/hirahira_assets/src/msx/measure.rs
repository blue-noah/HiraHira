//! How far a screen is from the painting it shows, as the Amiga's quality study measures it
//! (`docs/plans/amiga-quality.md`): ΔE is the distance in Oklab × 100, about 2 barely visible
//! between two flat areas. **Up close** pixel by pixel; **from afar** after both images are
//! blurred alike, a 3 × 3 binomial kernel in linear light, where the dithering blends.

use super::super::amiga::colour::{distance, lab, linear, rgb};

/// The mean and the 95th percentile of the ΔE of a screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difference {
    pub mean: f32,
    pub p95: f32,
}

/// The ΔE between each pixel of `shown` and of `reference`.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "image sizes"
)]
pub fn difference(shown: &[[u8; 3]], reference: &[[u8; 3]]) -> Difference {
    let mut gaps: Vec<f32> =
        shown.iter().zip(reference).map(|(&a, &b)| 100.0 * distance(lab(a), lab(b)).sqrt()).collect();
    if gaps.is_empty() {
        return Difference { mean: 0.0, p95: 0.0 };
    }
    gaps.sort_by(f32::total_cmp);
    let mean = gaps.iter().sum::<f32>() / gaps.len() as f32;
    let p95 = gaps[((gaps.len() - 1) as f32 * 0.95).round() as usize];
    Difference { mean, p95 }
}

/// The image `pixels`, `width` wide, blurred with the 3 × 3 binomial kernel in linear light, the
/// edges repeated.
#[must_use]
pub fn afar(pixels: &[[u8; 3]], width: usize) -> Vec<[u8; 3]> {
    let height = pixels.len() / width.max(1);
    let light: Vec<[f32; 3]> = pixels.iter().map(|&pixel| linear(pixel)).collect();
    let at = |x: usize, dx: isize, y: usize, dy: isize| {
        let column = x.saturating_add_signed(dx).min(width - 1);
        let row = y.saturating_add_signed(dy).min(height - 1);
        light[row * width + column]
    };
    (0..pixels.len())
        .map(|index| {
            let (x, y) = (index % width, index / width);
            let mut sum = [0.0; 3];
            for (dy, wy) in [(-1, 1.0), (0, 2.0), (1, 1.0)] {
                for (dx, wx) in [(-1, 1.0), (0, 2.0), (1, 1.0)] {
                    let pixel = at(x, dx, y, dy);
                    for c in 0..3 {
                        sum[c] += pixel[c] * wx * wy / 16.0;
                    }
                }
            }
            rgb(sum)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_image_is_0_and_black_from_white_is_100() {
        let image = vec![[10, 200, 30]; 20];
        assert_eq!(difference(&image, &image), Difference { mean: 0.0, p95: 0.0 });
        let black = vec![[0, 0, 0]; 20];
        let mut white = vec![[255, 255, 255]; 20];
        let far = difference(&black, &white);
        assert!((far.mean - 100.0).abs() < 0.5 && (far.p95 - 100.0).abs() < 0.5, "{far:?}");
        white[0] = [0, 0, 0];
        assert!(difference(&black, &white).mean < far.mean);
        assert_eq!(difference(&[], &[]), Difference { mean: 0.0, p95: 0.0 });
    }

    #[test]
    fn from_afar_a_fine_checker_is_its_mean_and_a_flat_image_stays() {
        let flat = vec![[90, 120, 150]; 12];
        let blurred = afar(&flat, 4);
        assert!(
            blurred.iter().all(|pixel| pixel.iter().zip([90, 120, 150]).all(|(a, b)| a.abs_diff(b) <= 1))
        );
        let checker: Vec<[u8; 3]> =
            (0..64).map(|at| if (at % 8 + at / 8) % 2 == 0 { [255; 3] } else { [0; 3] }).collect();
        let middle = afar(&checker, 8)[3 * 8 + 3];
        assert!((185..=189).contains(&middle[0]), "half the light: {middle:?}");
    }
}
