//! The bloom with the palette, the classic Amiga trick: when the wind carries a group away, or the
//! wave sweeps the field, its cells are redrawn only once in a few reserved colours ([`SLOTS`]),
//! and the animation is nothing but a change of those colours. First a flash towards a warm
//! light, then a fade towards the average tone of the veil under the field; at the end the cells
//! are composed once more with the painting. So a bloom costs two compositions per cell instead
//! of one every three ticks, and it works the same at any resolution.
//!
//! **The reserved colours.** They are the 8 colours 24–31 of the screen, which the paintings
//! leave free (`hirahira_assets`): the copper loads them at the top of the screen
//! ([`crate::copper`]). The colours of the group's flowers, all the open frames of the varieties
//! present, are reduced to eight like those of the pair ([`Bank::choose_few`]): the first frame
//! of the bloom is the flower as it was, with a few tones merged, and the flash starts from there.
//!
//! **Time.** The flash and the fade follow the core's ticks from when the colours are ready: the
//! charge for 10/36 of the burst, as on the desktop, and the fade up to 35/36: it reaches the veil
//! when the core removes the flowers, without stopping earlier. Stronger at
//! every link of the chain. Only one group at a time: if the previous one still has cells in the
//! reserved colours, the next one stays still in its own colours until they are freed (`app.rs`).

use crate::copper::{BLOOM_COUNT, BLOOM_FIRST};
use crate::sprites::{Bank, Near};

/// How many reserved colours the bloom has.
pub const COUNT: usize = BLOOM_COUNT;

/// The reserved colours.
pub const SLOTS: [usize; COUNT] = {
    let mut slots = [0; COUNT];
    let mut index = 0;
    while index < COUNT {
        slots[index] = BLOOM_FIRST + index;
        index += 1;
    }
    slots
};

/// A colour in RGB bytes.
pub type Rgb = [u8; 3];

/// The colours of a bloom: which reserved colour each fixed colour of the group's flowers goes
/// to, and which colour each reserved colour starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours {
    /// From fixed colour to reserved colour, for the colour table of [`crate::field::Tile`].
    pairs: [(u8, u8); 64],
    len: usize,
    /// The fixed colour each reserved colour starts from; 0 if it is not used.
    pub start: [u8; COUNT],
}

impl Colours {
    /// The colours for the flowers that use `usage` pixels of each fixed colour, among the fixed
    /// colours `rgb`.
    #[must_use]
    pub fn choose<N: Near + ?Sized>(usage: &[u32; 64], rgb: &N) -> Self {
        let bank = Bank::choose_few(usage, rgb, COUNT);
        let mut colours = Self { pairs: [(0, 0); 64], len: 0, start: [0; COUNT] };
        colours.start.copy_from_slice(&bank.colours[..COUNT]);
        for (fixed, &slot) in (0_u8..).zip(&bank.slot) {
            if let Some(&reserved) = usize::from(slot).checked_sub(1).and_then(|slot| SLOTS.get(slot)) {
                colours.pairs[colours.len] = (fixed, u8::try_from(reserved).unwrap_or(0));
                colours.len += 1;
            }
        }
        colours
    }

    /// From fixed colour to reserved colour.
    #[must_use]
    pub fn pairs(&self) -> &[(u8, u8)] {
        &self.pairs[..self.len]
    }
}

/// The light of the flash, in 1/256, at the first link of the chain and added for each link after.
const FLASH: u32 = 150;
const FLASH_PER_LINK: u32 = 25;
const FLASH_MAX: u32 = 220;

/// The colour of a reserved colour that starts from `start`, after `ticks` ticks out of `total`
/// of the burst, at link `chain` of the chain: towards `light`, then towards `veil`.
#[must_use]
pub fn shade(start: Rgb, light: Rgb, veil: Rgb, (ticks, total): (u16, u16), chain: u8) -> Rgb {
    let total = u32::from(total.max(1));
    let ticks = u32::from(ticks).min(total);
    let charge = (total * 10 / 36).max(1);
    let fade = (total * 35 / 36).max(charge + 1);
    let flash = (FLASH + FLASH_PER_LINK * u32::from(chain.saturating_sub(1))).min(FLASH_MAX);
    if ticks < charge {
        return mix(start, light, flash * smooth(ticks * 256 / charge) / 256);
    }
    let peak = mix(start, light, flash);
    mix(peak, veil, smooth(((ticks - charge) * 256 / (fade - charge)).min(256)))
}

