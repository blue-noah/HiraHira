//! The winit app, the same on macOS and in the browser: forwards the keys to the question before
//! quitting, to the menu, to the title screen or to the session, the mouse and the touches to the
//! question, the menu or the title screen, saves the choices, plays the events and draws every
//! frame. The differences between platforms live in [`crate::platform`].
//!
//! The game opens on the title screen, the pond (ADR 0028): Play starts the game, Settings unrolls
//! the menu in front of the pond and Quit asks the question before quitting, like Q. The session
//! waits paused, and still, until the pond has faded into the garden.
//!
//! Q asks whether to quit, during the game and in the menu alike (ADR 0026): the game pauses and a
//! small scroll hangs in front of everything. Yes quits by the way of the platform
//! ([`crate::quit`]); no takes everything back to where it was.
//!
//! The high scores (ADR 0027): when the field fills and the season enters the table for its
//! blossoms, the game pauses before the sweep and the scroll of the scores unrolls for the
//! initials; once they are written, Enter rolls it up and the sweep goes on. On the pond the
//! Scores petal unrolls the same scroll to read the tables. They are saved beside the settings,
//! and the best of the current table is the "HI" beside the score.
//!
//! Today's garden (ADR 0040): the Today petal starts it. When it ends, the scroll takes the initials
//! or just shows the table of the day, and then the pond comes back.
//!
//! The anonymous statistics (ADR 0034): the frames of the game in play are tallied, and its coarse
//! summary is reported when it changes and when the game ends, with a new game, with Yes to the
//! question or when the app closes. In the browser the page receives it and sends it; the desktop
//! app sends the end of the game only if the player has turned the statistics on in the menu.

use std::sync::Arc;

use hirahira_audio::{Cue, Place, Speaker};
use hirahira_controls::Action;
use hirahira_core::{Event, RulesError};
use hirahira_game::{
    Answer, Back, Choice, Exit, Gesture, HighScores, Hint, Menu, Outcome, PauseSign, Press, Question, Resume,
    Row, Scores, ScoresOutcome, ScoresStore, Session, SettingsStore, Sprite, Stage, Title,
};
use hirahira_garden::Season;
use hirahira_render::{Layout, Painting, Renderer};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, Touch, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::keyboard::{self, Keyboard};
use crate::platform::{self, Instant, Store};
use crate::quit::WayOut;
use crate::statistics::Tally;
use crate::telemetry::{self, Pace, State};
use crate::touch::{self, TouchScreen};

/// The music volume while paused: it can be heard, distant, with no sudden silence.
const PAUSED_VOLUME: f32 = 0.25;

/// How many times the drawing starts again on a new GPU before the game gives up.
const MOST_LOSSES: u8 = 3;

/// What reaches the event loop when it is ready.
pub(crate) enum Ready {
    /// The drawing is ready, or cannot be done. In a box, because it is much larger than a
    /// painting.
    Renderer(Result<Box<Renderer>, hirahira_render::Error>),
    /// The background painting of a season has arrived (ADR 0017).
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(dead_code, reason = "on macOS the backgrounds are already hung when the drawing arrives")
    )]
    Background(Season, Painting),
}

/// Opens the window and plays until it is closed.
pub(crate) fn run() -> Result<(), Box<dyn std::error::Error>> {
    telemetry::start();
    let seed = platform::seed();
    let mut store = Store::open();
    let settings = store.load();
    // At startup there is the title screen: the game waits paused behind the pond (ADR 0028). It
    // starts in today's real season in the chosen arena (ADR 0022).
    let mut session = Session::new(settings.rules(), seed, Season::on(settings.arena, platform::today()))?;
    session.set_paused(true);
    // A damaged file gives what it can, or empty tables: it never stops the game (ADR 0027).
    let mut scores = Scores::new(store.load_scores());
    scores.turn_to(platform::today());
    session.set_best(scores.best(session.blossoms()));
    let event_loop = EventLoop::<Ready>::with_user_event().build()?;
    // Only the desktop app asks before sending statistics: it has the menu row (ADR 0034).
    let menu = if platform::ASKS_FOR_STATISTICS {
        Menu::closed(settings).with_statistics()
    } else {
        Menu::closed(settings)
    };
    let app = App {
        session,
        seed,
        keyboard: Keyboard::default(),
        touch: TouchScreen::default(),
        speaker: None,
        menu,
        tally: Tally::default(),
        pace: Pace::default(),
        state: State::default(),
        // The pond follows the window from the first frame.
        title: pond(Stage::WIDE),
        question: Question::default(),
        paused_before_question: false,
        pause_sign: PauseSign::default(),
        // A phone has a finger from the start; elsewhere a touch says so.
        resume_by: if platform::ON_A_PHONE {
            Resume::Tap
        } else {
            Resume::Key(keyboard::label(Action::Pause))
        },
        scores,
        held_gust: false,
        requested: vec![settings.arena],
        cursor: None,
        store,
        window: None,
        renderer: None,
        proxy: event_loop.create_proxy(),
        last: None,
        focused: true,
        hidden: false,
        losses: 0,
        sprites: Vec::new(),
        error: None,
    };
    platform::run(event_loop, app)
}

