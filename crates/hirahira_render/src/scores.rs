//! The scroll of the high scores (ADR 0027): a scroll of the menu's kind (ADR 0016, 0020), with
//! the cells of the menu without the atlas and a paper as large, hung in front of the dimmed pond
//! or of the paused game.
//!
//! On the paper, in EB Garamond (ADR 0021): "Best seasons" at the top, faint, like the menu's
//! title; below it the number of blossoms of the table, with the ‹ › signs at its sides when other
//! tables can be turned to; then the ten rows, each with its rank, its initials and its score, the
//! figures lined up on the right. A row the table does not have yet keeps its rank and three
//! faint dots. The season's row has the marker of the menu's chosen row, the little flower in the
//! colour of the cord, and the wash in the paper; while its initials are typed, a short brush
//! stroke lies under every letter, in full ink under the one being chosen, and slides with it.
//! Nothing flashes: the marker and the wash come in softly. At the bottom a faint line says which
//! keys do what.

use hirahira_game::{Background, INITIALS, ScoresView};

use crate::ink::Mark;
use crate::layout::Layout;
use crate::menu::{
    self, Drawing, MARKER_SIZE, SIGN_OPEN, SIGN_SIZE, Sheet, TEXT_FULL, TEXT_SIZE, TITLE_OPACITY, TITLE_SIZE,
    TITLE_TRACKING,
};
use crate::mount::{self, Brush, Colours, INK};
use crate::text::{self, Align, Ink as Lettering, Letter};

/// The rows: how tall an em is, in cells, and how full the ink is in a row with a season, in the
/// season's row and in a row still empty.
const ROW_SIZE: f32 = 0.38;
const ROW_INK: f32 = 0.78;
const EMPTY_INK: f32 = 0.28;
/// The rank is a little lighter than the initials and the score.
const RANK_SHARE: f32 = 0.7;
/// While typing, the letters away from the cursor are a little lighter.
const AWAY_SHARE: f32 = 0.55;
/// The hint at the bottom: small and faint.
const HINT_SIZE: f32 = 0.28;
const HINT_OPACITY: f32 = 0.6;
/// The stroke under each letter being typed: how far below the centre of the row, how long and how
/// thick, in cells; how full it is away from the cursor and under it.
const DASH_DROP: f32 = 0.2;
const DASH_HALF: f32 = 0.12;
const DASH_WIDTH: f32 = 0.035;
const DASH_INK: (f32, f32) = (0.25, 0.9);
/// The little faint dot of an empty place.
const EMPTY: &str = "\u{b7}";

/// What the scroll `view` draws in the window of `layout`, with the season's colours. No sprites.
#[must_use]
pub fn draw_scores(layout: &Layout, background: &Background, view: &ScoresView) -> Drawing {
    let layout = &menu::question_layout(layout);
    let sheet = Sheet::new(layout, ScoresView::PAPER, view.unrolled);
    let colours = Colours::of(background);
    let cell = layout.cell;
    let paper_rect = sheet.rect(ScoresView::PAPER);
    let outer = mount::around(paper_rect, cell);
    let [silk, rod, roller, left, right] = mount::scroll(layout, &colours, paper_rect, sheet.roller);
    let paper = sheet.paper(layout, &colours, ScoresView::PAPER, view.wash);
    let mut brush = Brush::default();
    let glow = view.glow.clamp(0.0, 1.0);
    let mut painted = Vec::new();
    if let Some(row) = view.chosen {
        let at = sheet.at(ScoresView::MARKER_X, ScoresView::row_y(row));
        let flower = mount::little_flower(&mut brush, at, MARKER_SIZE * cell, colours.cord);
        painted.extend(flower.into_iter().map(|mark| Mark { opacity: mark.opacity * glow, ..mark }));
        if let Some(cursor) = view.cursor {
            painted.extend(dashes(&sheet, &mut brush, ScoresView::row_y(row), cursor, cell));
        }
    }
    Drawing {
        reveal: sheet.reveal,
        behind: vec![silk, paper],
        painted,
        letters: words(&sheet, view, cell),
        sprites: Vec::new(),
        front: vec![rod, roller, left, right],
        cords: mount::hanging_cord(layout, outer, -mount::CORD_TOP * cell, colours.cord).collect(),
    }
}

/// The point of the paper of the scores, in cells from its centre with y upwards, that lies at the
/// pixel (x, y) of the window of `layout`: where the scroll receives a touch or a click.
#[must_use]
pub fn scores_point(layout: &Layout, x: f32, y: f32) -> (f32, f32) {
    menu::question_point(layout, x, y)
}

