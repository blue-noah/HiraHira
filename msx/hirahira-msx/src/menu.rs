//! The menu before the game, its settings, the day of today's garden, the pause, the question before leaving
//! the game, and the best scores. The scores and the settings stay when the MSX is off if the [`cartridge`]
//! can keep them.
//!
//! They are written in light ink on the veil of the field, which is empty then, with a blossom beside the
//! chosen row: the falling pair's sprite. Up and down move it, the space bar, Return or the first
//! button of the joystick choose, Esc or the second button go back; left and right change the row's value. M
//! switches the sound everywhere.
//!
//! The texts are in three sheets, and the VRAM has room for one: the menu's stays during the games, and
//! the others are loaded when they are needed ([`Menu::sheet`]).

use hirahira_core::{Pace, Rules, Speed, today_seed};

use crate::cartridge::{Cartridge, Record};
use crate::controls::{self, BACK, CHOOSE, DOWN, LESS, MORE, NO, OPEN_MENU, PAUSE, QUIT, SOUND, UP, YES};
use crate::screen::{FIELD_WIDTH, Text, assets, clean, write_number, write_text};
use crate::vdp::{self, Part, port_in, port_out};
use crate::{marks, note, screen, sound};

/// The frames an arrow is held before it moves again, and then between a move and the next.
const FIRST_REPEAT: u8 = 24;
const REPEAT: u8 = 10;

/// The first row of the choices, the next one's distance, and where their words start and their values end.
const ROWS_Y: u16 = assets::FIELD_Y + 64;
const ROW: u16 = 26;
const WORDS_X: u16 = assets::FIELD_X + 26;
const VALUES_X: u16 = assets::FIELD_X + FIELD_WIDTH - 4;
const MARKER_X: u16 = assets::FIELD_X + 6;
/// The question, above its answers, and what is said of the day.
const QUESTION_Y: u16 = assets::FIELD_Y + 36;
const HINT_Y: u16 = assets::FIELD_Y + 32;
/// The pause: what it is, and how to resume, with the keyboard or the joystick; then how the joystick leaves.
const PAUSED: [(Text, u16); 5] = [
    (assets::PAUSED, assets::FIELD_Y + 32),
    (assets::PRESS, assets::FIELD_Y + 72),
    (assets::OR_BUTTONS, assets::FIELD_Y + 91),
    (assets::TO_RESUME, assets::FIELD_Y + 107),
    (assets::TO_LEAVE, assets::FIELD_Y + 146),
];
/// The frames that the joystick's second button is held to leave from the pause: with the first one just
/// after it, it resumes.
const LEAVE_FRAMES: u8 = 2 * hirahira_controls::TOGETHER_TICKS;
/// The heading of the scores, which ones they are, the first of them and the distance to the next.
const HEADING_Y: u16 = assets::FIELD_Y + 8;
const WHICH_Y: u16 = assets::FIELD_Y + 24;
const SCORES_Y: u16 = assets::FIELD_Y + 42;
const SCORE_ROW: u16 = 14;
/// Below the last score: whether the cartridge keeps them.
const KEPT_Y: u16 = assets::FIELD_Y + 181;
const MIDDLE: u16 = assets::FIELD_X + FIELD_WIDTH / 2;

/// The lists of rows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum List {
    Menu,
    Answers,
    Settings,
    Day,
}

impl List {
    /// The words of the rows, and how many of them, from the first, have a value.
    const fn rows(self) -> (&'static [Text], u8) {
        match self {
            Self::Menu => (&[assets::PLAY, assets::TODAY, assets::SETTINGS, assets::SCORES], 0),
            Self::Answers => (&[assets::YES, assets::NO], 0),
            Self::Settings => (&[assets::BLOSSOMS, assets::PACE, assets::SOUND, assets::AMBIENCE], 4),
            Self::Day => (&[assets::DAY, assets::MONTH, assets::YEAR, assets::BEGIN], 3),
        }
    }
}
/// The row of the day that plays, and that of the sound in the settings.
const BEGIN: u8 = 3;
const SOUND_ROW: u8 = 2;

