//! The question before leaving: Q pauses the game, or waits over the menu, and a small scroll
//! asks "Quit HiraHira?" with two rows, "Yes" and "No", like the menu's rows (ADR 0026).
//!
//! It is answered with the keyboard, the mouse or a touch:
//!
//! - yes: Y, Q pressed again, or Enter and space on the "Yes" row, where the marker starts;
//! - no: N, Esc, or Enter and space on the "No" row;
//! - the arrows, or W and S, move the marker; the mouse moves it too, and a click or a tap on a
//!   row answers with that row.
//!
//! Here live the chosen row and the transitions; [`QuestionView`] says what to draw, in cells from
//! the centre of the paper with y upwards, like [`crate::MenuView`]. What quitting means is up to
//! the app: on macOS the window closes, in the browser the landing page comes back.

use core::time::Duration;

use crate::menu::{Area, Press};
use crate::motion::smoothstep;

/// An answer to the question.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Answer {
    /// Quit.
    Yes,
    /// Stay: everything goes back to where it was.
    No,
}

impl Answer {
    /// Both answers, from the top.
    pub const ALL: [Self; 2] = [Self::Yes, Self::No];

    /// The position of the answer in [`Answer::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The word written in its row.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Yes => "Yes",
            Self::No => "No",
        }
    }

    /// The centre of its row of words, in cells from the centre of the paper.
    #[must_use]
    pub const fn y(self) -> f32 {
        match self {
            Self::Yes => YES_Y,
            Self::No => NO_Y,
        }
    }

    /// The whole row, from one edge of the paper to the other: where the mouse or a touch chooses it.
    #[must_use]
    pub const fn band(self) -> Area {
        Area { x: 0.0, y: self.y(), half_width: PAPER.half_width, half_height: ROW_HALF }
    }
}

/// What to draw of the question in a frame. Measurements are field cells from the centre of the
/// paper, with y upwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuestionView {
    /// How unrolled it is, from 0, rolled up under the rod, to 1, open.
    pub unrolled: f32,
    /// Where the chosen-row marker is, vertically: it slides from one row to the other.
    pub chosen: f32,
    /// The wash of the chosen row: it slides with the marker.
    pub wash: Area,
    /// How much each answer is the chosen one, from 0 to 1, in the order of [`Answer::ALL`].
    pub focus: [f32; 2],
}

impl QuestionView {
    /// The question, at the top in the centre.
    pub const TITLE: &'static str = "Quit HiraHira?";
    /// The paper: a small scroll, much shorter than the menu's.
    pub const PAPER: Area = PAPER;
    /// The vertical centre of the question.
    pub const TITLE_Y: f32 = 0.95;
    /// The chosen-row marker, horizontally, as in the menu.
    pub const MARKER_X: f32 = -1.35;
    /// Where the words of the answers start.
    pub const LABEL_X: f32 = -1.0;
}

/// The paper, the rows of the two answers and how tall each is from its centre.
const PAPER: Area = Area { x: 0.0, y: 0.0, half_width: 2.2, half_height: 1.55 };
const YES_Y: f32 = 0.05;
const NO_Y: f32 = -0.85;
const ROW_HALF: f32 = 0.45;
/// How long it takes to unroll, or to roll up: a little quicker than the menu.
const UNROLL_SECONDS: f32 = 0.4;
/// How quickly marker, wash and focus reach the chosen row, as in the menu.
const MARKER_RATE: f32 = 14.0;
const FOCUS_RATE: f32 = 10.0;

/// The question: open or not, the chosen answer and the transitions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Question {
    open: bool,
    chosen: Option<Answer>,
    /// How unrolled it is, from 0 to 1, without the curve.
    shown: f32,
    /// The answer of the marker, from 0, "Yes", to 1, "No", also halfway.
    marker: f32,
    focus: [f32; 2],
}

impl Question {
    /// The question is asked and receives the keys, the mouse and the touches.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// The answer the marker is on, while the question is open.
    #[must_use]
    pub const fn chosen(&self) -> Option<Answer> {
        if self.open { self.chosen } else { None }
    }

    /// Asks the question, with the marker on "Yes": Enter alone confirms. If it is already asked,
    /// nothing changes.
    pub fn ask(&mut self) {
        if !self.open {
            self.open = true;
            self.chosen = Some(Answer::Yes);
            self.marker = 0.0;
            self.focus = [1.0, 0.0];
        }
    }

    /// Answers straight away, as Y, Q and N do: the question closes. With the question closed it
    /// does nothing.
    pub const fn answer(&mut self, answer: Answer) -> Option<Answer> {
        if !self.open {
            return None;
        }
        self.open = false;
        Some(answer)
    }

    /// A menu key: up and down move the marker, Enter or space answer with the chosen row, Esc
    /// answers no. Left and right do nothing.
    pub fn press(&mut self, press: Press) -> Option<Answer> {
        let chosen = self.chosen()?;
        match press {
            Press::Up => self.chosen = Some(Answer::Yes),
            Press::Down => self.chosen = Some(Answer::No),
            Press::Confirm => return self.answer(chosen),
            Press::Back => return self.answer(Answer::No),
            Press::Left | Press::Right => {}
        }
        None
    }

    /// The mouse passes over the paper, in cells from its centre: the row under the pointer
    /// becomes the chosen one.
    pub fn hover(&mut self, x: f32, y: f32) {
        if let Some(answer) = self.answer_at(x, y) {
            self.chosen = Some(answer);
        }
    }

    /// A touch or a click on the paper, in cells from its centre: a row answers with its word.
    /// Elsewhere, or with the question closed, it does nothing.
    pub fn tap(&mut self, x: f32, y: f32) -> Option<Answer> {
        let answer = self.answer_at(x, y)?;
        self.chosen = Some(answer);
        self.answer(answer)
    }

    /// The answer whose row is at (x, y), if the question is open.
    fn answer_at(&self, x: f32, y: f32) -> Option<Answer> {
        if !self.open {
            return None;
        }
        Answer::ALL.into_iter().find(|answer| answer.band().contains(x, y))
    }

    /// Lets `elapsed` of real time pass: the scroll unrolls or rolls up, the marker slides.
    pub fn advance(&mut self, elapsed: Duration) {
        let seconds = elapsed.as_secs_f32();
        let step = seconds / UNROLL_SECONDS;
        self.shown = if self.open { (self.shown + step).min(1.0) } else { (self.shown - step).max(0.0) };
        let chosen = self.chosen.unwrap_or(Answer::Yes);
        let approach = |value: &mut f32, target: f32, rate: f32| {
            *value += (target - *value) * (1.0 - (-rate * seconds).exp());
        };
        approach(&mut self.marker, f32::from(u8::from(chosen == Answer::No)), MARKER_RATE);
        for (focus, answer) in self.focus.iter_mut().zip(Answer::ALL) {
            approach(focus, f32::from(u8::from(answer == chosen)), FOCUS_RATE);
        }
    }

    /// What to draw: nothing if the scroll is fully rolled up.
    #[must_use]
    pub fn view(&self) -> Option<QuestionView> {
        if self.shown <= 0.0 {
            return None;
        }
        let chosen = YES_Y + (NO_Y - YES_Y) * self.marker;
        Some(QuestionView {
            unrolled: smoothstep(self.shown),
            chosen,
            wash: Area { y: chosen, half_height: ROW_HALF, ..PAPER },
            focus: self.focus,
        })
    }
}

#[cfg(test)]
mod tests;
