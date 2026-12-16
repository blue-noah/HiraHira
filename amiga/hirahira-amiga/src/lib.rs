//! HiraHira per Amiga 1200 AGA, tutto in Rust (piano `docs/plans/porting-amiga.md`, decisione (c)).
//!
//! Il core del gioco è `hirahira_core` così com'è; il resto parla con AmigaOS solo con le chiamate
//! di sistema, scritte a mano in [`sys`]. Le parti senza sistema si provano anche sul Mac con
//! `cargo test`: i formati degli asset ([`formats`]), i tempi e i comandi ([`controls`]), la riga
//! di comando ([`arguments`]), che cosa si vede ([`look`]), il campo composto ([`field`]), lo
//! sboccio con la palette ([`bloom`]) e i petali ([`petals`]).

#![cfg_attr(target_arch = "m68k", no_std)]

pub mod arguments;
pub mod blitter;
pub mod bloom;
pub mod controls;
pub mod copper;
pub mod debug;
pub mod field;
pub mod formats;
pub mod hooks;
pub mod look;
pub mod motion;
pub mod petals;
pub mod planar;
pub mod sprites;
pub mod unpack;

#[cfg(target_arch = "m68k")]
mod app;
#[cfg(target_arch = "m68k")]
mod assets;
#[cfg(target_arch = "m68k")]
mod blits;
#[cfg(target_arch = "m68k")]
mod display;
#[cfg(target_arch = "m68k")]
mod loader;
#[cfg(target_arch = "m68k")]
pub mod sys;
