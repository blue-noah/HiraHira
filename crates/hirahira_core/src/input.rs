//! The buttons pressed on each tick and the commands derived from them.

use crate::pair::Rotation;
use crate::rules::AutoRepeat;

/// The buttons held down during a tick. The core receives only this: keyboard, gamepad and touch
/// are translated into buttons outside the core.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Buttons(u8);

impl Buttons {
    /// No button.
    pub const NONE: Self = Self(0);
    /// Shifts left.
    pub const LEFT: Self = Self(1);
    /// Shifts right.
    pub const RIGHT: Self = Self(1 << 1);
    /// Rotates clockwise.
    pub const ROTATE_CLOCKWISE: Self = Self(1 << 2);
    /// Rotates counter-clockwise.
    pub const ROTATE_COUNTER_CLOCKWISE: Self = Self(1 << 3);
    /// Drops faster.
    pub const SOFT_DROP: Self = Self(1 << 4);

    /// The buttons encoded in a byte, to record and replay games.
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// The buttons from a recorded byte; unknown bits are ignored.
    #[must_use]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & ALL_BITS)
    }

    /// These buttons together with those of `other`.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// True if all the buttons of `other` are pressed.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// The buttons pressed now and not in the previous tick.
    const fn pressed_since(self, previous: Self) -> Self {
        Self(self.0 & !previous.0)
    }

    /// -1 left, 1 right, 0 if neither or both.
    const fn horizontal(self) -> i8 {
        match (self.contains(Self::LEFT), self.contains(Self::RIGHT)) {
            (true, false) => -1,
            (false, true) => 1,
            _ => 0,
        }
    }
}

const ALL_BITS: u8 = 0b1_1111;

/// What to do in this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Commands {
    pub(crate) shift: i8,
    pub(crate) rotation: Option<Rotation>,
    pub(crate) soft_drop: bool,
}

/// Remembers the buttons of the previous tick to recognise presses and repeat shifts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct InputTracker {
    previous: Buttons,
    held_ticks: u16,
}

impl InputTracker {
    /// True if the buttons were pressed in the last tick.
    pub(crate) const fn is_held(self, buttons: Buttons) -> bool {
        self.previous.contains(buttons)
    }

    pub(crate) fn commands(&mut self, now: Buttons, repeat: AutoRepeat) -> Commands {
        let commands = Commands {
            shift: self.shift(now, repeat),
            rotation: rotation(now.pressed_since(self.previous)),
            soft_drop: now.contains(Buttons::SOFT_DROP),
        };
        self.previous = now;
        commands
    }

    /// The shift starts as soon as the button is pressed, then repeats after a delay at regular intervals.
    fn shift(&mut self, now: Buttons, repeat: AutoRepeat) -> i8 {
        let direction = now.horizontal();
        if direction == 0 || direction != self.previous.horizontal() {
            self.held_ticks = 0;
            return direction;
        }
        self.held_ticks = self.held_ticks.saturating_add(1);
        let Some(since_delay) = self.held_ticks.checked_sub(repeat.delay_ticks) else {
            return 0;
        };
        if since_delay.is_multiple_of(repeat.interval_ticks) { direction } else { 0 }
    }
}

fn rotation(pressed: Buttons) -> Option<Rotation> {
    match (pressed.contains(Buttons::ROTATE_CLOCKWISE), pressed.contains(Buttons::ROTATE_COUNTER_CLOCKWISE)) {
        (true, false) => Some(Rotation::Clockwise),
        (false, true) => Some(Rotation::CounterClockwise),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPEAT: AutoRepeat = AutoRepeat { delay_ticks: 3, interval_ticks: 2 };

    fn shifts(sequence: &[Buttons]) -> Vec<i8> {
        let mut tracker = InputTracker::default();
        sequence.iter().map(|buttons| tracker.commands(*buttons, REPEAT).shift).collect()
    }

    #[test]
    fn buttons_combine_and_are_tested_together() {
        let both = Buttons::LEFT.with(Buttons::SOFT_DROP);
        assert!(both.contains(Buttons::LEFT));
        assert!(both.contains(Buttons::SOFT_DROP));
        assert!(both.contains(Buttons::LEFT.with(Buttons::SOFT_DROP)));
        assert!(!both.contains(Buttons::RIGHT));
        assert!(!both.contains(Buttons::LEFT.with(Buttons::RIGHT)));
        assert!(Buttons::NONE.contains(Buttons::NONE));
        assert_eq!(Buttons::LEFT.with(Buttons::LEFT), Buttons::LEFT);
        assert_eq!(Buttons::default(), Buttons::NONE);
    }

    #[test]
    fn buttons_round_trip_through_a_byte() {
        let pressed = Buttons::RIGHT.with(Buttons::ROTATE_CLOCKWISE);
        assert_eq!(Buttons::from_bits(pressed.bits()), pressed);
        assert_eq!(Buttons::from_bits(0xFF).bits(), 0b1_1111);
        assert_eq!(Buttons::SOFT_DROP.bits(), 0b1_0000);
    }

    #[test]
    fn a_press_shifts_at_once_then_repeats_after_the_delay() {
        let held = [Buttons::RIGHT; 8];
        assert_eq!(shifts(&held), [1, 0, 0, 1, 0, 1, 0, 1]);
    }

    #[test]
    fn releasing_and_pressing_again_shifts_at_once() {
        let sequence = [Buttons::LEFT, Buttons::LEFT, Buttons::NONE, Buttons::LEFT];
        assert_eq!(shifts(&sequence), [-1, 0, 0, -1]);
    }

    #[test]
    fn changing_direction_shifts_at_once() {
        let sequence = [Buttons::LEFT, Buttons::LEFT, Buttons::RIGHT, Buttons::RIGHT];
        assert_eq!(shifts(&sequence), [-1, 0, 1, 0]);
    }

    #[test]
    fn both_directions_together_do_not_shift() {
        let both = Buttons::LEFT.with(Buttons::RIGHT);
        assert_eq!(shifts(&[both, both]), [0, 0]);
    }

    #[test]
    fn a_rotation_happens_only_on_the_press() {
        let mut tracker = InputTracker::default();
        let clockwise = Buttons::ROTATE_CLOCKWISE;
        assert_eq!(tracker.commands(clockwise, REPEAT).rotation, Some(Rotation::Clockwise));
        assert_eq!(tracker.commands(clockwise, REPEAT).rotation, None);
        let counter = Buttons::ROTATE_COUNTER_CLOCKWISE;
        assert_eq!(tracker.commands(counter, REPEAT).rotation, Some(Rotation::CounterClockwise));
    }

    #[test]
    fn pressing_both_rotations_together_does_nothing() {
        let mut tracker = InputTracker::default();
        let both = Buttons::ROTATE_CLOCKWISE.with(Buttons::ROTATE_COUNTER_CLOCKWISE);
        assert_eq!(tracker.commands(both, REPEAT).rotation, None);
    }

    #[test]
    fn soft_drop_lasts_while_held() {
        let mut tracker = InputTracker::default();
        assert!(tracker.commands(Buttons::SOFT_DROP, REPEAT).soft_drop);
        assert!(tracker.commands(Buttons::SOFT_DROP, REPEAT).soft_drop);
        assert!(tracker.is_held(Buttons::SOFT_DROP));
        assert!(!tracker.commands(Buttons::NONE, REPEAT).soft_drop);
        assert!(!tracker.is_held(Buttons::SOFT_DROP));
    }
}
