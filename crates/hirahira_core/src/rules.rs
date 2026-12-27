//! The parametric rules of the game. Durations are in ticks: the game runs 60 of them per second.

use crate::board::Clears;
use crate::geometry::COLUMNS;
use crate::variety::Variety;

/// All the rules of a game. [`Rules::default`] is the relaxed game of the MVP.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rules {
    /// How many connected identical blossoms form a group.
    pub group_size: u8,
    /// After how many pairs the field is swept as if it were full; zero: the game has no end.
    pub pairs: u32,
    /// How many blossom varieties are in play.
    pub varieties: Varieties,
    /// The speed of the automatic fall.
    pub speed: Speed,
    /// The durations of the game's phases.
    pub timing: Timing,
    /// The repetition of the shift while a button is held.
    pub auto_repeat: AutoRepeat,
    /// When the season changes.
    pub seasons: Seasons,
    /// How much the garden must grow for the season to change; zero: there is no garden to grow.
    /// Every blossom carried away counts as much as its link of the chain. A full field halves the
    /// garden instead of ending the season.
    pub garden: u16,
    /// How much a rare blossom makes the garden grow, times the link of the chain that gathers it;
    /// zero: no rare blossom is born. One is left by a group that is carried away beside connected
    /// blossoms of another variety that are at most one short of a group.
    pub rare: u16,
    /// The buds with frost in the single-player game.
    pub frost: Frost,
    /// The score.
    pub scoring: Scoring,
}

/// How many blossom varieties are in play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Varieties {
    /// The varieties at the start of the game.
    pub initial: u8,
    /// The maximum varieties, up to [`Variety::COUNT`].
    pub max: u8,
    /// Every how many seasons one more variety comes in; zero: never.
    pub add_one_every_seasons: u16,
}

/// The speed of the automatic fall, in ticks per row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Speed {
    /// The speed at the start.
    pub start_ticks_per_row: u16,
    /// The maximum speed.
    pub fastest_ticks_per_row: u16,
    /// How much it speeds up at each step.
    pub faster_by_ticks: u16,
    /// Every how many pairs it speeds up; zero: never.
    pub every_pieces: u16,
}

/// The durations of the game's phases.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Timing {
    /// Ticks per row when dropping faster.
    pub soft_drop_ticks_per_row: u16,
    /// Ticks in which the landed pair can still move before it stops.
    pub lock_delay_ticks: u16,
    /// How many times a shift or a rotation postpones the lock of the landed pair.
    pub max_lock_resets: u8,
    /// Ticks per row of the blossoms that fall after a lock or a gust.
    pub settle_ticks_per_row: u16,
    /// Duration of a gust that carries the blossoms away.
    pub clear_ticks: u16,
    /// Duration of the gust that sweeps the field at the end of the season.
    pub sweep_ticks: u16,
}

/// The repetition of the shift while a button is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AutoRepeat {
    /// Ticks before the first repetition.
    pub delay_ticks: u16,
    /// Ticks between one repetition and the next.
    pub interval_ticks: u16,
}

/// When the season changes, besides when the field is full.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Seasons {
    /// Every how many chains the season changes; zero: only when the field is full.
    pub chains_per_season: u16,
}

/// The buds with frost in the single-player game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Frost {
    /// Whether they fall.
    pub enabled: bool,
    /// Every how many pairs they fall.
    pub every_pieces: u16,
    /// How many fall each time, at most one per column.
    pub count: u8,
}

/// The score of a gust: blossoms × points per blossom × multiplier. The multiplier adds up the
/// chain, group and variety bonuses, and is at least 1. Beyond the end of a table the last value
/// applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scoring {
    /// Points per blossom carried away.
    pub points_per_blossom: u16,
    /// Bonus per link of the chain, from the first.
    pub chain_bonus: [u16; 12],
    /// Bonus per group, from the minimum size up.
    pub group_bonus: [u16; 8],
    /// Bonus for different varieties in the same gust, from one up.
    pub variety_bonus: [u16; 5],
}

/// Inconsistent rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RulesError {
    /// A group must have at least two blossoms.
    GroupTooSmall,
    /// The initial varieties go from 1 to the maximum, which does not exceed [`Variety::COUNT`].
    VarietiesOutOfRange,
    /// The maximum speed must be at least one tick and not slower than the initial one.
    SpeedOutOfRange,
    /// The durations per row, of the gusts and of the repetition must be at least one tick.
    ZeroDuration,
    /// At most [`COLUMNS`] buds with frost fall, and every at least one pair.
    FrostOutOfRange,
}

