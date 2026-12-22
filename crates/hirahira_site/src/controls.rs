//! The controls, the one place the site describes them: the landing page's tables, the hint on the
//! game page and the printed manual are all written from here. The words are the site's; the keys
//! come from `hirahira_controls`, the table the games read, so they cannot differ from the games'.
//!
//! The Amiga 1200 version has fewer controls, and the joystick: they are in [`AMIGA`].

use hirahira_controls::{Action, Key, Platform, ways};

/// The keys of a control, as the games' actions that do it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keys {
    /// All the ways of these actions.
    Of(&'static [Action]),
    /// One way for each group, with the first key of each action in the direction given: 0 for left
    /// or up, 1 for right or down.
    Groups(&'static [&'static [(Action, usize)]]),
}

impl Keys {
    /// The keys on a platform: each group is one way, its keys together, like "← →" or "A D". A way
    /// that reads like another, as the keypad's Enter does, is left out.
    #[must_use]
    pub fn on(self, platform: Platform) -> Vec<Vec<&'static str>> {
        let all: Vec<Vec<Key>> = match self {
            Self::Of(actions) => {
                actions.iter().flat_map(|action| ways(platform, *action)).map(|way| way.to_vec()).collect()
            }
            Self::Groups(groups) => groups
                .iter()
                .map(|group| group.iter().map(|(action, place)| ways(platform, *action)[0][*place]).collect())
                .collect(),
        };
        let mut labels: Vec<Vec<&'static str>> = Vec::new();
        for way in all {
            let way = way.into_iter().map(Key::label).collect();
            if !labels.contains(&way) {
                labels.push(way);
            }
        }
        labels
    }
}

/// An action and the ways to do it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Control {
    /// What it does, in a few words.
    pub action: &'static str,
    /// The keys.
    pub keys: Keys,
    /// With the mouse, if it does anything.
    pub mouse: &'static str,
    /// On a touch screen, if it can be done there.
    pub touch: &'static str,
    /// The word for it in the hint on the game page; empty when the hint leaves it out.
    pub hint: &'static str,
    /// The drawing of its gesture in the touch guide of the game page, SVG in a 16 × 16 box;
    /// empty when the guide leaves it out.
    pub icon: &'static str,
}

/// On the title pond (ADR 0028).
pub const POND: &[Control] = &[
    Control {
        action: "Choose a petal",
        keys: Keys::Of(&[Action::ChooseRow, Action::ChangeValue]),
        mouse: "Point at it",
        touch: "",
        hint: "choose",
        icon: "",
    },
    Control {
        action: "Take the chosen petal: Play, Settings, Scores or Quit",
        keys: Keys::Of(&[Action::Confirm]),
        mouse: "Click it",
        touch: "Tap it",
        hint: "confirm",
        icon: "",
    },
    Control {
        action: "In the scores, turn to the table for fewer or more blossoms",
        keys: Keys::Of(&[Action::ChangeValue]),
        mouse: "Click the \u{2039} \u{203a}",
        touch: "Tap them, or swipe sideways",
        hint: "",
        icon: "",
    },
    Control {
        action: "Back from the settings or the scores to the pond",
        keys: Keys::Of(&[Action::Back]),
        mouse: "",
        touch: "",
        hint: "",
        icon: "",
    },
];

/// During a game (ADR 0019 for the gestures, ADR 0026 for Q).
pub const GAME: &[Control] = &[
    Control {
        action: "Move left / right",
        keys: Keys::Of(&[Action::Move]),
        mouse: "",
        touch: "Drag sideways: one column for each cell your finger travels",
        hint: "move",
        icon: r#"<path d="M2 8h12M5 5 2 8l3 3M11 5l3 3-3 3"/>"#,
    },
    Control {
        action: "Rotate clockwise",
        keys: Keys::Of(&[Action::RotateClockwise]),
        mouse: "",
        touch: "Tap anywhere",
        hint: "rotate",
        icon: r#"<circle cx="8" cy="8" r="3"/>"#,
    },
    Control {
        action: "Rotate anticlockwise",
        keys: Keys::Of(&[Action::RotateCounterClockwise]),
        mouse: "",
        touch: "Tap with two fingers",
        hint: "rotate back",
        icon: r#"<circle cx="5" cy="8" r="2.4"/><circle cx="11" cy="8" r="2.4"/>"#,
    },
    Control {
        action: "Drop faster",
        keys: Keys::Of(&[Action::SoftDrop]),
        mouse: "",
        touch: "Drag down and hold",
        hint: "drop faster",
        icon: r#"<path d="M8 2v12M5 11l3 3 3-3"/>"#,
    },
    Control {
        action: "Open the menu, or go back to the game",
        keys: Keys::Of(&[Action::OpenMenu]),
        mouse: "",
        touch: "Touch and hold still for a moment",
        hint: "menu",
        icon: r#"<circle cx="8" cy="8" r="2"/><circle cx="8" cy="8" r="5.5" stroke-dasharray="2 2"/>"#,
    },
    Control {
        action: "Pause and resume: the garden fades to grey and keeps breathing",
        keys: Keys::Of(&[Action::Pause]),
        mouse: "",
        touch: "Pauses by itself when you leave the page; tap to resume",
        hint: "pause",
        icon: "",
    },
    Control {
        action: "When a season enters the high scores, change the letter of your initials",
        keys: Keys::Of(&[Action::ChooseRow]),
        mouse: "",
        touch: "Swipe up or down",
        hint: "",
        icon: "",
    },
    Control {
        action: "Go on to the next letter, or back; Enter on the third writes them, and Enter again plays on",
        keys: Keys::Groups(&[
            &[(Action::ChangeValue, 1), (Action::Confirm, 0)],
            &[(Action::ChangeValue, 0), (Action::Back, 0)],
        ]),
        mouse: "Click to go on",
        touch: "Tap to go on",
        hint: "",
        icon: "",
    },
];