/// The smooth curve 3t² − 2t³, in 1/256.
const fn smooth(t: u32) -> u32 {
    let t = if t > 256 { 256 } else { t };
    t * t * (3 * 256 - 2 * t) / (256 * 256)
}

/// From `from` to `to` by `share` 256ths.
#[must_use]
pub fn mix(from: Rgb, to: Rgb, share: u32) -> Rgb {
    let share = share.min(256);
    core::array::from_fn(|channel| {
        let value = (u32::from(from[channel]) * (256 - share) + u32::from(to[channel]) * share) / 256;
        u8::try_from(value).unwrap_or(u8::MAX)
    })
}

/// The average colour of the pixels counted in `counts`, per colour, among the colours `rgb`.
#[must_use]
pub fn average(counts: &[u32; 256], rgb: &[u8]) -> Rgb {
    let mut sums = [0_u32; 3];
    let mut total = 0_u32;
    for (index, &count) in counts.iter().enumerate().filter(|(_, count)| **count > 0) {
        let Some(colour) = rgb.get(index * 3..index * 3 + 3) else {
            continue;
        };
        for (sum, &value) in sums.iter_mut().zip(colour) {
            *sum += count * u32::from(value);
        }
        total += count;
    }
    sums.map(|sum| u8::try_from(sum / total.max(1)).unwrap_or(u8::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reserved_colours_are_the_eight_the_paintings_leave_free() {
        assert_eq!(SLOTS, [24, 25, 26, 27, 28, 29, 30, 31]);
    }

    #[test]
    fn the_bloom_starts_from_the_blossom_flashes_and_fades_into_the_veil() {
        let (start, light, veil) = ([200, 40, 80], [250, 245, 235], [90, 100, 80]);
        assert_eq!(shade(start, light, veil, (0, 36), 1), start, "the first frame is the flower");
        let peak = shade(start, light, veil, (10, 36), 1);
        assert!(peak[1] > 150 && peak[1] < light[1], "towards the light, not all the way: {peak:?}");
        let middle = shade(start, light, veil, (20, 36), 1);
        assert!(middle[1] < peak[1] && middle[1] > veil[1], "it fades: {middle:?}");
        assert_ne!(shade(start, light, veil, (30, 36), 1), veil, "it fades until the end");
        assert_eq!(shade(start, light, veil, (35, 36), 1), veil);
        assert_eq!(shade(start, light, veil, (99, 36), 1), veil, "and the veil stays");
        let chained = shade(start, light, veil, (10, 36), 4);
        assert!(chained[1] > peak[1], "more light at every link: {chained:?}");
        // The wave too, which lasts 90 ticks.
        assert_eq!(shade(start, light, veil, (88, 90), 1), veil);
        assert_eq!(shade(start, light, veil, (0, 0), 1), start);
    }

    #[test]
    fn the_colours_of_a_group_melt_into_eight_reserved_ones() {
        let rgb: Vec<Rgb> = (0..64).map(|index| [index * 4; 3]).collect();
        let mut usage = [0; 64];
        for (index, count) in usage.iter_mut().enumerate().skip(28).take(11) {
            *count = u32::try_from(index).unwrap();
        }
        usage[0] = 300;
        let colours = Colours::choose(&usage, rgb.as_slice());
        assert_eq!(colours.pairs().len(), 11, "every colour used has a slot");
        assert!(colours.pairs().iter().all(|(fixed, reserved)| {
            (28..39).contains(fixed) && SLOTS.contains(&usize::from(*reserved))
        }));
        assert!(colours.start.iter().all(|start| (28..39).contains(start)));
        let few = Colours::choose(&[0; 64], rgb.as_slice());
        assert_eq!((few.pairs().len(), few.start), (0, [0; COUNT]));
    }

    #[test]
    fn the_veil_tone_is_the_average_of_its_pixels() {
        let mut counts = [0; 256];
        counts[1] = 3;
        counts[2] = 1;
        let rgb = [0, 0, 0, 100, 0, 40, 200, 80, 0];
        assert_eq!(average(&counts, &rgb), [125, 20, 30]);
        counts[200] = 5;
        assert_eq!(average(&counts, &rgb), [125, 20, 30], "outside the colours it does not count");
        assert_eq!(average(&[0; 256], &rgb), [0, 0, 0]);
    }
}
