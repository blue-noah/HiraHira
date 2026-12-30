//! The high scores, as on the old arcade cabinets: the ten best seasons, each with three initials
//! and its score, one table for each number of blossoms in play (ADR 0027). Scores with two
//! blossoms and with six are not comparable, so they do not compete.
//!
//! A season enters its table when the field fills and the season is swept away: the player types
//! three initials ([`Initials`]) and the row takes its place. A score equal to one already there
//! goes below it: who got there first keeps the place, as on the cabinets.
//!
//! Today's garden (ADR 0040) has a table of its own, which begins again every day.

use hirahira_garden::Date;

use crate::menu::Press;
use crate::settings::Settings;

/// The rows of a table.
pub const ROWS: usize = 10;
/// The letters of an initial, in the order ↑ and ↓ walk them: the alphabet, a full stop and a space.
pub const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ. ";
/// How many letters the initials have.
pub const INITIALS: usize = 3;

/// Three letters taken from [`LETTERS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Initials([u8; INITIALS]);

impl Initials {
    /// The initials written in `text`, if it is three of [`LETTERS`].
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let bytes: [u8; INITIALS] = text.as_bytes().try_into().ok()?;
        bytes.iter().all(|byte| LETTERS.contains(byte)).then_some(Self(bytes))
    }

    /// The three letters, to be written on screen.
    #[must_use]
    pub fn as_str(&self) -> &str {
        // Every byte comes from `LETTERS`, which is ASCII.
        core::str::from_utf8(&self.0).unwrap_or("   ")
    }
}

/// A row of a table: who and how much.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    /// The player's initials.
    pub initials: Initials,
    /// The score of the season.
    pub score: u32,
}

/// The best seasons for one number of blossoms, from the highest score.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    entries: Vec<Entry>,
}

impl Table {
    /// The rows, from the highest score.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The best score, or 0 for an empty table: the "HI" beside the score.
    #[must_use]
    pub fn best(&self) -> u32 {
        self.entries.first().map_or(0, |entry| entry.score)
    }

    /// The row a season with `score` would take, if it enters: a season without points never does.
    #[must_use]
    pub fn rank(&self, score: u32) -> Option<usize> {
        let place = self.entries.iter().position(|entry| entry.score < score).unwrap_or(self.entries.len());
        (score > 0 && place < ROWS).then_some(place)
    }

    /// Writes the row in its place, dropping the eleventh: returns the row it took.
    pub fn insert(&mut self, entry: Entry) -> Option<usize> {
        let place = self.rank(entry.score)?;
        self.entries.insert(place, entry);
        self.entries.truncate(ROWS);
        Some(place)
    }

    /// The rows of this table that `other` has not, one by one: a row written twice counts twice.
    fn beyond(&self, other: &Self) -> Vec<Entry> {
        let mut rest = other.entries.clone();
        let mut beyond = Vec::new();
        for entry in &self.entries {
            match rest.iter().position(|row| row == entry) {
                Some(place) => drop(rest.remove(place)),
                None => beyond.push(*entry),
            }
        }
        beyond
    }

    /// The `stored` table with what has changed here since it was `base`.
    fn joined(&self, base: &Self, stored: &Self) -> Self {
        let mut entries = stored.beyond(&Self { entries: base.beyond(self) });
        entries.truncate(ROWS);
        let mut joined = Self { entries };
        for entry in self.beyond(base) {
            joined.insert(entry);
        }
        joined
    }
}

/// The tables: that of today's garden, [`HighScores::TODAY`], then those of every number of blossoms,
/// from [`Settings::FEWEST`] to [`Settings::MOST`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HighScores {
    tables: [Table; TABLES],
    /// The day of the table of today's garden, once one is known.
    day: Option<Date>,
}

const TABLES: usize = (Settings::MOST - HighScores::TODAY + 1) as usize;

impl HighScores {
    /// The table of today's garden: it comes just before that of the fewest blossoms.
    pub const TODAY: u8 = Settings::FEWEST - 1;

    /// The day of the table of today's garden.
    #[must_use]
    pub const fn day(&self) -> Option<Date> {
        self.day
    }

