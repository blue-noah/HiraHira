//! The colours of the Amiga screen and those of the mount.
//!
//! **The screen** is hires interlaced with 6 planes, 64 colours, and the copper reloads 32 of them
//! down the screen ([`copper`](super::copper)):
//!
//! | indices | colours |
//! |---------|---------|
//! | 0–2     | the full ink, the ink at 2/3 on the paper, the washi paper: digits, letters and mount |
//! | 3–20    | the 18 flower colours of the season ([`season_flowers`]) |
//! | 21–23   | the ice of the frost, the same in all seasons ([`ICE`]) |
//! | 24–31   | of the bloom: the game writes them, in the file they are black |
//! | 32–47   | group A of the painting |
//! | 48–63   | group B of the painting |
//!
//! The sprites use banks 224–239 and 240–255, outside the 64 of the planes: the game loads them.
//!
//! **The mount**, kakejiku and ema ([`mount`](super::mount)), is drawn with the colours of
//! [`interface`]: wood, lacquer, silk and cord of the season, paper and ink. They are the colours
//! it *wants*: the ink and the paper stay 0–2, the rest is quantized together with the painting in
//! the copper colours of its row. The indices of the mount:
//!
//! | indices | colours |
//! |---------|---------|
//! | 0       | the warm black of the border |
//! | 1–4     | the ink: dark, full, 2/3 and 1/3 on the paper |
//! | 5–7     | the washi paper: paper, fibre in shadow, light fibre |
//! | 8–13    | the wood: dark (rims and grain), roof, niche, wood, light wood, gold |
//! | 14–15   | the lacquer of the rods: light and medium; the dark one is the full ink |
//! | 16–19   | the pointer, which the mount does not use |
//! | 20–23   | the season: light silk, silk, silk in shadow, cord |

use hirahira_garden::{Dress, JAPANESE_GARDEN};

use super::colour::{Lab, Rgb, lab, mix, rgb_of};
use super::quantize::{Group, median_cut, refine_groups};

/// The colours of the screen.
pub const SCREEN: usize = 64;
/// The full ink on the screen.
pub const SCREEN_INK: u8 = 0;
/// The ink at 2/3 on the paper, on the screen.
pub const SCREEN_INK_LIGHT: u8 = 1;
/// The paper on the screen.
pub const SCREEN_PAPER: u8 = 2;
/// The first flower colour on the screen.
pub const FLOWERS_START: u8 = 3;
/// The flower colours, ice included.
pub const FLOWERS: usize = 21;
/// The ice of the frost, the last three flower colours, the same in all seasons because the frost
/// falls in every season: white, pale blue and the dark grey-blue shadow. The flowers use them
/// too.
pub const ICE: [Rgb; 3] = [[236, 244, 250], [176, 204, 228], [88, 112, 140]];
/// The first ice colour on the screen.
pub const ICE_START: u8 = 21;
/// The fixed colours of the file: ink, paper and flowers, 0–23.
pub const STATIC: usize = 24;
/// The first colour of the bloom.
pub const BLOOM_START: u8 = 24;
/// The first colour of the painting: group A, then B.
pub const PAINTING_START: u8 = 32;
/// The tones per place the flower colours start from.
pub const PER_SLOT: usize = 3;
/// The k-means rounds.
pub const ROUNDS: usize = 12;
/// The text inks on the screen, for the mount's dark, full, 2/3 and 1/3 ink: the nearest colour
/// among 0–2.
pub const TEXT_INKS: [u8; 4] = [SCREEN_INK, SCREEN_INK, SCREEN_INK_LIGHT, SCREEN_PAPER];

/// The warm black of the screen border.
pub const BLACK: u8 = 0;
/// The dark ink of the mount.
pub const INK_DARK: u8 = 1;
/// The full, 2/3 and 1/3 ink on the paper, of the mount.
pub const INK: [u8; 3] = [2, 3, 4];
/// The washi paper.
pub const PAPER: u8 = 5;
/// The fibres of the paper in shadow.
pub const PAPER_SHADE: u8 = 6;
/// The light fibres of the paper.
pub const PAPER_LIGHT: u8 = 7;
/// The dark wood: rims, grain, shadow at the top of the niches.
pub const WOOD_DARK: u8 = 8;
/// The roof of the ema and the shaded part of the knobs.
pub const ROOF: u8 = 9;
/// The floor of the niches, carved in the wood.
pub const NICHE: u8 = 10;
/// The wood of the ema.
pub const WOOD: u8 = 11;
/// The light wood: grain and light on the bottom rim of the niches.
pub const WOOD_LIGHT: u8 = 12;
/// The matt gold: the hairline around the field and the light of the knobs.
pub const GOLD: u8 = 13;
/// The lacquer of the rods, light and medium.
pub const LACQUER: [u8; 2] = [14, 15];
/// The silk of the season: light, full, in shadow.
pub const SILK: [u8; 3] = [20, 21, 22];
/// The cord of the season.
pub const CORD: u8 = 23;

