//! L'app con winit, la stessa su macOS e nel browser: inoltra i tasti al menu o alla sessione, il
//! mouse e i tocchi al menu, salva le scelte, suona gli eventi e disegna a ogni frame. Le differenze tra piattaforme stanno
//! in [`crate::platform`].

use std::sync::Arc;

use hirahira_audio::{Cue, Speaker};
use hirahira_game::{Exit, Gesture, Menu, Outcome, Session, SettingsStore};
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
use crate::touch::TouchScreen;

/// Il volume della musica in pausa: si sente, lontana, senza silenzio di colpo.
const PAUSED_VOLUME: f32 = 0.25;

/// Ciò che arriva al ciclo degli eventi quando è pronto.
pub(crate) enum Ready {
    /// Il disegno è pronto, o non si può fare. In una scatola, perché è molto più grande di un
    /// dipinto.
    Renderer(Result<Box<Renderer>, hirahira_render::Error>),
    /// È arrivato il dipinto dello sfondo di una stagione (ADR 0017).
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(dead_code, reason = "su macOS gli sfondi sono già appesi quando arriva il disegno")
    )]
    Background(Season, Painting),
}

/// Apre la finestra e gioca finché non viene chiusa.
pub(crate) fn run() -> Result<(), Box<dyn std::error::Error>> {
    let seed = platform::seed();
    let mut store = Store::open();
    let settings = store.load();
    // All'avvio c'è il menu: la partita aspetta in pausa, e il giardino si spegne mentre il menu si
    // srotola. Comincia nella stagione vera di oggi nell'arena scelta (ADR 0022).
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
    /// Il menu, con le scelte del giocatore (ADR 0013).
    menu: Menu,
    /// Le arene di cui si sono già chiesti i dipinti.
    requested: Vec<usize>,
    /// Dove sta il puntatore del mouse nella finestra, in pixel, se è sopra.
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
    /// L'audio parte al primo tasto: i browser lo permettono solo dopo un gesto del giocatore.
    fn start_audio(&mut self) {
        if self.speaker.is_none() {
            // Senza audio si gioca lo stesso.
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
                // In pausa la musica resta, lontana.
                (true, true) => PAUSED_VOLUME,
                (true, false) => 1.0,
            };
            speaker.set_volume(volume);
            speaker.set_ambience(settings.ambience);
        }
    }

    /// Apre il menu: la partita va in pausa.
    fn open_menu(&mut self) {
        self.menu.open();
        self.session.set_paused(true);
        self.keyboard.release_all();
        self.apply_audio();
    }

    /// Un tasto premuto con il menu aperto: le scelte cambiate si ricordano subito. M accende o
    /// spegne il suono anche qui.
    fn menu_key(&mut self, key: KeyCode) {
        if key == KeyCode::KeyM {
            self.toggle_sound();
            return;
        }
        let Some(press) = keyboard::menu_press(key) else { return };
        let outcome = self.menu.press(press);
        self.menu_outcome(outcome);
    }

    /// Che cosa fare dopo un tasto o un tocco nel menu.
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

    /// Il menu si è chiuso: comincia una partita nuova se le scelte hanno cambiato le regole o
    /// l'arena, altrimenti riprende quella di prima. La partita nuova comincia nella stagione vera
    /// di oggi; se l'arena è nuova se ne chiedono i dipinti, e la musica passa alla sua stagione.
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

    /// La scorciatoia M: il suono si accende o si spegne, e si ricorda.
    fn toggle_sound(&mut self) {
        let settings = self.menu.toggle_sound();
        self.store.save(settings);
        self.apply_audio();
    }

    /// Il punto della carta del menu sotto il pixel `position` della finestra, in celle dal suo
    /// centro.
    fn paper_point(&self, position: PhysicalPosition<f64>) -> Option<(f32, f32)> {
        let size = self.window.as_ref()?.inner_size();
        #[allow(clippy::cast_possible_truncation, reason = "le finestre stanno comode in un f32")]
        let (x, y) = (position.x as f32, position.y as f32);
        Some(hirahira_render::paper_point(&Layout::new(size.width, size.height), self.menu.sheet(), x, y))
    }

    /// Il mouse si è mosso: con il menu aperto la riga sotto il puntatore diventa quella scelta.
    /// In partita il mouse non fa niente.
    fn cursor_moved(&mut self, position: PhysicalPosition<f64>) {
        self.cursor = Some(position);
        if self.menu.is_open()
            && let Some((x, y)) = self.paper_point(position)
        {
            self.menu.hover(x, y);
        }
    }

    /// Un clic con il tasto sinistro: nel menu fa ciò che fa un tocco nello stesso punto. È anche
    /// il gesto che permette al browser di far partire l'audio.
    fn click(&mut self) {
        self.start_audio();
        if self.menu.is_open()
            && let Some((x, y)) = self.cursor.and_then(|position| self.paper_point(position))
        {
            let outcome = self.menu.tap(x, y);
            self.menu_outcome(outcome);
        }
    }

    /// Un dito sullo schermo (ADR 0019, ADR 0020). Con il menu aperto i tocchi vanno al menu, nel
    /// punto dove si è alzato il dito. Se no, in pausa un tocco fa riprendere, e in partita i gesti
    /// premono i pulsanti.
    fn touch(&mut self, touch: &Touch) {
        let Some(window) = &self.window else { return };
        let size = window.inner_size();
        let gestures = self.touch.recognise(touch, size, window.scale_factor());
        // L'audio parte quando il dito si alza: per i browser è quello il gesto che lo permette.
        if touch.phase == TouchPhase::Ended {
            self.start_audio();
        }
        for gesture in gestures {
            if self.menu.is_open() {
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

    /// Un dito tenuto fermo a lungo apre il menu, come Esc: in partita il tocco con due dita
    /// gira all'indietro, quindi per il menu serve un gesto che la partita non usa (ADR 0020).
    fn hold(&mut self) {
        if self.touch.hold() && !self.menu.is_open() {
            self.open_menu();
            self.touch.release();
        }
    }

    /// Mette in pausa o fa riprendere, lasciando i tasti e i gesti tenuti.
    fn set_paused(&mut self, paused: bool) {
        self.session.set_paused(paused);
        self.keyboard.release_all();
        self.touch.release();
        self.apply_audio();
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: Box<dyn std::error::Error>) {
        platform::report(error.as_ref());
        self.error = Some(error);
        event_loop.exit();
    }

    fn frame(&mut self) {
        let now = Instant::now();
        let elapsed = self.last.map_or_else(Default::default, |last| now - last);
        self.last = Some(now);
        // Fuori fuoco la partita si ferma: è un gioco rilassante. In pausa la ferma la sessione.
        self.menu.advance(elapsed);
        self.hold();
        if self.focused {
            // In pausa, da qualunque parte venga, i gesti non tengono niente per la ripresa.
            if self.session.is_paused() {
                self.touch.release();
            }
            // I gesti premono per un tick alla volta: si chiedono a ogni tick (ADR 0019).
            let (keyboard, touch) = (self.keyboard.buttons(), &mut self.touch);
            self.session.advance_with(elapsed, || keyboard.with(touch.tick()));
            if let Some(speaker) = &self.speaker {
                // Dopo un cambio di stagione la sessione mostra già quella nuova.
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
            renderer.render_with(&self.session.scene(), self.menu.view().as_ref(), elapsed);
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
                // Gli sfondi si scaricano dopo che il disegno è pronto: il disegno c'è già.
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
            // Quando la pagina va in background, o la finestra è nascosta, la partita si ferma.
            WindowEvent::Occluded(true) => self.set_paused(true),
            WindowEvent::Touch(touch) => self.touch(&touch),
            WindowEvent::CursorMoved { position, .. } => self.cursor_moved(position),
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                self.click();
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
                            // I tasti tenuti non devono ripartire da soli alla ripresa.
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
