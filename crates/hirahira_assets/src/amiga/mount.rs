//! The kakejiku and the ema, drawn once and for all into the painting with the fixed colours.
//!
//! Like the desktop game's mount (`mount.rs` and `mount.wgsl` of the renderer), but in pixels:
//! they are fixed images inside the painting, which cost no work during the game. The shape is the
//! same for all the paintings, on the hires screen with hairlines and rims of [`LINE`] pixels; the
//! colours are those of the mount with the silk and the cord of the painting's season
//! ([`palette`](super::palette)), and they are quantized with the painting.
//!
//! - **The kakejiku**: the silk around the field, with a herringbone weave in three tones of the
//!   season and the rim in shadow; the gold hairline around the field; the rod at the top and the
//!   roller at the bottom, lacquered with the light above and the shadow below; the roller's
//!   knobs, in burnished gold.
//! - **The ema**: the grained wood, the gabled roof with its thread of light, the cord with the
//!   knot, two carved niches (shadow on the rim at the top and on the left, light at the bottom
//!   and on the right) and the washi paper of the score, with its fibres and a few fibres in the
//!   season's colour.
//!
//! Under both the painting receives a drop shadow, at the bottom right ([`Mount::shadow`]).

use super::layout::{
    EMA, EMA_HOLE, EMA_ROOF, FIELD, HAIRLINE, KNOBS, LABEL, LINE, NICHES, ROD, ROLLER, Rect, SCREEN_HEIGHT,
    SCREEN_WIDTH, SILK, grow,
};
use super::palette::{
    CORD, GOLD, INK, LACQUER, NICHE, PAPER, PAPER_LIGHT, PAPER_SHADE, ROOF, SILK as SILK_TONES, WOOD,
    WOOD_DARK, WOOD_LIGHT,
};

/// How much the drop shadow darkens right under the parts, and one pixel further.
pub const SHADOW: [f32; 2] = [0.34, 0.16];

/// The mount on the screen: the pixels it covers, with their fixed colour, and the drop shadow on
/// the painting, from 0 to 1, where it does not cover.
#[derive(Clone, Debug, PartialEq)]
pub struct Mount {
    /// The colour of each covered pixel, row by row; `None` where the painting shows.
    pub pixels: Vec<Option<u8>>,
    /// How much the painting is in shadow in each uncovered pixel.
    pub shadow: Vec<f32>,
}

impl Mount {
    /// The colour of pixel `(x, y)`, if covered.
    #[must_use]
    pub fn at(&self, x: i16, y: i16) -> Option<u8> {
        index(x, y).and_then(|at| self.pixels[at])
    }

    fn set(&mut self, x: i16, y: i16, colour: u8) {
        if let Some(at) = index(x, y) {
            self.pixels[at] = Some(colour);
        }
    }

    fn fill(&mut self, rect: Rect, mut colour: impl FnMut(i16, i16) -> Option<u8>) {
        for y in rect.y..rect.bottom() {
            for x in rect.x..rect.right() {
                if let Some(chosen) = colour(x, y) {
                    self.set(x, y, chosen);
                }
            }
        }
    }
}

/// The position of the pixel in the list, if it is on the screen.
fn index(x: i16, y: i16) -> Option<usize> {
    let inside = (0..SCREEN_WIDTH).contains(&x) && (0..SCREEN_HEIGHT).contains(&y);
    inside.then(|| usize::try_from(y).unwrap_or(0) * width() + usize::try_from(x).unwrap_or(0))
}

const fn width() -> usize {
    SCREEN_WIDTH as usize
}

/// A number between 0 and 1 that depends only on the pixel and the seed: the grain, always the same.
#[must_use]
pub fn grain(x: i16, y: i16, seed: u32) -> f32 {
    let mut value = u32::from(x.cast_unsigned()).wrapping_mul(0x9E37_79B1)
        ^ u32::from(y.cast_unsigned()).wrapping_mul(0x85EB_CA77)
        ^ seed.wrapping_mul(0xC2B2_AE3D);
    value ^= value >> 15;
    value = value.wrapping_mul(0x2C1B_3C6D);
    value ^= value >> 12;
    #[allow(clippy::cast_precision_loss, reason = "24 bits, exact in f32")]
    let unit = (value >> 8) as f32 / 16_777_216.0;
    unit
}

