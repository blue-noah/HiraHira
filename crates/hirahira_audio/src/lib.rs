//! HiraHira's audio (ADR 0008, 0014 and 0029): everything is synthesised in code, no samples. Each
//! season has its own music, its own effects and its own ambient sounds; the title screen has the
//! pond, in the season the game will start in.
//!
//! [`Synth`] is pure and tested: it receives [`Cue`]s and produces samples. [`Speaker`] is the adapter
//! that plays it with cpal, verified by listening.

mod ambience;
mod cue;
pub mod export;
mod music;
mod notes;
mod pond;
mod season;
mod speaker;
mod synth;
mod voice;

pub use cue::Cue;
pub use speaker::{Error, Speaker};
pub use synth::{Place, Synth};
pub use voice::Timbre;