static PACES: [Text; 5] = [assets::BREEZE, assets::GENTLE, assets::STEADY, assets::BRISK, assets::STORM];
/// Made at compile time, as the rules: their functions would take half a KB.
static SPEEDS: [Speed; 5] = [
    Pace::Breeze.speed(),
    Pace::Gentle.speed(),
    Pace::Steady.speed(),
    Pace::Brisk.speed(),
    Pace::Storm.speed(),
];
static ENDLESS: Rules = Rules::endless(4, Pace::Steady);
static TODAY: Rules = Rules::today();

/// The tables: that of today's garden, then those of each number of blossoms, from 2 to 6.
const TABLES: u8 = 6;

/// What the cartridge keeps, with the best scores: table by table, the highest first, zero where there is none
/// yet. The settings are written in it only when it is saved. openMSX's script reads the scores.
#[unsafe(no_mangle)]
pub static mut KEPT: Record = Record::EMPTY;

/// The years that the clock can say and the player choose.
const FIRST_YEAR: u16 = 2026;
const LAST_YEAR: u16 = 2099;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Date {
    day: u8,
    month: u8,
    year: u16,
}

impl Date {
    /// Where the player starts from without a clock.
    const FIRST: Self = Self { day: 1, month: 1, year: FIRST_YEAR + 1 };

    fn last_day(self) -> u8 {
        match self.month {
            4 | 6 | 9 | 11 => 30,
            2 if self.year % 4 == 0 => 29,
            2 => 28,
            _ => 31,
        }
    }

    /// What the MSX's clock says, if it can be true: without its battery, or never set, it says a day of the
    /// eighties, or what is not a day.
    fn from_clock() -> Option<Self> {
        // The digits of the day, of the month and of the year, the units first, are in registers 7 to 12
        // of block 0 of the RP5C01. Register 13 chooses the block.
        const REGISTER: u8 = 0xB4;
        const DATA: u8 = 0xB5;
        let read = |register: u8| {
            // SAFETY: the ports of the clock, which nothing else uses, not even the BIOS's interrupt.
            unsafe {
                port_out(REGISTER, register);
                port_in(DATA) & 0x0F
            }
        };
        let mode = read(13);
        // SAFETY: as above. The register chosen is still 13.
        unsafe { port_out(DATA, mode & 0x0C) };
        let two = |register: u8| read(register) + read(register + 1) * 10;
        let date = Self { day: two(7), month: two(9), year: 1980 + u16::from(two(11)) };
        // SAFETY: as above.
        unsafe {
            port_out(REGISTER, 13);
            port_out(DATA, mode);
        }
        let known = (FIRST_YEAR..=LAST_YEAR).contains(&date.year)
            && (1..=12).contains(&date.month)
            && (1..=date.last_day()).contains(&date.day);
        known.then_some(date)
    }
}

/// `value` a step higher, `up`, or lower, from `first` to `last` and around.
fn turn(value: u8, up: bool, first: u8, last: u8) -> u8 {
    match (value, up) {
        (value, true) if value == last => first,
        (value, false) if value == first => last,
        (value, true) => value + 1,
        (value, false) => value - 1,
    }
}

/// [`Menu::play`], in the far bank ([`crate::far`]).
pub extern "C" fn open(menu: &mut Menu) {
    menu.play();
}

/// [`Menu::asks`], in the far bank.
pub extern "C" fn ask(menu: &mut Menu) {
    menu.leaves = menu.asks();
}

/// [`Menu::pauses`], in the far bank.
pub extern "C" fn pause(menu: &mut Menu) {
    menu.leaves = menu.pauses();
}

/// Takes the settings and the scores that the cartridge has kept, if it can keep them. In the far bank.
pub extern "C" fn recall(menu: &mut Menu) {
    let record = kept();
    if !menu.cartridge.open(record) {
        *record = Record::EMPTY;
        return;
    }
    // Written by this game, but maybe by another version of it.
    if (Rules::FEWEST_BLOSSOMS..=Rules::MOST_BLOSSOMS).contains(&record.blossoms) {
        menu.blossoms = record.blossoms;
    }
    if usize::from(record.pace) < PACES.len() {
        menu.pace = record.pace;
    }
    menu.table_date = Date { day: record.day, month: record.month, year: record.year };
    menu.muted = record.muted != 0;
    if menu.muted {
        sound::mute(true);
    }
    sound::surround(record.alone == 0);
}

