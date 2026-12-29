//! The joystick, for the platforms that have one: what each contact does ([`contacts`]), as the keymap
//! says it of the keys, and the gesture of its two buttons pressed together ([`Together`], ADR 0026).

use crate::{Action, Platform};

use Contact::{Both, Down, First, Left, PadPlay, Right, Second, Up};

/// What a hand does on a joystick with one stick and two buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contact {
    /// The stick to the left.
    Left,
    /// The stick to the right.
    Right,
    /// The stick up.
    Up,
    /// The stick down.
    Down,
    /// The first button: fire, or the red one of a CD32 pad. Every joystick has it.
    First,
    /// The second button: the blue one of a CD32 pad.
    Second,
    /// The two buttons pressed together ([`Together`]).
    Both,
    /// The Play button, which only the CD32 pad has.
    PadPlay,
}

impl Contact {
    /// Its name, as the website prints it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Left => "Left",
            Right => "Right",
            Up => "Up",
            Down => "Down",
            First => "First button",
            Second => "Second button",
            Both => "Both buttons together",
            PadPlay => "Play on a CD32 pad",
        }
    }
}

/// The ways to do an action, in the shape of [`crate::Ways`]: each is a group of contacts, one for
/// each direction of the action.
pub type Contacts = &'static [&'static [Contact]];

/// What the joystick does on the Amiga and on the MSX, where a platform says nothing else.
pub const JOYSTICK: &[(Action, Contacts)] = &[
    (Action::Move, &[&[Left, Right]]),
    (Action::RotateClockwise, &[&[First]]),
    (Action::RotateCounterClockwise, &[&[Second]]),
    (Action::SoftDrop, &[&[Down]]),
    (Action::Pause, &[&[Both]]),
    (Action::ChooseRow, &[&[Up, Down]]),
    (Action::ChangeValue, &[&[Left, Right]]),
    (Action::Confirm, &[&[First]]),
    (Action::Back, &[&[Second]]),
];

/// Where a platform differs. On the Amiga the gesture opens the menu, which is the pause too, and up
/// turns the pair as well, for the joysticks with one button; the CD32 pad has a button for the menu.
pub const JOYSTICK_OVERRIDES: &[(Platform, Action, Contacts)] = &[
    (Platform::Amiga, Action::RotateClockwise, &[&[First], &[Up]]),
    (Platform::Amiga, Action::OpenMenu, &[&[Both], &[PadPlay]]),
    (Platform::Amiga, Action::Pause, &[]),
];

/// The ways to do `action` with the joystick of `platform`; none if there are none.
#[must_use]
pub const fn contacts(platform: Platform, action: Action) -> Contacts {
    if !matches!(platform, Platform::Amiga | Platform::Msx) {
        return &[];
    }
    let mut index = 0;
    while index < JOYSTICK_OVERRIDES.len() {
        let (on, what, contacts) = JOYSTICK_OVERRIDES[index];
        if on as u8 == platform as u8 && what as u8 == action as u8 {
            return contacts;
        }
        index += 1;
    }
    index = 0;
    while index < JOYSTICK.len() {
        if JOYSTICK[index].0 as u8 == action as u8 {
            return JOYSTICK[index].1;
        }
        index += 1;
    }
    &[]
}

/// How many calls of [`Together::press`] may pass between one button and the other: about 130 ms at
/// 60 a second, 160 at 50.
pub const TOGETHER_TICKS: u8 = 8;

/// Recognises the two buttons pressed together. Each of them turns the pair, one way and the other,
/// and the first turns it at once, without waiting to know whether the second comes: when it does, it
/// turns the pair back by itself, so that tick has to reach the core before the game stops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Together {
    /// For how many calls a button has been down, up to the limit.
    held: u8,
    fired: bool,
}

impl Together {
    /// With no button down.
    #[must_use]
    pub const fn new() -> Self {
        Self { held: 0, fired: false }
    }

    /// Once a tick, with the buttons down now: true once, when the second goes down within
    /// [`TOGETHER_TICKS`] of the first. Then both have to come up before it is true again.
    pub const fn press(&mut self, first: bool, second: bool) -> bool {
        if !first && !second {
            *self = Self::new();
            return false;
        }
        let fires = first && second && self.held < TOGETHER_TICKS && !self.fired;
        // A second button that comes late makes a turn: letting go of one and pressing it again, with
        // the other still down, is one too.
        if self.held < TOGETHER_TICKS {
            self.held += 1;
        }
        self.fired = self.fired || fires;
        fires
    }

    /// Both buttons have come up since the last time that [`Together::press`] was true: until then they
    /// belong to the gesture, and turn nothing.
    #[must_use]
    pub const fn released(&self) -> bool {
        !self.fired
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_platforms_with_a_joystick_differ_where_they_say() {
        let differ: Vec<_> = Action::ALL
            .into_iter()
            .filter(|&action| contacts(Platform::Amiga, action) != contacts(Platform::Msx, action))
            .collect();
        assert_eq!(differ, [Action::RotateClockwise, Action::OpenMenu, Action::Pause]);
        assert_eq!(contacts(Platform::Amiga, Action::OpenMenu), [[Both], [PadPlay]]);
        assert_eq!(contacts(Platform::Msx, Action::Pause), [[Both]]);
        assert_eq!(contacts(Platform::Msx, Action::Move), [[Left, Right]]);
        assert!(contacts(Platform::Amiga, Action::Service).is_empty());
        assert!(contacts(Platform::Web, Action::Move).is_empty());
    }

    #[test]
    fn every_contact_does_something_and_has_its_own_name() {
        let all = [Left, Right, Up, Down, First, Second, Both, PadPlay];
        for platform in [Platform::Amiga, Platform::Msx] {
            for contact in all {
                let used = |action| contacts(platform, action).iter().any(|way| way.contains(&contact));
                let there = contact != PadPlay || matches!(platform, Platform::Amiga);
                assert_eq!(Action::ALL.into_iter().any(used), there);
            }
        }
        let mut labels = all.map(Contact::label).to_vec();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), all.len());
    }

    /// The ticks in which the gesture is recognised, from the buttons down in each.
    fn fires(ticks: impl IntoIterator<Item = (bool, bool)>) -> Vec<usize> {
        let mut together = Together::new();
        ticks
            .into_iter()
            .enumerate()
            .filter_map(|(tick, (first, second))| together.press(first, second).then_some(tick))
            .collect()
    }

    /// One button for `apart` ticks, then both.
    fn apart(apart: usize) -> impl Iterator<Item = (bool, bool)> {
        (0..apart + 20).map(move |tick| (true, tick >= apart))
    }

    #[test]
    fn two_buttons_are_together_within_a_few_ticks() {
        assert_eq!(fires(apart(0)), [0]);
        let limit = usize::from(TOGETHER_TICKS);
        assert_eq!(fires(apart(limit - 1)), [limit - 1]);
        assert_eq!(fires(apart(limit)), [0; 0], "a turn, with the other button held");
        assert_eq!(fires(apart(3).map(|(first, second)| (second, first))), [3], "in either order");
        assert_eq!(fires([(true, false), (false, false), (false, true)]), [0; 0], "one after the other");
    }

    #[test]
    fn after_the_gesture_both_buttons_have_to_come_up() {
        let mut together = Together::new();
        assert!(together.released());
        assert!(together.press(true, true));
        assert!(!together.released());
        assert!(!together.press(true, false));
        assert!(!together.press(true, true));
        assert!(!together.released());
        assert!(!together.press(false, false));
        assert!(together.released());
        assert!(together.press(true, true));
    }
}