impl core::fmt::Display for RulesError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::GroupTooSmall => "a group must have at least two blossoms",
            Self::VarietiesOutOfRange => "blossom varieties out of range",
            Self::SpeedOutOfRange => "speed out of range",
            Self::ZeroDuration => "a duration is zero",
            Self::FrostOutOfRange => "frost out of range",
        })
    }
}

impl core::error::Error for RulesError {}

impl Rules {
    /// Those of [`Default`], known at compile time: the reference game's.
    pub const REFERENCE: Self = Self {
        group_size: 4,
        pairs: 0,
        varieties: Varieties { initial: 4, max: 5, add_one_every_seasons: 1 },
        speed: Speed {
            start_ticks_per_row: 48,
            fastest_ticks_per_row: 12,
            faster_by_ticks: 2,
            every_pieces: 20,
        },
        timing: Timing {
            soft_drop_ticks_per_row: 2,
            lock_delay_ticks: 30,
            max_lock_resets: 8,
            settle_ticks_per_row: 5,
            clear_ticks: 36,
            sweep_ticks: 90,
        },
        auto_repeat: AutoRepeat { delay_ticks: 10, interval_ticks: 3 },
        seasons: Seasons { chains_per_season: 10 },
        garden: 0,
        rare: 0,
        frost: Frost { enabled: true, every_pieces: 15, count: 2 },
        scoring: Scoring {
            points_per_blossom: 10,
            chain_bonus: [0, 6, 14, 28, 48, 72, 100, 132, 168, 208, 252, 300],
            group_bonus: [0, 2, 3, 4, 5, 6, 8, 10],
            variety_bonus: [0, 3, 6, 12, 24],
        },
    };
}

impl Default for Rules {
    fn default() -> Self {
        Self::REFERENCE
    }
}

impl Rules {
    /// Checks that the rules are consistent.
    ///
    /// # Errors
    ///
    /// The first [`RulesError`] found.
    pub const fn validate(&self) -> Result<(), RulesError> {
        if self.group_size < 2 {
            return Err(RulesError::GroupTooSmall);
        }
        let varieties = self.varieties;
        if varieties.initial == 0 || varieties.initial > varieties.max || varieties.max > Variety::COUNT {
            return Err(RulesError::VarietiesOutOfRange);
        }
        let speed = self.speed;
        if speed.fastest_ticks_per_row == 0 || speed.fastest_ticks_per_row > speed.start_ticks_per_row {
            return Err(RulesError::SpeedOutOfRange);
        }
        let timing = self.timing;
        if timing.soft_drop_ticks_per_row == 0
            || timing.settle_ticks_per_row == 0
            || timing.clear_ticks == 0
            || timing.sweep_ticks == 0
            || self.auto_repeat.interval_ticks == 0
        {
            return Err(RulesError::ZeroDuration);
        }
        let frost = self.frost;
        if frost.enabled && (frost.every_pieces == 0 || frost.count > COLUMNS) {
            return Err(RulesError::FrostOutOfRange);
        }
        Ok(())
    }
}

impl Varieties {
    /// How many varieties are in play after `seasons_passed` seasons.
    #[must_use]
    pub fn active(&self, seasons_passed: u16) -> u8 {
        let added = seasons_passed.checked_div(self.add_one_every_seasons).unwrap_or(0);
        let added = u8::try_from(added).unwrap_or(u8::MAX);
        self.initial.saturating_add(added).min(self.max)
    }
}

impl Speed {
    /// Ticks per row of the automatic fall after `pieces` pairs.
    #[must_use]
    pub fn ticks_per_row(&self, pieces: u32) -> u16 {
        let steps = pieces.checked_div(u32::from(self.every_pieces)).unwrap_or(0);
        let faster = u32::from(self.faster_by_ticks).saturating_mul(steps);
        let ticks = u32::from(self.start_ticks_per_row).saturating_sub(faster);
        u16::try_from(ticks).unwrap_or(u16::MAX).max(self.fastest_ticks_per_row)
    }
}

