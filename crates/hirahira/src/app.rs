//! The winit app, the same on macOS and in the browser: forwards the keys to the question before
//! quitting, to the menu or to the session, the mouse and the touches to the question or the menu,
//! saves the choices, plays the events and draws every frame. The differences between platforms live
//! in [`crate::platform`].
//!
//! Q asks whether to quit, during the game and in the menu alike (ADR 0026): the game pauses and a
//! small scroll hangs in front of everything. Yes quits by the way of the platform
//! ([`crate::quit`]); no takes everything back to where it was.

use std::sync::Arc;

use hirahira_audio::{Cue, Speaker};
use hirahira_game::{Answer, Exit, Gesture, Menu, Outcome, Question, Session, SettingsStore};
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
use crate::touch::TouchScreen;

/// The music volume while paused: it can be heard, distant, with no sudden silence.
const PAUSED_VOLUME: f32 = 0.25;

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
    let seed = platform::seed();
    let mut store = Store::open();
    let settings = store.load();
    // At startup there is the menu: the game waits paused, and the garden dims while the menu
    // unrolls. It starts in today's real season in the chosen arena (ADR 0022).
    let mut session = Session::new(settings.rules(), seed, Season::on(settings.arena, platform::today()))?;
    session.set_paused(true);
    let event_loop = EventLoop::<Ready>::with_user_event().build()?;
    let app = App {
        session,
        seed,
        keyboard: Keyboard::default(),
        touch: TouchScreen::default(),
        speaker: None,
        menu: Menu::new(settings),
        question: Question::default(),
        paused_before_question: false,
        requested: vec![settings.arena],
        cursor: None,
        store,
        window: None,
        renderer: None,
        proxy: event_loop.create_proxy(),
        last: None,
        focused: true,
        error: None,
    };
    platform::run(event_loop, app)
}

pub(crate) struct App {
    session: Session,
    seed: u32,
    keyboard: Keyboard,
    touch: TouchScreen,
    speaker: Option<Speaker>,
    /// The menu, with the player's choices (ADR 0013).
    menu: Menu,
    /// The question before quitting (ADR 0026).
    question: Question,
    /// The game was already paused when the question was asked: if the answer is no, it stays so.
    paused_before_question: bool,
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
    pub(crate) error: Option<Box<dyn std::error::Error>>,
}

impl App {
    /// The audio starts on the first key: browsers allow it only after a gesture of the player.
    fn start_audio(&mut self) {
        if self.speaker.is_none() {
            // Without audio the game goes on all the same.
            let sound = self.session.season().set().sound;
            self.speaker = Speaker::start(self.seed, sound).inspect_err(|error| platform::report(error)).ok();
            self.apply_audio();
        }
    }

