//! Il disegno di HiraHira con wgpu: un adapter che trasforma una [`Scene`] in pixel (ADR 0002).
//!
//! La parte pura (disposizione, quadrilateri, cifre, QOI, rig delle immagini, sagome, tassellatore,
//! pennellate, rotolo e tavoletta) è testata; la parte che parla con la GPU sta in [`gpu`] ed è
//! verificata giocando e con l'esempio `snapshot`.
//!
//! [`Scene`]: hirahira_game::Scene

mod block_on;
mod brush;
mod digits;
mod frame;
mod gpu;
mod ink;
mod layout;
mod mount;
mod qoi;
mod rig;
mod tessellate;

pub use block_on::block_on;
pub use frame::{Batch, Draw, Frame, Instance, Petal, Texture};
pub use gpu::{Error, Renderer, snapshot};
pub use ink::Stroke;
pub use layout::{Layout, Rect};
pub use mount::{Kind, Ornament};
pub use rig::{Form, Shape};
