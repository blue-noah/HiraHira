//! The digits of the ema's score, brushed as on the desktop.
//!
//! The shape is that of the renderer's `digits.rs` (ADR 0016): seven segments, each a brush
//! stroke that starts at one end and reaches the other, overlapping at the corners, with the digit
//! leaning slightly to the right and the horizontals rising. Here each stroke is a brush stroke
//! that thins towards its end, sampled 8 × 8 times per pixel and squeezed by 15/16 horizontally
//! like the font. Each pixel takes, among the three fixed screen colours (ink, ink at 2/3 and
//! paper, [`screen_inks`]), the one nearest in Oklab to the ink spread on the paper by its
//! coverage, in linear light ([`tone`]): so the thresholds between the tones fall where the eye
//! sees halfway, not at fixed coverages. On the screen the dark attack of the desktop brush is the
//! same full ink: there are only three fixed colours for text.
//!
//! The digits are written in a `.hhs` sheet of 10 cells in one row, from `0` to `9`, and in a
//! `.metrics` file, all numbers 16-bit big-endian:
//!
//! | byte | content |
//! |------|---------|
//! | 0    | `HHFM` |
//! | 4    | version, 1 |
//! | 6    | the first character, `0`, and how many there are, 10 |
//! | 10   | width and height of a cell, columns of the grid, 10 |
//! | 16   | the x of the pen in the cell and the row of the baseline, the bottom of the digits |
//! | 20   | for each digit: the advance in sixteenths of a pixel and the width of the ink from the left edge of the cell |

use super::colour::{Lab, lab, linear, nearest, oklab};
use super::palette::{SCREEN_INK, SCREEN_INK_LIGHT, SCREEN_PAPER, screen_inks};
use super::planar::Sheet;

/// The lit segments of each digit: a (top), b, c (right), d (bottom), e, f (left), g (centre).
const DIGITS: [u8; 10] = [
    0b011_1111, 0b000_0110, 0b101_1011, 0b100_1111, 0b110_0110, 0b110_1101, 0b111_1101, 0b000_0111,
    0b111_1111, 0b110_1111,
];
/// Where each segment starts and ends in the digit's square, in the order a, b, c, d, e, f, g:
/// from left to right and from top to bottom, as one writes.
const SEGMENTS: [([f32; 2], [f32; 2]); 7] = [
    ([0.0, 0.0], [1.0, 0.0]),
    ([1.0, 0.0], [1.0, 0.5]),
    ([1.0, 0.5], [1.0, 1.0]),
    ([0.0, 1.0], [1.0, 1.0]),
    ([0.0, 0.5], [0.0, 1.0]),
    ([0.0, 0.0], [0.0, 0.5]),
    ([0.0, 0.5], [1.0, 0.5]),
];
/// Width of a digit relative to the height.
const WIDTH: f32 = 0.5;
/// Space between the digits relative to the height.
const GAP: f32 = 0.34;
/// How much the digit leans to the right at the top, relative to the height.
const SKEW: f32 = 0.06;
/// How much the strokes extend at each end, relative to the height.
const OVERLAP: f32 = 0.03;
/// How much the horizontal strokes rise towards the right, relative to the height.
const RISE: f32 = 0.035;
/// The thickness of the horizontal and vertical strokes, relative to the height.
const STROKES: [f32; 2] = [0.12, 0.16];
/// How much the brush thins at the end of the stroke.
const TAPER: f32 = 0.55;
/// PAL pixels are wide: the digits are squeezed by 15/16.
const SQUEEZE: f32 = 15.0 / 16.0;
/// The margin around the digit in the cell.
const PAD: u16 = 2;
/// The samples per side of a pixel.
const SAMPLES: u16 = 8;
/// The coverage, in 255ths, from which a pixel whose nearest tone is the paper is drawn, as a halo.
const HALO: u8 = 51;

/// A stroke: from where to where, and how wide it is at the start.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stroke {
    from: [f32; 2],
    to: [f32; 2],
    width: f32,
}

