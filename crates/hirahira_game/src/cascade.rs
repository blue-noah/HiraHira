//! The cascade of a gust (ADR 0032): when each cell the wind carries away lights up, and when it
//! bursts into petals.
//!
//! The blossoms of a gust no longer burst all together. In a clear the whole group lights up at
//! once, then the blossoms burst one after the other, from the cell that completed the group
//! outwards; in the sweep of a full field a wind crosses the field from the top left to the bottom
//! right, and each blossom lights up and bursts when it arrives. So few petals are born in each
//! frame, and fewer fly at once.
//!
//! The rule is pure and in whole ticks, without floating point and without allocations, so that
//! the Amiga can follow it as it is (ADR 0025). It only says when: how a blossom lights up and lets
//! go of its petals is the presenter's.

use hirahira_core::{COLUMNS, Position, ROWS};

const CELLS: usize = COLUMNS as usize * ROWS as usize;

/// The pace of a gust, in ticks, from the length of a clear: with the 36 ticks of the default
/// rules, 6 of light, a cascade of at most 12 with at most 4 between two blossoms, and 18 in which
/// a blossom lets go of all its petals. The last petal of the last blossom comes off as the clear
/// ends, before the blossoms above fall into its cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GustPace {
    /// The ticks in which the blossoms light up and swell, before the first one bursts.
    pub charge: u16,
    /// The most ticks between two blossoms of a clear that burst one after the other.
    pub step: u16,
    /// The most ticks from the first burst of a clear to the last.
    pub spread: u16,
    /// In how many ticks a blossom lets go of all its petals, from the first to the last.
    pub burst: u16,
}

impl GustPace {
    /// The pace for a clear of `clear_ticks`: a sixth of it to light up, a third for the
    /// cascade, the rest to burst; a ninth between two blossoms, at least one tick.
    #[must_use]
    pub const fn of(clear_ticks: u16) -> Self {
        let charge = clear_ticks / 6;
        let spread = clear_ticks / 3;
        let step = if clear_ticks / 9 > 1 { clear_ticks / 9 } else { 1 };
        Self { charge, step, spread, burst: clear_ticks - charge - spread }
    }

    /// How many ticks after the first burst of a clear of `count` cells the cell `order` bursts,
    /// counted from 0 in the order of the cascade. The blossoms are evenly spaced, at most
    /// [`GustPace::step`] apart and all within [`GustPace::spread`].
    #[must_use]
    pub fn delay(self, order: u16, count: u16) -> u16 {
        if count < 2 {
            return 0;
        }
        // In 32 bits: with long gusts the products do not fit in 16.
        let gaps = u32::from(count) - 1;
        let span = (u32::from(self.step) * gaps).min(u32::from(self.spread));
        let delay = u32::from(order).min(gaps) * span / gaps;
        u16::try_from(delay).unwrap_or(self.spread)
    }

    /// The ticks, from the start of the gust, at which the cells of a clear of `count` cells
    /// burst, in the order of the cascade: also for the sounds, one soft note per blossom.
    pub fn moments(self, count: u16) -> impl Iterator<Item = u16> {
        (0..count).map(move |order| self.charge + self.delay(order, count))
    }
}

/// The moments of a cell in a gust, in ticks from its start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Burst {
    /// When the cell begins to light up and swell.
    pub light: u16,
    /// When its first petal comes off: the others follow in [`GustPace::burst`] ticks.
    pub start: u16,
}

/// When each cell of the field lights up and bursts, in the gust in progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cascade {
    pace: GustPace,
    bursts: [Burst; CELLS],
}

impl Cascade {
    /// The cascade of a clear of `clear_ticks` that carries away `cells`: they all
    /// light up together and burst one after the other, the nearest to `origin` first, then
    /// outwards. Between cells as near as one another the lower comes first, then the one on the
    /// left.
    #[must_use]
    pub fn clear(cells: impl IntoIterator<Item = Position>, origin: Position, clear_ticks: u16) -> Self {
        let pace = GustPace::of(clear_ticks);
        let mut order = [(0_u16, 0_u8, 0_u8); CELLS];
        let mut count = 0;
        // A cell given twice, or more cells than the field has, are left out.
        for position in cells {
            if count == CELLS
                || order[..count].iter().any(|(_, row, column)| {
                    (*row, *column) == (position.row.index(), position.column.index())
                })
            {
                continue;
            }
            let (column, row) = (position.column.index(), position.row.index());
            let across = u16::from(column.abs_diff(origin.column.index()));
            let up = u16::from(row.abs_diff(origin.row.index()));
            order[count] = (across * across + up * up, row, column);
            count += 1;
        }
        let order = &mut order[..count];
        // By insertion: the cells are few, and the Amiga, which follows this file as it is, would
        // carry 9 KB of the library's sort for them. The keys are all different, so the order is
        // the same with any sort.
        for sorted in 1..order.len() {
            let mut at = sorted;
            while at > 0 && order[at - 1] > order[at] {
                order.swap(at - 1, at);
                at -= 1;
            }
        }
        let mut bursts = [Burst::default(); CELLS];
        let total = u16::try_from(count).unwrap_or(u16::MAX);
        for (place, (_, row, column)) in (0..).zip(order.iter()) {
            bursts[index(*column, *row)] = Burst { light: 0, start: pace.charge + pace.delay(place, total) };
        }
        Self { pace, bursts }
    }

    /// The cascade of the sweep of a full field, `sweep_ticks` long, with the pace of a clear of
    /// `clear_ticks`: the wind crosses the field from the top left to the bottom right, a column
    /// taking as long as four rows. Each cell lights up when the wind reaches it, and bursts as in
    /// a clear; the last cell lets go of its last petal as the sweep ends.
    #[must_use]
    pub fn sweep(sweep_ticks: u16, clear_ticks: u16) -> Self {
        const COLUMN: u16 = 4;
        const FARTHEST: u16 = COLUMN * (COLUMNS as u16 - 1) + (ROWS as u16 - 1);
        let pace = GustPace::of(clear_ticks);
        let crossing = sweep_ticks.saturating_sub(pace.charge + pace.burst);
        let mut bursts = [Burst::default(); CELLS];
        for position in Position::all() {
            let (column, row) = (position.column.index(), position.row.index());
            let along = COLUMN * u16::from(column) + u16::from(ROWS - 1 - row);
            // At most the crossing, which is a `u16`.
            let light = u16::try_from(u32::from(along) * u32::from(crossing) / u32::from(FARTHEST))
                .unwrap_or(crossing);
            bursts[index(column, row)] = Burst { light, start: light + pace.charge };
        }
        Self { pace, bursts }
    }

    /// The pace of the gust.
    #[must_use]
    pub const fn pace(&self) -> GustPace {
        self.pace
    }

    /// When the cell lights up and bursts.
    #[must_use]
    pub fn burst(&self, position: Position) -> Burst {
        self.bursts[index(position.column.index(), position.row.index())]
    }
}

impl Default for Cascade {
    /// No gust: every cell would burst at once, with the pace of the default rules.
    fn default() -> Self {
        Self { pace: GustPace::of(36), bursts: [Burst::default(); CELLS] }
    }
}

fn index(column: u8, row: u8) -> usize {
    usize::from(row) * usize::from(COLUMNS) + usize::from(column)
}

#[cfg(test)]
mod tests;
