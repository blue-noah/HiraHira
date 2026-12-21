//! SCREEN 8 with the V9968's extended palette (`EPAL`): one byte a pixel, an index into a
//! palette of 256 colours chosen from 32 768.
//!
//! The sprites of mode 3 take their colours from the same 256 entries, so the painting has only
//! the entries below the sprites' sets ([`super::sprites::FIRST_SET`]). Entry 0 is kept out of
//! the painting: it is the transparent colour of the command engine's `TIMP` copies, with which
//! the blossoms and the letters are drawn in one copy, without a mask. Entries 1 and 2 are the
//! inks, as on SCREEN 11; the rest are chosen with the median cut and k-means in Oklab among the
//! painting's and the blossoms' pixels. The painting is dithered as on SCREEN 11: the error is
//! carried at half Floyd–Steinberg.

use super::super::amiga::colour::{Lab, lab, nearest, rgb_of};
use super::super::amiga::quantize;
use super::scene::CELL;
use super::sheet::{COVERED, Cell, ROUNDS, Stamp, inks, over};
use super::yjk::{Rgb5, eight5, five};

/// The palette: transparent, the inks, and `count` − 3 colours for `colours`.
#[must_use]
pub fn palette(colours: &[Lab], count: usize) -> Vec<Rgb5> {
    let mut palette = vec![[0; 3]];
    palette.extend(inks());
    let room = count.saturating_sub(palette.len());
    if room > 0 {
        let chosen = quantize::palette(colours, room, ROUNDS);
        palette.extend(chosen.iter().map(|&colour| five(rgb_of(colour))));
    }
    palette
}

/// The index of the colour of `palette` nearest to `target`, entry 0 left out.
fn nearest_index(labs: &[Lab], target: Lab) -> u8 {
    u8::try_from(1 + nearest(&labs[1..], target)).unwrap_or(1)
}

/// The image `pixels` (8-bit colours) in indices of `palette`, with the error carried at
/// `strength` (0 none, 1 the whole of Floyd and Steinberg).
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to a byte")]
pub fn encode(pixels: &[[u8; 3]], width: usize, palette: &[Rgb5], strength: f32) -> Vec<u8> {
    let labs: Vec<Lab> = palette.iter().map(|&colour| lab(eight5(colour))).collect();
    let height = pixels.len() / width.max(1);
    let mut wanted: Vec<[f32; 3]> = pixels.iter().map(|pixel| pixel.map(f32::from)).collect();
    let mut bytes = vec![0; pixels.len()];
    for y in 0..height {
        for x in 0..width {
            let target = wanted[y * width + x];
            let index = nearest_index(&labs, lab(target.map(|c| c.clamp(0.0, 255.0).round() as u8)));
            bytes[y * width + x] = index;
            let shown = eight5(palette[usize::from(index)]);
            let error: [f32; 3] = [0, 1, 2].map(|c| (target[c] - f32::from(shown[c])) * strength);
            let mut carry = |dx: isize, dy: usize, share: f32| {
                if let Some(column) = x.checked_add_signed(dx).filter(|column| *column < width)
                    && y + dy < height
                {
                    let next = &mut wanted[(y + dy) * width + column];
                    for c in 0..3 {
                        next[c] += error[c] * share;
                    }
                }
            };
            carry(1, 0, 7.0 / 16.0);
            carry(-1, 1, 3.0 / 16.0);
            carry(0, 1, 5.0 / 16.0);
            carry(1, 1, 1.0 / 16.0);
        }
    }
    bytes
}

/// The image of `bytes` in 8-bit colours.
#[must_use]
pub fn decode_image(bytes: &[u8], palette: &[Rgb5]) -> Vec<[u8; 3]> {
    bytes.iter().map(|&byte| eight5(palette.get(usize::from(byte)).copied().unwrap_or_default())).collect()
}

