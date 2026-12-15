//! Da chunky a planare: 16 pixel, un byte l'uno, diventano 8 parole, una per piano.
//!
//! Il gioco compone tutto in chunky, un byte per pixel in Fast RAM, e converte solo quando
//! scrive nella Chip RAM: il dipinto intero al cambio di stagione, le celle cambiate del campo,
//! le parti dell'ema, le immagini degli sprite. La conversione è quella "a fusioni" delle demo:
//! i 16 byte si leggono come quattro parole lunghe e si scambiano blocchi di bit, prima dentro
//! ogni parola lunga e poi tra coppie di parole lunghe, finché ogni piano sta in mezza parola
//! lunga. Sono circa cento operazioni sui registri per 16 pixel, invece delle trecento del giro
//! pixel per pixel e piano per piano.
//!
//! I conti, con le coordinate dei bit: all'inizio il pixel `p` (4 bit) e il bit `k` del suo
//! colore (3 bit) stanno nella parola lunga `p3 p2` alla posizione `~p1 ~p0 k2 k1 k0`. Due scambi
//! dentro le parole lunghe portano le posizioni a `k1 k0 k2 ~p1 ~p0`; due fusioni tra parole
//! lunghe, rovesciate, scambiano `p3` con `k0` e `p2` con `k2`. Alla fine il piano `k` sta nella
//! parola lunga `~k0 ~k2`, nella metà alta se `k1` è 1, con il pixel 0 nel bit più alto.

#[cfg(not(target_arch = "m68k"))]
/// Scambia dentro `x` i bit `mask` con quelli `shift` posti più in alto.
#[allow(clippy::inline_always, reason = "sul 68030 la chiamata costa quanto la conversione")]
#[inline(always)]
const fn delta(x: u32, mask: u32, shift: u32) -> u32 {
    let t = (x ^ (x >> shift)) & mask;
    x ^ t ^ (t << shift)
}

#[cfg(not(target_arch = "m68k"))]
/// Scambia i bit `mask` di `low` con quelli `shift` posti più in alto di `high`.
#[allow(clippy::inline_always, reason = "sul 68030 la chiamata costa quanto la conversione")]
#[inline(always)]
const fn merge(high: u32, low: u32, mask: u32, shift: u32) -> (u32, u32) {
    let t = ((high >> shift) ^ low) & mask;
    (high ^ (t << shift), low ^ t)
}

#[cfg(target_arch = "m68k")]
unsafe extern "C" {
    /// La stessa conversione in assembler, in `call.s`.
    fn hirahira_c2p16(pixels: *const u8, planes: *mut u16);
    /// `groups` gruppi di 16 pixel di fila, scritti una parola dopo l'altra nei 6 piani.
    fn hirahira_c2p_row(pixels: *const u8, groups: u32, planes: *const *mut u16);
}

/// I piani dei 16 pixel `pixels`: la parola del piano `k` in `[k]`, il pixel 0 nel bit più alto.
/// Sull'Amiga la fa l'assembler di `call.s`: il backend m68k di LLVM tiene sulla pila le costanti
/// degli scorrimenti, e con la cache dei dati spenta costava cinque volte tanto.
#[must_use]
#[cfg(target_arch = "m68k")]
pub fn convert(pixels: &[u8; 16]) -> [u16; 8] {
    let mut planes = [0; 8];
    // SAFETY: 16 byte da leggere, 8 parole da scrivere.
    unsafe { hirahira_c2p16(pixels.as_ptr(), planes.as_mut_ptr()) };
    planes
}

/// Converte `groups` gruppi di 16 pixel da `pixels` e scrive le parole di fila nei 6 piani, da
/// `planes` in avanti.
///
/// # Safety
///
/// Ogni piano ha posto per `groups` parole da dove punta.
#[cfg(target_arch = "m68k")]
pub unsafe fn row6(pixels: &[u8], planes: &[*mut u16; 6]) {
    let groups = pixels.len() / 16;
    // SAFETY: i pixel bastano, e i piani li promette il chiamante.
    unsafe { hirahira_c2p_row(pixels.as_ptr(), u32::try_from(groups).unwrap_or(0), planes.as_ptr()) };
}

/// I piani dei 16 pixel `pixels`: la parola del piano `k` in `[k]`, il pixel 0 nel bit più alto.
#[must_use]
#[cfg(not(target_arch = "m68k"))]
pub fn convert(pixels: &[u8; 16]) -> [u16; 8] {
    let [a, b, c, d] = longs(pixels);
    let [a, b, c, d] = [a, b, c, d].map(|x| delta(delta(x, 0x0000_CCCC, 14), 0x00AA_00AA, 7));
    // `p3` con `k0`: le parole lunghe a distanza due, rovesciate.
    let (c, a) = merge(c, a, 0x00FF_00FF, 8);
    let (d, b) = merge(d, b, 0x00FF_00FF, 8);
    // `p2` con `k2`: le parole lunghe vicine, rovesciate.
    let (b, a) = merge(b, a, 0x0F0F_0F0F, 4);
    let (d, c) = merge(d, c, 0x0F0F_0F0F, 4);
    #[allow(clippy::cast_possible_truncation, reason = "le due metà di una parola lunga")]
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
/// I 16 byte come quattro parole lunghe big-endian. Se stanno su un multiplo di 4 si leggono a
/// parole lunghe: il 68030 ne fa quattro letture invece di sedici, e il conto si dimezza.
#[allow(clippy::inline_always, reason = "sul 68030 la chiamata costa quanto la conversione")]
#[inline(always)]
fn longs(pixels: &[u8; 16]) -> [u32; 4] {
    let start = pixels.as_ptr();
    if start.align_offset(4) == 0 {
        #[allow(clippy::cast_ptr_alignment, reason = "allineamento controllato qui sopra")]
        let longs = start.cast::<u32>();
        // SAFETY: 16 byte validi, allineati a 4 come appena visto.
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

/// I piani di una riga chunky lunga un multiplo di 16: `words[plane][word]` per i primi
/// `PLANES` piani.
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
