//! Le regole di leggibilità del piano `fiori-di-stagione.md`, sezione 2, verificate su ogni
//! stagione di ogni arena e su ogni prefisso dei posti.

use super::*;
use crate::rig::{Fill, Rgb, Rig};

/// Tutte le arene del catalogo.
const ARENAS: [Arena; 1] = [JAPANESE_GARDEN];

/// La distanza minima tra due posti, in Oklab × 100, a colori normali.
const NORMAL: f32 = 14.0;
/// La distanza minima tra due posti, in Oklab × 100, nelle simulazioni di daltonismo.
const DEFICIENT: f32 = 7.0;
/// La distanza minima di luminosità tra due posti, in L di Oklab × 100: la scala di grigi.
const GREY: f32 = 6.0;

/// Ogni stagione di ogni arena.
fn seasons() -> impl Iterator<Item = &'static SeasonSet> {
    const ALL: &[Arena] = &ARENAS;
    ALL.iter().flat_map(|arena| arena.seasons.iter())
}

/// Ogni prefisso dei posti, da 2 a 6, con i suoi fiori.
fn prefixes(set: &SeasonSet) -> impl Iterator<Item = &[Flower]> {
    (2..=6).map(|count| &set.flowers[..count])
}

/// Ogni coppia di fiori di un prefisso.
fn pairs(flowers: &[Flower]) -> impl Iterator<Item = (&Flower, &Flower)> {
    flowers
        .iter()
        .enumerate()
        .flat_map(move |(index, first)| flowers[index + 1..].iter().map(move |second| (first, second)))
}

/// Un canale sRGB in luce lineare.
fn linear(channel: u8) -> f32 {
    let value = f32::from(channel) / 255.0;
    if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
}

/// Un colore in luce lineare in Oklab (Ottosson, 2020).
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

/// Le simulazioni di Machado, Oliveira e Fernandes (2009), a severità piena, in luce lineare.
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
/// La visione normale: nessuna simulazione.
const NORMAL_VISION: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Un colore come lo vede chi ha la visione `matrix`, in Oklab.
fn seen(colour: Rgb, matrix: [[f32; 3]; 3]) -> [f32; 3] {
    let light = colour.map(linear);
    oklab(matrix.map(|row| (row[0] * light[0] + row[1] * light[1] + row[2] * light[2]).clamp(0.0, 1.0)))
}

/// La distanza tra due colori nella visione `matrix`, in Oklab × 100.
fn distance(first: Rgb, second: Rgb, matrix: [[f32; 3]; 3]) -> f32 {
    let (a, b) = (seen(first, matrix), seen(second, matrix));
    100.0 * ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Luminosità, croma e tinta in gradi di un colore, in Oklch.
fn oklch(colour: Rgb) -> (f32, f32, f32) {
    let [lightness, a, b] = seen(colour, NORMAL_VISION);
    (lightness, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
}

/// Il colore del posto: il corpo dei petali, quello che si vede da lontano.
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
                    "{} e {} in {:?}",
                    first.name, second.name, set.season
                );
            }
        }
        let unique = set.flowers.iter().filter(|flower| flower.silhouette == Silhouette::Unique).count();
        assert!(unique <= 1, "al massimo una forma unica in {:?}", set.season);
    }
}

#[test]
fn slot_colours_stay_apart_for_every_eye_in_every_prefix() {
    let visions = [
        ("normale", NORMAL_VISION, NORMAL),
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
                        "{} e {}, visione {vision}: {apart:.1}",
                        first.name,
                        second.name
                    );
                }
                let grey = 100.0 * (oklch(colour(first)).0 - oklch(colour(second)).0).abs();
                assert!(grey >= GREY, "{} e {} in scala di grigi: {grey:.1}", first.name, second.name);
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
            assert!(whorls.iter().any(|whorl| whorl.fill == Fill::Petal), "{} ha petali", flower.name);
            assert!(whorls.iter().all(|whorl| whorl.count > 0 && whorl.length > 0.0), "{}", flower.name);
            assert!(!flower.name.is_empty() && !flower.common.is_empty() && !flower.species.is_empty());
            assert!(flower.source.starts_with("https://"), "{} ha una fonte", flower.name);
        }
    }
}

#[test]
fn an_arena_lists_its_seasons_in_order_with_a_light_each() {
    for arena in ARENAS {
        assert!(!arena.name.is_empty());
        for season in [Season::Spring, Season::Summer, Season::Autumn, Season::Winter] {
            let set = arena.season(season);
            assert_eq!(set.season, season);
            assert!(set.light.iter().all(|channel| (0.5..=1.0).contains(channel)));
        }
    }
}

#[test]
fn a_blossom_names_the_flower_of_its_slot_in_its_season() {
    let all: Vec<Blossom> = Blossom::all().collect();
    assert_eq!(all.len(), Blossom::COUNT);
    for (index, blossom) in all.iter().enumerate() {
        assert_eq!(blossom.index(), index);
        assert_eq!(*blossom, Blossom::new(blossom.season, blossom.variety));
        assert_eq!(blossom.flower(), JAPANESE_GARDEN.season(blossom.season).flower(blossom.variety));
    }
    assert_eq!(Blossom::new(Season::Spring, Variety::Fifth).flower().name, "sakura");
    assert_eq!(Blossom::new(Season::Winter, Variety::Second).flower().silhouette, Silhouette::SeasonPiece);
}

#[test]
fn fills_tell_which_parts_the_wind_carries_away() {
    let palette = JAPANESE_GARDEN.seasons[0].flowers[0].rig.palette;
    assert!(Fill::Petal.is_petal());
    assert!(Fill::Painted(palette).is_petal());
    assert!(!Fill::Plain(palette).is_petal());
}
