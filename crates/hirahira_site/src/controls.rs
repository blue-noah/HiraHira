//! The controls, the one place the site describes them: the landing page's tables, the hint on the
//! game page and the printed manual are all written from here. The keys themselves live in the app
//! (`crates/hirahira/src/keyboard.rs` and `app.rs`); a test checks that every key named here is
//! still one the app reads, so a key cannot disappear from the game and stay on the site.
//!
//! The Amiga 1200 version reads its own keys, by raw key code (`amiga/hirahira-amiga/src`): they
//! are in [`AMIGA`], with the joystick, and a test checks them against the Amiga game's sources in
//! the same way.

/// A key, as it is printed on the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// ←
    Left,
    /// →
    Right,
    /// ↑
    Up,
    /// ↓
    Down,
    /// A letter key.
    Letter(char),
    /// Esc.
    Escape,
    /// Enter, or Return.
    Enter,
    /// The space bar.
    Space,
}

impl Key {
    /// The key's label, as on the keycap.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Left => "←".into(),
            Self::Right => "→".into(),
            Self::Up => "↑".into(),
            Self::Down => "↓".into(),
            Self::Letter(letter) => letter.to_string(),
            Self::Escape => "Esc".into(),
            Self::Enter => "Enter".into(),
            Self::Space => "Space".into(),
        }
    }

    /// The name the app gives the key: winit's `KeyCode`.
    #[must_use]
    pub fn code(self) -> String {
        match self {
            Self::Left => "ArrowLeft".into(),
            Self::Right => "ArrowRight".into(),
            Self::Up => "ArrowUp".into(),
            Self::Down => "ArrowDown".into(),
            Self::Letter(letter) => format!("Key{letter}"),
            Self::Escape => "Escape".into(),
            Self::Enter => "Enter".into(),
            Self::Space => "Space".into(),
        }
    }

    /// The Amiga keyboard's raw key code, as the Amiga game reads it from `IDCMP_RAWKEY`.
    ///
    /// # Panics
    ///
    /// A letter the site never names for the Amiga: a mistake in [`AMIGA`], caught by its tests.
    #[must_use]
    pub fn amiga_code(self) -> u8 {
        match self {
            Self::Left => 0x4F,
            Self::Right => 0x4E,
            Self::Up => 0x4C,
            Self::Down => 0x4D,
            Self::Escape => 0x45,
            Self::Enter => 0x44,
            Self::Space => 0x40,
            Self::Letter(letter) => match letter {
                'Q' => 0x10,
                'Y' => 0x15,
                'S' => 0x21,
                'D' => 0x22,
                'Z' => 0x31,
                'X' => 0x32,
                'N' => 0x36,
                _ => panic!("no Amiga raw code for the letter {letter}"),
            },
        }
    }
}

/// An action and the ways to do it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Control {
    /// What it does, in a few words.
    pub action: &'static str,
    /// The keys: each group is one way, its keys together, like "← →" or "A D".
    pub keys: &'static [&'static [Key]],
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

use Key::{Down, Enter, Escape, Left, Letter, Right, Space, Up};

