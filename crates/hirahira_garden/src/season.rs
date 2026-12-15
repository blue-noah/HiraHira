//! Le stagioni del catalogo per nome (ADR 0022): quale arena e quale delle sue stagioni. Il core
//! conta solo le stagioni passate; la stagione che si vede è quella da cui la partita è partita,
//! spostata di tante stagioni quante ne sono passate, in giro per l'anno dell'arena.

use hirahira_core::Variety;

use crate::calendar::Date;
use crate::catalogue::{ARENAS, Arena, Flower, SeasonSet};

/// Una stagione di un'arena del catalogo [`ARENAS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Season {
    arena: u8,
    index: u8,
}

/// Dove comincia ogni arena tra le stagioni di tutto il catalogo, e in fondo quante sono.
const fn first_slots() -> [usize; ARENAS.len() + 1] {
    let mut slots = [0; ARENAS.len() + 1];
    let mut arena = 0;
    while arena < ARENAS.len() {
        slots[arena + 1] = slots[arena] + ARENAS[arena].seasons.len();
        arena += 1;
    }
    slots
}

/// La posizione della prima stagione di ogni arena in [`Season::all`]; l'ultima è il totale.
const FIRST_SLOTS: [usize; ARENAS.len() + 1] = first_slots();

impl Season {
    /// Quante stagioni ha tutto il catalogo, arena dopo arena.
    pub const COUNT: usize = FIRST_SLOTS[ARENAS.len()];

    /// La stagione `index` dell'arena `arena`, contate da zero nel catalogo: `None` se non c'è.
    #[must_use]
    pub const fn new(arena: usize, index: usize) -> Option<Self> {
        if arena >= ARENAS.len() || index >= ARENAS[arena].seasons.len() {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, reason = "le arene e le stagioni sono poche")]
        let season = Self { arena: arena as u8, index: index as u8 };
        Some(season)
    }

    /// La stagione del mondo reale nell'arena `arena` il giorno `date`: è quella con cui comincia
    /// la partita. Un'arena che non c'è vale la prima del catalogo.
    #[must_use]
    pub fn on(arena: usize, date: Date) -> Self {
        let arena = if arena < ARENAS.len() { arena } else { 0 };
        let index = ARENAS[arena].season_on(date);
        Self::new(arena, index).unwrap_or(Self { arena: 0, index: 0 })
    }

    /// Tutte le stagioni del catalogo, arena dopo arena, ognuna nell'ordine dell'anno.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..ARENAS.len()).flat_map(|arena| {
            (0..ARENAS[arena].seasons.len()).filter_map(move |index| Self::new(arena, index))
        })
    }

    /// La posizione dell'arena nel catalogo.
    #[must_use]
    pub const fn arena_index(self) -> usize {
        self.arena as usize
    }

    /// La posizione della stagione nell'anno della sua arena, da zero.
    #[must_use]
    pub const fn index(self) -> usize {
        self.index as usize
    }

    /// L'arena.
    #[must_use]
    pub const fn arena(self) -> &'static Arena {
        &ARENAS[self.arena as usize]
    }

    /// I fiori, la luce, lo sfondo, il rotolo e il suono della stagione.
    #[must_use]
    pub const fn set(self) -> &'static SeasonSet {
        &self.arena().seasons[self.index as usize]
    }

    /// La stagione dopo `passed` cambi di stagione: l'anno dell'arena ricomincia dopo l'ultima.
    #[must_use]
    pub const fn after(self, passed: u16) -> Self {
        let count = self.arena().seasons.len();
        let index = (self.index as usize + passed as usize % count) % count;
        #[allow(clippy::cast_possible_truncation, reason = "meno delle stagioni dell'arena")]
        let index = index as u8;
        Self { index, ..self }
    }

    /// La posizione della stagione in [`Season::all`]: dove il renderer tiene il suo sfondo.
    #[must_use]
    pub const fn slot(self) -> usize {
        FIRST_SLOTS[self.arena as usize] + self.index as usize
    }
}

