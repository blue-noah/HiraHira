//! The falling pair of blossoms: shifts and rotations.

use crate::board::Board;
use crate::geometry::{Column, Position, ROWS, Row};
use crate::variety::{Cell, Variety};

/// Where the rotating blossom sits relative to the fixed one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Orientation {
    /// Above.
    Up,
    /// To the right.
    Right,
    /// Below.
    Down,
    /// To the left.
    Left,
}

impl Orientation {
    const fn clockwise(self) -> Self {
        match self {
            Self::Up => Self::Right,
            Self::Right => Self::Down,
            Self::Down => Self::Left,
            Self::Left => Self::Up,
        }
    }

    const fn counter_clockwise(self) -> Self {
        match self {
            Self::Up => Self::Left,
            Self::Left => Self::Down,
            Self::Down => Self::Right,
            Self::Right => Self::Up,
        }
    }

    /// Offset of the rotating blossom relative to the fixed one: columns to the right, rows up.
    const fn offset(self) -> (i8, i8) {
        match self {
            Self::Up => (0, 1),
            Self::Right => (1, 0),
            Self::Down => (0, -1),
            Self::Left => (-1, 0),
        }
    }

    /// If the rotation is blocked, the pair tries to move one cell in this direction.
    const fn kick(self) -> Option<(i8, i8)> {
        match self {
            Self::Up => None,
            Self::Right => Some((-1, 0)),
            Self::Down => Some((0, 1)),
            Self::Left => Some((1, 0)),
        }
    }
}

/// The direction of a rotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rotation {
    Clockwise,
    CounterClockwise,
}

/// The two blossoms of a pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PairKinds {
    /// The fixed blossom, around which the other rotates.
    pub pivot: Variety,
    /// The rotating blossom.
    pub satellite: Variety,
}

/// A blossom and the cell where it lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Landing {
    /// The cell.
    pub position: Position,
    /// The blossom.
    pub blossom: Variety,
}

impl Landing {
    /// Moves down as long as the cell below is free and not taken by `taken`.
    fn dropped(self, board: &Board, taken: Option<Position>) -> Self {
        let mut position = self.position;
        for _ in 0..ROWS {
            match position.offset(0, -1) {
                Some(below) if board.is_free(below) && Some(below) != taken => position = below,
                _ => break,
            }
        }
        Self { position, ..self }
    }
}

/// The pair of blossoms controlled by the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pair {
    kinds: PairKinds,
    pivot: Position,
    satellite: Position,
    orientation: Orientation,
}

/// The cell where the fixed blossom comes in: third column, highest visible row.
const SPAWN: Position = match Column::new(2) {
    Some(column) => Position::new(column, Row::TOP_VISIBLE),
    None => panic!("the field has at least three columns"),
};

impl Pair {
    /// The two blossoms of the pair.
    #[must_use]
    pub const fn kinds(&self) -> PairKinds {
        self.kinds
    }

    /// The cell of the fixed blossom.
    #[must_use]
    pub const fn pivot(&self) -> Position {
        self.pivot
    }

    /// The cell of the rotating blossom.
    #[must_use]
    pub const fn satellite(&self) -> Position {
        self.satellite
    }

    /// Where the rotating blossom sits relative to the fixed one.
    #[must_use]
    pub const fn orientation(&self) -> Orientation {
        self.orientation
    }

    /// The cell where the pair enters the field: if it is taken, the season ends.
    #[must_use]
    pub const fn spawn_position() -> Position {
        SPAWN
    }

    pub(crate) fn spawn(kinds: PairKinds) -> Option<Self> {
        Self::turned(kinds, Self::spawn_position(), Orientation::Up)
    }

    pub(crate) fn fits(self, board: &Board) -> bool {
        board.is_free(self.pivot) && board.is_free(self.satellite)
    }

    /// Whether it cannot go down a row. The game asks at every tick, and it costs much less than moving
    /// the pair to see: 0.3 ms less on the Z80.
    pub(crate) const fn rests(self, board: &Board) -> bool {
        board.supports(self.pivot) || board.supports(self.satellite)
    }

    pub(crate) fn shifted(self, columns: i8, rows: i8, board: &Board) -> Option<Self> {
        let moved = Self {
            pivot: self.pivot.offset(columns, rows)?,
            satellite: self.satellite.offset(columns, rows)?,
            ..self
        };
        moved.fits(board).then_some(moved)
    }