/// The kakejiku and the ema.
#[must_use]
pub fn mount() -> Mount {
    let size = width() * usize::try_from(SCREEN_HEIGHT).unwrap_or(0);
    let mut mount = Mount { pixels: vec![None; size], shadow: vec![0.0; size] };
    scroll(&mut mount);
    ema(&mut mount);
    cast_shadow(&mut mount);
    mount
}

/// True if `(column, row)` is in the bevelled corner of a `width` × `height` rectangle: less than
/// [`LINE`] steps from the corner, counting horizontally and vertically.
const fn corner(column: i16, row: i16, width: i16, height: i16) -> bool {
    let across = if column < width - column - 1 { column } else { width - column - 1 };
    let down = if row < height - row - 1 { row } else { height - row - 1 };
    across + down < LINE
}

/// The silk, the hairline, the rod, the roller and the knobs.
fn scroll(mount: &mut Mount) {
    mount.fill(SILK, |x, y| (!HAIRLINE.contains(x, y)).then(|| silk(x, y)));
    mount.fill(HAIRLINE, |x, y| (!FIELD.contains(x, y)).then_some(GOLD));
    for bar in [ROD, ROLLER] {
        mount.fill(bar, |x, y| {
            let (column, row) = (x - bar.x, y - bar.y);
            if corner(column, row, bar.width, bar.height) {
                return None;
            }
            let end = column < LINE || column >= bar.width - LINE;
            Some(lacquer(row, bar.height, end))
        });
    }
    for knob in KNOBS {
        mount.fill(knob, |x, y| {
            let (column, row) = (x - knob.x, y - knob.y);
            if corner(column, row, knob.width, knob.height) {
                return None;
            }
            Some(match row * 4 / knob.height {
                0 | 1 => GOLD,
                2 => ROOF,
                _ => WOOD_DARK,
            })
        });
    }
}

/// The silk at `(x, y)`: a herringbone of light and full threads that changes direction every 6
/// rows, with a light thread every 4 pixels; in shadow the outer rim, [`LINE`] wide, and under the rod.
fn silk(x: i16, y: i16) -> u8 {
    let [light, full, shade] = SILK_TONES;
    let outer = x < SILK.x + LINE - 1 || x > SILK.right() - LINE || y >= SILK.bottom() - LINE;
    if outer || y < SILK.y + LINE {
        return shade;
    }
    let turn = if (y / 6) % 2 == 0 { x + y } else { x - y };
    if turn.rem_euclid(4) == 0 && grain(x, y, 1) < 0.8 {
        light
    } else if grain(x, y, 2) < 0.06 {
        shade
    } else {
        full
    }
}

/// The lacquer of row `row` of a rod `height` tall: light at the top, medium, dark below; at the
/// ends one tone darker.
fn lacquer(row: i16, height: i16, end: bool) -> u8 {
    let [light, middle] = LACQUER;
    let tones = [light, light, middle, INK[0]];
    let tone = usize::try_from(row * 4 / height.max(1)).unwrap_or(0).min(3);
    tones[if end { (tone + 1).min(3) } else { tone }]
}

/// True if the pixel is in the ema's silhouette: a rectangle under a gabled roof, with the bottom
/// corners bevelled.
fn in_ema(x: i16, y: i16) -> bool {
    if !EMA.contains(x, y) {
        return false;
    }
    let (column, row) = (x - EMA.x, y - EMA.y);
    let rounded = row >= EMA.height / 2 && corner(column, row, EMA.width, EMA.height);
    roof_depth(x, y) >= 0.0 && !rounded
}

