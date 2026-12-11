//! L'app con winit, la stessa su macOS e nel browser: inoltra i tasti alla sessione, suona gli
//! eventi e disegna a ogni frame. Le differenze tra piattaforme stanno in [`crate::platform`].

use std::sync::Arc;

use hirahira_audio::{Cue, Speaker};
use hirahira_core::Rules;
use hirahira_game::Session;
use hirahira_render::Renderer;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::keyboard::Keyboard;
use crate::platform::{self, Instant};

/// Il disegno è pronto, o non si può fare.
pub(crate) type Ready = Result<Renderer, hirahira_render::Error>;

/// Apre la finestra e gioca finché non viene chiusa.
pub(crate) fn run() -> Result<(), Box<dyn std::error::Error>> {
    let seed = platform::seed();
    let session = Session::new(Rules::default(), seed)?;
    let event_loop = EventLoop::<Ready>::with_user_event().build()?;
    let app = App {
        session,
        seed,
        keyboard: Keyboard::default(),
        speaker: None,
        muted: false,
        ambience: true,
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
    speaker: Option<Speaker>,
    muted: bool,
    /// I suoni d'ambiente: si spengono con N, finché non ci sarà il menu.
    ambience: bool,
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
            self.speaker = Speaker::start(self.seed).inspect_err(|error| platform::report(error)).ok();
            if let Some(speaker) = &self.speaker {
                speaker.set_volume(if self.muted { 0.0 } else { 1.0 });
                speaker.set_ambience(self.ambience);
            }
        }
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
        // Fuori fuoco la partita si ferma: è un gioco rilassante.
        if self.focused {
            self.session.advance(elapsed, self.keyboard.buttons());
            if let Some(speaker) = &self.speaker {
                self.session
                    .events()
                    .iter()
                    .filter_map(|event| Cue::from_event(*event))
                    .for_each(|cue| speaker.cue(cue));
            }
        }
        if let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) {
            window.pre_present_notify();
            renderer.render(&self.session.scene());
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
                platform::prepare_renderer(window.clone(), &self.proxy);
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
            Ok(mut renderer) => {
                if let Some(window) = &self.window {
                    let size = window.inner_size();
                    renderer.resize(size.width, size.height);
                    window.request_redraw();
                }
                self.renderer = Some(renderer);
            }
            Err(error) => self.fail(event_loop, error.into()),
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
                self.keyboard.set(key, pressed);
                if key == KeyCode::KeyM && pressed {
                    self.muted = !self.muted;
                    if let Some(speaker) = &self.speaker {
                        speaker.set_volume(if self.muted { 0.0 } else { 1.0 });
                    }
                }
                if key == KeyCode::KeyN && pressed {
                    self.ambience = !self.ambience;
                    if let Some(speaker) = &self.speaker {
                        speaker.set_ambience(self.ambience);
                    }
                }
            }
            WindowEvent::RedrawRequested => self.frame(),
            _ => {}
        }
    }
}
