//! HiraHira per Amiga 1200 AGA, tutto in Rust (piano `docs/plans/porting-amiga.md`, decisione (c)).
//!
//! Il core del gioco è `hirahira_core` così com'è; il resto parla con AmigaOS solo con le chiamate
//! di sistema, scritte a mano in [`sys`]. Le parti senza sistema si provano anche sul Mac con
//! `cargo test`: i formati degli asset ([`formats`]), i tempi e i comandi ([`controls`]), che cosa
//! si vede ([`look`]).

#![cfg_attr(target_arch = "m68k", no_std)]

pub mod controls;
pub mod field;
pub mod formats;
pub mod look;

#[cfg(target_arch = "m68k")]
mod app;
#[cfg(target_arch = "m68k")]
mod assets;
#[cfg(target_arch = "m68k")]
mod display;
#[cfg(target_arch = "m68k")]
pub mod sys;
