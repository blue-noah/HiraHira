//! The HiraHira blossom catalogue (ADR 0012): arenas, seasons, blossoms and their rigs.
//!
//! It is the single source of truth for blossoms, colours and silhouettes. The core knows only six
//! abstract slots (ADR 0011); the catalogue says which blossom fills a slot in a season of an arena.
//! It is pure description: `const` data, without the standard library and without allocations. The
//! renderer depends on the catalogue, not the other way round: here are the shapes and the colours,
//! there the tessellator and the shader.
//!
//! The readability rules of the plan `seasonal-blossoms.md` are the catalogue's tests: different
//! silhouettes and distinct colours, also in greyscale and for people who see colours differently,
//! in every prefix of the slots.

#![cfg_attr(not(test), no_std)]

mod calendar;
mod catalogue;
mod japan;
mod rig;
mod season;
mod shape;

pub use calendar::Date;
pub use catalogue::{
    ARENAS, Arena, Backdrop, Dress, Family, Flower, JAPANESE_GARDEN, Motif, Place, SeasonSet, Silhouette,
    Sound,
};
pub use rig::{Fill, Palette, Rgb, Rig, Whorl};
pub use season::{Blossom, Season};
pub use shape::{Outline, Point, Segment, Shape};
