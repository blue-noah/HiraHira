//! The field: the cells, gravity and the search for groups.

use crate::geometry::{CELLS, Position};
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
        for position in Position::all() {
            if self.is_floating(position)
                && let Some(below) = position.offset(0, -1)
            {
                self.set(below, self.cell(position));
                self.set(position, Cell::Empty);
                moved = true;
            }
        }
        moved
    }

    /// The blossoms to carry away: the groups of at least `group_size` connected identical blossoms in
    /// the visible rows, plus the buds with frost that touch them.
    pub(crate) fn find_clears(&self, group_size: u8) -> Clears {
        let mut clears = Clears::default();
        let mut visited = CellMask::default();
        // One stack for all the groups: each visit leaves it empty.
        let mut pending = Stack::default();
        for start in Position::all() {
            if let Cell::Blossom(blossom) = self.cell(start)
                && start.row.is_visible()
                && !visited.contains(start)
            {
                let group = self.group_from(start, blossom, &mut visited, &mut pending);
                if group.len() >= group_size {
                    clears.add_group(blossom, &group);
                }
            }
        }
        self.melt_frost(&mut clears);
        clears
    }

    pub(crate) fn remove(&mut self, mask: &CellMask) {
        for position in Position::all().filter(|position| mask.contains(*position)) {
            self.set(position, Cell::Empty);
        }
    }

    fn group_from(
        &self,
        start: Position,
        blossom: Variety,
        visited: &mut CellMask,
        pending: &mut Stack,
    ) -> CellMask {
        let mut group = CellMask::default();
        visited.insert(start);
        pending.push(start);
        // Each cell enters the stack at most once: the loop has a definite bound.
        for _ in 0..CELLS {
            let Some(position) = pending.pop() else { break };
            group.insert(position);
            for neighbour in position.neighbours() {
                if neighbour.row.is_visible()
                    && !visited.contains(neighbour)
                    && self.cell(neighbour) == Cell::Blossom(blossom)
                {
                    visited.insert(neighbour);
                    pending.push(neighbour);
                }
            }
        }
        group
    }

    fn melt_frost(&self, clears: &mut Clears) {
        let mut frost = CellMask::default();
        for position in Position::all() {
            if self.cell(position) == Cell::Frost
                && position.neighbours().any(|neighbour| clears.mask.contains(neighbour))
            {
                frost.insert(position);
            }
        }
        clears.frost = frost.len();
        clears.mask.merge(&frost);
    }
}

/// A set of cells of the field, a bit per cell. Twelve bytes instead of one per cell: the mask
/// travels in the phase, which on the Amiga is copied at every look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellMask {
    words: [u32; MASK_WORDS],
}

/// The words of a mask, 32 cells each.
const MASK_WORDS: usize = CELLS.div_ceil(32);

impl Default for CellMask {
    fn default() -> Self {
        Self { words: [0; MASK_WORDS] }
    }
}

impl CellMask {
    /// True if the cell is in the set.
    #[must_use]
    pub const fn contains(&self, position: Position) -> bool {
        let index = position.cell_index();
        self.words[index / 32] & 1 << (index % 32) != 0
    }

    /// How many cells the set contains.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "there are fewer than 256 cells")]
    pub fn len(&self) -> u8 {
        self.words.iter().map(|word| word.count_ones()).sum::<u32>() as u8
    }

    /// True if the set contains no cells.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn insert(&mut self, position: Position) {
        let index = position.cell_index();
        self.words[index / 32] |= 1 << (index % 32);
    }

    fn merge(&mut self, other: &Self) {
        for (word, other) in self.words.iter_mut().zip(other.words) {
            *word |= other;
        }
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

    fn add_group(&mut self, blossom: Variety, group: &CellMask) {
        self.mask.merge(group);
        self.blossoms += group.len();
        self.groups.push(group.len());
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

/// A fixed-capacity stack of cells, to visit a group without allocating.
struct Stack {
    positions: [Option<Position>; CELLS],
    len: usize,
}

impl Default for Stack {
    fn default() -> Self {
        Self { positions: [None; CELLS], len: 0 }
    }
}

impl Stack {
    fn push(&mut self, position: Position) {
        if let Some(slot) = self.positions.get_mut(self.len) {
            *slot = Some(position);
            self.len += 1;
        }
    }

    fn pop(&mut self) -> Option<Position> {
        self.len = self.len.checked_sub(1)?;
        self.positions[self.len].take()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::geometry::{COLUMNS, ROWS, at};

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

    fn cleared(rows: &[&str]) -> Vec<Position> {
        let clears = board(rows).find_clears(4);
        Position::all().filter(|position| clears.mask.contains(*position)).collect()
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
        let mut mask = CellMask::default();
        mask.insert(at(0, 0));
        mask.insert(at(1, 1));
        full.remove(&mask);
        assert_eq!(full, board(&["a.", ".c"]));
    }

    #[test]
    fn a_mask_counts_its_cells() {
        let mut mask = CellMask::default();
        assert!(mask.is_empty());
        mask.insert(at(3, 4));
        mask.insert(at(3, 4));
        assert_eq!(mask.len(), 1);
        assert!(!mask.is_empty());
        assert!(mask.contains(at(3, 4)));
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

    #[test]
    fn the_stack_is_last_in_first_out_and_bounded() {
        let mut stack = Stack::default();
        assert_eq!(stack.pop(), None);
        for position in Position::all() {
            stack.push(position);
        }
        stack.push(at(0, 0));
        assert_eq!(stack.pop(), Some(at(COLUMNS - 1, ROWS - 1)));
        assert_eq!(stack.pop(), Some(at(COLUMNS - 2, ROWS - 1)));
    }
}