const BLACK_RGB: Rgb = [24, 19, 16];
const INK_DARK_RGB: Rgb = [18, 13, 10];
const INK_FULL: Rgb = [38, 28, 23];
const PAPER_RGB: Rgb = [242, 235, 217];
const PAPER_FIBRES: [Rgb; 2] = [[221, 209, 186], [251, 248, 238]];
/// The wood as on the desktop (`mount.rs` of the renderer): dark, roof, niche (the wood in shadow
/// veiled over the wood), wood, light wood, gold.
const WOODS: [Rgb; 6] =
    [[84, 61, 46], [115, 82, 64], [146, 123, 102], [179, 158, 133], [206, 188, 163], [209, 181, 115]];
/// The lacquer of the rod and the roller, at the top and in the middle.
const LACQUERS: [Rgb; 2] = [[120, 92, 79], [77, 56, 46]];
/// The shadow of the silk: an almost black brown, like the desktop's drop shadow.
const SHADOW: Rgb = [20, 15, 13];

/// The 24 colours of the mount, with those of the season of `dress`.
#[must_use]
pub fn interface(dress: &Dress) -> Vec<Rgb> {
    let ink = |share: f32| rgb_of(mix(lab(PAPER_RGB), lab(INK_FULL), share));
    let mut colours = vec![BLACK_RGB, INK_DARK_RGB, INK_FULL, ink(2.0 / 3.0), ink(1.0 / 3.0), PAPER_RGB];
    colours.extend(PAPER_FIBRES);
    colours.extend(WOODS);
    colours.extend(LACQUERS);
    // The pointer, which the mount does not use.
    colours.extend([BLACK_RGB, INK_FULL, dress.cord, PAPER_RGB]);
    colours.extend(season(dress));
    colours
}

/// The four colours of the season: the silk lightened towards the light of the sky, the silk, the
/// silk in shadow and the cord.
#[must_use]
pub fn season(dress: &Dress) -> [Rgb; 4] {
    let silk = lab(dress.silk);
    [rgb_of(mix(silk, lab(dress.glow), 0.45)), dress.silk, rgb_of(mix(silk, lab(SHADOW), 0.2)), dress.cord]
}

/// The screen colour for the mount colour `index`: 0–2 for full ink, ink at 2/3 and paper,
/// `None` for the others, which are quantized with the painting.
#[must_use]
pub const fn on_screen(index: u8) -> Option<u8> {
    match index {
        INK_DARK | 2 => Some(SCREEN_INK),
        3 => Some(SCREEN_INK_LIGHT),
        PAPER => Some(SCREEN_PAPER),
        _ => None,
    }
}

/// The screen colours 0–2: the full ink, the ink at 2/3 and the paper, the same in all
/// seasons.
#[must_use]
pub fn screen_inks() -> [Rgb; 3] {
    let interface = interface(&first_dress());
    [INK[0], INK[1], PAPER].map(|index| interface[usize::from(index)])
}

/// How much more the hue counts than the lightness in the colours the flowers of a season share: a
/// yellow in shadow takes a darker yellow, not the grey of an outline as dark as it is.
const HUE: f32 = 2.0;

/// `colour` where the hue counts [`HUE`] times.
#[must_use]
pub fn by_hue([lightness, a, b]: Lab) -> Lab {
    [lightness, a * HUE, b * HUE]
}

/// The colour that [`by_hue`] was given.
fn plain([lightness, a, b]: Lab) -> Lab {
    [lightness, a / HUE, b / HUE]
}

/// The 21 flower colours of a season, in Oklab and already at 24 bits: [`PER_SLOT`] tones per
/// place with the median cut on the pixels of that place (`slots`), refined with a k-means on all
/// the pixels, by hue ([`by_hue`]), in which ink, paper and ice ([`ICE`]) stay fixed; then the ice, last.
#[must_use]
pub fn season_flowers(slots: &[Vec<Lab>]) -> Vec<Lab> {
    let slots: Vec<Vec<Lab>> = slots.iter().map(|slot| slot.iter().copied().map(by_hue).collect()).collect();
    let fixed: Vec<Lab> = screen_inks().into_iter().chain(ICE).map(|ink| by_hue(lab(ink))).collect();
    let samples: Vec<Lab> = slots.iter().flatten().copied().collect();
    let mut centres = fixed.clone();
    for slot in &slots {
        centres.extend(median_cut(slot, PER_SLOT));
    }
    let allowed = vec![true; centres.len()];
    let free: Vec<bool> = (0..centres.len()).map(|at| at >= fixed.len()).collect();
    let group = Group { colours: &samples, weight: 1.0, allowed: &allowed };
    let refined = refine_groups(&[group], centres, &free, ROUNDS);
    let mut flowers: Vec<Lab> =
        refined[fixed.len()..].iter().map(|colour| lab(rgb_of(plain(*colour)))).collect();
    let last = flowers.last().copied().unwrap_or(lab(screen_inks()[2]));
    flowers.resize(FLOWERS - ICE.len(), last);
    flowers.extend(ICE.map(lab));
    flowers
}

