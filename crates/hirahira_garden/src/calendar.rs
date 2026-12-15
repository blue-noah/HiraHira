//! Il calendario (ADR 0022): da un istante alla data, e dalla data alla stagione vera di
//! un'arena, quella con cui comincia la partita.
//!
//! Ogni stagione dichiara il mese in cui comincia nel luogo della sua arena. Così un'arena può
//! avere da 2 a 6 stagioni, anche di lunghezze diverse, e nell'emisfero australe le stagioni
//! cominciano semplicemente in altri mesi: non serve una regola per emisfero.

use crate::catalogue::Arena;

/// Un giorno del calendario gregoriano.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Date {
    /// L'anno.
    pub year: i32,
    /// Il mese, da 1, gennaio, a 12, dicembre.
    pub month: u8,
    /// Il giorno del mese, da 1.
    pub day: u8,
}

/// I secondi di un giorno.
const DAY: i64 = 86_400;

impl Date {
    /// Il giorno in cui cade l'istante `seconds`, contato in secondi dal primo gennaio 1970 a
    /// mezzanotte, in tempo universale.
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "mese e giorno sono piccoli e positivi; l'anno di una data vera sta in un i32"
    )]
    pub const fn from_unix_seconds(seconds: i64) -> Self {
        // L'algoritmo di Howard Hinnant, `civil_from_days`: le ere di 400 anni cominciano il primo
        // marzo, così il giorno in più dei bisestili cade alla fine dell'anno.
        let days = seconds.div_euclid(DAY) + 719_468;
        let era = days.div_euclid(146_097);
        let of_era = days.rem_euclid(146_097);
        let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * of_year + 2) / 153;
        let day = of_year - (153 * shifted_month + 2) / 5 + 1;
        let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
        let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
        Self { year: year as i32, month: month as u8, day: day as u8 }
    }
}

impl Arena {
    /// La stagione in corso il giorno `date` nel luogo dell'arena, come posizione in
    /// [`Arena::seasons`]: quella cominciata più di recente, anche l'anno prima.
    #[must_use]
    pub fn season_on(&self, date: Date) -> usize {
        let month = i16::from(date.month);
        let since = |begins: u8| (month - i16::from(begins)).rem_euclid(12);
        (0..self.seasons.len()).min_by_key(|&index| since(self.seasons[index].begins)).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::{JAPANESE_GARDEN, SeasonSet};
    use crate::japan;

    const fn day(year: i32, month: u8, day: u8) -> Date {
        Date { year, month, day }
    }

    /// Un'arena di prova con stagioni che cominciano in questi mesi.
    fn arena(seasons: &'static [SeasonSet]) -> Arena {
        Arena { seasons, ..JAPANESE_GARDEN }
    }

    const fn begins(month: u8, name: &'static str) -> SeasonSet {
        SeasonSet { begins: month, name, ..japan::SPRING }
    }

    /// Il nome della stagione in corso nell'arena quel giorno.
    fn season(arena: &Arena, date: Date) -> &'static str {
        arena.seasons[arena.season_on(date)].name
    }

    #[test]
    fn an_instant_falls_on_its_day_in_universal_time() {
        assert_eq!(Date::from_unix_seconds(0), day(1970, 1, 1));
        assert_eq!(Date::from_unix_seconds(DAY - 1), day(1970, 1, 1), "l'ultimo secondo del giorno");
        assert_eq!(Date::from_unix_seconds(DAY), day(1970, 1, 2));
        assert_eq!(Date::from_unix_seconds(-1), day(1969, 12, 31), "prima del 1970");
        assert_eq!(Date::from_unix_seconds(1_797_292_800), day(2026, 12, 15));
        assert_eq!(Date::from_unix_seconds(951_782_400), day(2000, 2, 29), "il 2000 è bisestile");
        assert_eq!(Date::from_unix_seconds(951_868_800), day(2000, 3, 1));
        assert_eq!(Date::from_unix_seconds(4_107_456_000), day(2100, 2, 28));
        assert_eq!(Date::from_unix_seconds(4_107_542_400), day(2100, 3, 1), "il 2100 non è bisestile");
        assert_eq!(Date::from_unix_seconds(1_709_164_800), day(2024, 2, 29));
        assert_eq!(Date::from_unix_seconds(1_735_689_599), day(2024, 12, 31));
        assert_eq!(Date::from_unix_seconds(1_735_689_600), day(2025, 1, 1));
    }

