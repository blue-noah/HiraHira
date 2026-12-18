//! The core's reference game, entirely in Rust, on an Amiga.
//!
//! AmigaDOS calls `_start` like a C function, without libnix: no system libraries, only the core
//! and the computation. The result comes out in two ways:
//!
//! - the exit code: 0 if the fingerprint matches the Mac's, 10 if it differs, 5 if it is right but
//!   the minimal case of the backend bug still goes wrong;
//! - in an emulator with WinUAE's uaelib trap, such as Copperline, one line on the host console
//!   for the fingerprint and one for the minimal case, through the debug port at `$BFFF00`.
//!
//! The minimal case is `checked_add_signed` on `u8` in a loop: with LLVM 23.1.7 the m68k backend
//! puts a `move.l` between the comparison and the branch, and the `move` changes the flags (plan,
//! section 8).

#![no_std]

use core::hint::black_box;

use hirahira_amiga_core::{REFERENCE_FINGERPRINT, reference_game};

/// The uaelib trap: it exists only in emulators, where `$F0FF60` holds `JSR` or the A-line.
const UAELIB: *const u16 = 0x00F0_FF60 as *const u16;
/// The debug port of WinUAE and Copperline: arguments at `$BFFF00`, format at `$BFFF04`. On a
/// real Amiga those addresses are CIA-B registers: they are written only if the trap is there.
const DEBUG_ARGUMENT: *mut u32 = 0x00BF_FF00 as *mut u32;
const DEBUG_FORMAT: *mut u32 = 0x00BF_FF04 as *mut u32;

fn in_emulator() -> bool {
    // SAFETY: $F0FF60 is in the extended ROM space, readable on every Amiga.
    let word = unsafe { core::ptr::read_volatile(UAELIB) };
    word == 0x4EB9 || word == 0xA00E
}

fn print(format: &'static [u8], first: u32, second: u32) {
    if in_emulator() {
        // SAFETY: the emulator's debug port; the format ends with a zero.
        unsafe {
            core::ptr::write_volatile(DEBUG_ARGUMENT, first);
            core::ptr::write_volatile(DEBUG_ARGUMENT, second);
            core::ptr::write_volatile(DEBUG_FORMAT, format.as_ptr() as u32);
        }
    }
}

/// The minimal case of the bug: how many of 9 `checked_add_signed` sums go wrong. Every
/// sum goes to the debug port, as in the loop where the bug was found.
#[inline(never)]
fn miscompiled_sums() -> u32 {
    let mut wrong = 0;
    for index in 0..=2u8 {
        for by in -1..=1i8 {
            let sum = black_box(index).checked_add_signed(black_box(by)).map_or(NONE, u32::from);
            print(b"%ld -> %ld\n\0", u32::from(index), sum);
            let expected = u32::try_from(i16::from(index) + i16::from(by)).unwrap_or(NONE);
            wrong += u32::from(black_box(sum) != expected);
        }
    }
    wrong
}

/// The value printed for a sum that falls outside `u8`.
const NONE: u32 = 0xFFFF;

/// The entry point, called by AmigaDOS.
#[unsafe(no_mangle)]
pub extern "C" fn _start() -> i32 {
    let fingerprint = reference_game();
    print(b"reference game: %08lx, expected %08lx\n\0", fingerprint, REFERENCE_FINGERPRINT);
    let wrong = miscompiled_sums();
    print(b"checked_add_signed: %ld wrong of %ld\n\0", wrong, 9);
    match (fingerprint == REFERENCE_FINGERPRINT, wrong) {
        (true, 0) => 0,
        (true, _) => 5,
        (false, _) => 10,
    }
}