/// Un fiore del catalogo, per nome: il posto che occupa in una stagione di un'arena. È quello che
/// la scena chiede di disegnare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Blossom {
    /// La stagione mostrata.
    pub season: Season,
    /// Il posto.
    pub variety: Variety,
}

impl Blossom {
    /// Quanti fiori ha il catalogo.
    pub const COUNT: usize = Season::COUNT * Variety::ALL.len();

    /// Il fiore del posto nella stagione.
    #[must_use]
    pub const fn new(season: Season, variety: Variety) -> Self {
        Self { season, variety }
    }

    /// Tutti i fiori del catalogo, stagione per stagione come in [`Season::all`], nell'ordine dei
    /// posti.
    pub fn all() -> impl Iterator<Item = Self> {
        Season::all().flat_map(|season| Variety::ALL.into_iter().map(move |variety| Self { season, variety }))
    }

    /// La posizione del fiore in [`Blossom::all`].
    #[must_use]
    pub const fn index(self) -> usize {
        self.season.slot() * Variety::ALL.len() + self.variety.index() as usize
    }

    /// I dati del fiore.
    #[must_use]
    pub const fn flower(self) -> &'static Flower {
        self.season.set().flower(self.variety)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::JAPANESE_GARDEN;

    #[test]
    fn a_season_exists_only_inside_the_catalogue() {
        assert_eq!(Season::new(0, 3).map(Season::index), Some(3));
        assert_eq!(Season::new(0, 4), None, "il giardino giapponese ha quattro stagioni");
        assert_eq!(Season::new(ARENAS.len(), 0), None, "un'arena che non c'è");
    }

    #[test]
    fn the_catalogue_counts_every_season_of_every_arena() {
        let all: Vec<Season> = Season::all().collect();
        assert_eq!(all.len(), Season::COUNT);
        assert_eq!(Season::COUNT, ARENAS.iter().map(|arena| arena.seasons.len()).sum::<usize>());
        assert_eq!(first_slots(), FIRST_SLOTS, "la tabella si calcola anche mentre gira il test");
        for (slot, season) in all.iter().enumerate() {
            assert_eq!(season.slot(), slot);
            assert_eq!(season.set(), &season.arena().seasons[season.index()]);
            assert_eq!(season.arena(), &ARENAS[season.arena_index()]);
        }
    }

    #[test]
    fn the_shown_season_turns_around_the_year_of_its_arena() {
        let winter = Season::new(0, 3).unwrap();
        assert_eq!(winter.set().name, "Winter");
        assert_eq!(winter.after(0), winter);
        assert_eq!(winter.after(1).set().name, "Spring", "dopo l'inverno torna la primavera");
        assert_eq!(winter.after(2).set().name, "Summer");
        assert_eq!(winter.after(4), winter, "un anno intero");
        assert_eq!(winter.after(u16::MAX).index(), (3 + usize::from(u16::MAX)) % 4);
    }

    #[test]
    fn the_real_season_of_an_arena_comes_from_the_date() {
        let december = Date { year: 2026, month: 12, day: 15 };
        assert_eq!(Season::on(0, december).set().name, "Winter");
        let may = Date { month: 5, ..december };
        assert_eq!(Season::on(0, may).set().name, "Spring");
        assert_eq!(Season::on(ARENAS.len(), may), Season::on(0, may), "un'arena che non c'è vale la prima");
    }

    #[test]
    fn a_blossom_names_the_flower_of_its_slot_in_its_season() {
        let all: Vec<Blossom> = Blossom::all().collect();
        assert_eq!(all.len(), Blossom::COUNT);
        for (index, blossom) in all.iter().enumerate() {
            assert_eq!(blossom.index(), index);
            assert_eq!(*blossom, Blossom::new(blossom.season, blossom.variety));
            assert_eq!(blossom.flower(), blossom.season.set().flower(blossom.variety));
        }
        let spring = Season::new(0, 0).unwrap();
        assert_eq!(Blossom::new(spring, Variety::Fifth).flower().name, "sakura");
        assert_eq!(spring.set(), &JAPANESE_GARDEN.seasons[0]);
    }
}
