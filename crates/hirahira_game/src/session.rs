//! The session: advances the game at fixed ticks following real time.
//!
//! It also keeps the score of the season in progress, for the high scores (ADR 0027): a season, here,
//! runs from an empty field to a full one. When the field fills, the core says
//! [`Event::SeasonOver`]: the season's points are final, and the session stops ticking for that
//! frame, so that whoever wants to can hold the sweep while the initials are typed.
//!
//! Today's garden (ADR 0040) is a game with an end: the same blossoms for everyone on the same day,
//! [`TODAY_PAIRS`] pairs of them, and whoever fills the field ends it sooner.

use core::time::Duration;

use hirahira_core::{Buttons, Event, Game, Phase, Progress, Rules, RulesError};
use hirahira_garden::{Date, Season};

use crate::high_scores::HighScores;
use crate::presenter::Presenter;
use crate::scene::{Scene, Sprite};
use crate::settings::Settings;

/// The game ticks in one second.
pub const TICKS_PER_SECOND: u32 = 60;
/// The duration of a tick.
pub const TICK: Duration = Duration::from_nanos(1_000_000_000 / TICKS_PER_SECOND as u64);
/// The pairs of today's garden.
pub const TODAY_PAIRS: u32 = 100;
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
    /// The game's score when the season in progress began: at the start, or after the last sweep.
    season_start: u32,
    /// The field is being swept: the next season starts from this score.
    sweeping: Option<u32>,
    /// The points of the season that ended in the last [`Session::advance`], if one did.
    finished: Option<u32>,
    /// The best season of the table for this number of blossoms: the "HI".
    best: u32,
    /// The ticks run, that is the time played without pauses, for the statistics (ADR 0034).
    ticks: u64,
    /// The seasons the game has reached, the first included.
    seasons: u32,
    /// Today's garden has ended.
    over: bool,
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
            season_start: 0,
            sweeping: None,
            finished: None,
            best: 0,
            ticks: 0,
            seasons: 1,
            over: false,
        })
    }

    /// Today's garden, on the day `date`: the seed is the day's and the rules are always the same,
    /// so that everyone plays the same blossoms whatever their settings.
    ///
    /// # Errors
    ///
    /// None in practice: the default rules are valid.
    pub fn today(date: Date, start: Season) -> Result<Self, RulesError> {
        let day = date.year.unsigned_abs() * 10_000 + u32::from(date.month) * 100 + u32::from(date.day);
        // Days next to each other must not give generators next to each other.
        let seed = day.wrapping_mul(0x9E37_79B1);
        Self::new(Rules { pairs: TODAY_PAIRS, ..Settings::default().rules() }, seed, start)
    }

    /// It is today's garden, not an endless game.
    #[must_use]
    pub const fn is_today(&self) -> bool {
        self.game.rules().pairs != 0
    }

    /// Today's garden has ended, with its last pair or with a full field, and the gust has carried it
    /// away: nothing moves any more.
    #[must_use]
    pub const fn is_over(&self) -> bool {
        self.over
    }

    /// The table of the high scores this game competes in: that of its number of blossoms, or that
    /// of today's garden.
    #[must_use]
    pub fn table(&self) -> u8 {
        if self.is_today() { HighScores::TODAY } else { self.blossoms() }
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
    /// of a gesture, lasts exactly one tick even when a frame contains many. After the tick that ends
    /// a season ([`Session::finished_season`]) no other tick runs in the same call: the time left
    /// waits for the next one.
    pub fn advance_with(&mut self, elapsed: Duration, mut buttons: impl FnMut() -> Buttons) {
        self.events.clear();
        self.finished = None;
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
        while self.lag >= TICK && self.finished.is_none() && !self.over {
            self.lag -= TICK;
            self.tick(buttons());
        }
    }

    /// The points of the season that ended in the last [`Session::advance`], when the field
    /// filled: the score at [`Event::SeasonOver`] minus the score when the season began. In today's
    /// garden, all its points, when it ended.
    #[must_use]
    pub const fn finished_season(&self) -> Option<u32> {
        self.finished
    }

    /// The points of the season in progress. While the field is swept they are still those of the
    /// season that has just ended; the next season starts from zero.
    #[must_use]
    pub const fn season_points(&self) -> u32 {
        self.game.score().saturating_sub(self.season_start)
    }

    /// The time played, without pauses: the ticks run, for the statistics (ADR 0034).
    #[must_use]
    pub fn played(&self) -> Duration {
        TICK.saturating_mul(u32::try_from(self.ticks).unwrap_or(u32::MAX))
    }

    /// How many seasons the game has reached, the first included: every change of season counts,
    /// with a sweep or after the clears.
    #[must_use]
    pub const fn seasons(&self) -> u32 {
        self.seasons
    }

    /// How many blossom varieties are in play.
    #[must_use]
    pub fn blossoms(&self) -> u8 {
        self.game.varieties()
    }

    /// The best season of the table for this number of blossoms, for the "HI" beside the score.
    pub const fn set_best(&mut self, best: u32) {
        self.best = best;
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
        self.scene_with(Vec::new())
    }

    /// Like [`Session::scene`], with the sprites in `sprites`, emptied first: the window gives back
    /// those of the previous frame, and their room serves again without allocating.
    #[must_use]
    pub fn scene_with(&self, sprites: Vec<Sprite>) -> Scene {
        let alpha = self.lag.as_secs_f32() / TICK.as_secs_f32();
        let scene = self.presenter.scene(&self.game, alpha, self.rest, sprites);
        let score = self.season_points();
        let left = self.is_today().then(|| self.game.rules().pairs.saturating_sub(self.game.pieces()));
        Scene { grey: self.grey, score, best: Some(self.best.max(score)), left, ..scene }
    }

    fn tick(&mut self, buttons: Buttons) {
        let before = self.game.board().clone();
        let phase = self.game.phase();
        let start = self.events.len();
        self.ticks += 1;
        self.events.extend(self.game.step(buttons).iter());
        self.presenter.observe(&before, phase, &self.game, &self.events[start..]);
        let score = self.game.score();
        for event in &self.events[start..] {
            match event {
                Event::SeasonOver => {
                    self.finished = Some(score.saturating_sub(self.season_start));
                    self.sweeping = Some(score);
                }
                Event::SeasonChanged | Event::PairSpawned => {
                    self.seasons = self.seasons.saturating_add(u32::from(*event == Event::SeasonChanged));
                    if let Some(swept) = self.sweeping.take() {
                        self.season_start = swept;
                    }
                }
                _ => {}
            }
        }
        // Today's garden ends with its sweep: the last petals have flown, and no season follows.
        if self.is_today() {
            let Progress { elapsed, total } = self.game.progress();
            self.over = self.game.phase() == Phase::Sweeping && elapsed + 1 >= total;
            self.finished = self.over.then(|| self.season_points());
        }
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
    fn a_scene_drawn_in_the_sprites_of_the_previous_one_is_the_same_scene() {
        let mut session = session();
        for _ in 0..90 {
            session.advance(TICK, Buttons::NONE);
        }
        let stale = vec![Sprite::new(crate::Image::Sparkle, 9.0, 9.0); 500];
        let room = stale.capacity();
        let scene = session.scene_with(stale);
        assert_eq!(scene, session.scene());
        assert_eq!(scene.sprites.capacity(), room, "the room of the old list serves again");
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

    /// Plays with the pairs dropped where they come in, until a season ends: returns its points
    /// and the game's score at that moment.
    fn until_the_field_fills(session: &mut Session) -> (u32, u32) {
        (0..20_000)
            .find_map(|_| {
                session.advance(TICK, Buttons::SOFT_DROP);
                session.finished_season().map(|points| (points, session.game().score()))
            })
            .expect("the field fills")
    }

    fn with_blossoms(blossoms: u8, seed: u32) -> Session {
        let rules = crate::Settings::default().with_blossoms(blossoms).rules();
        Session::new(rules, seed, spring()).unwrap()
    }

    #[test]
    fn a_season_ends_when_the_field_fills_with_the_points_since_the_last_sweep() {
        // Given a game with two blossoms, where groups form often
        let mut session = with_blossoms(2, 3);
        assert_eq!(
            (session.blossoms(), session.table()),
            (2, 2),
            "an endless game has the table of its blossoms"
        );
        // When the field fills a first time
        let (first, score) = until_the_field_fills(&mut session);
        // Then the season's points are the whole score, and the core has just said SeasonOver
        assert_eq!(first, score);
        assert!(first > 0, "with two blossoms some groups form");
        assert!(session.events().contains(&Event::SeasonOver));
        assert_eq!(session.scene().score, first, "the ema shows the season's points through the sweep");
        // And when the field fills again
        let (second, total) = until_the_field_fills(&mut session);
        // Then the second season counts only its own points
        assert_eq!(second, total - score);
        assert_eq!(session.season_points(), second);
    }

    #[test]
    fn the_tick_that_ends_a_season_is_the_last_of_its_frame_and_the_next_season_starts_at_zero() {
        // Given a game whose field has just filled
        let mut session = with_blossoms(2, 3);
        until_the_field_fills(&mut session);
        // When long frames pass until the sweep ends
        let swept = (0..100).any(|_| {
            session.advance(TICK * 10, Buttons::NONE);
            assert_eq!(session.finished_season(), None, "said once");
            session.events().contains(&Event::PairSpawned)
        });
        // Then the points start from nothing
        assert!(swept);
        assert_eq!(session.season_points(), 0);
        assert_eq!(session.scene().score, 0);
    }

    #[test]
    fn a_frame_stops_at_the_end_of_the_season() {
        // Given two games with the same seed, played up to the tick before the field fills
        let mut steady = with_blossoms(3, 11);
        let mut ticks = 0;
        while steady.finished_season().is_none() {
            steady.advance(TICK, Buttons::SOFT_DROP);
            ticks += 1;
        }
        let mut late = with_blossoms(3, 11);
        for _ in 1..ticks {
            late.advance(TICK, Buttons::SOFT_DROP);
        }
        // When the last tick comes in a frame that holds five
        late.advance(TICK * 5, Buttons::SOFT_DROP);
        // Then the frame stops at the end of the season: the sweep has not moved on
        assert!(late.finished_season().is_some());
        assert_eq!(late.game().progress(), steady.game().progress());
        assert_eq!(late.game().board(), steady.game().board());
    }

    #[test]
    fn a_season_turned_by_the_chains_keeps_counting_towards_the_same_row() {
        // Given a game where a season turns after every chain, without a sweep
        let mut rules = crate::Settings::default().with_blossoms(2).rules();
        rules.seasons.chains_per_season = 1;
        let mut session = Session::new(rules, 5, spring()).unwrap();
        // When a season turns before the field has filled
        let mut turned = false;
        while !turned {
            session.advance(TICK, Buttons::SOFT_DROP);
            assert_eq!(session.finished_season(), None, "the field fills only later");
            turned = session.events().contains(&Event::SeasonChanged);
        }
        // Then the points go on adding up from the start of the game
        assert!(session.game().score() > 0);
        assert_eq!(session.season_points(), session.game().score());
    }

    #[test]
    fn the_session_counts_the_time_played_without_pauses_and_the_seasons_reached() {
        // Given a new game where a full field ends the season
        let mut session = Session::new(Rules::default(), 3, spring()).unwrap();
        assert_eq!((session.played(), session.seasons()), (Duration::ZERO, 1), "the first season counts");
        // When a second passes, frame by frame, then another one while paused
        for _ in 0..60 {
            session.advance(TICK, Buttons::NONE);
        }
        session.set_paused(true);
        session.advance(Duration::from_secs(1), Buttons::NONE);
        // Then only the played second counts
        assert_eq!(session.played(), TICK * 60);
        // And when the field fills and the sweep brings the next season
        session.set_paused(false);
        until_the_field_fills(&mut session);
        while !session.events().contains(&Event::SeasonChanged) {
            session.advance(TICK, Buttons::NONE);
        }
        // Then the game has reached two seasons
        assert_eq!(session.seasons(), 2);
        assert!(session.played() > Duration::from_secs(1));
    }

    #[test]
    fn the_hi_beside_the_score_is_the_best_of_the_table_or_the_season_once_beyond_it() {
        // Given a game whose table for its blossoms has 10 000 as its best
        let mut session = with_blossoms(2, 3);
        assert_eq!(session.scene().best, Some(0), "an empty table: the HI starts at nothing");
        session.set_best(10_000);
        // Then the HI shows 10 000 while the season is below it
        assert_eq!(session.scene().best, Some(10_000));
        // And when the season goes beyond it, the HI follows the season, as on the cabinets
        let (points, _) = until_the_field_fills(&mut session);
        session.set_best(points - 1);
        assert_eq!(session.scene().best, Some(points));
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

    /// Plays today's garden to its end, holding what `buttons` says, and gives the pieces played.
    fn play_today(session: &mut Session, buttons: Buttons) -> u32 {
        let ended = (0..200_000).any(|_| {
            session.advance(TICK, buttons);
            session.is_over()
        });
        assert!(ended, "today's garden has an end");
        session.game().pieces()
    }

    #[test]
    fn todays_garden_is_the_same_for_everyone_and_changes_with_the_day() {
        let date = Date { year: 2026, month: 12, day: 27 };
        let kinds = |date| {
            let session = Session::today(date, spring()).expect("the default rules are valid");
            assert!(session.is_today() && !session.is_over());
            assert_eq!((session.table(), session.blossoms()), (HighScores::TODAY, 4));
            assert_eq!(session.scene().left, Some(TODAY_PAIRS));
            session.game().next_pairs().to_vec()
        };
        assert_eq!(kinds(date), kinds(date));
        assert!((1..28).any(|day| kinds(Date { day, ..date }) != kinds(date)));
    }

    #[test]
    fn a_full_field_ends_todays_garden_and_nothing_moves_any_more() {
        // Given today's garden, When every pair drops in the middle
        let mut session = Session::today(Date { year: 2026, month: 12, day: 27 }, spring()).expect("valid");
        let pieces = play_today(&mut session, Buttons::SOFT_DROP);
        // Then the field fills before the last pair, and the points are those of the whole garden
        assert!(pieces < TODAY_PAIRS, "{pieces}");
        assert_eq!(session.finished_season(), Some(session.game().score()));
        let played = session.played();
        session.advance(TICK * 10, Buttons::NONE);
        assert_eq!((session.played(), session.finished_season()), (played, None));
    }

    #[test]
    fn todays_garden_ends_with_its_last_pair_when_all_is_still() {
        // Given a garden of three pairs
        let mut session = Session::today(Date { year: 2026, month: 12, day: 27 }, spring()).expect("valid");
        let rules = Rules { pairs: 3, ..*session.game().rules() };
        session.game = Game::new(rules, 1).expect("valid");
        // Then it ends after the third, before a fourth comes in
        assert_eq!(play_today(&mut session, Buttons::SOFT_DROP), 3);
        assert_eq!(session.game().phase(), Phase::Sweeping, "the gust has carried it away");
        assert_eq!(session.scene().left, Some(0));
    }
}
