//! The colours of the V9958 in the YJK screens: SCREEN 12 (YJK) and SCREEN 10 and 11 (YJK with
//! YAE), and its 16-colour palette.
//!
//! The pixels go in groups of four bytes, left to right. Each byte has the luminance Y of its
//! pixel in bits 7–3; bits 2–0 of the four bytes together make the chroma of the group, K from
//! bytes 0 and 1, J from bytes 2 and 3, each six bits in two's complement, low bits first. The
//! colour, in five bits per channel, is
//!
//! ```text
//! R = Y + J    G = Y + K    B = (5 Y − 2 J − K + 2) / 4
//! ```
//!
//! clamped between 0 and 31 (the division as in C, towards zero), as openMSX computes it
//! (`yjk2rgb` in `src/video/BitmapConverter.cc`).
//!
//! **YAE**: bit 3 of each byte says whether the pixel is YJK (0) or a palette colour (1), whose
//! index is then in bits 7–4. The YJK pixels keep only the even luminances: bit 3, the lowest
//! of Y, is zero. A palette pixel still gives its three low bits to the chroma of its group, so
//! drawing one over a YJK group must keep them ([`Mode::palette_byte`]).
//!
//! The palette has 16 colours of 3 bits per channel, written to port `0x9A` as two bytes,
//! `0RRR0BBB` and `00000GGG` ([`palette_bytes`]).

use super::super::amiga::colour::{Lab, distance, lab};

/// A colour as the V9958 makes it: red, green and blue from 0 to 31.
pub type Rgb5 = [u8; 3];
/// A palette colour: red, green and blue from 0 to 7.
pub type Rgb3 = [u8; 3];

/// The bit of a YAE byte that makes it a palette pixel.
pub const ATTRIBUTE: u8 = 0x08;

/// Which YJK screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// SCREEN 12: every pixel YJK, 32 luminances.
    Yjk,
    /// SCREEN 10 and 11: YJK pixels with 16 luminances, or palette pixels.
    Yae,
}

impl Mode {
    /// The luminances a YJK pixel can have, from 0 to 31.
    #[must_use]
    pub fn luminances(self) -> Vec<u8> {
        match self {
            Self::Yjk => (0..32).collect(),
            Self::Yae => (0..32).step_by(2).collect(),
        }
    }

    /// The palette pixel of colour `index` (0–15) over the byte `under`, whose chroma bits it
    /// keeps; only in YAE.
    #[must_use]
    pub const fn palette_byte(self, index: u8, under: u8) -> u8 {
        (index << 4) | ATTRIBUTE | (under & 0x07)
    }
}

/// The colour of luminance `y` (0–31) with chroma `j` and `k` (−32–31).
#[must_use]
pub fn decode(y: u8, j: i8, k: i8) -> Rgb5 {
    let (y, j, k) = (i16::from(y), i16::from(j), i16::from(k));
    let channel = |value: i16| u8::try_from(value.clamp(0, 31)).unwrap_or(0);
    [channel(y + j), channel(y + k), channel((5 * y - 2 * j - k + 2) / 4)]
}

/// The four bytes of a group: the luminances `ys` and the chroma `j` and `k`.
#[must_use]
pub fn group_bytes(ys: [u8; 4], j: i8, k: i8) -> [u8; 4] {
    let (j, k) = (j.cast_unsigned() & 0x3F, k.cast_unsigned() & 0x3F);
    let low = [k & 7, k >> 3, j & 7, j >> 3];
    [0, 1, 2, 3].map(|at| (ys[at] << 3) | low[at])
}

/// The chroma `(j, k)` of a group's four bytes.
#[must_use]
pub fn chroma(bytes: [u8; 4]) -> (i8, i8) {
    let six = |low: u8, high: u8| {
        let value = (low & 7) | ((high & 7) << 3);
        (value << 2).cast_signed() >> 2
    };
    (six(bytes[2], bytes[3]), six(bytes[0], bytes[1]))
}

