//! The stems between two equal neighbouring flowers at rest, as on the desktop: a green thread with
//! two leaves, under the flowers, across the edge the two cells share. It grows in [`STAGES`]
//! steps when the two touch.
//!
//! A cell draws only its own half of every stem ([`Side`]), with the blitter, between the painting
//! and the flower, so a cell still depends on nothing but its stack. The drawing is here, in two
//! greens of its own, the same in every season: only the autumn's flowers have a green.

use hirahira_core::{Board, Cell};
use hirahira_garden::Rgb;

use crate::copper::{BLOOM_COUNT, BLOOM_FIRST};
use crate::field::{CELL_PIXELS, CELL_WORDS, COLUMNS, GAME_CELLS, ROWS, SIDE};

/// The steps in which a stem grows.
pub const STAGES: usize = 3;
/// The sides of a cell.
pub const SIDES: usize = 4;
/// The greens of the stems, dark and light, and the first of their colours on the screen: the last
/// two of those the paintings leave free, which the bloom does not use ([`crate::bloom`]).
pub const GREENS: [Rgb; 2] = [[46, 98, 40], [132, 188, 88]];
#[allow(clippy::cast_possible_truncation, reason = "a colour of the screen")]
pub const COLOUR: u8 = (BLOOM_FIRST + BLOOM_COUNT - GREENS.len()) as u8;
/// The ticks before a stem shows, and those of each of its steps: with the last it is grown in about
/// the desktop's 21. The draw in which the flowers land is the longest: the stem comes after it.
const STEP_TICKS: u8 = 6;
/// The age from which a stem is grown.
const GROWN: u8 = STEP_TICKS * 3 + 1;

/// The pixels of a stem along it, half of them in each cell, and across it.
const LONG: usize = 24;
const ACROSS: usize = 28;
/// The pixels of a half along the stem.
const HALF: usize = LONG / 2;

/// The side of the cell where a half stem is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Towards the next column.
    Right,
    /// Towards the row above.
    Up,
    /// Towards the previous column.
    Left,
    /// Towards the row below.
    Down,
}

impl Side {
    /// The sides, in the order of [`Stubs`].
    pub const ALL: [Self; SIDES] = [Self::Right, Self::Up, Self::Left, Self::Down];

    /// Where the image of the half is in the cell: the first word and the first line.
    #[must_use]
    pub const fn corner(self) -> (usize, usize) {
        match self {
            Self::Right => (CELL_WORDS - 1, (SIDE - ACROSS) / 2),
            Self::Left => (0, (SIDE - ACROSS) / 2),
            Self::Up => (0, 0),
            Self::Down => (0, SIDE - HALF),
        }
    }

    /// The words and the lines of the image of the half.
    #[must_use]
    pub const fn size(self) -> (usize, usize) {
        match self {
            Self::Right | Self::Left => (1, ACROSS),
            Self::Up | Self::Down => (CELL_WORDS, HALF),
        }
    }

    /// The tone of pixel (`x`, `y`) of the cell in stage `stage`, from 0: 1 dark, 2 light, 0 if the
    /// stem is not there.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "two bits")]
    pub const fn tone(self, stage: usize, x: usize, y: usize) -> u8 {
        // The pixel along the stem and across it; the vertical stem is the horizontal one turned.
        let (along, across) = match self {
            Self::Right => (x.wrapping_sub(CELL_PIXELS - HALF), y.wrapping_sub((SIDE - ACROSS) / 2)),
            Self::Left => (x + HALF, y.wrapping_sub((SIDE - ACROSS) / 2)),
            Self::Up => (y + HALF, (usize::midpoint(CELL_PIXELS, ACROSS) - 1).wrapping_sub(x)),
            Self::Down => {
                (y.wrapping_sub(SIDE - HALF), (usize::midpoint(CELL_PIXELS, ACROSS) - 1).wrapping_sub(x))
            }
        };
        if along >= LONG || across >= ACROSS {
            return 0;
        }
        let [low, high] = PACKED[stage % STAGES][across];
        let bit = LONG - 1 - along;
        (low >> bit & 1 | (high >> bit & 1) << 1) as u8
    }
}

/// The stage of the half stem on each side of a cell, a byte each in the order of [`Side::ALL`] from
/// the lowest: 0 if there is none, otherwise from 1 to [`STAGES`]. In one long, so that two cells
/// are compared at once.
pub type Stubs = u32;

