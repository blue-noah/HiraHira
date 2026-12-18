//! From the pressed keys to the buttons of the game, the keys of the menu and the answers to the
//! question before quitting.

use hirahira_core::Buttons;
use hirahira_game::{Answer, Press};
use winit::keyboard::KeyCode;

/// The keys held down right now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Keyboard {
    held: Vec<KeyCode>,
}

impl Keyboard {
    /// A key was pressed or released.
    pub(crate) fn set(&mut self, key: KeyCode, pressed: bool) {
        self.held.retain(|held| *held != key);
        if pressed {
            self.held.push(key);
        }
    }

    /// Forgets all keys, when the window loses focus.
    pub(crate) fn release_all(&mut self) {
        self.held.clear();
    }

    /// The buttons matching the keys held down.
    pub(crate) fn buttons(&self) -> Buttons {
        self.held.iter().filter_map(|key| button(*key)).fold(Buttons::NONE, Buttons::with)
    }
}

/// Left and right or A and D to move, down or S to drop faster; up or X to rotate clockwise, Z
/// anticlockwise. W rotates no more: in the menu it only goes up.
const fn button(key: KeyCode) -> Option<Buttons> {
    match key {
        KeyCode::ArrowLeft | KeyCode::KeyA => Some(Buttons::LEFT),
        KeyCode::ArrowRight | KeyCode::KeyD => Some(Buttons::RIGHT),
        KeyCode::ArrowDown | KeyCode::KeyS => Some(Buttons::SOFT_DROP),
        KeyCode::ArrowUp | KeyCode::KeyX => Some(Buttons::ROTATE_CLOCKWISE),
        KeyCode::KeyZ => Some(Buttons::ROTATE_COUNTER_CLOCKWISE),
        _ => None,
    }
}

/// The key that asks whether to quit, during the game and in the menu (ADR 0026). It does not
/// rotate.
pub(crate) const QUIT: KeyCode = KeyCode::KeyQ;

/// The keys that answer the question straight away: Y, or Q pressed again, quit; N stays. Esc and
/// Enter answer through [`menu_press`], like in the menu.
pub(crate) const fn answer(key: KeyCode) -> Option<Answer> {
    match key {
        KeyCode::KeyY | QUIT => Some(Answer::Yes),
        KeyCode::KeyN => Some(Answer::No),
        _ => None,
    }
}

/// The menu key: arrows or WASD to choose, Enter or Space to confirm, Esc to go back
/// to the game.
pub(crate) const fn menu_press(key: KeyCode) -> Option<Press> {
    match key {
        KeyCode::ArrowUp | KeyCode::KeyW => Some(Press::Up),
        KeyCode::ArrowDown | KeyCode::KeyS => Some(Press::Down),
        KeyCode::ArrowLeft | KeyCode::KeyA => Some(Press::Left),
        KeyCode::ArrowRight | KeyCode::KeyD => Some(Press::Right),
        KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => Some(Press::Confirm),
        KeyCode::Escape => Some(Press::Back),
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
    fn a_repeated_press_counts_once() {
        let mut keyboard = Keyboard::default();
        keyboard.set(KeyCode::KeyA, true);
        keyboard.set(KeyCode::KeyA, true);
        keyboard.set(KeyCode::KeyA, false);
        assert_eq!(keyboard.buttons(), Buttons::NONE);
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
    fn y_and_q_again_quit_and_n_stays() {
        assert_eq!(QUIT, KeyCode::KeyQ);
        assert_eq!(answer(KeyCode::KeyY), Some(Answer::Yes));
        assert_eq!(answer(KeyCode::KeyQ), Some(Answer::Yes), "Q twice confirms");
        assert_eq!(answer(KeyCode::KeyN), Some(Answer::No));
        for other in [KeyCode::KeyZ, KeyCode::Escape, KeyCode::Enter, KeyCode::KeyM] {
            assert_eq!(answer(other), None, "{other:?}");
        }
    }

    #[test]
    fn q_asks_and_no_longer_rotates() {
        assert_eq!(button(QUIT), None);
        assert_eq!(menu_press(QUIT), None, "in the menu it does not move the choice either");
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
