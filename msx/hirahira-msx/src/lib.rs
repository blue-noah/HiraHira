//! HiraHira for the MSX2++, in Rust: for now the ROM of `make -C msx core-check`.
//!
//! It looks for the V9968, and without it says so and stops (ADR 0038). Then it plays the core's
//! reference game and shows its fingerprint. The openMSX script (`msx/tools/core.tcl`) reads the
//! fingerprint from the memory and times every tick: the breakpoints are the calls of [`mark`].

#![no_std]

use core::hash::Hash;

use hirahira_amiga_core::{BUTTONS_SEED, Fingerprint, SEED, TICKS, on_panic, reference_buttons, seal};
use hirahira_core::{Game, Rules};

mod vdp;

unsafe extern "C" {
    /// Does nothing: openMSX stops there to note the time and `what`.
    fn mark(what: u8);
    /// SCREEN 0 by the BIOS, with the interrupts off when it returns.
    fn text_screen();
    /// Writes a character on the text screen by the BIOS.
    fn text_put(character: u8);
}

/// The marks, for `msx/tools/core.tcl`.
mod marks {
    /// The whole game is about to start.
    pub const GAME: u8 = 1;
    /// The game has ended and `RESULT` is written.
    pub const END: u8 = 2;
    /// A tick is about to start.
    pub const TICK: u8 = 3;
    /// A tick has ended.
    pub const TICKED: u8 = 4;
    /// A panic.
    pub const PANIC: u8 = 0xEE;
}

/// The fingerprint, which the openMSX script reads at the end.
#[unsafe(no_mangle)]
pub static mut RESULT: u32 = 0;

fn note(what: u8) {
    // SAFETY: a routine that only returns.
    unsafe { mark(what) };
}

fn write(text: &[u8]) {
    for &character in text {
        // SAFETY: a call of the BIOS, after `text_screen`.
        unsafe { text_put(character) };
    }
}

/// Writes `value` in hexadecimal.
fn write_hex(value: u32) {
    for byte in value.to_be_bytes() {
        for digit in [byte >> 4, byte & 15] {
            write(&[if digit < 10 { b'0' + digit } else { b'A' - 10 + digit }]);
        }
    }
}

/// The start, called by `start.s` with the interrupts off and the variables at zero.
#[unsafe(no_mangle)]
pub extern "C" fn main() -> ! {
    on_panic(|| note(marks::PANIC));
    let v9968 = vdp::unlock();
    // SAFETY: a call of the BIOS, which is in page 0.
    unsafe { text_screen() };
    write(b"HiraHira\r\n\r\n");
    if !v9968 {
        write(b"This game needs the V9968,\r\nthe VDP of the MSX2++.");
        stop();
    }
    write(b"Core check: ");
    let value = reference_game();
    write_hex(value);
    // SAFETY: written once, and read only by openMSX.
    unsafe { core::ptr::addr_of_mut!(RESULT).write_volatile(value) };
    note(marks::END);
    stop()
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

fn stop() -> ! {
    loop {}
}
