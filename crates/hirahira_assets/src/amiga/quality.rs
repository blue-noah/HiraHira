//! The quality measures: how far an Amiga image strays from the ideal reference, and where. The
//! `amiga_quality` example uses them (`assets/build/amiga-quality/README.md`).
//!
//! - **The difference** is the ΔE in Oklab multiplied by 100 ([`delta_e`]): the Euclidean distance
//!   between two colours, which resembles the one the eye sees. A difference of about 2 is just
//!   visible between two flat areas side by side.
//! - **The zones** ([`zones`]) say where the loss is: the rim of a shape or a jump in colour, a
//!   small detail, a gradient, a flat area.
//! - **The sheets** are read with the labels of a 5 × 7 pixel font ([`write`]) and the heat maps
//!   of the difference ([`heat`]).
//! - **The banks** of the bloom and of the sprites merge the least used colours into the nearest,
//!   as the game does ([`merge`]).

use image::imageops::{self, FilterType};
use image::{Rgb32FImage, RgbImage, Rgba32FImage};

use super::colour::{Lab, Rgb};

/// A pixel in linear light with premultiplied alpha: red, green, blue and alpha.
pub type Linear = [f32; 4];

/// The zones an image is divided into to say where the loss is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// The rim of a shape, or a sharp jump in colour.
    Edge,
    /// A small detail: a pixel that stands out from its neighbours.
    Detail,
    /// A gradient: the colour changes slowly.
    Gradient,
    /// A flat area.
    Flat,
}

/// The zones, in the order of the tables.
pub const ZONES: [Zone; 4] = [Zone::Edge, Zone::Detail, Zone::Gradient, Zone::Flat];

impl Zone {
    /// The name of the zone, for the tables.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Edge => "edge",
            Self::Detail => "detail",
            Self::Gradient => "gradient",
            Self::Flat => "flat",
        }
    }
}

/// The colour jump between two neighbouring pixels, in ΔE, from which a pixel is on the rim.
pub const EDGE: f32 = 12.0;
/// How much a pixel must stand out from the mean of its neighbours, in ΔE, to be a detail.
pub const DETAIL: f32 = 4.0;
/// The colour change between neighbours, in ΔE, from which a zone is no longer flat but graded.
pub const GRADIENT: f32 = 0.6;
/// The alpha below which a pixel is transparent and above 1 − `CLEAR` full: in between it is on the rim.
pub const CLEAR: f32 = 0.02;

/// The difference between two Oklab colours, × 100.
#[must_use]
pub fn delta_e(first: Lab, second: Lab) -> f32 {
    super::colour::distance(first, second).sqrt() * 100.0
}

/// The pixel-by-pixel differences between two Oklab images of the same size.
#[must_use]
pub fn deltas(first: &[Lab], second: &[Lab]) -> Vec<f32> {
    first.iter().zip(second).map(|(a, b)| delta_e(*a, *b)).collect()
}

/// Mean, 95th percentile and maximum of a set of differences.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    /// How many values.
    pub count: usize,
    /// The mean.
    pub mean: f32,
    /// The value below which 95 % of the values lie.
    pub p95: f32,
    /// The maximum.
    pub max: f32,
}

/// The summary of the differences `values`; all zero if there are none.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "means and indices of images"
)]
pub fn summary(values: impl IntoIterator<Item = f32>) -> Summary {
    let mut sorted: Vec<f32> = values.into_iter().collect();
    if sorted.is_empty() {
        return Summary::default();
    }
    sorted.sort_by(f32::total_cmp);
    let count = sorted.len();
    let mean = (sorted.iter().map(|value| f64::from(*value)).sum::<f64>() / count as f64) as f32;
    let p95 = sorted[((count - 1) as f32 * 0.95).round() as usize];
    Summary { count, mean, p95, max: sorted[count - 1] }
}