/// The table of today's garden, after it has ended, in the far bank.
pub extern "C" fn results(menu: &mut Menu) {
    menu.save();
    menu.scores(0);
}

/// Puts [`Menu::score`] among the best of its table, if it is one of them. A game without points is
/// not kept. In the far bank.
pub extern "C" fn keep(menu: &mut Menu) {
    let mut score = menu.score;
    for place in best(menu.table()) {
        if score > *place {
            core::mem::swap(place, &mut score);
            menu.changed = true;
        }
    }
}

pub struct Menu {
    /// Grows while the menu waits, so that the player's time makes the seed of the game; or the seed of the
    /// day.
    pub seed: u32,
    /// The rules of the game chosen.
    pub rules: Rules,
    /// Whether the player wants to leave the game, after [`ask`] or [`pause`].
    pub leaves: bool,
    /// The points for [`keep`].
    pub score: u32,
    /// The varieties of blossoms and the place of the pace in [`PACES`].
    blossoms: u8,
    pace: u8,
    /// The day of today's garden, once the player has said that it is right.
    date: Option<Date>,
    /// The day of the table of today's garden.
    table_date: Date,
    /// The bank of the sheet of texts in the VRAM, and its address there.
    sheet: (u8, u16),
    /// The keys held at the last frame.
    held: u8,
    /// The frames before an arrow that is held moves again.
    wait: u8,
    /// The orders of the last frame.
    orders: u8,
    /// Where the scores and the settings are kept, and whether they have changed since.
    cartridge: Cartridge,
    changed: bool,
    /// Whether the sound was off then: M changes it in the games too.
    muted: bool,
}

impl Menu {
    pub const fn new() -> Self {
        Self {
            seed: 1,
            rules: Rules::REFERENCE,
            leaves: false,
            score: 0,
            blossoms: 4,
            pace: 2,
            date: None,
            table_date: Date::FIRST,
            sheet: (assets::MENU.bank, assets::MENU.address),
            held: u8::MAX,
            wait: 0,
            orders: 0,
            cartridge: Cartridge::new(),
            changed: false,
            muted: false,
        }
    }

    /// Gives the cartridge the scores and the settings, if they have changed. The music may wait for the
    /// flash, a moment as a rule and a second at most: never during a game.
    fn save(&mut self) {
        let muted = sound::muted();
        if !self.changed && muted == self.muted {
            return;
        }
        (self.changed, self.muted) = (false, muted);
        let record = kept();
        (record.blossoms, record.pace) = (self.blossoms, self.pace);
        (record.muted, record.alone) = (u8::from(muted), u8::from(!sound::ambience()));
        let Date { day, month, year } = self.table_date;
        (record.day, record.month, record.year) = (day, month, year);
        self.cartridge.save(record);
    }

    /// The table of the game.
    const fn table(&self) -> u8 {
        if self.rules.pairs != 0 { 0 } else { self.blossoms - 1 }
    }

    /// Shows the menu until the player chooses a game, and makes its rules.
    fn play(&mut self) {
        let mut row = 0;
        loop {
            self.save();
            self.sheet(assets::MENU);
            screen::clear_field();
            screen::title();
            note(marks::MENU);
            row = self.choose(List::Menu, row, 0).0;
            match row {
                0 => {
                    self.rules = ENDLESS;
                    self.rules.speed = SPEEDS[usize::from(self.pace) % SPEEDS.len()];
                    self.rules.varieties.initial = self.blossoms;
                    self.rules.varieties.max = self.blossoms;
                    break;
                }
                1 => {
                    if self.chooses_day() {
                        self.rules = TODAY;
                        break;
                    }
                }
                2 => {
                    self.sheet(assets::LISTS);
                    screen::clear_field();
                    note(marks::SETTINGS);
                    self.choose(List::Settings, 0, BACK);
                }
                _ => self.scores(self.blossoms - 1),
            }
        }
        // The words of the pause.
        self.sheet(assets::MENU);
        self.release();
        screen::clear_field();
        // The last thing: every frame waited changes the seed.
        if self.table() == 0 {
            let Date { day, month, year } = self.table_date;
            self.seed = today_seed(u32::from(year), month, day);
        }
    }