/// On the title pond (ADR 0028).
pub const POND: &[Control] = &[
    Control {
        action: "Choose a petal",
        keys: &[&[Up, Down], &[Letter('W'), Letter('S')], &[Left, Right]],
        mouse: "Point at it",
        touch: "",
        hint: "choose",
        icon: "",
    },
    Control {
        action: "Take the chosen petal: Play, Settings, Scores or Quit",
        keys: &[&[Enter], &[Space]],
        mouse: "Click it",
        touch: "Tap it",
        hint: "confirm",
        icon: "",
    },
    Control {
        action: "In the scores, turn to the table for fewer or more blossoms",
        keys: &[&[Left, Right], &[Letter('A'), Letter('D')]],
        mouse: "Click the \u{2039} \u{203a}",
        touch: "Tap them, or swipe sideways",
        hint: "",
        icon: "",
    },
    Control {
        action: "Back from the settings or the scores to the pond",
        keys: &[&[Escape]],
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
        keys: &[&[Left, Right], &[Letter('A'), Letter('D')]],
        mouse: "",
        touch: "Drag sideways: one column for each cell your finger travels",
        hint: "move",
        icon: r#"<path d="M2 8h12M5 5 2 8l3 3M11 5l3 3-3 3"/>"#,
    },
    Control {
        action: "Rotate clockwise",
        keys: &[&[Up], &[Letter('X')]],
        mouse: "",
        touch: "Tap anywhere",
        hint: "rotate",
        icon: r#"<circle cx="8" cy="8" r="3"/>"#,
    },
    Control {
        action: "Rotate anticlockwise",
        keys: &[&[Letter('Z')]],
        mouse: "",
        touch: "Tap with two fingers",
        hint: "rotate back",
        icon: r#"<circle cx="5" cy="8" r="2.4"/><circle cx="11" cy="8" r="2.4"/>"#,
    },
    Control {
        action: "Drop faster",
        keys: &[&[Down], &[Letter('S')]],
        mouse: "",
        touch: "Drag down and hold",
        hint: "drop faster",
        icon: r#"<path d="M8 2v12M5 11l3 3 3-3"/>"#,
    },
    Control {
        action: "Open the menu, or go back to the game",
        keys: &[&[Escape]],
        mouse: "",
        touch: "Touch and hold still for a moment",
        hint: "menu",
        icon: r#"<circle cx="8" cy="8" r="2"/><circle cx="8" cy="8" r="5.5" stroke-dasharray="2 2"/>"#,
    },
    Control {
        action: "Pause and resume: the garden fades to grey and keeps breathing",
        keys: &[&[Letter('P')]],
        mouse: "",
        touch: "Pauses by itself when you leave the page; tap to resume",
        hint: "pause",
        icon: "",
    },
    Control {
        action: "When a season enters the high scores, change the letter of your initials",
        keys: &[&[Up, Down], &[Letter('W'), Letter('S')]],
        mouse: "",
        touch: "Swipe up or down",
        hint: "",
        icon: "",
    },
    Control {
        action: "Go on to the next letter, or back; Enter on the third writes them, and Enter again plays on",
        keys: &[&[Right, Enter], &[Left, Escape]],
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
        keys: &[&[Letter('M')]],
        mouse: "",
        touch: "",
        hint: "sound",
        icon: "",
    },
    Control {
        action: "Quit: a small scroll asks first, Y or Enter to leave, N or Esc to stay; you come back to \
                 the landing page",
        keys: &[&[Letter('Q')]],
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
        keys: &[&[Up, Down], &[Letter('W'), Letter('S')]],
        mouse: "Point at it",
        touch: "",
        hint: "",
        icon: "",
    },
    Control {
        action: "Change its value",
        keys: &[&[Left, Right], &[Letter('A'), Letter('D')]],
        mouse: "Click what you want",
        touch: "Tap what you want, or the ‹ › beside a value",
        hint: "",
        icon: "",
    },
    Control {
        action: "Play, from the Play row; switch Ambience or Sound",
        keys: &[&[Enter], &[Space]],
        mouse: "Click it",
        touch: "Tap it",
        hint: "",
        icon: "",
    },
    Control {
        action: "Go back to the game, or to the pond",
        keys: &[&[Escape]],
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
    /// The keys: each group is one way, its keys together.
    pub keys: &'static [&'static [Key]],
    /// With the joystick, or the CD32 pad; empty when the joystick does not do it.
    pub joystick: &'static str,
}

