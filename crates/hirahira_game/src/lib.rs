//! L'applicazione di HiraHira: fa avanzare la partita a tick fissi e la traduce in una scena da
//! disegnare, con le animazioni. Non sa niente di finestre, GPU o audio (ADR 0002).

mod menu;
mod motion;
mod particles;
mod presenter;
mod scene;
mod session;
mod settings;

pub use menu::{Area, Bird, Exit, Leaf, Menu, MenuView, Outcome, Press, Row};
pub use scene::{Background, Bloom, Image, Scene, Sprite, Tint};
pub use session::{Session, TICK, TICKS_PER_SECOND};
pub use settings::{Pace, Settings, SettingsStore};
