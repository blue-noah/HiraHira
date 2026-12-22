//! The field: the cells, gravity and the search for groups.

use crate::geometry::{CELLS, COLUMNS, Position, ROWS, VISIBLE_ROWS};
use crate::variety::{Cell, Variety};

/// The play field, [`COLUMNS`](crate::COLUMNS) × [`ROWS`](crate::ROWS) cells.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Board {
    cells: [Cell; CELLS],
}

impl Default for Board {
    fn default() -> Self {
        Self::empty()
    }
}

impl Board {
    /// An empty field.
    #[must_use]
    pub const fn empty() -> Self {
        Self { cells: [Cell::Empty; CELLS] }
    }

    /// The content of a cell.
    #[must_use]
    pub const fn cell(&self, position: Position) -> Cell {
        self.cells[position.cell_index()]
    }

    /// All the cells, from the bottom row, each from the left: to look at the whole field at once,
    /// where a position per cell would cost too much (the Z80 of the MSX).
    #[must_use]
    pub const fn cells(&self) -> &[Cell; CELLS] {
        &self.cells
    }

    /// True if the cell is empty.
    #[must_use]
    pub const fn is_free(&self, position: Position) -> bool {
        self.cell(position).is_empty()
    }

    /// True if the field contains nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(|cell| cell.is_empty())
    }

    /// True if the cell contains something and the one below is empty.
    #[must_use]
    pub fn is_floating(&self, position: Position) -> bool {
        !self.is_free(position) && position.offset(0, -1).is_some_and(|below| self.is_free(below))
    }

    pub(crate) fn set(&mut self, position: Position, cell: Cell) {
        self.cells[position.cell_index()] = cell;
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::empty();
    }

    /// Drops everything that is floating by one row. True if something moved.
    pub(crate) fn drop_one_row(&mut self) -> bool {
        let mut moved = false;
        // From the bottom: a cell that drops leaves its place to the one above it.
        for above in usize::from(COLUMNS)..CELLS {
            let below = above - usize::from(COLUMNS);
            if self.cells[below].is_empty() && !self.cells[above].is_empty() {
                self.cells.swap(below, above);
                moved = true;
            }
        }
        moved
    }

    /// The whole of [`Search`] at once.
    #[cfg(test)]
    pub(crate) fn find_clears(&self, group_size: u8) -> Clears {
        Search::default().finish(self, group_size)
    }

    /// True if nothing is floating.
    fn is_at_rest(&self) -> bool {
        let above = &self.cells[usize::from(COLUMNS)..];
        !self.cells.iter().zip(above).any(|(below, above)| below.is_empty() && !above.is_empty())
    }

    pub(crate) fn remove(&mut self, mask: &CellMask) {
        for position in Position::all().filter(|position| mask.contains(*position)) {
            self.set(position, Cell::Empty);
        }
    }

    /// Adds to `clears` the buds with frost that touch its groups.
    fn melt_frost(&self, clears: &mut Clears) {
        let groups = clears.mask;
        for (position, cell) in Position::all().zip(&self.cells) {
            if *cell == Cell::Frost && position.neighbours().any(|neighbour| groups.contains(neighbour)) {
                clears.mask.insert(position);
                clears.frost += 1;
            }
        }
    }
}

/// The search for the blossoms to carry away, which can be spread over the ticks in which the field
/// is already at rest and waits: all at once it took the Z80 of the MSX up to a tenth of a second.
/// Whoever changes the field starts it again.
#[derive(Clone, Debug)]
pub(crate) struct Search {
    groups: Groups,
    stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The field has just changed.
    Start,
    /// Something is falling: there is nothing to look for yet.
    Falling,
    /// The field is at rest, and the groups of this many rows are known.
    Rows(u8),
}

/// The rows a call of [`Search::advance`] looks at: with the first call, which only looks whether the
/// field is at rest, four calls are enough, the ticks of a row of fall but the last.
const ROWS_AT_ONCE: u8 = VISIBLE_ROWS.div_ceil(3);

impl Default for Search {
    fn default() -> Self {
        Self { groups: Groups { parents: [0; VISIBLE_CELLS], sizes: [0; VISIBLE_CELLS] }, stage: Stage::Start }
    }
}

impl Search {
    /// The field has changed.
    pub(crate) const fn restart(&mut self) {
        self.stage = Stage::Start;
    }

