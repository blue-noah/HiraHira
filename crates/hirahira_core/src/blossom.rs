//! I fiori e il contenuto di una cella.

/// Un tipo di fiore. Quattro fiori uguali collegati formano un gruppo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Blossom {
    /// Sakura, rosa tenue.
    Sakura,
    /// Camelia, cremisi.
    Camellia,
    /// Glicine, lavanda.
    Wisteria,
    /// Forsizia, giallo oro.
    Forsythia,
    /// Giada, verde menta.
    Jade,
}

impl Blossom {
    /// Tutti i fiori, nell'ordine in cui entrano in gioco.
    pub const ALL: [Self; 5] = [Self::Sakura, Self::Camellia, Self::Wisteria, Self::Forsythia, Self::Jade];

    /// Quanti tipi di fiore esistono.
    #[allow(clippy::cast_possible_truncation, reason = "i fiori sono cinque")]
    pub const COUNT: u8 = Self::ALL.len() as u8;

    /// Il fiore in questa posizione di [`Blossom::ALL`], se esiste.
    #[must_use]
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// La posizione del fiore in [`Blossom::ALL`].
    #[must_use]
    pub const fn index(self) -> u8 {
        self as u8
    }
}

/// Il contenuto di una cella del campo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Cell {
    /// Nessun fiore.
    #[default]
    Empty,
    /// Un fiore.
    Blossom(Blossom),
    /// Un bocciolo con la brina: non forma gruppi e si scioglie quando accanto sparisce un gruppo.
    Frost,
}

impl Cell {
    /// Vero se la cella è vuota.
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
        for blossom in Blossom::ALL {
            assert_eq!(Blossom::from_index(blossom.index()), Some(blossom));
        }
        assert_eq!(Blossom::from_index(Blossom::COUNT), None);
    }

    #[test]
    fn there_are_five_blossoms_in_order() {
        assert_eq!(Blossom::COUNT, 5);
        assert_eq!(Blossom::Sakura.index(), 0);
        assert_eq!(Blossom::Jade.index(), 4);
    }

    #[test]
    fn only_an_empty_cell_is_empty() {
        assert!(Cell::default().is_empty());
        assert!(!Cell::Blossom(Blossom::Sakura).is_empty());
        assert!(!Cell::Frost.is_empty());
    }
}
