//! The kakejiku and the ema of the MSX, drawn into the painting: they cost the Z80 nothing.
//!
//! They are the Amiga's (`crate::amiga::mount`) in half the dots, where a line is one dot: the silk
//! of the season with a thread of light, its edge in shadow and the gold hairline around the field,
//! the lacquered rods with gold knobs; the ema's grained wood, its gabled roof with the cord and
//! the bow, the washi paper under the score and the niches of the next pairs. The game writes the
//! title on the wood, the score on the paper and the blossoms in the niches.
//!
//! Under both the painting is in shadow, below and on the right.

use hirahira_garden::Dress;

use super::super::amiga::colour::{lab, mix, rgb_of};
use super::super::amiga::mount::grain;
use super::scene::{CELL, EMA, FIELD, HEIGHT, INK, PAPER, ROD, ROOF, Rect, SILK, WIDTH, WOOD};

type Rgb = [u8; 3];

/// The gold of the hairline and of the knobs.
pub const GOLD: Rgb = [209, 181, 115];
/// The colour of the shadows.
pub const SHADOW: Rgb = [20, 15, 13];
/// How much of it is on the painting next to the mount, and one dot further.
const SHADOWS: [f32; 2] = [0.34, 0.16];
/// The lacquer of the rods, from the light above to the shadow below.
const LACQUER: [Rgb; ROD.0] = [[120, 92, 79], [92, 69, 58], [77, 56, 46], INK];
/// The dark wood of the edges, the roof, and the floor of the niches.
const WOOD_DARK: Rgb = [84, 61, 46];
const TILES: Rgb = [115, 82, 64];
const NICHE: Rgb = [146, 123, 102];
/// The grain of the wood, light and dark.
const GRAIN: [Rgb; 2] = [[212, 195, 170], [181, 160, 135]];
/// The fibres of the paper, in shadow and in the light.
const FIBRES: [Rgb; 2] = [[221, 209, 186], [251, 248, 238]];

/// The paper under the score, and the niches of the next pairs.
pub const LABEL: Rect = Rect { x: EMA.x + 6, y: EMA.y + 26, width: EMA.width - 12, height: 18 };
pub const NICHES: [Rect; 2] = [NICHE_LEFT, Rect { x: NICHE_LEFT.x + 28, ..NICHE_LEFT }];

/// The niche around the first pair, three dots larger on each side.
const NICHE_LEFT: Rect = Rect { x: EMA.x + 17, y: EMA.y + 47, width: CELL + 6, height: 2 * CELL + 6 };

/// What the mount covers, with its colour, and how much of the painting's rest is in shadow.
#[derive(Clone, Debug, PartialEq)]
pub struct Mount {
    pub pixels: Vec<Option<Rgb>>,
    pub shadow: Vec<f32>,
}

impl Mount {
    fn set(&mut self, x: usize, y: usize, colour: Rgb) {
        self.pixels[y * WIDTH + x] = Some(colour);
    }

    /// Paints `rect` with `colour`, from the column and the row inside it.
    fn fill(&mut self, rect: Rect, colour: impl Fn(usize, usize) -> Option<Rgb>) {
        for row in 0..rect.height {
            for column in 0..rect.width {
                if let Some(colour) = colour(column, row) {
                    self.set(rect.x + column, rect.y + row, colour);
                }
            }
        }
    }
}

/// The grain of pixel `(x, y)`, from 0 to 1.
fn fleck(x: usize, y: usize, seed: u32) -> f32 {
    let short = |at| i16::try_from(at).unwrap_or(i16::MAX);
    grain(short(x), short(y), seed)
}

/// Whether `(column, row)` is on the edge of `rect`: above or on the left, and below or on the right.
const fn edges(rect: Rect, column: usize, row: usize) -> (bool, bool) {
    (column == 0 || row == 0, column + 1 == rect.width || row + 1 == rect.height)
}

/// Whether it is one of its corners.
const fn corner(rect: Rect, column: usize, row: usize) -> bool {
    (column == 0 || column + 1 == rect.width) && (row == 0 || row + 1 == rect.height)
}

/// The kakejiku and the ema in the colours of `dress`.
#[must_use]
pub fn mount(dress: &Dress) -> Mount {
    let mut mount = Mount { pixels: vec![None; WIDTH * HEIGHT], shadow: vec![0.0; WIDTH * HEIGHT] };
    scroll(&mut mount, dress);
    ema(&mut mount, dress);
    cast_shadow(&mut mount);
    mount
}