impl Stroke {
    /// Where the point falls along the stroke, from 0 to 1, if the brush stroke covers it.
    fn covers(&self, point: [f32; 2]) -> Option<f32> {
        let along = [self.to[0] - self.from[0], self.to[1] - self.from[1]];
        let offset = [point[0] - self.from[0], point[1] - self.from[1]];
        let length = along[0].mul_add(along[0], along[1] * along[1]).max(f32::EPSILON);
        let t = (offset[0].mul_add(along[0], offset[1] * along[1]) / length).clamp(0.0, 1.0);
        let distance = (offset[0] - along[0] * t).hypot(offset[1] - along[1] * t);
        let radius = self.width / 2.0 * (1.0 - (1.0 - TAPER) * t);
        (distance <= radius).then_some(t)
    }
}

/// The strokes of digit `digit`, `height` pixels tall, with the top left corner at `corner`.
fn strokes(digit: usize, corner: [f32; 2], height: f32) -> Vec<Stroke> {
    let place = |[x, y]: [f32; 2]| {
        [corner[0] + (x * WIDTH + (1.0 - y) * SKEW) * height * SQUEEZE, corner[1] + y * height]
    };
    let lit = DIGITS[digit % 10];
    let mut strokes = Vec::new();
    for (segment, (from, to)) in
        SEGMENTS.into_iter().enumerate().filter(|(segment, _)| lit & (1 << segment) != 0)
    {
        let (from, to) = (place(from), place(to));
        let across = segment == 0 || segment == 3 || segment == 6;
        let length = (to[0] - from[0]).hypot(to[1] - from[1]);
        let step =
            [(to[0] - from[0]) / length * OVERLAP * height, (to[1] - from[1]) / length * OVERLAP * height];
        let rise = if across { RISE * height } else { 0.0 };
        strokes.push(Stroke {
            from: [from[0] - step[0], from[1] - step[1]],
            to: [to[0] + step[0], to[1] + step[1] - rise],
            width: STROKES[usize::from(!across)] * height,
        });
    }
    strokes
}

/// The width and height of a cell for digits `height` tall.
#[must_use]
pub fn cell(height: u16) -> (u16, u16) {
    padded_cell(height, PAD)
}

/// The cell for digits `height` tall with the margin `pad`.
fn padded_cell(height: u16, pad: u16) -> (u16, u16) {
    let ink = (WIDTH + SKEW + STROKES[1]) * f32::from(height) * SQUEEZE;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "small measurements")]
    let width = ink.ceil() as u16 + 2 * pad;
    (width, height + 2 * pad)
}

/// The advance from one digit to the next, in pixels.
#[must_use]
pub fn advance(height: u16) -> f32 {
    (WIDTH + GAP) * f32::from(height) * SQUEEZE
}

/// The sheet of the ten digits, `height` pixels tall, in the tones of [`tone`].
#[must_use]
pub fn sheet(height: u16) -> Sheet {
    padded(height, PAD)
}

/// The screen colour of a pixel covered by ink for `coverage`, if it is drawn: the nearest of
/// ink, ink at 2/3 and paper to the ink spread on the paper. The paper is drawn, as a halo, only
/// from a coverage of 1/5 ([`HALO`]); below that the pixel is empty.
#[must_use]
pub fn tone(coverage: f32) -> Option<u8> {
    let inks = screen_inks();
    let [ink, paper] = [linear(inks[0]), linear(inks[2])];
    let stained: [f32; 3] =
        core::array::from_fn(|channel| paper[channel] + (ink[channel] - paper[channel]) * coverage);
    let choices: [Lab; 3] = inks.map(lab);
    match nearest(&choices, oklab(stained)) {
        0 => Some(SCREEN_INK),
        1 => Some(SCREEN_INK_LIGHT),
        _ => (coverage * 255.0 >= f32::from(HALO)).then_some(SCREEN_PAPER),
    }
}

