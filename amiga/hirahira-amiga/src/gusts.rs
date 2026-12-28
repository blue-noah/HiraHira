//! The gusts of wind that cross the garden, as on the desktop (`hirahira_game`, `motion.rs`): one
//! every twelve seconds, from the left. The blossom at the top of each column bends, one column after
//! the other, and the plant under it; and something of the season crosses the air
//! ([`crate::petals`]).
//!
//! On the desktop every blossom bends, continuously. Here a bent blossom is its cell redrawn, and the
//! blossom at the top is the one with nothing over it: only that one bends, in [`BENDS`] steps. No
//! image is needed: the blitter draws the flower in strips, each shifted a pixel more than the one
//! below ([`strips`]), so its foot stays where it is and its head leans.

use crate::blitter::FLOWER_SHIFT;
use crate::field::COLUMNS;
#[cfg(test)]
use crate::field::SIDE;

/// How many ticks from a gust to the next, and when the first one comes: a game starts in still air.
const EVERY: u32 = 720;
const FIRST: u32 = 360;
/// How many ticks later the gust reaches the next column: the desktop's 0.16 s.
const DELAY: u32 = 10;
/// How far the top of a blossom leans, in pixels, to the right if positive, from how many ticks after
/// the gust has reached it.
const BENDS: [(u32, i8); 5] = [(0, 2), (20, 4), (90, 2), (115, -1), (140, 0)];
/// The most a blossom leans: the room between a flower and the edge of its cell.
pub const MOST: i8 = 4;
/// How long after a gust something crosses the still air.
const CALM: u32 = 330;

/// How far the top blossom of each column leans, four bits each from the lowest: comparing them all is
/// comparing a long, and with no gust they are zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Leans(u32);

const _: () = assert!(4 * COLUMNS <= 32 && MOST < 8);

impl Leans {
    /// Still air.
    pub const NONE: Self = Self(0);

    /// How far the blossom at the top of column `column` leans.
    #[must_use]
    pub const fn of(self, column: usize) -> i8 {
        #[allow(clippy::cast_possible_truncation, reason = "four bits, with their sign")]
        let lean = ((self.0 >> (4 * column)) << 4) as u8;
        lean.cast_signed() >> 4
    }

    /// The same with column `column`, straight until now, leaning by `lean`.
    #[must_use]
    pub const fn with(self, column: usize, lean: i8) -> Self {
        Self(self.0 | ((lean.cast_unsigned() & 15) as u32) << (4 * column))
    }
}

/// How far the blossoms lean at tick `now`.
#[must_use]
pub fn leans(now: u32) -> Leans {
    let mut leans = Leans::NONE;
    let Some(since) = now.checked_sub(FIRST).map(|since| since % EVERY) else {
        return leans;
    };
    #[allow(clippy::cast_possible_truncation, reason = "six columns")]
    if since >= DELAY * COLUMNS as u32 + BENDS[BENDS.len() - 1].0 {
        return leans;
    }
    let mut start = 0;
    for column in 0..COLUMNS {
        if let Some(since) = since.checked_sub(start) {
            let bend = BENDS.iter().rev().find(|(from, _)| since >= *from);
            leans = leans.with(column, bend.map_or(0, |(_, lean)| *lean));
        }
        start += DELAY;
    }
    leans
}

/// When there is something to do again after tick `now`: at once while a gust blows, otherwise when
/// the next one comes.
#[must_use]
pub fn next(now: u32) -> u32 {
    if leans(now) != Leans::NONE || now < FIRST {
        return now.max(FIRST);
    }
    let since = (now - FIRST) % EVERY;
    if since < 2 * DELAY { now } else { now - since + EVERY }
}

/// When something sets out across the air: how long after a gust has begun, and whether it carries it.
const CROSSINGS: [(u32, bool); 4] = [(0, true), (25, true), (45, true), (CALM, false)];

