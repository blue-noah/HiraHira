//! Le regole di HiraHira.
//!
//! Il core è deterministico: a parità di regole, seme e pulsanti premuti a ogni tick, la partita è
//! identica su qualsiasi macchina. Non usa la libreria standard, non alloca memoria, non usa numeri in
//! virgola mobile e non ha dipendenze (ADR 0003).

#![cfg_attr(not(test), no_std)]

mod blossom;
mod board;
mod events;
mod game;
mod geometry;
mod input;
mod pair;
mod random;
mod rules;
mod season;

pub use blossom::{Blossom, Cell};
pub use board::{Board, CellMask};
pub use events::{Event, Events};
pub use game::{Game, Phase, Progress};
pub use geometry::{COLUMNS, Column, Position, ROWS, Row, VISIBLE_ROWS};
pub use input::Buttons;
pub use pair::{Landing, Orientation, Pair, PairKinds};
pub use rules::{AutoRepeat, Frost, Rules, RulesError, Scoring, Seasons, Speed, Timing, Varieties};
pub use season::Season;