/// Like [`sheet`], with the margin `pad` around the digit instead of [`PAD`]: at a large size,
/// with a proportional margin, the strokes do not leave the cell.
#[must_use]
pub fn padded(height: u16, pad: u16) -> Sheet {
    let coverage = coverage(height, pad);
    let (width, cell_height) = padded_cell(height, pad);
    let mut sheet = Sheet::new((width, cell_height), (10, 1));
    for (at, value) in coverage.into_iter().enumerate() {
        if let Some(colour) = tone(value) {
            sheet.pixels[at] = colour;
            sheet.mask[at] = true;
        }
    }
    sheet
}

/// The ink coverage of each pixel of the sheet of digits `height` tall with the margin `pad`,
/// from 0 to 1, with [`SAMPLES`] × [`SAMPLES`] samples per pixel.
#[must_use]
pub fn coverage(height: u16, pad: u16) -> Vec<f32> {
    let (width, cell_height) = padded_cell(height, pad);
    let row = usize::from(width) * 10;
    let mut coverage = vec![0.0; row * usize::from(cell_height)];
    let pad = f32::from(pad);
    for digit in 0..10 {
        let left = digit * usize::from(width);
        let strokes = strokes(digit, [pad, pad], f32::from(height));
        for y in 0..cell_height {
            for x in 0..width {
                let inside = (0..SAMPLES * SAMPLES)
                    .filter(|sample| {
                        let point = [
                            f32::from(x) + (f32::from(sample % SAMPLES) + 0.5) / f32::from(SAMPLES),
                            f32::from(y) + (f32::from(sample / SAMPLES) + 0.5) / f32::from(SAMPLES),
                        ];
                        strokes.iter().any(|stroke| stroke.covers(point).is_some())
                    })
                    .count();
                #[allow(clippy::cast_precision_loss, reason = "64 samples")]
                let share = inside as f32 / f32::from(SAMPLES * SAMPLES);
                coverage[usize::from(y) * row + left + usize::from(x)] = share;
            }
        }
    }
    coverage
}

