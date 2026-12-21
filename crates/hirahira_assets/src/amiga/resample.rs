//! The quality resampling: from a large image, in linear light with premultiplied alpha, to a
//! small one, with a different step horizontally and vertically.
//!
//! It serves to reduce the flower masters (tiles of 1280 pixels) straight to the 40-pixel cell and
//! the paintings to the screen, in a single pass: the PAL pixels are 16/15 wide, and the
//! horizontal step longer than the vertical one squeezes the image as the screen wants. The cost
//! does not matter: it is done once, when the assets are prepared.
//!
//! The centre of the large image goes to the centre of the small one; each small pixel gathers
//! the large pixels around its centre with the weights of the filter ([`Filter`]), measured in
//! small pixels. Outside the large image everything is transparent. After the filters with
//! negative lobes the values are brought back within the limits: the alpha between 0 and 1, the
//! colour between 0 and the alpha.

use core::f32::consts::PI;

/// A pixel in linear light with premultiplied alpha: red, green, blue and alpha.
pub type Linear = [f32; 4];

/// A reduction filter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filter {
    /// The exact area: each small pixel is the mean of the large pixels it covers, counting the parts.
    Area,
    /// Lanczos with three lobes: sharp, with a little halo on sharp jumps.
    Lanczos3,
    /// The exact area, then an unsharp mask of this strength on the neighbours (1 2 1).
    Sharpened(f32),
}

impl Filter {
    /// The radius of the filter, in small pixels (or large ones, when enlarging).
    const fn radius(self) -> f32 {
        match self {
            Self::Area | Self::Sharpened(_) => 0.5,
            Self::Lanczos3 => 3.0,
        }
    }

    /// The weight of a large pixel of width `width` (in small pixels) whose centre is `offset`
    /// small pixels from the centre of the small one.
    fn weight(self, offset: f32, width: f32) -> f32 {
        match self {
            // How much of the large pixel falls in the small pixel.
            Self::Area | Self::Sharpened(_) => {
                let (low, high) = (offset - width / 2.0, offset + width / 2.0);
                (high.min(0.5) - low.max(-0.5)).max(0.0)
            }
            Self::Lanczos3 => lanczos(offset, 3.0) * width,
        }
    }
}

/// Lanczos with `lobes` lobes.
fn lanczos(x: f32, lobes: f32) -> f32 {
    if x.abs() >= lobes {
        return 0.0;
    }
    sinc(x) * sinc(x / lobes)
}

fn sinc(x: f32) -> f32 {
    if x.abs() < 1e-6 { 1.0 } else { (PI * x).sin() / (PI * x) }
}

/// How the large image and the small one are laid one over the other: how many large pixels per
/// small pixel, horizontally and vertically, and where the centre of the large image goes, in
/// small pixels from the centre of the small one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mapping {
    /// The large pixels per small pixel, horizontally and vertically.
    pub step: [f32; 2],
    /// The shift of the centre, in small pixels.
    pub shift: [f32; 2],
}

impl Mapping {
    /// The same step in both directions, centred.
    #[must_use]
    pub const fn uniform(step: f32) -> Self {
        Self { step: [step, step], shift: [0.0, 0.0] }
    }
}

/// The large pixels that weigh on each small pixel of a row or a column: the index of the first
/// and the weights. The weights are normalized counting also the pixels outside the image, which
/// are transparent: so a rim fades towards the void instead of getting lighter.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "image measurements"
)]
fn taps(source: usize, target: usize, step: f32, shift: f32, filter: Filter) -> Vec<(usize, Vec<f32>)> {
    let (source_size, target_size) = (source as f32, target as f32);
    // When enlarging, the kernels are measured in large pixels, not small ones: otherwise between
    // two large pixels the kernel would see none of them. The area stays in small pixels.
    let scale = match filter {
        Filter::Area | Filter::Sharpened(_) => step,
        Filter::Lanczos3 => step.max(1.0),
    };
    let width = 1.0 / scale;
    (0..target)
        .map(|index| {
            let centre = (index as f32 + 0.5 - target_size / 2.0 - shift) * step + source_size / 2.0;
            let reach = filter.radius() * scale + 1.0;
            let (from, to) = ((centre - reach).floor() as i64, (centre + reach).ceil() as i64);
            let mut total = 0.0;
            let mut first = None;
            let mut weights = Vec::new();
            for pixel in from..to {
                let weight = filter.weight((pixel as f32 + 0.5 - centre) / scale, width);
                total += weight;
                if let Some(inside) = usize::try_from(pixel).ok().filter(|inside| *inside < source) {
                    first.get_or_insert(inside);
                    weights.push(weight);
                }
            }
            (first.unwrap_or(0), weights.into_iter().map(|weight| weight / total).collect())
        })
        .collect()
}

