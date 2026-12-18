//! The catalogue's seasons by name (ADR 0022): which arena and which of its seasons. The core
//! counts only the seasons passed; the season on show is the one the game started from, moved on
//! by as many seasons as have passed, round the arena's year.

use hirahira_core::Variety;

use crate::calendar::Date;
use crate::catalogue::{ARENAS, Arena, Flower, SeasonSet};

/// A season of an arena of the catalogue [`ARENAS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Season {
    arena: u8,
    index: u8,
}

/// Where each arena starts among the seasons of the whole catalogue, and at the end how many there are.
const fn first_slots() -> [usize; ARENAS.len() + 1] {
    let mut slots = [0; ARENAS.len() + 1];
    let mut arena = 0;
    while arena < ARENAS.len() {
        slots[arena + 1] = slots[arena] + ARENAS[arena].seasons.len();
        arena += 1;
    }
    slots
}

/// The position of the first season of each arena in [`Season::all`]; the last one is the total.
const FIRST_SLOTS: [usize; ARENAS.len() + 1] = first_slots();

impl Season {
    /// How many seasons the whole catalogue has, arena after arena.
    pub const COUNT: usize = FIRST_SLOTS[ARENAS.len()];

    /// The season `index` of the arena `arena`, counted from zero in the catalogue: `None` if absent.
    #[must_use]
    pub const fn new(arena: usize, index: usize) -> Option<Self> {
        if arena >= ARENAS.len() || index >= ARENAS[arena].seasons.len() {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, reason = "there are few arenas and seasons")]
        let season = Self { arena: arena as u8, index: index as u8 };
        Some(season)
    }

    /// The real-world season in the arena `arena` on the day `date`: it is the one the game starts
    /// with. An arena that does not exist counts as the first of the catalogue.
    #[must_use]
    pub fn on(arena: usize, date: Date) -> Self {
        let arena = if arena < ARENAS.len() { arena } else { 0 };
        let index = ARENAS[arena].season_on(date);
        Self::new(arena, index).unwrap_or(Self { arena: 0, index: 0 })
    }

    /// All the seasons of the catalogue, arena after arena, each in the order of the year.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..ARENAS.len()).flat_map(|arena| {
            (0..ARENAS[arena].seasons.len()).filter_map(move |index| Self::new(arena, index))
        })
    }

    /// The position of the arena in the catalogue.
    #[must_use]
    pub const fn arena_index(self) -> usize {
        self.arena as usize
    }

    /// The position of the season in the year of its arena, from zero.
    #[must_use]
    pub const fn index(self) -> usize {
        self.index as usize
    }

    /// The arena.
    #[must_use]
    pub const fn arena(self) -> &'static Arena {
        &ARENAS[self.arena as usize]
    }

    /// The blossoms, the light, the background, the scroll and the sound of the season.
    #[must_use]
    pub const fn set(self) -> &'static SeasonSet {
        &self.arena().seasons[self.index as usize]
    }

    /// The season after `passed` season changes: the arena's year starts over after the last one.
    #[must_use]
    pub const fn after(self, passed: u16) -> Self {
        let count = self.arena().seasons.len();
        let index = (self.index as usize + passed as usize % count) % count;
        #[allow(clippy::cast_possible_truncation, reason = "less than the arena's seasons")]
        let index = index as u8;
        Self { index, ..self }
    }

    /// The position of the season in [`Season::all`]: where the renderer keeps its background.
    #[must_use]
    pub const fn slot(self) -> usize {
        FIRST_SLOTS[self.arena as usize] + self.index as usize
    }
}

/// A blossom of the catalogue, by name: the slot it fills in a season of an arena. It is what the
/// scene asks to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Blossom {
    /// The season shown.
    pub season: Season,
    /// The slot.
    pub variety: Variety,
}

impl Blossom {
    /// How many blossoms the catalogue has.
    pub const COUNT: usize = Season::COUNT * Variety::ALL.len();

    /// The blossom of the slot in the season.
    #[must_use]
    pub const fn new(season: Season, variety: Variety) -> Self {
        Self { season, variety }
    }

    /// All the blossoms of the catalogue, season by season as in [`Season::all`], in slot
    /// order.
    pub fn all() -> impl Iterator<Item = Self> {
        Season::all().flat_map(|season| Variety::ALL.into_iter().map(move |variety| Self { season, variety }))
    }

    /// The position of the blossom in [`Blossom::all`].
    #[must_use]
    pub const fn index(self) -> usize {
        self.season.slot() * Variety::ALL.len() + self.variety.index() as usize
    }

    /// The blossom's data.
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
        assert_eq!(Season::new(0, 4), None, "the Japanese garden has four seasons");
        assert_eq!(Season::new(ARENAS.len(), 0), None, "an arena that does not exist");
    }

    #[test]
    fn the_catalogue_counts_every_season_of_every_arena() {
        let all: Vec<Season> = Season::all().collect();
        assert_eq!(all.len(), Season::COUNT);
        assert_eq!(Season::COUNT, ARENAS.iter().map(|arena| arena.seasons.len()).sum::<usize>());
        assert_eq!(first_slots(), FIRST_SLOTS, "the table is also computed while the test runs");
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
        assert_eq!(winter.after(1).set().name, "Spring", "after winter spring comes back");
        assert_eq!(winter.after(2).set().name, "Summer");
        assert_eq!(winter.after(4), winter, "a whole year");
        assert_eq!(winter.after(u16::MAX).index(), (3 + usize::from(u16::MAX)) % 4);
    }

    #[test]
    fn the_real_season_of_an_arena_comes_from_the_date() {
        let december = Date { year: 2026, month: 12, day: 15 };
        assert_eq!(Season::on(0, december).set().name, "Winter");
        let may = Date { month: 5, ..december };
        assert_eq!(Season::on(0, may).set().name, "Spring");
        assert_eq!(Season::on(ARENAS.len(), may), Season::on(0, may), "a missing arena counts as the first");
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
