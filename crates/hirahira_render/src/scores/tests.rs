use core::time::Duration;

use hirahira_game::{Area, Entry, HighScores, Initials, Press, Scores};
use hirahira_garden::{Date, Season};

use super::*;
use crate::font::{CAP_HEIGHT, GLYPHS, UNITS_PER_EM};
use crate::mount::{Kind, Ornament};

const AUTUMN: Season = Season::new(0, 2).unwrap();

fn settled(season: Season) -> Background {
    Background { season, previous: season, mix: 1.0, tint: [1.0; 3] }
}

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-3
}

fn layout() -> Layout {
    Layout::new(1200, 800)
}

/// Tables with 900 and 500 for four blossoms, as "DG." and "A B".
fn tables() -> HighScores {
    let mut tables = HighScores::default();
    for (initials, score) in [("DG.", 900), ("A B", 500)] {
        let initials = Initials::new(initials).expect("valid initials");
        tables.table_mut(4).insert(Entry { initials, score });
    }
    tables
}

fn settle(scores: &mut Scores) -> ScoresView {
    for _ in 0..60 {
        scores.advance(Duration::from_millis(50));
    }
    scores.view().expect("the scroll is visible")
}

/// The scroll unrolled from the title screen, on four blossoms.
fn browsing() -> ScoresView {
    let mut scores = Scores::new(tables());
    scores.browse(4);
    settle(&mut scores)
}

/// The scroll unrolled for a season of 700, with the cursor on the second letter.
fn typing() -> ScoresView {
    let mut scores = Scores::new(tables());
    scores.season_over(4, 700);
    scores.press(Press::Up);
    scores.press(Press::Right);
    settle(&mut scores)
}

/// The letters written on the baseline of a line `size` cells tall centred on `y` of the paper,
/// from the left, with their opacity.
fn line_at(layout: &Layout, drawing: &Drawing, y: f32, size: f32) -> Vec<(char, f32, f32)> {
    let cell = menu::question_layout(layout).cell;
    let baseline = layout.window.height / 2.0 - y * cell + CAP_HEIGHT / UNITS_PER_EM / 2.0 * size * cell;
    let mut letters: Vec<(char, f32, f32)> = drawing
        .letters
        .iter()
        .filter(|letter| (letter.origin[1] - baseline).abs() < 1.0)
        .map(|letter| (GLYPHS[letter.glyph].code, letter.origin[0], letter.opacity))
        .collect();
    letters.sort_by(|left, right| left.1.total_cmp(&right.1));
    letters
}

fn text_of(letters: &[(char, f32, f32)]) -> String {
    letters.iter().map(|(code, _, _)| code).collect()
}

fn kinds(ornaments: &[Ornament]) -> Vec<Kind> {
    ornaments.iter().map(|ornament| ornament.kind).collect()
}

#[test]
fn the_tables_are_a_scroll_of_the_menu_kind_as_large_as_its_paper() {
    let layout = layout();
    let drawing = draw_scores(&layout, &settled(AUTUMN), &browsing());
    assert_eq!(kinds(&drawing.behind), [Kind::Silk, Kind::Paper]);
    assert_eq!(kinds(&drawing.front), [Kind::Rod, Kind::Rod, Kind::Knob, Kind::Knob]);
    assert!(drawing.sprites.is_empty());
    assert!(drawing.painted.is_empty(), "no row is the season's: no marker");
    assert!(drawing.cords.iter().any(|mark| mark.to[1] < 0.0), "hung on a nail above the window");
    let paper = drawing.behind[1];
    let cell = menu::question_layout(&layout).cell;
    assert!(close(paper.size[0], ScoresView::PAPER.half_width * cell));
    assert!(close(paper.size[1], ScoresView::PAPER.half_height * cell));
}

