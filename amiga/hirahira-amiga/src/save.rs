//! What the Amiga keeps from one start to the next (ADR 0039): the sound, the pace and the five
//! best seasons, in `HiraHira.sav` next to the executable.
//!
//! A row of the table is a season as everywhere (ADR 0027), from an empty field to a full one, but
//! without initials and in one table: on the Amiga the blossoms are not a choice.

use hirahira_core::{Rules, Speed};

use crate::formats::fingerprint;

/// The bytes of the file: `HHSV`, the version, the sound, the pace, a zero, the scores and the
/// fingerprint of what comes before.
pub const BYTES: usize = 32;
/// The rows of the table.
pub const ROWS: usize = 5;
/// The paces: the ticks a row at the start and at the fastest, and every how many pairs it goes
/// faster by two, those of the desktop's menu: Breeze, Gentle, Steady, Brisk, Storm.
const PACES: [(u16, u16, u16); 5] = [(64, 20, 25), (56, 16, 22), (48, 12, 20), (36, 8, 16), (26, 5, 12)];
const MARK: [u8; 5] = *b"HHSV\x01";

/// The choices and the best seasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Save {
    pub sound: bool,
    /// From 0, Breeze, to 4, Storm.
    pub pace: u8,
    /// From the best; 0 where there is none.
    pub best: [u32; ROWS],
}

impl Default for Save {
    fn default() -> Self {
        Self { sound: true, pace: 2, best: [0; ROWS] }
    }
}

impl Save {
    /// From the file's bytes; none if they are not whole.
    #[must_use]
    #[cfg_attr(target_arch = "m68k", optimize(size))]
    pub fn read(bytes: &[u8; BYTES]) -> Option<Self> {
        let long = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        if bytes[..5] != MARK || long(BYTES - 4) != fingerprint(&bytes[..BYTES - 4]) || bytes[6] > 4 {
            return None;
        }
        Some(Self {
            sound: bytes[5] != 0,
            pace: bytes[6],
            best: core::array::from_fn(|row| long(8 + 4 * row)),
        })
    }

    /// The file's bytes.
    #[must_use]
    #[cfg_attr(target_arch = "m68k", optimize(size))]
    pub fn bytes(&self) -> [u8; BYTES] {
        let mut bytes = [0; BYTES];
        bytes[..5].copy_from_slice(&MARK);
        (bytes[5], bytes[6]) = (u8::from(self.sound), self.pace);
        for (slot, score) in bytes[8..].chunks_exact_mut(4).zip(self.best) {
            slot.copy_from_slice(&score.to_be_bytes());
        }
        let print = fingerprint(&bytes[..BYTES - 4]);
        bytes[BYTES - 4..].copy_from_slice(&print.to_be_bytes());
        bytes
    }

    /// The rules of a game at the chosen pace.
    #[must_use]
    pub fn rules(&self) -> Rules {
        let (start, fastest, every) = PACES[usize::from(self.pace) % PACES.len()];
        let speed = Speed {
            start_ticks_per_row: start,
            fastest_ticks_per_row: fastest,
            faster_by_ticks: 2,
            every_pieces: every,
        };
        Rules { speed, ..Rules::default() }
    }
}

/// The seasons of a game, as they fill the field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seasons {
    /// The score when the season began.
    from: u32,
    pub best: [u32; ROWS],
}

impl Seasons {
    /// A game that starts with the table `best`.
    #[must_use]
    pub const fn new(best: [u32; ROWS]) -> Self {
        Self { from: 0, best }
    }

    /// The field is full with the game's score at `score`: the season enters the table, below those
    /// with the same points, if it has any and is good enough.
    #[cfg_attr(target_arch = "m68k", optimize(size))]
    pub fn over(&mut self, score: u32) {
        let points = score.saturating_sub(self.from);
        self.from = score;
        let Some(row) = self.best.iter().position(|&other| points > other) else {
            return;
        };
        self.best.copy_within(row..ROWS - 1, row + 1);
        self.best[row] = points;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_and_a_damaged_file_is_not() {
        let save = Save { sound: false, pace: 4, best: [70_000, 300, 20, 0, 0] };
        let bytes = save.bytes();
        assert_eq!(Save::read(&bytes), Some(save));
        for at in 0..BYTES {
            let mut damaged = bytes;
            damaged[at] ^= 1;
            assert_eq!(Save::read(&damaged), None, "byte {at}");
        }
        assert_eq!(Save::read(&[0; BYTES]), None);
    }

    #[test]
    fn the_default_pace_is_the_core_s() {
        assert_eq!(Save::default().rules(), Rules::default());
        for pace in 0..5 {
            assert_eq!(Save { pace, ..Save::default() }.rules().validate(), Ok(()));
        }
    }

    #[test]
    fn a_season_counts_from_the_last_full_field() {
        let mut seasons = Seasons::new([500, 100, 0, 0, 0]);
        seasons.over(100);
        seasons.over(700);
        seasons.over(700);
        assert_eq!(seasons.best, [600, 500, 100, 100, 0]);
        for score in 1..4 {
            seasons.over(700 + 1000 * score);
        }
        assert_eq!(seasons.best, [1000, 1000, 1000, 600, 500]);
    }
}
