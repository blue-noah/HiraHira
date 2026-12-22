//! The ROM of `make -C msx core-check`: the core's reference game, without the game's screen.

use core::hash::Hash;

use hirahira_amiga_core::{BUTTONS_SEED, Fingerprint, SEED, TICKS, reference_buttons, seal};
use hirahira_core::{Game, Rules};

use crate::{marks, note, write};

/// The fingerprint, which the openMSX script reads at the end.
#[unsafe(no_mangle)]
pub static mut RESULT: u32 = 0;

/// Plays, and shows the fingerprint.
pub fn run() {
    write(b"Core check: ");
    let value = reference_game();
    write_hex(value);
    // SAFETY: written once, and read only by openMSX.
    unsafe { core::ptr::addr_of_mut!(RESULT).write_volatile(value) };
    note(marks::END);
}

/// Writes `value` in hexadecimal.
fn write_hex(value: u32) {
    for byte in value.to_be_bytes() {
        for digit in [byte >> 4, byte & 15] {
            write(&[if digit < 10 { b'0' + digit } else { b'A' - 10 + digit }]);
        }
    }
}

/// The game of `hirahira_amiga_core::reference_game`, with every tick between two marks.
fn reference_game() -> u32 {
    note(marks::GAME);
    let mut game = Game::new(Rules::default(), SEED).expect("the default rules are valid");
    let mut buttons = BUTTONS_SEED;
    let mut fingerprint = Fingerprint::new();
    for _ in 0..TICKS {
        let pressed = reference_buttons(&mut buttons);
        note(marks::TICK);
        let events = game.step(pressed);
        note(marks::TICKED);
        for event in events.iter() {
            event.hash(&mut fingerprint);
        }
    }
    seal(&game, fingerprint)
}
