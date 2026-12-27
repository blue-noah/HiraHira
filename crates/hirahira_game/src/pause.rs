//! The sign of the pause: a small scroll in front of the still game that says how to go on, as the
//! grey of the garden alone does not.
//!
//! It hangs there as long as the game is paused and nothing else is in front of it, whatever paused
//! it, and rolls up when the game goes on. Here live its words and its transition; [`PauseView`]
//! says what to draw, in cells from the centre of the paper with y upwards, like
//! [`crate::QuestionView`].

use core::time::Duration;

use crate::menu::Area;
use crate::motion::smoothstep;

/// How long it takes to unroll, or to roll up: quick, because rolling up it covers a game in play.
const UNROLL_SECONDS: f32 = 0.2;

/// How the player goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Resume {
    /// Pressing the key with this written on it.
    Key(&'static str),
    /// Touching the screen.
    Tap,
}

impl Resume {
    /// The words that say it.
    #[must_use]
    pub fn words(self) -> String {
        match self {
            Self::Key(label) => format!("Press {label} to resume"),
            Self::Tap => "Tap to resume".to_owned(),
        }
    }
}

/// What to draw of the sign in a frame. Measurements are field cells from the centre of the paper,
/// with y upwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PauseView {
    /// How unrolled it is, from 0, rolled up under the rod, to 1, open.
    pub unrolled: f32,
    /// What it says to do.
    pub resume: Resume,
}

impl PauseView {
    /// What has happened, at the top.
    pub const TITLE: &'static str = "Paused";
    /// The paper: as wide as the field allows, with room for two lines.
    pub const PAPER: Area = Area { x: 0.0, y: 0.0, half_width: 2.7, half_height: 1.15 };
    /// The vertical centre of the title.
    pub const TITLE_Y: f32 = 0.45;
    /// The vertical centre of what to do.
    pub const RESUME_Y: f32 = -0.45;
}

/// The sign, shown or not.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PauseSign {
    /// How unrolled it is, from 0 to 1, without the curve.
    shown: f32,
    /// What it says, or said last while it rolls up.
    resume: Option<Resume>,
}

impl PauseSign {
    /// Lets `elapsed` of real time pass: with a way to `resume` the sign unrolls and says it;
    /// without, the game goes on or something else is in front of it, and the sign rolls up.
    pub fn advance(&mut self, elapsed: Duration, resume: Option<Resume>) {
        let step = elapsed.as_secs_f32() / UNROLL_SECONDS;
        if resume.is_some() {
            self.resume = resume;
            self.shown = (self.shown + step).min(1.0);
        } else {
            self.shown = (self.shown - step).max(0.0);
        }
    }

    /// What to draw: nothing if the sign is fully rolled up.
    #[must_use]
    pub fn view(&self) -> Option<PauseView> {
        let resume = self.resume.filter(|_| self.shown > 0.0)?;
        Some(PauseView { unrolled: smoothstep(self.shown), resume })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_how_to_go_on_as_long_as_the_pause_lasts() {
        let mut sign = PauseSign::default();
        assert_eq!(sign.view(), None);
        sign.advance(Duration::from_millis(100), Some(Resume::Key("P")));
        let half = sign.view().expect("it unrolls").unrolled;
        assert!(half > 0.0 && half < 1.0);
        sign.advance(Duration::from_mins(10), Some(Resume::Key("P")));
        let open = sign.view().expect("it stays");
        assert!((open.unrolled - 1.0).abs() < 1e-6);
        assert_eq!(open.resume.words(), "Press P to resume");
        sign.advance(Duration::from_millis(100), None);
        assert_eq!(sign.view().expect("it rolls up with its words").resume, Resume::Key("P"));
        sign.advance(Duration::from_millis(200), None);
        assert_eq!(sign.view(), None);
    }

    #[test]
    fn after_a_touch_it_says_to_tap() {
        let mut sign = PauseSign::default();
        sign.advance(Duration::from_secs(1), Some(Resume::Tap));
        assert_eq!(sign.view().expect("shown").resume.words(), "Tap to resume");
    }
}
