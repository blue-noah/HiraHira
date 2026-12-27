//! What crosses the air of the picture, by season: cherry petals, golden specks, red leaves, snow.
//!
//! The flights are worked out here and not on the Z80: a bank a season has the sprites of [`STEPS`] steps,
//! [`FLYING`] a step, as the V9968's table wants them. The game copies the next step every few frames
//! (`Sprites::drift`), and after the last one the first follows without a jump. Another bank has the
//! entrance ([`entrance`]), which comes once, before the flights, when a season begins.
//!
//! The drawings are the petals of the season's blossoms, the white one's for the snow, and the pollen ([`super::sprites`]):
//! the season's colours are already in the palette.

use std::f64::consts::TAU;

use super::scene::{EMA, HEIGHT, WIDTH};
use super::sprites::{FIRST_PETAL, FIRST_SET, PETAL_SET, POLLEN_TILE, TURNS};

/// How many fly at a time, at most.
pub const FLYING: usize = 8;
/// The steps of a season's flights: 17 seconds, at 15 a second.
pub const STEPS: usize = 256;
/// The bytes of a sprite, and of a season: a bank.
const SPRITE: usize = 8;
pub const BYTES: usize = STEPS * FLYING * SPRITE;
/// The room around the picture, in pixels, in which each goes from an edge to the other: the more it is, the
/// faster the flight.
const MARGINS: [f64; FLYING] = [16.0, 28.0, 20.0, 40.0, 24.0, 34.0, 18.0, 30.0];
/// Where each starts, across and down: apart, so that none sways with another.
const FROM: [(f64, f64); FLYING] = [
    (0.10, 0.15),
    (0.62, 0.70),
    (0.36, 0.45),
    (0.86, 0.92),
    (0.49, 0.05),
    (0.22, 0.58),
    (0.74, 0.31),
    (0.97, 0.80),
];
/// The tablet with the score and the next pairs, a little larger: left, top, right and bottom. The flights go
/// behind it, and fade as they come near, a quarter every [`FADE`] pixels.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "inside the picture")]
const TABLET: [i16; 4] =
    [EMA.x as i16 - 2, EMA.y as i16 - 8, (EMA.x + EMA.width) as i16 + 2, (EMA.y + EMA.height) as i16 + 2];
const FADE: i16 = 3;
/// The high bits of a coordinate below zero, and of a Y below the screen: no Y in sight may end the list.
const NEGATIVE: u8 = 3;
const BELOW: u8 = 1;

/// How the air of a season moves. A flight goes through the picture a whole number of times, so the last
/// step leads to the first.
struct Air {
    /// The first tile, its turns and its palette set, for the flights in turn.
    looks: [(usize, usize, usize); 2],
    /// The side of each, in pixels, and how many times it crosses the picture, to the right and down.
    flights: &'static [(u8, f64, f64)],
    /// How far they sway, in pixels, and how many times over all the steps.
    sway: (f64, f64),
    /// The steps between two turns.
    turn: usize,
    /// How much of the background shows through, in quarters.
    clear: u8,
}

/// The petals of the season's yellow, red, white and pink blossoms.
const YELLOW: (usize, usize, usize) = (FIRST_PETAL, TURNS, FIRST_SET);
const RED: (usize, usize, usize) = (FIRST_PETAL + 2 * TURNS, TURNS, FIRST_SET + 2);
const WHITE: (usize, usize, usize) = (FIRST_PETAL + 3 * TURNS, TURNS, FIRST_SET + 3);
const PINK: (usize, usize, usize) = (FIRST_PETAL + 4 * TURNS, TURNS, FIRST_SET + 4);
const POLLEN: (usize, usize, usize) = (POLLEN_TILE, 1, PETAL_SET);

