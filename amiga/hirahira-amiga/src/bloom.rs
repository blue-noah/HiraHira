//! The bloom with the palette, the classic Amiga trick: when the wind carries a group away, or the
//! wave sweeps the field, its cells are redrawn only once in a few reserved colours ([`SLOTS`]),
//! and the animation is nothing but a change of those colours. First a flash towards a warm
//! light, then a fade towards the average tone of the veil under the field; at the end the cells
//! are composed once more with the painting. So a bloom costs two compositions per cell instead
//! of one every three ticks, and it works the same at any resolution.
//!
//! **The reserved colours.** They are 6 of the 8 colours 24–31 of the screen, which the paintings
//! leave free (`hirahira_assets`), the last two being the greens of the stems ([`crate::stems`]): the copper loads them at the top of the screen
//! ([`crate::copper`]). The colours of the group's flowers, all the open frames of the varieties
//! present, are reduced to six like those of the pair ([`Bank::choose_few`]): the first frame
//! of the bloom is the flower as it was, with a few tones merged, and the flash starts from there.
//!
//! **Time.** The flash and the fade follow the core's ticks from when the colours are ready, with
//! the cascade of the gust (ADR 0032, [`crate::game::cascade`]): the flash rises in the charge,
//! stays while the blossoms burst one after the other, each giving the painting back its cell as
//! it lets go of its petals, and the colours fade towards the veil only after the last one,
//! reaching it at 35/36 of the gust, when the core removes the flowers. Stronger at every link of
//! the chain. Only one group at a time: if the previous one still has cells in the
//! reserved colours, the next one stays still in its own colours until they are freed (`app/blooming.rs`).
//!
//! **The light of the rare blossom** (ADR 0042). While one is in the field the last reserved colour is
//! its gold, which breathes ([`RARE_SLOT`], [`breath`]), and a bloom has the other five.

use hirahira_garden::Rgb;

use crate::copper::{BLOOM_COUNT, BLOOM_FIRST};
use crate::sprites::{Bank, Near};

/// How many reserved colours the bloom has.
pub const COUNT: usize = BLOOM_COUNT - crate::stems::GREENS.len();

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

/// The reserved colour of the rare blossom's gold.
pub const RARE_SLOT: usize = SLOTS[COUNT - 1];
/// The fixed colour of the rare blossom that breathes: the lightest gold, in its heart and in two of
/// its petals, in every season.
pub const RARE_GOLD: u8 = 3;
/// What it breathes towards, and how far, in 256ths: the desktop's from 0.05 to 0.3 of white.
const RARE_LIGHT: Rgb = [255, 252, 232];
const RARE_REACH: u32 = 160;

/// How far the rare blossom's light has come at tick `ticks`, from 0 to 16: a breath in a little more
/// than two seconds, as on the desktop.
#[must_use]
#[allow(clippy::cast_possible_truncation, reason = "the step in the period of 256")]
pub const fn breath(ticks: u32) -> u8 {
    crate::living::MIDDLE.wrapping_add_signed(crate::living::WAVE[(ticks * 2) as u8 as usize])
}

/// The rare blossom's gold `gold` with the light at `breath`, from 0 to 16.
#[must_use]
pub fn gilded(gold: Rgb, breath: u8) -> Rgb {
    mix(gold, RARE_LIGHT, u32::from(breath) * RARE_REACH / 16)
}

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
    /// colours `rgb`, in the first `count` of the reserved ones.
    #[must_use]
    pub fn choose<N: Near + ?Sized>(usage: &[u32; 64], rgb: &N, count: usize) -> Self {
        let bank = Bank::choose_few(usage, rgb, count.min(COUNT));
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

/// The time of a bloom, in the core's ticks from when its colours are ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glow {
    /// The ticks passed.
    pub ticks: u16,
    /// When the flash is at its peak: the charge of the cascade.
    pub charge: u16,
    /// Until when it stays there: the last blossom's burst.
    pub hold: u16,
    /// How long the gust lasts.
    pub total: u16,
}

