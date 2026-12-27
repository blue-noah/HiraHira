//! The air of the garden (ADR 0041): what falls or floats between the painting and the scroll, and
//! where the water of each painting is.
//!
//! In spring petals fall, in summer specks of light float up, in autumn leaves fall and in winter it
//! snows. It is a pure function of the time, which starts again every minute: every speck crosses
//! the window a whole number of times a minute, so it never jumps.

use core::f32::consts::TAU;

use hirahira_game::{Image, Sprite, Tint};
use hirahira_garden::{Palette, Rgb, Season};

use crate::layout::Layout;
use crate::rig::hash;

/// The minute after which the animations start again, in seconds.
const MINUTE: f32 = 60.0;

/// How the air of a season looks.
#[derive(Clone, Copy, Debug)]
struct Air {
    /// How many specks there are.
    count: u16,
    /// The smallest and the largest, in cells.
    size: (f32, f32),
    /// The colours, one speck each in turn.
    palettes: [Palette; 2],
    /// How many times a minute the slowest speck crosses the window.
    crossings: u16,
    /// How far the wind carries a speck to the right as it crosses, in window widths.
    drift: f32,
    /// How opaque the specks are.
    opacity: f32,
    /// They float up instead of falling.
    rising: bool,
}

/// The colours of a petal, from the base to the tip.
const fn plain(base: Rgb, tip: Rgb) -> Palette {
    Palette { base, middle: tip, tip }
}

/// The air of the four seasons, in the order of the catalogue.
const AIRS: [Air; 4] = [
    Air {
        count: 18,
        size: (0.42, 0.72),
        palettes: [plain([250, 168, 196], [255, 214, 230]), plain([255, 204, 222], [255, 240, 245])],
        crossings: 3,
        drift: 0.22,
        opacity: 0.9,
        rising: false,
    },
    Air {
        count: 16,
        size: (0.14, 0.26),
        palettes: [plain([255, 245, 168], [255, 255, 219]), plain([230, 250, 158], [250, 255, 214])],
        crossings: 1,
        drift: 0.06,
        opacity: 0.75,
        rising: true,
    },
    Air {
        count: 14,
        size: (0.5, 0.85),
        palettes: [plain([224, 82, 20], [250, 153, 51]), plain([178, 31, 20], [235, 82, 41])],
        crossings: 3,
        drift: 0.26,
        opacity: 0.92,
        rising: false,
    },
    Air {
        count: 42,
        size: (0.16, 0.36),
        palettes: [plain([255; 3], [255; 3]), plain([235, 245, 255], [255; 3])],
        crossings: 2,
        drift: 0.1,
        opacity: 0.85,
        rising: false,
    },
];

/// The water of the four paintings of the Japanese garden: centre and radii of an ellipse, as parts
/// of the painting's width and height.
const WATERS: [[f32; 4]; 4] =
    [[0.93, 0.89, 0.2, 0.15], [0.72, 0.6, 0.36, 0.17], [0.82, 0.8, 0.26, 0.16], [0.87, 0.66, 0.16, 0.07]];

/// Where the water of the painting of `season` is.
pub(crate) const fn water(season: Season) -> [f32; 4] {
    WATERS[season.index() % WATERS.len()]
}

/// The specks in the air of `season` at `time` seconds, each with its centre in pixels
/// and its colours.
pub(crate) fn air(
    season: Season,
    time: f32,
    layout: &Layout,
) -> impl Iterator<Item = ((f32, f32), Sprite, Palette)> {
    let air = AIRS[season.index() % AIRS.len()];
    let (width, height, cell) = (layout.window.width, layout.window.height, layout.cell);
    (0..air.count).map(move |speck| {
        let chance = |what: u16| hash(speck * 8 + what);
        let crossings = f32::from(air.crossings + speck % 3);
        let way = (time * crossings / MINUTE + chance(0)).fract();
        // The specks start and end their way out of sight.
        let down = if air.rising { 1.0 - way } else { way } * 1.1 - 0.05;
        let swing = (TAU * (time * f32::from(speck % 4 + 6) / MINUTE + chance(1))).sin();
        let x = (chance(2) * 1.2 - 0.2 + air.drift * way) * width + swing * 0.45 * cell;
        let palette = air.palettes[usize::from(speck % 2)];
        let size = air.size.0 + (air.size.1 - air.size.0) * chance(3);
        // The three shapes one after the other, so that the specks of each are drawn together.
        let shape = u8::try_from(speck * 3 / air.count).unwrap_or(0);
        let turns = f32::from(speck % 3 + 2) * if speck % 2 == 0 { 1.0 } else { -1.0 };
        let sprite = Sprite {
            rotation: TAU * (time * turns / MINUTE + chance(4)) + 0.7 * swing,
            // A petal turns on itself as it falls: it is seen from the side now and then.
            scale_x: size * (0.72 + 0.28 * swing),
            scale_y: size,
            opacity: air.opacity * (way * 12.0).min((1.0 - way) * 12.0).min(1.0),
            ..Sprite::new(Image::Petal(shape, Tint::Frost), 0.0, 0.0)
        };
        ((x, down * height), sprite, palette)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seasons() -> impl Iterator<Item = Season> {
        Season::all().filter(|season| season.arena_index() == 0)
    }

    fn specks(season: Season, time: f32) -> Vec<((f32, f32), Sprite, Palette)> {
        air(season, time, &Layout::new(1600, 900)).collect()
    }

    #[test]
    fn every_minute_the_air_starts_again_without_a_jump() {
        for season in seasons() {
            for (start, end) in specks(season, 0.0).iter().zip(specks(season, MINUTE)) {
                // A speck out of sight may be at either end of its way.
                let hidden = start.1.opacity < 0.05 && end.1.opacity < 0.05;
                let still = (start.0.0 - end.0.0).abs() < 1.0 && (start.0.1 - end.0.1).abs() < 1.0;
                assert!(hidden || still, "{season:?}: {start:?} {end:?}");
            }
        }
    }

    #[test]
    fn petals_leaves_and_snow_fall_and_the_light_of_summer_rises() {
        for season in seasons() {
            let (before, after) = (specks(season, 10.0), specks(season, 10.1));
            let falling = before.iter().zip(&after).filter(|(before, after)| after.0.1 > before.0.1).count();
            let rising = season.set().name == "Summer";
            assert!(if rising { falling <= 2 } else { falling + 2 >= before.len() }, "{season:?}: {falling}");
        }
    }

    #[test]
    fn specks_come_and_go_out_of_sight() {
        for ((_, y), sprite, _) in seasons().flat_map(|season| specks(season, 23.0)) {
            assert!((0.0..=1.0).contains(&sprite.opacity));
            assert!((0.0..=900.0).contains(&y) || sprite.opacity < 0.7, "{y} {}", sprite.opacity);
        }
    }

    #[test]
    fn the_water_of_every_painting_is_in_its_lower_part() {
        for [_, y, width, height] in seasons().map(water) {
            assert!(y > 0.5 && y < 1.0 && width > 0.0 && height > 0.0);
        }
    }
}