/// The colours of a group's four bytes on the screen `mode`, in 8 bits per channel, with
/// `palette` for the palette pixels of YAE.
#[must_use]
pub fn decode_group(mode: Mode, bytes: [u8; 4], palette: &[Rgb3; 16]) -> [[u8; 3]; 4] {
    let (j, k) = chroma(bytes);
    bytes.map(|byte| {
        if mode == Mode::Yae && byte & ATTRIBUTE != 0 {
            eight3(palette[usize::from(byte >> 4)])
        } else {
            eight5(decode(byte >> 3, j, k))
        }
    })
}

/// A five-bit colour in eight bits.
#[must_use]
pub fn eight5(colour: Rgb5) -> [u8; 3] {
    colour.map(|channel| u8::try_from(u16::from(channel) * 255 / 31).unwrap_or(u8::MAX))
}

/// A palette colour in eight bits.
#[must_use]
pub fn eight3(colour: Rgb3) -> [u8; 3] {
    colour.map(|channel| u8::try_from(u16::from(channel) * 255 / 7).unwrap_or(u8::MAX))
}

/// The palette colour nearest to `rgb` in Oklab.
#[must_use]
pub fn nearest3(rgb: [u8; 3]) -> Rgb3 {
    let target = lab(rgb);
    let mut best = ([0, 0, 0], f32::MAX);
    for colour in
        (0..512u16).map(|code| [code >> 6, (code >> 3) & 7, code & 7].map(|c| u8::try_from(c).unwrap_or(0)))
    {
        let far = distance(lab(eight3(colour)), target);
        if far < best.1 {
            best = (colour, far);
        }
    }
    best.0
}

/// The two bytes of a palette colour for port `0x9A`.
#[must_use]
pub const fn palette_bytes([r, g, b]: Rgb3) -> [u8; 2] {
    [(r << 4) | b, g]
}

/// The Oklab colour of every luminance and chroma, to choose quickly: 32 × 64 × 64 entries.
#[derive(Debug)]
pub struct Table {
    labs: Vec<Lab>,
}

impl Default for Table {
    fn default() -> Self {
        Self::new()
    }
}

impl Table {
    /// The table.
    #[must_use]
    pub fn new() -> Self {
        let mut labs = Vec::with_capacity(32 * 64 * 64);
        for y in 0..32u8 {
            for j in -32..32i8 {
                for k in -32..32i8 {
                    labs.push(lab(eight5(decode(y, j, k))));
                }
            }
        }
        Self { labs }
    }

    fn at(&self, y: u8, j: i8, k: i8) -> Lab {
        let (j, k) = (usize::from(j.cast_unsigned() ^ 0x80) - 96, usize::from(k.cast_unsigned() ^ 0x80) - 96);
        self.labs[(usize::from(y) * 64 + j) * 64 + k]
    }
}

/// The group that shows `targets` (8-bit colours, as floats so that the error can be carried)
/// best on the screen `mode`: the chroma is searched around that of the mean colour, and each
/// pixel then takes its best luminance. Returns the bytes and the colours shown.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to the ranges")]
pub fn encode_group(table: &Table, mode: Mode, targets: [[f32; 3]; 4]) -> ([u8; 4], [[u8; 3]; 4]) {
    let five = targets.map(|colour| colour.map(|channel| channel.clamp(0.0, 255.0) * 31.0 / 255.0));
    let labs = targets.map(|colour| lab(colour.map(|channel| channel.clamp(0.0, 255.0).round() as u8)));
    let mean = |channel: usize| five.iter().map(|colour| colour[channel]).sum::<f32>() / 4.0;
    let luma = mean(0) / 4.0 + mean(1) / 8.0 + mean(2) / 2.0;
    let (j0, k0) = ((mean(0) - luma).round() as i16, (mean(1) - luma).round() as i16);
    let luminances = mode.luminances();
    let mut best = (f32::MAX, [0u8; 4], 0i8, 0i8);
    for j in (j0 - 3..=j0 + 3).map(|j| j.clamp(-32, 31) as i8) {
        for k in (k0 - 3..=k0 + 3).map(|k| k.clamp(-32, 31) as i8) {
            let mut ys = [0u8; 4];
            let mut total = 0.0;
            for (at, target) in labs.iter().enumerate() {
                let (y, far) = luminances
                    .iter()
                    .map(|&y| (y, distance(table.at(y, j, k), *target)))
                    .fold((0, f32::MAX), |best, next| if next.1 < best.1 { next } else { best });
                ys[at] = y;
                total += far;
            }
            if total < best.0 {
                best = (total, ys, j, k);
            }
        }
    }
    let (_, ys, j, k) = best;
    (group_bytes(ys, j, k), ys.map(|y| eight5(decode(y, j, k))))
}