/// The blossom `cell` as a stamp for a `TIMP` copy: its pixels over `backing` in the nearest
/// colours of `palette`, 0 around. The mask is unused.
#[must_use]
pub fn stamp(cell: &Cell, backing: [u8; 3], palette: &[Rgb5]) -> Stamp {
    let labs: Vec<Lab> = palette.iter().map(|&colour| lab(eight5(colour))).collect();
    let colour = cell
        .iter()
        .map(|&dot| if dot[3] >= COVERED { nearest_index(&labs, lab(over(dot, backing))) } else { 0 })
        .collect();
    Stamp { width: CELL, height: CELL, mask: Vec::new(), colour }
}

/// A text of SCREEN 11 ([`super::sheet::text`]) for SCREEN 8: its palette pixels become the same
/// indices, the inks.
#[must_use]
pub fn text(yae: &Stamp) -> Stamp {
    Stamp {
        width: yae.width,
        height: yae.height,
        mask: Vec::new(),
        colour: yae.colour.iter().map(|&byte| byte >> 4).collect(),
    }
}

/// Draws `stamp` into the screen bytes `screen` at `(x, y)` as a `TIMP` copy does: its zeros
/// leave the screen as it is.
pub fn draw(screen: &mut [u8], x: usize, y: usize, stamp: &Stamp) {
    for row in 0..stamp.height {
        for column in 0..stamp.width {
            let byte = stamp.colour[row * stamp.width + column];
            if byte != 0 {
                screen[(y + row) * super::scene::WIDTH + x + column] = byte;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_palette_keeps_0_out_and_starts_with_the_inks() {
        let colours: Vec<Lab> = [[200, 40, 40], [40, 200, 40], [40, 40, 200]].map(lab).to_vec();
        let chosen = palette(&colours, 6);
        assert_eq!(chosen.len(), 6);
        assert_eq!(&chosen[1..3], &inks());
        assert!(chosen.contains(&five([200, 40, 40])));
        assert_eq!(palette(&colours, 2).len(), 3, "the inks stay");
    }

    #[test]
    fn an_image_is_encoded_with_its_error_carried_and_decodes_back() {
        let palette = vec![[31, 31, 31], [0, 0, 0], [31, 31, 31], [16, 16, 16]];
        let pixels = vec![[128, 128, 128]; 8 * 3];
        let flat = encode(&pixels, 8, &palette, 0.0);
        assert!(flat.iter().all(|&index| index == 3), "the nearest, never 0: {flat:?}");
        let grey = [[70, 70, 70]; 16];
        let dithered = encode(&grey, 4, &palette, 1.0);
        assert!(dithered.contains(&1) && dithered.contains(&3), "{dithered:?}");
        assert!(!dithered.contains(&0));
        assert_eq!(decode_image(&[1, 3, 9], &palette), vec![[0, 0, 0], eight5([16, 16, 16]), [0, 0, 0]]);
    }

    #[test]
    fn a_blossom_is_drawn_without_its_zeros_and_texts_take_the_inks() {
        let mut cell: Cell = vec![[0.0; 4]; CELL * CELL];
        cell[CELL + 1] = [0.0, 0.0, 0.0, 1.0];
        let palette = vec![[0, 0, 0], [31, 31, 31], [0, 0, 1]];
        let stamp = stamp(&cell, [255, 255, 255], &palette);
        assert_eq!(stamp.colour[CELL + 1], 2);
        assert_eq!(stamp.colour.iter().filter(|&&byte| byte != 0).count(), 1);
        let mut screen = vec![7; super::super::scene::WIDTH * CELL];
        draw(&mut screen, 3, 0, &stamp);
        assert_eq!(screen[super::super::scene::WIDTH + 4], 2);
        assert_eq!(screen.iter().filter(|&&byte| byte != 7).count(), 1, "the zeros are left out");
        let yae = Stamp { width: 2, height: 1, mask: vec![0x07, 0xFF], colour: vec![0x18, 0x00] };
        assert_eq!(text(&yae).colour, vec![1, 0]);
    }
}