/// The most stems that grow at once: one more is born grown.
const YOUNG: usize = 24;

/// The stems of the field.
///
/// Only the columns of the field that changed are looked at, and only the stems that grow: on the
/// stock A1200 looking at every cell in every draw, for the fourteen ticks of a growth, took more
/// than the time a draw has to spare.
#[derive(Clone, Copy, Debug)]
pub struct Stems {
    /// The half stems of each core cell.
    stubs: [Stubs; GAME_CELLS],
    /// The field of the last call, and how many flowers are at rest in each of its columns.
    cells: [Cell; ROWS * COLUMNS],
    heights: [u8; COLUMNS],
    /// The stems that grow, the first `count`: the core cell, whether it goes upwards, the age in
    /// ticks.
    young: [(u8, bool, u8); YOUNG],
    count: usize,
    /// The tick of the last call.
    tick: u32,
    /// The core cells with a half stem that changed: whoever redraws them clears the mark.
    pub touched: [bool; GAME_CELLS],
}

const fn stage(age: u8) -> u8 {
    (age.saturating_sub(1)) / STEP_TICKS
}

impl Stems {
    /// No stem.
    pub const NEW: Self = Self {
        stubs: [0; GAME_CELLS],
        cells: [Cell::Empty; ROWS * COLUMNS],
        heights: [0; COLUMNS],
        young: [(0, false, 0); YOUNG],
        count: 0,
        tick: 0,
        touched: [false; GAME_CELLS],
    };

    /// Brings the stems to tick `tick`, growing in the time passed if `grow`, and, if there is one, to the changed field `board`: a stem
    /// between two equal flowers that no longer fall. True if a half stem changed, in the cells of
    /// [`Stems::touched`].
    pub fn advance(&mut self, board: Option<&Board>, (tick, grow): (u32, bool)) -> bool {
        let passed = u8::try_from(tick.wrapping_sub(self.tick)).unwrap_or(GROWN).min(GROWN);
        self.tick = tick;
        let passed = if grow { passed } else { 0 };
        let mut any = false;
        let mut index = 0;
        while passed > 0 && index < self.count {
            let (at, upward, age) = self.young[index];
            let new = (age + passed).min(GROWN);
            if stage(new) != stage(age) {
                self.set(usize::from(at), upward, stage(new));
                any = true;
            }
            if new == GROWN {
                self.count -= 1;
                self.young[index] = self.young[self.count];
            } else {
                self.young[index].2 = new;
                index += 1;
            }
        }
        board.is_some_and(|board| self.follow(board)) || any
    }

    /// The stems of the columns of `board` that changed. True if a half stem changed.
    #[inline(never)]
    fn follow(&mut self, board: &Board) -> bool {
        let mut look = [0; COLUMNS];
        for column in 0..COLUMNS {
            let mut changed = false;
            let mut height = None;
            for row in 0..ROWS {
                let at = row * COLUMNS + column;
                let cell = board.cells()[at];
                changed |= cell != self.cells[at];
                self.cells[at] = cell;
                if height.is_none() && cell == Cell::Empty {
                    height = Some(row);
                }
            }
            if changed {
                // As far up as a flower was at rest or is now.
                let height = height.unwrap_or(ROWS);
                look[column] = height.max(usize::from(self.heights[column]));
                self.heights[column] = u8::try_from(height).unwrap_or(0);
            }
        }
        let mut any = false;
        for (column, &rows) in look.iter().enumerate() {
            for at in (0..rows).map(|row| row * COLUMNS + column) {
                any |= self.join(at, true);
                any |= column + 1 < COLUMNS && self.join(at, false);
                any |= column > 0 && self.join(at - 1, false);
            }
        }
        any
    }