    /// True if the field is known to be at rest.
    pub(crate) const fn at_rest(&self) -> bool {
        matches!(self.stage, Stage::Rows(_))
    }

    /// Does a part of the work, if the field is at rest.
    pub(crate) fn advance(&mut self, board: &Board) {
        self.stage = match self.stage {
            Stage::Start if board.is_at_rest() => Stage::Rows(0),
            Stage::Start | Stage::Falling => Stage::Falling,
            Stage::Rows(done) => {
                let end = (done + ROWS_AT_ONCE).min(VISIBLE_ROWS);
                self.groups.add_rows(board, done, end);
                Stage::Rows(end)
            }
        };
    }

    /// Does what is left. The blossoms to carry away: the groups of at least `group_size` connected
    /// identical blossoms in the visible rows, plus the buds with frost that touch them.
    pub(crate) fn finish(&mut self, board: &Board, group_size: u8) -> Clears {
        let done = if let Stage::Rows(done) = self.stage { done } else { 0 };
        self.groups.add_rows(board, done, VISIBLE_ROWS);
        self.stage = Stage::Rows(VISIBLE_ROWS);
        let mut clears = Clears::default();
        for (cell, &size) in board.cells.iter().zip(&self.groups.sizes) {
            if size >= group_size
                && let Cell::Blossom(blossom) = cell
            {
                clears.add_group(*blossom, size);
            }
        }
        if clears.blossoms > 0 {
            self.groups.spread_sizes();
            let rows = self.groups.sizes.chunks_exact(usize::from(COLUMNS));
            for (row, sizes) in clears.mask.rows.iter_mut().zip(rows) {
                for (column, &size) in sizes.iter().enumerate() {
                    if size >= group_size {
                        *row |= 1 << column;
                    }
                }
            }
            board.melt_frost(&mut clears);
        }
        clears
    }
}

/// The groups of the visible rows: each cell leads to the first cell of its group, its root, which
/// has the size of the group.
#[derive(Clone, Debug)]
struct Groups {
    /// For each cell another of its group that comes before it; for a root the cell itself.
    parents: [u8; VISIBLE_CELLS],
    /// For each root the blossoms of its group, for every other cell 0.
    sizes: [u8; VISIBLE_CELLS],
}

/// The cells of the visible rows, the first of the field.
const VISIBLE_CELLS: usize = COLUMNS as usize * VISIBLE_ROWS as usize;

impl Groups {
    /// Adds the rows from `from` up to `to`, after those below: one pass over the cells, each joined
    /// to the one on its left and to the one below. On the Z80 of the MSX visiting the groups one by
    /// one took more than half a second.
    fn add_rows(&mut self, board: &Board, from: u8, to: u8) {
        let mut index = usize::from(from) * usize::from(COLUMNS);
        for row in from..to {
            for column in 0..COLUMNS {
                #[allow(clippy::cast_possible_truncation, reason = "there are fewer than 256 cells")]
                let own = index as u8;
                self.parents[index] = own;
                self.sizes[index] = 0;
                let cell = board.cells[index];
                if let Cell::Blossom(_) = cell {
                    self.sizes[index] = 1;
                    if column > 0 && board.cells[index - 1] == cell {
                        self.join(index - 1, index);
                    }
                    if row > 0 && board.cells[index - usize::from(COLUMNS)] == cell {
                        self.join(index - usize::from(COLUMNS), index);
                    }
                }
                index += 1;
            }
        }
    }

    /// The root of the group of a cell.
    fn root(&self, index: usize) -> usize {
        let mut root = index;
        // Every step goes back: the loop has a definite bound.
        for _ in 0..VISIBLE_CELLS {
            let parent = usize::from(self.parents[root]);
            if parent == root {
                break;
            }
            root = parent;
        }
        root
    }

    /// Gives every cell the size of its group: a parent comes before its cells, and has it already.
    fn spread_sizes(&mut self) {
        for index in 0..VISIBLE_CELLS {
            self.sizes[index] = self.sizes[usize::from(self.parents[index])];
        }
    }

    /// Joins the groups of two cells, if they are not the same: the first of the two roots stays.
    fn join(&mut self, first: usize, second: usize) {
        let (first, second) = (self.root(first), self.root(second));
        let (root, joined) = (first.min(second), first.max(second));
        if root != joined {
            #[allow(clippy::cast_possible_truncation, reason = "there are fewer than 256 cells")]
            let parent = root as u8;
            self.parents[joined] = parent;
            self.sizes[root] += self.sizes[joined];
            self.sizes[joined] = 0;
        }
    }
}