/// The title screen: without the petal of Quit where the game cannot close itself.
fn pond(stage: Stage) -> Title {
    let title = Title::new(stage);
    if platform::CAN_QUIT { title } else { title.without_quit() }
}

/// The window as a pond, inside its insets.
fn stage(window: &Window) -> Stage {
    let size = platform::canvas(window);
    Stage::new(size.width, size.height).within(platform::insets(window))
}

/// Where the field, the panel and the scrolls sit in `window`, inside its insets.
fn layout(window: &Window) -> Layout {
    let size = platform::canvas(window);
    Layout::within(size.width, size.height, platform::insets(window))
}

#[expect(clippy::struct_excessive_bools, reason = "facts that do not depend on one another")]
pub(crate) struct App {
    session: Session,
    seed: u32,
    keyboard: Keyboard,
    touch: TouchScreen,
    speaker: Option<Speaker>,
    /// The menu, with the player's choices (ADR 0013).
    menu: Menu,
    /// The tally of the game in progress for the anonymous statistics (ADR 0034).
    tally: Tally,
    /// The frames of the game in play, for the telemetry.
    pace: Pace,
    /// What the keys can change, as the telemetry last told it.
    state: State,
    /// The title screen, the pond, until the game starts (ADR 0028).
    title: Title,
    /// The question before quitting (ADR 0026).
    question: Question,
    /// The game was already paused when the question was asked: if the answer is no, it stays so.
    paused_before_question: bool,
    /// The sign that says how to resume, while the game is paused.
    pause_sign: PauseSign,
    /// How the sign says to resume: with the key, or with a tap if the player last used a finger.
    resume_by: Resume,
    /// The scroll of the high scores, with the tables (ADR 0027).
    scores: Scores,
    /// The gust of the sweep waits with it, while the initials are typed.
    held_gust: bool,
    /// The arenas whose paintings have already been requested.
    requested: Vec<usize>,
    /// Where the mouse pointer is in the window, in pixels, if it is over it.
    cursor: Option<PhysicalPosition<f64>>,
    store: Store,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    proxy: EventLoopProxy<Ready>,
    last: Option<Instant>,
    focused: bool,
    /// Nobody sees the window, covered or minimised: no more frames are asked for.
    hidden: bool,
    /// How many times the GPU has gone away.
    losses: u8,
    /// The sprites of the last frame drawn: the next scene is drawn in their room.
    sprites: Vec<Sprite>,
    pub(crate) error: Option<Box<dyn std::error::Error>>,
}

impl App {
    /// The audio starts on the first key: browsers allow it only after a gesture of the player. On
    /// the title screen it starts with the pond (ADR 0029).
    fn start_audio(&mut self) {
        if self.speaker.is_none() {
            // Without audio the game goes on all the same.
            let sound = self.session.season().set().sound;
            let place =
                if self.title.is_shown() && !self.title.is_leaving() { Place::Pond } else { Place::Garden };
            self.speaker =
                Speaker::start(self.seed, sound, place).inspect_err(|error| platform::report(error)).ok();
            telemetry::mark("sound", &[("playing", &self.speaker.is_some())]);
            self.apply_audio();
        }
    }

    fn apply_audio(&self) {
        if let Some(speaker) = &self.speaker {
            let settings = self.menu.settings();
            // The pond is not a pause: its sounds are quiet by themselves. Nor are the initials:
            // the music and their light sounds are heard as in play.
            let paused = self.session.is_paused() && !self.title.is_shown() && !self.scores.is_open();
            let volume = match (settings.sound, paused) {
                (false, _) => 0.0,
                // While paused the music stays, distant.
                (true, true) => PAUSED_VOLUME,
                (true, false) => 1.0,
            };
            speaker.set_volume(volume);
            speaker.set_ambience(settings.ambience);
        }
    }

    /// Opens the menu: the game pauses.
    fn open_menu(&mut self) {
        self.menu.open();
        self.session.set_paused(true);
        self.keyboard.release_all();
        self.apply_audio();
    }

