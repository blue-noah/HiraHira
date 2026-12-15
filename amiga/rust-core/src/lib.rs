//! La partita di riferimento del core di HiraHira come funzione C, per l'Amiga.
//!
//! È la stessa partita del test `the_same_seed_and_buttons_replay_the_same_game` del core: seme
//! 2026, 20 000 tick, pulsanti da uno xorshift a 32 bit con seme 11. L'impronta riassume campo,
//! eventi, punteggio e coppie: se sul 68030 vale quanto sul Mac, le due partite sono identiche.

#![cfg_attr(target_arch = "m68k", no_std)]

use core::hash::{Hash, Hasher};

use hirahira_core::{Buttons, COLUMNS, Column, Game, Position, ROWS, Row, Rules};

/// Il seme della partita di riferimento.
pub const SEED: u32 = 2026;
/// I tick della partita di riferimento: 5 minuti e mezzo a 60 tick al secondo.
pub const TICKS: u32 = 20_000;
/// L'impronta della partita di riferimento giocata dal core sul Mac: l'Amiga deve ritrovarla.
pub const REFERENCE_FINGERPRINT: u32 = 0x8007_F19C;
/// Il seme dei pulsanti premuti a caso.
pub const BUTTONS_SEED: u32 = 11;

/// FNV-1a a 32 bit, uguale su ogni macchina: ogni intero entra come 8 byte little-endian, anche
/// `usize` e `isize`, che sul 68030 sono a 32 bit e sul Mac a 64.
#[derive(Debug)]
pub struct Fingerprint(u32);

impl Fingerprint {
    const OFFSET: u32 = 0x811C_9DC5;
    const PRIME: u32 = 0x0100_0193;

    /// Un'impronta vuota.
    #[must_use]
    pub const fn new() -> Self {
        Self(Self::OFFSET)
    }

    fn mix(&mut self, value: u64) {
        for byte in value.to_le_bytes() {
            self.0 = (self.0 ^ u32::from(byte)).wrapping_mul(Self::PRIME);
        }
    }
}

impl Default for Fingerprint {
    fn default() -> Self {
        Self::new()
    }
}

impl Hasher for Fingerprint {
    fn finish(&self) -> u64 {
        u64::from(self.0)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.mix(u64::from(byte));
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.mix(u64::from(value));
    }

    fn write_u16(&mut self, value: u16) {
        self.mix(u64::from(value));
    }

    fn write_u32(&mut self, value: u32) {
        self.mix(u64::from(value));
    }

    fn write_u64(&mut self, value: u64) {
        self.mix(value);
    }

    fn write_usize(&mut self, value: usize) {
        self.mix(value as u64);
    }

    #[allow(clippy::cast_sign_loss, reason = "conta il valore dei bit, esteso con il segno a 64")]
    fn write_isize(&mut self, value: isize) {
        self.mix(value as i64 as u64);
    }
}

/// Lo xorshift a 32 bit del core, per i pulsanti.
const fn next(state: &mut u32) -> u32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    x
}

/// I pulsanti del prossimo tick della partita di riferimento: `state` comincia da
/// [`BUTTONS_SEED`]. Li usa anche la dimostrazione del gioco sull'Amiga.
pub const fn reference_buttons(state: &mut u32) -> Buttons {
    Buttons::from_bits(next(state).to_le_bytes()[0])
}

/// Gioca la partita di riferimento e ne restituisce l'impronta.
///
/// # Panics
///
/// Mai: le regole di default sono valide.
#[must_use]
pub fn reference_game() -> u32 {
    let mut game = Game::new(Rules::default(), SEED).expect("le regole di default sono valide");
    let mut buttons = BUTTONS_SEED;
    let mut fingerprint = Fingerprint::new();
    for _ in 0..TICKS {
        for event in game.step(reference_buttons(&mut buttons)).iter() {
            event.hash(&mut fingerprint);
        }
    }
    seal(&game, fingerprint)
}

/// Chiude l'impronta di una partita con il campo, il punteggio e le coppie: dopo gli eventi di
/// tutti i tick, come fa [`reference_game`].
///
/// # Panics
///
/// Mai: colonne e righe sono quelle del campo.
#[must_use]
pub fn seal(game: &Game, mut fingerprint: Fingerprint) -> u32 {
    for column in 0..COLUMNS {
        for row in 0..ROWS {
            let position = Position::new(Column::new(column).unwrap(), Row::new(row).unwrap());
            game.board().cell(position).hash(&mut fingerprint);
        }
    }
    fingerprint.write_u32(game.score());
    fingerprint.write_u32(game.pieces());
    fingerprint.0
}

/// La partita di riferimento per il C: `ULONG hirahira_reference_game(void)`.
#[cfg(target_arch = "m68k")]
#[unsafe(no_mangle)]
pub extern "C" fn hirahira_reference_game() -> u32 {
    reference_game()
}

/// Il `abort` che compiler_builtins chiama in funzioni che il core non usa: il linker vuole
/// trovarlo anche se poi le scarta.
#[cfg(target_arch = "m68k")]
#[unsafe(no_mangle)]
pub extern "C" fn abort() -> ! {
    loop {}
}

#[cfg(target_arch = "m68k")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reference_game_leaves_the_known_fingerprint() {
        assert_eq!(reference_game(), REFERENCE_FINGERPRINT);
    }

    #[test]
    fn integers_enter_the_fingerprint_the_same_on_every_machine() {
        let mut wide = Fingerprint::new();
        wide.write_usize(0x0102_0304);
        let mut fixed = Fingerprint::new();
        fixed.write_u64(0x0102_0304);
        assert_eq!(wide.finish(), fixed.finish());
    }
}
