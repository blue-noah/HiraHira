//! The scroll of the high scores (ADR 0027): the table of the ten best seasons for one number of
//! blossoms, on washi paper like the menu's.
//!
//! It is unrolled in two ways:
//!
//! - **from the title screen**, by the Scores petal, over the dimmed pond: the table of the blossoms
//!   chosen in the settings comes first, and ← and → turn to the tables of the other numbers of
//!   blossoms, from 2 to 6, and of today's garden before them (ADR 0040). Esc or Enter roll it up and the pond comes back;
//! - **when a season enters a table**, at the sweep: the season's row is already in its place, and
//!   the player types three initials in it. ↑ and ↓ walk the letters, → or Enter go to the next one,
//!   ← or Esc go back; Enter on the third letter writes them. The row then stays lit in the table,
//!   and Enter, Esc or a tap roll the scroll up: the sweep goes on and the next season begins.
//!
//! Here live the tables, the typing and the transitions; [`ScoresView`] says what to draw, in cells
//! from the centre of the paper with y upwards, like [`crate::MenuView`]. Saving the tables is up to
//! the app, through [`crate::ScoresStore`].

use core::time::Duration;

use hirahira_garden::Date;

use crate::high_scores::{Entry, HighScores, INITIALS, InitialsEntry, ROWS};
use crate::menu::{Area, Press};
use crate::motion::{approach, smoothstep};
use crate::settings::Settings;
use crate::title::Hint;

/// Something that happened on the scroll, for the sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScoresEvent {
    /// The scroll unrolls from the title screen.
    Opened,
    /// A season has entered a table: the scroll unrolls for the initials.
    Honoured,
    /// The letter being chosen has changed: its place in [`crate::LETTERS`].
    Letter(u8),
    /// The cursor has moved to another letter, counted from 0.
    Moved(u8),
    /// The initials are written in the table.
    Written,
    /// Another table is shown: its number of blossoms.
    Table(u8),
    /// The scroll rolls up.
    Closed,
}

/// Where the player goes when the scroll rolls up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Back {
    /// Back to the pond of the title screen.
    Pond,
    /// Back to the game: the sweep goes on.
    Game,
}

/// What a key or a tap has done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScoresOutcome {
    /// Nothing that concerns the app.
    Nothing,
    /// The initials are written: the tables have changed and are to be saved.
    Written,
    /// The scroll rolls up.
    Closed(Back),
}

/// What to draw of the scroll in a frame. Measurements are field cells from the centre of the
/// paper, with y upwards.
#[derive(Clone, Debug, PartialEq)]
pub struct ScoresView {
    /// How unrolled it is, from 0, rolled up under the rod, to 1, open.
    pub unrolled: f32,
    /// The number of blossoms of the table shown, or [`HighScores::TODAY`].
    pub blossoms: u8,
    /// The day of the table of today's garden, when it is the one shown.
    pub day: Option<Date>,
    /// The rows of the table, from the best; `None` where the table has no row yet. While the
    /// initials are typed, the season's row is already in its place, with the letters as they are.
    pub rows: [Option<Entry>; ROWS],
    /// The row of the season, while its initials are typed or just after: it has the marker and the
    /// wash.
    pub chosen: Option<usize>,
    /// The wash of the chosen row.
    pub wash: Area,
    /// How present the marker and the wash are, from 0 to 1: they come in softly.
    pub glow: f32,
    /// While the initials are typed, the letter being chosen, from 0 to 2: it slides between two.
    pub cursor: Option<f32>,
    /// There is a table with fewer blossoms, and one with more: the ‹ › signs, only from the title
    /// screen.
    pub less: bool,
    /// See [`ScoresView::less`].
    pub more: bool,
    /// The line at the bottom: which keys do what.
    pub hint: &'static str,
}