    /// Puts the sheet of texts `part` in the VRAM, if it is not there.
    fn sheet(&mut self, part: Part) {
        if self.sheet != (part.bank, part.address) {
            self.sheet = (part.bank, part.address);
            for block in 0..(part.length >> 8) as u8 {
                part.block(block).load(0, assets::MENU_Y + u16::from(block) << 8);
                if block & 7 == 7 {
                    sound::frame();
                }
            }
        }
    }

    /// Asks which day it is: whether the player plays its garden. The date always shows before the game,
    /// because the clock may be wrong and nothing in the MSX can tell; and when the clock says what
    /// cannot be, it is to be set.
    fn chooses_day(&mut self) -> bool {
        self.sheet(assets::DAYS);
        let known = self.date.or_else(Date::from_clock);
        let (heading, row) =
            if known.is_some() { (assets::TODAYS_GARDEN, BEGIN) } else { (assets::SET_THE_DATE, 0) };
        self.date = Some(known.unwrap_or(Date::FIRST));
        screen::clear_field();
        centre(heading, HEADING_Y);
        centre(assets::UTC, HINT_Y);
        note(marks::DAY);
        let plays = self.choose(List::Day, row, BACK).1 & BACK == 0;
        if !plays {
            // Nobody has confirmed this date: the next time the clock is looked at again.
            self.date = None;
        } else if let Some(date) = self.date {
            if date != self.table_date {
                self.table_date = date;
                best(0).fill(0);
            }
        }
        plays
    }

    /// Asks whether to leave the game, on the field, which hides it.
    fn asks(&mut self) -> bool {
        screen::clear_field();
        centre(assets::LEAVE, QUESTION_Y);
        note(marks::QUESTION);
        // The key that asked is still held: it must not answer.
        self.held = u8::MAX;
        // As on the desktop the blossom starts on "Yes", and Esc stays in the game.
        let (row, key) = self.choose(List::Answers, 0, BACK | YES | NO);
        // The joystick's first button is also the start of both, which must not leave the game.
        let both = self.release();
        screen::clear_field();
        !both && (key & YES != 0 || key & (BACK | NO) == 0 && row == 0)
    }

    /// Shows the best scores of `table`, and with left and right those of the others, until another key.
    fn scores(&mut self, mut table: u8) {
        self.sheet(assets::LISTS);
        loop {
            screen::clear_field();
            let digits = (assets::LIST_DIGITS.x, assets::LIST_DIGITS.y);
            if table == 0 {
                centre(assets::TODAYS_SCORES, HEADING_Y);
                let Date { day, month, year } = self.table_date;
                write_number(u32::from(day), digits, MIDDLE - 28, WHICH_Y);
                write_number(u32::from(month), digits, MIDDLE - 4, WHICH_Y);
                write_number(u32::from(year), digits, MIDDLE + 28, WHICH_Y);
            } else {
                centre(assets::BEST, HEADING_Y);
                write_text(assets::BLOSSOMS, WORDS_X - 8, WHICH_Y);
                write_number(u32::from(table) + 1, digits, VALUES_X - 14, WHICH_Y);
            }
            let best = best(table);
            if best.first() == Some(&0) {
                centre(assets::NONE_YET, ROWS_Y);
            }
            let mut y = SCORES_Y;
            for &mut score in best {
                if score == 0 {
                    break;
                }
                write_number(score, digits, MIDDLE, y);
                y += SCORE_ROW;
            }
            centre(if self.cartridge.keeps() { assets::KEPT } else { assets::NOT_KEPT }, KEPT_Y);
            note(marks::SCORES);
            let key = loop {
                let key = self.press();
                if key & (CHOOSE | BACK | LESS | MORE) != 0 || self.orders & QUIT != 0 {
                    break key;
                }
            };
            if key & (LESS | MORE) == 0 {
                break;
            }
            table = turn(table, key & MORE != 0, 0, TABLES - 1);
        }
    }

