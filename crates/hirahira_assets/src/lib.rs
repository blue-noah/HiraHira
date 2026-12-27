//! Prepares the assets of the other machines and of the website from the paintings and the vector
//! blossoms. The game's own backgrounds come from `scripts/build-backgrounds.sh` (ADR 0050); everything
//! else in it is vector and drawn by the code (ADR 0010).
//!
//! The assets of the Amiga 1200 AGA: paintings, blossoms and font in indexed colours, in
//! IFF ILBM and in raw planes ([`amiga`]).
//!
//! And the assets of the MSX2++ proof of concept on the V9968: the painting on SCREEN 8 with the
//! extended palette, the blossoms and the texts for the command engine, the sprites of mode 3
//! and the measures of the colours ([`msx`]).
//!
//! And what the website needs from the game: its data and the blossoms as SVG ([`site`]).

pub mod amiga;
pub mod msx;
pub mod site;