/// The `.metrics` file of the digits: first character `0`, ten characters in one row, the pen at
/// [`PAD`] and the baseline at the bottom of the digits; for each digit the advance and the width
/// of the ink from the left edge of the cell.
#[must_use]
pub fn encode(sheet: &Sheet, height: u16) -> Vec<u8> {
    let mut file = b"HHFM".to_vec();
    for value in [1, u16::from(b'0'), 10, sheet.cell.0, sheet.cell.1, 10, PAD, PAD + height] {
        file.extend_from_slice(&value.to_be_bytes());
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "small advances")]
    let sixteenths = (advance(height) * 16.0).round() as u16;
    let (row, width) = (usize::from(sheet.width()), usize::from(sheet.cell.0));
    for digit in 0..10 {
        let ink = (0..width)
            .filter(|x| (0..usize::from(sheet.cell.1)).any(|y| sheet.mask[y * row + digit * width + x]))
            .max()
            .map_or(0, |x| x + 1);
        file.extend_from_slice(&sixteenths.to_be_bytes());
        file.extend_from_slice(&u16::try_from(ink).unwrap_or(u16::MAX).to_be_bytes());
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(file: &[u8], at: usize) -> u16 {
        u16::from_be_bytes([file[at], file[at + 1]])
    }

    #[test]
    fn eight_lights_every_segment_and_one_only_the_right_side() {
        assert_eq!(strokes(8, [0.0, 0.0], 14.0).len(), 7);
        let one = strokes(1, [0.0, 0.0], 14.0);
        assert_eq!(one.len(), 2);
        assert!(one.iter().all(|stroke| stroke.from[0] > 5.0), "{one:?}");
        let counts: Vec<_> = (0..10).map(|digit| strokes(digit, [0.0, 0.0], 10.0).len()).collect();
        assert_eq!(counts, [6, 2, 5, 5, 4, 5, 6, 3, 7, 6]);
    }

    #[test]
    fn a_stroke_tapers_towards_its_end() {
        let stroke = Stroke { from: [0.0, 0.0], to: [10.0, 0.0], width: 2.0 };
        assert_eq!(stroke.covers([0.0, 0.9]), Some(0.0));
        assert_eq!(stroke.covers([10.0, 0.9]), None, "at the end it is thinner");
        assert_eq!(stroke.covers([5.0, 3.0]), None);
        let dot = Stroke { from: [1.0, 1.0], to: [1.0, 1.0], width: 2.0 };
        assert_eq!(dot.covers([1.5, 1.0]), Some(0.0));
    }

    #[test]
    fn the_tones_follow_the_coverage_where_the_eye_sees_halfway() {
        assert_eq!(tone(1.0), Some(SCREEN_INK));
        assert_eq!(tone(0.0), None);
        assert_eq!(tone(0.25), Some(SCREEN_PAPER), "the paper halo");
        let light = (0..=100_u8)
            .map(|share| f32::from(share) / 100.0)
            .filter(|&share| tone(share) == Some(SCREEN_INK_LIGHT));
        let (low, high) =
            light.fold((1.0_f32, 0.0_f32), |(low, high), share| (low.min(share), high.max(share)));
        assert!(low > 0.2 && high < 0.99 && low < high, "{low} {high}");
    }

    #[test]
    fn the_digits_are_brushed_in_ink_tones() {
        let sheet = sheet(14);
        assert_eq!(sheet.cell, cell(14));
        assert_eq!(sheet.grid, (10, 1));
        let (width, height) = (usize::from(sheet.cell.0), usize::from(sheet.cell.1));
        let row = usize::from(sheet.width());
        let tones = |digit: usize| -> Vec<u8> {
            (0..height)
                .flat_map(|y| (0..width).map(move |x| (x, y)))
                .filter(|&(x, y)| sheet.mask[y * row + digit * width + x])
                .map(|(x, y)| sheet.pixels[y * row + digit * width + x])
                .collect()
        };
        let eight = tones(8);
        for tone in [0, 1, 2] {
            assert!(eight.contains(&tone), "{tone} in {eight:?}");
        }
        assert!(tones(1).len() < tones(8).len());
        // No ink touches the edge of the cell.
        for y in 0..height {
            assert!(!sheet.mask[y * row] && !sheet.mask[y * row + width - 1]);
        }
    }

    #[test]
    fn a_wider_margin_moves_the_digits_and_keeps_their_shape() {
        let (narrow, wide) = (sheet(14), padded(14, 5));
        assert_eq!(wide.cell, (narrow.cell.0 + 6, narrow.cell.1 + 6));
        let ink = |sheet: &Sheet| sheet.mask.iter().filter(|shown| **shown).count();
        assert_eq!(ink(&narrow), ink(&wide));
        let (row, wide_row) = (usize::from(narrow.width()), usize::from(wide.width()));
        assert_eq!(narrow.mask[5 * row + 7], wide.mask[8 * wide_row + 10]);
    }

    #[test]
    fn the_metrics_start_at_zero_and_advance_like_the_desktop() {
        let sheet = sheet(14);
        let file = encode(&sheet, 14);
        assert_eq!(&file[0..4], b"HHFM");
        assert_eq!(file.len(), 20 + 4 * 10);
        assert_eq!(word(&file, 6), u16::from(b'0'));
        assert_eq!((word(&file, 8), word(&file, 14)), (10, 10));
        assert_eq!((word(&file, 16), word(&file, 18)), (PAD, PAD + 14));
        assert_eq!(word(&file, 20), 176, "0.84 × 14 × 15/16 = 11.025 pixels");
        assert!((advance(14) - 11.025).abs() < 1e-3);
        let ink = |digit: usize| word(&file, 22 + 4 * digit);
        assert!(ink(8) > PAD + 6 && ink(8) < sheet.cell.0);
        assert!(ink(1) >= ink(7) - 1, "the one sits on the right like the seven");
    }
}
