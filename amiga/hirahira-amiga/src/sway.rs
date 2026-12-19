//! The sway and the lean of the falling pair, as on the desktop (`hirahira_game`, `presenter.rs`),
//! with the frames of the second disk ([`crate::formats::Sway`]).
//!
//! **The angle.** On the desktop each flower of the pair swings like a leaf, by `FALL_SWING`,
//! 0.11 rad, at 0.8 Hz, the satellite `SATELLITE_PHASE`, 1.9 rad, behind the pivot; and the
//! pair leans towards where it moves, by `LEAN`, 0.04 rad per cell per second of the spring that
//! follows the shift, up to `MAX_LEAN`, 0.35 rad. Here the same, in fixed point, in tenths of a
//! degree, with the sine of [`crate::motion`]: [`angle`]. The frames turn clockwise for a positive
//! angle, the desktop's rotation anticlockwise: the sign is the other way round.
//!
//! **The frames.** The angle is shown with the nearest frame among those ready ([`nearest`]): the
//! open flower, at 0°, and the sway frames already unpacked. Only the open flower sways: the bud
//! while the pair is born and the frames turned by 30° and 60° while it turns stay as they are.
//!
//! **What is unpacked.** The sway frames of a season are 84, 113 KB unpacked: the game keeps those
//! of four kinds of flower, the two of the falling pair and the two of the next one, which the ema
//! already shows ([`Slots`]). They are unpacked one at a time, ahead, in the fields that have room,
//! the small angles first: those of the swing alone before those of the lean.

use crate::motion::{TURN, sine};

/// The swing, 0.11 rad, in tenths of a degree.
pub const SWING: i32 = 63;
/// The fifths of a tick of a swing: 0.8 Hz at 60 ticks a second, 75 ticks.
pub const PERIOD: u32 = 375;
/// The satellite's phase behind the pivot, 1.9 rad, in [`TURN`]ths of a turn.
pub const SATELLITE_PHASE: i32 = 310;
/// The velocity of the shift, in 1/256 of a pixel per second, that leans the pair by a tenth of
/// a degree: 0.04 rad per cell of 48 pixels per second is 1/536 of a tenth per unit.
pub const LEAN_DIVISOR: i32 = 536;
/// The most lean, 0.35 rad, in tenths of a degree.
pub const MAX_LEAN: i32 = 201;

/// The swing of a flower `fifths` fifths of a tick from the start, the satellite's if
/// `satellite`, in tenths of a degree, clockwise.
#[must_use]
pub fn swing(fifths: u32, satellite: bool) -> i32 {
    let phase = i32::try_from(fifths % PERIOD).unwrap_or(0) * TURN / PERIOD.cast_signed();
    let phase = phase + if satellite { SATELLITE_PHASE } else { 0 };
    -SWING * sine(phase) / 16_384
}

/// The lean of the pair while the spring of the shift moves at `velocity`, in 1/256 of a pixel per
/// second, rightwards if positive: in tenths of a degree, clockwise, towards where it moves.
#[must_use]
pub fn lean(velocity: i32) -> i32 {
    (velocity / LEAN_DIVISOR).clamp(-MAX_LEAN, MAX_LEAN)
}

/// The angle of a flower of the pair: the lean and its swing.
#[must_use]
pub fn angle(fifths: u32, velocity: i32, satellite: bool) -> i16 {
    i16::try_from(lean(velocity) + swing(fifths, satellite)).unwrap_or(0)
}

/// Among `angles`, in degrees, the one nearest to `tenths`, a tenth of a degree, of those in
/// `ready`, a bit per angle: none if the open flower, at 0°, is nearer, or as near.
#[must_use]
pub fn nearest(tenths: i16, angles: &[i16], ready: u16) -> Option<usize> {
    let mut best = (i32::from(tenths).abs(), None);
    for (index, &angle) in angles.iter().enumerate().take(MOST) {
        let distance = (i32::from(angle) * 10 - i32::from(tenths)).abs();
        if ready >> index & 1 == 1 && distance < best.0 {
            best = (distance, Some(index));
        }
    }
    best.1
}

/// The most angles of a kind of flower: a bit each.
pub const MOST: usize = 16;

/// The kinds of flower whose sway frames are kept unpacked.
pub const KINDS: usize = 4;

