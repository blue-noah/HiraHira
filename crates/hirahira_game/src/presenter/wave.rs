//! The season-change wave (ADR 0018): a wind crosses the field from left to right and then the
//! tablet. Each blossom it reaches closes into a bud, changes shape and reopens as the blossom of
//! the same slot in the new season. The core knows nothing of it: a slot stays the same slot, and
//! the colour of the slot does not change.

use hirahira_core::{Board, COLUMNS, Cell, Game, Phase, Position};

use super::{CELLS, centre, index};
use crate::motion::{MORPH_TICKS, morph, scatter};
use crate::particles::Particles;
use crate::scene::{Bloom, Image, Morph, Sprite};

/// In how many ticks the wind crosses the field, from the left edge to the right.
const CROSSING_TICKS: f32 = 40.0;
/// Where the two niches of the tablet roughly are, in cells from the left edge of the field
/// (ADR 0016): the wind reaches them after the field, at the same speed.
const PREVIEW_COLUMNS: [f32; 2] = [7.8, 9.1];
/// One blossom in so many lets go of a petal of the ending season when the wind reaches it: a
/// barely hinted breath.
const SHED_ONE_IN: u32 = 3;

/// The wave tick at which the wind arrives `x` cells from the left edge of the field.
fn arrival(x: f32) -> f32 {
    CROSSING_TICKS * x / f32::from(COLUMNS)
}

/// The wave tick at which the wind arrives at the cell's column.
fn column_arrival(position: Position) -> f32 {
    arrival(centre(position).0)
}

/// After these ticks the wave has passed over the second niche of the tablet too.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a small, positive constant")]
const END: u16 = (CROSSING_TICKS * PREVIEW_COLUMNS[1] / COLUMNS as f32 + MORPH_TICKS) as u16 + 1;

/// The wave in progress.
///
/// A blossom changes when the wind first touches it, and from then on it never goes back. The
/// pair moves, so the wave remembers when it touched it; when the pair lands, its blossoms carry
/// that moment into the cell, and take it with them if they fall.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Wave {
    /// The ticks since the season change: the wave starts together with the fade of the background
    /// and of the music.
    ticks: u16,
    /// The wave tick at which the wind touched the pair in play.
    pair: f32,
    /// The wave tick at which the wind touched the blossom of each cell.
    cells: [f32; CELLS],
}

impl Default for Wave {
    /// No wave: it passed long ago.
    fn default() -> Self {
        Self { ticks: END, ..Self::start() }
    }
}

impl Wave {
    /// The wave that starts with the season change: each blossom waits for the wind in its column.
    pub(super) fn start() -> Self {
        let mut cells = [0.0; CELLS];
        for position in Position::all() {
            cells[index(position)] = column_arrival(position);
        }
        Self { ticks: 0, pair: f32::INFINITY, cells }
    }

    /// One more tick.
    pub(super) fn tick(&mut self) {
        self.ticks = self.ticks.saturating_add(1).min(END);
    }

    /// After the tick: `before` and `phase` are the field and the phase before the tick. Follows the
    /// pair in play, new if `fresh`, and the blossoms that land or fall; the blossoms the wind has
    /// just touched now and then let go of a petal of the ending season.
    pub(super) fn follow(
        &mut self,
        before: &Board,
        phase: Phase,
        game: &Game,
        fresh: bool,
        particles: &mut Particles,
    ) {
        if self.ticks >= END {
            return;
        }
        let board = game.board();
        match phase {
            Phase::Playing(_) => self.land(before, board),
            Phase::Settling if board != before => self.fall(before),
            _ => {}
        }
        if let Phase::Playing(pair) = game.phase() {
            let touched = arrival(centre(pair.pivot()).0);
            self.pair = if fresh { touched } else { self.pair.min(touched) };
        }
        let now = f32::from(self.ticks);
        for position in Position::all().filter(|position| position.row.is_visible()) {
            let Cell::Blossom(blossom) = board.cell(position) else { continue };
            let touched = self.cells[index(position)];
            let picked = scatter(u32::try_from(index(position)).unwrap_or(0) ^ game.pieces())
                .is_multiple_of(SHED_ONE_IN);
            if picked && touched > now - 1.0 && touched <= now {
                let (x, y) = centre(position);
                particles.shed(blossom, x, y);
            }
        }
    }

    /// The pair has landed: its cells remember when the wind touched it, if before their
    /// column.
    fn land(&mut self, before: &Board, board: &Board) {
        for position in Position::all() {
            if before.cell(position).is_empty() && !board.cell(position).is_empty() {
                self.cells[index(position)] = column_arrival(position).min(self.pair);
            }
        }
    }

    /// The floating blossoms have gone down one row, and their moment with them.
    fn fall(&mut self, before: &Board) {
        // A floating blossom always has a free cell below.
        let falls: Vec<(Position, Position)> = Position::all()
            .filter(|position| before.is_floating(*position))
            .filter_map(|position| position.offset(0, -1).map(|below| (position, below)))
            .collect();
        let cells = self.cells;
        for (from, _) in &falls {
            self.cells[index(*from)] = column_arrival(*from);
        }
        for (from, to) in falls {
            self.cells[index(to)] = cells[index(from)];
        }
    }

    /// The blossom of the cell `position`, as the wave passes.
    pub(super) fn cell(&self, sprite: Sprite, position: Position, alpha: f32) -> Sprite {
        match sprite.image {
            Image::Blossom(_) => turned(sprite, self.at(self.cells[index(position)], alpha)),
            _ => sprite,
        }
    }

    /// The silhouettes and the blossoms of the pair, as the wave passes: the pair's blossoms start at
    /// `pair_from`, those before are the cells, already transformed with [`Wave::cell`].
    pub(super) fn pass_over(&self, sprites: &mut [Sprite], pair_from: usize, alpha: f32) {
        for (place, sprite) in sprites.iter_mut().enumerate() {
            let of_pair = match sprite.image {
                Image::Ghost(_) => true,
                Image::Blossom(_) => place >= pair_from,
                _ => false,
            };
            if of_pair {
                *sprite = turned(*sprite, self.at(self.pair, alpha));
            }
        }
    }

    /// How the two pairs of the tablet look.
    pub(super) fn preview(&self, alpha: f32) -> [Morph; 2] {
        PREVIEW_COLUMNS.map(|x| self.at(arrival(x), alpha))
    }

    /// The change of shape of a blossom touched by the wind at wave tick `touched`.
    fn at(&self, touched: f32, alpha: f32) -> Morph {
        if self.ticks >= END {
            return Morph::DONE;
        }
        morph(f32::from(self.ticks) + alpha - touched)
    }
}

/// The blossom `sprite` at the `morph` stage of the change of shape.
fn turned(sprite: Sprite, morph: Morph) -> Sprite {
    Sprite {
        scale_x: sprite.scale_x * morph.scale,
        scale_y: sprite.scale_y * morph.scale,
        bloom: Bloom { open: sprite.bloom.open * morph.open, ..sprite.bloom },
        previous: morph.previous,
        ..sprite
    }
}

#[cfg(test)]
mod tests;