/// The zone of each pixel of an image `lab` `width` wide, with the alpha `alpha` (1 for full
/// images): on the rim if the alpha is halfway, if a neighbour is on the other side of the ½
/// threshold, or if the colour jumps by [`EDGE`] towards a neighbour; then a detail if it stands
/// out from the mean of the neighbours by [`DETAIL`]; a gradient if it changes by [`GRADIENT`];
/// flat the rest. The neighbours are the eight around it, inside the image.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "at most eight neighbours")]
pub fn zones(lab: &[Lab], alpha: &[f32], width: usize) -> Vec<Zone> {
    let height = lab.len() / width.max(1);
    let shown = |at: usize| alpha[at] >= 0.5;
    (0..lab.len())
        .map(|at| {
            let (x, y) = (at % width, at / width);
            let mut neighbours = Vec::with_capacity(8);
            for ny in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    if (nx, ny) != (x, y) {
                        neighbours.push(ny * width + nx);
                    }
                }
            }
            let half = alpha[at] > CLEAR && alpha[at] < 1.0 - CLEAR;
            let crossing = neighbours.iter().any(|&near| shown(near) != shown(at));
            let jump = neighbours.iter().map(|&near| delta_e(lab[at], lab[near])).fold(0.0, f32::max);
            if half || crossing || jump >= EDGE {
                return Zone::Edge;
            }
            let count = neighbours.len().max(1) as f32;
            let mean =
                [0, 1, 2].map(|axis| neighbours.iter().map(|&near| lab[near][axis]).sum::<f32>() / count);
            if delta_e(lab[at], mean) >= DETAIL {
                Zone::Detail
            } else if jump >= GRADIENT {
                Zone::Gradient
            } else {
                Zone::Flat
            }
        })
        .collect()
}

/// The loss in a zone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZoneLoss {
    /// The share of the pixels that lie in the zone.
    pub pixels: f32,
    /// The mean difference in the zone.
    pub mean: f32,
    /// The share of the total difference that lies in the zone.
    pub error: f32,
}

/// The loss `deltas` split by the zones `zones`, in the order of [`ZONES`], only where `counted`.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "pixel counts")]
pub fn by_zone(deltas: &[f32], zones: &[Zone], counted: &[bool]) -> [ZoneLoss; 4] {
    let total: f32 =
        deltas.iter().zip(counted).filter(|(_, counted)| **counted).map(|(delta, _)| delta).sum();
    let pixels = counted.iter().filter(|counted| **counted).count();
    ZONES.map(|zone| {
        let inside: Vec<f32> = deltas
            .iter()
            .zip(zones)
            .zip(counted)
            .filter(|((_, at), counted)| **at == zone && **counted)
            .map(|((delta, _), _)| *delta)
            .collect();
        let sum: f32 = inside.iter().sum();
        ZoneLoss {
            pixels: inside.len() as f32 / pixels.max(1) as f32,
            mean: sum / inside.len().max(1) as f32,
            error: if total > 0.0 { sum / total } else { 0.0 },
        }
    })
}

/// How many different colours there are among `colours`.
#[must_use]
pub fn unique<T: Ord + Copy>(colours: impl IntoIterator<Item = T>) -> usize {
    let mut seen: Vec<T> = colours.into_iter().collect();
    seen.sort_unstable();
    seen.dedup();
    seen.len()
}

/// The points of the heat map scale: the difference and its colour.
pub const HEAT: [(f32, Rgb); 6] = [
    (0.0, [0, 0, 0]),
    (1.0, [20, 24, 70]),
    (3.0, [40, 70, 170]),
    (6.0, [170, 50, 150]),
    (12.0, [245, 120, 40]),
    (24.0, [255, 245, 190]),
];

/// The colour of the difference `delta` in the heat map: black if equal, then blue, purple,
/// orange and warm white from 24 up.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "between 0 and 255")]
pub fn heat(delta: f32) -> Rgb {
    let delta = delta.max(0.0);
    for pair in HEAT.windows(2) {
        let ((from, low), (to, high)) = (pair[0], pair[1]);
        if delta < to {
            let t = (delta - from) / (to - from);
            return [0, 1, 2].map(|channel| {
                (f32::from(low[channel]) + (f32::from(high[channel]) - f32::from(low[channel])) * t).round()
                    as u8
            });
        }
    }
    HEAT[HEAT.len() - 1].1
}

/// The pixel `pixel` over the full colour `under`, both in linear light.
#[must_use]
pub fn over(pixel: Linear, under: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|channel| pixel[channel] + under[channel] * (1.0 - pixel[3]))
}