/// Which kind of flower has its sway frames in each of the [`KINDS`] places, and which of them are
/// unpacked, a bit per angle. The kinds are fewer than 8: a set of kinds is a byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slots {
    kinds: [u8; KINDS],
    ready: [u16; KINDS],
}

impl Default for Slots {
    fn default() -> Self {
        Self::NEW
    }
}

/// No kind in a place.
const NONE: u8 = u8::MAX;

/// The set of the kinds in `wanted`, a bit each.
fn set(wanted: [Option<u8>; KINDS]) -> u32 {
    wanted.iter().flatten().fold(0, |set, kind| set | 1 << (kind & 31))
}

impl Slots {
    /// Empty places.
    pub const NEW: Self = Self { kinds: [NONE; KINDS], ready: [0; KINDS] };

    /// Keeps the places of the kinds in `wanted` and gives the others, emptied, to the wanted kinds
    /// that have none.
    #[inline(never)]
    pub fn assign(&mut self, wanted: [Option<u8>; KINDS]) {
        let wanted_set = set(wanted);
        let mut held = 0_u32;
        let mut free = 0_u32;
        for (slot, &kind) in self.kinds.iter().enumerate() {
            if kind != NONE && wanted_set >> (kind & 31) & 1 == 1 {
                held |= 1 << kind;
            } else {
                free |= 1 << slot;
            }
        }
        let mut missing = wanted_set & !held;
        while missing != 0 && free != 0 {
            let kind = missing.trailing_zeros();
            let slot = free.trailing_zeros() as usize;
            missing &= missing - 1;
            free &= free - 1;
            self.kinds[slot] = u8::try_from(kind).unwrap_or(NONE);
            self.ready[slot] = 0;
        }
    }

    /// The place of kind `kind`, if it has one.
    #[must_use]
    pub fn slot(&self, kind: u8) -> Option<usize> {
        self.kinds.iter().position(|held| *held == kind && kind != NONE)
    }

    /// The angles of kind `kind` that are unpacked, a bit each.
    #[must_use]
    pub fn ready(&self, kind: u8) -> u16 {
        self.slot(kind).map_or(0, |slot| self.ready[slot])
    }

    /// The next frame to unpack: of the kinds in `wanted`, the first two before the last two, the
    /// first angle in `order` that is not unpacked, for one kind and then the other; its place and
    /// its kind.
    #[must_use]
    #[inline(never)]
    pub fn next(&self, wanted: [Option<u8>; KINDS], order: &[usize]) -> Option<(usize, u8, usize)> {
        for pair in wanted.chunks(2) {
            for &angle in order {
                for kind in pair.iter().flatten() {
                    let Some(slot) = self.slot(*kind) else {
                        continue;
                    };
                    if self.ready[slot] >> (angle % MOST) & 1 == 0 {
                        return Some((slot, *kind, angle));
                    }
                }
            }
        }
        None
    }

    /// Angle `angle` of place `slot` is unpacked.
    pub fn done(&mut self, slot: usize, angle: usize) {
        if let Some(ready) = self.ready.get_mut(slot) {
            *ready |= 1 << (angle % MOST);
        }
    }
}