    /// It is the day `date`: if the table of today's garden is of another day, it begins again.
    pub fn turn_to(&mut self, date: Date) {
        if self.day != Some(date) {
            self.day = Some(date);
            *self.table_mut(Self::TODAY) = Table::default();
        }
    }

    /// The tables as they are `stored` now, with what has changed here since they were `base`: another
    /// tab, or another window, may have written in them meanwhile, and its rows stay. If the table of
    /// today's garden has begun again on one side only, that side is right; if on both and on two
    /// days, the later one.
    #[must_use]
    pub fn joined(&self, base: &Self, stored: &Self) -> Self {
        let mut joined = stored.clone();
        for blossoms in Settings::FEWEST..=Settings::MOST {
            *joined.table_mut(blossoms) =
                self.table(blossoms).joined(base.table(blossoms), stored.table(blossoms));
        }
        let today = self.table(Self::TODAY);
        if self.day == stored.day {
            let begun = Table::default();
            let base = if base.day == self.day { base.table(Self::TODAY) } else { &begun };
            *joined.table_mut(Self::TODAY) = today.joined(base, stored.table(Self::TODAY));
        } else if stored.day == base.day || (self.day != base.day && order(self.day) > order(stored.day)) {
            joined.day = self.day;
            *joined.table_mut(Self::TODAY) = today.clone();
        }
        joined
    }

    /// The table for this number of blossoms; outside the range, the nearest one.
    #[must_use]
    pub fn table(&self, blossoms: u8) -> &Table {
        &self.tables[index(blossoms)]
    }

    /// The table for this number of blossoms, to write in it.
    pub fn table_mut(&mut self, blossoms: u8) -> &mut Table {
        &mut self.tables[index(blossoms)]
    }

    /// The row a season with `score` would take in the table for `blossoms`, if it enters.
    #[must_use]
    pub fn rank(&self, blossoms: u8, score: u32) -> Option<usize> {
        self.table(blossoms).rank(score)
    }

    /// The tables in TOML, to be saved, in the subset the settings use (ADR 0013): one array of
    /// strings per number of blossoms, each string the initials and the score; and, once there is a
    /// day, that of today's garden with its date.
    #[must_use]
    pub fn to_toml(&self) -> String {
        let tables: Vec<String> = (Settings::FEWEST..=Settings::MOST)
            .map(|blossoms| format!("blossoms-{blossoms} = [{}]\n", rows(self.table(blossoms))))
            .collect();
        let today = self.day.map_or_else(String::new, |Date { year, month, day }| {
            format!("day = {year}-{month}-{day}\ntoday = [{}]\n", rows(self.table(Self::TODAY)))
        });
        format!("{HEADER}\nversion = {VERSION}\n{}{today}", tables.concat())
    }

    /// The tables written by [`HighScores::to_toml`]. A damaged row is skipped and the others are
    /// put back in order, ten at most: a damaged file never stops anyone from playing. A file of
    /// another version gives empty tables.
    #[must_use]
    pub fn from_toml(text: &str) -> Self {
        let mut scores = Self::default();
        let mut version = None;
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let (key, value) = (key.trim(), value.trim());
            if key == "version" {
                version = value.parse::<u8>().ok();
            } else if key == "day" {
                scores.day = date(value);
            } else if let Some(table) = table_of(key) {
                let rows =
                    value.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')).unwrap_or_default();
                for row in rows.split(',').filter_map(entry) {
                    scores.table_mut(table).insert(row);
                }
            }
        }
        if version == Some(VERSION) { scores } else { Self::default() }
    }
}

/// Where the high scores are remembered, beside the settings: a file on macOS, the page's storage
/// in the browser.
pub trait ScoresStore {
    /// The saved tables, or empty ones if there are none or the file cannot be read.
    fn load_scores(&mut self) -> HighScores;

    /// Remembers the tables for next time. If it cannot, the game goes on all the same.
    fn save_scores(&mut self, scores: &HighScores);
}

/// The row written as `"ABC 1234"`, if it is one.
fn entry(text: &str) -> Option<Entry> {
    let inner = text.trim().strip_prefix('"')?.strip_suffix('"')?;
    let (initials, score) = inner.split_at_checked(INITIALS)?;
    Some(Entry { initials: Initials::new(initials)?, score: score.strip_prefix(' ')?.parse().ok()? })
}

