//! The readability rules of the plan `seasonal-blossoms.md`, section 2, checked on every season
//! of every arena and on every prefix of the slots.

use super::*;
use crate::rig::{Fill, Rgb, Rig};

/// The minimum distance between two slots, in Oklab × 100, with normal colour vision.
const NORMAL: f32 = 14.0;
/// The minimum distance between two slots, in Oklab × 100, in the colour-blindness simulations.
const DEFICIENT: f32 = 7.0;
/// The minimum lightness distance between two slots, in Oklab L × 100: the greyscale.
const GREY: f32 = 6.0;

/// Every season of every arena.
fn seasons() -> impl Iterator<Item = &'static SeasonSet> {
    ARENAS.iter().flat_map(|arena| arena.seasons.iter())
}

/// Every prefix of the slots, from 2 to 6, with its flowers.
fn prefixes(set: &SeasonSet) -> impl Iterator<Item = &[Flower]> {
    (2..=6).map(|count| &set.flowers[..count])
}

/// Every pair of flowers of a prefix.
fn pairs(flowers: &[Flower]) -> impl Iterator<Item = (&Flower, &Flower)> {
    flowers
        .iter()
        .enumerate()
        .flat_map(move |(index, first)| flowers[index + 1..].iter().map(move |second| (first, second)))
}

/// An sRGB channel in linear light.
fn linear(channel: u8) -> f32 {
    let value = f32::from(channel) / 255.0;
    if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
}

/// A colour in linear light in Oklab (Ottosson, 2020).
fn oklab([red, green, blue]: [f32; 3]) -> [f32; 3] {
    let long = (0.412_221_47 * red + 0.536_332_55 * green + 0.051_445_99 * blue).cbrt();
    let medium = (0.211_903_5 * red + 0.680_699_5 * green + 0.107_396_96 * blue).cbrt();
    let short = (0.088_302_46 * red + 0.281_718_85 * green + 0.629_978_7 * blue).cbrt();
    [
        0.210_454_26 * long + 0.793_617_8 * medium - 0.004_072_047 * short,
        1.977_998_5 * long - 2.428_592_2 * medium + 0.450_593_7 * short,
        0.025_904_037 * long + 0.782_771_77 * medium - 0.808_675_77 * short,
    ]
}

/// The simulations of Machado, Oliveira and Fernandes (2009), at full severity, in linear light.
const PROTANOPIA: [[f32; 3]; 3] = [
    [0.152_286, 1.052_583, -0.204_868],
    [0.114_503, 0.786_281, 0.099_216],
    [-0.003_882, -0.048_116, 1.051_998],
];
const DEUTERANOPIA: [[f32; 3]; 3] = [
    [0.367_322, 0.860_646, -0.227_968],
    [0.280_085, 0.672_501, 0.047_413],
    [-0.011_820, 0.042_940, 0.968_881],
];
const TRITANOPIA: [[f32; 3]; 3] = [
    [1.255_528, -0.076_749, -0.178_779],
    [-0.078_411, 0.930_809, 0.147_602],
    [0.004_733, 0.691_367, 0.303_900],
];
/// Normal vision: no simulation.
const NORMAL_VISION: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// A colour as seen by someone with the vision `matrix`, in Oklab.
fn seen(colour: Rgb, matrix: [[f32; 3]; 3]) -> [f32; 3] {
    let light = colour.map(linear);
    oklab(matrix.map(|row| (row[0] * light[0] + row[1] * light[1] + row[2] * light[2]).clamp(0.0, 1.0)))
}