/// How far the pixel is below the slope of the roof, in pixels: negative above the roof.
fn roof_depth(x: i16, y: i16) -> f32 {
    let half = f32::from(EMA.width) / 2.0;
    let across = (f32::from(x) + 0.5 - f32::from(EMA.x) - half).abs();
    f32::from(y) + 0.5 - f32::from(EMA.y) - across * f32::from(EMA_ROOF) / half
}

/// The ema: grained wood, dark rim, roof, niches, paper and cord.
fn ema(mount: &mut Mount) {
    let line = f32::from(LINE);
    mount.fill(grow(EMA, LINE, 0), |x, y| {
        let depth = roof_depth(x, y);
        let lip = !EMA.contains(x, y) && y < EMA.y + EMA_ROOF + LINE && (-line..2.0 * line).contains(&depth);
        if lip {
            return Some(ROOF);
        }
        if !in_ema(x, y) {
            return None;
        }
        if depth < 2.5 * line {
            return Some(ROOF);
        }
        if depth < 3.5 * line {
            return Some(WOOD_LIGHT);
        }
        let edge = (1..=LINE).any(|d| !in_ema(x - d, y) || !in_ema(x + d, y) || !in_ema(x, y + d));
        Some(if edge { WOOD_DARK } else { wood(x, y) })
    });
    for niche in NICHES {
        engrave(mount, niche);
    }
    // The paper's shadow on the wood, below and on the right, then the paper.
    let below = Rect { x: LABEL.x + LINE, y: LABEL.bottom(), width: LABEL.width, height: LINE };
    let beside = Rect { x: LABEL.right(), y: LABEL.y + LINE, width: LINE, height: LABEL.height };
    mount.fill(below, |_, _| Some(NICHE));
    mount.fill(beside, |_, _| Some(NICHE));
    mount.fill(LABEL, washi);
    cord(mount);
}

/// The wood at `(x, y)`: nearly horizontal grain lines that wave, light and dark, with the wave
/// 1.45 times longer in pixels than the lores one and the flecks pixel by pixel.
fn wood(x: i16, y: i16) -> u8 {
    let fleck = grain(x, y, 3);
    let (x, y) = (f32::from(x) / 1.45, f32::from(y) / 1.45);
    let wave = ((y + 1.6 * (x / 9.0).sin() + 0.8 * (x / 3.7).sin()) * core::f32::consts::TAU / 5.5).sin();
    if wave > 0.9 && fleck < 0.7 {
        WOOD_LIGHT
    } else if wave < -0.94 && fleck < 0.6 {
        NICHE
    } else {
        WOOD
    }
}

/// A niche carved in the wood: the floor in shadow, the rim dark at the top and on the left where
/// the light does not reach, a thread of light at the bottom and on the right where the hollow
/// rises again, [`LINE`] wide. The corners are bevelled.
fn engrave(mount: &mut Mount, niche: Rect) {
    mount.fill(niche, |x, y| {
        let (column, row) = (x - niche.x, y - niche.y);
        let (last_column, last_row) = (niche.width - 1, niche.height - 1);
        if corner(column, row, niche.width, niche.height) {
            return None;
        }
        Some(if row < LINE || column < LINE {
            WOOD_DARK
        } else if row > last_row - LINE || column > last_column - LINE {
            WOOD_LIGHT
        } else if row < 2 * LINE && (column + row) % 2 == 0 {
            WOOD_DARK
        } else if grain(x, y, 4) < 0.05 {
            WOOD
        } else {
            NICHE
        })
    });
}

