//! Le regole parametriche della partita. Le durate sono in tick: il gioco ne esegue 60 al secondo.

use crate::board::Clears;
use crate::geometry::COLUMNS;
use crate::variety::Variety;

/// Tutte le regole di una partita. [`Rules::default`] è la partita rilassata dell'MVP.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rules {
    /// Quanti fiori uguali collegati formano un gruppo.
    pub group_size: u8,
    /// Quanti tipi di fiore sono in gioco.
    pub varieties: Varieties,
    /// La velocità della caduta automatica.
    pub speed: Speed,
    /// Le durate delle fasi della partita.
    pub timing: Timing,
    /// La ripetizione dello spostamento a pulsante tenuto.
    pub auto_repeat: AutoRepeat,
    /// Quando cambia la stagione.
    pub seasons: Seasons,
    /// I boccioli con la brina nella partita in singolo.
    pub frost: Frost,
    /// Il punteggio.
    pub scoring: Scoring,
}

/// Quanti tipi di fiore sono in gioco.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Varieties {
    /// I tipi all'inizio della partita.
    pub initial: u8,
    /// I tipi al massimo, fino a [`Variety::COUNT`].
    pub max: u8,
    /// Ogni quante stagioni entra un tipo in più; zero: mai.
    pub add_one_every_seasons: u16,
}

/// La velocità della caduta automatica, in tick per riga.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Speed {
    /// La velocità all'inizio.
    pub start_ticks_per_row: u16,
    /// La velocità massima.
    pub fastest_ticks_per_row: u16,
    /// Di quanto accelera a ogni passo.
    pub faster_by_ticks: u16,
    /// Ogni quante coppie accelera; zero: mai.
    pub every_pieces: u16,
}

/// Le durate delle fasi della partita.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Timing {
    /// Tick per riga quando si scende più veloce.
    pub soft_drop_ticks_per_row: u16,
    /// Tick in cui la coppia appoggiata si può ancora muovere prima di fermarsi.
    pub lock_delay_ticks: u16,
    /// Quante volte uno spostamento o una rotazione rimanda il blocco della coppia appoggiata.
    pub max_lock_resets: u8,
    /// Tick per riga dei fiori che cadono dopo un blocco o una raffica.
    pub settle_ticks_per_row: u16,
    /// Durata di una raffica che porta via i fiori.
    pub clear_ticks: u16,
    /// Durata della raffica che spazza il campo a fine stagione.
    pub sweep_ticks: u16,
}

/// La ripetizione dello spostamento a pulsante tenuto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AutoRepeat {
    /// Tick prima della prima ripetizione.
    pub delay_ticks: u16,
    /// Tick tra una ripetizione e l'altra.
    pub interval_ticks: u16,
}

/// Quando cambia la stagione, oltre che a campo pieno.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Seasons {
    /// Ogni quante catene cambia la stagione; zero: solo a campo pieno.
    pub chains_per_season: u16,
}

/// I boccioli con la brina nella partita in singolo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Frost {
    /// Se cadono.
    pub enabled: bool,
    /// Ogni quante coppie cadono.
    pub every_pieces: u16,
    /// Quanti ne cadono ogni volta, al massimo uno per colonna.
    pub count: u8,
}

/// Il punteggio di una raffica: fiori × punti per fiore × moltiplicatore. Il moltiplicatore somma i
/// bonus di catena, di gruppo e di varietà, ed è almeno 1. Oltre la fine di una tabella vale
/// l'ultimo valore.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scoring {
    /// Punti per fiore portato via.
    pub points_per_blossom: u16,
    /// Bonus per anello della catena, dal primo.
    pub chain_bonus: [u16; 12],
    /// Bonus per gruppo, dalla grandezza minima in su.
    pub group_bonus: [u16; 8],
    /// Bonus per tipi diversi nella stessa raffica, da uno in su.
    pub variety_bonus: [u16; 5],
}

