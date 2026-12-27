//! The texts of the game's menu, as stamps ([`super::sheet::text`]) in three sheets of their own, in the
//! light inks: they are written on the dark veil of the field.
//!
//! There is room in the VRAM for one at a time: that of the menu, with what a game needs, and those of the
//! lists and of the day, which are never seen during a game. It in the rows of page 0 of the VRAM between the painting, which ends at row 212,
//! and the sprites' attributes, from row 250. The tallest texts are laid first, and
//! each goes in the highest place that is free, the leftmost of its row.

use std::fmt::Write as _;

use hirahira_controls::{Action, Platform, ways};
use hirahira_core::Pace;

use super::put;
use super::scene::{HEIGHT, WIDTH};
use super::sheet::{Stamp, digits, light, text};

/// The sheet's first row in the VRAM, and its rows.
pub const SHEET_Y: usize = HEIGHT;
pub const SHEET_ROWS: usize = 38;
/// The em of the choices, and that of the longer texts, which must fit in the field.
const CHOICE_EM: u16 = 15;
const LINE_EM: u16 = 12;
/// The em of the word of the pause, to be read at a glance.
const PAUSED_EM: u16 = 24;

/// A text: the name of its constant, what it says and its em.
type Words = (&'static str, &'static str, u16);
/// The first words on how to resume: the key's name, which is the keymap's, comes after them.
const PRESS: &str = "Press ";
/// The word beside the pairs left, on the ema: the only one in the dark inks.
const DARK: &str = "LEFT_TODAY";
/// The sheet of the menu.
const MENU: [Words; 13] = [
    ("PLAY", "Play", CHOICE_EM),
    ("TODAY", "Today", CHOICE_EM),
    ("SETTINGS", "Settings", CHOICE_EM),
    ("SCORES", "Scores", CHOICE_EM),
    ("YES", "Yes", CHOICE_EM),
    ("NO", "No", CHOICE_EM),
    ("LEAVE", "Leave the game?", LINE_EM),
    ("PRESS", PRESS, CHOICE_EM),
    ("OR_BUTTONS", "or both buttons", LINE_EM),
    ("TO_RESUME", "to resume", CHOICE_EM),
    ("TO_LEAVE", "Button 2: leave", LINE_EM),
    ("PAUSED", "Paused", PAUSED_EM),
    (DARK, "Today", CHOICE_EM),
];
/// The sheet of the settings and of the scores.
const LISTS: [Words; 17] = [
    ("BEST", "Best scores", LINE_EM),
    ("NONE_YET", "No scores yet", LINE_EM),
    ("TODAYS_SCORES", TODAYS, LINE_EM),
    ("BLOSSOMS", "Blossoms", LINE_EM),
    ("PACE", "Pace", LINE_EM),
    ("SOUND", "Sound", LINE_EM),
    ("AMBIENCE", "Ambience", LINE_EM),
    ("ON", "on", LINE_EM),
    ("OFF", "off", LINE_EM),
    ("BREEZE", Pace::Breeze.name(), LINE_EM),
    ("GENTLE", Pace::Gentle.name(), LINE_EM),
    ("STEADY", Pace::Steady.name(), LINE_EM),
    ("BRISK", Pace::Brisk.name(), LINE_EM),
    ("STORM", Pace::Storm.name(), LINE_EM),
    ("LIST_DIGITS", DIGITS, 0),
    ("KEPT", "Saved", LINE_EM),
    ("NOT_KEPT", "Until power-off", LINE_EM),
];
/// The sheet of the day of today's garden.
const DAY: [Words; 8] = [
    ("TODAYS_GARDEN", TODAYS, LINE_EM),
    ("SET_THE_DATE", "Set the date", LINE_EM),
    ("UTC", "The date in UTC", LINE_EM),
    ("DAY", "Day", LINE_EM),
    ("MONTH", "Month", LINE_EM),
    ("YEAR", "Year", LINE_EM),
    ("BEGIN", "Play", CHOICE_EM),
    ("DAY_DIGITS", DIGITS, 0),
];
const TODAYS: &str = "Today\u{2019}s garden";
/// Stands for the ten digits, light.
const DIGITS: &str = "0123456789";

