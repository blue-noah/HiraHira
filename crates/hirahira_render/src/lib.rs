//! Il disegno di HiraHira con wgpu: un adapter che trasforma una [`Scene`] in pixel (ADR 0002).
//!
//! La parte pura (disposizione, atlante, quadrilateri, cifre, QOI) è testata; la parte che parla
//! con la GPU sta in [`gpu`] ed è verificata giocando.
//!
//! [`Scene`]: hirahira_game::Scene

mod atlas;
mod block_on;
mod digits;
mod frame;
mod gpu;
mod layout;
mod qoi;

pub use block_on::block_on;
pub use frame::{Batch, Frame, Instance, Texture};
pub use gpu::{Error, Renderer, snapshot};
pub use layout::{Layout, Rect};
