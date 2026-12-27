//! HiraHira for the MSX2++, in Rust (ADR 0038, plan `docs/plans/msx-port.md`).
//!
//! It looks for the V9968, and without it says so and stops. Then it plays: [`play`] is the loop,
//! [`menu`] what comes before and after a game, [`cartridge`] what stays when the MSX is off, [`screen`] what is seen, with the [`field`], the
//! [`seasons`] and the [`sprites`], [`sound`] what is heard, [`controls`] the keyboard and the
//! joystick, [`vdp`] the V9968. With the
//! feature `core-check` it plays the core's reference game instead ([`check`]).
//!
//! The openMSX scripts (`msx/tools/core.tcl`, `game.tcl`) follow the ROM from the calls of [`mark`].

#![no_std]
#![cfg_attr(not(feature = "core-check"), feature(optimize_attribute))]

use hirahira_amiga_core::on_panic;

#[cfg(not(feature = "core-check"))]
mod cartridge;
#[cfg(feature = "core-check")]
mod check;
#[cfg(not(feature = "core-check"))]
mod controls;
#[cfg(not(feature = "core-check"))]
mod field;
#[cfg(not(feature = "core-check"))]
mod keys;
#[cfg(not(feature = "core-check"))]
mod living;
#[cfg(not(feature = "core-check"))]
mod menu;
#[cfg(not(feature = "core-check"))]
mod motion;
#[cfg(not(feature = "core-check"))]
mod play;
#[cfg(not(feature = "core-check"))]
use play::wait_frames;
#[cfg(not(feature = "core-check"))]
mod screen;
#[cfg(not(feature = "core-check"))]
mod seasons;
#[cfg(not(feature = "core-check"))]
mod sound;
#[cfg(not(feature = "core-check"))]
mod splash;
#[cfg(not(feature = "core-check"))]
mod sprites;
#[cfg_attr(feature = "core-check", allow(dead_code, reason = "the check shows only text"))]
mod vdp;

unsafe extern "C" {
    /// Does nothing: openMSX stops there to note the time and `what`.
    fn mark(what: u8);
    /// SCREEN 0 by the BIOS, with the interrupts off when it returns.
    fn text_screen();
    /// Writes a character on the text screen by the BIOS.
    fn text_put(character: u8);
}

/// The marks, for the openMSX scripts.
#[allow(dead_code, reason = "each ROM has its own")]
mod marks {
    /// The whole game is about to start.
    pub const GAME: u8 = 1;
    /// The check has ended and its result is written.
    pub const END: u8 = 2;
    /// A tick is about to start.
    pub const TICK: u8 = 3;
    /// A tick has ended.
    pub const TICKED: u8 = 4;
    /// The drawing of a frame is about to start.
    pub const DRAW: u8 = 5;
    /// It has ended.
    pub const DRAWN: u8 = 6;
    /// The sounds of a frame are about to go on.
    pub const SOUND: u8 = 7;
    /// They have.
    pub const SOUNDED: u8 = 8;
    /// The menu shows.
    pub const MENU: u8 = 0x10;
    /// The best scores show.
    pub const SCORES: u8 = 0x11;
    /// The question before leaving shows.
    pub const QUESTION: u8 = 0x12;
    /// The game goes on after the question or the pause.
    pub const RESUMED: u8 = 0x13;
    /// The pause shows.
    pub const PAUSED: u8 = 0x14;
    /// The sound is on, or off.
    pub const SOUND_ON: u8 = 0x15;
    pub const SOUND_OFF: u8 = 0x16;
    /// The settings show.
    pub const SETTINGS: u8 = 0x17;
    /// The day of today's garden shows, to be confirmed.
    pub const DAY: u8 = 0x18;
    /// Today's garden has ended.
    pub const ENDED: u8 = 0x19;
    /// The marker is on row 0 of the choices; then the other rows.
    pub const ROW: u8 = 0x40;
    /// The first code of the ROM runs, after the BIOS.
    pub const BEGUN: u8 = 0x20;
    /// The loader's picture shows.
    pub const PICTURE: u8 = 0x21;
    /// The loader has ended.
    pub const OPENED: u8 = 0x22;
    /// The next season is all in the VRAM.
    pub const LOADED: u8 = 0x23;
    /// The season is about to change.
    pub const CHANGING: u8 = 0x24;
    /// It has changed: the game goes on.
    pub const CHANGED: u8 = 0x25;
    /// A panic.
    pub const PANIC: u8 = 0xEE;
}

/// Calls `routine`, of a module in the far bank of the ROM, and comes back: only from the other modules.
/// `msx/tools/place.py` checks it.
#[cfg(not(feature = "core-check"))]
fn far<T>(routine: extern "C" fn(&mut T), argument: &mut T) {
    unsafe extern "C" {
        fn far_call(routine: *const (), argument: *mut ());
    }
    // SAFETY: the routine gets the reference it wants; `far_call` is in page 1 and puts the bank of
    // the other code back.
    unsafe { far_call(routine as *const (), core::ptr::from_mut(argument).cast()) };
}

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

/// The start, called by `start.s` with the interrupts off and the variables at zero.
#[unsafe(no_mangle)]
pub extern "C" fn main() -> ! {
    note(marks::BEGUN);
    on_panic(|| note(marks::PANIC));
    let v9968 = vdp::find();
    #[cfg(not(feature = "core-check"))]
    if v9968 {
        play::run();
    }
    // SAFETY: a call of the BIOS, which is in page 0.
    unsafe { text_screen() };
    write(b"HiraHira\r\n\r\n");
    if !v9968 {
        write(b"This game needs the V9968,\r\nthe VDP of the MSX2++.");
    }
    #[cfg(feature = "core-check")]
    if v9968 {
        check::run();
    }
    loop {}
}