    /// A key pressed with the menu open: changed choices are remembered at once. M switches the
    /// sound on or off here too.
    fn menu_key(&mut self, key: KeyCode) {
        if keyboard::does(key, Action::Sound) {
            self.toggle_sound();
            return;
        }
        if let Some(press) = keyboard::menu_press(key) {
            self.menu_pressed(press);
        }
    }

    /// What a key of the menu does, or a finger outside the paper, which counts as Esc.
    fn menu_pressed(&mut self, press: Press) {
        let outcome = self.menu.press(press);
        // From the title screen Esc goes back to the pond; the "Play" row starts the game.
        if let (Outcome::Close(exit), Press::Back) = (outcome, press)
            && self.title.is_shown()
        {
            self.new_game_if(exit);
            self.title.back();
            self.keyboard.release_all();
            return;
        }
        self.menu_outcome(outcome);
    }

    /// A key pressed on the title screen: the arrows choose a petal, Enter or Space confirm it. M
    /// switches the sound on or off here too; Esc and P do nothing, there is no game to pause.
    fn title_key(&mut self, key: KeyCode) {
        if keyboard::does(key, Action::Sound) {
            self.toggle_sound();
            return;
        }
        if let Some(choice) = keyboard::menu_press(key).and_then(|press| self.title.press(press)) {
            self.chosen(choice);
        }
    }

    /// What to do after a petal of the title screen has been confirmed: Play has already started
    /// the transition into the game, Settings unrolls the menu on its first row in front of the
    /// pond, Scores the tables of the high scores on the table of the blossoms in play, Today puts
    /// today's garden behind the pond that fades (ADR 0040), and Quit
    /// asks the question before quitting, like Q.
    fn chosen(&mut self, choice: Choice) {
        match choice {
            Choice::Play => {}
            Choice::Today => {
                let today = platform::today();
                self.meet_scores();
                self.scores.turn_to(today);
                self.start(Session::today(today, self.season_today()));
            }
            Choice::Settings => {
                self.menu.open_on(Row::Blossoms);
                self.keyboard.release_all();
            }
            Choice::Scores => {
                self.meet_scores();
                self.scores.turn_to(platform::today());
                self.scores.browse(self.session.table());
                self.keyboard.release_all();
            }
            Choice::Quit => self.ask_quit(),
        }
    }

    /// A key pressed with the scroll of the scores open: the arrows, Enter and Esc as the scroll
    /// says (ADR 0027). M switches the sound on or off here too.
    fn scores_key(&mut self, key: KeyCode) {
        if keyboard::does(key, Action::Sound) {
            self.toggle_sound();
            return;
        }
        if let Some(press) = keyboard::menu_press(key) {
            let outcome = self.scores.press(press);
            self.scores_outcome(outcome);
        }
    }

    /// What to do after a key or a tap on the scroll of the scores: written initials are saved at
    /// once and give the new "HI"; when it rolls up, the pond listens again, or the game resumes
    /// and the sweep, with its gust, goes on.
    fn scores_outcome(&mut self, outcome: ScoresOutcome) {
        match outcome {
            ScoresOutcome::Nothing => {}
            ScoresOutcome::Written => self.save_scores(),
            ScoresOutcome::Closed(Back::Pond) => {
                self.title.back();
                self.keyboard.release_all();
            }
            ScoresOutcome::Closed(Back::Game) if self.session.is_over() => self.back_to_pond(),
            ScoresOutcome::Closed(Back::Game) => {
                self.set_paused(false);
                if std::mem::take(&mut self.held_gust)
                    && let Some(speaker) = &self.speaker
                {
                    speaker.cue(Cue::Gust);
                }
            }
        }
    }

