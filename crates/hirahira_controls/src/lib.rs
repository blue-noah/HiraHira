//! The keys of HiraHira, the one place where they are written: [`BASE`] says what does each action,
//! [`OVERRIDES`] where a platform differs. The games read them through [`ways`] and [`action`], at
//! compile time on the Amiga and on the MSX, and the website prints them.
//!
//! The joystick, the mouse and the touches are not here: they are not keys.

#![cfg_attr(not(test), no_std)]

mod key;

pub use key::Key;

use Key::{A, D, Down, Enter, Escape, Left, M, N, NumpadEnter, P, Q, Right, S, Space, Up, W, X, Y, Z};

/// The ways to do an action. Each way is a group of keys, one for each direction of the action:
/// first left or up, then right or down. An action without directions has groups of one key.
pub type Ways = &'static [&'static [Key]];

/// Where the game runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// The app for macOS.
    Desktop,
    /// The game in the browser.
    Web,
    /// The Amiga 1200.
    Amiga,
    /// The MSX2++ with the V9968.
    Msx,
}

impl Platform {
    /// All of them.
    pub const ALL: [Self; 4] = [Self::Desktop, Self::Web, Self::Amiga, Self::Msx];
}

/// When an action listens to the keys: the same key may do one thing in each scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// While a game is played.
    Game,
    /// In the menu, on the title pond and over the scores.
    Menu,
    /// While the question before quitting is asked, before the menu's keys.
    Question,
    /// Always.
    Everywhere,
}

/// What a key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Moves the pair, left or right.
    Move,
    /// Turns the pair clockwise.
    RotateClockwise,
    /// Turns the pair anticlockwise.
    RotateCounterClockwise,
    /// Makes the pair fall faster.
    SoftDrop,
    /// Opens the menu.
    OpenMenu,
    /// Pauses and resumes.
    Pause,
    /// Quits without asking.
    QuitAtOnce,
    /// Goes to the row above or below.
    ChooseRow,
    /// Changes the value of the row, to the left or to the right.
    ChangeValue,
    /// Confirms the choice.
    Confirm,
    /// Goes back.
    Back,
    /// Answers yes to the question: quit.
    Yes,
    /// Answers no to the question: stay.
    No,
    /// Asks whether to quit (ADR 0026).
    Quit,
    /// Switches the sound on or off.
    Sound,
    /// Shows the service ema, with what each field costs.
    Service,
}

impl Action {
    /// All of them, scope by scope.
    pub const ALL: [Self; 16] = [
        Self::Move,
        Self::RotateClockwise,
        Self::RotateCounterClockwise,
        Self::SoftDrop,
        Self::OpenMenu,
        Self::Pause,
        Self::QuitAtOnce,
        Self::ChooseRow,
        Self::ChangeValue,
        Self::Confirm,
        Self::Back,
        Self::Yes,
        Self::No,
        Self::Quit,
        Self::Sound,
        Self::Service,
    ];

    /// When it listens.
    #[must_use]
    pub const fn scope(self) -> Scope {
        match self {
            Self::Move
            | Self::RotateClockwise
            | Self::RotateCounterClockwise
            | Self::SoftDrop
            | Self::OpenMenu
            | Self::Pause
            | Self::QuitAtOnce => Scope::Game,
            Self::ChooseRow | Self::ChangeValue | Self::Confirm | Self::Back => Scope::Menu,
            Self::Yes | Self::No => Scope::Question,
            Self::Quit | Self::Sound | Self::Service => Scope::Everywhere,
        }
    }
}

/// The keys, where a platform says nothing else. W only goes up in the menu and Q only asks to
/// quit: neither turns the pair.
pub const BASE: &[(Action, Ways)] = &[
    (Action::Move, &[&[Left, Right], &[A, D]]),
    (Action::RotateClockwise, &[&[Up], &[X]]),
    (Action::RotateCounterClockwise, &[&[Z]]),
    (Action::SoftDrop, &[&[Down], &[S]]),
    (Action::OpenMenu, &[&[Escape]]),
    (Action::Pause, &[&[P]]),
    (Action::ChooseRow, &[&[Up, Down], &[W, S]]),
    (Action::ChangeValue, &[&[Left, Right], &[A, D]]),
    (Action::Confirm, &[&[Enter], &[NumpadEnter], &[Space]]),
    (Action::Back, &[&[Escape]]),
    // Enter and Esc answer through the menu's keys: Enter confirms the marked answer.
    (Action::Yes, &[&[Y], &[Q]]),
    (Action::No, &[&[N]]),
    (Action::Quit, &[&[Q]]),
    (Action::Sound, &[&[M]]),
];