/// A `width` × `height` image in linear light with premultiplied alpha reduced by `factor` with
/// the filter `filter`; each pixel keeps its alpha between 0 and 1 and its colour between 0 and the
/// alpha, even where Lanczos overshoots.
#[must_use]
pub fn reduce(pixels: &[Linear], width: u32, height: u32, factor: u32, filter: FilterType) -> Vec<Linear> {
    let at = |x: u32, y: u32| pixels[(y * width + x) as usize];
    let image = Rgba32FImage::from_fn(width, height, |x, y| image::Rgba(at(x, y)));
    let reduced = imageops::resize(&image, width / factor, height / factor, filter);
    reduced
        .pixels()
        .map(|pixel| {
            let alpha = pixel.0[3].clamp(0.0, 1.0);
            let [r, g, b, _] = pixel.0.map(|value| value.clamp(0.0, alpha));
            [r, g, b, alpha]
        })
        .collect()
}

/// A full image in linear light enlarged or reduced to `size` with the filter `filter`.
#[must_use]
pub fn resize(
    pixels: &[[f32; 3]],
    (width, height): (u32, u32),
    size: (u32, u32),
    filter: FilterType,
) -> Vec<[f32; 3]> {
    let image = Rgb32FImage::from_fn(width, height, |x, y| image::Rgb(pixels[(y * width + x) as usize]));
    let resized = imageops::resize(&image, size.0, size.1, filter);
    resized.pixels().map(|pixel| pixel.0.map(|value| value.clamp(0.0, 1.0))).collect()
}

/// The full image `pixels`, `width` wide, blurred with the binomial kernel 1 4 6 4 1
/// horizontally and vertically, in linear light: as the eye sees it from afar, where the
/// dithering melts together. At the edges the pixel repeats.
#[must_use]
pub fn blur(pixels: &[[f32; 3]], width: usize) -> Vec<[f32; 3]> {
    const KERNEL: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
    let height = pixels.len() / width.max(1);
    let pass = |source: &[[f32; 3]], horizontal: bool| -> Vec<[f32; 3]> {
        (0..source.len())
            .map(|at| {
                let (x, y) = (at % width, at / width);
                let mut sum = [0.0_f32; 3];
                for (offset, weight) in (-2_isize..=2).zip(KERNEL) {
                    let (nx, ny) = if horizontal {
                        (x.saturating_add_signed(offset).min(width - 1), y)
                    } else {
                        (x, y.saturating_add_signed(offset).min(height - 1))
                    };
                    let pixel = source[ny * width + nx];
                    for axis in 0..3 {
                        sum[axis] += pixel[axis] * weight;
                    }
                }
                sum
            })
            .collect()
    };
    pass(&pass(pixels, true), false)
}

/// For each colour used by `usage` pixels, the colour it ends up in if at most `slots` remain:
/// like `Bank::choose_few` of the game's sprites, the least used (and among those the highest) is
/// merged into the nearest still alive by `distance` (and among those the lowest), until `slots`
/// remain. Colour 0, the transparent one, does not count and stays 0.
#[must_use]
pub fn merge(usage: &[u32], slots: usize, distance: impl Fn(usize, usize) -> u32) -> Vec<usize> {
    let mut usage = usage.to_vec();
    if let Some(clear) = usage.first_mut() {
        *clear = 0;
    }
    let mut target: Vec<usize> = (0..usage.len()).collect();
    let mut alive: Vec<usize> = (1..usage.len()).filter(|&index| usage[index] > 0).collect();
    while alive.len() > slots.max(1) {
        let at = (0..alive.len()).min_by_key(|&at| (usage[alive[at]], usize::MAX - alive[at])).unwrap_or(0);
        let rare = alive.swap_remove(at);
        let near = alive.iter().copied().min_by_key(|&index| (distance(rare, index), index)).unwrap_or(rare);
        usage[near] += usage[rare];
        usage[rare] = 0;
        for goes in &mut target {
            if *goes == rare {
                *goes = near;
            }
        }
    }
    target
}

/// The distance between two colours as the game weighs it for the banks: green counts more.
#[must_use]
pub fn game_distance(first: Rgb, second: Rgb) -> u32 {
    [2, 4, 3]
        .iter()
        .zip(first.iter().zip(second))
        .map(|(weight, (a, b))| weight * u32::from(a.abs_diff(b)).pow(2))
        .sum()
}