    pub(crate) fn rotated(self, rotation: Rotation, board: &Board) -> Option<Self> {
        let orientation = match rotation {
            Rotation::Clockwise => self.orientation.clockwise(),
            Rotation::CounterClockwise => self.orientation.counter_clockwise(),
        };
        let fitting = |pivot| Self::turned(self.kinds, pivot, orientation).filter(|pair| pair.fits(board));
        fitting(self.pivot).or_else(|| {
            let (columns, rows) = orientation.kick()?;
            fitting(self.pivot.offset(columns, rows)?)
        })
    }

    /// Where the two blossoms would land if the pair fell now: the lower one first.
    #[must_use]
    pub fn landing(self, board: &Board) -> [Landing; 2] {
        let pivot = Landing { position: self.pivot, blossom: self.kinds.pivot };
        let satellite = Landing { position: self.satellite, blossom: self.kinds.satellite };
        let [lower, upper] =
            if self.satellite.row < self.pivot.row { [satellite, pivot] } else { [pivot, satellite] };
        let lower = lower.dropped(board, None);
        let upper = upper.dropped(board, Some(lower.position));
        [lower, upper]
    }

    pub(crate) fn place(self, board: &mut Board) {
        board.set(self.pivot, Cell::Blossom(self.kinds.pivot));
        board.set(self.satellite, Cell::Blossom(self.kinds.satellite));
    }

