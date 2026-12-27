//! The blossom slots and the content of a cell (ADR 0011).
//!
//! The core does not know which blossoms fall: it knows six unnamed slots, in the order in which they
//! come into play. Which blossom fills a slot, and what colour it is, is decided by the presentation
//! based on the season and the arena.

/// A slot: an unnamed variety of blossom. Four connected blossoms of the same slot form a
/// group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Variety {
    /// The first slot: always in play.
    First,
    /// The second slot: always in play.
    Second,
    /// The third slot.
    Third,
    /// The fourth slot.
    Fourth,
    /// The fifth slot.
    Fifth,
    /// The sixth slot.
    Sixth,
}

impl Variety {
    /// All the slots, in the order in which they come into play: with N varieties the first N are played.
    pub const ALL: [Self; 6] =
        [Self::First, Self::Second, Self::Third, Self::Fourth, Self::Fifth, Self::Sixth];

    /// How many slots exist.
    #[allow(clippy::cast_possible_truncation, reason = "there are six slots")]
    pub const COUNT: u8 = Self::ALL.len() as u8;

    /// The blossom at this position of [`Variety::ALL`], if it exists.
    #[must_use]
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// The position of the blossom in [`Variety::ALL`].
    #[must_use]
    pub const fn index(self) -> u8 {
        self as u8
    }
}

/// The content of a cell of the field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Cell {
    /// No blossom.
    #[default]
    Empty,
    /// A blossom.
    Blossom(Variety),
    /// A bud with frost: it forms no groups and thaws when a group next to it disappears.
    Frost,
    /// A rare blossom, left by a pollinated group: it forms no groups and is gathered when a group
    /// next to it disappears.
    Rare,
}

impl Cell {
    /// True if the cell is empty.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        matches!(self, Self::Empty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_index_round_trips() {
        for blossom in Variety::ALL {
            assert_eq!(Variety::from_index(blossom.index()), Some(blossom));
        }
        assert_eq!(Variety::from_index(Variety::COUNT), None);
    }

    #[test]
    fn there_are_six_varieties_in_order() {
        assert_eq!(Variety::COUNT, 6);
        assert_eq!(Variety::First.index(), 0);
        assert_eq!(Variety::Sixth.index(), 5);
    }

    #[test]
    fn only_an_empty_cell_is_empty() {
        assert!(Cell::default().is_empty());
        assert!(!Cell::Blossom(Variety::First).is_empty());
        assert!(!Cell::Frost.is_empty());
    }
}
