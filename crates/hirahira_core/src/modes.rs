//! The rules of the games that are played, on every machine: the endless one, with the player's
//! settings, and today's garden (ADR 0040–0042).

use crate::rules::{Rules, Seasons, Speed, Varieties};
use crate::variety::Variety;

/// How quickly the pairs come down: five levels, from the breeze to the storm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pace {
    /// The slowest.
    Breeze,
    /// Slow.
    Gentle,
    /// The usual speed.
    #[default]
    Steady,
    /// Fast.
    Brisk,
    /// The fastest.
    Storm,
}

impl Pace {
    /// All the levels, from the slowest.
    pub const ALL: [Self; 5] = [Self::Breeze, Self::Gentle, Self::Steady, Self::Brisk, Self::Storm];

    /// The level, from 1 to 5.
    #[must_use]
    pub const fn level(self) -> u8 {
        self as u8 + 1
    }

    /// The level `level`, from 1 to 5.
    #[must_use]
    pub fn from_level(level: u8) -> Option<Self> {
        Self::ALL.get(usize::from(level.checked_sub(1)?)).copied()
    }

    /// The English name of the level, as the menu writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Breeze => "Breeze",
            Self::Gentle => "Gentle",
            Self::Steady => "Steady",
            Self::Brisk => "Brisk",
            Self::Storm => "Storm",
        }
    }

    /// The level after this one; after the storm it goes back to the breeze.
    #[must_use]
    pub fn next(self) -> Self {
        Self::from_level(self.level() % 5 + 1).unwrap_or_default()
    }

    /// The automatic fall of this level: starting speed, top speed and acceleration.
    #[must_use]
    pub const fn speed(self) -> Speed {
        let (start, fastest, every) = match self {
            Self::Breeze => (64, 20, 25),
            Self::Gentle => (56, 16, 22),
            Self::Steady => (48, 12, 20),
            Self::Brisk => (36, 8, 16),
            Self::Storm => (26, 5, 12),
        };
        Speed {
            start_ticks_per_row: start,
            fastest_ticks_per_row: fastest,
            faster_by_ticks: 2,
            every_pieces: every,
        }
    }
}

/// The pairs of today's garden.
pub const TODAY_PAIRS: u32 = 100;
/// How much the garden grows in a season (ADR 0041): about thirty pairs, fewer with long chains and
/// for those who plan the rare blossoms.
const GARDEN: u16 = 100;
/// How much a rare blossom makes it grow (ADR 0042).
const RARE: u16 = 6;

impl Rules {
    /// The minimum number of blossom varieties a player can choose.
    pub const FEWEST_BLOSSOMS: u8 = 2;
    /// The maximum number.
    pub const MOST_BLOSSOMS: u8 = Variety::COUNT;

    /// The endless game: `blossoms` varieties, brought between the minimum and the maximum, from
    /// start to finish, at `pace`.
    #[must_use]
    pub const fn endless(blossoms: u8, pace: Pace) -> Self {
        let blossoms = match blossoms {
            0..Self::FEWEST_BLOSSOMS => Self::FEWEST_BLOSSOMS,
            Self::FEWEST_BLOSSOMS..=Self::MOST_BLOSSOMS => blossoms,
            _ => Self::MOST_BLOSSOMS,
        };
        let varieties = Varieties { initial: blossoms, max: blossoms, add_one_every_seasons: 0 };
        let seasons = Seasons { chains_per_season: 0 };
        Self { varieties, seasons, garden: GARDEN, rare: RARE, speed: pace.speed(), ..Self::REFERENCE }
    }

    /// Today's garden: the same rules for everyone, whatever their settings.
    #[must_use]
    pub const fn today() -> Self {
        Self { pairs: TODAY_PAIRS, ..Self::endless(4, Pace::Steady) }
    }
}

/// The seed of today's garden on this day, the month and the day from 1.
#[must_use]
pub const fn today_seed(year: u32, month: u8, day: u8) -> u32 {
    let date = year * 10_000 + month as u32 * 100 + day as u32;
    // Days next to each other must not give generators next to each other.
    date.wrapping_mul(0x9E37_79B1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faster_paces_fall_faster_from_start_to_finish() {
        let speeds = Pace::ALL.map(Pace::speed);
        assert!(speeds.windows(2).all(|pair| pair[1].start_ticks_per_row < pair[0].start_ticks_per_row));
        assert!(speeds.windows(2).all(|pair| pair[1].fastest_ticks_per_row < pair[0].fastest_ticks_per_row));
        assert!(speeds.windows(2).all(|pair| pair[1].every_pieces < pair[0].every_pieces));
    }

    #[test]
    fn each_pace_has_its_english_name_for_the_menu() {
        assert_eq!(Pace::ALL.map(Pace::name), ["Breeze", "Gentle", "Steady", "Brisk", "Storm"]);
    }

    #[test]
    fn paces_count_from_one_to_five_and_wrap_around() {
        assert_eq!(Pace::ALL.map(Pace::level), [1, 2, 3, 4, 5]);
        assert_eq!(Pace::from_level(0), None);
        assert_eq!(Pace::from_level(6), None);
        assert!(Pace::ALL.iter().all(|pace| Pace::from_level(pace.level()) == Some(*pace)));
        assert_eq!(Pace::Brisk.next(), Pace::Storm);
        assert_eq!(Pace::Storm.next(), Pace::Breeze);
    }

    #[test]
    fn the_blossoms_stay_between_the_fewest_and_the_most() {
        let blossoms = [0, 1, 2, 3, 6, 7, u8::MAX].map(|count| Rules::endless(count, Pace::Steady).varieties);
        assert_eq!(blossoms.map(|varieties| varieties.initial), [2, 2, 2, 3, 6, 6, 6]);
        assert!(blossoms.iter().all(|varieties| varieties.max == varieties.initial));
    }

    #[test]
    fn todays_garden_is_the_default_endless_game_with_an_end() {
        assert_eq!(Rules::today().pairs, TODAY_PAIRS);
        assert_eq!(Rules { pairs: 0, ..Rules::today() }, Rules::endless(4, Pace::default()));
        assert_eq!(Rules::endless(4, Pace::Storm).speed, Pace::Storm.speed());
        assert_eq!(Rules::today().validate(), Ok(()));
        assert_eq!(today_seed(2026, 12, 27), 20_261_227_u32.wrapping_mul(0x9E37_79B1));
        assert_ne!(today_seed(2026, 12, 27), today_seed(2026, 12, 28));
    }
}
