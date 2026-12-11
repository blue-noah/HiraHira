//! L'audio di HiraHira (ADR 0008): tutto è sintetizzato nel codice, niente campioni.
//!
//! [`Synth`] è puro e testato: riceve [`Cue`] e produce campioni. [`Speaker`] è l'adapter che
//! lo fa suonare con cpal, verificato ascoltando.

mod cue;
mod music;
mod notes;
mod speaker;
mod synth;
mod voice;

pub use cue::Cue;
pub use speaker::{Error, Speaker};
pub use synth::Synth;