    /// Looks at the stem of core cell `at` upwards, or to the right. True if a half stem changed.
    fn join(&mut self, at: usize, upward: bool) -> bool {
        let still = |at: usize| {
            at < ROWS * COLUMNS
                && at / COLUMNS < usize::from(self.heights[at % COLUMNS])
                && self.cells[at] != Cell::Frost
        };
        let next = at + if upward { COLUMNS } else { 1 };
        let here = still(at) && still(next) && self.cells[at] == self.cells[next];
        let shown = self.stubs[at] >> (8 * u32::from(upward)) & 0xFF != 0;
        let same = |stem: &(u8, bool, u8)| usize::from(stem.0) == at && stem.1 == upward;
        let young = self.young[..self.count].iter().position(same);
        if here == (shown || young.is_some()) {
            return false;
        }
        if !here {
            if let Some(index) = young {
                self.count -= 1;
                self.young[index] = self.young[self.count];
            }
            if shown {
                self.set(at, upward, 0);
            }
            return shown;
        }
        if let Some(young) = self.young.get_mut(self.count) {
            *young = (u8::try_from(at).unwrap_or(0), upward, 1);
            self.count += 1;
            return false;
        }
        self.set(at, upward, stage(GROWN));
        true
    }

    /// The two halves of the stem of core cell `at`, upwards or to the right, in stage `stage`.
    fn set(&mut self, at: usize, upward: bool, stage: u8) {
        let next = at + if upward { COLUMNS } else { 1 };
        // Right and up are the first two sides, left and down the others.
        let shift = 8 * u32::from(upward);
        for (at, shift) in [(at, shift), (next, shift + 16)] {
            self.stubs[at] = self.stubs[at] & !(0xFF << shift) | u32::from(stage) << shift;
            self.touched[at] = true;
        }
    }

    /// The half stems of core cell `at`.
    #[must_use]
    pub const fn stubs(&self, at: usize) -> Stubs {
        self.stubs[at]
    }
}

/// The lines of the stem in two bit planes, the first pixel in the highest of [`LONG`] bits.
const PACKED: [[[u32; 2]; ACROSS]; STAGES] = {
    let mut packed = [[[0; 2]; ACROSS]; STAGES];
    let mut at = 0;
    while at < STAGES * ACROSS * LONG {
        let (stage, line, pixel) = (at / ACROSS / LONG, at / LONG % ACROSS, at % LONG);
        let tone: u32 = match ART[stage][line][pixel] {
            b'd' => 1,
            b'l' => 2,
            _ => 0,
        };
        packed[stage][line][0] = packed[stage][line][0] << 1 | tone & 1;
        packed[stage][line][1] = packed[stage][line][1] << 1 | tone >> 1;
        at += 1;
    }
    packed
};

/// The horizontal stem in its stages, half in each cell: `d` dark, `l` light.
#[rustfmt::skip]
const ART: [[[u8; LONG]; ACROSS]; STAGES] = [
    [
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"...........dd...........",
        *b"..........dld..ddd......",
        *b"..........lddllllllld...",
        *b"....llddddldllldddlll...",
        *b"...dlllllllldddddddd....",
        *b"...ddddddddddl..........",
        *b"........d..dld..........",
        *b"...........dd...........",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
    ],
    [
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b".............dd.........",
        *b"............dld.........",
        *b"...........dlld.........",
        *b"..........dlldd.........",
        *b"..........dlldd.........",
        *b"..........llddddddd.....",
        *b"..........llddllllllldd.",
        *b"..llddddddldlllddddllll.",
        *b".dlllllllllddldddddddd..",
        *b".dddddddddddll..........",
        *b".....d.d.dddll..........",
        *b".........ddlld..........",
        *b".........ddlld..........",
        *b".........dlld...........",
        *b".........dld............",
        *b".........dd.............",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
        *b"........................",
    ],
    [
        *b"........................",
        *b"........................",
        *b"........................",
        *b"...............ld.......",
        *b".............dlld.......",
        *b"............dlldd.......",
        *b"...........dllldd.......",
        *b"..........ddllddd.......",
        *b"..........dlllddd.......",
        *b".........ddlldddd.......",
        *b".........dlllddd........",
        *b"..........lldddddddd....",
        *b"..........lldddlllllllld",
        *b"lllddddddllddllddddddlll",
        *b"dllllllllllddldddddddddd",
        *b"ddddddddddddll..........",
        *b"....dd.dddddll..........",
        *b"........dddllld.........",
        *b".......ddddlldd.........",
        *b".......dddllld..........",
        *b".......dddlldd..........",
        *b".......ddllld...........",
        *b".......ddlld............",
        *b".......dlld.............",
        *b".......dl...............",
        *b"........................",
        *b"........................",
        *b"........................",
    ],
];