#[test]
fn the_title_the_blossoms_and_every_row_are_written_with_the_figures_lined_up_on_the_right() {
    // Given the tables from the title screen, on four blossoms with two rows
    let layout = layout();
    let drawing = draw_scores(&layout, &settled(AUTUMN), &browsing());
    // Then the title is faint, the table says its blossoms between the two signs
    let title = line_at(&layout, &drawing, ScoresView::TITLE_Y, TITLE_SIZE);
    assert_eq!(text_of(&title), "Bestseasons", "a space has no letter");
    assert!(title.iter().all(|(_, _, opacity)| close(*opacity, TITLE_OPACITY)));
    let blossoms = line_at(&layout, &drawing, ScoresView::TABLE_Y, TEXT_SIZE);
    assert_eq!(text_of(&blossoms), "4blossoms");
    let signs = line_at(&layout, &drawing, ScoresView::TABLE_Y, SIGN_SIZE);
    assert_eq!(text_of(&signs), "\u{2039}\u{203a}");
    // And the rows have their rank, initials and score; the empty ones their rank and three dots
    let row = |index: usize| line_at(&layout, &drawing, ScoresView::row_y(index), ROW_SIZE);
    assert_eq!(text_of(&row(0)), "1DG.900");
    assert_eq!(text_of(&row(1)), "2AB500", "the space of \"A B\" has no letter");
    assert_eq!(text_of(&row(2)), "3\u{b7}\u{b7}\u{b7}");
    assert_eq!(text_of(&row(9)), "10\u{b7}\u{b7}\u{b7}");
    assert!(row(2).iter().all(|(_, _, opacity)| *opacity < 0.3), "an empty row is faint");
    let cell = menu::question_layout(&layout).cell;
    let right = |letters: &[(char, f32, f32)]| {
        let (code, x, _) = letters[letters.len() - 1];
        let glyph = &GLYPHS[crate::text::glyph(code).unwrap()];
        x + f32::from(glyph.advance) / UNITS_PER_EM * ROW_SIZE * cell
    };
    assert!(close(right(&row(0)), right(&row(1))), "the scores end at the same point");
    assert!(close(right(&row(0)), 600.0 + ScoresView::SCORE_X * cell));
    let hint = line_at(&layout, &drawing, ScoresView::HINT_Y, HINT_SIZE);
    assert_eq!(text_of(&hint), "Esctogoback");
}

#[test]
fn at_the_end_of_the_tables_a_sign_is_not_written() {
    let layout = layout();
    let view = ScoresView { less: false, ..browsing() };
    let drawing = draw_scores(&layout, &settled(AUTUMN), &view);
    assert_eq!(text_of(&line_at(&layout, &drawing, ScoresView::TABLE_Y, SIGN_SIZE)), "\u{203a}");
}

#[test]
fn while_typing_the_seasons_row_is_marked_and_a_stroke_lies_under_every_letter() {
    // Given a season of 700 entering second, with "B" typed and the cursor on the second letter
    let layout = layout();
    let view = typing();
    let drawing = draw_scores(&layout, &settled(AUTUMN), &view);
    let cell = menu::question_layout(&layout).cell;
    // Then its row is second, in full ink where the cursor is, and the hint says how to type
    let row = line_at(&layout, &drawing, ScoresView::row_y(1), ROW_SIZE);
    assert_eq!(text_of(&row), "2BAA700");
    let (letter, cursor) = (row[1], row[2]);
    assert!(cursor.2 > letter.2, "the letter being chosen is darker");
    assert!(close(cursor.2, TEXT_FULL));
    let hint = line_at(&layout, &drawing, ScoresView::HINT_Y, HINT_SIZE);
    assert_eq!(text_of(&hint), "Upanddownforletters\u{b7}Entertogoon");
    // And the little flower marks it from the left, with three strokes below the letters
    assert_eq!(drawing.painted.len(), 6 + 3);
    let heart = drawing.painted[5].from;
    assert!(close(heart[0], 600.0 + ScoresView::MARKER_X * cell));
    assert!((heart[1] - (400.0 - ScoresView::row_y(1) * cell)).abs() < 0.05 * cell);
    let dashes = &drawing.painted[6..];
    assert!(dashes[1].opacity > dashes[0].opacity && dashes[1].opacity > dashes[2].opacity);
    let middle = f32::midpoint(dashes[1].from[0], dashes[1].to[0]);
    assert!(close(middle, 600.0 + (ScoresView::LETTERS_X + ScoresView::LETTER_STEP) * cell));
    assert!(dashes.iter().all(|dash| dash.from[1] > 400.0 - ScoresView::row_y(1) * cell), "below the row");
    let paper = drawing.behind[1];
    assert!(close(paper.extra[0], -ScoresView::row_y(1) * cell), "the wash on the season's row");
}

