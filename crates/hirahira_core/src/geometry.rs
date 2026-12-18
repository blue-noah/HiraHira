//! Columns, rows and positions of the field.

/// Columns of the field.
pub const COLUMNS: u8 = 6;
/// Visible rows of the field: only here do blossoms form groups.
pub const VISIBLE_ROWS: u8 = 12;
/// Total rows: the visible ones plus a hidden one at the top, where the pieces come in.
pub const ROWS: u8 = VISIBLE_ROWS + 1;
/// Total cells of the field.
pub(crate) const CELLS: usize = COLUMNS as usize * ROWS as usize;

/// A column of the field, from 0 (left) to [`COLUMNS`] - 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Column(u8);

impl Column {
    /// The column with this index, if it exists.
    #[must_use]
    pub const fn new(index: u8) -> Option<Self> {
        if index < COLUMNS { Some(Self(index)) } else { None }
    }

    /// The index of the column, from 0 (left).
    #[must_use]
    pub const fn index(self) -> u8 {
        self.0
    }
}

/// A row of the field, from 0 (bottom) to [`ROWS`] - 1 (the hidden row).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Row(u8);

impl Row {
    /// The highest visible row, where the pairs come in.
    pub const TOP_VISIBLE: Self = Self(VISIBLE_ROWS - 1);
    /// The hidden row at the top.
    pub const HIDDEN: Self = Self(VISIBLE_ROWS);

    /// The row with this index, if it exists.
    #[must_use]
    pub const fn new(index: u8) -> Option<Self> {
        if index < ROWS { Some(Self(index)) } else { None }
    }

    /// The index of the row, from 0 (bottom).
    #[must_use]
    pub const fn index(self) -> u8 {
        self.0
    }

    /// True if the row is visible, false for the hidden row at the top.
    #[must_use]
    pub const fn is_visible(self) -> bool {
        self.0 < VISIBLE_ROWS
    }
}

/// A cell of the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Position {
    /// The column of the cell.
    pub column: Column,
    /// The row of the cell.
    pub row: Row,
}

impl Position {
    /// The cell in this column and row.
    #[must_use]
    pub const fn new(column: Column, row: Row) -> Self {
        Self { column, row }
    }

    /// The cell moved `columns` to the right and `rows` up, if it stays inside the field.
    #[must_use]
    pub fn offset(self, columns: i8, rows: i8) -> Option<Self> {
        let column = Column::new(shift(self.column.index(), columns)?)?;
        let row = Row::new(shift(self.row.index(), rows)?)?;
        Some(Self::new(column, row))
    }

    /// The horizontally and vertically adjacent cells, inside the field.
    pub fn neighbours(self) -> impl Iterator<Item = Self> {
        [(0, 1), (1, 0), (0, -1), (-1, 0)]
            .into_iter()
            .filter_map(move |(columns, rows)| self.offset(columns, rows))
    }

    /// All the cells of the field, row by row from the bottom, from left to right.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..CELLS).map(Self::from_cell_index)
    }

    pub(crate) const fn cell_index(self) -> usize {
        self.row.index() as usize * COLUMNS as usize + self.column.index() as usize
    }

    #[allow(clippy::cast_possible_truncation, reason = "the index is less than CELLS, which fits in a u8")]
    const fn from_cell_index(index: usize) -> Self {
        let columns = COLUMNS as usize;
        Self::new(Column((index % columns) as u8), Row((index / columns) as u8))
    }
}

fn shift(index: u8, by: i8) -> Option<u8> {
    index.checked_add_signed(by)
}

#[cfg(test)]
pub(crate) fn at(column: u8, row: u8) -> Position {
    Position::new(Column::new(column).unwrap(), Row::new(row).unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_exists_only_inside_the_board() {
        assert_eq!(Column::new(0).map(Column::index), Some(0));
        assert_eq!(Column::new(COLUMNS - 1).map(Column::index), Some(COLUMNS - 1));
        assert_eq!(Column::new(COLUMNS), None);
    }

    #[test]
    fn a_row_exists_only_inside_the_board() {
        assert_eq!(Row::new(0).map(Row::index), Some(0));
        assert_eq!(Row::new(ROWS - 1).map(Row::index), Some(ROWS - 1));
        assert_eq!(Row::new(ROWS), None);
    }

    #[test]
    fn only_the_top_row_is_hidden() {
        assert!(Row::TOP_VISIBLE.is_visible());
        assert!(!Row::HIDDEN.is_visible());
        assert_eq!(Row::TOP_VISIBLE.index() + 1, Row::HIDDEN.index());
        assert_eq!(Row::HIDDEN.index(), ROWS - 1);
    }

    #[test]
    fn an_offset_moves_right_and_up() {
        assert_eq!(at(2, 3).offset(1, 2), Some(at(3, 5)));
        assert_eq!(at(2, 3).offset(-2, -3), Some(at(0, 0)));
    }

    #[test]
    fn an_offset_outside_the_board_is_none() {
        assert_eq!(at(0, 0).offset(-1, 0), None);
        assert_eq!(at(0, 0).offset(0, -1), None);
        assert_eq!(at(COLUMNS - 1, 0).offset(1, 0), None);
        assert_eq!(at(0, ROWS - 1).offset(0, 1), None);
    }

    #[test]
    fn a_corner_has_two_neighbours_and_a_middle_cell_four() {
        let corner: Vec<_> = at(0, 0).neighbours().collect();
        assert_eq!(corner, [at(0, 1), at(1, 0)]);
        let middle: Vec<_> = at(2, 2).neighbours().collect();
        assert_eq!(middle, [at(2, 3), at(3, 2), at(2, 1), at(1, 2)]);
    }

    #[test]
    fn all_cells_go_row_by_row_from_the_bottom_left() {
        let cells: Vec<_> = Position::all().collect();
        assert_eq!(cells.len(), CELLS);
        assert_eq!(cells[0], at(0, 0));
        assert_eq!(cells[1], at(1, 0));
        assert_eq!(cells[usize::from(COLUMNS)], at(0, 1));
        assert_eq!(cells[CELLS - 1], at(COLUMNS - 1, ROWS - 1));
    }

    #[test]
    fn the_cell_index_round_trips() {
        for (index, position) in Position::all().enumerate() {
            assert_eq!(position.cell_index(), index);
        }
    }
}
