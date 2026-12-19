//! From winit's touches to the gestures and buttons of the game (ADR 0019). The recognition lives in
//! `hirahira_game`; here pixels are converted to points and every finger is given its time.

use hirahira_core::Buttons;
use hirahira_game::{Direction, Finger, Gesture, Gestures, Press, Touch, TouchPad};
use hirahira_render::Layout;
use winit::dpi::PhysicalSize;
use winit::event::TouchPhase;

use crate::platform::Instant;

/// The key a gesture presses on the scroll of the high scores (ADR 0027): a swipe up or down
/// changes the letter, one at every cell the finger travels; sideways it moves along the letters,
/// or turns the tables from the title screen. A tap is handled where it lands.
pub(crate) const fn scores_press(gesture: Gesture) -> Option<Press> {
    match gesture {
        Gesture::Drag(direction) | Gesture::Step(direction) => Some(match direction {
            Direction::Up => Press::Up,
            Direction::Down => Press::Down,
            Direction::Left => Press::Left,
            Direction::Right => Press::Right,
        }),
        Gesture::Tap | Gesture::TwoFingerTap | Gesture::Lift | Gesture::Hold => None,
    }
}

/// The fingers on the screen and the buttons they press.
#[derive(Debug)]
pub(crate) struct TouchScreen {
    /// The instant from which the time of the touches is measured.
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
    /// A winit finger, in the window of `size` pixels with `scale` pixels per point: the gestures that
    /// come from it, with the cell of the current layout as the step of the drags.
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
        #[allow(clippy::cast_possible_truncation, reason = "screens and scales fit comfortably in an f32")]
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

    /// True if a finger has just stayed still long enough to count as held: to be asked on
    /// every frame, because a still finger sends no events.
    pub(crate) fn hold(&mut self) -> bool {
        self.gestures.wait(self.origin.elapsed()) == Some(Gesture::Hold)
    }

    /// A gesture for the game.
    pub(crate) fn play(&mut self, gesture: Gesture) {
        self.pad.gesture(gesture);
    }

    /// The buttons pressed by the gestures in the next tick.
    pub(crate) fn tick(&mut self) -> Buttons {
        self.pad.tick()
    }

    /// Releases the buttons, while paused: the gestures go on being recognised.
    pub(crate) fn release(&mut self) {
        self.pad.release_all();
    }

    /// Forgets fingers and buttons, when the window loses focus.
    pub(crate) fn forget(&mut self) {
        self.gestures.reset();
        self.pad.release_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_the_scores_swipes_press_the_arrows_and_the_rest_presses_nothing() {
        let cases = [
            (Gesture::Drag(Direction::Up), Some(Press::Up)),
            (Gesture::Step(Direction::Up), Some(Press::Up)),
            (Gesture::Step(Direction::Down), Some(Press::Down)),
            (Gesture::Drag(Direction::Left), Some(Press::Left)),
            (Gesture::Step(Direction::Right), Some(Press::Right)),
            (Gesture::Tap, None),
            (Gesture::TwoFingerTap, None),
            (Gesture::Lift, None),
            (Gesture::Hold, None),
        ];
        for (gesture, press) in cases {
            assert_eq!(scores_press(gesture), press, "{gesture:?}");
        }
    }
}
