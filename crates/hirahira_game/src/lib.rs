//! The HiraHira application: advances the game at fixed ticks and translates it into a scene to draw,
//! with the animations; recognises on-screen gestures and translates them into buttons. Knows nothing
//! about windows, GPU or audio (ADR 0002).

mod gestures;
mod menu;
mod motion;
mod particles;
mod presenter;
mod question;
mod scene;
mod session;
mod settings;
mod touch_pad;

pub use gestures::{Direction, Finger, Gesture, Gestures, HOLD_TIME, TAP_SLOP, TAP_TIME, Touch};
pub use menu::{Area, Atlas, Bird, Dot, Exit, Leaf, Line, Menu, MenuView, Outcome, Press, Row, Sheet};
pub use question::{Answer, Question, QuestionView};
pub use scene::{Background, Bloom, Image, Morph, Scene, Sprite, Tint};
pub use session::{Session, TICK, TICKS_PER_SECOND};
pub use settings::{Pace, Settings, SettingsStore};
pub use touch_pad::TouchPad;
