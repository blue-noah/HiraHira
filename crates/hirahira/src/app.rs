//! La finestra macOS con winit: inoltra i tasti alla sessione e disegna a ogni frame.

use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use hirahira_audio::{Cue, Speaker};
use hirahira_core::Rules;
use hirahira_game::Session;
use hirahira_render::Renderer;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::keyboard::Keyboard;

/// Apre la finestra e gioca finché non viene chiusa.
pub(crate) fn run() -> Result<(), Box<dyn std::error::Error>> {
    let seed = seed();
    let session = Session::new(Rules::default(), seed)?;
    // Senza audio si gioca lo stesso.
    let speaker = Speaker::start(seed).inspect_err(|error| eprintln!("HiraHira: {error}")).ok();
    let event_loop = EventLoop::new()?;
    let mut app = App {
        session,
        keyboard: Keyboard::default(),
        speaker,
        muted: false,
        view: None,
        last: None,
        focused: true,
        error: None,
    };
    event_loop.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

struct View {
    window: Arc<Window>,
    renderer: Renderer,
}

struct App {
    session: Session,
    keyboard: Keyboard,
    speaker: Option<Speaker>,
    muted: bool,
    view: Option<View>,
    last: Option<Instant>,
    focused: bool,
    error: Option<Box<dyn std::error::Error>>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("HiraHira")
            .with_inner_size(LogicalSize::new(1200.0, 800.0))
            .with_min_inner_size(LogicalSize::new(480.0, 400.0));
        let result = event_loop.create_window(attributes).map_err(Into::into).and_then(|window| {
            let window = Arc::new(window);
            let size = window.inner_size();
            let renderer = Renderer::new(window.clone(), size.width, size.height)?;
            Ok::<_, Box<dyn std::error::Error>>(View { window, renderer })
        });
        match result {
            Ok(view) => {
                view.window.request_redraw();
                self.view = Some(view);
            }
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(view) = &mut self.view else { return };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => view.renderer.resize(size.width, size.height),
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                self.keyboard.release_all();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key
                    && !event.repeat
                {
                    let pressed = event.state.is_pressed();
                    self.keyboard.set(key, pressed);
                    if key == KeyCode::KeyM && pressed {
                        self.muted = !self.muted;
                        if let Some(speaker) = &self.speaker {
                            speaker.set_volume(if self.muted { 0.0 } else { 1.0 });
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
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
                view.window.pre_present_notify();
                view.renderer.render(&self.session.scene());
                view.window.request_redraw();
            }
            _ => {}
        }
    }
}

/// Un seme diverso a ogni partita.
fn seed() -> u32 {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.subsec_nanos());
    nanos ^ std::process::id().rotate_left(16)
}