    /// The window is hidden, or seen again.
    fn occluded(&mut self, occluded: bool) {
        // Elsewhere the system itself asks for no frames then.
        self.hidden = occluded && cfg!(target_os = "macos");
        if occluded {
            self.set_paused(true);
            self.save_draft();
        } else if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// The game may not come back from the background: the points of a season whose initials are being
    /// typed are saved with the letters as they are, and the player finds the scroll as it was.
    fn save_draft(&mut self) {
        if self.scores.draft().is_some() {
            self.meet_scores();
        }
        if let Some(tables) = self.scores.draft() {
            self.store.save_scores(&tables);
            self.scores.kept(self.store.load_scores());
        }
    }

    /// Another tab may have written in the tables since they were read: its rows enter them, and the
    /// "HI" follows.
    fn meet_scores(&mut self) {
        self.scores.meet(self.store.load_scores());
        self.session.set_best(self.scores.best(self.session.table()));
    }

    /// The GPU has gone: a new drawing is prepared on the one there is now, with its paintings, and
    /// the game waits paused. If the GPUs keep going, the game stops and says why.
    fn draw_again(&mut self, event_loop: &ActiveEventLoop, why: Box<dyn std::error::Error>) {
        self.renderer = None;
        self.losses += 1;
        if self.losses > MOST_LOSSES {
            return self.fail(event_loop, why);
        }
        platform::report(why.as_ref());
        self.set_paused(true);
        if let Some(window) = &self.window {
            self.requested = vec![self.menu.settings().arena];
            platform::prepare_renderer(window.clone(), &self.proxy, self.session.season());
        }
    }

    /// The tables have changed: they are saved, and the "HI" follows them.
    fn save_scores(&mut self) {
        self.meet_scores();
        self.store.save_scores(self.scores.tables());
        self.scores.kept(self.store.load_scores());
    }

    /// The point of the paper of the scores under the pixel `position` of the window, in cells from
    /// its centre.
    fn scores_point(&self, position: PhysicalPosition<f64>) -> Option<(f32, f32)> {
        #[allow(clippy::cast_possible_truncation, reason = "windows fit comfortably in an f32")]
        let (x, y) = (position.x as f32, position.y as f32);
        Some(hirahira_render::scores_point(&self.layout()?, x, y))
    }

    /// The point of the pond under the pixel `position` of the window.
    fn pond_point(&self, position: PhysicalPosition<f64>) -> Option<(f32, f32)> {
        #[allow(clippy::cast_possible_truncation, reason = "windows fit comfortably in an f32")]
        let (x, y) = (position.x as f32, position.y as f32);
        Some(stage(self.window.as_ref()?).point(x, y))
    }

    /// What to do after a key or a tap in the menu.
    fn menu_outcome(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Nothing => {}
            Outcome::Changed(settings) => {
                self.store.save(settings);
                self.apply_audio();
            }
            Outcome::Close(exit) => self.leave_menu(exit),
        }
    }

    /// The menu has closed: a new game starts if the choices changed the rules or the arena,
    /// otherwise the previous one resumes. In front of the title screen the closing menu starts
    /// the game: the pond fades into the garden first. Today's garden has rules of its own (ADR 0040),
    /// so it goes on: the choices are for the endless game that comes after it.
    fn leave_menu(&mut self, exit: Exit) {
        if self.title.is_shown() || !self.session.is_today() {
            self.new_game_if(exit);
        }
        if self.title.is_shown() {
            self.title.leave();
            self.keyboard.release_all();
            return;
        }
        self.session.set_paused(false);
        self.keyboard.release_all();
        self.apply_audio();
    }

    /// A new game, paused, if the menu closed with choices that changed the rules or the arena. It
    /// starts in today's real season; if the arena is new its paintings are requested, and the
    /// music moves to its season.
    fn new_game_if(&mut self, exit: Exit) {
        if exit == Exit::NewGame {
            self.start_endless();
        }
    }

    /// Today's real season in the chosen arena (ADR 0022).
    fn season_today(&self) -> Season {
        Season::on(self.menu.settings().arena, platform::today())
    }

    /// A new endless game with the player's settings, paused.
    fn start_endless(&mut self) {
        let rules = self.menu.settings().rules();
        self.start(Session::new(rules, platform::seed(), self.season_today()));
    }

    /// The game in progress ends and `session` takes its place, paused: the music moves to its
    /// season, and if its arena is new its paintings are requested.
    fn start(&mut self, session: Result<Session, RulesError>) {
        self.report_play(true);
        self.tally.next_game();
        match session {
            Ok(session) => {
                let sound = session.season().set().sound;
                if let Some(speaker) = &self.speaker
                    && sound != self.session.season().set().sound
                {
                    speaker.cue(Cue::Season(sound));
                }
                self.session = session;
                self.session.set_paused(true);
                self.session.set_best(self.scores.best(self.session.table()));
            }
            Err(error) => platform::report(&error),
        }
        let arena = self.menu.settings().arena;
        if !self.requested.contains(&arena) {
            self.requested.push(arena);
            platform::request_paintings(&self.proxy, self.season_today());
        }
    }

    /// Today's garden has ended (ADR 0040): the pond comes back, with its sounds, and an endless
    /// game waits behind it.
    fn back_to_pond(&mut self) {
        self.start_endless();
        self.title = pond(self.title.stage());
        self.set_paused(true);
        if let Some(speaker) = &self.speaker {
            speaker.cue(Cue::Return(self.session.season().set().sound));
        }
        self.apply_audio();
    }

