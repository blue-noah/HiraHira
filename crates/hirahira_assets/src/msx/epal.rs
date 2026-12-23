//! SCREEN 8 with the V9968's extended palette (`EPAL`, bit 4 of R#20): one byte a pixel, an index
//! into a palette of 256 colours of 5 bits per channel, written to port `0x9A` as three bytes,
//! red, green and blue.
//!
//! The sprites of mode 3 take their colours from the same 256 entries, so the painting has only
//! the entries below the sprites' sets ([`super::sprites::FIRST_SET`]). Entry 0 is kept out of
//! the painting: it is the transparent colour of the command engine's `TIMP` copies, with which
//! the blossoms and the letters are drawn in one copy, without a mask. Entries 1 to 4 are the
//! inks ([`inks`]), dark for the ema and light for the field; the rest are chosen with the median cut and k-means in Oklab among the
//! painting's and the blossoms' pixels. The painting is dithered with the error carried at half
//! Floyd–Steinberg.

use super::super::amiga::colour::{Lab, lab, mix, nearest, rgb_of};
use super::super::amiga::quantize;
use super::scene::{INK, PAPER, WOOD};

/// A colour as the V9968 makes it: red, green and blue from 0 to 31.
pub type Rgb5 = [u8; 3];

/// The palette index of the ink.
pub const INK_INDEX: u8 = 1;
/// The palette index of the ink at half on the wood.
pub const INK_HALF_INDEX: u8 = 2;
/// The palette index of the light ink, for the words on the dark veil of the field.
pub const LIGHT_INDEX: u8 = 3;
/// The palette index of the light ink where it covers a dot in part.
pub const LIGHT_HALF_INDEX: u8 = 4;
/// The first entry of the painting's own colours.
pub const FIRST_COLOUR: usize = LIGHT_HALF_INDEX as usize + 1;
/// A colour of the veiled field, about the same in every season.
const VEILED: [u8; 3] = [110, 106, 98];
/// The k-means rounds of the palettes.
pub const ROUNDS: usize = 10;

/// A five-bit colour in eight bits.
#[must_use]
pub fn eight5(colour: Rgb5) -> [u8; 3] {
    colour.map(|channel| u8::try_from(u16::from(channel) * 255 / 31).unwrap_or(u8::MAX))
}

/// The five-bit colour nearest to the 8-bit `rgb`.
#[must_use]
pub fn five(rgb: [u8; 3]) -> Rgb5 {
    rgb.map(|channel| u8::try_from((u16::from(channel) * 31 + 127) / 255).unwrap_or(31))
}

/// The inks: the ink and the ink at half on the ema's wood, then the paper's colour and the same thinner
/// on the veiled field.
#[must_use]
pub fn inks() -> [Rgb5; FIRST_COLOUR - 1] {
    [
        five(INK),
        five(rgb_of(mix(lab(INK), lab(WOOD), 0.5))),
        five(PAPER),
        five(rgb_of(mix(lab(PAPER), lab(VEILED), 0.3))),
    ]
}

/// The border, dark wood. For the data book (section 7.5) R#7 is an entry of the extended palette: this
/// one, the painting's colour nearest to dark wood ([`palette`]). For the emulator it is one of
/// SCREEN 8's 256 fixed colours, 3-3-2 bits of green, red and blue: dark wood again.
pub const BORDER: u8 = 0x28;
/// The same colour in 8 bits.
pub const BORDER_RGB: [u8; 3] = [73, 36, 0];

/// The palette: transparent, the inks, and `count` − 5 colours for `colours`, with [`BORDER`] in its
/// place.
#[must_use]
pub fn palette(colours: &[Lab], count: usize) -> Vec<Rgb5> {
    let mut palette = vec![[0; 3]];
    palette.extend(inks());
    let room = count.saturating_sub(palette.len());
    if room > 0 {
        let chosen = quantize::palette(colours, room, ROUNDS);
        palette.extend(chosen.iter().map(|&colour| five(rgb_of(colour))));
        if palette.len() > usize::from(BORDER) {
            let wood = FIRST_COLOUR + nearest(&labs(&palette[FIRST_COLOUR..]), lab(BORDER_RGB));
            palette.swap(wood, usize::from(BORDER));
        }
    }
    palette
}

/// The Oklab colours of `palette`, to choose from.
#[must_use]
pub fn labs(palette: &[Rgb5]) -> Vec<Lab> {
    palette.iter().map(|&colour| lab(eight5(colour))).collect()
}

/// The index of the colour of `labs` nearest to `target`, entry 0 left out.
#[must_use]
pub fn nearest_index(labs: &[Lab], target: Lab) -> u8 {
    u8::try_from(1 + nearest(&labs[1..], target)).unwrap_or(1)
}

/// The image `pixels` (8-bit colours) in indices of `palette`, with the error carried at
/// `strength` (0 none, 1 the whole of Floyd and Steinberg).
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to a byte")]
pub fn encode(pixels: &[[u8; 3]], width: usize, palette: &[Rgb5], strength: f32) -> Vec<u8> {
    let labs = labs(palette);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_border_s_entry_is_the_darkest_wood_of_the_painting() {
        let mut colours: Vec<Lab> = (0..60).map(|grey| lab([90 + 2 * grey; 3])).collect();
        colours.extend([lab([80, 40, 8]); 4]);
        let chosen = palette(&colours, 64);
        assert_eq!(chosen[usize::from(BORDER)], five([80, 40, 8]));
        assert_eq!(chosen[1..FIRST_COLOUR], inks());
    }

    #[test]
    fn a_colour_has_five_bits_per_channel() {
        assert_eq!(eight5([31, 0, 15]), [255, 0, 123]);
        assert_eq!(five([255, 4, 123]), [31, 0, 15]);
        assert_eq!(five([0, 5, 128]), [0, 1, 16], "to the nearest");
    }

    #[test]
    fn the_palette_keeps_0_out_and_starts_with_the_inks() {
        let colours: Vec<Lab> = [[200, 40, 40], [40, 200, 40], [40, 40, 200]].map(lab).to_vec();
        let chosen = palette(&colours, 8);
        assert_eq!(chosen.len(), 8);
        assert_eq!(chosen[usize::from(INK_INDEX)], inks()[0]);
        assert_eq!(chosen[usize::from(INK_HALF_INDEX)], inks()[1]);
        assert_eq!(chosen[usize::from(LIGHT_INDEX)], five(PAPER));
        assert!(chosen.contains(&five([200, 40, 40])));
        assert_eq!(palette(&colours, 2).len(), FIRST_COLOUR, "the inks stay");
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
}
