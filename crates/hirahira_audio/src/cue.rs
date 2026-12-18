//! What must sound: a game event becomes a sound cue.

use hirahira_core::Event;
use hirahira_garden::Sound;

/// A cue for the synthesiser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// The pair has shifted.
    Shift,
    /// The pair has turned.
    Turn,
    /// The pair has landed.
    Land,
    /// The wind carries a group away: the link of the chain, from 1.
    Bloom(u8),
    /// Buds with frost have arrived.
    Frost,
    /// The field is full: a gust sweeps it.
    Gust,
    /// A season has begun: it sounds like this.
    Season(Sound),
}

impl Cue {
    /// The cue for this event, if it has one. The core only says that the season has changed:
    /// `season` is the sound of the season now on screen, chosen by the presentation (ADR 0022).
    #[must_use]
    pub const fn from_event(event: Event, season: Sound) -> Option<Self> {
        match event {
            Event::PairShifted => Some(Self::Shift),
            Event::PairRotated => Some(Self::Turn),
            Event::PairLocked => Some(Self::Land),
            Event::Cleared { chain, .. } => Some(Self::Bloom(chain)),
            Event::FrostDropped { .. } => Some(Self::Frost),
            Event::SeasonOver => Some(Self::Gust),
            Event::SeasonChanged => Some(Self::Season(season)),
            Event::PairSpawned | Event::SpeedIncreased | Event::ChainEnded { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_events_become_cues() {
        let cases = [
            (Event::PairShifted, Some(Cue::Shift)),
            (Event::PairRotated, Some(Cue::Turn)),
            (Event::PairLocked, Some(Cue::Land)),
            (Event::Cleared { chain: 3, blossoms: 4, frost: 0, points: 10 }, Some(Cue::Bloom(3))),
            (Event::FrostDropped { count: 2 }, Some(Cue::Frost)),
            (Event::SeasonOver, Some(Cue::Gust)),
            (Event::SeasonChanged, Some(Cue::Season(Sound::Autumn))),
            (Event::PairSpawned, None),
            (Event::SpeedIncreased, None),
            (Event::ChainEnded { length: 2 }, None),
        ];
        for (event, cue) in cases {
            assert_eq!(Cue::from_event(event, Sound::Autumn), cue, "{event:?}");
        }
    }
}
