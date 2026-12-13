//! Dai tocchi di winit ai gesti e ai pulsanti della partita (ADR 0019). Il riconoscimento sta in
//! `hirahira_game`; qui si convertono i pixel in punti e si dà il tempo a ogni dito.

use hirahira_core::Buttons;
use hirahira_game::{Finger, Gesture, Gestures, Touch, TouchPad};
use hirahira_render::Layout;
use winit::dpi::PhysicalSize;
use winit::event::TouchPhase;

use crate::platform::Instant;

/// Le dita sullo schermo e i pulsanti che premono.
#[derive(Debug)]
pub(crate) struct TouchScreen {
    /// L'istante da cui si misura il tempo dei tocchi.
    origin: Instant,
    gestures: Gestures,
    pad: TouchPad,
}

impl Default for TouchScreen {
    fn default() -> Self {
        Self { origin: Instant::now(), gestures: Gestures::default(), pad: TouchPad::default() }
    }
}

impl TouchScreen {
    /// Un dito di winit, nella finestra di `size` pixel con `scale` pixel per punto: i gesti che
    /// ne vengono, con la cella della disposizione attuale come passo dei trascinamenti.
    pub(crate) fn recognise(
        &mut self,
        touch: &winit::event::Touch,
        size: PhysicalSize<u32>,
        scale: f64,
    ) -> Vec<Gesture> {
        let finger = match touch.phase {
            TouchPhase::Started => Finger::Down,
            TouchPhase::Moved => Finger::Moved,
            TouchPhase::Ended => Finger::Up,
            TouchPhase::Cancelled => Finger::Cancelled,
        };
        #[allow(clippy::cast_possible_truncation, reason = "schermi e scale stanno comodi in un f32")]
        let point = |pixels: f64| (pixels / scale) as f32;
        let cell = point(f64::from(Layout::new(size.width, size.height).cell));
        let touch = Touch {
            id: touch.id,
            finger,
            x: point(touch.location.x),
            y: point(touch.location.y),
            time: self.origin.elapsed(),
        };
        self.gestures.touch(touch, cell)
    }

    /// Vero se un dito è appena rimasto fermo abbastanza a lungo da essere tenuto: va chiesto a
    /// ogni frame, perché un dito fermo non manda eventi.
    pub(crate) fn hold(&mut self) -> bool {
        self.gestures.wait(self.origin.elapsed()) == Some(Gesture::Hold)
    }

    /// Un gesto per la partita.
    pub(crate) fn play(&mut self, gesture: Gesture) {
        self.pad.gesture(gesture);
    }

    /// I pulsanti premuti dai gesti nel prossimo tick.
    pub(crate) fn tick(&mut self) -> Buttons {
        self.pad.tick()
    }

    /// Lascia i pulsanti, in pausa: i gesti continuano a essere riconosciuti.
    pub(crate) fn release(&mut self) {
        self.pad.release_all();
    }

    /// Dimentica dita e pulsanti, quando la finestra perde il fuoco.
    pub(crate) fn forget(&mut self) {
        self.gestures.reset();
        self.pad.release_all();
    }
}