/// The rows of a table as [`HighScores::to_toml`] writes them.
fn rows(table: &Table) -> String {
    let rows: Vec<String> = table
        .entries
        .iter()
        .map(|entry| format!("\"{} {}\"", entry.initials.as_str(), entry.score))
        .collect();
    rows.join(", ")
}

/// The table a key of the file names, if it names one.
fn table_of(key: &str) -> Option<u8> {
    if key == "today" {
        return Some(HighScores::TODAY);
    }
    let blossoms = key.strip_prefix("blossoms-")?.parse().ok()?;
    (Settings::FEWEST..=Settings::MOST).contains(&blossoms).then_some(blossoms)
}

/// The day written as `2026-12-27`, if it is one.
fn date(text: &str) -> Option<Date> {
    let (year, rest) = text.split_once('-')?;
    let (month, day) = rest.split_once('-')?;
    Some(Date { year: year.parse().ok()?, month: month.parse().ok()?, day: day.parse().ok()? })
}

/// What puts the days in order; no day comes before them all.
fn order(day: Option<Date>) -> Option<(i32, u8, u8)> {
    day.map(|Date { year, month, day }| (year, month, day))
}

/// The position of the table for `blossoms`, clamped to the range.
fn index(blossoms: u8) -> usize {
    usize::from(blossoms.clamp(HighScores::TODAY, Settings::MOST) - HighScores::TODAY)
}

/// The comment at the top of the high-score file.
const HEADER: &str = "# HiraHira high scores.";
/// The format version: it changes if the keys change.
const VERSION: u8 = 1;

/// Typing the initials, as on the cabinets: ↑ and ↓ walk the letters, → or Enter go to the next
/// one, ← and Esc go back. Enter on the last letter writes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InitialsEntry {
    letters: [usize; INITIALS],
    cursor: usize,
}

impl Default for InitialsEntry {
    /// Starts on "A  " with the first letter chosen: whoever is in a hurry presses Enter three times.
    fn default() -> Self {
        Self { letters: [0; INITIALS], cursor: 0 }
    }
}

impl InitialsEntry {
    /// The letter being chosen, from 0.
    #[must_use]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    /// The letter in place `place`, from 0, as its position in [`LETTERS`].
    #[must_use]
    pub const fn letter(&self, place: usize) -> usize {
        self.letters[place]
    }

    /// The initials as they are now.
    #[must_use]
    pub fn initials(&self) -> Initials {
        Initials(self.letters.map(|letter| LETTERS[letter]))
    }

