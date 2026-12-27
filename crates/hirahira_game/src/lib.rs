//! The HiraHira application: opens on the title screen, the pond (ADR 0028); advances the game at
//! fixed ticks and translates it into a scene to draw, with the animations; recognises on-screen
//! gestures and translates them into buttons. Knows nothing about windows, GPU or audio (ADR 0002).

mod cascade;
mod gestures;
mod high_scores;
mod insets;
mod menu;
mod motion;
mod particles;
mod pause;
mod presenter;
mod question;
mod scene;
mod scores;
mod session;
mod settings;
pub mod stats;
mod title;
mod touch_pad;

// The core's, with the settings and the session that use them.
pub use hirahira_core::{Pace, TODAY_PAIRS};

pub use cascade::{Burst, Cascade, GustPace};
pub use gestures::{Direction, Finger, Gesture, Gestures, HOLD_TIME, TAP_SLOP, TAP_TIME, Touch};
pub use high_scores::{
    Entry, HighScores, INITIALS, Initials, InitialsEntry, LETTERS, ROWS, ScoresStore, Table,
};
pub use insets::Insets;
pub use menu::{Area, Atlas, Bird, Dot, Exit, Leaf, Line, Menu, MenuView, Outcome, Press, Row, Sheet};
pub use pause::{PauseSign, PauseView, Resume};
pub use question::{Answer, Question, QuestionView};
pub use scene::{Background, Bloom, Image, Morph, PLANTS, Scene, Sprite, Tint};
pub use scores::{Back, Scores, ScoresEvent, ScoresOutcome, ScoresView};
pub use session::{Session, TICK, TICKS_PER_SECOND};
pub use settings::{Settings, SettingsStore};
pub use title::{
    Breed, Choice, Drift, Fish, Floater, Hint, Lotus, Pad, Plan, PondView, Ring, Slot, Stage, Title,
    TitleEvent, Words,
};
pub use touch_pad::TouchPad;