/// When the first thing crosses the air after tick `now`, and whether a gust carries it.
#[must_use]
pub fn crossing(now: u32) -> (u32, bool) {
    let Some(since) = now.checked_sub(FIRST).map(|since| since % EVERY) else {
        return (FIRST, true);
    };
    let begun = now - since;
    CROSSINGS
        .into_iter()
        .find(|(after, _)| *after > since)
        .map_or((begun + EVERY, true), |(after, gust)| (begun + after, gust))
}

/// The rows of the strips of a flower, from the top, by how far it leans.
const STRIPS: [&[u8]; MOST as usize + 1] = [&[40], &[20, 20], &[13, 13, 14], &[10; 4], &[8; 5]];

/// The rows of each strip of a flower that leans by `lean` pixels, from the top.
#[must_use]
pub const fn strips(lean: i8) -> &'static [u8] {
    let lean = lean.unsigned_abs() as usize;
    STRIPS[if lean < STRIPS.len() { lean } else { 0 }]
}

/// How many pixels strip `strip` of a flower that leans by `lean` is shifted in its cell.
#[must_use]
pub const fn shift(lean: i8, strip: usize) -> u16 {
    #[allow(clippy::cast_possible_truncation, reason = "five strips")]
    let strip = strip as i16;
    let lean = lean as i16;
    FLOWER_SHIFT.wrapping_add_signed(if lean < 0 { lean + strip } else { lean - strip })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(now: u32) -> [i8; COLUMNS] {
        core::array::from_fn(|column| leans(now).of(column))
    }

    #[test]
    fn a_gust_crosses_the_field_from_the_left_and_leaves_it_as_it_was() {
        assert!((0..FIRST).all(|now| leans(now) == Leans::NONE), "still air at the start");
        assert_eq!(all(FIRST), [2, 0, 0, 0, 0, 0]);
        assert_eq!(all(FIRST + 30), [4, 4, 2, 2, 0, 0]);
        assert_eq!(all(FIRST + 80), [4; COLUMNS]);
        assert_eq!(all(FIRST + 120), [-1, 2, 2, 2, 4, 4]);
        assert!((FIRST + 200..FIRST + EVERY).all(|now| leans(now) == Leans::NONE));
        assert!((0..EVERY).all(|now| leans(now + FIRST) == leans(now + FIRST + 5 * EVERY)));
    }

    #[test]
    fn the_strips_of_a_flower_cover_it_and_its_foot_stays_still() {
        for lean in -MOST..=MOST {
            let strips = strips(lean);
            assert_eq!(strips.len(), usize::from(lean.unsigned_abs()) + 1);
            assert_eq!(strips.iter().map(|rows| usize::from(*rows)).sum::<usize>(), SIDE);
            let shifts: Vec<_> = (0..strips.len()).map(|strip| shift(lean, strip)).collect();
            assert_eq!(shifts[0], FLOWER_SHIFT.wrapping_add_signed(lean.into()));
            assert_eq!(shifts[shifts.len() - 1], FLOWER_SHIFT, "the foot");
            assert!(shifts.windows(2).all(|pair| pair[0].abs_diff(pair[1]) == 1));
        }
    }

    #[test]
    fn three_things_cross_with_a_gust_and_one_in_the_calm() {
        let (mut now, mut crossings) = (0, Vec::new());
        while now < FIRST + 2 * EVERY {
            let (at, gust) = crossing(now);
            assert!(at > now);
            crossings.push((at, gust));
            now = at;
        }
        let first = [(FIRST, true), (FIRST + 25, true), (FIRST + 45, true), (FIRST + CALM, false)];
        assert_eq!(crossings[..4], first);
        assert_eq!(crossings[4..8], first.map(|(at, gust)| (at + EVERY, gust)));
    }

    #[test]
    fn nothing_is_asked_of_the_still_air_until_the_next_gust() {
        let mut now = 0;
        let mut seen = Leans::NONE;
        let mut asked = 0;
        for tick in 0..FIRST + 2 * EVERY {
            if tick >= now {
                seen = leans(tick);
                now = next(tick);
                asked += 1;
            }
            assert_eq!(seen, leans(tick), "{tick}");
        }
        assert!(asked < 500, "{asked}");
    }
}
