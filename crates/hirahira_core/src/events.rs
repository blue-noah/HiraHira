//! Gli eventi di un tick: ciò che è successo, per suoni ed effetti fuori dal core.

/// Qualcosa che è successo durante un tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    /// Una nuova coppia è entrata nel campo.
    PairSpawned,
    /// La coppia si è spostata di una colonna.
    PairShifted,
    /// La coppia ha ruotato.
    PairRotated,
    /// La coppia si è fermata e i suoi fiori sono ora nel campo.
    PairLocked,
    /// La caduta automatica è diventata più veloce.
    SpeedIncreased,
    /// Una raffica sta portando via dei fiori.
    Cleared {
        /// L'anello della catena, da 1.
        chain: u8,
        /// Quanti fiori porta via.
        blossoms: u8,
        /// Quanti boccioli con la brina si sciolgono.
        frost: u8,
        /// I punti guadagnati.
        points: u32,
    },
    /// La catena è finita.
    ChainEnded {
        /// Quante raffiche ha avuto.
        length: u8,
    },
    /// Dei boccioli con la brina sono entrati dall'alto.
    FrostDropped {
        /// Quanti.
        count: u8,
    },
    /// Il campo si è riempito: una raffica lo spazza e la stagione finisce.
    SeasonOver,
    /// È cominciata una nuova stagione. Quale si vede lo decide la presentazione, dall'arena e da
    /// quante stagioni sono passate (ADR 0022).
    SeasonChanged,
}

/// Gli eventi di un tick, in ordine. Capacità fissa, per non allocare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Events {
    items: [Event; CAPACITY],
    len: usize,
}

/// Un tick produce al massimo sei eventi: la capacità lascia margine.
const CAPACITY: usize = 16;

impl Default for Events {
    fn default() -> Self {
        Self { items: [Event::PairSpawned; CAPACITY], len: 0 }
    }
}

impl Events {
    /// Gli eventi in ordine.
    pub fn iter(&self) -> impl Iterator<Item = Event> + '_ {
        self.items[..self.len].iter().copied()
    }

    /// Quanti eventi.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Vero se non ci sono eventi.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Vero se l'evento c'è.
    #[must_use]
    pub fn contains(&self, event: Event) -> bool {
        self.iter().any(|item| item == event)
    }

    pub(crate) fn push(&mut self, event: Event) {
        if let Some(slot) = self.items.get_mut(self.len) {
            *slot = event;
            self.len += 1;
        }
    }

    pub(crate) const fn clear(&mut self) {
        self.len = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_keep_their_order() {
        let mut events = Events::default();
        assert!(events.is_empty());
        events.push(Event::PairShifted);
        events.push(Event::SeasonOver);
        assert_eq!(events.len(), 2);
        assert!(!events.is_empty());
        assert_eq!(events.iter().collect::<Vec<_>>(), [Event::PairShifted, Event::SeasonOver]);
        assert!(events.contains(Event::SeasonOver));
        assert!(!events.contains(Event::PairLocked));
    }

    #[test]
    fn clearing_empties_the_list() {
        let mut events = Events::default();
        events.push(Event::PairLocked);
        events.clear();
        assert!(events.is_empty());
        assert_eq!(events.iter().count(), 0);
    }

    #[test]
    fn a_push_beyond_capacity_is_ignored() {
        let mut events = Events::default();
        for _ in 0..=CAPACITY {
            events.push(Event::PairShifted);
        }
        assert_eq!(events.len(), CAPACITY);
    }
}
