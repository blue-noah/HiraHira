//! Settling under gravity (plan `vector-animations`, section 5): after a gust or a lock the
//! floating blossoms go down one row at a time in the core, but on screen they fall with constant
//! acceleration all the way, land together with the core and make a small hop.

use hirahira_core::{Board, Event, Game, Phase, Position, Row};

use super::{CELLS, TICKS_PER_SECOND, centre, index};
use crate::motion::{gravity, rebound};

/// The amplitude of the knock that makes a landed blossom hop: the highest hop is about a twelfth
/// of a cell.
const REBOUND: f32 = 0.35;
/// For how many ticks the hop lasts: the first one is over and the blossom is down again.
const REBOUND_TICKS: u16 = 24;

/// The memory of the settling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fall {
    /// The ticks since the start of the fall in progress: the blossoms still falling have gone down
    /// `ticks / settle_ticks_per_row` rows.
    ticks: u16,
    /// For how many ticks the blossom of each cell has been landed from a fall.
    arrivals: [Option<u16>; CELLS],
}

impl Default for Fall {
    fn default() -> Self {
        Self { ticks: 0, arrivals: [None; CELLS] }
    }
}

impl Fall {
    /// Records a tick: `before` and `phase` are the field and the phase before the tick.
    pub(super) fn observe(&mut self, before: &Board, phase: Phase, game: &Game, events: &[Event]) {
        let board = game.board();
        // A fall starts when settling begins, and again when the frost drops.
        let frost = events.iter().any(|event| matches!(event, Event::FrostDropped { .. }));
        let going_on = phase == Phase::Settling && game.phase() == Phase::Settling && !frost;
        self.ticks = if going_on { self.ticks.saturating_add(1) } else { 0 };
        for position in Position::all() {
            let arrival = &mut self.arrivals[index(position)];
            *arrival = if arrived(before, board, position) {
                Some(0)
            } else if board.is_free(position) || is_falling(board, position) {
                None
            } else {
                arrival.map(|ticks| ticks + 1).filter(|ticks| *ticks < REBOUND_TICKS)
            };
        }
    }

    /// The height at which the centre of the blossom in `position` is seen, at `alpha` of the way to
    /// the next tick. One still falling follows `rows × (t / T)²` from the start row to the landing
    /// row, where `T` is the length of its fall in the core; one that has just landed hops a little.
    pub(super) fn centre_y(&self, game: &Game, position: Position, alpha: f32) -> f32 {
        let (_, y) = centre(position);
        let board = game.board();
        let left = position.row.index() - landing(board, position);
        if left == 0 {
            let ticks = self.arrivals[index(position)];
            return y + ticks
                .map_or(0.0, |ticks| rebound((f32::from(ticks) + alpha) / TICKS_PER_SECOND, REBOUND));
        }
        let per_row = game.rules().timing.settle_ticks_per_row;
        let fallen = f32::from(self.ticks / per_row);
        let rows = f32::from(left) + fallen;
        let t = (f32::from(self.ticks) + alpha) / (rows * f32::from(per_row));
        y + fallen - gravity(rows, t)
    }
}

/// The row where the blossom in `position` will land: everything below it packs down.
fn landing(board: &Board, position: Position) -> u8 {
    let below = (0..position.row.index())
        .filter_map(Row::new)
        .filter(|row| !board.is_free(Position::new(position.column, *row)));
    u8::try_from(below.count()).unwrap_or(0)
}

/// The blossom in `position` is still falling: there is an empty cell below it.
pub(super) fn is_falling(board: &Board, position: Position) -> bool {
    !board.is_free(position) && landing(board, position) < position.row.index()
}

/// The blossom in `position` has just landed: in the tick it came down from the row above and no
/// longer falls.
fn arrived(before: &Board, board: &Board, position: Position) -> bool {
    let cell = board.cell(position);
    !cell.is_empty()
        && !is_falling(board, position)
        && position.offset(0, 1).is_some_and(|above| before.cell(above) == cell && is_falling(before, above))
}

#[cfg(test)]
mod tests;
