//! Today's garden (ADR 0040) on a machine that may not know what day it is.
//!
//! A stock A1200 has no clock that runs while it is off: AmigaDOS then takes the date from the disk
//! it starts from, which looks like a good one and is not. So the day comes from the battery-backed
//! clock alone, `battclock.resource`; without one, the player says what day it is every time, going
//! through the day, the month and the year before the garden begins. The date is always written on
//! the card, clock or not, and can be changed.
//!
//! The card that Play opens has six lines ([`Line`]); what the keys do to them is here, how they are
//! drawn in `pond/screen/panel.rs`.

use hirahira_core::today_seed;
use hirahira_garden::Date;

/// The day of the first version with today's garden: no earlier one is believed, nor chosen.
const FIRST: Date = Date { year: 2026, month: 12, day: 27 };
/// The last year that can be chosen: the clock of the Amiga, 32 bits of seconds, ends in 2114.
const LAST_YEAR: i32 = 2099;

/// The lines of the card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Line {
    /// The endless game.
    #[default]
    Endless,
    /// Today's garden.
    Today,
    Day,
    Month,
    Year,
    Back,
}

impl Line {
    pub const ALL: [Self; 6] = [Self::Endless, Self::Today, Self::Day, Self::Month, Self::Year, Self::Back];

    /// The line `down` lines below, or above: at the ends it stays.
    #[must_use]
    pub fn moved(self, down: i32) -> Self {
        let line = (self as i32 + down).clamp(0, Self::ALL.len() as i32 - 1);
        Self::ALL[line.unsigned_abs() as usize]
    }
}

/// What to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    Endless,
    /// The garden of this day.
    Today(Date),
}

impl Play {
    /// The seed of today's garden, the same everywhere; none for the endless game.
    #[must_use]
    pub fn seed(self) -> Option<u32> {
        match self {
            Self::Endless => None,
            Self::Today(Date { year, month, day }) => Some(today_seed(year.unsigned_abs(), month, day)),
        }
    }
}

/// What a key did to the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Nothing.
    Still,
    /// The card is to be drawn again.
    Changed,
    /// The card goes away.
    Close,
    /// The card goes away and a game begins.
    Play(Play),
}

/// The card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub line: Line,
    pub date: Date,
    /// The day comes from a clock: the garden begins without asking.
    known: bool,
}

impl Card {
    /// The card just opened: `clock` is the day of the battery-backed clock, if there is one, and
    /// `last` that of the last garden played, from which the player starts otherwise.
    #[must_use]
    pub fn new(clock: Option<Date>, last: Option<Date>) -> Self {
        let clock = clock.filter(|&date| possible(date));
        let date = clock.or(last.filter(|&date| possible(date))).unwrap_or(FIRST);
        Self { line: Line::default(), date, known: clock.is_some() }
    }

    /// Moves by `right` and `down`, or confirms the line.
    #[must_use]
    pub fn step(&mut self, (right, down): (i32, i32), confirm: bool) -> Step {
        let before = *self;
        if confirm {
            match self.line {
                Line::Endless => return Step::Play(Play::Endless),
                Line::Today if self.known => return Step::Play(Play::Today(self.date)),
                // The player says the day, one part after the other.
                Line::Today | Line::Day | Line::Month => self.line = self.line.moved(1),
                Line::Year => return Step::Play(Play::Today(self.date)),
                Line::Back => return Step::Close,
            }
        } else if down != 0 {
            self.line = self.line.moved(down);
        } else {
            self.date = turned(self.date, self.line, right);
        }
        if *self == before { Step::Still } else { Step::Changed }
    }
}

/// The days of the month of `date`.
const fn days(Date { year, month, .. }: Date) -> u8 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `date` with the part of line `line` moved by `step`: the days and the months go round, and a day
/// that the month does not have becomes its last.
fn turned(mut date: Date, line: Line, step: i32) -> Date {
    let round = |value: u8, most: u8| {
        let turned = (i32::from(value) - 1 + step).rem_euclid(i32::from(most)) + 1;
        u8::try_from(turned).unwrap_or(1)
    };
    match line {
        Line::Day => date.day = round(date.day, days(date)),
        Line::Month => date.month = round(date.month, 12),
        Line::Year => date.year = (date.year + step).clamp(FIRST.year, LAST_YEAR),
        Line::Endless | Line::Today | Line::Back => {}
    }
    date.day = date.day.min(days(date));
    date
}