/// The washi paper at `(x, y)`: long fibres in shadow and light, a few fibres of the season, the
/// frayed rim.
fn washi(x: i16, y: i16) -> Option<u8> {
    let edge =
        x < LABEL.x + LINE || x >= LABEL.right() - LINE || y < LABEL.y + LINE || y >= LABEL.bottom() - LINE;
    let rim = x == LABEL.x || x == LABEL.right() - 1 || y == LABEL.y || y == LABEL.bottom() - 1;
    if rim && grain(x, y, 5) < 0.3 {
        return None;
    }
    // The fibres run horizontally: strokes of 5 pixels, and a pixel also takes the fibre from the
    // one two pixels further on.
    let fibre = |x: i16| grain(x.div_euclid(5), y, 6);
    let strand = fibre(x).max(fibre(x + 2));
    Some(if strand > 0.988 {
        SILK_TONES[0]
    } else if strand > 0.94 {
        PAPER_SHADE
    } else if grain(x, y, 7) > 0.92 {
        PAPER_LIGHT
    } else if edge && grain(x, y, 8) < 0.5 {
        PAPER_SHADE
    } else {
        PAPER
    })
}

/// The ema's cord: two strands [`LINE`] wide from the top of the screen to the hole, which widen
/// towards the top, and the bow on the hole, two elliptical loops and two tails.
#[allow(clippy::cast_possible_truncation, reason = "few pixels")]
fn cord(mount: &mut Mount) {
    let (x, y) = EMA_HOLE;
    let line = f32::from(LINE);
    for row in 0..y {
        let spread = (f32::from(y - row) / f32::from(y) * 1.5 * line).round() as i16;
        for dx in 0..LINE {
            mount.set(x - LINE - spread + dx, row, CORD);
            mount.set(x + spread + dx, row, CORD);
        }
    }
    // The bow, in units of LINE pixels, centred on the hole.
    let (centre_x, centre_y) = (f32::from(x), f32::from(y) + 0.5 * line);
    for py in (y - 3 * LINE)..(y + 5 * LINE) {
        for px in (x - 6 * LINE)..(x + 6 * LINE) {
            let (u, v) = ((f32::from(px) + 0.5 - centre_x) / line, (f32::from(py) + 0.5 - centre_y) / line);
            let ring = |centre: f32| (((u - centre) / 1.9).powi(2) + (v / 1.35).powi(2)).sqrt();
            let on_ring = |centre: f32| (0.55..=1.05).contains(&ring(centre));
            let knot = u.abs() < 0.9 && v.abs() < 0.8;
            // A tail from the knot down, from `from` towards `to`.
            let tail = |from: f32, to: f32| {
                (0.5..3.6).contains(&v) && (u - (from + (to - from) * (v - 0.5) / 3.0)).abs() < 0.55
            };
            if on_ring(-2.2) || on_ring(2.2) || knot || tail(-0.6, -2.4) || tail(0.6, 2.2) {
                mount.set(px, py, CORD);
            }
        }
    }
}