#[cfg(test)]
mod tests {
    use super::*;
    use hirahira_core::{Buttons, Column, Game, Phase, Position, Row, Rules};

    fn cell(board: &Board, column: usize, row: usize) -> Cell {
        let part = |value: usize| u8::try_from(value).unwrap();
        board.cell(Position::new(Column::new(part(column)).unwrap(), Row::new(part(row)).unwrap()))
    }

    #[test]
    fn stems_join_equal_flowers_at_rest_and_grow_in_the_ticks_of_the_desktop() {
        let mut game = Game::new(Rules::default(), 7).unwrap();
        let moves = [Buttons::LEFT, Buttons::RIGHT, Buttons::ROTATE_CLOCKWISE, Buttons::SOFT_DROP];
        let (mut random, mut stems, mut last) = (54_321_u32, Stems::NEW, Board::empty());
        let mut since = [[0_u32; 2]; GAME_CELLS];
        let mut grown = 0;
        for tick in 1..20_000 {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            game.step(moves[(random >> 16) as usize % moves.len()]);
            if matches!(game.phase(), Phase::Sweeping) {
                continue;
            }
            let board = game.board().clone();
            let before: Vec<Stubs> = (0..GAME_CELLS).map(|at| stems.stubs(at)).collect();
            stems.touched = [false; GAME_CELLS];
            let any = stems.advance((board != last).then_some(&board), (tick, true));
            last = board.clone();
            let still = |column: usize, row: usize| {
                column < COLUMNS
                    && row < ROWS
                    && (0..=row).all(|row| cell(&board, column, row) != Cell::Empty)
                    && cell(&board, column, row) != Cell::Frost
            };
            for (row, column) in (0..ROWS).flat_map(|row| (0..COLUMNS).map(move |column| (row, column))) {
                let at = row * COLUMNS + column;
                for (upward, (c, r)) in [(column + 1, row), (column, row + 1)].into_iter().enumerate() {
                    let joined =
                        still(column, row) && still(c, r) && cell(&board, column, row) == cell(&board, c, r);
                    let age = &mut since[at][upward];
                    *age = if !joined {
                        0
                    } else if *age == 0 {
                        tick
                    } else {
                        *age
                    };
                    let want = if joined { ((tick - *age) / 6).min(3) } else { 0 };
                    let have = stems.stubs(at).to_le_bytes()[upward];
                    grown += usize::from(have == 3);
                    assert!(u32::from(have) == want, "{at} {upward} at {tick}: {have}, not {want}");
                    if joined {
                        let other = r * COLUMNS + c;
                        assert_eq!(stems.stubs(other).to_le_bytes()[upward + 2], have, "the other half");
                    }
                }
            }
            for (at, before) in before.iter().enumerate() {
                // A stem that grows and goes in the same call leaves a mark for nothing.
                assert!(stems.touched[at] || *before == stems.stubs(at), "cell {at} at {tick}");
            }
            assert_eq!(any, stems.touched.contains(&true));
        }
        assert!(grown > 1000, "{grown}");
    }

    #[test]
    fn the_two_halves_of_a_stem_meet_on_the_edge() {
        for stage in 0..STAGES {
            let line = |side: Side, along: usize| {
                (0..CELL_PIXELS)
                    .filter(|&across| match side {
                        Side::Right | Side::Left => across < SIDE && side.tone(stage, along, across) > 0,
                        Side::Up | Side::Down => side.tone(stage, across, along) > 0,
                    })
                    .count()
            };
            assert!(line(Side::Right, CELL_PIXELS - 1) > 1 && line(Side::Left, 0) > 1);
            assert_eq!(line(Side::Right, CELL_PIXELS - 1), line(Side::Left, 0));
            assert_eq!(line(Side::Down, SIDE - 1), line(Side::Up, 0));
            // Nothing outside the image of the half.
            for side in Side::ALL {
                let ((word, top), (words, rows)) = (side.corner(), side.size());
                for (x, y) in (0..SIDE).flat_map(|y| (0..CELL_PIXELS).map(move |x| (x, y))) {
                    let inside = (word..word + words).contains(&(x / 16)) && (top..top + rows).contains(&y);
                    assert!(inside || side.tone(stage, x, y) == 0, "{side:?} ({x}, {y})");
                }
            }
        }
    }
}
