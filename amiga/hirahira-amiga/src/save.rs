//! What the Amiga keeps from one start to the next (ADR 0039): the sound, the pace and the five
//! best seasons, in `HiraHira.sav` next to the executable.
//!
//! A row of the table is a season as everywhere (ADR 0027), from an empty field to a full one, but
//! without initials and in one table: on the Amiga the blossoms are not a choice.

use hirahira_core::{Pace, Rules};
use hirahira_garden::Date;

use crate::formats::fingerprint;

/// The bytes of the file: `HHSV`, the version, the sound, the pace, a zero, the scores, then the day
/// of the last of today's gardens (ADR 0040), its year in two bytes, its month and its day, with the
/// scores of that day, and the fingerprint of what comes before.
pub const BYTES: usize = 56;
/// The bytes of version 1, which had no day: it is still read.
const FORMER: usize = 32;
/// The rows of the table.
pub const ROWS: usize = 5;
/// The kinds of blossoms: the desktop's choice when it starts, which here is not a choice.
const BLOSSOMS: u8 = 4;
const MARK: [u8; 5] = *b"HHSV\x02";
const FORMER_MARK: [u8; 5] = *b"HHSV\x01";

/// The best gardens of one day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Garden {
    /// The day of the last garden played, if any was.
    pub day: Option<Date>,
    /// From the best; 0 where there is none.
    pub best: [u32; ROWS],
}

impl Garden {
    /// The table of day `day`: this one, or an empty one if it is of another day.
    #[must_use]
    pub fn of(&self, day: Date) -> [u32; ROWS] {
        if self.day == Some(day) { self.best } else { [0; ROWS] }
    }

    /// Day `day` has now table `best`. A garden without a score leaves the table of the day before:
    /// without a clock, a date said wrong and left at once would cost the scores of the right one.
    pub const fn keep(&mut self, day: Date, best: [u32; ROWS]) {
        if best[0] > 0 {
            *self = Self { day: Some(day), best };
        }
    }
}

/// The choices and the best seasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Save {
    pub sound: bool,
    /// From 0, Breeze, to 4, Storm.
    pub pace: u8,
    /// From the best; 0 where there is none.
    pub best: [u32; ROWS],
    pub garden: Garden,
}

impl Default for Save {
    fn default() -> Self {
        Self { sound: true, pace: 2, best: [0; ROWS], garden: Garden { day: None, best: [0; ROWS] } }
    }
}

impl Save {
    /// From the file's bytes; none if they are not whole.
    #[must_use]
    #[cfg_attr(target_arch = "m68k", optimize(size))]
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let long = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let dated = match (*bytes.first_chunk()?, bytes.len()) {
            (MARK, BYTES) => true,
            (FORMER_MARK, FORMER) => false,
            _ => return None,
        };
        let end = bytes.len() - 4;
        if long(end) != fingerprint(&bytes[..end]) || bytes[6] > 4 {
            return None;
        }
        let table = |at: usize| core::array::from_fn(|row| long(at + 4 * row));
        let garden = if dated {
            let year = i32::from(u16::from_be_bytes([bytes[28], bytes[29]]));
            let day = Date { year, month: bytes[30], day: bytes[31] };
            Garden { day: (year != 0).then_some(day), best: table(32) }
        } else {
            Garden::default()
        };
        Some(Self { sound: bytes[5] != 0, pace: bytes[6], best: table(8), garden })
    }

    /// The file's bytes.
    #[must_use]
    #[cfg_attr(target_arch = "m68k", optimize(size))]
    pub fn bytes(&self) -> [u8; BYTES] {
        let mut bytes = [0; BYTES];
        bytes[..5].copy_from_slice(&MARK);
        (bytes[5], bytes[6]) = (u8::from(self.sound), self.pace);
        if let Some(Date { year, month, day }) = self.garden.day {
            bytes[28..30].copy_from_slice(&u16::try_from(year).unwrap_or(0).to_be_bytes());
            (bytes[30], bytes[31]) = (month, day);
        }
        for (at, table) in [(8, self.best), (32, self.garden.best)] {
            for (row, score) in table.iter().enumerate() {
                bytes[at + 4 * row..at + 4 * row + 4].copy_from_slice(&score.to_be_bytes());
            }
        }
        let print = fingerprint(&bytes[..BYTES - 4]);
        bytes[BYTES - 4..].copy_from_slice(&print.to_be_bytes());
        bytes
    }

    /// The rules of a game at the chosen pace: those of the endless game on every machine.
    #[must_use]
    pub fn rules(&self) -> Rules {
        Rules::endless(BLOSSOMS, Pace::ALL[usize::from(self.pace) % Pace::ALL.len()])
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
        let garden = Garden { day: Some(Date { year: 2027, month: 2, day: 3 }), best: [9000, 8, 0, 0, 0] };
        let save = Save { sound: false, pace: 4, best: [70_000, 300, 20, 0, 0], garden };
        let bytes = save.bytes();
        assert_eq!(Save::read(&bytes), Some(save));
        for at in 0..BYTES {
            let mut damaged = bytes;
            damaged[at] ^= 1;
            assert_eq!(Save::read(&damaged), None, "byte {at}");
        }
        for length in [0, 4, FORMER, BYTES - 1] {
            assert_eq!(Save::read(&bytes[..length]), None, "{length} bytes");
        }
        assert_eq!(Save::read(&[0; BYTES]), None);
        assert_eq!(Save::read(&Save::default().bytes()), Some(Save::default()));
    }

    #[test]
    fn a_file_from_before_todays_garden_is_still_read() {
        let mut bytes = [0; FORMER];
        bytes[..8].copy_from_slice(b"HHSV\x01\x01\x03\0");
        bytes[8..12].copy_from_slice(&1234_u32.to_be_bytes());
        let print = fingerprint(&bytes[..FORMER - 4]);
        bytes[FORMER - 4..].copy_from_slice(&print.to_be_bytes());
        let best = [1234, 0, 0, 0, 0];
        assert_eq!(Save::read(&bytes), Some(Save { pace: 3, best, ..Save::default() }));
    }

    #[test]
    fn the_table_of_another_day_is_empty() {
        let day = Date { year: 2027, month: 2, day: 3 };
        let garden = Garden { day: Some(day), best: [9, 8, 7, 6, 5] };
        assert_eq!(garden.of(day), garden.best);
        assert_eq!(garden.of(Date { day: 4, ..day }), [0; ROWS]);
    }

    #[test]
    fn a_garden_without_a_score_does_not_take_the_place_of_another_day() {
        let day = Date { year: 2027, month: 2, day: 3 };
        let kept = Garden { day: Some(day), best: [9, 8, 7, 6, 5] };
        let mut garden = kept;
        garden.keep(Date { day: 4, ..day }, [0; ROWS]);
        assert_eq!(garden, kept);
        garden.keep(Date { day: 4, ..day }, [1, 0, 0, 0, 0]);
        assert_eq!((garden.of(Date { day: 4, ..day })[0], garden.of(day)[0]), (1, 0));
    }

    #[test]
    fn the_rules_are_those_of_the_desktop_at_every_pace() {
        for (level, pace) in (0..).zip(Pace::ALL) {
            let desktop = hirahira_game::Settings { pace, ..Default::default() }.rules();
            assert_eq!(Save { pace: level, ..Save::default() }.rules(), desktop);
            assert_eq!(desktop.validate(), Ok(()));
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