/// Regole incoerenti.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RulesError {
    /// Un gruppo deve avere almeno due fiori.
    GroupTooSmall,
    /// I tipi iniziali vanno da 1 al massimo, che non supera [`Variety::COUNT`].
    VarietiesOutOfRange,
    /// La velocità massima deve essere almeno un tick e non più lenta di quella iniziale.
    SpeedOutOfRange,
    /// Le durate per riga, delle raffiche e della ripetizione devono essere almeno un tick.
    ZeroDuration,
    /// Cadono al massimo [`COLUMNS`] boccioli con la brina, e ogni almeno una coppia.
    FrostOutOfRange,
}

impl core::fmt::Display for RulesError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::GroupTooSmall => "un gruppo deve avere almeno due fiori",
            Self::VarietiesOutOfRange => "tipi di fiore fuori dai limiti",
            Self::SpeedOutOfRange => "velocità fuori dai limiti",
            Self::ZeroDuration => "una durata è zero",
            Self::FrostOutOfRange => "brina fuori dai limiti",
        })
    }
}

impl core::error::Error for RulesError {}

impl Default for Rules {
    fn default() -> Self {
        Self {
            group_size: 4,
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
            frost: Frost { enabled: true, every_pieces: 15, count: 2 },
            scoring: Scoring {
                points_per_blossom: 10,
                chain_bonus: [0, 6, 14, 28, 48, 72, 100, 132, 168, 208, 252, 300],
                group_bonus: [0, 2, 3, 4, 5, 6, 8, 10],
                variety_bonus: [0, 3, 6, 12, 24],
            },
        }
    }
}

impl Rules {
    /// Controlla che le regole siano coerenti.
    ///
    /// # Errors
    ///
    /// Il primo [`RulesError`] trovato.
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
    /// Quanti tipi sono in gioco dopo `seasons_passed` stagioni.
    #[must_use]
    pub fn active(&self, seasons_passed: u16) -> u8 {
        let added = seasons_passed.checked_div(self.add_one_every_seasons).unwrap_or(0);
        let added = u8::try_from(added).unwrap_or(u8::MAX);
        self.initial.saturating_add(added).min(self.max)
    }
}

impl Speed {
    /// Tick per riga della caduta automatica dopo `pieces` coppie.
    #[must_use]
    pub fn ticks_per_row(&self, pieces: u32) -> u16 {
        let steps = pieces.checked_div(u32::from(self.every_pieces)).unwrap_or(0);
        let faster = u32::from(self.faster_by_ticks).saturating_mul(steps);
        let ticks = u32::from(self.start_ticks_per_row).saturating_sub(faster);
        u16::try_from(ticks).unwrap_or(u16::MAX).max(self.fastest_ticks_per_row)
    }
}

impl Frost {
    /// Vero se dopo `pieces` coppie cadono i boccioli con la brina.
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
            (RulesError::GroupTooSmall, "un gruppo deve avere almeno due fiori"),
            (RulesError::VarietiesOutOfRange, "tipi di fiore fuori dai limiti"),
            (RulesError::SpeedOutOfRange, "velocità fuori dai limiti"),
            (RulesError::ZeroDuration, "una durata è zero"),
            (RulesError::FrostOutOfRange, "brina fuori dai limiti"),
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
        // 9 fiori × 10 × (catena 16 + gruppi 2 + 0 + varietà 3)
        assert_eq!(scoring().points(&clears, 3, 4), 9 * 10 * 21);
    }

    #[test]
    fn beyond_a_table_the_last_value_applies() {
        let clears = board(&[
            "a.....", "a.....", "a.....", "a.....", "a.....", "a.....", "a.....", "a.....", "aaa...",
        ])
        .find_clears(4);
        // 11 fiori: gruppo oltre la tabella (5), catena oltre la tabella (32)
        assert_eq!(scoring().points(&clears, 20, 4), 11 * 10 * (32 + 5));
    }

    #[test]
    fn an_empty_table_gives_no_bonus() {
        assert_eq!(bonus(&[], 3), 0);
        assert_eq!(bonus(&[4, 9], 1), 9);
        assert_eq!(bonus(&[4, 9], 0), 4);
    }
}