/// The drop shadow: where the mount covers, the painting [`LINE`] pixels to the right and twice as
/// much below is in shadow, and a little also one more step further. The shadow covers the whole shift.
fn cast_shadow(mount: &mut Mount) {
    for (strength, (dx, dy)) in SHADOW.into_iter().zip([(LINE, 2 * LINE), (2 * LINE, 3 * LINE)]) {
        for y in 0..SCREEN_HEIGHT {
            for x in 0..SCREEN_WIDTH {
                if mount.at(x, y).is_none() || mount.at(x + dx, y + dy).is_some() {
                    continue;
                }
                for (ox, oy) in [(dx, dy), (dx - 1, dy - 1)] {
                    if mount.at(x + ox, y + oy).is_none()
                        && let Some(at) = index(x + ox, y + oy)
                    {
                        mount.shadow[at] = mount.shadow[at].max(strength);
                    }
                }
            }
        }
    }
    // Inside the field there is no shadow: the veil is there.
    let field = (FIELD.y..FIELD.bottom()).flat_map(|y| (FIELD.x..FIELD.right()).map(move |x| (x, y)));
    for at in field.filter_map(|(x, y)| index(x, y)) {
        mount.shadow[at] = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_field_stays_uncovered_and_framed_in_gold() {
        let mount = mount();
        for y in FIELD.y..FIELD.bottom() {
            for x in FIELD.x..FIELD.right() {
                assert_eq!(mount.at(x, y), None);
            }
        }
        assert_eq!(mount.at(FIELD.x - 1, FIELD.y + 10), Some(GOLD));
        assert_eq!(mount.at(FIELD.right(), FIELD.bottom()), Some(GOLD));
        assert_eq!(mount.at(-1, 0), None, "off the screen");
    }

    #[test]
    fn the_silk_is_woven_in_the_three_tones_of_the_season() {
        let mount = mount();
        let mut seen = [0; 3];
        for y in SILK.y..SILK.bottom() {
            for x in SILK.x..SILK.right() {
                if let Some(colour) = mount.at(x, y)
                    && let Some(tone) = SILK_TONES.iter().position(|tone| *tone == colour)
                {
                    seen[tone] += 1;
                }
            }
        }
        assert!(seen.iter().all(|count| *count > 20), "{seen:?}");
        assert!(seen[1] > seen[0] && seen[1] > seen[2], "the full tone prevails: {seen:?}");
    }

    #[test]
    fn the_rods_are_lit_above_and_dark_below_with_rounded_ends() {
        let mount = mount();
        let middle = ROD.x + ROD.width / 2;
        assert_eq!(mount.at(middle, 0), Some(LACQUER[0]));
        assert_eq!(mount.at(middle, ROD.bottom() - 1), Some(INK[0]));
        assert_eq!(mount.at(middle, ROLLER.y), Some(LACQUER[0]));
        assert_eq!(mount.at(ROD.x, 0), None, "the corner is rounded");
        assert_eq!(mount.at(ROD.x, 1), None, "bevelled by two pixels");
        assert_eq!(mount.at(ROD.x, 2), Some(LACQUER[1]), "the end is darker");
        assert_eq!(mount.at(KNOBS[0].x + 2, KNOBS[0].y), Some(GOLD));
        assert_eq!(mount.at(KNOBS[0].x + 1, KNOBS[0].y), None);
        assert_eq!(mount.at(KNOBS[1].x + 3, KNOBS[1].bottom() - 1), Some(WOOD_DARK));
        assert_eq!(lacquer(0, 0, false), LACQUER[0], "an empty rod does not divide by zero");
    }

    #[test]
    fn pixels_outside_the_screen_are_not_painted() {
        let mut mount = Mount { pixels: vec![None; 640 * 512], shadow: vec![0.0; 640 * 512] };
        mount.set(-1, 0, GOLD);
        mount.set(0, 512, GOLD);
        assert!(mount.pixels.iter().all(Option::is_none));
        assert_eq!(mount.at(640, 0), None);
    }

    #[test]
    fn the_ema_has_a_roof_a_grained_body_and_a_dark_edge() {
        let mount = mount();
        let centre = EMA.x + EMA.width / 2;
        assert_eq!(mount.at(centre + 1, EMA.y), Some(CORD), "the cord passes beside the tip");
        assert_eq!(mount.at(centre, EMA.y), Some(ROOF), "the tip of the roof");
        assert_eq!(mount.at(EMA.x, EMA.y), None, "above the slope the painting shows");
        assert_eq!(mount.at(EMA.x - 1, EMA.y + EMA_ROOF), Some(ROOF), "the eaves stick out");
        assert_eq!(mount.at(EMA.x, EMA.bottom() - 1), None, "the bottom corner is rounded");
        assert_eq!(mount.at(EMA.x, EMA.bottom() - 2), None, "bevelled by two pixels");
        assert_eq!(mount.at(EMA.x + 1, EMA.bottom() - 3), Some(WOOD_DARK));
        let body = Rect { x: EMA.x + 1, y: LABEL.bottom() + 2, width: EMA.width - 2, height: 5 };
        let mut tones = std::collections::BTreeSet::new();
        mount.fill_test(body, &mut tones);
        assert!(tones.contains(&WOOD) && tones.contains(&WOOD_LIGHT), "{tones:?}");
    }

    #[test]
    fn the_niches_are_engraved_dark_above_and_lit_below() {
        let mount = mount();
        for niche in NICHES {
            let middle = niche.x + niche.width / 2;
            assert_eq!(mount.at(middle, niche.y), Some(WOOD_DARK));
            assert_eq!(mount.at(middle, niche.bottom() - 1), Some(WOOD_LIGHT));
            assert_eq!(mount.at(niche.x, niche.y + 5), Some(WOOD_DARK));
            assert_eq!(mount.at(niche.right() - 1, niche.y + 5), Some(WOOD_LIGHT));
            let floor = mount.at(middle, niche.y + niche.height / 2);
            assert!([Some(NICHE), Some(WOOD)].contains(&floor));
            assert_ne!(mount.at(niche.x, niche.y), Some(WOOD_DARK), "the corner is bevelled");
        }
    }

    #[test]
    fn the_washi_has_fibres_and_a_frayed_edge() {
        let mount = mount();
        let mut tones = std::collections::BTreeSet::new();
        mount.fill_test(LABEL, &mut tones);
        for tone in [PAPER, PAPER_SHADE, PAPER_LIGHT, SILK_TONES[0]] {
            assert!(tones.contains(&tone), "{tone} in {tones:?}");
        }
        let frayed = (LABEL.x..LABEL.right()).filter(|&x| mount.at(x, LABEL.y) != Some(PAPER)).count();
        assert!(frayed > 0);
        assert_eq!(mount.at(LABEL.x + 3, LABEL.bottom()), Some(NICHE), "the shadow under the paper");
    }

    #[test]
    fn the_cord_hangs_from_the_top_of_the_screen_to_a_bow() {
        let mount = mount();
        let (x, y) = EMA_HOLE;
        assert_eq!(mount.at(x - 5, 0), Some(CORD), "at the top the strands are wider");
        assert_eq!(mount.at(x + 4, 0), Some(CORD));
        assert_eq!(mount.at(x, 0), None);
        assert_eq!(mount.at(x - 2, y - 1), Some(CORD));
        assert_eq!(mount.at(x - 8, y + 1), Some(CORD), "a loop of the bow");
        assert_ne!(mount.at(x - 4, y + 1), Some(CORD), "the hole of the loop");
    }

    #[test]
    fn the_painting_is_shaded_below_and_right_of_the_mount_but_never_in_the_field() {
        let mount = mount();
        let at = |x: i16, y: i16| mount.shadow[index(x, y).unwrap()];
        assert!((at(SILK.right(), 100) - SHADOW[0]).abs() < f32::EPSILON);
        assert!((at(SILK.right() + 1, 100) - SHADOW[0]).abs() < f32::EPSILON, "two pixels wide");
        assert!((at(SILK.right() + 2, 100) - SHADOW[1]).abs() < f32::EPSILON);
        assert!((at(EMA.x + 10, EMA.bottom() + 1) - SHADOW[0]).abs() < f32::EPSILON);
        assert!(at(SILK.x - 2, 100).abs() < f32::EPSILON, "on the left nothing");
        assert!(at(FIELD.x + 1, FIELD.y + 1).abs() < f32::EPSILON);
    }

    #[test]
    fn the_grain_is_fixed_and_spread_between_zero_and_one() {
        assert!((grain(3, 4, 5) - grain(3, 4, 5)).abs() < f32::EPSILON);
        let values: Vec<f32> = (0..400).map(|x| grain(x, -7, 9)).collect();
        assert!(values.iter().all(|value| (0.0..1.0).contains(value)));
        let mean = values.iter().sum::<f32>() / 400.0;
        assert!((mean - 0.5).abs() < 0.06, "{mean}");
    }

    impl Mount {
        fn fill_test(&self, rect: Rect, tones: &mut std::collections::BTreeSet<u8>) {
            for y in rect.y..rect.bottom() {
                for x in rect.x..rect.right() {
                    tones.extend(self.at(x, y));
                }
            }
        }
    }
}