/// The image `source`, `width` wide, resampled to `target` (width and height) with the given
/// filter and overlay, with the pixels brought back within the limits ([`bound`]).
#[must_use]
pub fn resample(
    source: &[Linear],
    width: usize,
    target: (usize, usize),
    mapping: Mapping,
    filter: Filter,
) -> Vec<Linear> {
    convolve(source, width, target, mapping, filter).into_iter().map(bound).collect()
}

/// Like [`resample`], but without bringing the pixels back within the limits: for those who then
/// divide by the alpha, like the paintings, where at the rims the negative lobes can take the
/// alpha above 1.
#[must_use]
pub fn convolve(
    source: &[Linear],
    width: usize,
    target: (usize, usize),
    mapping: Mapping,
    filter: Filter,
) -> Vec<Linear> {
    let height = source.len() / width.max(1);
    let columns = taps(width, target.0, mapping.step[0], mapping.shift[0], filter);
    let rows = taps(height, target.1, mapping.step[1], mapping.shift[1], filter);
    // First horizontally: each large row becomes `target.0` wide.
    let mut narrow = vec![[0.0_f32; 4]; target.0 * height];
    for y in 0..height {
        let line = &source[y * width..(y + 1) * width];
        for (x, (first, weights)) in columns.iter().enumerate() {
            let mut sum = [0.0_f32; 4];
            for (pixel, weight) in line[*first..].iter().zip(weights) {
                for channel in 0..4 {
                    sum[channel] += pixel[channel] * weight;
                }
            }
            narrow[y * target.0 + x] = sum;
        }
    }
    // Then vertically.
    let mut out = vec![[0.0_f32; 4]; target.0 * target.1];
    for (y, (first, weights)) in rows.iter().enumerate() {
        for x in 0..target.0 {
            let mut sum = [0.0_f32; 4];
            for (row, weight) in (*first..).zip(weights) {
                let pixel = narrow[row * target.0 + x];
                for channel in 0..4 {
                    sum[channel] += pixel[channel] * weight;
                }
            }
            out[y * target.0 + x] = sum;
        }
    }
    if let Filter::Sharpened(amount) = filter {
        out = sharpen(&out, target.0, amount);
    }
    out
}

/// The unsharp mask: each pixel moves `amount` times away from the mean of the neighbours
/// weighted 1 2 1 horizontally and vertically. At the edges the pixel repeats.
#[must_use]
pub fn sharpen(pixels: &[Linear], width: usize, amount: f32) -> Vec<Linear> {
    let height = pixels.len() / width.max(1);
    let at = |x: usize, y: usize| pixels[y * width + x];
    (0..pixels.len())
        .map(|index| {
            let (x, y) = (index % width, index / width);
            let mut blurred = [0.0_f32; 4];
            for (dy, wy) in [(-1_isize, 1.0_f32), (0, 2.0), (1, 1.0)] {
                for (dx, wx) in [(-1_isize, 1.0_f32), (0, 2.0), (1, 1.0)] {
                    let nx = x.saturating_add_signed(dx).min(width - 1);
                    let ny = y.saturating_add_signed(dy).min(height - 1);
                    let pixel = at(nx, ny);
                    for channel in 0..4 {
                        blurred[channel] += pixel[channel] * wx * wy / 16.0;
                    }
                }
            }
            let pixel = pixels[index];
            core::array::from_fn(|channel| pixel[channel] + amount * (pixel[channel] - blurred[channel]))
        })
        .collect()
}