/// The rows of each letter of the pixel font, 5 × 7, from bit 4 on the left.
const GLYPHS: [(char, [u8; 7]); 50] = [
    ('A', [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
    ('B', [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110]),
    ('C', [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110]),
    ('D', [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110]),
    ('E', [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111]),
    ('F', [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000]),
    ('G', [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111]),
    ('H', [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
    ('I', [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
    ('J', [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100]),
    ('K', [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001]),
    ('L', [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111]),
    ('M', [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001]),
    ('N', [0b10001, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001]),
    ('O', [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
    ('P', [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000]),
    ('Q', [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101]),
    ('R', [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001]),
    ('S', [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110]),
    ('T', [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100]),
    ('U', [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
    ('V', [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100]),
    ('W', [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010]),
    ('X', [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001]),
    ('Y', [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100]),
    ('Z', [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111]),
    ('0', [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110]),
    ('1', [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
    ('2', [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111]),
    ('3', [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110]),
    ('4', [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010]),
    ('5', [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110]),
    ('6', [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110]),
    ('7', [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000]),
    ('8', [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110]),
    ('9', [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100]),
    (' ', [0; 7]),
    ('-', [0, 0, 0, 0b11111, 0, 0, 0]),
    ('.', [0, 0, 0, 0, 0, 0b01100, 0b01100]),
    (',', [0, 0, 0, 0, 0b01100, 0b00100, 0b01000]),
    (':', [0, 0b01100, 0b01100, 0, 0b01100, 0b01100, 0]),
    ('/', [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000]),
    ('%', [0b11000, 0b11001, 0b00010, 0b00100, 0b01000, 0b10011, 0b00011]),
    ('(', [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010]),
    (')', [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000]),
    ('+', [0, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0]),
    ('=', [0, 0, 0b11111, 0, 0b11111, 0, 0]),
    ('>', [0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000]),
    ('<', [0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010]),
    ('?', [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0, 0b00100]),
];

/// The font letter for the character `character`: upper case, without accent; `?` if missing.
fn glyph(character: char) -> [u8; 7] {
    let plain = match character {
        'à' | 'á' | 'ā' => 'a',
        'è' | 'é' | 'ē' => 'e',
        'ì' | 'í' | 'ī' => 'i',
        'ò' | 'ó' | 'ō' => 'o',
        'ù' | 'ú' | 'ū' => 'u',
        'Δ' => 'd',
        '×' => 'x',
        other => other,
    }
    .to_ascii_uppercase();
    GLYPHS.iter().find(|(letter, _)| *letter == plain).map_or(GLYPHS[GLYPHS.len() - 1].1, |(_, rows)| *rows)
}

/// The width in pixels of the text `text` written with letters enlarged `scale` times.
#[must_use]
pub fn text_width(text: &str, scale: u32) -> u32 {
    u32::try_from(text.chars().count()).unwrap_or(u32::MAX).saturating_mul(6 * scale)
}

/// Writes `text` into the image from the corner `(x, y)`, with the pixel font enlarged `scale`
/// times in the colour `colour`. What falls outside the image is not written.
pub fn write(image: &mut RgbImage, (x, y): (u32, u32), text: &str, scale: u32, colour: Rgb) {
    for (index, character) in (0_u32..).zip(text.chars()) {
        let rows = glyph(character);
        let left = x + index * 6 * scale;
        for (row, bits) in (0_u32..).zip(rows) {
            for column in (0..5_u32).filter(|column| bits & (0b10000 >> column) != 0) {
                for dy in 0..scale {
                    for dx in 0..scale {
                        let (px, py) = (left + column * scale + dx, y + row * scale + dy);
                        if px < image.width() && py < image.height() {
                            image.put_pixel(px, py, image::Rgb(colour));
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amiga::colour::lab;

    #[test]
    fn the_difference_is_the_oklab_distance_times_a_hundred() {
        assert!((delta_e([0.5, 0.0, 0.0], [0.53, 0.0, 0.04]) - 5.0).abs() < 1e-4);
        assert!(delta_e(lab([255, 255, 255]), lab([0, 0, 0])) > 99.0);
        assert_eq!(deltas(&[[0.1; 3], [0.2; 3]], &[[0.1; 3], [0.2, 0.2, 0.23]]).len(), 2);
    }

    #[test]
    fn a_summary_has_the_mean_the_95th_percentile_and_the_maximum() {
        let values: Vec<f32> = (1..=100_u8).map(f32::from).collect();
        let summary = summary(values);
        assert_eq!(summary.count, 100);
        assert!((summary.mean - 50.5).abs() < 1e-4);
        assert!((summary.p95 - 95.0).abs() < 1e-4);
        assert!((summary.max - 100.0).abs() < 1e-4);
        assert_eq!(super::summary(Vec::new()), Summary::default(), "the same instance as the mean");
    }

    #[test]
    fn the_zones_tell_the_rim_a_small_detail_a_gradient_and_a_flat_field() {
        // 6 × 3: flat on the left, then a slow gradient, a light dot and a sharp jump.
        let width = 6;
        let mut lab = vec![[0.5, 0.0, 0.0]; 18];
        for y in 0..3 {
            lab[y * width + 2] = [0.51, 0.0, 0.0];
            lab[y * width + 3] = [0.52, 0.0, 0.0];
            lab[y * width + 5] = [0.9, 0.0, 0.0];
        }
        let alpha = vec![1.0; 18];
        let zones = zones(&lab, &alpha, width);
        assert_eq!(zones[0], Zone::Flat);
        assert_eq!(zones[2], Zone::Gradient);
        assert_eq!(zones[5], Zone::Edge, "the jump");
        assert_eq!(zones[4], Zone::Edge, "next to the jump");
        let mut dotted = vec![[0.5, 0.0, 0.0]; 9];
        dotted[4] = [0.56, 0.0, 0.0];
        assert_eq!(super::zones(&dotted, &[1.0; 9], 3)[4], Zone::Detail);
        // The alpha: halfway is rim, and also where a neighbour crosses the threshold.
        let mut half = [1.0; 9];
        half[0] = 0.4;
        let flat = vec![[0.5, 0.0, 0.0]; 9];
        let rim = super::zones(&flat, &half, 3);
        assert_eq!((rim[0], rim[4], rim[8]), (Zone::Edge, Zone::Edge, Zone::Flat));
        assert_eq!(Zone::Edge.name(), "edge");
        assert_eq!(ZONES.map(Zone::name), ["edge", "detail", "gradient", "flat"]);
    }

    #[test]
    fn the_loss_splits_by_zone_only_where_it_is_counted() {
        let deltas = [4.0, 2.0, 2.0, 100.0];
        let zones = [Zone::Edge, Zone::Flat, Zone::Flat, Zone::Detail];
        let losses = by_zone(&deltas, &zones, &[true, true, true, false]);
        assert!((losses[0].pixels - 1.0 / 3.0).abs() < 1e-6 && (losses[0].mean - 4.0).abs() < 1e-6);
        assert!((losses[0].error - 0.5).abs() < 1e-6);
        assert!(
            losses[1].pixels.abs() + losses[1].mean.abs() + losses[1].error.abs() < 1e-9,
            "the detail does not count"
        );
        assert!((losses[3].mean - 2.0).abs() < 1e-6 && (losses[3].error - 0.5).abs() < 1e-6);
        assert!(by_zone(&[0.0], &[Zone::Flat], &[true])[3].error.abs() < 1e-9);
    }

    #[test]
    fn the_unique_colours_are_counted_once() {
        assert_eq!(unique([[1, 2, 3], [1, 2, 3], [0, 0, 0]]), 2);
        assert_eq!(unique::<u8>([]), 0);
    }

    #[test]
    fn the_heat_goes_from_black_through_blue_and_orange_to_warm_white() {
        assert_eq!(heat(0.0), [0, 0, 0]);
        assert_eq!(heat(-1.0), [0, 0, 0]);
        assert_eq!(heat(3.0), HEAT[2].1);
        assert_eq!(heat(2.0), [30, 47, 120]);
        assert_eq!(heat(30.0), HEAT[5].1);
    }

    #[test]
    fn a_premultiplied_pixel_goes_over_its_background() {
        let mixed = over([0.2, 0.1, 0.0, 0.5], [0.4, 0.4, 0.4]);
        assert!(mixed.iter().zip([0.4, 0.3, 0.2]).all(|(got, want)| (got - want).abs() < 1e-6));
    }

    #[test]
    fn a_reduction_averages_and_stays_premultiplied() {
        let pixels = vec![[0.5, 0.25, 0.0, 0.5]; 16];
        let reduced = reduce(&pixels, 4, 4, 2, FilterType::Triangle);
        assert_eq!(reduced.len(), 4);
        for pixel in &reduced {
            assert!((pixel[0] - 0.5).abs() < 1e-5 && (pixel[3] - 0.5).abs() < 1e-5);
        }
        // Lanczos overshoots at jumps: it is brought back inside.
        let step: Vec<Linear> = (0..64).map(|at| if at % 8 < 4 { [0.0; 4] } else { [1.0; 4] }).collect();
        let sharp = reduce(&step, 8, 8, 2, FilterType::Lanczos3);
        assert!(sharp.iter().all(|pixel| pixel[3] <= 1.0 && pixel[0] <= pixel[3] && pixel[0] >= 0.0));
        let full = resize(&[[0.5; 3]; 4], (2, 2), (4, 4), FilterType::Nearest);
        assert_eq!(full, vec![[0.5; 3]; 16]);
    }

    #[test]
    fn a_blur_keeps_a_flat_field_and_spreads_a_dot() {
        assert_eq!(blur(&[[0.5; 3]; 12], 4), vec![[0.5; 3]; 12]);
        let mut dot = vec![[0.0; 3]; 25];
        dot[12] = [1.0; 3];
        let spread = blur(&dot, 5);
        assert!((spread[12][0] - 36.0 / 256.0).abs() < 1e-6);
        assert!((spread[0][0] - 1.0 / 256.0).abs() < 1e-6);
        let total: f32 = spread.iter().map(|pixel| pixel[0]).sum();
        assert!((total - 1.0).abs() < 1e-5);
    }

    #[test]
    fn the_rare_colours_melt_into_the_nearest_until_few_remain() {
        // Colours 1, 2, 3 and 4, all on a line: 1 and 2 close, 4 far.
        let rgb: [Rgb; 5] = [[0, 0, 0], [100, 100, 100], [104, 104, 104], [200, 200, 200], [250, 250, 250]];
        let distance = |a: usize, b: usize| game_distance(rgb[a], rgb[b]);
        let target = merge(&[50, 40, 1, 30, 20], 2, distance);
        // 2 (the least used) goes into 1, then 4 into 3.
        assert_eq!(target, vec![0, 1, 1, 3, 3]);
        assert_eq!(merge(&[0, 5, 5], 4, distance), vec![0, 1, 2], "already few");
        // With equal use the highest is merged, into the nearest and with a tie into the lowest.
        let target = merge(&[0, 5, 5, 5], 2, |_, _| 1);
        assert_eq!(target, vec![0, 1, 2, 1]);
        assert!(merge(&[], 1, distance).is_empty());
        assert_eq!(game_distance([1, 1, 1], [2, 3, 4]), 2 + 16 + 27);
    }

    #[test]
    fn the_pixel_font_writes_inside_the_image() {
        let mut image = RgbImage::new(40, 10);
        write(&mut image, (0, 0), "Aè?~", 1, [255, 0, 0]);
        assert_eq!(image.get_pixel(1, 0).0, [255, 0, 0], "the A at the top");
        assert_eq!(image.get_pixel(0, 0).0, [0, 0, 0]);
        assert_eq!(glyph('è'), glyph('E'));
        assert_eq!(glyph('~'), glyph('?'));
        for character in ['à', 'á', 'ā', 'é', 'ē', 'ì', 'í', 'ī', 'ò', 'ó', 'ō', 'ù', 'ú', 'ū', 'Δ', '×']
        {
            assert_ne!(glyph(character), glyph('?'), "{character}");
        }
        write(&mut image, (36, 8), "W", 2, [0, 255, 0]);
        assert_eq!(image.get_pixel(37, 9).0, [0, 255, 0], "outside the image it does not write");
        assert_eq!(text_width("ab", 2), 24);
    }
}