    /// Q: the game pauses and the question is asked, in front of the game or of the menu.
    fn ask_quit(&mut self) {
        if !platform::CAN_QUIT {
            return;
        }
        self.paused_before_question = self.session.is_paused();
        self.question.ask();
        self.set_paused(true);
    }

    /// A key pressed while the question is asked: Y, Q again, or Enter on "Yes" quit; N, Esc, or
    /// Enter on "No" stay. The arrows move the marker; M switches the sound on or off here too.
    fn question_key(&mut self, event_loop: &ActiveEventLoop, key: KeyCode) {
        if keyboard::does(key, Action::Sound) {
            self.toggle_sound();
            return;
        }
        let answer = match keyboard::answer(key) {
            Some(answer) => self.question.answer(answer),
            None => keyboard::menu_press(key).and_then(|press| self.question.press(press)),
        };
        self.answered(event_loop, answer);
    }

    /// What to do after an answer: yes quits, keeping a season whose initials were being typed
    /// with the letters as they are; no goes back to the menu, or to the scores, or to the game as
    /// it was, paused only if it already was.
    fn answered(&mut self, event_loop: &ActiveEventLoop, answer: Option<Answer>) {
        match answer {
            Some(Answer::Yes) => {
                if self.scores.write_now() {
                    self.save_scores();
                }
                self.report_play(true);
                match platform::WAY_OUT {
                    WayOut::Close => event_loop.exit(),
                    WayOut::Visit(address) => platform::visit(address),
                }
            }
            Some(Answer::No) if !self.menu.is_open() => self.set_paused(self.paused_before_question),
            Some(Answer::No) | None => {}
        }
    }

    /// The M shortcut: the sound switches on or off, and it is remembered.
    fn toggle_sound(&mut self) {
        let settings = self.menu.toggle_sound();
        self.store.save(settings);
        self.apply_audio();
    }

    /// The point of the menu paper under the pixel `position` of the window, in cells from its
    /// centre.
    fn paper_point(&self, position: PhysicalPosition<f64>) -> Option<(f32, f32)> {
        #[allow(clippy::cast_possible_truncation, reason = "windows fit comfortably in an f32")]
        let (x, y) = (position.x as f32, position.y as f32);
        Some(hirahira_render::paper_point(&self.layout()?, self.menu.sheet(), x, y))
    }

    /// The point of the paper of the question under the pixel `position` of the window, in cells
    /// from its centre.
    fn question_point(&self, position: PhysicalPosition<f64>) -> Option<(f32, f32)> {
        #[allow(clippy::cast_possible_truncation, reason = "windows fit comfortably in an f32")]
        let (x, y) = (position.x as f32, position.y as f32);
        Some(hirahira_render::question_point(&self.layout()?, x, y))
    }

    /// The mouse has moved: with the question asked, or the menu open, the row under the pointer
    /// becomes the chosen one; on the title screen, the petal under it. During a game the mouse
    /// does nothing.
    fn cursor_moved(&mut self, position: PhysicalPosition<f64>) {
        self.cursor = Some(position);
        if self.question.is_open() {
            if let Some((x, y)) = self.question_point(position) {
                self.question.hover(x, y);
            }
        } else if self.scores.is_open() {
            // The scroll of the scores has no rows to choose with the pointer.
        } else if self.menu.is_open() {
            if let Some((x, y)) = self.paper_point(position) {
                self.menu.hover(x, y);
            }
        } else if let Some((x, y)) = self.pond_point(position) {
            self.title.hover(x, y);
        }
    }

    /// A left-button click: in the question, the scores, the menu or on the pond it does what a
    /// tap at the same point does. It is also the gesture that lets the browser start the audio.
    fn click(&mut self, event_loop: &ActiveEventLoop) {
        self.start_audio();
        self.tap(event_loop, self.cursor);
    }

    /// A tap at `position`, of the mouse or of a finger, on what is in front of the game: it
    /// answers the question, goes on in the scores, chooses in the menu or on the pond. False if
    /// none of them is there, and the tap is the game's.
    fn tap(&mut self, event_loop: &ActiveEventLoop, position: Option<PhysicalPosition<f64>>) -> bool {
        if self.question.is_open() {
            let answer = position.and_then(|position| self.question_point(position));
            let answer = answer.and_then(|(x, y)| self.question.tap(x, y));
            self.answered(event_loop, answer);
        } else if self.scores.is_open() {
            if let Some((x, y)) = position.and_then(|position| self.scores_point(position)) {
                let outcome = self.scores.tap(x, y);
                self.scores_outcome(outcome);
            }
        } else if self.menu.is_open() {
            if let Some((x, y)) = position.and_then(|position| self.paper_point(position)) {
                // Outside the paper there is only the pond to go back to: a finger has no Esc.
                if self.title.is_shown() && !self.menu.sheet().paper().contains(x, y) {
                    self.menu_pressed(Press::Back);
                } else {
                    let outcome = self.menu.tap(x, y);
                    self.menu_outcome(outcome);
                }
            }
        } else if self.title.is_shown() {
            if let Some(choice) = position
                .and_then(|position| self.pond_point(position))
                .and_then(|(x, y)| self.title.tap(x, y))
            {
                self.chosen(choice);
            }
        } else {
            return false;
        }
        true
    }