/// The order in which to unpack `angles`, in degrees, into `order`: the smallest first, and for
/// the same size the one turned anticlockwise first. How many there are.
#[inline(never)]
pub fn order(angles: &[i16], order: &mut [usize; MOST]) -> usize {
    let count = angles.len().min(MOST);
    for (slot, index) in order.iter_mut().zip(0..) {
        *slot = index;
    }
    order[..count].sort_unstable_by_key(|&index| (angles[index].unsigned_abs(), angles[index]));
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANGLES: [i16; 12] = [-25, -20, -15, -10, -6, -3, 3, 6, 10, 15, 20, 25];

    #[test]
    fn the_pair_swings_by_six_degrees_at_four_fifths_of_a_hertz() {
        let swings: Vec<i32> = (0..PERIOD).map(|fifths| swing(fifths, false)).collect();
        assert_eq!((swing(0, false), swing(PERIOD, false)), (0, 0), "one period");
        // A quarter of 375 fifths is not whole: the top of the swing is a tenth short.
        assert_eq!(*swings.iter().min().unwrap(), -SWING, "a quarter in, anticlockwise");
        assert_eq!(*swings.iter().max().unwrap(), SWING - 1);
        assert_eq!(swing(PERIOD / 4, false), -SWING + 1);
        // The satellite is 1.9 rad behind: at the start it is near the top of its swing.
        let satellite = swing(0, true);
        assert!((-63..=-58).contains(&satellite), "{satellite}");
    }

    #[test]
    fn the_pair_leans_towards_where_it_moves_up_to_twenty_degrees() {
        assert_eq!(lean(0), 0);
        // One cell per second rightwards: 0.04 rad, 2.3°, clockwise.
        assert_eq!(lean(48 * 256), 22);
        assert_eq!(lean(-48 * 256), -22);
        assert_eq!((lean(i32::MAX), lean(i32::MIN)), (MAX_LEAN, -MAX_LEAN));
        assert_eq!(angle(PERIOD / 4, 48 * 256, false), 22 - 62);
    }

    #[test]
    fn the_nearest_ready_frame_or_the_open_flower() {
        let all = 0x0FFF;
        assert_eq!(nearest(0, &ANGLES, all), None);
        assert_eq!(nearest(14, &ANGLES, all), None, "1.4° is nearer 0°");
        assert_eq!(nearest(15, &ANGLES, all), None, "half way stays open");
        assert_eq!(nearest(16, &ANGLES, all), Some(6));
        assert_eq!(nearest(-47, &ANGLES, all), Some(4), "-4.7° is nearer -6°");
        assert_eq!(nearest(-263, &ANGLES, all), Some(0));
        assert_eq!(nearest(80, &ANGLES, all), Some(7), "8° between 6° and 10°: 6°");
        assert_eq!(nearest(-80, &ANGLES, 1 << 5), Some(5), "only -3° ready");
        assert_eq!(nearest(80, &ANGLES, 1 << 5), None, "-3° is farther than 0°");
        assert_eq!(nearest(80, &ANGLES, 0), None);
    }

    #[test]
    fn the_small_angles_come_first() {
        let mut order = [0; 16];
        assert_eq!(super::order(&ANGLES, &mut order), 12);
        assert_eq!(order[..12], [5, 6, 4, 7, 3, 8, 2, 9, 1, 10, 0, 11]);
    }

    #[test]
    fn the_places_follow_the_kinds_of_the_pair_and_of_the_next_one() {
        let mut slots = Slots::NEW;
        let mut order = [0; MOST];
        let count = super::order(&ANGLES, &mut order);
        let order = &order[..count];
        let wanted = [Some(2), Some(2), Some(5), Some(1)];
        slots.assign(wanted);
        // In order of kind, in the free places.
        assert_eq!(
            (slots.slot(1), slots.slot(2), slots.slot(5), slots.slot(4)),
            (Some(0), Some(1), Some(2), None)
        );
        assert_eq!(slots.slot(NONE), None);
        assert_eq!(slots.next(wanted, order), Some((1, 2, 5)), "the pivot first, the smallest angle");
        slots.done(1, 5);
        assert_eq!(slots.next([Some(2), Some(1), None, None], order), Some((0, 1, 5)), "then the satellite");
        for angle in order {
            slots.done(1, *angle);
        }
        slots.done(9, 0);
        assert_eq!(slots.ready(2), 0x0FFF);
        assert_eq!(slots.ready(4), 0);
        assert_eq!(slots.next([Some(2), None, Some(5), None], order), Some((2, 5, 5)), "the next kind");
        slots.done(2, 5);
        // The pair lands: 5 and 1 fall, 3 and 4 come next; 2 gives its place up.
        slots.assign([Some(5), Some(1), Some(3), Some(4)]);
        assert_eq!((slots.slot(5), slots.slot(1)), (Some(2), Some(0)), "they keep their places");
        assert_eq!((slots.slot(3), slots.slot(4), slots.slot(2)), (Some(1), Some(3), None));
        assert_eq!((slots.ready(5), slots.ready(3)), (1 << 5, 0), "a new kind starts empty");
        let mut full = Slots::NEW;
        full.assign([Some(0), Some(1), Some(2), Some(3)]);
        full.assign([Some(0), Some(1), Some(2), Some(3)]);
        assert_eq!(full.slot(3), Some(3));
        assert_eq!(Slots::default(), Slots::NEW);
        let mut done = Slots::NEW;
        done.assign([Some(0), None, None, None]);
        for angle in 0..12 {
            done.done(0, angle);
        }
        assert_eq!(
            done.next([Some(0), Some(6), None, None], order),
            None,
            "all unpacked, and 6 has no place"
        );
    }
}
