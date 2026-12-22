//! The keyboard and the joystick in port 1, as the core's buttons.
//!
//! The keys are the Amiga's: the arrows, X and Z to rotate, S also to drop. The space bar and up
//! rotate clockwise too. On the joystick the first button rotates clockwise, the second the other way.

use hirahira_core::Buttons;

unsafe extern "C" {
    /// A row of the keyboard's matrix: a bit at 0 for each key held down.
    fn key_row(row: u8) -> u8;
    /// The joystick in port 1: from bit 0 up, down, left, right, the two buttons, at 0 if pressed.
    fn joystick() -> u8;
    /// Returns `buttons`. openMSX's script stops there and gives the game buttons of its own.
    fn pressed(buttons: u8) -> u8;
}

const LEFT: u8 = Buttons::LEFT.bits();
const RIGHT: u8 = Buttons::RIGHT.bits();
const CLOCKWISE: u8 = Buttons::ROTATE_CLOCKWISE.bits();
const COUNTER_CLOCKWISE: u8 = Buttons::ROTATE_COUNTER_CLOCKWISE.bits();
const DROP: u8 = Buttons::SOFT_DROP.bits();

/// The rows of the matrix that count, and what their keys do. The letters are where the
/// international keyboard has them.
const KEYS: [(u8, [u8; 8]); 2] = [
    // S, T, U, V, W, X, Y, Z
    (5, [DROP, 0, 0, 0, 0, CLOCKWISE, 0, COUNTER_CLOCKWISE]),
    // Space, Home, Ins, Del, left, up, down, right
    (8, [CLOCKWISE, 0, 0, 0, LEFT, CLOCKWISE, DROP, RIGHT]),
];
/// What the bits of the joystick do; up does nothing, not to rotate while moving.
const JOYSTICK: [u8; 6] = [0, DROP, LEFT, RIGHT, CLOCKWISE, COUNTER_CLOCKWISE];

/// The actions of the bits at 0 of `line`.
fn actions(mut line: u8, meanings: &[u8]) -> u8 {
    let mut bits = 0;
    for &meaning in meanings {
        if line & 1 == 0 {
            bits |= meaning;
        }
        line >>= 1;
    }
    bits
}

/// The buttons held down now.
pub fn buttons() -> Buttons {
    // SAFETY: routines that read the keyboard and the PSG.
    let mut bits = actions(unsafe { joystick() }, &JOYSTICK);
    for (row, meanings) in &KEYS {
        // SAFETY: as above.
        bits |= actions(unsafe { key_row(*row) }, meanings);
    }
    // SAFETY: a routine that only returns.
    Buttons::from_bits(unsafe { pressed(bits) })
}

/// The keys of the menus.
pub const UP: u8 = 1;
pub const DOWN: u8 = 2;
pub const CHOOSE: u8 = 4;
pub const BACK: u8 = 8;
pub const YES: u8 = 16;
pub const NO: u8 = 32;

/// The rows of the matrix that count in the menus, up to the last key that does.
const MENU_KEYS: [(u8, &[u8]); 4] = [
    // K, L, M, N
    (4, &[0, 0, 0, NO]),
    // S, T, U, V, W, X, Y
    (5, &[0, 0, 0, 0, 0, 0, YES]),
    // F4, F5, Esc, Tab, Stop, BS, Select, Return
    (7, &[0, 0, BACK, 0, 0, 0, 0, CHOOSE]),
    // Space, Home, Ins, Del, left, up, down
    (8, &[CHOOSE, 0, 0, 0, 0, UP, DOWN]),
];
/// What the joystick does in the menus.
const MENU_JOYSTICK: [u8; 6] = [UP, DOWN, 0, 0, CHOOSE, BACK];

/// The keys of the menus held down now. The interrupts are on when it returns.
pub fn menu() -> u8 {
    // SAFETY: routines that read the keyboard and the PSG.
    let mut keys = actions(unsafe { joystick() }, &MENU_JOYSTICK);
    for (row, meanings) in &MENU_KEYS {
        // SAFETY: as above.
        keys |= actions(unsafe { key_row(*row) }, meanings);
    }
    keys
}

/// Whether Esc is held down, which in a game asks to leave it.
pub fn escape() -> bool {
    // SAFETY: a routine that reads the keyboard.
    unsafe { key_row(7) & 4 == 0 }
}