    /// A finger on the screen (ADR 0019, ADR 0020). The taps go to what is in front of the game, at
    /// the point where the finger was lifted, as a click would ([`App::tap`]); in the scores the
    /// swipes type the initials. Otherwise, while paused a tap resumes, and during a game the
    /// gestures press the buttons.
    fn touch(&mut self, event_loop: &ActiveEventLoop, touch: &Touch) {
        self.resume_by = Resume::Tap;
        let Some(window) = &self.window else { return };
        let gestures = self.touch.recognise(touch, layout(window).cell, window.scale_factor());
        // The audio starts when the finger is lifted: for browsers that is the gesture that allows it.
        if touch.phase == TouchPhase::Ended {
            self.start_audio();
        }
        for gesture in gestures {
            if gesture == Gesture::Tap && self.tap(event_loop, Some(touch.location)) {
                continue;
            }
            if self.scores.is_open() && !self.question.is_open() {
                // Swipes up and down change the letter, sideways they move along.
                if let Some(press) = touch::scores_press(gesture) {
                    let outcome = self.scores.press(press);
                    self.scores_outcome(outcome);
                }
            } else if self.question.is_open() || self.menu.is_open() || self.title.is_shown() {
                // The rest in front of the game takes only taps.
            } else if !self.session.is_paused() {
                telemetry::mark("gesture", &[("is", &format!("{gesture:?}"))]);
                self.touch.play(gesture);
            } else if matches!(gesture, Gesture::Tap | Gesture::TwoFingerTap) {
                self.set_paused(false);
            }
        }
    }

    /// A finger held still for long opens the menu, like Esc: during a game the two-finger tap
    /// rotates backwards, so the menu needs a gesture the game does not use (ADR 0020). On the
    /// title screen the menu is the Settings petal.
    fn hold(&mut self) {
        if self.touch.hold()
            && !self.menu.is_open()
            && !self.question.is_open()
            && !self.scores.is_open()
            && !self.title.is_shown()
        {
            self.open_menu();
            self.touch.release();
        }
    }

    /// Pauses or resumes, releasing the held keys and gestures.
    fn set_paused(&mut self, paused: bool) {
        self.session.set_paused(paused);
        self.keyboard.release_all();
        self.touch.release();
        self.apply_audio();
    }

    /// Reports the game in progress for the anonymous statistics, if there is something new to say
    /// (ADR 0034): to the page in the browser, which sends it; on the desktop only its end, and
    /// only if the player has turned the statistics on.
    fn report_play(&mut self, ended: bool) {
        if let Some(said) = self.tally.report(&self.session, ended) {
            let opted_in = self.menu.settings().statistics;
            platform::report_play(said, opted_in, self.renderer.as_ref(), self.window.as_deref());
        }
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: Box<dyn std::error::Error>) {
        platform::halt(error.as_ref());
        self.error = Some(error);
        event_loop.exit();
    }

    /// Where the field, the panel and the scrolls sit in the window.
    fn layout(&self) -> Option<Layout> {
        self.window.as_deref().map(layout)
    }

    /// How to resume, if the game is paused and nothing else is in front of it.
    fn resume(&self) -> Option<Resume> {
        let covered =
            self.title.is_shown() || self.menu.is_open() || self.scores.is_open() || self.question.is_open();
        (self.session.is_paused() && !covered).then_some(self.resume_by)
    }

    /// Tells the telemetry what the keys have changed.
    fn tell_state(&mut self) {
        if !telemetry::is_on() {
            return;
        }
        let settings = self.menu.settings();
        let chosen = match self.question.chosen() {
            Some(answer) => format!("{answer:?}"),
            None if self.menu.is_open() => format!("{:?}", self.menu.row()),
            None => "none".to_owned(),
        };
        self.state.tell(State {
            held: keyboard::names(self.keyboard.buttons()),
            paused: self.session.is_paused(),
            sound: settings.sound,
            menu: self.menu.is_open(),
            scores: self.scores.is_open(),
            question: self.question.is_open(),
            chosen,
            settings: format!("{settings:?}"),
        });
    }

