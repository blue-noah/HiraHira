#![allow(clippy::float_cmp, reason = "the expected values are computed with the same operations")]

use super::*;
use crate::high_scores::{Initials, LETTERS};

fn initials(text: &str) -> Initials {
    Initials::new(text).expect("valid initials")
}

fn row(text: &str, score: u32) -> Entry {
    Entry { initials: initials(text), score }
}

/// Tables with `scores` in the table for four blossoms, each with "AAA".
fn tables(scores: &[u32]) -> HighScores {
    let mut tables = HighScores::default();
    for &score in scores {
        tables.table_mut(4).insert(row("AAA", score));
    }
    tables
}

/// Lets `seconds` pass at 60 frames per second.
fn run(scores: &mut Scores, seconds: f32) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a few seconds of frames")]
    let frames = (seconds * 60.0).round() as u32;
    for _ in 0..frames {
        scores.advance(Duration::from_secs_f32(1.0 / 60.0));
    }
}

fn view(scores: &Scores) -> ScoresView {
    scores.view().expect("the scroll is shown")
}

fn shown(view: &ScoresView) -> Vec<Option<(String, u32)>> {
    view.rows.iter().map(|row| row.map(|entry| (entry.initials.as_str().to_owned(), entry.score))).collect()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn a_season_that_enters_its_table_unrolls_the_scroll_with_its_row_in_place() {
    // Given a table for four blossoms with 900, 500 and 100
    let mut scores = Scores::new(tables(&[900, 500, 100]));
    assert!(scores.view().is_none(), "rolled up at first");
    // When a season of 600 ends with four blossoms
    assert!(scores.season_over(4, 600));
    run(&mut scores, 1.0);
    // Then the scroll is open for the initials, with the season second, under 900
    assert!(scores.is_open() && scores.is_typing());
    let view = view(&scores);
    assert_eq!(view.unrolled, 1.0);
    assert_eq!(view.blossoms, 4);
    assert_eq!(view.chosen, Some(1));
    assert_eq!(view.cursor, Some(0.0));
    assert_eq!(view.hint, ScoresView::TYPING_HINT[0]);
    assert!(!view.less && !view.more, "no other tables while typing");
    let rows = shown(&view);
    assert_eq!(
        rows[..4],
        [
            Some(("AAA".to_owned(), 900)),
            Some(("AAA".to_owned(), 600)),
            Some(("AAA".to_owned(), 500)),
            Some(("AAA".to_owned(), 100))
        ]
    );
    assert_eq!(rows[4], None);
    assert!(close(view.wash.y, ScoresView::row_y(1)), "the wash lies on its row");
    assert_eq!(scores.take_events(), [ScoresEvent::Honoured]);
}

#[test]
fn a_season_that_does_not_enter_changes_nothing() {
    // Given a full table for four blossoms
    let full: Vec<u32> = (1..=10).map(|score| score * 100).collect();
    let mut scores = Scores::new(tables(&full));
    // When a season of 100, equal to the last, ends, and one without points
    assert!(!scores.season_over(4, 100), "equal to the last is not enough");
    assert!(!scores.season_over(2, 0), "a season without points never enters");
    // Then nothing unrolls and nothing sounds
    assert!(!scores.is_open());
    run(&mut scores, 1.0);
    assert!(scores.view().is_none());
    assert!(scores.take_events().is_empty());
}

#[test]
fn the_tables_are_kept_apart_by_the_number_of_blossoms() {
    // Given a table for four blossoms whose best is 900
    let mut scores = Scores::new(tables(&[900]));
    // When a season of 50 ends with two blossoms
    assert!(scores.season_over(2, 50), "the table for two is empty: 50 enters");
    for _ in 0..3 {
        scores.press(Press::Confirm);
    }
    // Then it is written in the table for two, and the table for four is as it was
    assert_eq!(scores.tables().table(2).entries(), [row("AAA", 50)]);
    assert_eq!(scores.tables().table(4).entries(), [row("AAA", 900)]);
    assert_eq!((scores.best(2), scores.best(4), scores.best(6)), (50, 900, 0));
}

#[test]
fn an_equal_score_goes_below_the_one_already_there() {
    // Given a table for four blossoms with "OLD" at 500
    let mut old = HighScores::default();
    old.table_mut(4).insert(row("OLD", 500));
    let mut scores = Scores::new(old);
    // When a season of 500 ends and its initials are written
    assert!(scores.season_over(4, 500));
    assert_eq!(view_after(&mut scores).chosen, Some(1), "it goes below");
    for _ in 0..3 {
        scores.press(Press::Confirm);
    }
    // Then who got there first keeps the place
    let entries = scores.tables().table(4).entries();
    assert_eq!(entries, [row("OLD", 500), row("AAA", 500)]);
}

fn view_after(scores: &mut Scores) -> ScoresView {
    run(scores, 0.1);
    view(scores)
}

#[test]
fn the_initials_are_typed_and_edited_and_written_with_enter_on_the_third() {
    // Given a season of 1200 entering an empty table for three blossoms
    let mut scores = Scores::new(HighScores::default());
    assert!(scores.season_over(3, 1200));
    scores.take_events();
    // When D is chosen with three presses up, → goes on, ↓ gives a space, ← and Esc go back
    for _ in 0..2 {
        scores.press(Press::Up);
    }
    assert_eq!(scores.press(Press::Up), ScoresOutcome::Nothing);
    assert_eq!(scores.press(Press::Right), ScoresOutcome::Nothing);
    scores.press(Press::Down);
    assert_eq!(view_after(&mut scores).rows[0].map(|entry| entry.initials), Some(initials("D A")));
    scores.press(Press::Left);
    scores.press(Press::Back);
    // Then the cursor stops at the first letter, the letters stay, and every step is told
    assert_eq!(
        scores.take_events(),
        [
            ScoresEvent::Letter(1),
            ScoresEvent::Letter(2),
            ScoresEvent::Letter(3),
            ScoresEvent::Moved(1),
            ScoresEvent::Letter(27),
            ScoresEvent::Moved(0),
        ]
    );
    assert_eq!(LETTERS[27], b' ');
    // And when G replaces the space and the full stop the last A, Enter on the third writes them
    scores.press(Press::Confirm);
    for _ in 0..7 {
        scores.press(Press::Up);
    }
    assert_eq!(scores.press(Press::Confirm), ScoresOutcome::Nothing);
    scores.press(Press::Down);
    scores.press(Press::Down);
    run(&mut scores, 1.0);
    assert!(close(view(&scores).cursor.unwrap_or(0.0), 2.0), "the cursor has slid to the third letter");
    assert_eq!(scores.press(Press::Confirm), ScoresOutcome::Written);
    assert_eq!(scores.tables().table(3).entries(), [row("DG.", 1200)]);
    assert!(!scores.is_typing() && scores.is_open(), "the table stays, with the row lit");
    assert_eq!(scores.take_events().last(), Some(&ScoresEvent::Written));
}

#[test]
fn after_the_initials_the_table_shows_the_new_row_lit_and_enter_goes_back_to_the_game() {
    // Given initials just written for a season of 700 among 900 and 500
    let mut scores = Scores::new(tables(&[900, 500]));
    scores.season_over(4, 700);
    for _ in 0..3 {
        scores.press(Press::Confirm);
    }
    scores.take_events();
    run(&mut scores, 2.0);
    // Then the table shows the new row lit, with no cursor, and says how to play on
    let lit = view(&scores);
    assert_eq!(lit.chosen, Some(1));
    assert_eq!(lit.cursor, None);
    assert!(lit.glow > 0.99);
    assert!(close(lit.wash.half_height, ScoresView::band(1).half_height));
    assert_eq!(lit.hint, ScoresView::WRITTEN_HINT[0]);
    assert_eq!(
        shown(&lit)[..3],
        [Some(("AAA".to_owned(), 900)), Some(("AAA".to_owned(), 700)), Some(("AAA".to_owned(), 500))]
    );
    // And the arrows do nothing, while Enter rolls it up and goes back to the game
    for press in [Press::Up, Press::Down, Press::Left, Press::Right] {
        assert_eq!(scores.press(press), ScoresOutcome::Nothing);
    }
    assert_eq!(scores.press(Press::Confirm), ScoresOutcome::Closed(Back::Game));
    assert!(!scores.is_open());
    assert_eq!(scores.press(Press::Confirm), ScoresOutcome::Nothing, "closed, it hears nothing");
    assert_eq!(scores.take_events(), [ScoresEvent::Closed]);
    run(&mut scores, 0.2);
    assert!(view(&scores).unrolled < 1.0, "it rolls up");
    run(&mut scores, 1.0);
    assert!(scores.view().is_none());
}

#[test]
fn a_tap_goes_on_while_typing_and_rolls_the_scroll_up_after() {
    // Given a season entering the table
    let mut scores = Scores::new(HighScores::default());
    scores.season_over(5, 300);
    // When the paper is tapped three times, anywhere
    assert_eq!(scores.tap(0.0, 0.0), ScoresOutcome::Nothing);
    assert_eq!(scores.tap(2.0, -3.0), ScoresOutcome::Nothing);
    // Then the third writes the initials, and one more goes back to the game
    assert_eq!(scores.tap(ScoresView::LESS_X, ScoresView::TABLE_Y), ScoresOutcome::Written);
    assert_eq!(scores.tables().table(5).entries(), [row("AAA", 300)]);
    assert_eq!(scores.tap(ScoresView::LESS_X, ScoresView::TABLE_Y), ScoresOutcome::Closed(Back::Game));
}

#[test]
fn quitting_while_typing_writes_the_row_with_the_initials_as_they_are() {
    // Given a season entering the table, with "B" typed in the first place
    let mut scores = Scores::new(HighScores::default());
    scores.season_over(4, 800);
    scores.press(Press::Up);
    scores.take_events();
    // When Q is answered with yes
    assert!(scores.write_now());
    // Then the season keeps its place, with the initials as they were
    assert_eq!(scores.tables().table(4).entries(), [row("BAA", 800)]);
    assert_eq!(scores.take_events(), [ScoresEvent::Written]);
    assert!(!scores.write_now(), "once written, there is nothing more to write");
    assert_eq!(scores.tables().table(4).entries().len(), 1);
}

#[test]
fn a_draft_has_the_row_being_typed_and_the_typing_goes_on() {
    let mut scores = Scores::new(HighScores::default());
    assert_eq!(scores.draft(), None);
    scores.season_over(4, 800);
    scores.press(Press::Up);
    let draft = scores.draft().expect("a row is being typed");
    assert_eq!(draft.table(4).entries(), [row("BAA", 800)]);
    assert_eq!(scores.tables().table(4).entries(), []);
    assert!(scores.write_now());
    assert_eq!(*scores.tables(), draft);
}

#[test]
fn the_scores_petal_shows_the_current_table_first_and_the_arrows_turn_the_others() {
    // Given tables for four blossoms and for six
    let mut tables = tables(&[900]);
    tables.table_mut(6).insert(row("SIX", 60));
    let mut scores = Scores::new(tables);
    // When the scroll is unrolled from the title screen with four blossoms chosen
    scores.browse(4);
    run(&mut scores, 1.0);
    // Then the table for four comes first, without a lit row, with both signs
    let first = view(&scores);
    assert_eq!((first.blossoms, first.chosen, first.cursor), (4, None, None));
    assert!(first.less && first.more);
    assert_eq!(first.hint, ScoresView::BROWSE_HINT[0]);
    scores.say(Hint::Tap);
    assert_eq!(view(&scores).hint, "Tap to go back", "in the words of a finger");
    scores.say(Hint::Keys);
    assert_eq!(first.wash.half_height, 0.0, "no wash");
    assert_eq!(shown(&first)[0], Some(("AAA".to_owned(), 900)));
    // And → turns to five and six, stopping there; ← goes back down to two and to today's garden
    scores.press(Press::Right);
    assert_eq!(scores.press(Press::Right), ScoresOutcome::Nothing);
    scores.press(Press::Right);
    let last = view(&scores);
    assert_eq!(last.blossoms, 6);
    assert!(last.less && !last.more, "no table beyond six");
    assert_eq!(shown(&last)[0], Some(("SIX".to_owned(), 60)));
    for _ in 0..5 {
        scores.press(Press::Left);
    }
    let today = view(&scores);
    assert_eq!((today.blossoms, today.day), (HighScores::TODAY, None));
    assert!(!today.less && today.more, "no table before today's");
    assert!(today.rows.iter().all(Option::is_none), "an empty table");
    // And ↑ and ↓ do nothing; every turn of the table is told
    assert_eq!(scores.press(Press::Up), ScoresOutcome::Nothing);
    assert_eq!(scores.press(Press::Down), ScoresOutcome::Nothing);
    assert_eq!(
        scores.take_events(),
        [
            ScoresEvent::Opened,
            ScoresEvent::Table(5),
            ScoresEvent::Table(6),
            ScoresEvent::Table(5),
            ScoresEvent::Table(4),
            ScoresEvent::Table(3),
            ScoresEvent::Table(2),
            ScoresEvent::Table(HighScores::TODAY),
        ]
    );
}

#[test]
fn esc_or_enter_from_the_title_screen_go_back_to_the_pond() {
    for key in [Press::Back, Press::Confirm] {
        let mut scores = Scores::new(HighScores::default());
        scores.browse(9);
        assert_eq!(view_after(&mut scores).blossoms, 6, "out of range, the nearest table");
        assert_eq!(scores.press(key), ScoresOutcome::Closed(Back::Pond));
        assert!(!scores.is_open());
    }
}

#[test]
fn from_the_title_screen_a_tap_on_a_sign_turns_the_table_and_elsewhere_goes_back() {
    // Given the tables unrolled from the title screen on four blossoms
    let mut scores = Scores::new(HighScores::default());
    scores.browse(4);
    // When the › sign is tapped, a little off its centre, and then the ‹ sign twice
    let more = ScoresView::more_area();
    assert_eq!(scores.tap(more.x + 0.3, more.y - 0.3), ScoresOutcome::Nothing);
    assert_eq!(view_after(&mut scores).blossoms, 5);
    let less = ScoresView::less_area();
    scores.tap(less.x, less.y);
    scores.tap(less.x, less.y);
    assert_eq!(view_after(&mut scores).blossoms, 3);
    // Then a tap on the rows rolls the scroll up, back to the pond
    assert_eq!(scores.tap(0.0, ScoresView::row_y(4)), ScoresOutcome::Closed(Back::Pond));
}

#[test]
fn a_season_unrolls_the_scroll_afresh_after_the_tables_were_browsed() {
    // Given the tables browsed from the title screen and rolled up on six blossoms
    let mut scores = Scores::new(HighScores::default());
    scores.browse(6);
    scores.press(Press::Back);
    // When a season ends with three blossoms
    assert!(scores.season_over(3, 40));
    // Then the scroll is for the season: its table, the initials, no signs, and back to the game
    let view = view_after(&mut scores);
    assert_eq!(view.blossoms, 3);
    assert!(!view.less && !view.more);
    assert_eq!(scores.tap(ScoresView::MORE_X, ScoresView::TABLE_Y), ScoresOutcome::Nothing);
    assert_eq!(view_after(&mut scores).cursor.map(f32::round), Some(1.0), "the tap went on");
}

#[test]
fn the_rows_are_bands_across_the_paper_from_the_top() {
    assert!(ScoresView::row_y(0) < ScoresView::TABLE_Y);
    assert!(ScoresView::row_y(ROWS - 1) > ScoresView::HINT_Y);
    const { assert!(ScoresView::PAPER.half_height > ScoresView::TITLE_Y) };
    let band = ScoresView::band(3);
    assert!(band.contains(-2.7, ScoresView::row_y(3)) && band.contains(2.7, ScoresView::row_y(3) + 0.2));
    assert!(!band.contains(0.0, ScoresView::row_y(4)));
    assert!(ScoresView::less_area().contains(ScoresView::LESS_X, ScoresView::TABLE_Y));
    assert!(!ScoresView::less_area().contains(ScoresView::MORE_X, ScoresView::TABLE_Y));
    assert_eq!(ScoresView::row_y(usize::MAX), ROW_TOP - ROW_STEP * 255.0);
}

#[test]
fn todays_garden_has_its_table_with_its_day() {
    // Given the tables on a day
    let date = Date { year: 2026, month: 12, day: 27 };
    let mut scores = Scores::new(tables(&[900]));
    scores.turn_to(date);
    // When today's garden enters its table, which is empty
    assert!(scores.season_over(HighScores::TODAY, 40));
    // Then the scroll has the day, and the other tables have none
    let view = view_after(&mut scores);
    assert_eq!((view.blossoms, view.day), (HighScores::TODAY, Some(date)));
    // And once the initials are written it leads back to the pond
    for _ in 0..3 {
        scores.press(Press::Confirm);
    }
    assert_eq!(view_after(&mut scores).hint, ScoresView::TODAY_HINT[0]);
    scores.browse(4);
    assert_eq!(view_after(&mut scores).day, None);
}

#[test]
fn the_rows_of_another_tab_enter_the_tables_and_stay_when_these_are_saved() {
    let mut scores = Scores::new(tables(&[100]));
    scores.meet(tables(&[500, 100]));
    assert_eq!(scores.best(4), 500, "written by the other tab");
    assert!(scores.season_over(4, 300));
    assert_eq!(scores.typing.map(|typing| typing.rank), Some(1));
    // The page goes to the background: the draft is saved, and the other tab plays on.
    scores.meet(tables(&[500, 100]));
    let mut stored = scores.draft().expect("a row is being typed");
    scores.kept(stored.clone());
    stored.table_mut(4).insert(row("BOB", 400));
    // The row takes its place again, and the draft leaves it to the initials.
    scores.meet(stored.clone());
    assert_eq!(scores.typing.map(|typing| typing.rank), Some(2));
    scores.press(Press::Up);
    assert!(scores.write_now());
    scores.meet(stored);
    assert_eq!(scores.written, Some(2));
    let rows: Vec<_> =
        scores.tables().table(4).entries().iter().map(|row| (row.initials.as_str(), row.score)).collect();
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert_eq!((rows[1], rows[2].1), (("BOB", 400), 300));
    assert_ne!(rows[2].0, "AAA", "the draft is gone");
}

#[test]
fn a_season_overtaken_while_its_initials_are_typed_is_not_written() {
    let mut scores = Scores::new(HighScores::default());
    assert!(scores.season_over(4, 50));
    let best = tables(&[100, 200, 300, 400, 500, 600, 700, 800, 900, 1000]);
    scores.meet(best.clone());
    assert_eq!(scores.typing.map(|typing| typing.rank), Some(ROWS - 1), "at the bottom while it is typed");
    assert!(scores.write_now());
    scores.meet(best.clone());
    assert_eq!((scores.written, scores.tables()), (None, &best));
}
