//! From the pressed keys to the buttons of the game, the keys of the menu and the answers to the
//! question before quitting. Which key does what is in `hirahira_controls`.

use hirahira_controls::{Action, Key, Platform, Scope, ways};
use hirahira_core::Buttons;
use hirahira_game::{Answer, Press};
use winit::keyboard::{KeyCode, ModifiersState};

/// The keys held down right now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Keyboard {
    held: Vec<KeyCode>,
    /// The keys pressed since the last tick, even if they are up again: a tap between two frames counts.
    tapped: Vec<KeyCode>,
    /// Command, Control or Alt is held down.
    shortcut: bool,
}

impl Keyboard {
    /// A key was pressed or released.
    pub(crate) fn set(&mut self, key: KeyCode, pressed: bool) {
        self.held.retain(|held| *held != key);
        if pressed {
            self.held.push(key);
            self.tapped.push(key);
        }
    }

    /// Forgets all keys, when the window loses focus.
    pub(crate) fn release_all(&mut self) {
        self.held.clear();
        self.tapped.clear();
    }

    /// The modifiers held down are now `state`. macOS does not tell when a key goes up under Command:
    /// the held ones are let go.
    pub(crate) fn modified(&mut self, state: ModifiersState) {
        self.shortcut = state.super_key() || state.control_key() || state.alt_key();
        if self.shortcut {
            self.release_all();
        }
    }

    /// A key pressed now is a shortcut of the system or of the browser, not of the game.
    pub(crate) const fn is_shortcut(&self) -> bool {
        self.shortcut
    }

    /// The buttons of a tick: the keys held down and those tapped since the tick before.
    pub(crate) fn tick(&mut self) -> Buttons {
        let tapped = std::mem::take(&mut self.tapped);
        tapped.iter().filter_map(|key| button(*key)).fold(self.buttons(), Buttons::with)
    }

    /// The buttons matching the keys held down.
    pub(crate) fn buttons(&self) -> Buttons {
        self.held.iter().filter_map(|key| button(*key)).fold(Buttons::NONE, Buttons::with)
    }
}

/// What is written on the first key that does `action`.
pub(crate) const fn label(action: Action) -> &'static str {
    ways(PLATFORM, action)[0][0].label()
}

/// The names of `buttons`, for the telemetry: `none`, or the names of those held.
pub(crate) fn names(buttons: Buttons) -> String {
    let all = [
        (Buttons::LEFT, "left"),
        (Buttons::RIGHT, "right"),
        (Buttons::ROTATE_CLOCKWISE, "clockwise"),
        (Buttons::ROTATE_COUNTER_CLOCKWISE, "counterclockwise"),
        (Buttons::SOFT_DROP, "drop"),
    ];
    let held: Vec<_> =
        all.into_iter().filter(|(button, _)| buttons.contains(*button)).map(|(_, name)| name).collect();
    if held.is_empty() { "none".to_owned() } else { held.join(",") }
}

/// Where this program runs, for the table of the keys.
const PLATFORM: Platform = if cfg!(target_arch = "wasm32") { Platform::Web } else { Platform::Desktop };

/// The table's name of a key of winit's; none if no action has it.
const fn named(key: KeyCode) -> Option<Key> {
    Some(match key {
        KeyCode::ArrowLeft => Key::Left,
        KeyCode::ArrowRight => Key::Right,
        KeyCode::ArrowUp => Key::Up,
        KeyCode::ArrowDown => Key::Down,
        KeyCode::KeyA => Key::A,
        KeyCode::KeyD => Key::D,
        KeyCode::KeyM => Key::M,
        KeyCode::KeyN => Key::N,
        KeyCode::KeyP => Key::P,
        KeyCode::KeyQ => Key::Q,
        KeyCode::KeyS => Key::S,
        KeyCode::KeyW => Key::W,
        KeyCode::KeyX => Key::X,
        KeyCode::KeyY => Key::Y,
        KeyCode::KeyZ => Key::Z,
        KeyCode::Escape => Key::Escape,
        KeyCode::Enter => Key::Enter,
        KeyCode::NumpadEnter => Key::NumpadEnter,
        KeyCode::Space => Key::Space,
        _ => return None,
    })
}

/// What a key does in `scope`, with its place among the directions of the action: 0 is left or up.
fn action(scope: Scope, key: KeyCode) -> Option<(Action, usize)> {
    named(key).and_then(|key| hirahira_controls::action(PLATFORM, scope, key))
}