    fn frame(&mut self) {
        self.tell_state();
        let now = Instant::now();
        let elapsed = self.last.map_or_else(Default::default, |last| now - last);
        self.last = Some(now);
        // Out of focus the game stops: it is a relaxing game. While paused the session stops it.
        self.menu.advance(elapsed);
        self.question.advance(elapsed);
        self.scores.advance(elapsed);
        self.hold();
        if let Some(window) = &self.window {
            self.title.set_stage(stage(window));
        }
        let hint = if self.resume_by == Resume::Tap { Hint::Tap } else { Hint::Keys };
        self.title.say(hint);
        self.scores.say(hint);
        // The pond has faded into the garden: the game starts.
        if self.title.advance(elapsed) {
            telemetry::mark("play", &[]);
            platform::begin();
            if self.question.is_open() {
                // Q was pressed while the pond faded: the game starts if the answer is no.
                self.paused_before_question = false;
            } else {
                self.set_paused(false);
            }
        }
        self.pause_sign.advance(elapsed, self.resume());
        // What happened on the pond sounds, like the events of the game.
        for event in self.title.take_events() {
            if let Some(speaker) = &self.speaker {
                speaker.cue(Cue::from(event));
            }
        }
        // Behind the title screen the game waits still: the garden does not dim, and it shows as
        // it is when the pond fades.
        if self.focused && !self.title.is_shown() {
            // While paused, wherever the pause comes from, the gestures hold nothing for the resume.
            if self.session.is_paused() {
                self.touch.release();
            }
            // The gestures press for one tick at a time: they are asked for on every tick (ADR 0019).
            let (keyboard, touch) = (&mut self.keyboard, &mut self.touch);
            let playing = !self.session.is_paused();
            let season = self.session.season();
            self.session.advance_with(elapsed, || keyboard.tick().with(touch.tick()));
            if self.session.season() != season {
                telemetry::mark("season", &[("name", &self.session.season().set().backdrop.file)]);
            }
            // Only the frames of the game in play count for the frame rate (ADR 0034).
            if playing {
                self.tally.frame(elapsed);
                self.pace.frame(elapsed);
                self.report_play(false);
            }
            // The field has filled: if the season enters its table, the sweep waits for the initials,
            // and its gust with it (ADR 0027).
            let finished = self.session.finished_season();
            if finished.is_some() {
                self.meet_scores();
            }
            let entered =
                finished.is_some_and(|points| self.scores.season_over(self.session.table(), points));
            if entered {
                self.set_paused(true);
            }
            // Today's garden is not swept: its gust, if the field filled, blows at once.
            let held = entered && !self.session.is_over();
            self.held_gust |= held;
            if let Some(speaker) = &self.speaker {
                // After a season change the session already shows the new one.
                let sound = self.session.season().set().sound;
                self.session
                    .events()
                    .iter()
                    .filter(|event| !(held && **event == Event::SeasonOver))
                    .filter_map(|event| Cue::from_event(*event, sound))
                    .for_each(|cue| speaker.cue(cue));
            }
            // A garden that does not enter the table of the day shows it all the same.
            if self.session.is_over() && !self.scores.is_open() {
                self.back_to_pond();
                self.title.show_scores();
                self.scores.browse(HighScores::TODAY);
            }
        }
        // What happened on the scroll of the scores sounds too, lightly.
        for event in self.scores.take_events() {
            if let Some(speaker) = &self.speaker {
                speaker.cue(Cue::from(event));
            }
        }
        if let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) {
            window.pre_present_notify();
            let (pond, scrolls) =
                (self.title.view(), (self.menu.view(), self.scores.view(), self.question.view()));
            let scrolls = (scrolls.0.as_ref(), scrolls.1.as_ref(), scrolls.2.as_ref());
            let mut scene = self.session.scene_with(core::mem::take(&mut self.sprites));
            scene.pause = self.pause_sign.view();
            renderer.render(&scene, pond.as_ref(), scrolls, elapsed);
            self.sprites = scene.sprites;
            self.pace.picture();
            // A window nobody sees has no screen to wait for: its frames would follow one another
            // without a rest.
            if !self.hidden {
                window.request_redraw();
            }
        }
    }
}

