//! From gestures to the game buttons (ADR 0019): a tap rotates, two fingers rotate back, every cell
//! dragged horizontally moves by one column and the finger dragged down makes the pair come down
//! faster until it lifts.
//!
//! A fast drag can travel several columns in one frame, and a slow frame can contain many ticks. To
//! neither lose nor double anything, [`TouchPad::tick`] is asked at every tick
//! ([`Session::advance_with`](crate::Session::advance_with)): every short press stays pressed for
//! exactly one tick and released for the next, one after the other. So the core sees it as a key
//! pressed and released, and the auto-repeat never starts.

use std::collections::VecDeque;

use hirahira_core::Buttons;

use crate::gestures::{Direction, Gesture};

/// The buttons pressed by gestures.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TouchPad {
    /// Held until the finger lifts.
    held: Buttons,
    /// The short presses waiting.
    queue: VecDeque<Buttons>,
    /// True in the tick after a short press, which stays released.
    resting: bool,
}

impl TouchPad {
    /// A recognised gesture.
    pub fn gesture(&mut self, gesture: Gesture) {
        match gesture {
            Gesture::Tap => self.queue.push_back(Buttons::ROTATE_CLOCKWISE),
            Gesture::TwoFingerTap => self.queue.push_back(Buttons::ROTATE_COUNTER_CLOCKWISE),
            Gesture::Step(Direction::Left) => self.queue.push_back(Buttons::LEFT),
            Gesture::Step(Direction::Right) => self.queue.push_back(Buttons::RIGHT),
            Gesture::Drag(Direction::Down) => self.held = Buttons::SOFT_DROP,
            Gesture::Lift => self.held = Buttons::NONE,
            // There is no hard drop: upwards nothing happens, and going down is already held.
            // Holding a finger still opens the menu: it is not a game button.
            Gesture::Drag(_) | Gesture::Step(Direction::Up | Direction::Down) | Gesture::Hold => {}
        }
    }

    /// The buttons pressed in the next tick.
    pub fn tick(&mut self) -> Buttons {
        let pressed = if self.resting { None } else { self.queue.pop_front() };
        self.resting = pressed.is_some();
        self.held.with(pressed.unwrap_or(Buttons::NONE))
    }

    /// Forgets everything: when paused or when the window loses focus.
    pub fn release_all(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests;