/// Spring, summer, autumn and winter.
const AIRS: [Air; 4] = [
    Air {
        looks: [PINK, PINK],
        flights: &[(8, 1.0, 1.0), (6, 1.0, 1.0), (7, 1.0, 1.0), (6, 1.0, 1.0), (8, 1.0, 1.0), (6, 1.0, 1.0)],
        sway: (7.0, 5.0),
        turn: 5,
        clear: 0,
    },
    Air {
        looks: [POLLEN, POLLEN],
        flights: &[
            (4, 0.0, -1.0),
            (5, 1.0, 0.0),
            (4, 1.0, 0.0),
            (3, 0.0, -1.0),
            (5, 1.0, 0.0),
            (4, 1.0, -1.0),
        ],
        sway: (8.0, 3.0),
        turn: 1,
        clear: 1,
    },
    Air {
        looks: [RED, YELLOW],
        flights: &[(10, 1.0, 1.0), (9, 1.0, 1.0), (8, 1.0, 1.0), (10, 1.0, 1.0), (9, 0.0, 1.0)],
        sway: (12.0, 4.0),
        turn: 4,
        clear: 0,
    },
    Air {
        looks: [WHITE, WHITE],
        flights: &[
            (7, 1.0, 1.0),
            (6, 0.0, 1.0),
            (5, 0.0, 1.0),
            (7, 0.0, 1.0),
            (6, 1.0, 1.0),
            (7, 0.0, 1.0),
            (5, 0.0, 1.0),
            (6, 0.0, 1.0),
        ],
        sway: (6.0, 3.0),
        turn: 12,
        clear: 0,
    },
];

/// The sprites of season `season`, step after step.
#[must_use]
pub fn flights(season: usize) -> Vec<u8> {
    let air = &AIRS[season % AIRS.len()];
    (0..STEPS).flat_map(|step| (0..FLYING).flat_map(move |one| sprite(air, one, step))).collect()
}

/// The sprites of season `season` as it begins, from an empty air: each flight is hidden until it comes in
/// from an edge, or from behind the tablet. The last step leads to the first of [`flights`].
#[must_use]
pub fn entrance(season: usize) -> Vec<u8> {
    let mut sprites = flights(season);
    let mut inside = [true; FLYING];
    for step in sprites.chunks_mut(FLYING * SPRITE) {
        for (sprite, inside) in step.chunks_mut(SPRITE).zip(&mut inside) {
            *inside &= sprite[1] != BELOW;
            if *inside {
                sprite.fill(0);
                sprite[1] = BELOW;
            }
        }
    }
    sprites
}