impl Frost {
    /// True if the buds with frost fall after `pieces` pairs.
    #[must_use]
    pub fn is_due(&self, pieces: u32) -> bool {
        self.enabled && self.every_pieces != 0 && pieces.is_multiple_of(u32::from(self.every_pieces))
    }
}

impl Scoring {
    pub(crate) fn points(&self, clears: &Clears, chain: u8, group_size: u8) -> u32 {
        let chain_bonus = bonus(&self.chain_bonus, usize::from(chain.saturating_sub(1)));
        let group_bonus: u32 = clears
            .groups
            .iter()
            .map(|size| bonus(&self.group_bonus, usize::from(size.saturating_sub(group_size))))
            .sum();
        let variety_bonus = bonus(&self.variety_bonus, usize::from(clears.kinds().saturating_sub(1)));
        let multiplier = (chain_bonus + group_bonus + variety_bonus).max(1);
        u32::from(clears.blossoms)
            .saturating_mul(u32::from(self.points_per_blossom))
            .saturating_mul(multiplier)
    }
}

fn bonus(table: &[u16], index: usize) -> u32 {
    table.get(index).or(table.last()).copied().map_or(0, u32::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::board;
    extern crate std;
    use std::string::ToString;

    #[test]
    fn errors_explain_themselves() {
        let messages = [
            (RulesError::GroupTooSmall, "a group must have at least two blossoms"),
            (RulesError::VarietiesOutOfRange, "blossom varieties out of range"),
            (RulesError::SpeedOutOfRange, "speed out of range"),
            (RulesError::ZeroDuration, "a duration is zero"),
            (RulesError::FrostOutOfRange, "frost out of range"),
        ];
        for (error, message) in messages {
            assert_eq!(error.to_string(), message);
        }
    }

    #[test]
    fn the_default_rules_are_valid() {
        assert_eq!(Rules::default().validate(), Ok(()));
    }

    fn invalid(change: impl FnOnce(&mut Rules)) -> Result<(), RulesError> {
        let mut rules = Rules::default();
        change(&mut rules);
        rules.validate()
    }

    #[test]
    fn a_group_needs_two_blossoms() {
        assert_eq!(invalid(|rules| rules.group_size = 1), Err(RulesError::GroupTooSmall));
        assert_eq!(invalid(|rules| rules.group_size = 2), Ok(()));
    }

    #[test]
    fn varieties_stay_between_one_and_six() {
        assert_eq!(invalid(|rules| rules.varieties.initial = 0), Err(RulesError::VarietiesOutOfRange));
        assert_eq!(invalid(|rules| rules.varieties.initial = 6), Err(RulesError::VarietiesOutOfRange));
        assert_eq!(invalid(|rules| rules.varieties.max = 7), Err(RulesError::VarietiesOutOfRange));
        let six =
            |rules: &mut Rules| rules.varieties = Varieties { initial: 6, max: 6, add_one_every_seasons: 0 };
        assert_eq!(invalid(six), Ok(()));
        assert_eq!(invalid(|rules| rules.varieties.initial = 5), Ok(()));
        assert_eq!(invalid(|rules| rules.varieties.initial = 1), Ok(()));
    }

    #[test]
    fn the_fastest_speed_is_positive_and_not_slower_than_the_start() {
        assert_eq!(invalid(|rules| rules.speed.fastest_ticks_per_row = 0), Err(RulesError::SpeedOutOfRange));
        assert_eq!(invalid(|rules| rules.speed.fastest_ticks_per_row = 49), Err(RulesError::SpeedOutOfRange));
        assert_eq!(invalid(|rules| rules.speed.fastest_ticks_per_row = 48), Ok(()));
    }

    #[test]
    fn durations_are_at_least_one_tick() {
        let zero_duration = Err(RulesError::ZeroDuration);
        assert_eq!(invalid(|rules| rules.timing.soft_drop_ticks_per_row = 0), zero_duration);
        assert_eq!(invalid(|rules| rules.timing.settle_ticks_per_row = 0), zero_duration);
        assert_eq!(invalid(|rules| rules.timing.clear_ticks = 0), zero_duration);
        assert_eq!(invalid(|rules| rules.timing.sweep_ticks = 0), zero_duration);
        assert_eq!(invalid(|rules| rules.auto_repeat.interval_ticks = 0), zero_duration);
        assert_eq!(invalid(|rules| rules.timing.lock_delay_ticks = 0), Ok(()));
        assert_eq!(invalid(|rules| rules.auto_repeat.delay_ticks = 0), Ok(()));
    }

    #[test]
    fn frost_falls_at_most_once_per_column() {
        assert_eq!(invalid(|rules| rules.frost.every_pieces = 0), Err(RulesError::FrostOutOfRange));
        assert_eq!(invalid(|rules| rules.frost.count = COLUMNS + 1), Err(RulesError::FrostOutOfRange));
        assert_eq!(invalid(|rules| rules.frost.count = COLUMNS), Ok(()));
        let disabled = |rules: &mut Rules| {
            rules.frost.enabled = false;
            rules.frost.every_pieces = 0;
        };
        assert_eq!(invalid(disabled), Ok(()));
    }

    #[test]
    fn varieties_grow_every_so_many_seasons_up_to_the_max() {
        let varieties = Varieties { initial: 3, max: 5, add_one_every_seasons: 2 };
        assert_eq!(varieties.active(0), 3);
        assert_eq!(varieties.active(1), 3);
        assert_eq!(varieties.active(2), 4);
        assert_eq!(varieties.active(4), 5);
        assert_eq!(varieties.active(u16::MAX), 5);
        let fixed = Varieties { add_one_every_seasons: 0, ..varieties };
        assert_eq!(fixed.active(100), 3);
    }

    #[test]
    fn the_fall_speeds_up_every_so_many_pieces_down_to_the_fastest() {
        let speed = Speed {
            start_ticks_per_row: 40,
            fastest_ticks_per_row: 30,
            faster_by_ticks: 4,
            every_pieces: 10,
        };
        assert_eq!(speed.ticks_per_row(0), 40);
        assert_eq!(speed.ticks_per_row(9), 40);
        assert_eq!(speed.ticks_per_row(10), 36);
        assert_eq!(speed.ticks_per_row(20), 32);
        assert_eq!(speed.ticks_per_row(30), 30);
        assert_eq!(speed.ticks_per_row(u32::MAX), 30);
        let steady = Speed { every_pieces: 0, ..speed };
        assert_eq!(steady.ticks_per_row(1000), 40);
    }

    #[test]
    fn frost_is_due_every_so_many_pieces_when_enabled() {
        let frost = Frost { enabled: true, every_pieces: 5, count: 2 };
        assert!(!frost.is_due(4));
        assert!(frost.is_due(5));
        assert!(frost.is_due(10));
        assert!(!Frost { enabled: false, ..frost }.is_due(5));
        assert!(!Frost { every_pieces: 0, ..frost }.is_due(5));
    }

    fn scoring() -> Scoring {
        Scoring {
            points_per_blossom: 10,
            chain_bonus: [0, 8, 16, 0, 0, 0, 0, 0, 0, 0, 0, 32],
            group_bonus: [0, 2, 0, 0, 0, 0, 0, 5],
            variety_bonus: [0, 3, 0, 0, 7],
        }
    }

    #[test]
    fn a_plain_group_scores_its_blossoms_with_multiplier_one() {
        let clears = board(&["aaaa"]).find_clears(4);
        assert_eq!(scoring().points(&clears, 1, 4), 40);
    }

    #[test]
    fn chain_group_and_variety_bonuses_add_up() {
        let clears = board(&["aaaaa", "bbbbe"]).find_clears(4);
        // 9 blossoms × 10 × (chain 16 + groups 2 + 0 + variety 3)
        assert_eq!(scoring().points(&clears, 3, 4), 9 * 10 * 21);
    }

    #[test]
    fn beyond_a_table_the_last_value_applies() {
        let clears = board(&[
            "a.....", "a.....", "a.....", "a.....", "a.....", "a.....", "a.....", "a.....", "aaa...",
        ])
        .find_clears(4);
        // 11 blossoms: group beyond the table (5), chain beyond the table (32)
        assert_eq!(scoring().points(&clears, 20, 4), 11 * 10 * (32 + 5));
    }

    #[test]
    fn an_empty_table_gives_no_bonus() {
        assert_eq!(bonus(&[], 3), 0);
        assert_eq!(bonus(&[4, 9], 1), 9);
        assert_eq!(bonus(&[4, 9], 0), 4);
    }
}
