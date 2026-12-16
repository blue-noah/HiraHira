//! Il disegno di HiraHira con wgpu: un adapter che trasforma una [`Scene`] in pixel (ADR 0002).
//!
//! La parte pura (disposizione, quadrilateri, cifre, QOI, rig delle immagini, sagome, tassellatore,
//! pennellate, rotolo e tavoletta, menu, lettere del testo, ordine di arrivo e sfumatura degli
//! sfondi) è testata; la parte che parla con la GPU sta in [`gpu`] ed è verificata giocando e con
//! l'esempio `snapshot`.
//!
//! Gli sfondi arrivano dalla porta [`Gallery`] (ADR 0017): su macOS sono inclusi nel programma
//! ([`Bundled`]), nel browser si scaricano a parte.
//!
//! [`Scene`]: hirahira_game::Scene

mod backdrop;
mod block_on;
mod brush;
#[cfg(not(target_arch = "wasm32"))]
mod bundled;
mod digits;
mod fill;
// Generato da `scripts/glyphs.py`: rustfmt non lo tocca, così rigenerarlo dà lo stesso file.
#[rustfmt::skip]
mod font;
mod frame;
mod gpu;
mod ink;
mod layout;
mod menu;
mod mount;
mod painting;
#[cfg(not(target_arch = "wasm32"))]
mod qoi;
mod rig;
mod tessellate;
mod text;

pub use backdrop::{Backdrops, Layer, tone};
pub use block_on::block_on;
#[cfg(not(target_arch = "wasm32"))]
pub use bundled::Bundled;
pub use frame::{Batch, Draw, Frame, Instance, Petal, Print, Texture};
pub use gpu::{Error, Renderer};
#[cfg(not(target_arch = "wasm32"))]
pub use gpu::{snapshot, snapshot_in, snapshot_with};
pub use ink::Stroke;
pub use layout::{Layout, Rect};
pub use menu::{Drawing, paper_point};
pub use mount::{Kind, Ornament};
pub use painting::{Gallery, Image, Painting, hang_everything, hang_in_order, loading_order};
pub use rig::{Affine, Form, Look, Placed, Rigs, Shape, catalogue, look, petals};
pub use text::{Align, GlyphVertex, Ink, Letter, Letters, Line};
