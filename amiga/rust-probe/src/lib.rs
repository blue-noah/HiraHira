//! La partita di riferimento del core, tutta in Rust, su un Amiga.
//!
//! AmigaDOS chiama `_start` come una funzione C, senza libnix: niente librerie del sistema, solo
//! il core e il calcolo. Il risultato esce in due modi:
//!
//! - il codice di uscita: 0 se l'impronta è quella del Mac, 10 se è diversa, 5 se è giusta ma il
//!   caso minimo dell'errore del backend sbaglia ancora;
//! - in un emulatore con la trappola uaelib di WinUAE, come Copperline, una riga sulla console
//!   dell'host per l'impronta e una per il caso minimo, con la porta di debug a `$BFFF00`.
//!
//! Il caso minimo è `checked_add_signed` su `u8` in un ciclo: con LLVM 23.1.7 il backend m68k
//! mette una `move.l` tra il confronto e il salto, e la `move` cambia i flag (piano, sezione
//! "La prova di Rust").

#![no_std]

use core::hint::black_box;

use hirahira_amiga_core::{REFERENCE_FINGERPRINT, reference_game};

/// La trappola uaelib: c'è solo negli emulatori, dove `$F0FF60` contiene `JSR` o la A-line.
const UAELIB: *const u16 = 0x00F0_FF60 as *const u16;
/// La porta di debug di WinUAE e Copperline: argomenti a `$BFFF00`, formato a `$BFFF04`. Su un
/// Amiga vero quegli indirizzi sono registri del CIA-B: si scrive solo se c'è la trappola.
const DEBUG_ARGUMENT: *mut u32 = 0x00BF_FF00 as *mut u32;
const DEBUG_FORMAT: *mut u32 = 0x00BF_FF04 as *mut u32;

fn in_emulator() -> bool {
    // SAFETY: $F0FF60 è nello spazio della ROM estesa, leggibile su ogni Amiga.
    let word = unsafe { core::ptr::read_volatile(UAELIB) };
    word == 0x4EB9 || word == 0xA00E
}

fn print(format: &'static [u8], first: u32, second: u32) {
    if in_emulator() {
        // SAFETY: la porta di debug dell'emulatore; il formato finisce con uno zero.
        unsafe {
            core::ptr::write_volatile(DEBUG_ARGUMENT, first);
            core::ptr::write_volatile(DEBUG_ARGUMENT, second);
            core::ptr::write_volatile(DEBUG_FORMAT, format.as_ptr() as u32);
        }
    }
}

/// Il caso minimo dell'errore: quante somme di `checked_add_signed` sbagliano su 9. Ogni
/// somma va alla porta di debug, come nel ciclo in cui l'errore è stato trovato.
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

/// Il valore stampato per una somma che esce dagli `u8`.
const NONE: u32 = 0xFFFF;

/// Il punto d'ingresso, chiamato da AmigaDOS.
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
