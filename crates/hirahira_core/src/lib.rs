//! The rules of HiraHira.
//!
//! The core is deterministic: given the same rules, seed and buttons pressed on each tick, the game is
//! identical on any machine. It does not use the standard library, does not allocate memory, does not
//! use floating-point numbers and has no dependencies (ADR 0003).

#![cfg_attr(not(test), no_std)]

mod board;
mod events;
mod game;
mod geometry;
mod input;
mod modes;
mod pair;
mod random;
mod rules;
mod variety;

pub use board::{Board, CellMask};
pub use events::{Event, Events};
pub use game::{Game, Phase, Progress};
pub use geometry::{COLUMNS, Column, Position, ROWS, Row, VISIBLE_ROWS};
pub use input::Buttons;
pub use modes::{Pace, TODAY_PAIRS, today_seed};
pub use pair::{Landing, Orientation, Pair, PairKinds};
pub use random::Random;
pub use rules::{AutoRepeat, Frost, Rules, RulesError, Scoring, Seasons, Speed, Timing, Varieties};
pub use variety::{Cell, Variety};