/// The button of the game under a key.
fn button(key: KeyCode) -> Option<Buttons> {
    match action(Scope::Game, key)? {
        (Action::Move, 0) => Some(Buttons::LEFT),
        (Action::Move, _) => Some(Buttons::RIGHT),
        (Action::SoftDrop, _) => Some(Buttons::SOFT_DROP),
        (Action::RotateClockwise, _) => Some(Buttons::ROTATE_CLOCKWISE),
        (Action::RotateCounterClockwise, _) => Some(Buttons::ROTATE_COUNTER_CLOCKWISE),
        _ => None,
    }
}

/// True if the key does `wanted`, an action without directions.
pub(crate) fn does(key: KeyCode, wanted: Action) -> bool {
    action(wanted.scope(), key).is_some_and(|(action, _)| action == wanted)
}

/// The keys that answer the question straight away. Esc and Enter answer through [`menu_press`],
/// like in the menu.
pub(crate) fn answer(key: KeyCode) -> Option<Answer> {
    match action(Scope::Question, key)? {
        (Action::Yes, _) => Some(Answer::Yes),
        (Action::No, _) => Some(Answer::No),
        _ => None,
    }
}

/// The key of the menu, of the title pond and of the scores.
pub(crate) fn menu_press(key: KeyCode) -> Option<Press> {
    match action(Scope::Menu, key)? {
        (Action::ChooseRow, 0) => Some(Press::Up),
        (Action::ChooseRow, _) => Some(Press::Down),
        (Action::ChangeValue, 0) => Some(Press::Left),
        (Action::ChangeValue, _) => Some(Press::Right),
        (Action::Confirm, _) => Some(Press::Confirm),
        (Action::Back, _) => Some(Press::Back),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_keys_become_buttons() {
        let mut keyboard = Keyboard::default();
        assert_eq!(keyboard.buttons(), Buttons::NONE);
        keyboard.set(KeyCode::ArrowLeft, true);
        keyboard.set(KeyCode::KeyX, true);
        keyboard.set(KeyCode::Space, true);
        assert_eq!(keyboard.buttons(), Buttons::LEFT.with(Buttons::ROTATE_CLOCKWISE));
        keyboard.set(KeyCode::ArrowLeft, false);
        assert_eq!(keyboard.buttons(), Buttons::ROTATE_CLOCKWISE);
    }

    #[test]
    fn the_held_buttons_have_names() {
        assert_eq!(names(Buttons::NONE), "none");
        assert_eq!(names(Buttons::LEFT.with(Buttons::SOFT_DROP)), "left,drop");
    }

    #[test]
    fn a_repeated_press_counts_once() {
        let mut keyboard = Keyboard::default();
        keyboard.set(KeyCode::KeyA, true);
        keyboard.set(KeyCode::KeyA, true);
        keyboard.set(KeyCode::KeyA, false);
        assert_eq!(keyboard.buttons(), Buttons::NONE);
    }

    #[test]
    fn a_tap_between_two_ticks_lasts_one_tick() {
        let mut keyboard = Keyboard::default();
        keyboard.set(KeyCode::ArrowLeft, true);
        keyboard.set(KeyCode::ArrowLeft, false);
        assert_eq!(keyboard.tick(), Buttons::LEFT);
        assert_eq!(keyboard.tick(), Buttons::NONE);
        keyboard.set(KeyCode::KeyX, true);
        assert_eq!(keyboard.tick(), Buttons::ROTATE_CLOCKWISE);
        assert_eq!(keyboard.tick(), Buttons::ROTATE_CLOCKWISE, "a held key stays");
    }

    #[test]
    fn a_shortcut_is_not_for_the_game() {
        let mut keyboard = Keyboard::default();
        keyboard.set(KeyCode::ArrowLeft, true);
        keyboard.modified(ModifiersState::SHIFT);
        assert!(!keyboard.is_shortcut());
        keyboard.modified(ModifiersState::SUPER);
        assert!(keyboard.is_shortcut());
        assert_eq!(keyboard.tick(), Buttons::NONE, "the held keys are let go");
        keyboard.modified(ModifiersState::empty());
        assert_eq!(keyboard, Keyboard::default());
    }

    #[test]
    fn losing_focus_releases_everything() {
        let mut keyboard = Keyboard::default();
        keyboard.set(KeyCode::ArrowDown, true);
        keyboard.release_all();
        assert_eq!(keyboard, Keyboard::default());
    }

    #[test]
    fn every_action_has_its_keys() {
        let pairs = [
            (KeyCode::KeyA, Buttons::LEFT),
            (KeyCode::ArrowRight, Buttons::RIGHT),
            (KeyCode::KeyD, Buttons::RIGHT),
            (KeyCode::ArrowDown, Buttons::SOFT_DROP),
            (KeyCode::KeyS, Buttons::SOFT_DROP),
            (KeyCode::ArrowUp, Buttons::ROTATE_CLOCKWISE),
            (KeyCode::KeyX, Buttons::ROTATE_CLOCKWISE),
            (KeyCode::KeyZ, Buttons::ROTATE_COUNTER_CLOCKWISE),
        ];
        for (key, expected) in pairs {
            assert_eq!(button(key), Some(expected), "{key:?}");
        }
    }

    #[test]
    fn up_and_x_rotate_clockwise_z_anticlockwise_and_w_and_q_do_not_rotate() {
        assert_eq!(button(KeyCode::ArrowUp), Some(Buttons::ROTATE_CLOCKWISE));
        assert_eq!(button(KeyCode::KeyX), Some(Buttons::ROTATE_CLOCKWISE));
        assert_eq!(button(KeyCode::KeyZ), Some(Buttons::ROTATE_COUNTER_CLOCKWISE));
        assert_eq!(button(KeyCode::KeyW), None, "W only goes up in the menu");
        assert_eq!(button(KeyCode::KeyQ), None);
        let mut keyboard = Keyboard::default();
        keyboard.set(KeyCode::KeyW, true);
        keyboard.set(KeyCode::KeyQ, true);
        assert_eq!(keyboard.buttons(), Buttons::NONE);
    }

    #[test]
    fn the_table_and_winit_give_the_keys_the_same_names() {
        let codes = [
            KeyCode::ArrowLeft,
            KeyCode::ArrowRight,
            KeyCode::ArrowUp,
            KeyCode::ArrowDown,
            KeyCode::KeyA,
            KeyCode::KeyD,
            KeyCode::KeyM,
            KeyCode::KeyN,
            KeyCode::KeyP,
            KeyCode::KeyQ,
            KeyCode::KeyS,
            KeyCode::KeyW,
            KeyCode::KeyX,
            KeyCode::KeyY,
            KeyCode::KeyZ,
            KeyCode::Escape,
            KeyCode::Enter,
            KeyCode::NumpadEnter,
            KeyCode::Space,
        ];
        let keys: Vec<Key> = codes.iter().filter_map(|code| named(*code)).collect();
        assert_eq!(keys, Key::ALL);
        for (code, key) in codes.iter().zip(keys) {
            assert_eq!(format!("{code:?}"), key.code());
        }
        assert_eq!(named(KeyCode::KeyB), None);
    }

    #[test]
    fn escape_opens_the_menu_p_pauses_m_is_the_sound_and_q_asks() {
        let pairs = [
            (KeyCode::Escape, Action::OpenMenu),
            (KeyCode::KeyP, Action::Pause),
            (KeyCode::KeyM, Action::Sound),
            (KeyCode::KeyQ, Action::Quit),
        ];
        for (key, expected) in pairs {
            for (_, wanted) in pairs {
                assert_eq!(does(key, wanted), wanted == expected, "{key:?} {wanted:?}");
            }
            assert_eq!(button(key), None, "{key:?}");
        }
    }

    #[test]
    fn y_and_q_again_quit_and_n_stays() {
        assert_eq!(answer(KeyCode::KeyY), Some(Answer::Yes));
        assert_eq!(answer(KeyCode::KeyQ), Some(Answer::Yes), "Q twice confirms");
        assert_eq!(answer(KeyCode::KeyN), Some(Answer::No));
        for other in [KeyCode::KeyZ, KeyCode::Escape, KeyCode::Enter, KeyCode::KeyM] {
            assert_eq!(answer(other), None, "{other:?}");
        }
    }

    #[test]
    fn q_asks_and_no_longer_rotates() {
        assert_eq!(button(KeyCode::KeyQ), None);
        assert_eq!(menu_press(KeyCode::KeyQ), None, "in the menu it does not move the choice either");
    }

    #[test]
    fn the_menu_answers_to_the_arrows_wasd_enter_space_and_escape() {
        let pairs = [
            (KeyCode::ArrowUp, Press::Up),
            (KeyCode::KeyW, Press::Up),
            (KeyCode::ArrowDown, Press::Down),
            (KeyCode::KeyS, Press::Down),
            (KeyCode::ArrowLeft, Press::Left),
            (KeyCode::KeyA, Press::Left),
            (KeyCode::ArrowRight, Press::Right),
            (KeyCode::KeyD, Press::Right),
            (KeyCode::Enter, Press::Confirm),
            (KeyCode::NumpadEnter, Press::Confirm),
            (KeyCode::Space, Press::Confirm),
            (KeyCode::Escape, Press::Back),
        ];
        for (key, expected) in pairs {
            assert_eq!(menu_press(key), Some(expected), "{key:?}");
        }
        assert_eq!(menu_press(KeyCode::KeyP), None, "pause is not a menu key");
    }
}
