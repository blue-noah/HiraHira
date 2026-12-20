//! From chunky to planar: 16 pixels, one byte each, become 8 words, one per plane.
//!
//! The game composes everything in chunky, one byte per pixel in Fast RAM, and converts only when
//! it writes to Chip RAM: the whole painting at the season change, the changed cells of the
//! field, the parts of the ema, the sprite images. The conversion is the demos' "merge" one: the
//! 16 bytes are read as four long words and blocks of bits are swapped, first inside each long
//! word and then between pairs of long words, until each plane sits in half a long word. That is
//! about a hundred register operations per 16 pixels, instead of the three hundred of the loop
//! pixel by pixel and plane by plane.
//!
//! The arithmetic, in bit coordinates: at the start pixel `p` (4 bits) and bit `k` of its colour
//! (3 bits) sit in long word `p3 p2` at position `~p1 ~p0 k2 k1 k0`. Two swaps inside the long
//! words bring the positions to `k1 k0 k2 ~p1 ~p0`; two merges between long words, reversed, swap
//! `p3` with `k0` and `p2` with `k2`. At the end plane `k` sits in long word `~k0 ~k2`, in the
//! high half if `k1` is 1, with pixel 0 in the highest bit.
//!
//! The rows of the screen have 6 planes, and for them `call.s` has a shorter network
//! (`convert6`, mirrored by `six` in the tests): `p2` with `k2` first, between neighbouring long
//! words, so that planes 4 to 7 fall into two of them; planes 6 and 7 are dropped, and planes 4
//! and 5 of both fit in one long word, which three swaps finish. Planes 0 to 3 take a swap inside
//! each long word and two merges. 65 register operations instead of 84, and about 13 % less time
//! per row on the stock A1200.

#[cfg(not(target_arch = "m68k"))]
/// Swaps inside `x` the bits `mask` with those `shift` places higher.
#[allow(clippy::inline_always, reason = "on the 68030 the call costs as much as the conversion")]
#[inline(always)]
const fn delta(x: u32, mask: u32, shift: u32) -> u32 {
    let t = (x ^ (x >> shift)) & mask;
    x ^ t ^ (t << shift)
}

#[cfg(not(target_arch = "m68k"))]
/// Swaps the bits `mask` of `low` with those `shift` places higher in `high`.
#[allow(clippy::inline_always, reason = "on the 68030 the call costs as much as the conversion")]
#[inline(always)]
const fn merge(high: u32, low: u32, mask: u32, shift: u32) -> (u32, u32) {
    let t = ((high >> shift) ^ low) & mask;
    (high ^ (t << shift), low ^ t)
}

#[cfg(target_arch = "m68k")]
unsafe extern "C" {
    /// The same conversion in assembler, in `call.s`.
    fn hirahira_c2p16(pixels: *const u8, planes: *mut u16);
    /// `groups` groups of 16 pixels in a row, written one word after another into the 6 planes.
    fn hirahira_c2p_row(pixels: *const u8, groups: u32, planes: *const *mut u16);
}

/// The planes of the 16 pixels `pixels`: the word of plane `k` in `[k]`, pixel 0 in the highest bit.
/// On the Amiga the assembler of `call.s` does it: LLVM's m68k backend keeps the shift constants
/// on the stack, and with the data cache off it cost five times as much.
#[must_use]
#[cfg(target_arch = "m68k")]
pub fn convert(pixels: &[u8; 16]) -> [u16; 8] {
    let mut planes = [0; 8];
    // SAFETY: 16 bytes to read, 8 words to write.
    unsafe { hirahira_c2p16(pixels.as_ptr(), planes.as_mut_ptr()) };
    planes
}

/// Converts `groups` groups of 16 pixels from `pixels` and writes the words in a row into the 6
/// planes, from `planes` onwards.
///
/// # Safety
///
/// Each plane has room for `groups` words from where it points.
#[cfg(target_arch = "m68k")]
pub unsafe fn row6(pixels: &[u8], planes: &[*mut u16; 6]) {
    let groups = pixels.len() / 16;
    // SAFETY: there are enough pixels, and the caller promises the planes.
    unsafe { hirahira_c2p_row(pixels.as_ptr(), u32::try_from(groups).unwrap_or(0), planes.as_ptr()) };
}

/// The planes of the 16 pixels `pixels`: the word of plane `k` in `[k]`, pixel 0 in the highest bit.
#[must_use]
#[cfg(not(target_arch = "m68k"))]
pub fn convert(pixels: &[u8; 16]) -> [u16; 8] {
    let [a, b, c, d] = longs(pixels);
    let [a, b, c, d] = [a, b, c, d].map(|x| delta(delta(x, 0x0000_CCCC, 14), 0x00AA_00AA, 7));
    // `p3` with `k0`: the long words two apart, reversed.
    let (c, a) = merge(c, a, 0x00FF_00FF, 8);
    let (d, b) = merge(d, b, 0x00FF_00FF, 8);
    // `p2` with `k2`: the neighbouring long words, reversed.
    let (b, a) = merge(b, a, 0x0F0F_0F0F, 4);
    let (d, c) = merge(d, c, 0x0F0F_0F0F, 4);
    #[allow(clippy::cast_possible_truncation, reason = "the two halves of a long word")]
    let half = |x: u32, high: bool| if high { (x >> 16) as u16 } else { x as u16 };
    [
        half(d, false),
        half(b, false),
        half(d, true),
        half(b, true),
        half(c, false),
        half(a, false),
        half(c, true),
        half(a, true),
    ]
}