    fn apply_audio(&self) {
        if let Some(speaker) = &self.speaker {
            let settings = self.menu.settings();
            let volume = match (settings.sound, self.session.is_paused()) {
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
        if key == KeyCode::KeyM {
            self.toggle_sound();
            return;
        }
        let Some(press) = keyboard::menu_press(key) else { return };
        let outcome = self.menu.press(press);
        self.menu_outcome(outcome);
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
    /// otherwise the previous one resumes. The new game starts in today's real season; if the
    /// arena is new its paintings are requested, and the music moves to its season.
    fn leave_menu(&mut self, exit: Exit) {
        if exit == Exit::NewGame {
            let settings = self.menu.settings();
            let start = Season::on(settings.arena, platform::today());
            match Session::new(settings.rules(), platform::seed(), start) {
                Ok(session) => {
                    let sound = session.season().set().sound;
                    if let Some(speaker) = &self.speaker
                        && sound != self.session.season().set().sound
                    {
                        speaker.cue(Cue::Season(sound));
                    }
                    self.session = session;
                }
                Err(error) => platform::report(&error),
            }
            if !self.requested.contains(&settings.arena) {
                self.requested.push(settings.arena);
                platform::request_paintings(&self.proxy, start);
            }
        }
        self.session.set_paused(false);
        self.keyboard.release_all();
        self.apply_audio();
    }

    /// Q: the game pauses and the question is asked, in front of the game or of the menu.
    fn ask_quit(&mut self) {
        self.paused_before_question = self.session.is_paused();
        self.question.ask();
        self.set_paused(true);
    }

    /// A key pressed while the question is asked: Y, Q again, or Enter on "Yes" quit; N, Esc, or
    /// Enter on "No" stay. The arrows move the marker; M switches the sound on or off here too.
    fn question_key(&mut self, event_loop: &ActiveEventLoop, key: KeyCode) {
        if key == KeyCode::KeyM {
            self.toggle_sound();
            return;
        }
        let answer = match keyboard::answer(key) {
            Some(answer) => self.question.answer(answer),
            None => keyboard::menu_press(key).and_then(|press| self.question.press(press)),
        };
        self.answered(event_loop, answer);
    }

    /// What to do after an answer: yes quits; no goes back to the menu, or to the game as it was,
    /// paused only if it already was.
    fn answered(&mut self, event_loop: &ActiveEventLoop, answer: Option<Answer>) {
        match answer {
            Some(Answer::Yes) => match platform::WAY_OUT {
                WayOut::Close => event_loop.exit(),
                WayOut::Visit(address) => platform::visit(address),
            },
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
        let size = self.window.as_ref()?.inner_size();
        #[allow(clippy::cast_possible_truncation, reason = "windows fit comfortably in an f32")]
        let (x, y) = (position.x as f32, position.y as f32);
        Some(hirahira_render::paper_point(&Layout::new(size.width, size.height), self.menu.sheet(), x, y))
    }

    /// The point of the paper of the question under the pixel `position` of the window, in cells
    /// from its centre.
    fn question_point(&self, position: PhysicalPosition<f64>) -> Option<(f32, f32)> {
        let size = self.window.as_ref()?.inner_size();
        #[allow(clippy::cast_possible_truncation, reason = "windows fit comfortably in an f32")]
        let (x, y) = (position.x as f32, position.y as f32);
        Some(hirahira_render::question_point(&Layout::new(size.width, size.height), x, y))
    }

    /// The mouse has moved: with the question asked, or the menu open, the row under the pointer
    /// becomes the chosen one. During a game the mouse does nothing.
    fn cursor_moved(&mut self, position: PhysicalPosition<f64>) {
        self.cursor = Some(position);
        if self.question.is_open() {
            if let Some((x, y)) = self.question_point(position) {
                self.question.hover(x, y);
            }
        } else if self.menu.is_open()
            && let Some((x, y)) = self.paper_point(position)
        {
            self.menu.hover(x, y);
        }
    }

    /// A left-button click: in the question or in the menu it does what a tap at the same point
    /// does. It is also the gesture that lets the browser start the audio.
    fn click(&mut self, event_loop: &ActiveEventLoop) {
        self.start_audio();
        if self.question.is_open() {
            let answer = self.cursor.and_then(|position| self.question_point(position));
            let answer = answer.and_then(|(x, y)| self.question.tap(x, y));
            self.answered(event_loop, answer);
        } else if self.menu.is_open()
            && let Some((x, y)) = self.cursor.and_then(|position| self.paper_point(position))
        {
            let outcome = self.menu.tap(x, y);
            self.menu_outcome(outcome);
        }
    }

    /// A finger on the screen (ADR 0019, ADR 0020). With the question asked the taps answer it, and
    /// with the menu open they go to the menu, at the point where the finger was lifted. Otherwise,
    /// while paused a tap resumes, and during a game the gestures press the buttons.
    fn touch(&mut self, event_loop: &ActiveEventLoop, touch: &Touch) {
        let Some(window) = &self.window else { return };
        let size = window.inner_size();
        let gestures = self.touch.recognise(touch, size, window.scale_factor());
        // The audio starts when the finger is lifted: for browsers that is the gesture that allows it.
        if touch.phase == TouchPhase::Ended {
            self.start_audio();
        }
        for gesture in gestures {
            if self.question.is_open() {
                if gesture == Gesture::Tap {
                    let answer = self.question_point(touch.location);
                    let answer = answer.and_then(|(x, y)| self.question.tap(x, y));
                    self.answered(event_loop, answer);
                }
            } else if self.menu.is_open() {
                if gesture == Gesture::Tap
                    && let Some((x, y)) = self.paper_point(touch.location)
                {
                    let outcome = self.menu.tap(x, y);
                    self.menu_outcome(outcome);
                }
            } else if !self.session.is_paused() {
                self.touch.play(gesture);
            } else if matches!(gesture, Gesture::Tap | Gesture::TwoFingerTap) {
                self.set_paused(false);
            }
        }
    }

    /// A finger held still for long opens the menu, like Esc: during a game the two-finger tap
    /// rotates backwards, so the menu needs a gesture the game does not use (ADR 0020).
    fn hold(&mut self) {
        if self.touch.hold() && !self.menu.is_open() && !self.question.is_open() {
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

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: Box<dyn std::error::Error>) {
        platform::halt(error.as_ref());
        self.error = Some(error);
        event_loop.exit();
    }

    fn frame(&mut self) {
        let now = Instant::now();
        let elapsed = self.last.map_or_else(Default::default, |last| now - last);
        self.last = Some(now);
        // Out of focus the game stops: it is a relaxing game. While paused the session stops it.
        self.menu.advance(elapsed);
        self.question.advance(elapsed);
        self.hold();
        if self.focused {
            // While paused, wherever the pause comes from, the gestures hold nothing for the resume.
            if self.session.is_paused() {
                self.touch.release();
            }
            // The gestures press for one tick at a time: they are asked for on every tick (ADR 0019).
            let (keyboard, touch) = (self.keyboard.buttons(), &mut self.touch);
            self.session.advance_with(elapsed, || keyboard.with(touch.tick()));
            if let Some(speaker) = &self.speaker {
                // After a season change the session already shows the new one.
                let sound = self.session.season().set().sound;
                self.session
                    .events()
                    .iter()
                    .filter_map(|event| Cue::from_event(*event, sound))
                    .for_each(|cue| speaker.cue(cue));
            }
        }
        if let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) {
            window.pre_present_notify();
            let scrolls = (self.menu.view(), self.question.view());
            renderer.render_with(&self.session.scene(), (scrolls.0.as_ref(), scrolls.1.as_ref()), elapsed);
            window.request_redraw();
        }
    }
}

impl ApplicationHandler<Ready> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        match event_loop.create_window(platform::window_attributes()) {
            Ok(window) => {
                let window = Arc::new(window);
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

    fn user_event(&mut self, event_loop: &ActiveEventLoop, ready: Ready) {
        match ready {
            Ready::Renderer(Ok(mut renderer)) => {
                if let Some(window) = &self.window {
                    let size = window.inner_size();
                    renderer.resize(size.width, size.height);
                    window.request_redraw();
                }
                self.renderer = Some(*renderer);
            }
            Ready::Renderer(Err(error)) => self.fail(event_loop, error.into()),
            Ready::Background(season, painting) => {
                // The backgrounds are downloaded after the drawing is ready: the drawing is already there.
                if let Some(renderer) = &mut self.renderer {
                    renderer.hang(season, painting);
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                self.keyboard.release_all();
                self.touch.forget();
            }
            // When the page goes to the background, or the window is hidden, the game stops.
            WindowEvent::Occluded(true) => self.set_paused(true),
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
                if pressed {
                    self.start_audio();
                }
                if self.question.is_open() {
                    if pressed {
                        self.question_key(event_loop, key);
                    }
                    return;
                }
                // Q asks the same question in the menu and during the game.
                if pressed && key == keyboard::QUIT {
                    return self.ask_quit();
                }
                if self.menu.is_open() {
                    if pressed {
                        self.menu_key(key);
                    }
                    return;
                }
                if pressed {
                    match key {
                        KeyCode::Escape => return self.open_menu(),
                        KeyCode::KeyM => return self.toggle_sound(),
                        KeyCode::KeyP => {
                            // Held keys must not start again by themselves on resume.
                            self.session.set_paused(!self.session.is_paused());
                            self.keyboard.release_all();
                            return self.apply_audio();
                        }
                        _ => {}
                    }
                }
                if !self.session.is_paused() {
                    self.keyboard.set(key, pressed);
                }
            }
            WindowEvent::RedrawRequested => self.frame(),
            _ => {}
        }
    }
}
