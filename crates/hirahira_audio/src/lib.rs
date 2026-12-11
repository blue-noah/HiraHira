//! L'audio di HiraHira (ADR 0008 e 0014): tutto è sintetizzato nel codice, niente campioni. Ogni
//! stagione ha la sua musica, i suoi effetti e i suoi suoni d'ambiente.
//!
//! [`Synth`] è puro e testato: riceve [`Cue`] e produce campioni. [`Speaker`] è l'adapter che
//! lo fa suonare con cpal, verificato ascoltando.

mod ambience;
mod cue;
mod music;
mod notes;
mod season;
mod speaker;
mod synth;
mod voice;

pub use cue::Cue;
pub use speaker::{Error, Speaker};
pub use synth::Synth;
