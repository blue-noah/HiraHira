//! The events of a tick: what happened, for sounds and effects outside the core.

/// Something that happened during a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    /// A new pair has entered the field.
    PairSpawned,
    /// The pair has shifted by one column.
    PairShifted,
    /// The pair has rotated.
    PairRotated,
    /// The pair has stopped and its blossoms are now in the field.
    PairLocked,
    /// The automatic fall has become faster.
    SpeedIncreased,
    /// A gust is carrying some blossoms away.
    Cleared {
        /// The link of the chain, from 1.
        chain: u8,
        /// How many blossoms it carries away.
        blossoms: u8,
        /// How many buds with frost thaw.
        frost: u8,
        /// The points earned.
        points: u32,
    },
    /// The chain has ended.
    ChainEnded {
        /// How many gusts it had.
        length: u8,
    },
    /// Some buds with frost have come in from the top.
    FrostDropped {
        /// How many.
        count: u8,
    },
    /// The field has filled up: a gust sweeps it and the season ends.
    SeasonOver,
    /// A new season has begun. Which one is shown is decided by the presentation, from the arena and
    /// from how many seasons have passed (ADR 0022).
    SeasonChanged,
    /// The gust in progress gathers some rare blossoms.
    RareGathered {
        /// How many.
        count: u8,
    },
    /// The gust that has just ended has left a rare blossom.
    RareBorn,
}

/// The events of a tick, in order. Fixed capacity, so as not to allocate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Events {
    items: [Event; CAPACITY],
    len: usize,
}

/// A tick produces at most six events: the capacity leaves a margin.
const CAPACITY: usize = 16;

impl Default for Events {
    fn default() -> Self {
        Self { items: [Event::PairSpawned; CAPACITY], len: 0 }
    }
}

impl Events {
    /// The events in order.
    pub fn iter(&self) -> impl Iterator<Item = Event> + '_ {
        self.items[..self.len].iter().copied()
    }

    /// How many events.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// True if there are no events.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// True if the event is present.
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
