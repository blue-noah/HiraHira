//! Il campo: le celle, la gravità e la ricerca dei gruppi.

use crate::blossom::{Blossom, Cell};
use crate::geometry::{CELLS, Position};

/// Il campo di gioco, [`COLUMNS`](crate::COLUMNS) × [`ROWS`](crate::ROWS) celle.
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
    /// Un campo vuoto.
    #[must_use]
    pub const fn empty() -> Self {
        Self { cells: [Cell::Empty; CELLS] }
    }

    /// Il contenuto di una cella.
    #[must_use]
    pub const fn cell(&self, position: Position) -> Cell {
        self.cells[position.cell_index()]
    }

    /// Vero se la cella è vuota.
    #[must_use]
    pub const fn is_free(&self, position: Position) -> bool {
        self.cell(position).is_empty()
    }

    /// Vero se il campo non contiene niente.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(|cell| cell.is_empty())
    }

    /// Vero se la cella contiene qualcosa e quella sotto è vuota.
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

    /// Fa scendere di una riga tutto ciò che è sospeso. Vero se qualcosa si è mosso.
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

    /// I fiori da portare via: i gruppi di almeno `group_size` fiori uguali collegati nelle righe
    /// visibili, più i boccioli con la brina che li toccano.
    pub(crate) fn find_clears(&self, group_size: u8) -> Clears {
        let mut clears = Clears::default();
        let mut visited = CellMask::default();
        for start in Position::all() {
            if let Cell::Blossom(blossom) = self.cell(start)
                && start.row.is_visible()
                && !visited.contains(start)
            {
                let group = self.group_from(start, blossom, &mut visited);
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

    fn group_from(&self, start: Position, blossom: Blossom, visited: &mut CellMask) -> CellMask {
        let mut group = CellMask::default();
        let mut pending = Stack::default();
        visited.insert(start);
        pending.push(start);
        // Ogni cella entra nella pila al più una volta: il ciclo ha un limite certo.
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

/// Un insieme di celle del campo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellMask {
    cells: [bool; CELLS],
}

impl Default for CellMask {
    fn default() -> Self {
        Self { cells: [false; CELLS] }
    }
}

impl CellMask {
    /// Vero se la cella è nell'insieme.
    #[must_use]
    pub const fn contains(&self, position: Position) -> bool {
        self.cells[position.cell_index()]
    }

    /// Quante celle contiene l'insieme.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "le celle sono meno di 256")]
    pub fn len(&self) -> u8 {
        self.cells.iter().filter(|cell| **cell).count() as u8
    }

    /// Vero se l'insieme non contiene celle.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn insert(&mut self, position: Position) {
        self.cells[position.cell_index()] = true;
    }

    fn merge(&mut self, other: &Self) {
        for (cell, other) in self.cells.iter_mut().zip(other.cells) {
            *cell |= other;
        }
    }
}

/// Esito della ricerca dei gruppi: le celle da portare via e i dati per il punteggio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Clears {
    pub(crate) mask: CellMask,
    pub(crate) blossoms: u8,
    pub(crate) frost: u8,
    pub(crate) groups: GroupSizes,
    kinds: u8,
}

impl Clears {
    /// Quanti tipi di fiore diversi vengono portati via.
    #[allow(clippy::cast_possible_truncation, reason = "i tipi sono al massimo cinque")]
    pub(crate) const fn kinds(&self) -> u8 {
        self.kinds.count_ones() as u8
    }

    fn add_group(&mut self, blossom: Blossom, group: &CellMask) {
        self.mask.merge(group);
        self.blossoms += group.len();
        self.groups.push(group.len());
        self.kinds |= 1 << blossom.index();
    }
}

/// Le grandezze dei gruppi portati via in una raffica.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GroupSizes {
    sizes: [u8; MAX_GROUPS],
    len: usize,
}

/// Più gruppi che celle non possono esistere.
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

