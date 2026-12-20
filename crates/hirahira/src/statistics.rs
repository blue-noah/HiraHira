//! The tally of the game in progress for the anonymous statistics (ADR 0034): the frames drawn
//! while it is played, and what has already been said about it. The app asks it what to report;
//! the platform decides where it goes: in the browser to the page, which sends it unless Do Not
//! Track or Global Privacy Control is set; on the desktop to the endpoint, only if the player has
//! turned the statistics on.

use core::time::Duration;

use hirahira_game::Session;
use hirahira_game::stats::{Frames, Play};

/// The game's version, as the events give it.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What a report says: the game, its number since the app started, and whether it has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Said {
    pub(crate) play: Play,
    pub(crate) game: u32,
    pub(crate) ended: bool,
}

/// The tally of the game in progress.
#[derive(Debug)]
pub(crate) struct Tally {
    frames: Frames,
    /// The number of the game since the app started, from 1.
    game: u32,
    /// The last report of this game, so that the same one is not said twice.
    last: Option<Play>,
    /// The game has ended and its end has been reported: nothing more is said about it.
    over: bool,
}

impl Default for Tally {
    fn default() -> Self {
        Self { frames: Frames::default(), game: 1, last: None, over: false }
    }
}

impl Tally {
    /// A frame drawn `elapsed` after the previous one, while the game is being played.
    pub(crate) fn frame(&mut self, elapsed: Duration) {
        self.frames.record(elapsed);
    }

    /// What to report about the game of `session` now, if anything: while it goes on, only when
    /// its coarse summary has changed; when it ends, once. A game never played says nothing.
    pub(crate) fn report(&mut self, session: &Session, ended: bool) -> Option<Said> {
        if self.over || session.played().is_zero() {
            return None;
        }
        let play = Play::new(session.played(), session.seasons(), session.game().score(), &self.frames);
        if !ended && self.last == Some(play) {
            return None;
        }
        self.last = Some(play);
        self.over = ended;
        Some(Said { play, game: self.game, ended })
    }

    /// A new game starts: the tally starts again.
    pub(crate) fn next_game(&mut self) {
        *self = Self { game: self.game.wrapping_add(1), ..Self::default() };
    }
}

#[cfg(test)]
mod tests {
    use hirahira_core::Buttons;
    use hirahira_game::{Settings, TICK};
    use hirahira_garden::Season;

    use super::*;

    fn session() -> Session {
        let start = Season::all().next().expect("a season");
        Session::new(Settings::default().rules(), 7, start).expect("valid rules")
    }

    #[test]
    fn a_game_is_reported_when_its_summary_changes_and_once_when_it_ends() {
        // Given a game not yet played
        let (mut tally, mut session) = (Tally::default(), session());
        assert_eq!(tally.report(&session, false), None, "nothing played, nothing said");
        // When it is played for a few frames
        for _ in 0..3 {
            session.advance(TICK, Buttons::NONE);
            tally.frame(TICK);
        }
        // Then the first report says it, and the same summary is not said again
        let said = tally.report(&session, false).expect("a first report");
        assert_eq!((said.game, said.ended, said.play.minutes, said.play.fps), (1, false, 0, "50-69"));
        assert_eq!(tally.report(&session, false), None);
        // And when it ends it is said once more, then never again
        assert!(tally.report(&session, true).is_some_and(|said| said.ended));
        assert_eq!(tally.report(&session, true), None);
        assert_eq!(tally.report(&session, false), None);
        // And the next game starts again with its own number
        tally.next_game();
        let mut next = self::session();
        next.advance(TICK, Buttons::NONE);
        assert_eq!(tally.report(&next, true).map(|said| (said.game, said.play.fps)), Some((2, "unknown")));
    }

    #[test]
    fn the_version_is_the_workspaces() {
        assert_eq!(VERSION.split('.').count(), 3);
    }
}