    /// A key: returns the initials when Enter is pressed on the last letter.
    pub fn press(&mut self, press: Press) -> Option<Initials> {
        let letter = &mut self.letters[self.cursor];
        match press {
            Press::Up => *letter = (*letter + 1) % LETTERS.len(),
            Press::Down => *letter = (*letter + LETTERS.len() - 1) % LETTERS.len(),
            Press::Left | Press::Back => self.cursor = self.cursor.saturating_sub(1),
            Press::Right => self.cursor = (self.cursor + 1).min(INITIALS - 1),
            Press::Confirm if self.cursor == INITIALS - 1 => return Some(self.initials()),
            Press::Confirm => self.cursor += 1,
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn initials(text: &str) -> Initials {
        Initials::new(text).expect("valid initials")
    }

    fn row(text: &str, score: u32) -> Entry {
        Entry { initials: initials(text), score }
    }

    fn table(scores: &[u32]) -> Table {
        let mut table = Table::default();
        for &score in scores {
            table.insert(row("AAA", score));
        }
        table
    }

    #[test]
    fn initials_are_three_letters_of_the_cabinet_alphabet() {
        assert_eq!(initials("DG.").as_str(), "DG.");
        assert_eq!(initials("A B").as_str(), "A B");
        assert_eq!(Initials::new("AB"), None);
        assert_eq!(Initials::new("ABCD"), None);
        assert_eq!(Initials::new("abc"), None);
        assert_eq!(Initials::new("A1C"), None);
    }

    /// Tables with the rows of `scores` in the table for `blossoms`.
    fn tables(blossoms: u8, scores: &[u32]) -> HighScores {
        let mut tables = HighScores::default();
        *tables.table_mut(blossoms) = table(scores);
        tables
    }

    fn scores_of(table: &Table) -> Vec<u32> {
        table.entries().iter().map(|entry| entry.score).collect()
    }

    #[test]
    fn what_two_tabs_write_stays_in_the_tables() {
        let base = tables(4, &[300, 100]);
        let (mine, stored) = (tables(4, &[300, 200, 100]), tables(4, &[400, 300, 100]));
        assert_eq!(scores_of(mine.joined(&base, &stored).table(4)), [400, 300, 200, 100]);
        // The same row twice is two seasons.
        let twice = tables(4, &[300, 300, 100]);
        assert_eq!(scores_of(twice.joined(&base, &twice).table(4)), [300, 300, 300, 100]);
        // With nothing new here the tables are those stored, even emptied; with nothing stored, what
        // is new here stays.
        assert_eq!(base.joined(&base, &stored), stored);
        assert_eq!(base.joined(&base, &HighScores::default()), HighScores::default());
        assert_eq!(scores_of(mine.joined(&base, &HighScores::default()).table(4)), [200]);
    }

    #[test]
    fn a_row_replaced_here_is_replaced_where_the_tables_are_kept() {
        let mut stored = tables(4, &[300]);
        stored.table_mut(4).insert(row("BOB", 250));
        let base = tables(4, &[300, 200]);
        stored.table_mut(4).insert(row("AAA", 200));
        let mut mine = tables(4, &[300]);
        mine.table_mut(4).insert(row("ZOE", 200));
        let joined = mine.joined(&base, &stored);
        let names: Vec<_> = joined.table(4).entries().iter().map(|entry| entry.initials.as_str()).collect();
        assert_eq!(names, ["AAA", "BOB", "ZOE"]);
    }

    #[test]
    fn two_full_tables_give_the_ten_best() {
        let base = HighScores::default();
        let (odd, even): (Vec<u32>, Vec<u32>) = (1..=20).partition(|score| score % 2 == 1);
        let joined = tables(4, &odd).joined(&base, &tables(4, &even));
        assert_eq!(scores_of(joined.table(4)), (11..=20).rev().collect::<Vec<_>>());
    }

    #[test]
    fn the_table_of_the_day_is_of_who_has_seen_the_day_turn() {
        let on = |day: Option<u8>, scores: &[u32]| {
            let mut tables = tables(HighScores::TODAY, scores);
            tables.day = day.map(|day| Date { year: 2026, month: 12, day });
            tables
        };
        let today = |mine: &HighScores, base: &HighScores, stored: &HighScores| {
            let joined = mine.joined(base, stored);
            (joined.day.map(|date| date.day), scores_of(joined.table(HighScores::TODAY)))
        };
        let base = on(Some(30), &[10]);
        assert_eq!(
            today(&on(Some(30), &[20, 10]), &base, &on(Some(30), &[30, 10])),
            (Some(30), vec![30, 20, 10])
        );
        // Both have turned to the same day, only this one, only the other.
        assert_eq!(today(&on(Some(31), &[5]), &base, &on(Some(31), &[7])), (Some(31), vec![7, 5]));
        assert_eq!(today(&on(Some(31), &[5]), &base, &on(Some(30), &[30, 10])), (Some(31), vec![5]));
        assert_eq!(today(&base, &base, &on(Some(31), &[7])), (Some(31), vec![7]));
        // On two days, from a base with none: the later one, whoever has it.
        let none = on(None, &[]);
        assert_eq!(today(&on(Some(31), &[5]), &none, &on(Some(30), &[7])), (Some(31), vec![5]));
        assert_eq!(today(&on(Some(30), &[5]), &none, &on(Some(31), &[7])), (Some(31), vec![7]));
    }

    #[test]
    fn an_empty_table_has_no_best_and_takes_any_season_with_points() {
        let table = Table::default();
        assert_eq!(table.best(), 0);
        assert_eq!(table.rank(1), Some(0));
        assert_eq!(table.rank(0), None, "a season without points never enters");
    }

    #[test]
    fn rows_stay_ordered_from_the_highest_score() {
        let table = table(&[300, 900, 600]);
        let scores: Vec<u32> = table.entries().iter().map(|entry| entry.score).collect();
        assert_eq!(scores, [900, 600, 300]);
        assert_eq!(table.best(), 900);
    }

    #[test]
    fn an_equal_score_goes_below_who_got_there_first() {
        let mut table = table(&[500]);
        assert_eq!(table.insert(row("NEW", 500)), Some(1));
        assert_eq!(table.entries()[0].initials, initials("AAA"));
    }

    #[test]
    fn a_full_table_drops_the_eleventh_and_refuses_what_is_not_better() {
        let mut table = table(&[100, 200, 300, 400, 500, 600, 700, 800, 900, 1000]);
        assert_eq!(table.rank(100), None, "equal to the last is not enough");
        assert_eq!(table.insert(row("LOW", 50)), None);
        assert_eq!(table.insert(row("MID", 550)), Some(5));
        assert_eq!(table.entries().len(), ROWS);
        assert_eq!(table.entries().last().map(|entry| entry.score), Some(200));
    }

    #[test]
    fn each_number_of_blossoms_has_its_own_table() {
        let mut scores = HighScores::default();
        scores.table_mut(2).insert(row("TWO", 10));
        scores.table_mut(6).insert(row("SIX", 60));
        assert_eq!(scores.table(2).best(), 10);
        assert_eq!(scores.table(6).best(), 60);
        assert_eq!(scores.table(4).best(), 0);
        assert_eq!(scores.table(0).best(), 0, "below the range, today's garden");
        assert_eq!(scores.table(9).best(), 60, "above the range, the most");
    }

    #[test]
    fn the_tables_come_back_from_their_toml() {
        let mut scores = HighScores::default();
        scores.table_mut(3).insert(row("DG.", 12_840));
        scores.table_mut(3).insert(row("A B", 9_000));
        scores.table_mut(5).insert(row("ZZZ", 1));
        let text = scores.to_toml();
        assert!(text.starts_with("# HiraHira high scores.\nversion = 1\n"));
        assert!(text.contains("blossoms-3 = [\"DG. 12840\", \"A B 9000\"]\n"));
        assert!(text.contains("blossoms-2 = []\n"));
        assert_eq!(HighScores::from_toml(&text), scores);
    }

    #[test]
    fn todays_table_comes_back_with_its_day_and_begins_again_the_next() {
        let date = Date { year: 2026, month: 12, day: 27 };
        let mut scores = HighScores::default();
        assert_eq!(scores.day(), None);
        scores.turn_to(date);
        scores.table_mut(HighScores::TODAY).insert(row("DAY", 700));
        let text = scores.to_toml();
        assert!(text.ends_with("day = 2026-12-27\ntoday = [\"DAY 700\"]\n"), "{text}");
        assert_eq!(HighScores::from_toml(&text), scores);
        // The same day keeps the table, another one empties it.
        scores.turn_to(date);
        assert_eq!(scores.table(HighScores::TODAY).best(), 700);
        scores.turn_to(Date { day: 28, ..date });
        assert_eq!(scores.table(HighScores::TODAY).best(), 0);
        assert_eq!(scores.day(), Some(Date { day: 28, ..date }));
        // A damaged day is no day: the table begins again at the next one known.
        for damaged in ["", "2026", "2026-12", "y-1-2", "2026-m-2", "2026-1-d"] {
            assert_eq!(HighScores::from_toml(&text.replace("2026-12-27", damaged)).day(), None, "{damaged}");
        }
    }

    #[test]
    fn a_damaged_file_keeps_the_good_rows_in_order() {
        let text = "version = 1\nblossoms-4 = [\"AAA 10\", \"bad\", \"BBB 30\", \"CCC x\", \"DDD20\", CCC 5, \"ab 5\", \"AB\", \"EEE 7]\n\
                    blossoms-9 = [\"OUT 99\"]\nblossoms-x = [\"OUT 99\"]\nblossoms-3 = \"NOT 1\"\nother = 1\nnoise\n";
        let scores = HighScores::from_toml(text);
        let rows: Vec<u32> = scores.table(4).entries().iter().map(|entry| entry.score).collect();
        assert_eq!(rows, [30, 10]);
        assert_eq!(scores.table(6).best(), 0, "blossoms-9 is out of range and is not clamped");
        assert_eq!(scores.table(3).best(), 0, "a value that is not an array is ignored");
    }

    #[test]
    fn a_file_of_another_version_or_without_one_gives_empty_tables() {
        assert_eq!(HighScores::from_toml("version = 2\nblossoms-3 = [\"AAA 10\"]\n"), HighScores::default());
        assert_eq!(HighScores::from_toml("blossoms-3 = [\"AAA 10\"]\n"), HighScores::default());
        assert_eq!(HighScores::from_toml("version = x\n"), HighScores::default());
    }

    #[test]
    fn initials_are_typed_with_the_arrows_and_written_with_enter_on_the_last() {
        let mut typing = InitialsEntry::default();
        assert_eq!(typing.initials(), initials("AAA"));
        assert_eq!(typing.press(Press::Down), None, "from A down wraps to the space");
        assert_eq!(typing.initials(), initials(" AA"));
        typing.press(Press::Up);
        typing.press(Press::Up);
        assert_eq!(typing.initials(), initials("BAA"));
        assert_eq!(typing.press(Press::Confirm), None);
        assert_eq!(typing.cursor(), 1);
        typing.press(Press::Right);
        typing.press(Press::Right);
        assert_eq!(typing.cursor(), 2, "the cursor stops on the last letter");
        typing.press(Press::Left);
        typing.press(Press::Back);
        typing.press(Press::Back);
        assert_eq!(typing.cursor(), 0, "and on the first");
        typing.press(Press::Right);
        typing.press(Press::Right);
        assert_eq!(typing.press(Press::Confirm), Some(initials("BAA")));
    }

    /// An in-memory store, like the real ones but without a file.
    #[derive(Default)]
    struct Memory(Option<String>);

    impl ScoresStore for Memory {
        fn load_scores(&mut self) -> HighScores {
            self.0.as_deref().map_or_else(HighScores::default, HighScores::from_toml)
        }

        fn save_scores(&mut self, scores: &HighScores) {
            self.0 = Some(scores.to_toml());
        }
    }

    #[test]
    fn the_tables_survive_a_store_and_a_damaged_store_gives_what_it_can() {
        // Given a store with nothing in it
        let mut store = Memory::default();
        assert_eq!(store.load_scores(), HighScores::default(), "nothing saved: empty tables");
        // When tables for three and five blossoms are saved
        let mut scores = HighScores::default();
        scores.table_mut(3).insert(row("DG.", 1200));
        scores.table_mut(5).insert(row("ZZZ", 40));
        store.save_scores(&scores);
        // Then they come back as they were
        assert_eq!(store.load_scores(), scores);
        // And a store whose text was damaged gives back the good rows, or nothing, without failing
        store.0 = store.0.map(|text| text.replace("ZZZ 40", "zz 40"));
        assert_eq!(store.load_scores().table(3).best(), 1200);
        assert_eq!(store.load_scores().table(5).best(), 0);
        store.0 = Some("\u{0}garbage".to_owned());
        assert_eq!(store.load_scores(), HighScores::default());
    }

    #[test]
    fn the_tables_say_where_a_season_would_go_for_each_number_of_blossoms() {
        let mut scores = HighScores::default();
        scores.table_mut(4).insert(row("TOP", 500));
        assert_eq!(scores.rank(4, 600), Some(0));
        assert_eq!(scores.rank(4, 500), Some(1), "an equal score goes below");
        assert_eq!(scores.rank(2, 1), Some(0), "another table");
        assert_eq!(scores.rank(4, 0), None);
    }

    #[test]
    fn the_letters_being_typed_can_be_read_one_by_one() {
        let mut typing = InitialsEntry::default();
        typing.press(Press::Up);
        typing.press(Press::Right);
        typing.press(Press::Down);
        assert_eq!((typing.letter(0), typing.letter(1), typing.letter(2)), (1, LETTERS.len() - 1, 0));
    }

    #[test]
    fn whoever_is_in_a_hurry_presses_enter_three_times() {
        let mut typing = InitialsEntry::default();
        assert_eq!(typing.press(Press::Confirm), None);
        assert_eq!(typing.press(Press::Confirm), None);
        assert_eq!(typing.press(Press::Confirm), Some(initials("AAA")));
    }
}
