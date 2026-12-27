//! The keyboard and the joystick in port 1, read through the tables of [`crate::keys`].

use hirahira_controls::Together;
use hirahira_core::Buttons;

pub use crate::keys::*;

unsafe extern "C" {
    /// A row of the keyboard's matrix: a bit at 0 for each key held down.
    fn key_row(row: u8) -> u8;
    /// The joystick in port 1: from bit 0 up, down, left, right, the two buttons, at 0 if pressed.
    fn joystick() -> u8;
    /// Returns `buttons`. openMSX's script stops there and gives the game buttons of its own.
    fn pressed(buttons: u8) -> u8;
}

/// What the keys held down in a row do: nearly always there are none.
#[inline(always)]
fn row(row: &'static Row) -> u8 {
    // SAFETY: a routine that reads the keyboard.
    let line = unsafe { key_row(row.0) };
    if line == 0xFF { 0 } else { actions(line, &row.1) }
}

/// What the contacts of the joystick do.
#[inline(always)]
fn contacts(meanings: &[u8; 6]) -> u8 {
    // SAFETY: a routine that reads the PSG.
    let line = unsafe { joystick() } | NO_CONTACTS;
    // Nothing touched, now or at the last look: nearly always with the keyboard, and it must cost nothing.
    // SAFETY: only here and in `both`, and the interrupts do not come here.
    if line == 0xFF && unsafe { TOUCHED } == 0 {
        return 0;
    }
    both(!line & (FIRST_BUTTON | SECOND_BUTTON));
    actions(line, meanings)
}

/// Both buttons together ask for the pause, or end it: [`orders`] says it. In a game the second one has
/// already turned the pair back. `down` are the buttons held now.
#[inline(never)]
fn both(down: u8) {
    // SAFETY: only here, in `contacts` and in `orders`, and the interrupts do not come here.
    unsafe {
        TOUCHED = down;
        let buttons = &mut *core::ptr::addr_of_mut!(BUTTONS);
        if buttons.press(down & FIRST_BUTTON != 0, down & SECOND_BUTTON != 0) {
            HELD |= TOGETHER;
        }
    }
}
/// The buttons held at the last look.
static mut TOUCHED: u8 = 0;
static mut BUTTONS: Together = Together::new();
/// The orders held at the last [`orders`], and [`TOGETHER`] if both buttons have gone down since.
static mut HELD: u8 = 0;
const TOGETHER: u8 = 1 << 7;

/// The buttons held down now. It is read at every tick: a loop over the rows takes 0.4 ms more.
pub fn buttons() -> Buttons {
    static ROWS: [Row; 4] = GAME;
    let bits = contacts(&JOYSTICK) | row(&ROWS[0]) | row(&ROWS[1]) | row(&ROWS[2]) | row(&ROWS[3]);
    // SAFETY: a routine that only returns.
    Buttons::from_bits(unsafe { pressed(bits) })
}

/// The keys of the menus held down now. The interrupts are on when it returns.
/// Its only caller is in the far bank, where there is room.
#[inline(always)]
pub fn menu() -> u8 {
    static ROWS: [Row; 6] = MENU;
    ROWS.iter().fold(contacts(&MENU_JOYSTICK), |bits, keys| bits | row(keys))
}

/// The orders whose key has gone down since the last call, or both buttons of the joystick.
#[inline(never)]
pub fn orders() -> u8 {
    static ROWS: [Row; 2] = ORDERS;
    let now = row(&ROWS[0]) | row(&ROWS[1]);
    // SAFETY: only here and in `both`, and the interrupts do not come here.
    let before = unsafe { core::ptr::replace(core::ptr::addr_of_mut!(HELD), now) };
    if before & TOGETHER != 0 {
        return PAUSE;
    }
    now & !before
}