#[cfg(not(target_arch = "m68k"))]
/// The 16 bytes as four big-endian long words. If they sit on a multiple of 4 they are read as
/// long words: the 68030 makes four reads instead of sixteen, and the cost halves.
#[allow(clippy::inline_always, reason = "on the 68030 the call costs as much as the conversion")]
#[inline(always)]
fn longs(pixels: &[u8; 16]) -> [u32; 4] {
    let start = pixels.as_ptr();
    if start.align_offset(4) == 0 {
        #[allow(clippy::cast_ptr_alignment, reason = "alignment checked just above")]
        let longs = start.cast::<u32>();
        // SAFETY: 16 valid bytes, aligned to 4 as just checked.
        return core::array::from_fn(|at| u32::from_be(unsafe { longs.add(at).read() }));
    }
    let (chunks, _) = pixels.as_chunks::<4>();
    [
        u32::from_be_bytes(chunks[0]),
        u32::from_be_bytes(chunks[1]),
        u32::from_be_bytes(chunks[2]),
        u32::from_be_bytes(chunks[3]),
    ]
}

/// The planes of a chunky row whose length is a multiple of 16: `words[plane][word]` for the
/// first `PLANES` planes.
pub fn row<const PLANES: usize>(pixels: &[u8], words: &mut [&mut [u16]; PLANES]) {
    let (groups, _) = pixels.as_chunks::<16>();
    for (at, group) in groups.iter().enumerate() {
        let planes = convert(group);
        for (plane, target) in words.iter_mut().enumerate() {
            if let Some(word) = target.get_mut(at) {
                *word = planes[plane];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn naive(pixels: &[u8; 16]) -> [u16; 8] {
        core::array::from_fn(|plane| {
            pixels.iter().fold(0_u16, |word, &pixel| word << 1 | u16::from(pixel >> plane & 1))
        })
    }

    #[test]
    fn sixteen_pixels_become_one_word_per_plane_as_bit_by_bit() {
        let mut seed = 0x1234_5678_u32;
        for _ in 0..2000 {
            let pixels: [u8; 16] = core::array::from_fn(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed.to_le_bytes()[1]
            });
            assert_eq!(convert(&pixels), naive(&pixels), "{pixels:?}");
        }
        let ramp: [u8; 16] = core::array::from_fn(|index| u8::try_from(index * 17).unwrap());
        assert_eq!(convert(&ramp), naive(&ramp));
    }

    #[test]
    fn aligned_and_unaligned_pixels_give_the_same_planes() {
        #[repr(C, align(4))]
        struct Aligned([u8; 20]);
        let mut buffer = Aligned([0; 20]);
        for (index, byte) in buffer.0.iter_mut().enumerate() {
            *byte = u8::try_from(index * 37 % 64).unwrap();
        }
        for offset in 0..4 {
            let pixels: &[u8; 16] = buffer.0[offset..offset + 16].try_into().unwrap();
            assert_eq!(convert(pixels), naive(pixels), "offset {offset}");
        }
    }

    /// The 6-plane network of `convert6` in `call.s`, step by step and with its registers' names:
    /// planes 0 to 5 of the 16 pixels, bits 6 and 7 dropped.
    fn six(pixels: &[u8; 16]) -> [u16; 6] {
        let [mut d0, mut d1, mut d2, mut d3] = longs(pixels);
        (d1, d0) = merge(d1, d0, 0x0F0F_0F0F, 4);
        (d3, d2) = merge(d3, d2, 0x0F0F_0F0F, 4);
        d2 = d2 & 0x3333_3333 | (d0 & 0x3333_3333) << 2;
        d2 = delta(delta(delta(d2, 0x0000_CCCC, 14), 0x00AA_00AA, 7), 0x0000_FF00, 8);
        (d1, d3) = (delta(d1, 0x0000_CCCC, 14), delta(d3, 0x0000_CCCC, 14));
        (d3, d1) = merge(d3, d1, 0x00FF_00FF, 8);
        (d3, d1) = merge(d3, d1, 0x5555_5555, 1);
        #[allow(clippy::cast_possible_truncation, reason = "the two halves of a long word")]
        let half = |x: u32, high: bool| if high { (x >> 16) as u16 } else { x as u16 };
        [half(d3, false), half(d1, false), half(d3, true), half(d1, true), half(d2, false), half(d2, true)]
    }

    #[test]
    fn six_planes_take_a_shorter_network() {
        let mut seed = 0x0BAD_CAFE_u32;
        for _ in 0..5000 {
            let pixels: [u8; 16] = core::array::from_fn(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed.to_le_bytes()[2]
            });
            assert_eq!(six(&pixels), naive(&pixels)[..6], "{pixels:?}");
        }
    }

    #[test]
    fn a_row_fills_the_words_of_each_plane() {
        let pixels: Vec<u8> = (0..48).map(|x| u8::try_from(x % 64).unwrap()).collect();
        let mut planes = [[0_u16; 3]; 6];
        let [p0, p1, p2, p3, p4, p5] = &mut planes;
        row::<6>(&pixels, &mut [p0, p1, p2, p3, p4, p5]);
        for group in 0..3 {
            let expected = naive(pixels[16 * group..16 * group + 16].try_into().unwrap());
            for plane in 0..6 {
                assert_eq!(planes[plane][group], expected[plane]);
            }
        }
    }
}
