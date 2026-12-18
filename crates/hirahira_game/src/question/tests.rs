#![allow(clippy::float_cmp, reason = "the expected values are computed with the same operations")]

use super::*;

/// A question asked and fully unrolled.
fn asked() -> Question {
    let mut question = Question::default();
    question.ask();
    question.advance(Duration::from_secs(1));
    question
}

fn view(question: &Question) -> QuestionView {
    question.view().expect("the question is visible")
}

#[test]
fn at_first_nothing_is_asked_and_nothing_is_drawn() {
    let mut question = Question::default();
    assert!(!question.is_open());
    assert_eq!(question.chosen(), None);
    question.advance(Duration::from_secs(1));
    assert_eq!(question.view(), None);
}

#[test]
fn asking_unrolls_a_small_scroll_with_the_marker_on_yes() {
    let mut question = Question::default();
    question.ask();
    assert!(question.is_open());
    assert_eq!(question.chosen(), Some(Answer::Yes));
    assert_eq!(question.view(), None, "before the first frame it is still rolled up");
    question.advance(Duration::from_secs_f32(UNROLL_SECONDS / 2.0));
    assert!((view(&question).unrolled - 0.5).abs() < 1e-3, "at half time it is half unrolled");
    question.advance(Duration::from_secs(1));
    let view = view(&question);
    assert_eq!(view.unrolled, 1.0);
    assert_eq!(view.chosen, Answer::Yes.y());
    assert_eq!(view.wash, Area { y: Answer::Yes.y(), half_height: ROW_HALF, ..QuestionView::PAPER });
    assert_eq!(view.focus, [1.0, 0.0]);
}

#[test]
fn enter_alone_confirms_because_the_marker_starts_on_yes() {
    let mut question = asked();
    assert_eq!(question.press(Press::Confirm), Some(Answer::Yes));
    assert!(!question.is_open());
}

#[test]
fn escape_cancels_wherever_the_marker_is() {
    let mut question = asked();
    assert_eq!(question.press(Press::Back), Some(Answer::No));
    assert!(!question.is_open());
}

#[test]
fn y_and_q_again_confirm_and_n_cancels_at_once() {
    for (answer, expected) in [(Answer::Yes, Answer::Yes), (Answer::No, Answer::No)] {
        let mut question = asked();
        question.press(Press::Down);
        assert_eq!(question.answer(answer), Some(expected), "the marker does not matter");
        assert!(!question.is_open());
    }
}

#[test]
fn up_and_down_move_the_marker_and_enter_answers_with_the_chosen_row() {
    let mut question = asked();
    assert_eq!(question.press(Press::Down), None);
    assert_eq!(question.press(Press::Down), None, "it stops at the last row");
    assert_eq!(question.chosen(), Some(Answer::No));
    question.advance(Duration::from_secs(2));
    assert!((view(&question).chosen - Answer::No.y()).abs() < 1e-3, "the marker slides to No");
    assert!(view(&question).focus[1] > 0.99 && view(&question).focus[0] < 0.01);
    assert_eq!(question.press(Press::Left), None, "left and right do nothing");
    assert_eq!(question.press(Press::Right), None);
    assert_eq!(question.press(Press::Up), None);
    assert_eq!(question.chosen(), Some(Answer::Yes));
    question.press(Press::Down);
    assert_eq!(question.press(Press::Confirm), Some(Answer::No));
}

#[test]
fn the_mouse_chooses_the_row_under_it_and_a_click_answers_with_it() {
    let mut question = asked();
    question.hover(0.0, Answer::No.y());
    assert_eq!(question.chosen(), Some(Answer::No));
    question.hover(0.0, QuestionView::TITLE_Y);
    assert_eq!(question.chosen(), Some(Answer::No), "over the title nothing changes");
    question.hover(5.0, Answer::Yes.y());
    assert_eq!(question.chosen(), Some(Answer::No), "outside the paper nothing changes");
    assert_eq!(question.tap(0.0, QuestionView::TITLE_Y), None);
    assert!(question.is_open());
    assert_eq!(question.tap(QuestionView::LABEL_X, Answer::Yes.y()), Some(Answer::Yes));
    assert!(!question.is_open());
    let mut question = asked();
    assert_eq!(question.tap(1.5, Answer::No.y() - 0.3), Some(Answer::No), "anywhere on the row");
}

#[test]
fn once_answered_it_rolls_up_and_takes_no_more_answers() {
    let mut question = asked();
    question.answer(Answer::No);
    assert_eq!(question.chosen(), None);
    assert_eq!(question.answer(Answer::Yes), None);
    assert_eq!(question.press(Press::Confirm), None);
    assert_eq!(question.tap(0.0, Answer::Yes.y()), None);
    question.hover(0.0, Answer::No.y());
    question.advance(Duration::from_secs_f32(UNROLL_SECONDS / 2.0));
    assert!(question.view().is_some(), "it is still rolling up");
    question.advance(Duration::from_secs(1));
    assert_eq!(question.view(), None);
}

#[test]
fn asking_again_while_asked_changes_nothing_and_asking_anew_starts_on_yes() {
    let mut question = asked();
    question.press(Press::Down);
    question.ask();
    assert_eq!(question.chosen(), Some(Answer::No), "Q again is answered by the app, not here");
    question.answer(Answer::No);
    question.ask();
    assert_eq!(question.chosen(), Some(Answer::Yes));
    assert_eq!(view(&question).focus, [1.0, 0.0]);
}

#[test]
fn the_rows_lie_under_the_question_inside_the_paper() {
    assert_eq!(Answer::ALL.map(Answer::index), [0, 1]);
    assert_eq!(Answer::ALL.map(Answer::label), ["Yes", "No"]);
    let paper = QuestionView::PAPER;
    assert!(QuestionView::TITLE_Y > Answer::Yes.band().y + Answer::Yes.band().half_height);
    assert!(Answer::Yes.band().y - Answer::Yes.band().half_height >= Answer::No.band().y);
    for answer in Answer::ALL {
        let band = answer.band();
        assert_eq!((band.x, band.half_width), (paper.x, paper.half_width));
        assert!(band.y - band.half_height >= paper.y - paper.half_height);
        assert!(band.y + band.half_height <= paper.y + paper.half_height);
    }
    assert!(QuestionView::TITLE_Y < paper.half_height);
    assert!(QuestionView::MARKER_X < QuestionView::LABEL_X && -paper.half_width < QuestionView::MARKER_X);
    assert_eq!(QuestionView::TITLE, "Quit HiraHira?");
}