/// A set of cells of the field, a byte per row and a bit per column. Thirteen bytes instead of one
/// per cell: the mask travels in the phase, which on the Amiga is copied at every look. A row in a
/// byte is also what the Z80 of the MSX handles best: a 32-bit word costs it a loop at every shift.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CellMask {
    rows: [u8; ROWS as usize],
}

impl CellMask {
    /// True if the cell is in the set.
    #[must_use]
    pub const fn contains(&self, position: Position) -> bool {
        self.rows[position.row.index() as usize] & 1 << position.column.index() != 0
    }

    /// The rows, from the bottom: in each a bit per column, the first in bit 0.
    #[must_use]
    pub const fn rows(&self) -> &[u8; ROWS as usize] {
        &self.rows
    }

    /// How many cells the set contains.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "a byte has eight bits")]
    pub fn len(&self) -> u8 {
        self.rows.iter().map(|row| row.count_ones() as u8).sum()
    }

    /// True if the set contains no cells.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.iter().all(|row| *row == 0)
    }

    fn insert(&mut self, position: Position) {
        self.rows[usize::from(position.row.index())] |= 1 << position.column.index();
    }
}

/// Outcome of the search for groups: the cells to carry away and the data for the score.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Clears {
    pub(crate) mask: CellMask,
    pub(crate) blossoms: u8,
    pub(crate) frost: u8,
    pub(crate) groups: GroupSizes,
    kinds: u8,
}

impl Clears {
    /// How many different blossom varieties are carried away.
    #[allow(clippy::cast_possible_truncation, reason = "there are at most five varieties")]
    pub(crate) const fn kinds(&self) -> u8 {
        self.kinds.count_ones() as u8
    }

    fn add_group(&mut self, blossom: Variety, size: u8) {
        self.blossoms += size;
        self.groups.push(size);
        self.kinds |= 1 << blossom.index();
    }
}

/// The sizes of the groups carried away in a gust.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GroupSizes {
    sizes: [u8; MAX_GROUPS],
    len: usize,
}

/// There cannot be more groups than cells.
const MAX_GROUPS: usize = CELLS;

impl Default for GroupSizes {
    fn default() -> Self {
        Self { sizes: [0; MAX_GROUPS], len: 0 }
    }
}