/// The dress of the garden's first season: for the sheets, which do not depend on the season.
#[must_use]
pub fn first_dress() -> Dress {
    JAPANESE_GARDEN.seasons[0].dress
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amiga::colour::{distance, nearest};

    fn dress() -> Dress {
        JAPANESE_GARDEN.seasons[2].dress
    }

    #[test]
    fn the_interface_has_the_mount_colours_and_the_season() {
        let interface = interface(&dress());
        assert_eq!(interface.len(), 24);
        assert_eq!(interface[usize::from(PAPER)], PAPER_RGB);
        assert_eq!(interface[usize::from(INK[0])], INK_FULL);
        assert_eq!(interface[usize::from(INK_DARK)], INK_DARK_RGB);
        assert_eq!(interface[usize::from(WOOD)], WOODS[3]);
        assert_eq!(interface[usize::from(GOLD)], WOODS[5]);
        assert_eq!(interface[usize::from(LACQUER[1])], LACQUERS[1]);
        assert_eq!(interface[usize::from(SILK[1])], dress().silk);
        assert_eq!(interface[usize::from(CORD)], dress().cord);
    }

    #[test]
    fn the_silk_has_a_light_and_a_shaded_tone_of_the_season() {
        let [light, silk, shade, _] = season(&dress()).map(|colour| lab(colour)[0]);
        assert!(light > silk && silk > shade);
        assert_ne!(season(&first_dress()), season(&dress()));
    }

    #[test]
    fn ink_and_paper_go_to_the_first_three_screen_colours_and_the_rest_to_the_painting() {
        assert_eq!(screen_inks(), [INK_FULL, interface(&dress())[usize::from(INK[1])], PAPER_RGB]);
        assert_eq!([INK_DARK, INK[0], INK[1], PAPER].map(on_screen), [Some(0), Some(0), Some(1), Some(2)]);
        assert_eq!([GOLD, WOOD, SILK[0], INK[2], PAPER_SHADE].map(on_screen), [None; 5]);
        assert_eq!(STATIC, usize::from(FLOWERS_START) + FLOWERS);
        assert_eq!((STATIC, usize::from(BLOOM_START)), (24, 24));
        assert_eq!(usize::from(PAINTING_START) + 32, SCREEN);
    }

    #[test]
    fn the_text_inks_are_the_nearest_screen_colours() {
        let interface = interface(&dress());
        let screen = screen_inks().map(lab);
        for (ink, chosen) in [INK_DARK, INK[0], INK[1], INK[2]].into_iter().zip(TEXT_INKS) {
            assert_eq!(nearest(&screen, lab(interface[usize::from(ink)])), usize::from(chosen), "{ink}");
        }
    }

    #[test]
    fn the_season_flowers_are_tones_of_each_slot_and_the_ice_last() {
        // Six places of two colours each.
        let slots: Vec<Vec<Lab>> = (0..6_u8)
            .map(|slot| {
                let hue = lab([40 * slot, 200 - 30 * slot, 90]);
                let dark = lab([20 * slot, 100 - 15 * slot, 40]);
                [vec![hue; 50], vec![dark; 30]].concat()
            })
            .collect();
        let flowers = season_flowers(&slots);
        assert_eq!(flowers.len(), FLOWERS);
        let close = |colour: Lab| flowers.iter().any(|flower| distance(*flower, colour) < 1e-4);
        assert!(slots.iter().flatten().all(|colour| close(*colour)), "each tone has its colour");
        let ice: Vec<Rgb> = flowers[FLOWERS - 3..].iter().map(|colour| rgb_of(*colour)).collect();
        assert_eq!(ice, ICE, "the ice is the same in every season");
        assert!(flowers.iter().all(|colour| distance(lab(rgb_of(*colour)), *colour) < 1e-12), "at 24 bits");
        assert_eq!(usize::from(ICE_START), usize::from(FLOWERS_START) + FLOWERS - 3);
    }

    #[test]
    fn a_yellow_in_shadow_is_nearer_to_a_yellow_than_to_a_grey_as_dark() {
        let [shadow, yellow, grey] = [[170, 125, 30], [240, 190, 40], [125, 122, 118]].map(lab);
        assert_eq!(nearest(&[grey, yellow], shadow), 0, "by the plain distance");
        assert_eq!(nearest(&[grey, yellow].map(by_hue), by_hue(shadow)), 1);
        assert!(distance(plain(by_hue(shadow)), shadow) < 1e-12);
    }

    #[test]
    fn without_pixels_the_flowers_are_padded() {
        let flowers = season_flowers(&[]);
        assert_eq!(flowers.len(), FLOWERS);
        assert_eq!(rgb_of(flowers[0]), PAPER_RGB);
    }
}