/// The distance between two colours in the vision `matrix`, in Oklab × 100.
fn distance(first: Rgb, second: Rgb, matrix: [[f32; 3]; 3]) -> f32 {
    let (a, b) = (seen(first, matrix), seen(second, matrix));
    100.0 * ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Lightness, chroma and hue in degrees of a colour, in Oklch.
fn oklch(colour: Rgb) -> (f32, f32, f32) {
    let [lightness, a, b] = seen(colour, NORMAL_VISION);
    (lightness, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
}

/// The colour of the slot: the body of the petals, the one seen from afar.
fn colour(flower: &Flower) -> Rgb {
    flower.rig.palette.middle
}

#[test]
fn every_season_shows_six_different_silhouettes_in_every_prefix() {
    for set in seasons() {
        for prefix in prefixes(set) {
            for (first, second) in pairs(prefix) {
                assert_ne!(
                    first.silhouette, second.silhouette,
                    "{} and {} in {:?}",
                    first.name, second.name, set.name
                );
            }
        }
        let unique = set.flowers.iter().filter(|flower| flower.silhouette == Silhouette::Unique).count();
        assert!(unique <= 1, "at most one unique shape in {}", set.name);
    }
}

#[test]
fn slot_colours_stay_apart_for_every_eye_in_every_prefix() {
    let visions = [
        ("normal", NORMAL_VISION, NORMAL),
        ("protanopia", PROTANOPIA, DEFICIENT),
        ("deuteranopia", DEUTERANOPIA, DEFICIENT),
        ("tritanopia", TRITANOPIA, DEFICIENT),
    ];
    for set in seasons() {
        for prefix in prefixes(set) {
            for (first, second) in pairs(prefix) {
                for (vision, matrix, minimum) in visions {
                    let apart = distance(colour(first), colour(second), matrix);
                    assert!(
                        apart >= minimum,
                        "{} and {}, vision {vision}: {apart:.1}",
                        first.name,
                        second.name
                    );
                }
                let grey = 100.0 * (oklch(colour(first)).0 - oklch(colour(second)).0).abs();
                assert!(grey >= GREY, "{} and {} in greyscale: {grey:.1}", first.name, second.name);
            }
        }
    }
}

#[test]
fn every_slot_keeps_its_colour_family_in_every_season() {
    for set in seasons() {
        for (variety, flower) in Variety::ALL.into_iter().zip(&set.flowers) {
            let (lightness, chroma, hue) = oklch(colour(flower));
            let reddish = !(25.0..345.0).contains(&hue);
            let belongs = match Family::of(variety) {
                Family::Yellow => (75.0..105.0).contains(&hue) && lightness > 0.8 && chroma > 0.12,
                Family::Blue => (240.0..275.0).contains(&hue) && chroma > 0.1,
                Family::Crimson => (reddish || hue < 35.0) && lightness < 0.6 && chroma > 0.15,
                Family::White => lightness > 0.93 && chroma < 0.04,
                Family::Pink => reddish && (0.68..0.88).contains(&lightness) && chroma > 0.06,
                Family::Violet => (295.0..335.0).contains(&hue) && lightness < 0.66 && chroma > 0.1,
            };
            assert!(belongs, "{}: L {lightness:.3} C {chroma:.3} h {hue:.0}", flower.name);
        }
    }
}

#[test]
fn every_palette_darkens_from_tip_to_base() {
    for set in seasons() {
        for flower in &set.flowers {
            let palettes = flower.rig.whorls.iter().filter_map(|whorl| match whorl.fill {
                Fill::Painted(palette) => Some(palette),
                Fill::Petal | Fill::Plain(_) => None,
            });
            for palette in core::iter::once(flower.rig.palette).chain(palettes) {
                let [base, middle, tip] =
                    [palette.base, palette.middle, palette.tip].map(|colour| oklch(colour).0);
                assert!(base < middle && middle <= tip, "{}: {base:.3} {middle:.3} {tip:.3}", flower.name);
            }
        }
    }
}

#[test]
fn every_rig_fits_the_renderer_and_has_petals_for_the_wind() {
    for set in seasons() {
        for flower in &set.flowers {
            let Rig { whorls, .. } = flower.rig;
            assert!(flower.rig.elements() <= Rig::MAX_ELEMENTS, "{}: {}", flower.name, flower.rig.elements());
            assert!(whorls.iter().any(|whorl| whorl.fill == Fill::Petal), "{} has petals", flower.name);
            assert!(whorls.iter().all(|whorl| whorl.count > 0 && whorl.length > 0.0), "{}", flower.name);
            assert!(!flower.name.is_empty() && !flower.common.is_empty() && !flower.species.is_empty());
            assert!(flower.source.starts_with("https://"), "{} has a source", flower.name);
        }
    }
}

#[test]
fn every_botanical_name_is_written_as_the_codes_write_it() {
    for set in seasons() {
        for flower in &set.flowers {
            let species = flower.species;
            let genus = species.split(' ').next().unwrap_or_default();
            assert!(genus.chars().next().is_some_and(char::is_uppercase), "{species}: the genus first");
            // A hybrid has the multiplication sign with a space on each side, never a letter x; a
            // cultivar has curly quotes, ‘Somei-yoshino’.
            assert!(!species.contains(" x "), "{species}: × for a hybrid");
            assert_eq!(species.matches('×').count(), species.matches(" × ").count(), "{species}");
            assert!(!species.contains(['\'', '"']), "{species}: curly quotes for a cultivar");
            assert_eq!(species.matches('‘').count(), species.matches('’').count(), "{species}");
        }
    }
}

#[test]
fn every_arena_has_from_two_to_six_seasons_that_begin_in_turn_through_the_year() {
    for arena in ARENAS {
        assert!((2..=6).contains(&arena.seasons.len()), "{}", arena.name);
        let months: Vec<i16> = arena.seasons.iter().map(|set| i16::from(set.begins)).collect();
        assert!(months.iter().all(|month| (1..=12).contains(month)), "{}: {months:?}", arena.name);
        // Each season begins after the previous one: once round, the steps make a year.
        let steps: i16 = months
            .iter()
            .zip(months.iter().cycle().skip(1))
            .map(|(from, to)| (to - from).rem_euclid(12))
            .sum();
        assert_eq!(steps, 12, "{}: {months:?}", arena.name);
        assert!(!months.windows(2).any(|pair| pair[0] == pair[1]), "{}", arena.name);
    }
}

#[test]
fn every_arena_has_a_lasting_key_a_short_name_and_a_point_on_the_atlas() {
    for (index, arena) in ARENAS.iter().enumerate() {
        assert!(
            !arena.key.is_empty() && arena.key.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'-')
        );
        assert!(ARENAS[..index].iter().all(|other| other.key != arena.key), "{} twice", arena.key);
        assert!((1..=9).contains(&arena.name.len()), "{} fits between the menu marks", arena.name);
        assert!((-180.0..=180.0).contains(&arena.place.longitude));
        assert!((-60.0..=75.0).contains(&arena.place.latitude), "inside the atlas");
    }
    assert_eq!(ARENAS[0], JAPANESE_GARDEN, "the Japanese garden is the default arena");
}

#[test]
fn every_season_has_its_light_its_painting_its_dress_and_its_sound() {
    for arena in ARENAS {
        for (index, set) in arena.seasons.iter().enumerate() {
            assert!(!set.name.is_empty());
            assert!(set.light.iter().all(|channel| (0.5..=1.0).contains(channel)));
            assert!(!set.backdrop.file.is_empty() && !set.backdrop.file.contains('.'), "without extension");
            assert!(set.backdrop.tone.iter().all(|channel| (0.0..=1.0).contains(channel)));
            let sum = |colour: Rgb| colour.iter().map(|&channel| u16::from(channel)).sum::<u16>();
            assert!(sum(set.dress.silk) < sum(set.dress.glow), "the sky light is lighter than the silk");
            assert!(sum(set.dress.veil) < 120, "the veil is a shadow");
            for other in &arena.seasons[index + 1..] {
                assert_ne!(set.dress.silk, other.dress.silk);
                assert_ne!(set.dress.cord, other.dress.cord);
                assert_ne!(set.backdrop.file, other.backdrop.file);
            }
        }
    }
}

#[test]
fn the_japanese_garden_turns_through_four_temperate_seasons() {
    let names: Vec<_> = JAPANESE_GARDEN.seasons.iter().map(|set| set.name).collect();
    assert_eq!(names, ["Spring", "Summer", "Autumn", "Winter"]);
    let months: Vec<_> = JAPANESE_GARDEN.seasons.iter().map(|set| set.begins).collect();
    assert_eq!(months, [3, 6, 9, 12], "the meteorological seasons of the northern hemisphere");
    let motifs: Vec<_> = JAPANESE_GARDEN.seasons.iter().map(|set| set.dress.motif).collect();
    assert_eq!(motifs, [Motif::Asanoha, Motif::Seigaiha, Motif::Shippo, Motif::Kikko]);
    let sounds: Vec<_> = JAPANESE_GARDEN.seasons.iter().map(|set| set.sound).collect();
    assert_eq!(sounds, [Sound::Spring, Sound::Summer, Sound::Autumn, Sound::Winter]);
    const { assert!(JAPANESE_GARDEN.place.latitude > 0.0, "in the northern hemisphere") };
}

#[test]
fn a_slot_names_its_flower_in_every_season() {
    let spring = &JAPANESE_GARDEN.seasons[0];
    assert_eq!(spring.flower(Variety::Fifth).name, "sakura");
    assert_eq!(JAPANESE_GARDEN.seasons[3].flower(Variety::Second).silhouette, Silhouette::SeasonPiece);
}

#[test]
fn fills_tell_which_parts_the_wind_carries_away() {
    let palette = JAPANESE_GARDEN.seasons[0].flowers[0].rig.palette;
    assert!(Fill::Petal.is_petal());
    assert!(Fill::Painted(palette).is_petal());
    assert!(!Fill::Plain(palette).is_petal());
}
