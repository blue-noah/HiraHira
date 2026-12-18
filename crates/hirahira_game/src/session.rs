//! The session: advances the game at fixed ticks following real time.

use core::time::Duration;

use hirahira_core::{Buttons, Event, Game, Rules, RulesError};
use hirahira_garden::Season;

use crate::presenter::Presenter;
use crate::scene::Scene;

/// The game ticks in one second.
pub const TICKS_PER_SECOND: u32 = 60;
/// The duration of a tick.
pub const TICK: Duration = Duration::from_nanos(1_000_000_000 / TICKS_PER_SECOND as u64);
/// After a long pause (hidden window, debugger) the game does not chase the lost time.
const MAX_LAG: Duration = Duration::from_millis(250);
/// How long the colour takes to fade to grey, or to come back, when the pause starts or ends.
const GREY_SECONDS: f32 = 0.5;
/// While paused the blossoms' breathing and swaying go on, more slowly.
const REST_PACE: f32 = 0.4;
/// The pause time starts over after a minute, like the rest of the animations.
const REST_WRAP: f32 = 60.0;

/// A game in progress, with its animations.
#[derive(Debug)]
pub struct Session {
    game: Game,
    presenter: Presenter,
    lag: Duration,
    events: Vec<Event>,
    paused: bool,
    /// How far the colour has faded, from 0 to 1.
    grey: f32,
    /// The animation seconds spent paused, slower than real ones.
    rest: f32,
}

impl Session {
    /// A new game in the arena of `start`, starting in the season `start`: usually the arena's real
    /// season on the day of play ([`Season::on`]). Arena and season do not enter the core: they only
    /// decide what is seen and heard (ADR 0022).
    ///
    /// # Errors
    ///
    /// Returns the error of [`Rules::validate`] if the rules are inconsistent.
    pub fn new(rules: Rules, seed: u32, start: Season) -> Result<Self, RulesError> {
        let game = Game::new(rules, seed)?;
        let presenter = Presenter::new(&game, start);
        Ok(Self {
            game,
            presenter,
            lag: Duration::ZERO,
            events: Vec::new(),
            paused: false,
            grey: 0.0,
            rest: 0.0,
        })
    }

    /// Pauses or resumes the game.
    pub const fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// The game is paused.
    #[must_use]
    pub const fn is_paused(&self) -> bool {
        self.paused
    }

    /// Lets `elapsed` of real time pass with these buttons pressed: runs the ticks due. While paused
    /// the game stands still, the colour fades to grey and the blossoms breathe slowly.
    pub fn advance(&mut self, elapsed: Duration, buttons: Buttons) {
        self.advance_with(elapsed, || buttons);
    }

    /// Like [`Session::advance`], but asks for the buttons at every tick: so a short press, like that
    /// of a gesture, lasts exactly one tick even when a frame contains many.
    pub fn advance_with(&mut self, elapsed: Duration, mut buttons: impl FnMut() -> Buttons) {
        self.events.clear();
        let seconds = elapsed.as_secs_f32();
        let towards = if self.paused { 1.0 } else { 0.0 };
        let fade = seconds / GREY_SECONDS;
        self.grey =
            if self.grey < towards { (self.grey + fade).min(1.0) } else { (self.grey - fade).max(0.0) };
        if self.paused {
            self.rest = (self.rest + seconds * REST_PACE) % REST_WRAP;
            return;
        }
        self.lag = (self.lag + elapsed).min(MAX_LAG);
        while self.lag >= TICK {
            self.lag -= TICK;
            self.tick(buttons());
        }
    }

    /// The events of the ticks run since the last [`Session::advance`], for sounds and vibrations.
    #[must_use]
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// The game.
    #[must_use]
    pub const fn game(&self) -> &Game {
        &self.game
    }

    /// The season shown now: it gives the light, the background, the blossoms and the music.
    #[must_use]
    pub const fn season(&self) -> Season {
        self.presenter.season()
    }

    /// The memory of the animations, for the presenter tests.
    #[cfg(test)]
    pub(crate) const fn presenter(&self) -> &Presenter {
        &self.presenter
    }

    /// What to draw now, partway between the last tick and the next.
    #[must_use]
    pub fn scene(&self) -> Scene {
        let scene = self.presenter.scene(&self.game, self.lag.as_secs_f32() / TICK.as_secs_f32(), self.rest);
        Scene { grey: self.grey, ..scene }
    }