fn scroll(mount: &mut Mount, dress: &Dress) {
    let light = rgb_of(mix(lab(dress.silk), lab(dress.glow), 0.45));
    let shade = rgb_of(mix(lab(dress.silk), lab(SHADOW), 0.2));
    let silk = FIELD.grown(SILK);
    mount.fill(silk, |column, row| {
        Some(if column == 0 || column + 1 == silk.width {
            shade
        } else if row % 4 < 2 {
            light
        } else {
            dress.silk
        })
    });
    let hairline = FIELD.grown(1);
    mount.fill(hairline, |_, _| Some(GOLD));
    for y in FIELD.y..FIELD.y + FIELD.height {
        for x in FIELD.x..FIELD.x + FIELD.width {
            mount.pixels[y * WIDTH + x] = None;
        }
    }
    for y in [silk.y - ROD.0, silk.y + silk.height] {
        let rod = Rect { x: silk.x - ROD.1, y, width: silk.width + 2 * ROD.1, height: ROD.0 };
        mount.fill(rod, |column, row| {
            let from_end = column.min(rod.width - 1 - column);
            match (from_end, row) {
                (0, 0 | 3) => None,
                (0 | 1, 0 | 1) => Some(GOLD),
                (0 | 1, _) => Some(TILES),
                _ => Some(LACQUER[row]),
            }
        });
    }
}

/// How far the roof's slope is below the ridge at `column` of the roof, `width` wide.
const fn slope(column: usize, width: usize) -> usize {
    let half = width / 2;
    let across = if column < half { half - 1 - column } else { column - half };
    across * (ROOF.0 - 3) / half
}

fn ema(mount: &mut Mount, dress: &Dress) {
    mount.fill(EMA, |column, row| {
        let (_, after) = edges(EMA, column, row);
        if row > 0 && corner(EMA, column, row) {
            None
        } else if column == 0 || after {
            Some(WOOD_DARK)
        } else {
            Some(wood(EMA.x + column, EMA.y + row))
        }
    });
    let roof =
        Rect { x: EMA.x - ROOF.1, y: EMA.y - ROOF.0, width: EMA.width + 2 * ROOF.1, height: ROOF.0 + 2 };
    mount.fill(roof, |column, row| {
        let depth = row.checked_sub(slope(column, roof.width))?;
        let under = (ROOF.1..roof.width - ROOF.1).contains(&column);
        match depth {
            0 => Some(TILES),
            1 | 2 => Some(WOOD_DARK),
            3 if under => Some(GRAIN[1]),
            _ if under && row < ROOF.0 => {
                let edge = column == ROOF.1 || column + 1 == roof.width - ROOF.1;
                Some(if edge { WOOD_DARK } else { wood(roof.x + column, roof.y + row) })
            }
            _ => None,
        }
    });
    mount.fill(LABEL, |column, row| {
        let (x, y) = (LABEL.x + column, LABEL.y + row);
        let (before, after) = edges(LABEL, column, row);
        // The fibres are strokes of three dots.
        let strand = fleck(x / 3, y, 6);
        if (before || after) && fleck(x, y, 5) < 0.25 {
            None
        } else if after || strand > 0.94 {
            Some(FIBRES[0])
        } else if strand < 0.06 {
            Some(FIBRES[1])
        } else {
            Some(PAPER)
        }
    });
    for niche in NICHES {
        mount.fill(niche, |column, row| {
            let (before, after) = edges(niche, column, row);
            if corner(niche, column, row) {
                None
            } else if before {
                Some(WOOD_DARK)
            } else if after {
                Some(GRAIN[0])
            } else if column == 1 || row == 1 {
                Some(TILES)
            } else {
                Some(NICHE)
            }
        });
    }
    cord(mount, dress.cord);
}

/// The wood at `(x, y)`: veins almost level that wave.
#[allow(clippy::cast_precision_loss, reason = "dots of the screen")]
fn wood(x: usize, y: usize) -> Rgb {
    let (across, down) = (x as f32, y as f32);
    let vein = ((down + 1.2 * (across / 9.0).sin() + 0.6 * (across / 3.7).sin()) * core::f32::consts::TAU
        / 5.0)
        .sin();
    if vein > 0.85 {
        GRAIN[0]
    } else if vein < -0.88 && fleck(x, y, 3) < 0.7 {
        GRAIN[1]
    } else {
        WOOD
    }
}