    /// The pause, on the field, which it hides, until the player resumes, with the music far away: whether
    /// the player leaves the game instead, after the question: with the joystick, by its second button alone.
    fn pauses(&mut self) -> bool {
        soften(true);
        let leaves = loop {
            screen::clear_field();
            for (words, y) in PAUSED {
                centre(words, y);
            }
            note(marks::PAUSED);
            self.save();
            // Whatever is held was not pressed for the pause.
            self.lets_go();
            let mut held = 0;
            while self.orders & (PAUSE | OPEN_MENU | QUIT) == 0 && held < LEAVE_FRAMES {
                held = if self.frame() == BACK { held + 1 } else { 0 };
            }
            if self.orders & PAUSE != 0 {
                break false;
            }
            if self.asks() {
                break true;
            }
        };
        soften(false);
        screen::clear_field();
        // The buttons that resumed must not turn the pair.
        self.lets_go();
        leaves
    }

    /// Waits until the joystick's buttons are up.
    fn lets_go(&mut self) {
        while self.frame() & (CHOOSE | BACK) != 0 {}
    }

    /// Lets the player choose among the rows of `list`, from the row `at`: the row, and the key that ended
    /// it, [`CHOOSE`] or one of `others`. On a row with a value, that key and left and right change it.
    #[inline(never)]
    fn choose(&mut self, list: List, mut at: u8, others: u8) -> (u8, u8) {
        let (rows, values) = list.rows();
        for row in 0..rows.len() as u8 {
            self.draw_row(list, row);
        }
        loop {
            screen::mark(MARKER_X as u8, (ROWS_Y - 2 + u16::from(at) * ROW) as u8);
            note(marks::ROW | at);
            let key = self.press();
            let valued = at < values;
            if key & others != 0 || key & CHOOSE != 0 && !valued {
                return (at, key);
            }
            if valued && key & (CHOOSE | LESS | MORE) != 0 {
                self.change(list, at, key & LESS == 0);
                self.draw_row(list, at);
                if list == List::Day && at != 0 {
                    // The month may have fewer days.
                    self.draw_row(list, 0);
                }
            } else if self.orders & SOUND != 0 && list == List::Settings {
                self.draw_row(list, SOUND_ROW);
            }
            // The blossom stops at the ends, so a key held too long goes nowhere.
            if key & UP != 0 {
                at = at.saturating_sub(1);
            }
            if key & DOWN != 0 && usize::from(at) + 1 < rows.len() {
                at += 1;
            }
        }
    }

    /// Writes a row of `list`: its words, and its value on the right.
    #[inline(never)]
    fn draw_row(&self, list: List, row: u8) {
        let y = ROWS_Y + u16::from(row) * ROW;
        let (rows, values) = list.rows();
        let words = rows[usize::from(row)];
        write_text(words, WORDS_X, y);
        if row >= values {
            return;
        }
        let left = WORDS_X + words.width;
        clean((left, y), (VALUES_X - left, assets::DIGIT_HEIGHT + 2));
        let on = |on| if on { assets::ON } else { assets::OFF };
        let word = match (list, row) {
            (List::Settings, 1) => PACES[usize::from(self.pace) % PACES.len()],
            (List::Settings, SOUND_ROW) => on(!sound::muted()),
            (List::Settings, 3) => on(sound::ambience()),
            _ => {
                let date = self.date.unwrap_or(Date::FIRST);
                let (number, digits) = match (list, row) {
                    (List::Settings, _) => (u16::from(self.blossoms), assets::LIST_DIGITS),
                    (_, 0) => (u16::from(date.day), assets::DAY_DIGITS),
                    (_, 1) => (u16::from(date.month), assets::DAY_DIGITS),
                    _ => (date.year, assets::DAY_DIGITS),
                };
                let wide = match number {
                    0..=9 => assets::DIGIT_WIDTH,
                    10..=99 => 2 * assets::DIGIT_WIDTH,
                    _ => 4 * assets::DIGIT_WIDTH,
                };
                write_number(u32::from(number), (digits.x, digits.y), VALUES_X - wide / 2, y);
                return;
            }
        };
        // On the same line as the words: "on" is lower than they are.
        write_text(word, VALUES_X - word.width, y + words.height.saturating_sub(word.height));
    }