/// On the Amiga 1200 (`amiga/hirahira-amiga/src/controls.rs`, `question.rs` and `debug.rs`): the
/// game, without the menu and the pond of the other versions. A and D do not move the pair there,
/// because D belongs to the debug layer.
pub const AMIGA: &[AmigaControl] = &[
    AmigaControl { action: "Move left / right", keys: &[&[Left, Right]], joystick: "Left / right" },
    AmigaControl { action: "Rotate clockwise", keys: &[&[Up], &[Letter('X')]], joystick: "Fire, or up" },
    AmigaControl {
        action: "Rotate anticlockwise",
        keys: &[&[Letter('Z')]],
        joystick: "The blue button of a CD32 pad",
    },
    AmigaControl { action: "Drop faster", keys: &[&[Down], &[Letter('S')]], joystick: "Down" },
    AmigaControl {
        action: "Quit, after a question: a washi card below the ema asks, Y, Q or Return to leave, N or \
                 Esc to stay",
        keys: &[&[Letter('Q')]],
        joystick: "",
    },
    AmigaControl { action: "Quit at once", keys: &[&[Escape]], joystick: "" },
    AmigaControl {
        action: "The service ema, for the curious: what each field costs; again for its second page, or to hide it",
        keys: &[&[Letter('D')]],
        joystick: "",
    },
];

/// The keys of a control in HTML, each in a `<kbd>`, the ways joined by "or".
#[must_use]
pub fn keys_html(control: &Control) -> String {
    ways_html(control.keys)
}

/// Ways of pressing keys in HTML, each key in a `<kbd>`, the ways joined by "or".
#[must_use]
pub fn ways_html(keys: &[&[Key]]) -> String {
    keys.iter()
        .map(|way| way.iter().map(|key| format!("<kbd>{}</kbd>", key.label())).collect::<Vec<_>>().join(" "))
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
        .map(|control| {
            let keys: Vec<String> = control.keys[0].iter().map(|key| key.label()).collect();
            format!("{} {}", keys.join(" "), control.hint)
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The app's key handling: the keys the game reads are named in these two files.
    const APP: [&str; 2] =
        [include_str!("../../hirahira/src/keyboard.rs"), include_str!("../../hirahira/src/app.rs")];

    #[test]
    fn every_key_named_on_the_site_is_one_the_app_reads() {
        for control in POND.iter().chain(GAME).chain(EVERYWHERE).chain(MENU) {
            for key in control.keys.iter().flat_map(|way| way.iter()) {
                let code = format!("KeyCode::{}", key.code());
                assert!(APP.iter().any(|source| source.contains(&code)), "{}: {code}", control.action);
            }
        }
    }

    /// The Amiga game's key handling: the raw codes it reads are written in these files.
    const AMIGA_GAME: [&str; 3] = [
        include_str!("../../../amiga/hirahira-amiga/src/controls.rs"),
        include_str!("../../../amiga/hirahira-amiga/src/question.rs"),
        include_str!("../../../amiga/hirahira-amiga/src/debug.rs"),
    ];

    #[test]
    fn every_amiga_key_named_on_the_site_is_one_the_amiga_game_reads() {
        for control in AMIGA {
            for key in control.keys.iter().flat_map(|way| way.iter()) {
                let code = format!("0x{:02X}", key.amiga_code());
                assert!(AMIGA_GAME.iter().any(|source| source.contains(&code)), "{}: {code}", control.action);
            }
        }
        // The answers to the question, named in its action.
        for key in [Letter('Y'), Letter('N'), Enter] {
            assert!(AMIGA_GAME[1].contains(&format!("0x{:02X}", key.amiga_code())), "{key:?}");
        }
        assert_eq!(Space.amiga_code(), 0x40);
    }

    #[test]
    #[should_panic(expected = "no Amiga raw code for the letter W")]
    fn a_letter_without_an_amiga_code_is_a_mistake() {
        let _ = Letter('W').amiga_code();
    }

    #[test]
    fn keys_are_labelled_like_their_keycaps() {
        let labels: Vec<String> = [Left, Right, Up, Down, Letter('Q'), Escape, Enter, Space]
            .iter()
            .map(|key| key.label())
            .collect();
        assert_eq!(labels, ["←", "→", "↑", "↓", "Q", "Esc", "Enter", "Space"]);
        let codes: Vec<String> =
            [Left, Right, Up, Down, Letter('Q'), Escape, Enter, Space].iter().map(|key| key.code()).collect();
        assert_eq!(
            codes,
            ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "KeyQ", "Escape", "Enter", "Space"]
        );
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
