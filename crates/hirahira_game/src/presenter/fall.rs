//! La ricaduta con gravità (piano `animazioni-vettoriali`, sezione 5): dopo una raffica o un
//! blocco i fiori sospesi scendono di una riga alla volta nel core, ma a schermo cadono con
//! accelerazione costante per tutto il tragitto, arrivano insieme al core e fanno un piccolo salto.

use hirahira_core::{Board, Event, Game, Phase, Position, Row};

use super::{CELLS, TICKS_PER_SECOND, centre, index};
use crate::motion::{gravity, rebound};

/// L'ampiezza del colpo che fa saltare un fiore arrivato: il salto più alto è circa un dodicesimo
/// di cella.
const REBOUND: f32 = 0.35;
/// Per quanti tick dura il salto: il primo è finito e il fiore è di nuovo giù.
const REBOUND_TICKS: u16 = 24;

/// La memoria della ricaduta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fall {
    /// I tick dall'inizio della caduta in corso: i fiori che cadono ancora sono scesi di
    /// `ticks / settle_ticks_per_row` righe.
    ticks: u16,
    /// Da quanti tick è arrivato da una caduta il fiore di ogni cella.
    arrivals: [Option<u16>; CELLS],
}

impl Default for Fall {
    fn default() -> Self {
        Self { ticks: 0, arrivals: [None; CELLS] }
    }
}

impl Fall {
    /// Registra un tick: `before` e `phase` sono il campo e la fase prima del tick.
    pub(super) fn observe(&mut self, before: &Board, phase: Phase, game: &Game, events: &[Event]) {
        let board = game.board();
        // Una caduta comincia quando si entra nella ricaduta, e di nuovo quando cade la brina.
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

    /// L'altezza a cui si vede il centro del fiore in `position`, a `alpha` del tempo verso il
    /// prossimo tick. Chi cade ancora segue `rows × (t / T)²` dalla riga di partenza a quella di
    /// arrivo, dove `T` è la durata della sua caduta nel core; chi è appena arrivato salta un poco.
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

/// La riga dove arriverà il fiore in `position`: sotto di lui tutto si compatta.
fn landing(board: &Board, position: Position) -> u8 {
    let below = (0..position.row.index())
        .filter_map(Row::new)
        .filter(|row| !board.is_free(Position::new(position.column, *row)));
    u8::try_from(below.count()).unwrap_or(0)
}

/// Il fiore in `position` sta ancora cadendo: sotto di lui c'è una cella vuota.
pub(super) fn is_falling(board: &Board, position: Position) -> bool {
    !board.is_free(position) && landing(board, position) < position.row.index()
}

/// Il fiore in `position` è appena arrivato: nel tick è sceso dalla riga sopra e non cade più.
fn arrived(before: &Board, board: &Board, position: Position) -> bool {
    let cell = board.cell(position);
    !cell.is_empty()
        && !is_falling(board, position)
        && position.offset(0, 1).is_some_and(|above| before.cell(above) == cell && is_falling(before, above))
}

#[cfg(test)]
mod tests;
