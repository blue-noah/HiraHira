//! Le stagioni del giardino.

/// Una stagione: cambia lo sfondo e scandisce la progressione della partita.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Season {
    /// Primavera, la prima.
    #[default]
    Spring,
    /// Estate.
    Summer,
    /// Autunno.
    Autumn,
    /// Inverno, dopo cui torna la primavera.
    Winter,
}

impl Season {
    /// La stagione che segue.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Spring => Self::Summer,
            Self::Summer => Self::Autumn,
            Self::Autumn => Self::Winter,
            Self::Winter => Self::Spring,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seasons_cycle_from_spring() {
        let start = Season::default();
        assert_eq!(start, Season::Spring);
        assert_eq!(start.next(), Season::Summer);
        assert_eq!(start.next().next(), Season::Autumn);
        assert_eq!(start.next().next().next(), Season::Winter);
        assert_eq!(start.next().next().next().next(), Season::Spring);
    }
}
