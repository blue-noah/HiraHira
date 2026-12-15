//! Cosa deve suonare: un evento della partita diventa un segnale sonoro.

use hirahira_core::Event;
use hirahira_garden::Sound;

/// Un segnale per il sintetizzatore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// La coppia si è spostata.
    Shift,
    /// La coppia ha girato.
    Turn,
    /// La coppia si è posata.
    Land,
    /// Il vento porta via un gruppo: l'anello della catena, da 1.
    Bloom(u8),
    /// Sono arrivati boccioli con la brina.
    Frost,
    /// Il campo è pieno: una raffica lo spazza.
    Gust,
    /// È cominciata una stagione: suona così.
    Season(Sound),
}

impl Cue {
    /// Il segnale per questo evento, se ne ha uno. Il core dice solo che la stagione è cambiata:
    /// `season` è il suono della stagione che ora si vede, scelto dalla presentazione (ADR 0022).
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
