//! HiraHira per Amiga 1200 AGA, tutto in Rust (piano `docs/plans/porting-amiga.md`, decisione (c)).
//!
//! Il core del gioco è `hirahira_core` così com'è; il resto parla con AmigaOS solo con le chiamate
//! di sistema, scritte a mano in [`sys`]. Le parti senza sistema si provano anche sul Mac con
//! `cargo test`: i formati degli asset ([`formats`]), i tempi e i comandi ([`controls`]), la riga
//! di comando ([`arguments`]), che cosa si vede ([`look`]) e il campo composto ([`field`]).

#![cfg_attr(target_arch = "m68k", no_std)]

pub mod arguments;
pub mod controls;
pub mod field;
pub mod formats;
pub mod look;
pub mod motion;
pub mod sprites;

#[cfg(target_arch = "m68k")]
mod app;
#[cfg(target_arch = "m68k")]
mod assets;
#[cfg(target_arch = "m68k")]
mod display;
#[cfg(target_arch = "m68k")]
pub mod sys;