/// Whether `date` can be today: a day there is, not before this version of the game.
fn possible(date: Date) -> bool {
    let key = |date: Date| (date.year, date.month, date.day);
    (1..=12).contains(&date.month)
        && (1..=days(date)).contains(&date.day)
        && key(date) >= key(FIRST)
        && date.year <= LAST_YEAR
}

/// The day of `seconds` since the first of January 1978, as the Amiga counts them.
#[must_use]
pub const fn date(seconds: u32) -> Date {
    // From 1 January 1970 to 1978: 2922 days.
    Date::from_unix_seconds(seconds as i64 + 2922 * 86_400)
}

/// The day of the battery-backed clock, if there is one.
#[cfg(target_arch = "m68k")]
#[optimize(size)]
pub fn clock() -> Option<Date> {
    crate::sys::battclock::read().map(date)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: Date = Date { year: 2027, month: 1, day: 31 };

    /// Presses Return until something other than a change happens: the lines gone through.
    fn confirm(card: &mut Card) -> (Vec<Line>, Step) {
        let mut lines = Vec::new();
        loop {
            match card.step((0, 0), true) {
                Step::Changed => lines.push(card.line),
                step => return (lines, step),
            }
        }
    }

    #[test]
    fn with_a_clock_todays_garden_begins_at_once() {
        let mut card = Card::new(Some(DAY), None);
        assert_eq!(card.step((0, 1), false), Step::Changed);
        assert_eq!(card.step((0, 0), true), Step::Play(Play::Today(DAY)));
    }

    #[test]
    fn without_a_clock_the_player_goes_through_the_whole_date_every_time() {
        let mut card = Card::new(None, Some(DAY));
        assert_eq!(card.date, DAY, "from the last garden played");
        card.line = Line::Today;
        let (lines, step) = confirm(&mut card);
        assert_eq!(lines, [Line::Day, Line::Month, Line::Year]);
        assert_eq!(step, Step::Play(Play::Today(DAY)));
        assert_eq!(Card::new(None, None).date, FIRST);
    }

    #[test]
    fn an_impossible_clock_is_no_clock() {
        for clock in [date(0), Date { year: 2026, month: 12, day: 26 }, Date { year: 2100, month: 1, day: 1 }]
        {
            assert_eq!(Card::new(Some(clock), None), Card::new(None, None), "{clock:?}");
        }
        for (month, day) in [(0, 1), (13, 1), (2, 29), (4, 31), (5, 0)] {
            assert!(!possible(Date { year: 2027, month, day }), "{month} {day}");
        }
        assert!(possible(Date { year: 2028, month: 2, day: 29 }) && possible(FIRST));
    }

    #[test]
    fn the_endless_game_is_the_first_line_and_back_the_last() {
        let mut card = Card::new(None, None);
        assert_eq!(card.step((0, 0), true), Step::Play(Play::Endless));
        assert_eq!(card.step((0, -1), false), Step::Still);
        assert_eq!(card.step((1, 0), false), Step::Still, "nothing to change on this line");
        for _ in 0..9 {
            let _ = card.step((0, 1), false);
        }
        assert_eq!((card.line, card.step((0, 0), true)), (Line::Back, Step::Close));
    }

    #[test]
    fn the_days_and_the_months_go_round_and_the_day_stays_in_its_month() {
        let turn = |date, line, step| {
            let Date { year, month, day } = turned(date, line, step);
            (year, month, day)
        };
        assert_eq!(turn(DAY, Line::Day, 1), (2027, 1, 1));
        assert_eq!(turn(DAY, Line::Month, 1), (2027, 2, 28));
        assert_eq!(turn(DAY, Line::Month, -1), (2027, 12, 31));
        assert_eq!(turn(DAY, Line::Year, -5), (2026, 1, 31));
        assert_eq!(turn(Date { year: 2028, month: 2, day: 29 }, Line::Year, 1), (2029, 2, 28));
        assert_eq!(turn(Date { year: 2099, month: 4, day: 1 }, Line::Year, 1), (2099, 4, 1));
        assert_eq!(turn(Date { year: 2099, month: 4, day: 1 }, Line::Day, -1), (2099, 4, 30));
    }

    #[test]
    fn the_seed_is_that_of_every_other_machine() {
        assert_eq!(Play::Today(DAY).seed(), Some(today_seed(2027, 1, 31)));
        assert_eq!(Play::Endless.seed(), None);
        assert_eq!(date(0), Date { year: 1978, month: 1, day: 1 });
    }
}