    fn tick(&mut self, buttons: Buttons) {
        let before = self.game.board().clone();
        let phase = self.game.phase();
        let start = self.events.len();
        self.events.extend(self.game.step(buttons).iter());
        self.presenter.observe(&before, phase, &self.game, &self.events[start..]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spring() -> Season {
        Season::new(0, 0).unwrap()
    }

    fn session() -> Session {
        Session::new(Rules::default(), 7, spring()).unwrap()
    }

    #[test]
    fn incoherent_rules_are_refused() {
        let rules = Rules { group_size: 1, ..Rules::default() };
        assert_eq!(Session::new(rules, 7, spring()).unwrap_err(), RulesError::GroupTooSmall);
    }

    #[test]
    fn a_tick_runs_only_when_its_time_has_come() {
        let mut session = session();
        session.advance(TICK / 2, Buttons::NONE);
        assert!(session.events().is_empty());
        session.advance(TICK / 2, Buttons::NONE);
        assert_eq!(session.events(), [Event::PairSpawned]);
        session.advance(Duration::ZERO, Buttons::NONE);
        assert!(session.events().is_empty());
    }

    #[test]
    fn several_ticks_run_when_a_frame_is_late() {
        let mut late = session();
        late.advance(TICK * 3, Buttons::NONE);
        let mut steady = session();
        for _ in 0..3 {
            steady.advance(TICK, Buttons::NONE);
        }
        assert_eq!(late.scene(), steady.scene());
        assert_eq!(late.game().progress(), steady.game().progress());
    }

    #[test]
    fn a_long_pause_is_not_chased() {
        let mut paused = session();
        paused.advance(Duration::from_secs(10), Buttons::NONE);
        let mut capped = session();
        capped.advance(MAX_LAG, Buttons::NONE);
        assert_eq!(paused.game().progress(), capped.game().progress());
        assert_eq!(paused.scene(), capped.scene());
    }

    #[test]
    fn the_scene_moves_between_ticks() {
        let mut session = session();
        session.advance(TICK * 2, Buttons::NONE);
        let before = session.scene();
        session.advance(TICK / 2, Buttons::NONE);
        assert_ne!(session.scene(), before);
    }

    #[test]
    fn a_tick_lasts_a_sixtieth_of_a_second() {
        assert_eq!(TICK.as_nanos(), 16_666_666);
        assert_eq!(TICKS_PER_SECOND, 60);
    }

    #[test]
    fn a_paused_game_stands_still_and_resumes_where_it_was() {
        let mut session = session();
        session.advance(TICK * 10, Buttons::NONE);
        let board = session.game().board().clone();
        let progress = session.game().progress();
        session.set_paused(true);
        assert!(session.is_paused());
        for _ in 0..120 {
            session.advance(TICK, Buttons::SOFT_DROP);
            assert!(session.events().is_empty(), "nothing happens while paused");
        }
        assert_eq!(session.game().board(), &board);
        assert_eq!(session.game().progress(), progress);
        session.set_paused(false);
        assert!(!session.is_paused());
        session.advance(TICK, Buttons::NONE);
        assert_ne!(session.game().progress(), progress, "on resuming the game moves on");
    }

    #[test]
    fn the_colour_fades_to_grey_in_half_a_second_and_comes_back() {
        let mut session = session();
        assert!(session.scene().grey.abs() < f32::EPSILON);
        session.set_paused(true);
        session.advance(Duration::from_millis(250), Buttons::NONE);
        assert!((session.scene().grey - 0.5).abs() < 1e-3);
        session.advance(Duration::from_secs(1), Buttons::NONE);
        assert!((session.scene().grey - 1.0).abs() < f32::EPSILON);
        session.set_paused(false);
        session.advance(Duration::from_millis(250), Buttons::NONE);
        assert!((session.scene().grey - 0.5).abs() < 1e-3);
        session.advance(Duration::from_secs(1), Buttons::NONE);
        assert!(session.scene().grey.abs() < f32::EPSILON);
    }

    #[test]
    fn flowers_keep_breathing_slowly_while_paused() {
        let mut session = session();
        session.advance(TICK * 200, Buttons::NONE);
        session.set_paused(true);
        let still = session.scene();
        session.advance(Duration::from_millis(900), Buttons::NONE);
        let later = session.scene();
        assert_eq!(still.sprites.len(), later.sprites.len());
        assert_ne!(still.sprites, later.sprites, "the breathing goes on");
        for _ in 0..200 {
            session.advance(Duration::from_secs(1), Buttons::NONE);
        }
        assert!(session.rest < REST_WRAP, "the pause time starts over after a minute");
    }
}