    fn turned(kinds: PairKinds, pivot: Position, orientation: Orientation) -> Option<Self> {
        let (columns, rows) = orientation.offset();
        let satellite = pivot.offset(columns, rows)?;
        Some(Self { kinds, pivot, satellite, orientation })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::board;
    use crate::geometry::{COLUMNS, ROWS, VISIBLE_ROWS, at};

    const KINDS: PairKinds = PairKinds { pivot: Variety::First, satellite: Variety::Fifth };

    fn pair(column: u8, row: u8, orientation: Orientation) -> Pair {
        Pair::turned(KINDS, at(column, row), orientation).unwrap()
    }

    fn empty() -> Board {
        Board::empty()
    }

    #[test]
    fn a_pair_spawns_upright_in_the_third_column_of_the_top_visible_row() {
        let spawned = Pair::spawn(KINDS).unwrap();
        assert_eq!(spawned.pivot(), at(2, VISIBLE_ROWS - 1));
        assert_eq!(spawned.satellite(), at(2, VISIBLE_ROWS));
        assert_eq!(spawned.orientation(), Orientation::Up);
        assert_eq!(spawned.kinds(), KINDS);
        assert_eq!(Pair::spawn_position(), at(2, VISIBLE_ROWS - 1));
    }

    #[test]
    fn the_satellite_follows_the_orientation() {
        assert_eq!(pair(2, 2, Orientation::Up).satellite(), at(2, 3));
        assert_eq!(pair(2, 2, Orientation::Right).satellite(), at(3, 2));
        assert_eq!(pair(2, 2, Orientation::Down).satellite(), at(2, 1));
        assert_eq!(pair(2, 2, Orientation::Left).satellite(), at(1, 2));
    }

    #[test]
    fn a_pair_shifts_while_both_cells_stay_free() {
        let start = pair(2, 2, Orientation::Right);
        assert_eq!(start.shifted(-1, 0, &empty()), Some(pair(1, 2, Orientation::Right)));
        assert_eq!(start.shifted(0, -1, &empty()), Some(pair(2, 1, Orientation::Right)));
        assert_eq!(pair(4, 2, Orientation::Right).shifted(1, 0, &empty()), None);
        assert_eq!(pair(0, 0, Orientation::Up).shifted(0, -1, &empty()), None);
        let blocked = board(&["...a..", "......", "......"]);
        assert_eq!(start.shifted(0, 0, &blocked), None);
        assert_eq!(
            pair(2, 1, Orientation::Right).shifted(0, -1, &blocked),
            Some(pair(2, 0, Orientation::Right))
        );
    }

    #[test]
    fn a_pair_rests_where_it_cannot_go_down() {
        let field = board(&["...a..", "......", "......"]);
        for orientation in [Orientation::Up, Orientation::Right, Orientation::Down, Orientation::Left] {
            let pairs = Position::all().filter_map(|pivot| Pair::turned(KINDS, pivot, orientation));
            for pair in pairs.filter(|pair| pair.fits(&field)) {
                assert_eq!(pair.rests(&field), pair.shifted(0, -1, &field).is_none(), "{pair:?}");
            }
        }
    }

    #[test]
    fn a_free_pair_rotates_both_ways() {
        let start = pair(2, 2, Orientation::Up);
        assert_eq!(start.rotated(Rotation::Clockwise, &empty()), Some(pair(2, 2, Orientation::Right)));
        assert_eq!(start.rotated(Rotation::CounterClockwise, &empty()), Some(pair(2, 2, Orientation::Left)));
        let right = pair(2, 2, Orientation::Right);
        assert_eq!(right.rotated(Rotation::Clockwise, &empty()), Some(pair(2, 2, Orientation::Down)));
        assert_eq!(right.rotated(Rotation::CounterClockwise, &empty()), Some(pair(2, 2, Orientation::Up)));
        let down = pair(2, 2, Orientation::Down);
        assert_eq!(down.rotated(Rotation::Clockwise, &empty()), Some(pair(2, 2, Orientation::Left)));
        assert_eq!(down.rotated(Rotation::CounterClockwise, &empty()), Some(pair(2, 2, Orientation::Right)));
        let left = pair(2, 2, Orientation::Left);
        assert_eq!(left.rotated(Rotation::Clockwise, &empty()), Some(pair(2, 2, Orientation::Up)));
        assert_eq!(left.rotated(Rotation::CounterClockwise, &empty()), Some(pair(2, 2, Orientation::Down)));
    }

    #[test]
    fn a_wall_kicks_the_pair_away() {
        let at_right_wall = pair(COLUMNS - 1, 2, Orientation::Up);
        assert_eq!(
            at_right_wall.rotated(Rotation::Clockwise, &empty()),
            Some(pair(COLUMNS - 2, 2, Orientation::Right))
        );
        let at_left_wall = pair(0, 2, Orientation::Up);
        assert_eq!(
            at_left_wall.rotated(Rotation::CounterClockwise, &empty()),
            Some(pair(1, 2, Orientation::Left))
        );
    }

    #[test]
    fn the_floor_kicks_the_pair_up() {
        let on_floor = pair(2, 0, Orientation::Right);
        assert_eq!(on_floor.rotated(Rotation::Clockwise, &empty()), Some(pair(2, 1, Orientation::Down)));
    }

    #[test]
    fn a_rotation_blocked_on_both_sides_fails() {
        let well = board(&[".a.a..", ".a.a..", ".a.a.."]);
        let inside = pair(2, 1, Orientation::Up);
        assert_eq!(inside.rotated(Rotation::Clockwise, &well), None);
        assert_eq!(inside.rotated(Rotation::CounterClockwise, &well), None);
    }

    #[test]
    fn rotating_up_at_the_ceiling_fails() {
        let at_ceiling = pair(2, ROWS - 1, Orientation::Right);
        assert_eq!(at_ceiling.rotated(Rotation::CounterClockwise, &empty()), None);
    }

    #[test]
    fn a_kick_out_of_the_board_fails() {
        let mut squeezed = Board::empty();
        squeezed.set(at(1, ROWS - 2), Cell::Frost);
        let inside = pair(1, ROWS - 1, Orientation::Left);
        assert_eq!(inside.rotated(Rotation::CounterClockwise, &squeezed), None);
    }

    #[test]
    fn an_upright_pair_lands_stacked_on_the_column() {
        let floor = board(&["..a...", "..b..."]);
        let [lower, upper] = pair(2, 6, Orientation::Up).landing(&floor);
        assert_eq!(lower, Landing { position: at(2, 2), blossom: Variety::First });
        assert_eq!(upper, Landing { position: at(2, 3), blossom: Variety::Fifth });
        let [lower, upper] = pair(2, 6, Orientation::Down).landing(&floor);
        assert_eq!(lower, Landing { position: at(2, 2), blossom: Variety::Fifth });
        assert_eq!(upper, Landing { position: at(2, 3), blossom: Variety::First });
    }

    #[test]
    fn a_lying_pair_splits_on_uneven_ground() {
        let floor = board(&["...a..", "...b.."]);
        let [first, second] = pair(2, 6, Orientation::Right).landing(&floor);
        assert_eq!(first.position, at(2, 0));
        assert_eq!(second.position, at(3, 2));
    }

    #[test]
    fn a_resting_pair_lands_where_it_is() {
        let [lower, upper] = pair(1, 0, Orientation::Up).landing(&empty());
        assert_eq!(lower.position, at(1, 0));
        assert_eq!(upper.position, at(1, 1));
    }

    #[test]
    fn placing_writes_both_blossoms() {
        let mut target = Board::empty();
        pair(2, 2, Orientation::Right).place(&mut target);
        assert_eq!(target.cell(at(2, 2)), Cell::Blossom(Variety::First));
        assert_eq!(target.cell(at(3, 2)), Cell::Blossom(Variety::Fifth));
    }

    #[test]
    fn a_pair_fits_only_on_free_cells() {
        let occupied = board(&["a.", ".."]);
        assert!(!pair(0, 0, Orientation::Up).fits(&occupied));
        assert!(pair(1, 0, Orientation::Up).fits(&occupied));
    }
}