/// The strokes under the three letters being typed, in full ink under the cursor.
fn dashes(sheet: &Sheet, brush: &mut Brush, y: f32, cursor: f32, cell: f32) -> Vec<Mark> {
    (0..INITIALS)
        .map(|place| {
            let x = letter_x(place);
            let near = (1.0 - (cursor - place_number(place)).abs()).clamp(0.0, 1.0);
            let opacity = DASH_INK.0 + (DASH_INK.1 - DASH_INK.0) * near;
            let (from, to) = (sheet.at(x - DASH_HALF, y - DASH_DROP), sheet.at(x + DASH_HALF, y - DASH_DROP));
            brush.stroke(from, to, DASH_WIDTH * cell, INK, opacity)
        })
        .collect()
}

/// The title, the number of blossoms with its signs, the rows and the hint.
fn words(sheet: &Sheet, view: &ScoresView, cell: f32) -> Vec<Letter> {
    let ink = |size: f32, opacity: f32| Lettering { size: size * cell, tracking: 0.0, colour: INK, opacity };
    let title = Lettering { tracking: TITLE_TRACKING, ..ink(TITLE_SIZE, TITLE_OPACITY) };
    let mut letters = text::write(
        ScoresView::TITLE,
        sheet.baseline(0.0, ScoresView::TITLE_Y, TITLE_SIZE),
        Align::Centre,
        title,
    );
    let table = format!("{} blossoms", view.blossoms);
    let place = sheet.baseline(0.0, ScoresView::TABLE_Y, TEXT_SIZE);
    letters.extend(text::write(&table, place, Align::Centre, ink(TEXT_SIZE, TEXT_FULL)));
    for (sign, x, open) in
        [("\u{2039}", ScoresView::LESS_X, view.less), ("\u{203a}", ScoresView::MORE_X, view.more)]
    {
        if open {
            let place = sheet.baseline(x, ScoresView::TABLE_Y, SIGN_SIZE);
            letters.extend(text::write(sign, place, Align::Centre, ink(SIGN_SIZE, SIGN_OPEN)));
        }
    }
    for (index, row) in view.rows.iter().enumerate() {
        let y = ScoresView::row_y(index);
        let at = |x: f32| sheet.baseline(x, y, ROW_SIZE);
        let chosen = view.chosen == Some(index);
        let full = if chosen { TEXT_FULL } else { ROW_INK };
        let opacity = if row.is_some() { full } else { EMPTY_INK };
        let rank = format!("{}", index + 1);
        letters.extend(text::write(
            &rank,
            at(ScoresView::RANK_X),
            Align::End,
            ink(ROW_SIZE, opacity * RANK_SHARE),
        ));
        let Some(entry) = row else {
            for place in 0..INITIALS {
                letters.extend(text::write(
                    EMPTY,
                    at(letter_x(place)),
                    Align::Centre,
                    ink(ROW_SIZE, opacity),
                ));
            }
            continue;
        };
        let typing = view.cursor.filter(|_| chosen);
        for (place, letter) in entry.initials.as_str().char_indices() {
            let share = typing.map_or(1.0, |cursor| {
                let near = (1.0 - (cursor - place_number(place)).abs()).clamp(0.0, 1.0);
                AWAY_SHARE + (1.0 - AWAY_SHARE) * near
            });
            let text = letter.to_string();
            letters.extend(text::write(
                &text,
                at(letter_x(place)),
                Align::Centre,
                ink(ROW_SIZE, opacity * share),
            ));
        }
        let score = format!("{}", entry.score);
        letters.extend(text::write(&score, at(ScoresView::SCORE_X), Align::End, ink(ROW_SIZE, opacity)));
    }
    let place = sheet.baseline(0.0, ScoresView::HINT_Y, HINT_SIZE);
    letters.extend(text::write(view.hint, place, Align::Centre, ink(HINT_SIZE, HINT_OPACITY)));
    letters
}

/// The centre of the letter in place `place` of the initials, in cells.
fn letter_x(place: usize) -> f32 {
    ScoresView::LETTERS_X + ScoresView::LETTER_STEP * place_number(place)
}

/// The place `place` as a number, to measure with.
fn place_number(place: usize) -> f32 {
    f32::from(u8::try_from(place).unwrap_or(u8::MAX))
}

#[cfg(test)]
mod tests;
