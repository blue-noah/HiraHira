//! La sessione: fa avanzare la partita a tick fissi seguendo il tempo reale.

use core::time::Duration;

use hirahira_core::{Buttons, Event, Game, Rules, RulesError};

use crate::presenter::Presenter;
use crate::scene::Scene;

/// I tick della partita in un secondo.
pub const TICKS_PER_SECOND: u32 = 60;
/// La durata di un tick.
pub const TICK: Duration = Duration::from_nanos(1_000_000_000 / TICKS_PER_SECOND as u64);
/// Dopo una pausa lunga (finestra nascosta, debugger) la partita non insegue il tempo perso.
const MAX_LAG: Duration = Duration::from_millis(250);

/// Una partita in corso, con le sue animazioni.
#[derive(Debug)]
pub struct Session {
    game: Game,
    presenter: Presenter,
    lag: Duration,
    events: Vec<Event>,
}

impl Session {
    /// Una nuova partita.
    ///
    /// # Errors
    ///
    /// Restituisce l'errore di [`Rules::validate`] se le regole sono incoerenti.
    pub fn new(rules: Rules, seed: u32) -> Result<Self, RulesError> {
        let game = Game::new(rules, seed)?;
        let presenter = Presenter::new(&game);
        Ok(Self { game, presenter, lag: Duration::ZERO, events: Vec::new() })
    }

    /// Fa passare `elapsed` di tempo reale con questi pulsanti premuti: esegue i tick dovuti.
    pub fn advance(&mut self, elapsed: Duration, buttons: Buttons) {
        self.events.clear();
        self.lag = (self.lag + elapsed).min(MAX_LAG);
        while self.lag >= TICK {
            self.lag -= TICK;
            self.tick(buttons);
        }
    }

    /// Gli eventi dei tick eseguiti dall'ultimo [`Session::advance`], per suoni e vibrazioni.
    #[must_use]
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// La partita.
    #[must_use]
    pub const fn game(&self) -> &Game {
        &self.game
    }

    /// La memoria delle animazioni, per i test del presenter.
    #[cfg(test)]
    pub(crate) const fn presenter(&self) -> &Presenter {
        &self.presenter
    }

    /// Cosa disegnare adesso, a metà strada tra l'ultimo tick e il prossimo.
    #[must_use]
    pub fn scene(&self) -> Scene {
        self.presenter.scene(&self.game, self.lag.as_secs_f32() / TICK.as_secs_f32())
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

    fn session() -> Session {
        Session::new(Rules::default(), 7).unwrap()
    }

    #[test]
    fn incoherent_rules_are_refused() {
        let rules = Rules { group_size: 1, ..Rules::default() };
        assert_eq!(Session::new(rules, 7).unwrap_err(), RulesError::GroupTooSmall);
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
}
