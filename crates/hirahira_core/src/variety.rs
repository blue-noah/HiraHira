//! I posti dei fiori e il contenuto di una cella (ADR 0011).
//!
//! Il core non sa quali fiori cadono: conosce sei posti senza nome, nell'ordine in cui entrano in
//! gioco. Quale fiore occupa un posto, e di che colore è, lo decide la presentazione in base alla
//! stagione e all'arena.

/// Un posto: un tipo di fiore senza nome. Quattro fiori dello stesso posto collegati formano un
/// gruppo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Variety {
    /// Il primo posto: in gioco sempre.
    First,
    /// Il secondo posto: in gioco sempre.
    Second,
    /// Il terzo posto.
    Third,
    /// Il quarto posto.
    Fourth,
    /// Il quinto posto.
    Fifth,
    /// Il sesto posto.
    Sixth,
}

impl Variety {
    /// Tutti i posti, nell'ordine in cui entrano in gioco: con N tipi si gioca con i primi N.
    pub const ALL: [Self; 6] =
        [Self::First, Self::Second, Self::Third, Self::Fourth, Self::Fifth, Self::Sixth];

    /// Quanti posti esistono.
    #[allow(clippy::cast_possible_truncation, reason = "i posti sono sei")]
    pub const COUNT: u8 = Self::ALL.len() as u8;

    /// Il fiore in questa posizione di [`Variety::ALL`], se esiste.
    #[must_use]
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// La posizione del fiore in [`Variety::ALL`].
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
    Blossom(Variety),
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
