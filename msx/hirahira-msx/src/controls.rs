//! The keyboard and the joystick in port 1, as the core's buttons.
//!
//! The keys are the Amiga's: the arrows, X and Z to rotate, S also to drop. The space bar and up
//! rotate clockwise too. On the joystick the first button rotates clockwise, the second the other way.

use hirahira_controls::{Action, Platform, ways};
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

/// What the keys of a row do, from `hirahira_controls`; made at compile time. `rows` are all the rows
/// that are read.
const fn row(row: u8, rows: &[u8], actions: &[(Action, usize, u8)]) -> (u8, [u8; 8]) {
    let mut meanings = [0; 8];
    let mut index = 0;
    while index < actions.len() {
        let (action, place, meaning) = actions[index];
        let ways = ways(Platform::Msx, action);
        let mut way = 0;
        while way < ways.len() {
            let (on, bit) = ways[way][place].msx().expect("a key of the MSX");
            let mut read = 0;
            while rows[read] != on {
                read += 1;
                assert!(read < rows.len(), "a key in a row that is not read");
            }
            if on == row {
                meanings[bit as usize] = meaning;
            }
            way += 1;
        }
        index += 1;
    }
    (row, meanings)
}

/// The rows of the matrix that count in a game, S to Z and the space bar with the arrows, and what
/// their keys do.
const KEYS: [(u8, [u8; 8]); 2] = {
    const ACTIONS: &[(Action, usize, u8)] = &[
        (Action::Move, 0, LEFT),
        (Action::Move, 1, RIGHT),
        (Action::RotateClockwise, 0, CLOCKWISE),
        (Action::RotateCounterClockwise, 0, COUNTER_CLOCKWISE),
        (Action::SoftDrop, 0, DROP),
    ];
    const ROWS: &[u8] = &[5, 8];
    [row(5, ROWS, ACTIONS), row(8, ROWS, ACTIONS)]
};
/// What the bits of the joystick do; up does nothing, not to rotate while moving.
const JOYSTICK: [u8; 6] = [0, DROP, LEFT, RIGHT, CLOCKWISE, COUNTER_CLOCKWISE];

/// The bits of the joystick's byte that are not buttons.
const NO_BUTTONS: u8 = 0xC0;

/// The actions of the bits at 0 of `line`. The keys are read at every tick, nearly always with none down.
fn actions(mut line: u8, meanings: &[u8]) -> u8 {
    let mut bits = 0;
    if line == 0xFF {
        return bits;
    }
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
    let mut bits = actions(unsafe { joystick() } | NO_BUTTONS, &JOYSTICK);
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

/// The rows of the matrix that count in the menus: K to R, S to Z, Esc with Return, and the space bar
/// with the arrows.
const MENU_KEYS: [(u8, [u8; 8]); 4] = {
    const ACTIONS: &[(Action, usize, u8)] = &[
        (Action::ChooseRow, 0, UP),
        (Action::ChooseRow, 1, DOWN),
        (Action::Confirm, 0, CHOOSE),
        (Action::Back, 0, BACK),
        (Action::Yes, 0, YES),
        (Action::No, 0, NO),
    ];
    const ROWS: &[u8] = &[4, 5, 7, 8];
    [row(4, ROWS, ACTIONS), row(5, ROWS, ACTIONS), row(7, ROWS, ACTIONS), row(8, ROWS, ACTIONS)]
};
/// What the joystick does in the menus.
const MENU_JOYSTICK: [u8; 6] = [UP, DOWN, 0, 0, CHOOSE, BACK];

/// The keys of the menus held down now. The interrupts are on when it returns.
pub fn menu() -> u8 {
    // SAFETY: routines that read the keyboard and the PSG.
    let mut keys = actions(unsafe { joystick() } | NO_BUTTONS, &MENU_JOYSTICK);
    for (row, meanings) in &MENU_KEYS {
        // SAFETY: as above.
        keys |= actions(unsafe { key_row(*row) }, meanings);
    }
    keys
}

/// Whether Esc is held down, which in a game asks to leave it.
pub fn escape() -> bool {
    const ESCAPE: (u8, u8) = ways(Platform::Msx, Action::OpenMenu)[0][0].msx().expect("a key of the MSX");
    // SAFETY: a routine that reads the keyboard.
    unsafe { key_row(ESCAPE.0) & 1 << ESCAPE.1 == 0 }
}
