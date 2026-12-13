//! L'applicazione di HiraHira: fa avanzare la partita a tick fissi e la traduce in una scena da
//! disegnare, con le animazioni; riconosce i gesti sullo schermo e li traduce in pulsanti. Non sa
//! niente di finestre, GPU o audio (ADR 0002).

mod gestures;
mod motion;
mod particles;
mod presenter;
mod scene;
mod session;
mod settings;
mod touch_pad;

pub use gestures::{Direction, Finger, Gesture, Gestures, TAP_SLOP, TAP_TIME, Touch};
pub use scene::{Background, Bloom, Image, Morph, Scene, Sprite, Tint};
pub use session::{Session, TICK, TICKS_PER_SECOND};
pub use settings::{Pace, Settings, SettingsStore};
pub use touch_pad::TouchPad;