/// The image `pixels` (8-bit colours, `width` a multiple of 4) on the screen `mode`, with the
/// error carried at `strength` (0 none, 1 the whole of Floyd and Steinberg) to the pixels not yet
/// chosen: the bytes, one per pixel.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "image sizes")]
pub fn encode(table: &Table, mode: Mode, pixels: &[[u8; 3]], width: usize, strength: f32) -> Vec<u8> {
    let height = pixels.len() / width.max(1);
    let mut wanted: Vec<[f32; 3]> = pixels.iter().map(|pixel| pixel.map(f32::from)).collect();
    let mut bytes = vec![0; pixels.len()];
    for y in 0..height {
        for group in (0..width / 4).map(|group| group * 4) {
            let at = y * width + group;
            let targets = [0, 1, 2, 3].map(|offset| wanted[at + offset]);
            let (chosen, shown) = encode_group(table, mode, targets);
            bytes[at..at + 4].copy_from_slice(&chosen);
            for offset in 0..4 {
                let x = group + offset;
                let error: [f32; 3] =
                    [0, 1, 2].map(|c| (targets[offset][c] - f32::from(shown[offset][c])) * strength);
                let mut carry = |dx: isize, dy: usize, share: f32| {
                    let Some(column) = x.checked_add_signed(dx).filter(|column| *column < width) else {
                        return;
                    };
                    // Within the group the pixels are already chosen: the error goes on past it.
                    if dy == 0 && column < group + 4 {
                        return;
                    }
                    if y + dy < height {
                        let target = &mut wanted[(y + dy) * width + column];
                        for c in 0..3 {
                            target[c] += error[c] * share;
                        }
                    }
                };
                carry(1, 0, 7.0 / 16.0);
                carry(-1, 1, 3.0 / 16.0);
                carry(0, 1, 5.0 / 16.0);
                carry(1, 1, 1.0 / 16.0);
            }
        }
    }
    bytes
}