impl GroupSizes {
    pub(crate) fn iter(&self) -> impl Iterator<Item = u8> + '_ {
        self.sizes[..self.len].iter().copied()
    }

    fn push(&mut self, size: u8) {
        if let Some(slot) = self.sizes.get_mut(self.len) {
            *slot = size;
            self.len += 1;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::geometry::at;
    use crate::random::Random;

    /// A field described row by row from the top, as it looks: `.` empty, `#` frost, from `a` to
    /// `f` the six blossom slots.
    pub(crate) fn board(rows: &[&str]) -> Board {
        let mut board = Board::empty();
        for (from_top, line) in rows.iter().enumerate() {
            let row = u8::try_from(rows.len() - 1 - from_top).unwrap();
            for (column, symbol) in line.chars().enumerate() {
                let cell = match symbol {
                    '.' => Cell::Empty,
                    '#' => Cell::Frost,
                    'a'..='f' => {
                        let index = u8::try_from(u32::from(symbol) - u32::from('a')).unwrap();
                        Cell::Blossom(Variety::from_index(index).unwrap())
                    }
                    other => panic!("unknown symbol {other}"),
                };
                board.set(at(u8::try_from(column).unwrap(), row), cell);
            }
        }
        board
    }

    #[test]
    fn the_board_helper_reads_every_symbol() {
        let all = board(&["abcdef", "#....."]);
        let cells: Vec<_> = (0..COLUMNS).map(|column| all.cell(at(column, 1))).collect();
        assert_eq!(cells[..], Variety::ALL.map(Cell::Blossom));
        assert_eq!(all.cell(at(0, 0)), Cell::Frost);
    }

    #[test]
    #[should_panic(expected = "unknown symbol")]
    fn the_board_helper_refuses_unknown_symbols() {
        board(&["x"]);
    }

    fn mask(positions: &[Position]) -> CellMask {
        let mut mask = CellMask::default();
        for position in positions {
            mask.insert(*position);
        }
        mask
    }

    fn cleared(rows: &[&str]) -> Vec<Position> {
        let clears = board(rows).find_clears(4);
        Position::all().filter(|position| clears.mask.contains(*position)).collect()
    }

    #[test]
    fn the_search_in_parts_finds_what_it_finds_at_once() {
        let board = board(&["#.....", "aab#..", "abb#b.", "abbccc"]);
        let whole = board.find_clears(4);
        for parts in 0..8 {
            let mut search = Search::default();
            for _ in 0..parts {
                search.advance(&board);
            }
            assert_eq!(search.at_rest(), parts > 0);
            assert_eq!(search.finish(&board, 4), whole, "in {parts} parts");
        }
    }

    #[test]
    fn the_search_waits_for_what_is_falling() {
        let mut falling = board(&["aaaa", "....", "b..."]);
        let mut search = Search::default();
        for _ in 0..3 {
            search.advance(&falling);
            assert!(!search.at_rest());
        }
        assert!(falling.drop_one_row() && falling.drop_one_row());
        assert!(!falling.drop_one_row());
        search.restart();
        search.advance(&falling);
        assert!(search.at_rest());
    }

    #[test]
    fn a_new_board_is_empty() {
        let board = Board::default();
        assert!(board.is_empty());
        assert!(Position::all().all(|position| board.is_free(position)));
    }

    #[test]
    fn a_set_cell_is_no_longer_free() {
        let mut board = Board::empty();
        board.set(at(1, 2), Cell::Frost);
        assert_eq!(board.cell(at(1, 2)), Cell::Frost);
        assert!(!board.is_free(at(1, 2)));
        assert_eq!(board.cells()[2 * usize::from(COLUMNS) + 1], Cell::Frost);
        assert!(!board.is_empty());
        board.clear();
        assert!(board.is_empty());
    }

    #[test]
    fn a_cell_floats_only_with_an_empty_cell_below() {
        let board = board(&["a.", ".b", "eb"]);
        assert!(board.is_floating(at(0, 2)));
        assert!(!board.is_floating(at(1, 1)));
        assert!(!board.is_floating(at(0, 0)));
        assert!(!board.is_floating(at(1, 2)));
    }

    #[test]
    fn dropping_moves_every_floating_cell_down_one_row() {
        let mut floating = board(&["a.", "b.", "..", "..", "e#"]);
        assert!(floating.drop_one_row());
        assert_eq!(floating, board(&["a.", "b.", "..", "e#"]));
    }

    #[test]
    fn dropping_a_settled_board_moves_nothing() {
        let mut settled = board(&["a.", "b#"]);
        assert!(!settled.drop_one_row());
        assert_eq!(settled, board(&["a.", "b#"]));
    }

    #[test]
    fn four_connected_blossoms_of_a_kind_are_cleared() {
        assert_eq!(cleared(&["a..", "aa.", "ab."]), [at(0, 0), at(0, 1), at(1, 1), at(0, 2)]);
    }

    #[test]
    fn three_blossoms_or_diagonal_ones_are_not_cleared() {
        assert!(cleared(&["aaa", "b.."]).is_empty());
        assert!(cleared(&["a.a", ".a.", "a.."]).is_empty());
    }

    #[test]
    fn blossoms_of_different_kinds_do_not_join() {
        assert!(cleared(&["aabb", "bbaa"]).is_empty());
    }

    #[test]
    fn the_hidden_row_does_not_join_a_group() {
        let mut rows = vec!["......"; usize::from(ROWS)];
        rows[..4].fill("a.....");
        assert!(cleared(&rows).is_empty());
    }

    #[test]
    fn a_group_in_the_top_visible_row_is_cleared() {
        let mut rows = vec!["......"; usize::from(ROWS)];
        rows[1] = "aaaa..";
        assert_eq!(cleared(&rows).len(), 4);
    }

    #[test]
    fn frost_touching_a_cleared_group_melts() {
        let clears = board(&["#.#", "aa.", "aa#"]).find_clears(4);
        assert!(clears.mask.contains(at(0, 2)));
        assert!(clears.mask.contains(at(2, 0)));
        assert!(!clears.mask.contains(at(2, 2)));
        assert_eq!(clears.frost, 2);
        assert_eq!(clears.blossoms, 4);
    }

    #[test]
    fn frost_alone_never_clears() {
        let clears = board(&["##", "##"]).find_clears(4);
        assert!(clears.mask.is_empty());
        assert_eq!(clears.frost, 0);
    }

    #[test]
    fn the_report_counts_groups_and_kinds() {
        let clears = board(&["bbbbb", "aaaaa", "baaaa"]).find_clears(4);
        assert_eq!(clears.blossoms, 14);
        assert_eq!(clears.groups.iter().collect::<Vec<_>>(), [9, 5]);
        assert_eq!(clears.kinds(), 2);
    }

    #[test]
    fn a_smaller_group_size_clears_pairs() {
        let clears = board(&["aa", "be"]).find_clears(2);
        assert_eq!(clears.blossoms, 2);
    }

    #[test]
    fn removing_empties_exactly_the_masked_cells() {
        let mut full = board(&["ab", "ec"]);
        full.remove(&mask(&[at(0, 0), at(1, 1)]));
        assert_eq!(full, board(&["a.", ".c"]));
    }

    #[test]
    fn a_mask_counts_its_cells() {
        assert!(CellMask::default().is_empty());
        let mask = mask(&[at(3, 4), at(5, 12)]);
        assert_eq!(mask.len(), 2);
        assert!(!mask.is_empty());
        assert!(mask.contains(at(3, 4)) && mask.contains(at(5, 12)));
        assert!(!mask.contains(at(4, 3)));
    }

    #[test]
    fn group_sizes_ignore_a_push_beyond_capacity() {
        let mut sizes = GroupSizes::default();
        for _ in 0..=MAX_GROUPS {
            sizes.push(4);
        }
        assert_eq!(sizes.iter().count(), MAX_GROUPS);
    }

    /// The groups found cell by cell, without masks: slower, and written to be plainly right.
    fn groups_cell_by_cell(board: &Board) -> Vec<Vec<Position>> {
        let mut left: Vec<Position> = Position::all().filter(|cell| cell.row.is_visible()).collect();
        let mut groups = Vec::new();
        while let Some(start) = left.pop() {
            let mut group = vec![start];
            let mut next = 0;
            while let Some(cell) = group.get(next).copied() {
                next += 1;
                for neighbour in cell.neighbours().filter(|other| board.cell(*other) == board.cell(start)) {
                    if let Some(found) = left.iter().position(|other| *other == neighbour) {
                        group.push(left.remove(found));
                    }
                }
            }
            if matches!(board.cell(start), Cell::Blossom(_)) {
                groups.push(group);
            }
        }
        groups
    }

    #[test]
    fn random_boards_clear_the_groups_found_cell_by_cell() {
        let mut random = Random::new(2026);
        for round in 0..3_000_u32 {
            // From fields of one variety, with long winding groups, to fields of all six.
            let varieties = 1 + u8::try_from(round % 6).unwrap();
            let mut board = Board::empty();
            for position in Position::all() {
                let cell = match random.below(8) {
                    0 | 1 => Cell::Empty,
                    2 => Cell::Frost,
                    _ => Cell::Blossom(Variety::ALL[usize::from(random.below(varieties))]),
                };
                board.set(position, cell);
            }
            let mut groups = groups_cell_by_cell(&board);
            groups.retain(|group| group.len() >= 4);
            let cells: Vec<Position> = groups.iter().flatten().copied().collect();
            let melted: Vec<Position> = Position::all()
                .filter(|cell| board.cell(*cell) == Cell::Frost)
                .filter(|cell| cell.neighbours().any(|neighbour| cells.contains(&neighbour)))
                .collect();
            let clears = board.find_clears(4);
            assert_eq!(clears.mask, mask(&[cells.clone(), melted.clone()].concat()), "{board:?}");
            assert_eq!(
                (usize::from(clears.blossoms), usize::from(clears.frost)),
                (cells.len(), melted.len())
            );
            let mut sizes: Vec<usize> = clears.groups.iter().map(usize::from).collect();
            let mut expected: Vec<usize> = groups.iter().map(Vec::len).collect();
            sizes.sort_unstable();
            expected.sort_unstable();
            assert_eq!(sizes, expected);
        }
    }

    #[test]
    fn a_group_that_winds_up_and_down_is_found_whole() {
        let snake = ["aaa.aa", "a.a.a.", "a.a.a.", "a.a.a.", "a.aaa.", "a....."];
        assert_eq!(cleared(&snake).len(), 19);
    }
}