/// Una pila di celle a capacità fissa, per visitare un gruppo senza allocare.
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

    /// Un campo descritto riga per riga dall'alto, come si vede: `.` vuoto, `#` brina,
    /// `s` `c` `w` `f` `j` i fiori.
    pub(crate) fn board(rows: &[&str]) -> Board {
        let mut board = Board::empty();
        for (from_top, line) in rows.iter().enumerate() {
            let row = u8::try_from(rows.len() - 1 - from_top).unwrap();
            for (column, symbol) in line.chars().enumerate() {
                let cell = match symbol {
                    '.' => Cell::Empty,
                    '#' => Cell::Frost,
                    's' => Cell::Blossom(Blossom::Sakura),
                    'c' => Cell::Blossom(Blossom::Camellia),
                    'w' => Cell::Blossom(Blossom::Wisteria),
                    'f' => Cell::Blossom(Blossom::Forsythia),
                    'j' => Cell::Blossom(Blossom::Jade),
                    other => panic!("simbolo sconosciuto {other}"),
                };
                board.set(at(u8::try_from(column).unwrap(), row), cell);
            }
        }
        board
    }

    #[test]
    fn the_board_helper_reads_every_symbol() {
        let all = board(&["scwfj#"]);
        let cells: Vec<_> = (0..COLUMNS).map(|column| all.cell(at(column, 0))).collect();
        let blossoms = Blossom::ALL.map(Cell::Blossom);
        assert_eq!(cells[..5], blossoms);
        assert_eq!(cells[5], Cell::Frost);
    }

    #[test]
    #[should_panic(expected = "simbolo sconosciuto")]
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
        let board = board(&["s.", ".c", "jc"]);
        assert!(board.is_floating(at(0, 2)));
        assert!(!board.is_floating(at(1, 1)));
        assert!(!board.is_floating(at(0, 0)));
        assert!(!board.is_floating(at(1, 2)));
    }

    #[test]
    fn dropping_moves_every_floating_cell_down_one_row() {
        let mut floating = board(&["s.", "c.", "..", "..", "j#"]);
        assert!(floating.drop_one_row());
        assert_eq!(floating, board(&["s.", "c.", "..", "j#"]));
    }

    #[test]
    fn dropping_a_settled_board_moves_nothing() {
        let mut settled = board(&["s.", "c#"]);
        assert!(!settled.drop_one_row());
        assert_eq!(settled, board(&["s.", "c#"]));
    }

    #[test]
    fn four_connected_blossoms_of_a_kind_are_cleared() {
        assert_eq!(cleared(&["s..", "ss.", "sc."]), [at(0, 0), at(0, 1), at(1, 1), at(0, 2)]);
    }

    #[test]
    fn three_blossoms_or_diagonal_ones_are_not_cleared() {
        assert!(cleared(&["sss", "c.."]).is_empty());
        assert!(cleared(&["s.s", ".s.", "s.."]).is_empty());
    }

    #[test]
    fn blossoms_of_different_kinds_do_not_join() {
        assert!(cleared(&["sscc", "ccss"]).is_empty());
    }

    #[test]
    fn the_hidden_row_does_not_join_a_group() {
        let mut rows = vec!["......"; usize::from(ROWS)];
        rows[..4].fill("s.....");
        assert!(cleared(&rows).is_empty());
    }

    #[test]
    fn a_group_in_the_top_visible_row_is_cleared() {
        let mut rows = vec!["......"; usize::from(ROWS)];
        rows[1] = "ssss..";
        assert_eq!(cleared(&rows).len(), 4);
    }

    #[test]
    fn frost_touching_a_cleared_group_melts() {
        let clears = board(&["#.#", "ss.", "ss#"]).find_clears(4);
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
        let clears = board(&["ccccc", "sssss", "cssss"]).find_clears(4);
        assert_eq!(clears.blossoms, 14);
        assert_eq!(clears.groups.iter().collect::<Vec<_>>(), [9, 5]);
        assert_eq!(clears.kinds(), 2);
    }

    #[test]
    fn a_smaller_group_size_clears_pairs() {
        let clears = board(&["ss", "cj"]).find_clears(2);
        assert_eq!(clears.blossoms, 2);
    }

    #[test]
    fn removing_empties_exactly_the_masked_cells() {
        let mut full = board(&["sc", "jw"]);
        let mut mask = CellMask::default();
        mask.insert(at(0, 0));
        mask.insert(at(1, 1));
        full.remove(&mask);
        assert_eq!(full, board(&["s.", ".w"]));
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