/// The image of `bytes` (`width` a multiple of 4) on the screen `mode`, in 8-bit colours.
#[must_use]
pub fn decode_image(mode: Mode, bytes: &[u8], palette: &[Rgb3; 16]) -> Vec<[u8; 3]> {
    bytes
        .chunks_exact(4)
        .flat_map(|group| decode_group(mode, [group[0], group[1], group[2], group[3]], palette))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_formula_is_openmsx_s() {
        assert_eq!(decode(0, 0, 0), [0, 0, 0]);
        assert_eq!(decode(31, 0, 0), [31, 31, 31]);
        assert_eq!(decode(16, 4, -4), [20, 12, 19], "blue: (80 − 8 + 4 + 2) / 4");
        assert_eq!(decode(2, -20, 31), [0, 31, 5], "red and green clamped; blue (10 + 40 − 31 + 2) / 4");
        assert_eq!(decode(0, 31, 31), [31, 31, 0], "a negative blue is zero");
    }

    #[test]
    fn the_chroma_is_spread_over_the_low_bits_and_comes_back() {
        for (j, k) in [(0, 0), (-32, 31), (31, -32), (-1, 5), (17, -9)] {
            let bytes = group_bytes([1, 2, 3, 4], j, k);
            assert_eq!(chroma(bytes), (j, k));
            assert_eq!(bytes.map(|byte| byte >> 3), [1, 2, 3, 4]);
        }
        assert_eq!(group_bytes([0; 4], 0, -1), [7, 7, 0, 0], "K first, low bits first");
    }

    #[test]
    fn yae_keeps_the_even_luminances_and_palette_pixels_keep_the_chroma() {
        assert_eq!(Mode::Yjk.luminances().len(), 32);
        assert_eq!(Mode::Yae.luminances(), (0..16).map(|y| y * 2).collect::<Vec<u8>>());
        assert_eq!(Mode::Yae.palette_byte(5, 0b1011_0110), 0b0101_1110);
    }

    #[test]
    fn a_group_decodes_its_palette_pixels_only_in_yae() {
        let mut palette = [[0; 3]; 16];
        palette[3] = [7, 0, 7];
        // An even luminance: in YAE an odd one would be read as a palette pixel.
        let bytes = group_bytes([30, 30, 30, 30], 0, 0);
        let mixed = [bytes[0], Mode::Yae.palette_byte(3, bytes[1]), bytes[2], bytes[3]];
        assert_eq!(decode_group(Mode::Yae, mixed, &palette)[1], [255, 0, 255]);
        assert_eq!(
            decode_group(Mode::Yae, mixed, &palette)[0],
            eight5(decode(30, 0, 0)),
            "the chroma is kept"
        );
        assert_eq!(decode_group(Mode::Yjk, mixed, &palette)[1], eight5(decode(mixed[1] >> 3, 0, 0)));
    }

    #[test]
    fn the_palette_is_three_bits_per_channel() {
        assert_eq!(eight3([7, 0, 3]), [255, 0, 109]);
        assert_eq!(nearest3([250, 2, 110]), [7, 0, 3]);
        assert_eq!(palette_bytes([7, 5, 3]), [0x73, 5]);
    }

    #[test]
    fn grey_and_colour_groups_come_out_close() {
        let table = Table::default();
        let grey = [[128.0; 3]; 4];
        // Y = R / 4 + G / 8 + B / 2 is 7/8 of a grey: a grey has J = K = 1/8 of it, not zero.
        let (bytes, shown) = encode_group(&table, Mode::Yjk, grey);
        assert_eq!(chroma(bytes), (2, 2));
        assert!(shown.iter().all(|pixel| pixel.iter().all(|&c| c.abs_diff(128) <= 5)), "{shown:?}");
        let orange = [[230.0, 120.0, 40.0]; 4];
        let (_, shown) = encode_group(&table, Mode::Yae, orange);
        assert!(distance(lab(shown[0]), lab([230, 120, 40])) < 0.05, "{shown:?}");
        let (_, extreme) = encode_group(&table, Mode::Yjk, [[300.0, -9.0, 0.0]; 4]);
        assert_eq!(extreme[0][1], 0, "the targets are clamped");
    }

    #[test]
    fn an_image_is_encoded_with_its_error_carried_and_decodes_back() {
        let table = Table::new();
        let width = 8;
        let pixels: Vec<[u8; 3]> =
            (0..width * 3).map(|at| if at % width < 4 { [200, 180, 150] } else { [40, 90, 60] }).collect();
        let palette = [[0; 3]; 16];
        for strength in [0.0, 0.5] {
            let bytes = encode(&table, Mode::Yae, &pixels, width, strength);
            assert!(bytes.iter().all(|byte| byte & ATTRIBUTE == 0), "YJK pixels only");
            let shown = decode_image(Mode::Yae, &bytes, &palette);
            for (pixel, wanted) in shown.iter().zip(&pixels) {
                assert!(distance(lab(*pixel), lab(*wanted)) < 0.06, "{pixel:?} for {wanted:?}");
            }
        }
    }
}