/// Everywhere: on the pond, in the menu and during a game.
pub const EVERYWHERE: &[Control] = &[
    Control {
        action: "Sound on / off",
        keys: Keys::Of(&[Action::Sound]),
        mouse: "",
        touch: "",
        hint: "sound",
        icon: "",
    },
    Control {
        action: "Quit: a small scroll asks first, Y or Enter to leave, N or Esc to stay; you come back to \
                 the landing page",
        keys: Keys::Of(&[Action::Quit]),
        mouse: "",
        touch: "",
        hint: "quit",
        icon: "",
    },
];

/// In the menu, the hanging scroll.
pub const MENU: &[Control] = &[
    Control {
        action: "Choose a row",
        keys: Keys::Of(&[Action::ChooseRow]),
        mouse: "Point at it",
        touch: "",
        hint: "",
        icon: "",
    },
    Control {
        action: "Change its value",
        keys: Keys::Of(&[Action::ChangeValue]),
        mouse: "Click what you want",
        touch: "Tap what you want, or the ‹ › beside a value",
        hint: "",
        icon: "",
    },
    Control {
        action: "Play, from the Play row; switch Ambience or Sound",
        keys: Keys::Of(&[Action::Confirm]),
        mouse: "Click it",
        touch: "Tap it",
        hint: "",
        icon: "",
    },
    Control {
        action: "Go back to the game, or to the pond",
        keys: Keys::Of(&[Action::Back]),
        mouse: "",
        touch: "",
        hint: "",
        icon: "",
    },
];

/// An action of the Amiga 1200 version, with its keys and the joystick in port 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AmigaControl {
    /// What it does, in a few words.
    pub action: &'static str,
    /// The keys.
    pub keys: Keys,
    /// With the joystick, or the CD32 pad; empty when the joystick does not do it.
    pub joystick: &'static str,
}

/// On the Amiga 1200: the game, without the menu and the pond of the other versions. A and D do not move the pair there,
/// because D belongs to the debug layer.
pub const AMIGA: &[AmigaControl] = &[
    AmigaControl { action: "Move left / right", keys: Keys::Of(&[Action::Move]), joystick: "Left / right" },
    AmigaControl {
        action: "Rotate clockwise",
        keys: Keys::Of(&[Action::RotateClockwise]),
        joystick: "Fire, or up",
    },
    AmigaControl {
        action: "Rotate anticlockwise",
        keys: Keys::Of(&[Action::RotateCounterClockwise]),
        joystick: "The blue button of a CD32 pad",
    },
    AmigaControl { action: "Drop faster", keys: Keys::Of(&[Action::SoftDrop]), joystick: "Down" },
    AmigaControl {
        action: "Quit, after a question: a washi card below the ema asks, Y, Q or Return to leave, N or \
                 Esc to stay",
        keys: Keys::Of(&[Action::Quit]),
        joystick: "",
    },
    AmigaControl { action: "Sound on / off", keys: Keys::Of(&[Action::Sound]), joystick: "" },
    AmigaControl { action: "Quit at once", keys: Keys::Of(&[Action::QuitAtOnce]), joystick: "" },
    AmigaControl {
        action: "The service ema, for the curious: what each field costs; again for its second page, or to hide it",
        keys: Keys::Of(&[Action::Service]),
        joystick: "",
    },
];