    /// Changes the value of a row of `list`, `up` or down.
    #[inline(never)]
    fn change(&mut self, list: List, row: u8, up: bool) {
        self.changed |= list == List::Settings;
        match (list, row, &mut self.date) {
            (List::Day, _, Some(date)) => {
                match row {
                    0 => date.day = turn(date.day, up, 1, date.last_day()),
                    1 => date.month = turn(date.month, up, 1, 12),
                    _ if up => date.year = (date.year + 1).min(LAST_YEAR),
                    _ => date.year = (date.year - 1).max(FIRST_YEAR),
                }
                date.day = date.day.min(date.last_day());
            }
            (_, 0, _) => {
                self.blossoms = turn(self.blossoms, up, Rules::FEWEST_BLOSSOMS, Rules::MOST_BLOSSOMS);
            }
            (_, 1, _) => self.pace = turn(self.pace, up, 0, PACES.len() as u8 - 1),
            (_, SOUND_ROW, _) => sound::mute(!sound::muted()),
            _ => sound::surround(!sound::ambience()),
        }
    }

    /// Waits a frame: the keys just pressed, and the arrows again while they are held.
    #[inline(never)]
    fn press(&mut self) -> u8 {
        let keys = self.frame();
        let mut pressed = keys & !self.held;
        self.held = keys;
        let arrows = keys & (UP | DOWN | LESS | MORE);
        if pressed & arrows != 0 {
            self.wait = FIRST_REPEAT;
        } else if arrows != 0 {
            self.wait = self.wait.saturating_sub(1);
            if self.wait == 0 {
                self.wait = REPEAT;
                pressed |= arrows;
            }
        }
        pressed
    }

    /// Waits until no key is held, as the one that answered must not turn the pair: whether choosing and
    /// going back, which are the joystick's buttons, were held together meanwhile.
    fn release(&mut self) -> bool {
        let mut both = false;
        loop {
            let held = self.frame();
            both |= held & (CHOOSE | BACK) == CHOOSE | BACK;
            if held == 0 {
                // Whatever is held when the menu comes back was not pressed for it.
                self.held = u8::MAX;
                return both;
            }
        }
    }

    /// Reads the keys, which leaves the interrupts on, waits for the next frame and goes on with the
    /// music.
    #[inline(never)]
    fn frame(&mut self) -> u8 {
        let keys = controls::menu();
        self.orders = controls::orders();
        if self.orders & SOUND != 0 {
            sound::mute(!sound::muted());
        }
        let seen = vdp::frames();
        while vdp::frames() == seen {
            self.seed = self.seed.wrapping_add(1);
        }
        sound::frame();
        keys
    }
}

/// Writes `text` in the middle of the field.
#[inline(never)]
fn centre(text: Text, y: u16) {
    write_text(text, MIDDLE - text.width / 2, y);
}

/// Makes the music of the pause softer, or as before.
#[inline(never)]
fn soften(soft: bool) {
    sound::soften(soft);
}

fn kept() -> &'static mut Record {
    // SAFETY: only this module uses it, one function at a time, and openMSX.
    unsafe { &mut *core::ptr::addr_of_mut!(KEPT) }
}

/// The best scores of `table`, their length hidden from the compiler: it would unroll the loops over them,
/// in half a KB each.
fn best(table: u8) -> &'static mut [u32] {
    core::hint::black_box(&mut kept().scores[usize::from(table) % TABLES as usize])
}