/// What a platform does differently: the ways take the place of those in [`BASE`]. There is always at
/// least one: an action the platform does not have is in [`ABSENT`].
pub const OVERRIDES: &[(Platform, Action, Ways)] = &[
    // D is the service ema's, so A does not move either.
    (Platform::Amiga, Action::Move, &[&[Left, Right]]),
    (Platform::Amiga, Action::QuitAtOnce, &[&[Escape]]),
    (Platform::Amiga, Action::Yes, &[&[Y], &[Q], &[Enter], &[NumpadEnter]]),
    (Platform::Amiga, Action::No, &[&[N], &[Escape]]),
    (Platform::Amiga, Action::Service, &[&[D]]),
    // The MSX has no keypad with an Enter. Esc asks before it goes to the menu.
    (Platform::Msx, Action::Move, &[&[Left, Right]]),
    (Platform::Msx, Action::RotateClockwise, &[&[Up], &[X], &[Space]]),
    (Platform::Msx, Action::ChooseRow, &[&[Up, Down]]),
    (Platform::Msx, Action::Confirm, &[&[Enter], &[Space]]),
    (Platform::Msx, Action::Yes, &[&[Y]]),
];

/// Why a platform does not have an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It is not meant to have it, for this reason.
    ByDesign(&'static str),
    /// It should have it, and does not yet: a gap in the parity of the versions, still to close.
    Missing(&'static str),
}

/// The actions a platform does not have, each with the reason. An action that is neither here nor
/// bound to a key fails the tests, so no version can be left behind without anyone noticing.
pub const ABSENT: &[(Platform, Action, Why)] = &[
    (
        Platform::Desktop,
        Action::QuitAtOnce,
        Why::ByDesign("Q asks first, and the window has its own close button"),
    ),
    (Platform::Desktop, Action::Service, Why::ByDesign("the telemetry says what a frame costs")),
    (Platform::Web, Action::QuitAtOnce, Why::ByDesign("Q asks first, and the browser has its own way back")),
    (Platform::Web, Action::Service, Why::ByDesign("the telemetry says what a frame costs")),
    (Platform::Amiga, Action::OpenMenu, Why::Missing("the menu opens only from the pond, not during a game")),
    (Platform::Amiga, Action::Pause, Why::Missing("the game cannot be paused")),
    (Platform::Amiga, Action::ChooseRow, Why::Missing("the pond reads keys of its own, outside this table")),
    (
        Platform::Amiga,
        Action::ChangeValue,
        Why::Missing("the pond reads keys of its own, outside this table"),
    ),
    (Platform::Amiga, Action::Confirm, Why::Missing("the pond reads keys of its own, outside this table")),
    (Platform::Amiga, Action::Back, Why::Missing("the pond reads keys of its own, outside this table")),
    (Platform::Msx, Action::Pause, Why::Missing("the game cannot be paused")),
    (Platform::Msx, Action::QuitAtOnce, Why::ByDesign("the game is in ROM: there is nothing to quit to")),
    (Platform::Msx, Action::ChangeValue, Why::Missing("the left and right arrows do not change a value")),
    (Platform::Msx, Action::Quit, Why::Missing("only Esc asks before leaving a game, not Q")),
    (Platform::Msx, Action::Sound, Why::Missing("the sound cannot be switched off")),
    (Platform::Msx, Action::Service, Why::ByDesign("the telemetry says what a frame costs")),
];

/// Why `platform` does not have `action`, if it does not.
#[must_use]
pub const fn absent(platform: Platform, action: Action) -> Option<Why> {
    let mut index = 0;
    while index < ABSENT.len() {
        let (on, what, why) = ABSENT[index];
        if on as u8 == platform as u8 && what as u8 == action as u8 {
            return Some(why);
        }
        index += 1;
    }
    None
}

/// The ways to do `action` on `platform`; none if the platform does not have it.
#[must_use]
pub const fn ways(platform: Platform, action: Action) -> Ways {
    if absent(platform, action).is_some() {
        return &[];
    }
    let mut index = 0;
    while index < OVERRIDES.len() {
        let (on, what, ways) = OVERRIDES[index];
        if on as u8 == platform as u8 && what as u8 == action as u8 {
            return ways;
        }
        index += 1;
    }
    // An action that is neither here nor in the overrides is in ABSENT: a test makes sure of it.
    index = 0;
    while BASE[index].0 as u8 != action as u8 {
        index += 1;
    }
    BASE[index].1
}

/// What `key` does on `platform` in `scope`, with its place in the group: 0, or 1 for the right or
/// down of an action with directions.
#[must_use]
pub const fn action(platform: Platform, scope: Scope, key: Key) -> Option<(Action, usize)> {
    let mut index = 0;
    while index < Action::ALL.len() {
        let action = Action::ALL[index];
        if action.scope() as u8 == scope as u8
            && let Some(place) = place(ways(platform, action), key)
        {
            return Some((action, place));
        }
        index += 1;
    }
    None
}

/// The place of `key` in the group it is in.
const fn place(ways: Ways, key: Key) -> Option<usize> {
    let mut way = 0;
    while way < ways.len() {
        let mut place = 0;
        while place < ways[way].len() {
            if ways[way][place] as u8 == key as u8 {
                return Some(place);
            }
            place += 1;
        }
        way += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys of a platform in words, an action a line, without the actions it does not have.
    fn table(platform: Platform) -> Vec<String> {
        Action::ALL
            .into_iter()
            .filter(|action| !ways(platform, *action).is_empty())
            .map(|action| {
                let ways: Vec<String> = ways(platform, action)
                    .iter()
                    .map(|way| way.iter().map(|key| key.code()).collect::<Vec<_>>().join(" "))
                    .collect();
                format!("{action:?}: {}", ways.join(", "))
            })
            .collect()
    }

    #[test]
    fn the_desktop_and_the_browser_have_the_same_keys() {
        let expected = [
            "Move: ArrowLeft ArrowRight, KeyA KeyD",
            "RotateClockwise: ArrowUp, KeyX",
            "RotateCounterClockwise: KeyZ",
            "SoftDrop: ArrowDown, KeyS",
            "OpenMenu: Escape",
            "Pause: KeyP",
            "ChooseRow: ArrowUp ArrowDown, KeyW KeyS",
            "ChangeValue: ArrowLeft ArrowRight, KeyA KeyD",
            "Confirm: Enter, NumpadEnter, Space",
            "Back: Escape",
            "Yes: KeyY, KeyQ",
            "No: KeyN",
            "Quit: KeyQ",
            "Sound: KeyM",
        ];
        assert_eq!(table(Platform::Desktop), expected);
        assert_eq!(table(Platform::Web), expected);
    }

    #[test]
    fn the_amiga_has_no_menu_and_keeps_d_for_the_service_ema() {
        assert_eq!(
            table(Platform::Amiga),
            [
                "Move: ArrowLeft ArrowRight",
                "RotateClockwise: ArrowUp, KeyX",
                "RotateCounterClockwise: KeyZ",
                "SoftDrop: ArrowDown, KeyS",
                "QuitAtOnce: Escape",
                "Yes: KeyY, KeyQ, Enter, NumpadEnter",
                "No: KeyN, Escape",
                "Quit: KeyQ",
                "Sound: KeyM",
                "Service: KeyD",
            ]
        );
    }

    #[test]
    fn the_msx_has_no_pause_and_turns_with_the_space_bar_too() {
        assert_eq!(
            table(Platform::Msx),
            [
                "Move: ArrowLeft ArrowRight",
                "RotateClockwise: ArrowUp, KeyX, Space",
                "RotateCounterClockwise: KeyZ",
                "SoftDrop: ArrowDown, KeyS",
                "OpenMenu: Escape",
                "ChooseRow: ArrowUp ArrowDown",
                "Confirm: Enter, Space",
                "Back: Escape",
                "Yes: KeyY",
                "No: KeyN",
            ]
        );
    }

    #[test]
    fn a_key_is_read_back_as_its_action_and_place() {
        for platform in Platform::ALL {
            for what in Action::ALL {
                for way in ways(platform, what) {
                    for (place, key) in way.iter().enumerate() {
                        // Were a key given to two actions of a scope, the second would not come back.
                        assert_eq!(action(platform, what.scope(), *key), Some((what, place)), "{platform:?}");
                    }
                }
            }
        }
        assert_eq!(action(Platform::Desktop, Scope::Game, Key::W), None);
        assert_eq!(action(Platform::Amiga, Scope::Game, Key::A), None);
    }

    #[test]
    fn a_key_that_works_everywhere_does_nothing_else_but_answer() {
        for platform in Platform::ALL {
            for key in Key::ALL {
                if action(platform, Scope::Everywhere, key).is_some() {
                    assert_eq!(action(platform, Scope::Game, key), None, "{platform:?} {key:?}");
                    assert_eq!(action(platform, Scope::Menu, key), None, "{platform:?} {key:?}");
                }
            }
        }
    }

    #[test]
    fn every_platform_has_every_action_or_says_why_not() {
        for platform in Platform::ALL {
            for what in Action::ALL {
                let bound = OVERRIDES.iter().any(|(on, action, _)| (*on, *action) == (platform, what))
                    || BASE.iter().any(|(action, _)| *action == what);
                match absent(platform, what) {
                    None => assert!(bound, "{platform:?} neither has {what:?} nor says why in ABSENT"),
                    Some(Why::ByDesign(why) | Why::Missing(why)) => {
                        assert!(!why.is_empty(), "{platform:?} {what:?}");
                        let own = OVERRIDES.iter().any(|(on, action, _)| (*on, *action) == (platform, what));
                        assert!(!own, "{platform:?} has {what:?} and says it does not");
                    }
                }
            }
        }
        for (platform, what, ways) in OVERRIDES {
            assert!(
                !ways.is_empty(),
                "{platform:?} {what:?}: without keys it goes in ABSENT, with the reason"
            );
        }
    }

    /// The gaps still to close: this list can only become shorter. Whoever closes one takes it off
    /// here and from [`ABSENT`].
    #[test]
    fn the_gaps_are_known_and_only_become_fewer() {
        let gaps: Vec<_> = ABSENT
            .iter()
            .filter(|(_, _, why)| matches!(why, Why::Missing(_)))
            .map(|(platform, what, _)| (*platform, *what))
            .collect();
        assert_eq!(
            gaps,
            [
                (Platform::Amiga, Action::OpenMenu),
                (Platform::Amiga, Action::Pause),
                (Platform::Amiga, Action::ChooseRow),
                (Platform::Amiga, Action::ChangeValue),
                (Platform::Amiga, Action::Confirm),
                (Platform::Amiga, Action::Back),
                (Platform::Msx, Action::Pause),
                (Platform::Msx, Action::ChangeValue),
                (Platform::Msx, Action::Quit),
                (Platform::Msx, Action::Sound),
            ]
        );
    }

    #[test]
    fn every_action_and_every_override_is_written_once() {
        for (index, (what, _)) in BASE.iter().enumerate() {
            assert!(BASE[..index].iter().all(|(other, _)| other != what), "{what:?}");
        }
        for (index, (on, what, _)) in OVERRIDES.iter().enumerate() {
            let before = &OVERRIDES[..index];
            assert!(before.iter().all(|(other, action, _)| (other, action) != (on, what)), "{on:?} {what:?}");
        }
    }

    #[test]
    fn the_keys_of_the_msx_exist_on_its_keyboard() {
        let msx =
            Action::ALL.into_iter().flat_map(|action| ways(Platform::Msx, action).iter().copied().flatten());
        for key in msx {
            assert!(key.msx().is_some(), "{key:?}");
        }
    }
}