/// The pixel within the limits: the alpha between 0 and 1, the colour between 0 and the alpha.
#[must_use]
pub fn bound([r, g, b, a]: Linear) -> Linear {
    let alpha = a.clamp(0.0, 1.0);
    [r.clamp(0.0, alpha), g.clamp(0.0, alpha), b.clamp(0.0, alpha), alpha]
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILTERS: [Filter; 3] = [Filter::Area, Filter::Lanczos3, Filter::Sharpened(0.5)];

    fn close(first: f32, second: f32) -> bool {
        (first - second).abs() < 1e-4
    }

    #[test]
    fn a_flat_image_stays_flat_with_every_filter_and_step() {
        let source = vec![[0.25, 0.5, 0.125, 1.0]; 64 * 64];
        for filter in FILTERS {
            for mapping in [Mapping::uniform(8.0), Mapping { step: [8.5, 8.0], shift: [0.0, 0.0] }] {
                let out = resample(&source, 64, (6, 6), mapping, filter);
                // At the centre the filter falls entirely inside the image.
                let middle = out[3 * 6 + 3];
                assert!(close(middle[0], 0.25) & close(middle[3], 1.0));
            }
        }
    }

    #[test]
    fn outside_the_image_is_transparent() {
        // A full 8 × 8 image, reduced by 4 into a 4 × 4 one with step 4: two full pixels at the
        // centre, the border half outside.
        let source = vec![[1.0, 1.0, 1.0, 1.0]; 64];
        let out = resample(&source, 8, (4, 4), Mapping::uniform(4.0), Filter::Area);
        assert!(close(out[5][3], 1.0));
        let wide = resample(&source, 8, (6, 6), Mapping::uniform(4.0), Filter::Area);
        assert!(close(wide[0][3], 0.0), "the corner is outside");
        assert!(close(wide[6 + 1][3], 0.0), "the second is still outside");
        assert!(close(wide[2 * 6 + 2][3], 1.0));
    }

    #[test]
    fn the_area_filter_counts_the_parts_of_the_pixels() {
        // A row of 3 pixels, 0 1 0, reduced to 2 with step 1.5: each small pixel covers one and a
        // half pixels, and takes half of the lit pixel.
        let source = vec![[0.0; 4], [1.0; 4], [0.0; 4]];
        let out = resample(&source, 3, (2, 1), Mapping { step: [1.5, 1.0], shift: [0.0, 0.0] }, Filter::Area);
        assert!(close(out[0][3], 1.0 / 3.0) && close(out[1][3], 1.0 / 3.0), "{out:?}");
    }

    #[test]
    fn enlarging_keeps_a_flat_image_and_interpolates_a_step() {
        let source = vec![[0.5, 0.5, 0.5, 1.0]; 16 * 16];
        for filter in FILTERS {
            let out = resample(&source, 16, (64, 64), Mapping::uniform(0.25), filter);
            assert!(close(out[32 * 64 + 32][0], 0.5));
        }
        let step = [[0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0]];
        let out =
            resample(&step, 2, (8, 1), Mapping { step: [0.25, 1.0], shift: [0.0, 0.0] }, Filter::Lanczos3);
        assert!(out[3][0] > out[1][0] && out[6][0] > out[3][0], "{out:?}");
    }

    #[test]
    fn the_shift_moves_the_image() {
        let mut source = vec![[0.0; 4]; 16];
        source[0] = [1.0; 4];
        // The lit pixel is the first of 16; with the shift of 6 small pixels to the right it falls
        // in the seventh of 16.
        let out =
            resample(&source, 16, (16, 1), Mapping { step: [1.0, 1.0], shift: [6.0, 0.0] }, Filter::Area);
        assert!(close(out[6][3], 1.0), "{out:?}");
    }

    #[test]
    fn sharp_filters_overshoot_and_are_bounded() {
        // A sharp jump: the negative lobes of Lanczos would take it out of the limits.
        let source: Vec<Linear> = (0..64).map(|x| if x < 32 { [0.0; 4] } else { [1.0; 4] }).collect();
        for filter in FILTERS {
            let out = resample(&source, 64, (16, 1), Mapping { step: [4.0, 1.0], shift: [0.0, 0.0] }, filter);
            assert!(out.iter().all(|pixel| (0.0..=1.0).contains(&pixel[3]) && pixel[0] <= pixel[3]));
        }
        let same = |first: Linear, second: Linear| first.iter().zip(second).all(|(a, b)| close(*a, b));
        assert!(same(bound([2.0, -1.0, 0.5, 0.4]), [0.4, 0.0, 0.4, 0.4]));
        assert!(same(bound([0.5, 0.5, 0.5, -0.2]), [0.0; 4]));
    }

    #[test]
    fn the_kernels_have_their_known_values() {
        assert!(
            close(lanczos(0.0, 3.0), 1.0) && close(lanczos(1.0, 3.0), 0.0) && close(lanczos(3.5, 3.0), 0.0)
        );
        assert!(lanczos(1.5, 3.0) < 0.0, "the first negative lobe");
    }

    #[test]
    fn sharpening_pushes_a_pixel_away_from_its_neighbours() {
        let mut pixels = vec![[0.5, 0.5, 0.5, 1.0]; 9];
        pixels[4] = [0.6, 0.6, 0.6, 1.0];
        let out = sharpen(&pixels, 3, 1.0);
        // The weighted mean around the centre: (4 × 0.6 + 12 × 0.5) / 16.
        let blurred = (4.0 * 0.6 + 12.0 * 0.5) / 16.0;
        assert!(close(out[4][0], 0.6 + (0.6 - blurred)));
        assert!(out[0][0] < 0.5, "the neighbours move away on the other side");
    }
}