/// The keys of a control of the game in the browser, in HTML.
#[must_use]
pub fn keys_html(control: &Control) -> String {
    ways_html(control.keys, Platform::Web)
}

/// Keys in HTML, each in a `<kbd>`, the ways joined by "or".
#[must_use]
pub fn ways_html(keys: Keys, platform: Platform) -> String {
    keys.on(platform)
        .iter()
        .map(|way| way.iter().map(|key| format!("<kbd>{key}</kbd>")).collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join(" or ")
}

/// The touch guide of the game page: the drawing and the word of every control that has a gesture,
/// and the gestures in words for screen readers.
#[must_use]
pub fn gestures(controls: &[Control]) -> (String, String) {
    let shown: Vec<&Control> = controls.iter().filter(|control| !control.icon.is_empty()).collect();
    let items = shown
        .iter()
        .map(|control| {
            format!(
                "    <span><svg viewBox=\"0 0 16 16\" aria-hidden=\"true\">{}</svg>{}</span>",
                control.icon, control.hint
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let label = shown
        .iter()
        .map(|control| format!("{}: {}", control.hint, control.touch))
        .collect::<Vec<_>>()
        .join("; ");
    (items, label)
}

/// The hint on the game page: the first way of every control that has a word for it.
#[must_use]
pub fn hint(controls: &[Control]) -> String {
    controls
        .iter()
        .filter(|control| !control.hint.is_empty())
        .map(|control| format!("{} {}", control.keys.on(Platform::Web)[0].join(" "), control.hint))
        .collect::<Vec<_>>()
        .join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_site_names_every_action_that_has_keys() {
        let named = |keys: Vec<Keys>, action: Action| {
            keys.iter().any(|keys| matches!(keys, Keys::Of(actions) if actions.contains(&action)))
        };
        let web = || POND.iter().chain(GAME).chain(EVERYWHERE).chain(MENU).map(|control| control.keys);
        let amiga = || AMIGA.iter().map(|control| control.keys);
        for action in Action::ALL {
            // The answers are told in the words of the question's control.
            if !matches!(action, Action::Yes | Action::No) {
                let web = named(web().collect(), action);
                assert_eq!(web, !ways(Platform::Web, action).is_empty(), "{action:?}");
                let amiga = named(amiga().collect(), action);
                assert_eq!(amiga, !ways(Platform::Amiga, action).is_empty(), "{action:?}");
            }
        }
    }

    #[test]
    fn the_answers_told_in_words_are_the_games() {
        const YES: Keys = Keys::Of(&[Action::Yes]);
        const NO: Keys = Keys::Of(&[Action::No]);
        // In the browser Enter and Esc answer through the menu's keys, and Q again says yes too.
        assert_eq!(YES.on(Platform::Web), [["Y"], ["Q"]]);
        assert_eq!(NO.on(Platform::Web), [["N"]]);
        assert!(EVERYWHERE[1].action.contains("Y or Enter to leave, N or Esc to stay"));
        assert_eq!(YES.on(Platform::Amiga), [["Y"], ["Q"], ["Enter"]]);
        assert_eq!(NO.on(Platform::Amiga), [["N"], ["Esc"]]);
        assert!(AMIGA[4].action.contains("Y, Q or Return to leave, N or Esc to stay"));
    }

    #[test]
    fn a_way_that_reads_like_another_is_written_once() {
        assert_eq!(Keys::Of(&[Action::Confirm]).on(Platform::Web), [["Enter"], ["Space"]]);
    }

    #[test]
    fn a_group_can_join_the_keys_of_different_actions() {
        assert_eq!(keys_html(&GAME[7]), "<kbd>→</kbd> <kbd>Enter</kbd> or <kbd>←</kbd> <kbd>Esc</kbd>");
    }

    #[test]
    fn keys_are_written_as_kbd_and_ways_joined_by_or() {
        assert_eq!(keys_html(&GAME[0]), "<kbd>←</kbd> <kbd>→</kbd> or <kbd>A</kbd> <kbd>D</kbd>");
    }

    #[test]
    fn the_touch_guide_draws_every_gesture_and_says_it_in_words() {
        let (items, label) = gestures(GAME);
        assert_eq!(items.matches("<svg").count(), 5, "pause has no gesture to draw");
        assert!(label.starts_with("move: Drag sideways"), "{label}");
        assert!(label.ends_with("menu: Touch and hold still for a moment"), "{label}");
    }

    #[test]
    fn the_hint_names_the_first_way_of_every_control_with_a_word() {
        assert_eq!(hint(POND), "↑ ↓ choose · Enter confirm");
        assert_eq!(hint(EVERYWHERE), "M sound · Q quit");
    }
}