/// The colour of a reserved colour that starts from `start`, at time `glow` of the bloom, at link
/// `chain` of the chain: towards `light` in the charge, held there while the blossoms burst, then
/// towards `veil`.
#[must_use]
pub fn shade(start: Rgb, light: Rgb, veil: Rgb, glow: Glow, chain: u8) -> Rgb {
    let total = u32::from(glow.total.max(1));
    let ticks = u32::from(glow.ticks).min(total);
    let charge = u32::from(glow.charge).clamp(1, total);
    let hold = u32::from(glow.hold).clamp(charge, total);
    let fade = (total * 35 / 36).max(hold + 1);
    let flash = (FLASH + FLASH_PER_LINK * u32::from(chain.saturating_sub(1))).min(FLASH_MAX);
    if ticks < charge {
        return mix(start, light, flash * smooth(ticks * 256 / charge) / 256);
    }
    let peak = mix(start, light, flash);
    if ticks <= hold {
        return peak;
    }
    mix(peak, veil, smooth(((ticks - hold) * 256 / (fade - hold)).min(256)))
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
        assert_eq!(SLOTS, [24, 25, 26, 27, 28, 29]);
    }

    #[test]
    fn the_bloom_starts_from_the_blossom_flashes_holds_while_they_burst_and_fades_into_the_veil() {
        let (start, light, veil) = ([200, 40, 80], [250, 245, 235], [90, 100, 80]);
        // A clear of 36 ticks: charge 6, the last burst at 18.
        let at =
            |ticks, chain| shade(start, light, veil, Glow { ticks, charge: 6, hold: 18, total: 36 }, chain);
        assert_eq!(at(0, 1), start, "the first frame is the flower");
        let rising = at(3, 1);
        let peak = at(6, 1);
        assert!(rising[1] > start[1] && rising[1] < peak[1], "it rises: {rising:?}");
        assert!(peak[1] > 150 && peak[1] < light[1], "towards the light, not all the way: {peak:?}");
        assert_eq!(at(12, 1), peak, "held while the blossoms burst");
        assert_eq!(at(18, 1), peak);
        let middle = at(26, 1);
        assert!(middle[1] < peak[1] && middle[1] > veil[1], "then it fades: {middle:?}");
        assert_ne!(at(33, 1), veil, "it fades until the end");
        assert_eq!(at(35, 1), veil);
        assert_eq!(at(99, 1), veil, "and the veil stays");
        assert!(at(6, 4)[1] > peak[1], "more light at every link");
        // The wave, which lasts 90 ticks and bursts its last blossom at 72.
        let wave = |ticks| shade(start, light, veil, Glow { ticks, charge: 6, hold: 72, total: 90 }, 1);
        assert_eq!(wave(72), peak);
        assert_eq!(wave(88), veil);
        // Colours ready late, or a gust of nothing.
        let late = Glow { ticks: 0, charge: 0, hold: 0, total: 0 };
        assert_eq!(shade(start, light, veil, late, 1), start);
        assert_eq!(shade(start, light, veil, Glow { ticks: 1, ..late }, 1), mix(start, light, FLASH));
    }

    #[test]
    fn the_colours_of_a_group_melt_into_eight_reserved_ones() {
        let rgb: Vec<Rgb> = (0..64).map(|index| [index * 4; 3]).collect();
        let mut usage = [0; 64];
        for (index, count) in usage.iter_mut().enumerate().skip(28).take(11) {
            *count = u32::try_from(index).unwrap();
        }
        usage[0] = 300;
        let colours = Colours::choose(&usage, rgb.as_slice(), COUNT);
        assert_eq!(colours.pairs().len(), 11, "every colour used has a slot");
        assert!(colours.pairs().iter().all(|(fixed, reserved)| {
            (28..39).contains(fixed) && SLOTS.contains(&usize::from(*reserved))
        }));
        assert!(colours.start.iter().all(|start| (28..39).contains(start)));
        let five = Colours::choose(&usage, rgb.as_slice(), COUNT - 1);
        assert_eq!((five.pairs().len(), five.start[COUNT - 1]), (11, 0), "the last one is free");
        assert!(five.pairs().iter().all(|&(_, reserved)| usize::from(reserved) != RARE_SLOT));
        let few = Colours::choose(&[0; 64], rgb.as_slice(), COUNT);
        assert_eq!((few.pairs().len(), few.start), (0, [0; COUNT]));
    }

    #[test]
    fn the_rare_blossoms_gold_breathes_without_a_jump() {
        let gold = [248, 204, 67];
        let light = |ticks| gilded(gold, breath(ticks));
        assert_eq!((gilded(gold, 0), gilded(gold, 16)), (gold, mix(gold, RARE_LIGHT, RARE_REACH)));
        for ticks in 0..256 {
            assert_eq!(light(ticks), light(ticks + 128), "two seconds");
            assert!(light(ticks)[2].abs_diff(light(ticks + 1)[2]) < 16, "{ticks}");
        }
    }

    #[test]
    fn the_colour_that_breathes_is_the_rare_blossoms_light_gold_in_every_season() {
        let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/build/amiga");
        for season in ["spring", "summer", "autumn", "winter"] {
            let load = |file: String| std::fs::read(file).unwrap();
            let painting = load(format!("{assets}/garden-{season}.hhp"));
            let painting = crate::formats::Painting::parse(&painting).unwrap();
            let sheet = load(format!("{assets}/blossoms-{season}.hhs"));
            let sheet = crate::formats::Sheet::parse(&sheet).unwrap();
            let mut chunky = vec![0; 40 * usize::from(sheet.columns) * 40 * usize::from(sheet.rows)];
            crate::unpack::unpack(sheet.packed, &mut chunky).unwrap();
            let row = 40 * usize::from(sheet.columns);
            let open = (0..40).flat_map(|y| chunky[y * row + 7 * 40..y * row + 8 * 40].iter());
            let gold: usize = open.map(|&pixel| usize::from(pixel == RARE_GOLD)).sum();
            assert!((60..200).contains(&gold), "{season}: {gold}");
            let [red, green, blue] = painting.fixed(usize::from(RARE_GOLD));
            assert!(red > 240 && green > 215 && blue < 140, "{season}: {red} {green} {blue}");
        }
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