impl ScoresView {
    /// The title, at the top in the centre.
    pub const TITLE: &'static str = "Best seasons";
    /// The title of the table of today's garden.
    pub const TODAY_TITLE: &'static str = "Today's garden";
    /// The paper: as large as the menu's without the atlas.
    pub const PAPER: Area = PAPER;
    /// The vertical centre of the title.
    pub const TITLE_Y: f32 = 3.45;
    /// The vertical centre of the line with the number of blossoms.
    pub const TABLE_Y: f32 = 2.7;
    /// Where the ‹ › signs are, beside the number of blossoms.
    pub const LESS_X: f32 = -1.55;
    /// See [`ScoresView::LESS_X`].
    pub const MORE_X: f32 = 1.55;
    /// The little flower that marks the season's row.
    pub const MARKER_X: f32 = -2.3;
    /// Where the rank ends, on the right.
    pub const RANK_X: f32 = -1.6;
    /// The centre of the first letter of the initials, and how far apart the letters are.
    pub const LETTERS_X: f32 = -1.05;
    /// See [`ScoresView::LETTERS_X`].
    pub const LETTER_STEP: f32 = 0.4;
    /// Where the score ends, on the right.
    pub const SCORE_X: f32 = 2.2;
    /// The vertical centre of the hint at the bottom.
    pub const HINT_Y: f32 = -3.5;
    /// The hints from the title screen: for the keys and for a finger, like the next ones.
    pub const BROWSE_HINT: [&'static str; 2] = ["Esc to go back", "Tap to go back"];
    /// The hints while the initials are typed.
    pub const TYPING_HINT: [&'static str; 2] =
        ["Up and down for letters \u{b7} Enter to go on", "Swipe for letters \u{b7} Tap to go on"];
    /// The hints once they are written.
    pub const WRITTEN_HINT: [&'static str; 2] = ["Enter to play on", "Tap to play on"];
    /// The hints once they are written after today's garden, which leads back to the pond.
    pub const TODAY_HINT: [&'static str; 2] = ["Enter to go back", "Tap to go back"];

    /// The vertical centre of the row `row`, from 0 at the top.
    #[must_use]
    pub fn row_y(row: usize) -> f32 {
        let row = f32::from(u8::try_from(row).unwrap_or(u8::MAX));
        ROW_TOP - ROW_STEP * row
    }

    /// The whole row `row`, from one edge of the paper to the other.
    #[must_use]
    pub fn band(row: usize) -> Area {
        Area { x: 0.0, y: Self::row_y(row), half_width: PAPER.half_width, half_height: ROW_STEP / 2.0 }
    }

    /// Where a touch or a click turns to the table with fewer blossoms.
    #[must_use]
    pub const fn less_area() -> Area {
        Area { x: Self::LESS_X, y: Self::TABLE_Y, half_width: SIGN_REACH, half_height: SIGN_REACH }
    }

    /// Where a touch or a click turns to the table with more blossoms.
    #[must_use]
    pub const fn more_area() -> Area {
        Area { x: Self::MORE_X, y: Self::TABLE_Y, half_width: SIGN_REACH, half_height: SIGN_REACH }
    }
}

/// The paper, as the menu's without the atlas.
const PAPER: Area = Area { x: 0.0, y: 0.0, half_width: 2.8, half_height: 4.1 };
/// The first row and the distance between two.
const ROW_TOP: f32 = 1.95;
const ROW_STEP: f32 = 0.5;
/// How far around a ‹ › sign a touch still turns the table: a finger is thick.
const SIGN_REACH: f32 = 0.45;
/// How long it takes to unroll, or to roll up: as the menu.
const UNROLL_SECONDS: f32 = 0.5;
/// How quickly the cursor slides and the marker comes in.
const CURSOR_RATE: f32 = 14.0;
const GLOW_RATE: f32 = 4.0;

/// The season whose initials are being typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Typing {
    points: u32,
    rank: usize,
    entry: InitialsEntry,
}

/// The scroll of the high scores, with the tables it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Scores {
    tables: HighScores,
    /// The tables as they were last read from where they are kept.
    stored: HighScores,
    open: bool,
    /// Unrolled from the title screen, not for a season.
    browsing: bool,
    /// The number of blossoms of the table shown.
    blossoms: u8,
    typing: Option<Typing>,
    /// The row just written, lit.
    written: Option<usize>,
    /// How unrolled it is, from 0 to 1, without the curve.
    shown: f32,
    cursor: f32,
    glow: f32,
    /// Whether the hints speak of the keys or of a finger.
    says: Hint,
    events: Vec<ScoresEvent>,
}

impl Scores {
    /// The scroll, rolled up, with these tables.
    #[must_use]
    pub fn new(tables: HighScores) -> Self {
        Self {
            stored: tables.clone(),
            tables,
            open: false,
            browsing: false,
            blossoms: Settings::FEWEST,
            typing: None,
            written: None,
            shown: 0.0,
            cursor: 0.0,
            glow: 0.0,
            says: Hint::Keys,
            events: Vec::new(),
        }
    }

    /// The tables, as they are now: to be saved.
    #[must_use]
    pub const fn tables(&self) -> &HighScores {
        &self.tables
    }

    /// The tables where they are kept are now `stored`: another tab may have written in them, and what
    /// it wrote enters these, beside what has changed here ([`HighScores::joined`]). To be called
    /// before looking for a place in them and before saving.
    pub fn meet(&mut self, stored: HighScores) {
        let written =
            self.written.and_then(|row| self.tables.table(self.blossoms).entries().get(row).copied());
        self.tables = self.tables.joined(&self.stored, &stored);
        self.stored = stored;
        let table = self.tables.table(self.blossoms);
        self.written = written.and_then(|entry| table.entries().iter().rposition(|row| *row == entry));
        if let Some(typing) = &mut self.typing {
            typing.rank = table.rank(typing.points).unwrap_or(ROWS - 1);
        }
    }

    /// The tables have been saved, and what is kept is now `stored`: as read again, because saving
    /// can fail.
    pub fn kept(&mut self, stored: HighScores) {
        self.stored = stored;
    }

    /// It is the day `date`: see [`HighScores::turn_to`].
    pub fn turn_to(&mut self, date: Date) {
        self.tables.turn_to(date);
    }

    /// The best score of the table for `blossoms`: the "HI".
    #[must_use]
    pub fn best(&self, blossoms: u8) -> u32 {
        self.tables.table(blossoms).best()
    }

    /// The scroll is unrolled and receives the keys, the mouse and the touches.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// The initials of a season are being typed.
    #[cfg(test)]
    #[must_use]
    pub const fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// Unrolls the scroll from the title screen, on the table for `blossoms`.
    pub fn browse(&mut self, blossoms: u8) {
        self.unroll(blossoms, true);
        self.events.push(ScoresEvent::Opened);
    }

    /// A season with `points` has ended with `blossoms` in play: if it enters the table, the scroll
    /// unrolls with its row in place for the initials, and the answer is true. Otherwise nothing
    /// happens.
    pub fn season_over(&mut self, blossoms: u8, points: u32) -> bool {
        let Some(rank) = self.tables.rank(blossoms, points) else { return false };
        self.unroll(blossoms, false);
        self.typing = Some(Typing { points, rank, entry: InitialsEntry::default() });
        self.events.push(ScoresEvent::Honoured);
        true
    }

    fn unroll(&mut self, blossoms: u8, browsing: bool) {
        self.open = true;
        self.browsing = browsing;
        self.blossoms = blossoms.clamp(HighScores::TODAY, Settings::MOST);
        self.typing = None;
        self.written = None;
        self.cursor = 0.0;
        self.glow = 0.0;
    }

    /// A key, as the menu's: see the module.
    pub fn press(&mut self, press: Press) -> ScoresOutcome {
        if !self.open {
            return ScoresOutcome::Nothing;
        }
        if let Some(typing) = &mut self.typing {
            let cursor = typing.entry.cursor();
            let Some(initials) = typing.entry.press(press) else {
                let entry = typing.entry;
                if matches!(press, Press::Up | Press::Down) {
                    let letter = entry.letter(entry.cursor());
                    self.events.push(ScoresEvent::Letter(u8::try_from(letter).unwrap_or(u8::MAX)));
                } else if entry.cursor() != cursor {
                    self.events.push(ScoresEvent::Moved(u8::try_from(entry.cursor()).unwrap_or(u8::MAX)));
                }
                return ScoresOutcome::Nothing;
            };
            let entry = Entry { initials, score: typing.points };
            self.typing = None;
            self.written = self.tables.table_mut(self.blossoms).insert(entry);
            self.events.push(ScoresEvent::Written);
            return ScoresOutcome::Written;
        }
        match press {
            Press::Confirm | Press::Back => self.close(),
            Press::Left | Press::Right if self.browsing => {
                let blossoms = if press == Press::Left {
                    self.blossoms.saturating_sub(1).max(HighScores::TODAY)
                } else {
                    (self.blossoms + 1).min(Settings::MOST)
                };
                if blossoms != self.blossoms {
                    self.blossoms = blossoms;
                    self.events.push(ScoresEvent::Table(blossoms));
                }
                ScoresOutcome::Nothing
            }
            Press::Left | Press::Right | Press::Up | Press::Down => ScoresOutcome::Nothing,
        }
    }

    /// A touch or a click on the paper, in cells from its centre. While the initials are typed it
    /// goes on to the next letter, as Enter; from the title screen the ‹ › signs turn the table and
    /// anywhere else rolls the scroll up; after the initials it rolls the scroll up.
    pub fn tap(&mut self, x: f32, y: f32) -> ScoresOutcome {
        let press = if self.typing.is_some() {
            Press::Confirm
        } else if self.browsing && ScoresView::less_area().contains(x, y) {
            Press::Left
        } else if self.browsing && ScoresView::more_area().contains(x, y) {
            Press::Right
        } else {
            Press::Back
        };
        self.press(press)
    }

    /// Writes the season's row straight away, with the initials as they are: Q has been answered
    /// with yes while they were typed, and the season's points are not lost. Returns true if a row
    /// was written.
    pub fn write_now(&mut self) -> bool {
        let Some(typing) = self.typing.take() else { return false };
        let entry = Entry { initials: typing.entry.initials(), score: typing.points };
        self.written = self.tables.table_mut(self.blossoms).insert(entry);
        self.events.push(ScoresEvent::Written);
        true
    }

    /// The tables with the row being typed, its initials as they are: what to save when the game goes
    /// to the background and may not come back. The player goes on typing. None if no row is.
    #[must_use]
    pub fn draft(&self) -> Option<HighScores> {
        let typing = self.typing.as_ref()?;
        let mut tables = self.tables.clone();
        let entry = Entry { initials: typing.entry.initials(), score: typing.points };
        tables.table_mut(self.blossoms).insert(entry);
        Some(tables)
    }

    fn close(&mut self) -> ScoresOutcome {
        self.open = false;
        self.events.push(ScoresEvent::Closed);
        ScoresOutcome::Closed(if self.browsing { Back::Pond } else { Back::Game })
    }

    /// The hints speak of what the player uses: the keys or a finger.
    pub const fn say(&mut self, hint: Hint) {
        self.says = hint;
    }

    /// What has happened since the last call, for the sounds.
    pub fn take_events(&mut self) -> Vec<ScoresEvent> {
        core::mem::take(&mut self.events)
    }

    /// Lets `elapsed` of real time pass: the scroll unrolls or rolls up, the cursor slides, the
    /// marker comes in.
    pub fn advance(&mut self, elapsed: Duration) {
        let seconds = elapsed.as_secs_f32();
        let step = seconds / UNROLL_SECONDS;
        self.shown = if self.open { (self.shown + step).min(1.0) } else { (self.shown - step).max(0.0) };
        let cursor = self.typing.map_or(self.cursor, |typing| cursor_place(typing.entry.cursor()));
        approach(&mut self.cursor, cursor, CURSOR_RATE, seconds);
        let lit = self.typing.is_some() || self.written.is_some();
        approach(&mut self.glow, if lit { 1.0 } else { 0.0 }, GLOW_RATE, seconds);
    }

    /// What to draw: nothing if the scroll is fully rolled up.
    #[must_use]
    pub fn view(&self) -> Option<ScoresView> {
        if self.shown <= 0.0 {
            return None;
        }
        let table = self.tables.table(self.blossoms);
        let mut entries = table.entries().to_vec();
        if let Some(typing) = self.typing {
            let entry = Entry { initials: typing.entry.initials(), score: typing.points };
            entries.insert(typing.rank.min(entries.len()), entry);
        }
        let chosen = self.typing.map(|typing| typing.rank).or(self.written);
        let [keys, tap] = if self.typing.is_some() {
            ScoresView::TYPING_HINT
        } else if self.browsing {
            ScoresView::BROWSE_HINT
        } else if self.blossoms == HighScores::TODAY {
            ScoresView::TODAY_HINT
        } else {
            ScoresView::WRITTEN_HINT
        };
        let hint = if self.says == Hint::Tap { tap } else { keys };
        let row = chosen.unwrap_or(0);
        Some(ScoresView {
            unrolled: smoothstep(self.shown),
            blossoms: self.blossoms,
            day: self.tables.day().filter(|_| self.blossoms == HighScores::TODAY),
            rows: core::array::from_fn(|index| entries.get(index).copied()),
            chosen,
            wash: Area { half_height: ROW_STEP / 2.0 * self.glow, ..ScoresView::band(row) },
            glow: self.glow,
            cursor: self.typing.map(|_| self.cursor),
            less: self.browsing && self.blossoms > HighScores::TODAY,
            more: self.browsing && self.blossoms < Settings::MOST,
            hint,
        })
    }
}

/// The cursor on the letter `letter`, as a number to slide.
fn cursor_place(letter: usize) -> f32 {
    f32::from(u8::try_from(letter.min(INITIALS - 1)).unwrap_or(0))
}

#[cfg(test)]
mod tests;
