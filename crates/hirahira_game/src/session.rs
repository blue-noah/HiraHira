//! La sessione: fa avanzare la partita a tick fissi seguendo il tempo reale.

use core::time::Duration;

use hirahira_core::{Buttons, Event, Game, Rules, RulesError};
use hirahira_garden::Season;

use crate::presenter::Presenter;
use crate::scene::Scene;

/// I tick della partita in un secondo.
pub const TICKS_PER_SECOND: u32 = 60;
/// La durata di un tick.
pub const TICK: Duration = Duration::from_nanos(1_000_000_000 / TICKS_PER_SECOND as u64);
/// Dopo una pausa lunga (finestra nascosta, debugger) la partita non insegue il tempo perso.
const MAX_LAG: Duration = Duration::from_millis(250);
/// Quanto ci mette il colore a spegnersi in grigio, o a tornare, quando la pausa comincia o finisce.
const GREY_SECONDS: f32 = 0.5;
/// In pausa respiro e ondeggiamento dei fiori continuano, più piano.
const REST_PACE: f32 = 0.4;
/// Il tempo della pausa ricomincia dopo un minuto, come il resto delle animazioni.
const REST_WRAP: f32 = 60.0;

/// Una partita in corso, con le sue animazioni.
#[derive(Debug)]
pub struct Session {
    game: Game,
    presenter: Presenter,
    lag: Duration,
    events: Vec<Event>,
    paused: bool,
    /// Quanto il colore si è spento, da 0 a 1.
    grey: f32,
    /// I secondi delle animazioni passati in pausa, più lenti di quelli veri.
    rest: f32,
}

impl Session {
    /// Una nuova partita nell'arena di `start`, che comincia nella stagione `start`: di solito
    /// quella vera dell'arena nel giorno in cui si gioca ([`Season::on`]). Arena e stagione non
    /// entrano nel core: decidono solo che cosa si vede e si sente (ADR 0022).
    ///
    /// # Errors
    ///
    /// Restituisce l'errore di [`Rules::validate`] se le regole sono incoerenti.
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

    /// Mette in pausa la partita o la fa riprendere.
    pub const fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// La partita è in pausa.
    #[must_use]
    pub const fn is_paused(&self) -> bool {
        self.paused
    }

    /// Fa passare `elapsed` di tempo reale con questi pulsanti premuti: esegue i tick dovuti. In
    /// pausa la partita resta ferma, il colore si spegne in grigio e i fiori respirano piano.
    pub fn advance(&mut self, elapsed: Duration, buttons: Buttons) {
        self.advance_with(elapsed, || buttons);
    }

    /// Come [`Session::advance`], ma chiede i pulsanti a ogni tick: così una pressione breve, come
    /// quella di un gesto, dura esattamente un tick anche quando un frame ne contiene molti.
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

    /// La stagione che si vede ora: dà la luce, lo sfondo, i fiori e la musica.
    #[must_use]
    pub const fn season(&self) -> Season {
        self.presenter.season()
    }

    /// La memoria delle animazioni, per i test del presenter.
    #[cfg(test)]
    pub(crate) const fn presenter(&self) -> &Presenter {
        &self.presenter
    }

    /// Cosa disegnare adesso, a metà strada tra l'ultimo tick e il prossimo.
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
            assert!(session.events().is_empty(), "in pausa non succede niente");
        }
        assert_eq!(session.game().board(), &board);
        assert_eq!(session.game().progress(), progress);
        session.set_paused(false);
        assert!(!session.is_paused());
        session.advance(TICK, Buttons::NONE);
        assert_ne!(session.game().progress(), progress, "alla ripresa la partita va avanti");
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
        assert_ne!(still.sprites, later.sprites, "il respiro continua");
        for _ in 0..200 {
            session.advance(Duration::from_secs(1), Buttons::NONE);
        }
        assert!(session.rest < REST_WRAP, "il tempo della pausa ricomincia dopo un minuto");
    }
}
