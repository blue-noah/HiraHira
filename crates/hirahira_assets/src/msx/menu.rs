//! The texts of the game's menu, as stamps ([`super::sheet::text`]) in a sheet of their own, in the
//! light inks: they are written on the dark veil of the field.
//!
//! The sheet goes in the rows of page 0 of the VRAM between the painting, which ends at row 212,
//! and the sprites' attributes, from row 250. The texts are laid from left to right, in rows as
//! tall as their tallest text.

use std::fmt::Write as _;

use super::put;
use super::scene::{HEIGHT, WIDTH};
use super::sheet::{Stamp, digits, light, text};

/// The sheet's first row in the VRAM, and its rows.
pub const SHEET_Y: usize = HEIGHT;
pub const SHEET_ROWS: usize = 38;
/// The pixels between two texts of a row.
const GAP: usize = 2;
/// The em of the choices, and that of the longer texts, which must fit in the field.
const CHOICE_EM: u16 = 15;
const LINE_EM: u16 = 12;
/// The texts: the names of their constants, what they say and their em.
pub const TEXTS: [(&str, &str, u16); 9] = [
    ("PLAY", "Play", CHOICE_EM),
    ("SCORES", "Scores", CHOICE_EM),
    ("SOUND_ON", "Sound on", CHOICE_EM),
    ("SOUND_OFF", "Sound off", CHOICE_EM),
    ("YES", "Yes", CHOICE_EM),
    ("NO", "No", CHOICE_EM),
    ("BEST", "Best scores", LINE_EM),
    ("LEAVE", "Leave the game?", LINE_EM),
    ("NONE_YET", "No scores yet", LINE_EM),
];

/// The constant of the ten digits of the scores, after the [`TEXTS`].
const LIGHT_DIGITS: &str = "LIGHT_DIGITS";

/// The menu's sheet, 256 × [`SHEET_ROWS`] bytes, and where each of the [`TEXTS`] and the digits are in it.
#[derive(Debug)]
pub struct Menu {
    pub sheet: Vec<u8>,
    /// The x, the row, the width and the height.
    pub places: Vec<[usize; 4]>,
}

/// Lays `stamps` out: the x and the row of each.
fn lay(stamps: &[Stamp]) -> Vec<[usize; 4]> {
    let (mut x, mut y, mut tallest) = (0, 0, 0);
    stamps
        .iter()
        .map(|stamp| {
            if x + stamp.width > WIDTH {
                (x, y, tallest) = (0, y + tallest, 0);
            }
            let place = [x, y, stamp.width, stamp.height];
            x += stamp.width + GAP;
            tallest = tallest.max(stamp.height);
            place
        })
        .collect()
}

/// The menu's texts and their sheet.
#[must_use]
pub fn menu() -> Menu {
    let mut stamps = TEXTS.map(|(_, words, size)| light(&text(words, size))).to_vec();
    stamps.push(digits(|stamp| light(&stamp)));
    let places = lay(&stamps);
    let mut sheet = vec![0; WIDTH * SHEET_ROWS];
    for (stamp, &[x, y, ..]) in stamps.iter().zip(&places) {
        put(&mut sheet, x, y, stamp);
    }
    Menu { sheet, places }
}

/// The lines of `assets.rs` that say where the texts are in the VRAM.
#[must_use]
pub fn constants(menu: &Menu) -> String {
    let mut lines = format!("pub const MENU_Y: u16 = {SHEET_Y};\n");
    for (name, [x, y, width, height]) in
        TEXTS.iter().map(|text| text.0).chain([LIGHT_DIGITS]).zip(&menu.places)
    {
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
    fn the_texts_fit_in_their_sheet_and_in_the_field_without_touching() {
        let menu = menu();
        assert_eq!(menu.sheet.len(), WIDTH * SHEET_ROWS);
        let mut laid = vec![0; WIDTH * SHEET_ROWS];
        for (name, &[x, y, width, height]) in
            TEXTS.iter().map(|text| text.0).chain([LIGHT_DIGITS]).zip(&menu.places)
        {
            assert!((1..=FIELD.width).contains(&width), "{name} is {width} wide");
            // Outside the sheet the index panics.
            for at in (0..width * height).map(|at| (y + at / width) * WIDTH + x + at % width) {
                assert_eq!(laid[at], 0, "{name} is over another");
                laid[at] = 1;
            }
            assert!(x + width <= WIDTH, "{name} ends at {x} + {width}");
        }
        assert!(menu.places.iter().any(|place| place[1] > 0), "more than a row");
    }

    #[test]
    fn the_constants_count_the_rows_of_the_vram() {
        let menu = Menu { sheet: Vec::new(), places: vec![[3, 12, 40, 11]] };
        assert_eq!(
            constants(&menu),
            "pub const MENU_Y: u16 = 212;\n\
             pub const PLAY: Text = Text { x: 3, y: 224, width: 40, height: 11 };\n"
        );
    }
}