/// The cord from the top of the screen to the ridge, and the bow on it.
fn cord(mount: &mut Mount, colour: Rgb) {
    const BOW: [&[u8; 11]; 6] =
        [b".##.....##.", b"#..#.#.#..#", b"#...###...#", b".###.#.###.", b"....#.#....", b"...#...#..."];
    let middle = EMA.x + EMA.width / 2;
    let top = EMA.y - ROOF.0;
    for y in 0..top {
        let spread = (top - y) / 8;
        mount.set(middle - 1 - spread, y, colour);
        mount.set(middle + spread, y, colour);
    }
    for (row, dots) in BOW.iter().enumerate() {
        for (column, _) in dots.iter().enumerate().filter(|(_, dot)| **dot == b'#') {
            mount.set(middle - 6 + column, top - 1 + row, colour);
        }
    }
}

fn cast_shadow(mount: &mut Mount) {
    for (strength, by) in SHADOWS.into_iter().zip(1..) {
        for y in by..HEIGHT {
            for x in by..WIDTH {
                let at = y * WIDTH + x;
                if mount.pixels[at].is_none() && mount.pixels[at - by * WIDTH - by].is_some() {
                    mount.shadow[at] = mount.shadow[at].max(strength);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hirahira_garden::JAPANESE_GARDEN;

    fn spring() -> (Dress, Mount) {
        let dress = JAPANESE_GARDEN.seasons[0].dress;
        (dress, mount(&dress))
    }

    fn at(mount: &Mount, x: usize, y: usize) -> Option<Rgb> {
        mount.pixels[y * WIDTH + x]
    }

    #[test]
    fn the_field_stays_free_in_a_gold_hairline_and_the_season_s_silk() {
        let (dress, mount) = spring();
        assert_eq!(at(&mount, FIELD.x, FIELD.y), None);
        assert_eq!(at(&mount, FIELD.x + FIELD.width - 1, FIELD.y + FIELD.height - 1), None);
        assert_eq!(at(&mount, FIELD.x + FIELD.width, FIELD.y + 9), Some(GOLD));
        let silk: Vec<_> = (0..8).map(|row| at(&mount, FIELD.x - 2, FIELD.y + 20 + row)).collect();
        assert!(silk.contains(&Some(dress.silk)) && silk.iter().any(|dot| *dot != Some(dress.silk)));
    }

    #[test]
    fn the_rods_are_lit_above_and_end_in_gold() {
        let (_, mount) = spring();
        for y in [FIELD.y - SILK - ROD.0, FIELD.y + FIELD.height + SILK] {
            assert_eq!(at(&mount, FIELD.x + 40, y), Some(LACQUER[0]));
            assert_eq!(at(&mount, FIELD.x + 40, y + ROD.0 - 1), Some(INK));
            assert_eq!(at(&mount, FIELD.x - SILK - ROD.1, y), None);
            assert_eq!(at(&mount, FIELD.x - SILK - ROD.1, y + 1), Some(GOLD));
        }
    }

    #[test]
    fn the_ema_has_a_gable_a_paper_and_two_niches() {
        let (dress, mount) = spring();
        let middle = EMA.x + EMA.width / 2;
        assert_eq!(at(&mount, EMA.x - ROOF.1, EMA.y - ROOF.0), None, "above the slope");
        assert_eq!(at(&mount, EMA.x + 20, EMA.y - 1), Some(wood(EMA.x + 20, EMA.y - 1)), "under it, wood");
        assert!((middle..middle + 5).any(|x| at(&mount, x, 0) == Some(dress.cord)));
        assert_eq!(at(&mount, EMA.x, EMA.y + 30), Some(WOOD_DARK));
        assert_eq!(at(&mount, EMA.x, EMA.y + EMA.height - 1), None, "a cut corner");
        for niche in NICHES {
            assert_eq!(at(&mount, niche.x, niche.y + 5), Some(WOOD_DARK));
            assert_eq!(at(&mount, niche.x + niche.width - 1, niche.y + 5), Some(GRAIN[0]));
            assert_eq!(at(&mount, niche.x + 8, niche.y + 8), Some(NICHE));
        }
        let paper = (0..LABEL.width).filter(|&x| at(&mount, LABEL.x + x, LABEL.y + 9) == Some(PAPER)).count();
        assert!(paper * 3 > LABEL.width * 2, "{paper}");
    }

    #[test]
    fn the_shadow_falls_below_and_on_the_right() {
        let (_, mount) = spring();
        let beside = |dx: usize, dy: usize| {
            let at = mount.shadow[(EMA.y + EMA.height + dy) * WIDTH + EMA.x + dx];
            SHADOWS.iter().position(|shadow| (shadow - at).abs() < f32::EPSILON)
        };
        assert_eq!([beside(40, 0), beside(40, 1), beside(40, 2)], [Some(0), Some(1), None]);
        assert_eq!(beside(0, 0), None, "not on the left");
    }
}