/// A sheet, 256 bytes by the rows it needs, [`SHEET_ROWS`] at most, and where each of its texts is in it.
#[derive(Debug)]
pub struct Menu {
    pub sheet: Vec<u8>,
    /// The name, and the x, the row, the width and the height.
    pub places: Vec<(&'static str, [usize; 4])>,
}

/// Lays `stamps` out: where each is, in their order.
///
/// # Panics
///
/// If they do not all fit in the sheet.
fn lay(stamps: &[Stamp]) -> Vec<[usize; 4]> {
    let mut places: Vec<[usize; 4]> = stamps.iter().map(|stamp| [0, 0, stamp.width, stamp.height]).collect();
    let mut order: Vec<usize> = (0..stamps.len()).collect();
    order.sort_by_key(|&index| std::cmp::Reverse(stamps[index].height));
    let mut laid: Vec<[usize; 4]> = Vec::new();
    for index in order {
        let [_, _, width, height] = places[index];
        let free = |&[x, y]: &[usize; 2]| {
            laid.iter().all(|&[left, top, wide, tall]| {
                x + width <= left || left + wide <= x || y + height <= top || top + tall <= y
            })
        };
        let [x, y] = (0..=SHEET_ROWS - height)
            .flat_map(|y| (0..=WIDTH - width).map(move |x| [x, y]))
            .find(free)
            .expect("the texts fit in the sheet");
        places[index] = [x, y, width, height];
        laid.push(places[index]);
    }
    places
}

/// The menu's sheet.
#[must_use]
pub fn menu() -> Menu {
    sheet(&MENU)
}

/// The lists' sheet.
#[must_use]
pub fn lists() -> Menu {
    sheet(&LISTS)
}

/// The day's sheet.
#[must_use]
pub fn day() -> Menu {
    sheet(&DAY)
}

fn sheet(texts: &[Words]) -> Menu {
    let resume = ways(Platform::Msx, Action::Pause)
        .iter()
        .flat_map(|way| way.iter())
        .next()
        .map_or("", |key| key.label());
    let stamps: Vec<Stamp> = texts
        .iter()
        .map(|&(name, words, size)| match (name, words) {
            (_, DIGITS) => digits(|stamp| light(&stamp)),
            (DARK, _) => text(words, size),
            (_, PRESS) => light(&text(&format!("{words}{resume}"), size)),
            _ => light(&text(words, size)),
        })
        .collect();
    let places = lay(&stamps);
    let rows = places.iter().map(|[_, y, _, height]| y + height).max().unwrap_or(0);
    let mut sheet = vec![0; WIDTH * rows];
    for (stamp, &[x, y, ..]) in stamps.iter().zip(&places) {
        put(&mut sheet, x, y, stamp);
    }
    Menu { sheet, places: texts.iter().map(|text| text.0).zip(places).collect() }
}

/// The lines of `assets.rs` that say where the texts of `sheets` are in the VRAM.
#[must_use]
pub fn constants(sheets: &[&Menu]) -> String {
    let mut lines = format!("pub const MENU_Y: u16 = {SHEET_Y};\n");
    for (name, [x, y, width, height]) in sheets.iter().flat_map(|menu| &menu.places) {
        let y = SHEET_Y + y;
        let _ = writeln!(
            lines,
            "pub const {name}: Text = Text {{ x: {x}, y: {y}, width: {width}, height: {height} }};"
        );
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::super::scene::FIELD;
    use super::*;

    #[test]
    fn the_texts_fit_in_their_sheets_and_in_the_field_without_touching() {
        for menu in [menu(), lists(), day()] {
            assert!(menu.sheet.len() <= WIDTH * SHEET_ROWS);
            let mut laid = vec![0; WIDTH * SHEET_ROWS];
            for (name, [x, y, width, height]) in menu.places {
                assert!((1..=FIELD.width).contains(&width), "{name} is {width} wide");
                // Outside the sheet the index panics.
                for at in (0..width * height).map(|at| (y + at / width) * WIDTH + x + at % width) {
                    assert_eq!(laid[at], 0, "{name} is over another");
                    laid[at] = 1;
                }
                assert!(x + width <= WIDTH, "{name} ends at {x} + {width}");
            }
        }
    }

    #[test]
    fn the_constants_count_the_rows_of_the_vram() {
        let menu = Menu { sheet: Vec::new(), places: vec![("PLAY", [3, 12, 40, 11])] };
        assert_eq!(
            constants(&[&menu]),
            "pub const MENU_Y: u16 = 212;\n\
             pub const PLAY: Text = Text { x: 3, y: 224, width: 40, height: 11 };\n"
        );
    }
}
