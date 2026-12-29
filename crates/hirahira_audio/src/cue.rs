//! What must sound: a game event, or an event of the title screen or of the scroll of the high
//! scores, becomes a sound cue.

use hirahira_core::Event;
use hirahira_game::{ScoresEvent, Settings, TitleEvent};
use hirahira_garden::Sound;

/// A cue for the synthesiser.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// The pair has shifted.
    Shift,
    /// The pair has turned.
    Turn,
    /// The pair has landed.
    Land,
    /// The wind carries a group away: one soft note for each blossom as it bursts, in the
    /// cascade of the clear (ADR 0032).
    Bloom {
        /// The link of the chain, from 1.
        chain: u8,
        /// How many cells the gust carries away, blossoms and frost.
        cells: u8,
    },
    /// Buds with frost have arrived.
    Frost,
    /// A group has left a rare blossom: a small bell answers itself higher up.
    RareBorn,
    /// Rare blossoms are gathered: the koto climbs over the notes of the gust.
    RareGathered,
    /// The field is full: a gust sweeps it.
    Gust,
    /// A season has begun: it sounds like this. On the pond it only changes the key of its music,
    /// and of the game that will follow.
    Season(Sound),
    /// Another petal of the title screen is chosen: a small drop, its pitch set by the petal,
    /// counted from 0.
    Choose(u8),
    /// The chosen petal is confirmed: a koto note.
    Confirm,
    /// The scroll of the settings unrolls in front of the pond, or rolls up: paper rustles.
    Rustle,
    /// A small petal touches the water, at `pan` from -1, left, to 1, right: a light drop.
    Splash(f32),
    /// The game starts: the pond swells while it fades, and the season's music and ambience come in.
    Leave,
    /// The pond comes back after a game, in this season: the game's music and ambience fade while the
    /// water rises (ADR 0029).
    Return(Sound),
    /// A season has entered the table of the high scores: the paper unrolls under a short rising
    /// phrase of the koto (ADR 0027).
    Honour,
    /// Another letter of the initials: a soft pluck, its pitch set by the letter, from 0 for A.
    Letter(u8),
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
            Event::Cleared { chain, blossoms, frost, .. } => {
                Some(Self::Bloom { chain, cells: blossoms.saturating_add(frost) })
            }
            Event::FrostDropped { .. } => Some(Self::Frost),
            Event::RareBorn => Some(Self::RareBorn),
            Event::RareGathered { .. } => Some(Self::RareGathered),
            Event::SeasonOver => Some(Self::Gust),
            Event::SeasonChanged => Some(Self::Season(season)),
            Event::PairSpawned | Event::SpeedIncreased | Event::ChainEnded { .. } => None,
        }
    }
}

impl From<TitleEvent> for Cue {
    /// The cue for an event of the title screen: every one has its sound.
    fn from(event: TitleEvent) -> Self {
        match event {
            TitleEvent::Chosen(choice) => Self::Choose(u8::try_from(choice.index()).unwrap_or(u8::MAX)),
            TitleEvent::Confirmed(_) => Self::Confirm,
            TitleEvent::SettingsOpened
            | TitleEvent::SettingsClosed
            | TitleEvent::ScoresOpened
            | TitleEvent::ScoresClosed => Self::Rustle,
            TitleEvent::Leaving => Self::Leave,
            TitleEvent::Splash { pan } => Self::Splash(pan),
        }
    }
}

impl From<ScoresEvent> for Cue {
    /// The cue for an event of the scroll of the high scores: every one has its sound, all light.
    fn from(event: ScoresEvent) -> Self {
        match event {
            ScoresEvent::Opened | ScoresEvent::Closed => Self::Rustle,
            ScoresEvent::Honoured => Self::Honour,
            ScoresEvent::Letter(letter) => Self::Letter(letter),
            ScoresEvent::Moved(place) => Self::Choose(place),
            ScoresEvent::Written => Self::Confirm,
            ScoresEvent::Table(blossoms) => Self::Choose(blossoms.saturating_sub(Settings::FEWEST)),
        }
    }
}

#[cfg(test)]
mod tests {
    use hirahira_game::Choice;

    use super::*;

    #[test]
    fn game_events_become_cues() {
        let cases = [
            (Event::PairShifted, Some(Cue::Shift)),
            (Event::PairRotated, Some(Cue::Turn)),
            (Event::PairLocked, Some(Cue::Land)),
            (
                Event::Cleared { chain: 3, blossoms: 4, frost: 2, points: 10 },
                Some(Cue::Bloom { chain: 3, cells: 6 }),
            ),
            (Event::FrostDropped { count: 2 }, Some(Cue::Frost)),
            (Event::RareBorn, Some(Cue::RareBorn)),
            (Event::RareGathered { count: 1 }, Some(Cue::RareGathered)),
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

    #[test]
    fn every_event_of_the_title_screen_has_its_cue() {
        let cases = [
            (TitleEvent::Chosen(Choice::Play), Cue::Choose(0)),
            (TitleEvent::Chosen(Choice::Scores), Cue::Choose(3)),
            (TitleEvent::Chosen(Choice::Quit), Cue::Choose(4)),
            (TitleEvent::Confirmed(Choice::Settings), Cue::Confirm),
            (TitleEvent::Confirmed(Choice::Play), Cue::Confirm),
            (TitleEvent::SettingsOpened, Cue::Rustle),
            (TitleEvent::SettingsClosed, Cue::Rustle),
            (TitleEvent::ScoresOpened, Cue::Rustle),
            (TitleEvent::ScoresClosed, Cue::Rustle),
            (TitleEvent::Leaving, Cue::Leave),
            (TitleEvent::Splash { pan: -0.4 }, Cue::Splash(-0.4)),
        ];
        for (event, cue) in cases {
            assert_eq!(Cue::from(event), cue, "{event:?}");
        }
    }

    #[test]
    fn every_event_of_the_scores_has_its_cue() {
        let cases = [
            (ScoresEvent::Opened, Cue::Rustle),
            (ScoresEvent::Closed, Cue::Rustle),
            (ScoresEvent::Honoured, Cue::Honour),
            (ScoresEvent::Letter(3), Cue::Letter(3)),
            (ScoresEvent::Moved(2), Cue::Choose(2)),
            (ScoresEvent::Written, Cue::Confirm),
            (ScoresEvent::Table(2), Cue::Choose(0)),
            (ScoresEvent::Table(6), Cue::Choose(4)),
        ];
        for (event, cue) in cases {
            assert_eq!(Cue::from(event), cue, "{event:?}");
        }
    }
}