/// Flight `one` at step `step`.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "steps, tiles and places around the picture; a place below zero has its high bits apart"
)]
fn sprite(air: &Air, one: usize, step: usize) -> [u8; SPRITE] {
    const HIDDEN: [u8; SPRITE] = [0, BELOW, 0, 0, 0, 0, 0, 0];
    let Some(&(side, right, down)) = air.flights.get(one) else { return HIDDEN };
    let along = step as f64 / STEPS as f64;
    let (margin, (from_x, from_y)) = (MARGINS[one], FROM[one]);
    let (wide, times) = air.sway;
    let sway = wide * (TAU * (times * along + from_x)).sin();
    // Those that neither fall nor rise float.
    let float = if down == 0.0 { 2.0 * wide * (TAU * (along + from_y)).sin() } else { 0.0 };
    let through = |from: f64, crossings: f64, side: usize| {
        (from + crossings * along).rem_euclid(1.0) * (side as f64 + 2.0 * margin) - margin
    };
    let x = (through(from_x, right, WIDTH) + sway).round() as i16;
    let y = (through(from_y, down, HEIGHT) + float).round() as i16;
    if x <= -i16::from(side) || x >= WIDTH as i16 || y >= HEIGHT as i16 {
        return HIDDEN;
    }
    // How far it is from the tablet, on the side where it is farther.
    let [left, top, right, bottom] = TABLET;
    let wide = i16::from(side);
    let away = (left - x - wide).max(x - right).max(top - y - wide).max(y - bottom);
    if away <= 0 {
        return HIDDEN;
    }
    let clear = air.clear.max(4 - (away.min(4 * FADE) + FADE - 1).div_euclid(FADE) as u8);
    let (tile, turns, set) = air.looks[one % 2];
    let high = |at: i16| if at < 0 { NEGATIVE } else { 0 };
    let tile = tile + (step / air.turn + one) % turns;
    [y as u8, high(y), side, clear << 6 | set as u8, x as u8, high(x), side, tile as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a sprite is; none if it is hidden.
    fn at(sprite: &[u8]) -> Option<(i16, i16)> {
        let whole = |low: u8, high: u8| if high == NEGATIVE { i16::from(low) - 256 } else { i16::from(low) };
        (sprite[1] != BELOW).then(|| (whole(sprite[4], sprite[5]), whole(sprite[0], sprite[1])))
    }

    #[test]
    fn a_season_fills_a_bank_and_no_sprite_ends_the_list() {
        for season in 0..4 {
            let flights = flights(season);
            assert_eq!(flights.len(), 0x4000);
            assert!(flights.chunks(SPRITE).all(|sprite| (sprite[0], sprite[1]) != (216, 0)));
            assert!(flights.chunks(SPRITE).filter_map(at).all(|(x, y)| x < 256 && y < 212));
        }
    }

    #[test]
    fn they_move_a_little_at_a_time_and_the_last_step_leads_to_the_first() {
        for season in 0..4 {
            let flights = flights(season);
            let steps: Vec<&[u8]> = flights.chunks(FLYING * SPRITE).collect();
            for step in 0..STEPS {
                let (now, next) = (steps[step], steps[(step + 1) % STEPS]);
                for (one, other) in now.chunks(SPRITE).zip(next.chunks(SPRITE)) {
                    if let (Some(one), Some(other)) = (at(one), at(other)) {
                        let far = (one.0 - other.0).abs().max((one.1 - other.1).abs());
                        assert!(far <= 3, "season {season}, step {step}: {one:?} to {other:?}");
                    }
                }
            }
        }
    }

    /// Over a season, what comes and goes does it at an edge of the picture, or faded beside the tablet.
    #[test]
    fn nothing_appears_all_at_once_and_nothing_covers_the_tablet() {
        let [left, top, right, bottom] = TABLET;
        for season in 0..4 {
            let flights = flights(season);
            let steps: Vec<&[u8]> = flights.chunks(FLYING * SPRITE).collect();
            for step in 0..STEPS {
                let (now, next) = (steps[step], steps[(step + 1) % STEPS]);
                for (one, other) in now.chunks(SPRITE).zip(next.chunks(SPRITE)) {
                    let side = i16::from(one[2]);
                    if let Some((x, y)) = at(one) {
                        assert!(x + side <= left || x >= right || y + side <= top || y >= bottom);
                    }
                    let shown = if at(one).is_some() { one } else { other };
                    if at(one).is_some() == at(other).is_some() {
                        assert!(at(one).is_none() || (one[3] >> 6).abs_diff(other[3] >> 6) <= 1);
                        continue;
                    }
                    let ((x, y), side) = (at(shown).unwrap(), i16::from(shown[2]));
                    let edge = x <= 3 - side || x >= 253 || y <= 3 - side || y >= 209;
                    assert!(edge || shown[3] >> 6 >= 2, "season {season}, step {step}: {shown:?}");
                }
            }
        }
    }

    #[test]
    fn a_season_begins_with_nothing_in_the_air_and_ends_with_all_that_flies() {
        for season in 0..4 {
            let (entrance, flights) = (entrance(season), flights(season));
            let step = FLYING * SPRITE;
            assert_eq!(entrance.len(), flights.len());
            assert!(entrance[..step].chunks(SPRITE).all(|one| at(one).is_none()));
            assert_eq!(entrance[(STEPS - 1) * step..], flights[(STEPS - 1) * step..]);
            for (one, other) in entrance.chunks(SPRITE).zip(flights.chunks(SPRITE)) {
                assert!(at(one).is_none() || one == other);
            }
        }
    }

    #[test]
    fn there_is_always_something_in_the_air() {
        for season in 0..4 {
            for (step, sprites) in flights(season).chunks(FLYING * SPRITE).enumerate() {
                assert!(sprites.chunks(SPRITE).any(|one| at(one).is_some()), "season {season}, step {step}");
            }
        }
    }
}