impl ApplicationHandler<Ready> for App {
    /// However the app closes, the game in progress has ended (ADR 0034).
    /// The points of a season whose initials were being typed stay (ADR 0027).
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if self.scores.write_now() {
            self.save_scores();
        }
        self.report_play(true);
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        match event_loop.create_window(platform::window_attributes()) {
            Ok(window) => {
                let window = Arc::new(window);
                telemetry::mark("window", &[]);
                let first = self.session.scene().background.season;
                platform::prepare_renderer(window.clone(), &self.proxy, first);
                self.window = Some(window);
                if !platform::AUDIO_NEEDS_GESTURE {
                    self.start_audio();
                }
            }
            Err(error) => self.fail(event_loop, error.into()),
        }
    }

    /// A phone takes the screen away when the player goes to another app: the game waits paused.
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.set_paused(true);
        self.save_draft();
    }

    /// iOS forgets a picture asked for while it draws the one before: there the next is asked for once
    /// the drawing is over.
    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if cfg!(target_os = "ios")
            && let (Some(window), Some(_)) = (&self.window, &self.renderer)
        {
            window.request_redraw();
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, ready: Ready) {
        match ready {
            Ready::Renderer(Ok(mut renderer)) => {
                renderer.report_errors(platform::report);
                if let Some(window) = &self.window {
                    let size = platform::canvas(window);
                    renderer.resize(size.width, size.height, platform::insets(window));
                    window.request_redraw();
                }
                self.renderer = Some(*renderer);
                // The installed app's shortcut opens straight on today's garden (ADR 0052).
                if self.losses == 0
                    && platform::opens_on_today()
                    && let Some(choice) = self.title.go(Choice::Today)
                {
                    self.chosen(choice);
                }
            }
            Ready::Renderer(Err(error)) => self.fail(event_loop, error.into()),
            Ready::Background(season, painting) => {
                // The backgrounds are downloaded after the drawing is ready: the drawing is already there.
                if let Some(renderer) = &mut self.renderer {
                    if let Err(error) = renderer.hang(season, painting) {
                        platform::report(&error);
                        return;
                    }
                    let (name, gpu) = (season.set().backdrop.file, hirahira_render::gpu_bytes());
                    telemetry::mark("painting", &[("name", &name), ("gpu", &gpu)]);
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(_) => {
                if let (Some(renderer), Some(window)) = (&mut self.renderer, &self.window) {
                    let size = platform::canvas(window);
                    renderer.resize(size.width, size.height, platform::insets(window));
                }
            }
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                self.keyboard.release_all();
                self.touch.forget();
            }
            // When the page goes to the background, or the window is hidden, the game stops.
            WindowEvent::Occluded(occluded) => self.occluded(occluded),
            WindowEvent::ModifiersChanged(modifiers) => self.keyboard.modified(modifiers.state()),
            WindowEvent::Touch(touch) => self.touch(event_loop, &touch),
            WindowEvent::CursorMoved { position, .. } => self.cursor_moved(position),
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                self.click(event_loop);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(key) = event.physical_key else { return };
                if event.repeat {
                    return;
                }
                let pressed = event.state.is_pressed();
                if pressed && self.keyboard.is_shortcut() {
                    return;
                }
                self.resume_by = Resume::Key(keyboard::label(Action::Pause));
                if pressed {
                    self.start_audio();
                }
                if self.question.is_open() {
                    if pressed {
                        self.question_key(event_loop, key);
                    }
                    return;
                }
                // Q asks the same question in the menu, over the scores and during the game.
                if pressed && keyboard::does(key, Action::Quit) {
                    return self.ask_quit();
                }
                if self.scores.is_open() {
                    if pressed {
                        self.scores_key(key);
                    }
                    return;
                }
                if self.menu.is_open() {
                    if pressed {
                        self.menu_key(key);
                    }
                    return;
                }
                if self.title.is_shown() {
                    if pressed {
                        self.title_key(key);
                    }
                    return;
                }
                if pressed {
                    if keyboard::does(key, Action::OpenMenu) {
                        return self.open_menu();
                    }
                    if keyboard::does(key, Action::Sound) {
                        return self.toggle_sound();
                    }
                    if keyboard::does(key, Action::Pause) {
                        // Held keys must not start again by themselves on resume.
                        self.session.set_paused(!self.session.is_paused());
                        self.keyboard.release_all();
                        return self.apply_audio();
                    }
                }
                if !self.session.is_paused() {
                    self.keyboard.set(key, pressed);
                }
            }
            WindowEvent::RedrawRequested => {
                if let Some(why) = self.renderer.as_ref().and_then(Renderer::loss) {
                    let why = format!("the GPU went away ({why})");
                    self.draw_again(event_loop, why.into());
                }
                self.frame();
            }
            _ => {}
        }
    }
}