    #[test]
    fn in_the_japanese_garden_mid_december_is_winter() {
        assert_eq!(season(&JAPANESE_GARDEN, day(2026, 12, 15)), "Winter");
    }

    #[test]
    fn in_the_north_a_temperate_season_begins_on_the_first_of_its_month() {
        let garden = JAPANESE_GARDEN;
        let cases = [
            (day(2026, 2, 28), "Winter"),
            (day(2028, 2, 29), "Winter"),
            (day(2026, 3, 1), "Spring"),
            (day(2026, 5, 31), "Spring"),
            (day(2026, 6, 1), "Summer"),
            (day(2026, 8, 31), "Summer"),
            (day(2026, 9, 1), "Autumn"),
            (day(2026, 11, 30), "Autumn"),
            (day(2026, 12, 1), "Winter"),
            (day(2026, 12, 31), "Winter"),
            (day(2027, 1, 1), "Winter"),
        ];
        for (date, expected) in cases {
            assert_eq!(season(&garden, date), expected, "{date:?}");
        }
    }

    #[test]
    fn in_the_south_the_same_seasons_begin_six_months_later() {
        const CAPE: &[SeasonSet] =
            &[begins(9, "Spring"), begins(12, "Summer"), begins(3, "Autumn"), begins(6, "Winter")];
        let cape = arena(CAPE);
        let cases = [
            (day(2026, 12, 15), "Summer"),
            (day(2026, 11, 30), "Spring"),
            (day(2027, 2, 28), "Summer"),
            (day(2027, 3, 1), "Autumn"),
            (day(2026, 6, 1), "Winter"),
            (day(2026, 8, 31), "Winter"),
            (day(2026, 9, 1), "Spring"),
        ];
        for (date, expected) in cases {
            assert_eq!(season(&cape, date), expected, "{date:?}");
        }
    }

    #[test]
    fn two_tropical_seasons_split_the_year_unevenly() {
        // Un'arena fatta mentre gira il test, come una che arrivasse da un catalogo nuovo.
        let tropics = arena(Vec::leak(vec![begins(11, "Dry"), begins(5, "Rainy")]));
        let names: Vec<_> = (1..=12).map(|month| season(&tropics, day(2026, month, 1))).collect();
        assert_eq!(
            names,
            ["Dry", "Dry", "Dry", "Dry", "Rainy", "Rainy", "Rainy", "Rainy", "Rainy", "Rainy", "Dry", "Dry"]
        );
    }

    #[test]
    fn three_seasons_follow_one_another_across_the_new_year() {
        const THREE: &[SeasonSet] = &[begins(3, "Hot"), begins(6, "Monsoon"), begins(10, "Cool")];
        let three = arena(THREE);
        assert_eq!(season(&three, day(2026, 1, 20)), "Cool");
        assert_eq!(season(&three, day(2026, 3, 1)), "Hot");
        assert_eq!(season(&three, day(2026, 5, 31)), "Hot");
        assert_eq!(season(&three, day(2026, 6, 1)), "Monsoon");
        assert_eq!(season(&three, day(2026, 9, 30)), "Monsoon");
        assert_eq!(season(&three, day(2026, 10, 1)), "Cool");
    }

    #[test]
    fn six_seasons_of_two_months_each_turn_like_the_indian_ritu() {
        const RITU: &[SeasonSet] = &[
            begins(3, "Vasanta"),
            begins(5, "Grishma"),
            begins(7, "Varsha"),
            begins(9, "Sharad"),
            begins(11, "Hemanta"),
            begins(1, "Shishira"),
        ];
        let ritu = arena(RITU);
        let names: Vec<_> = (1..=12).map(|month| season(&ritu, day(2026, month, 10))).collect();
        assert_eq!(
            names,
            [
                "Shishira", "Shishira", "Vasanta", "Vasanta", "Grishma", "Grishma", "Varsha", "Varsha",
                "Sharad", "Sharad", "Hemanta", "Hemanta"
            ]
        );
    }

    #[test]
    fn an_arena_without_seasons_says_the_first() {
        assert_eq!(arena(&[]).season_on(day(2026, 12, 15)), 0);
    }
}