#[test]
fn the_marker_comes_in_softly_with_the_glow() {
    let layout = layout();
    let faint = ScoresView { glow: 0.25, ..typing() };
    let full = typing();
    let [faint, full] = [faint, full].map(|view| draw_scores(&layout, &settled(AUTUMN), &view));
    assert!(close(faint.painted[0].opacity * 4.0, full.painted[0].opacity));
}

#[test]
fn once_written_the_row_stays_marked_without_strokes() {
    let layout = layout();
    let view = ScoresView { cursor: None, ..typing() };
    let drawing = draw_scores(&layout, &settled(AUTUMN), &view);
    assert_eq!(drawing.painted.len(), 6, "only the little flower");
    let row = line_at(&layout, &drawing, ScoresView::row_y(1), ROW_SIZE);
    assert!(row[1..].iter().all(|(_, _, opacity)| close(*opacity, TEXT_FULL)), "all in full ink");
}

#[test]
fn every_letter_stays_on_the_paper_and_the_scroll_unrolls_from_its_rod() {
    for layout in [layout(), Layout::new(1920, 1080), Layout::new(390 * 3, 844 * 3)] {
        let open = typing();
        let half = ScoresView { unrolled: 0.5, ..open.clone() };
        let [half, open] = [half, open].map(|view| draw_scores(&layout, &settled(AUTUMN), &view));
        assert!(half.reveal.height < open.reveal.height);
        let paper = open.behind[1];
        let [centre_x, centre_y] = [layout.window.width / 2.0, layout.window.height / 2.0];
        for letter in &open.letters {
            let [x, y] = letter.origin;
            assert!((x - centre_x).abs() < paper.size[0] && (y - centre_y).abs() < paper.size[1]);
        }
    }
}

#[test]
fn a_touch_lands_on_the_paper_where_its_signs_are_drawn() {
    for layout in [layout(), Layout::new(390 * 3, 844 * 3)] {
        let cell = menu::question_layout(&layout).cell;
        let [x, y] = [
            layout.window.width / 2.0 + ScoresView::MORE_X * cell,
            layout.window.height / 2.0 - ScoresView::TABLE_Y * cell,
        ];
        let (px, py) = scores_point(&layout, x, y);
        let area: Area = ScoresView::more_area();
        assert!(area.contains(px, py), "{px} {py}");
    }
}

#[test]
fn the_places_of_the_letters_are_measured_from_the_first() {
    assert!(close(letter_x(2) - letter_x(0), 2.0 * ScoresView::LETTER_STEP));
    assert!(close(place_number(usize::MAX), 255.0));
}

#[test]
fn the_table_of_todays_garden_has_its_own_title_and_the_day() {
    let written = |view: &ScoresView| {
        let layout = layout();
        let drawing = draw_scores(&layout, &settled(AUTUMN), view);
        let line = |y, size| text_of(&line_at(&layout, &drawing, y, size));
        (line(ScoresView::TITLE_Y, TITLE_SIZE), line(ScoresView::TABLE_Y, TEXT_SIZE))
    };
    let day = Some(Date { year: 2026, month: 12, day: 27 });
    let today = ScoresView { blossoms: HighScores::TODAY, day, less: false, more: false, ..browsing() };
    assert_eq!(written(&today), ("Today'sgarden".to_owned(), "27December".to_owned()));
    assert_eq!(written(&ScoresView { day: None, ..today }).1, "", "no day is known yet");
}
