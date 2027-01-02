//! HiraHira for the Amiga 1200 AGA, all in Rust (plan `docs/plans/amiga-port.md`, decision (c)).
//!
//! The game's core is `hirahira_core` as it is; the rest talks to AmigaOS only through system
//! calls, written by hand in [`sys`]. The parts without the system are also tested on the Mac with
//! `cargo test`: the asset formats ([`formats`]), timing and controls ([`controls`]), the command
//! line ([`arguments`]), what is seen ([`look`]), the composed field ([`field`]), the bloom with
//! the palette ([`bloom`]), the petals ([`petals`]), the plants of
//! the garden ([`plants`]), the question before quitting ([`question`]) and the
//! breathing light of the painting ([`living`]).

#![cfg_attr(target_arch = "m68k", no_std)]

pub mod arguments;
pub mod bare;
pub mod blitter;
pub mod bloom;
pub mod chipset;
pub mod fubuki;
/// The desktop game's files that the Amiga follows as they are.
#[path = "../../../crates/hirahira_game/src"]
pub mod game {
    /// The cascade of a gust (ADR 0032): when each blossom lights up and bursts, the desktop's own
    /// file with its tests.
    pub mod cascade;
}
pub mod coded;
pub mod controls;
pub mod copper;
pub mod debug;
pub mod field;
pub mod formats;
pub mod gusts;
pub mod hooks;
pub mod living;
pub mod look;
pub mod motion;
pub mod packed;
pub mod part;
pub mod petals;
pub mod pictures;
pub mod planar;
pub mod plants;
pub mod pond;
pub mod question;
pub mod save;
pub mod service;
pub mod sound;
pub mod sprites;
pub mod stems;
pub mod stick;
pub mod sway;
pub mod today;
pub mod trace;
pub mod unpack;
pub mod water;

#[cfg(target_arch = "m68k")]
mod app;
#[cfg(target_arch = "m68k")]
mod assets;
#[cfg(target_arch = "m68k")]
mod blits;
#[cfg(target_arch = "m68k")]
mod display;
#[cfg(target_arch = "m68k")]
mod extras;
#[cfg(target_arch = "m68k")]
mod loader;
#[cfg(target_arch = "m68k")]
mod memory;
#[cfg(target_arch = "m68k")]
mod paula;
#[cfg(target_arch = "m68k")]
mod start;
#[cfg(target_arch = "m68k")]
pub mod sys;
