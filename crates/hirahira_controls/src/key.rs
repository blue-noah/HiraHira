//! A key, with its name on each keyboard.

/// A key the games know, by its place on the international keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs, reason = "the names are the keys'")]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    A,
    D,
    M,
    N,
    P,
    Q,
    S,
    W,
    X,
    Y,
    Z,
    Escape,
    /// Enter, or Return.
    Enter,
    /// Enter on the keypad.
    NumpadEnter,
    Space,
}

impl Key {
    /// All of them.
    pub const ALL: [Self; 19] = [
        Self::Left,
        Self::Right,
        Self::Up,
        Self::Down,
        Self::A,
        Self::D,
        Self::M,
        Self::N,
        Self::P,
        Self::Q,
        Self::S,
        Self::W,
        Self::X,
        Self::Y,
        Self::Z,
        Self::Escape,
        Self::Enter,
        Self::NumpadEnter,
        Self::Space,
    ];

    /// What is printed on the keycap. The two Enter have the same.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Left => "←",
            Self::Right => "→",
            Self::Up => "↑",
            Self::Down => "↓",
            Self::A => "A",
            Self::D => "D",
            Self::M => "M",
            Self::N => "N",
            Self::P => "P",
            Self::Q => "Q",
            Self::S => "S",
            Self::W => "W",
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
            Self::Escape => "Esc",
            Self::Enter | Self::NumpadEnter => "Enter",
            Self::Space => "Space",
        }
    }

    /// The name in the browser's `KeyboardEvent.code`, the same as winit's `KeyCode`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Left => "ArrowLeft",
            Self::Right => "ArrowRight",
            Self::Up => "ArrowUp",
            Self::Down => "ArrowDown",
            Self::A => "KeyA",
            Self::D => "KeyD",
            Self::M => "KeyM",
            Self::N => "KeyN",
            Self::P => "KeyP",
            Self::Q => "KeyQ",
            Self::S => "KeyS",
            Self::W => "KeyW",
            Self::X => "KeyX",
            Self::Y => "KeyY",
            Self::Z => "KeyZ",
            Self::Escape => "Escape",
            Self::Enter => "Enter",
            Self::NumpadEnter => "NumpadEnter",
            Self::Space => "Space",
        }
    }

    /// The raw code of the Amiga's keyboard, as in `IDCMP_RAWKEY`, without the release bit.
    #[must_use]
    pub const fn amiga(self) -> u8 {
        match self {
            Self::Q => 0x10,
            Self::W => 0x11,
            Self::Y => 0x15,
            Self::P => 0x19,
            Self::A => 0x20,
            Self::S => 0x21,
            Self::D => 0x22,
            Self::Z => 0x31,
            Self::X => 0x32,
            Self::N => 0x36,
            Self::M => 0x37,
            Self::Space => 0x40,
            Self::NumpadEnter => 0x43,
            Self::Enter => 0x44,
            Self::Escape => 0x45,
            Self::Up => 0x4C,
            Self::Down => 0x4D,
            Self::Right => 0x4E,
            Self::Left => 0x4F,
        }
    }

    /// The row and the bit in the MSX's keyboard matrix, with the letters where the international
    /// keyboard has them. The MSX's keypad has no Enter.
    #[must_use]
    pub const fn msx(self) -> Option<(u8, u8)> {
        Some(match self {
            Self::A => (2, 6),
            Self::D => (3, 1),
            Self::M => (4, 2),
            Self::N => (4, 3),
            Self::P => (4, 5),
            Self::Q => (4, 6),
            Self::S => (5, 0),
            Self::W => (5, 4),
            Self::X => (5, 5),
            Self::Y => (5, 6),
            Self::Z => (5, 7),
            Self::Escape => (7, 2),
            Self::Enter => (7, 7),
            Self::Space => (8, 0),
            Self::Left => (8, 4),
            Self::Up => (8, 5),
            Self::Down => (8, 6),
            Self::Right => (8, 7),
            Self::NumpadEnter => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_its_own_name_and_codes() {
        for (index, key) in Key::ALL.into_iter().enumerate() {
            assert_eq!(key as usize, index, "ALL is in the order of the keys");
            for other in &Key::ALL[..index] {
                assert_ne!(key.code(), other.code());
                assert_ne!(key.amiga(), other.amiga(), "{key:?} {other:?}");
                assert_ne!(key.msx(), other.msx(), "{key:?} {other:?}");
            }
        }
    }

    #[test]
    fn the_letters_follow_the_matrix_and_the_labels_their_keycaps() {
        for key in Key::ALL {
            let name = key.code();
            if let Some(letter) = name.strip_prefix("Key") {
                assert_eq!(key.label(), letter);
                // The MSX's matrix has the letters in alphabetical order, eight a row.
                let place = letter.as_bytes()[0] - b'A' + 2 * 8 + 6;
                assert_eq!(key.msx(), Some((place / 8, place % 8)), "{key:?}");
            }
        }
        let others = [Key::Left, Key::Right, Key::Up, Key::Down, Key::Escape, Key::Enter, Key::Space];
        assert_eq!(others.map(Key::label), ["←", "→", "↑", "↓", "Esc", "Enter", "Space"]);
        assert_eq!(Key::NumpadEnter.label(), Key::Enter.label());
        assert_eq!(Key::NumpadEnter.msx(), None);
    }
}
