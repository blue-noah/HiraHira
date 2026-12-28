//! The reference game of the HiraHira core as a C function, for the Amiga; the MSX plays the same
//! game step by step (msx/hirahira-msx).
//!
//! It is the same game as the core's test `the_same_seed_and_buttons_replay_the_same_game`: seed
//! 2026, 20 000 ticks, buttons from a 32-bit xorshift with seed 11. The fingerprint sums up field,
//! events, score and pairs: if on the 68030 it is the same as on the Mac, the two games are
//! identical.

#![cfg_attr(any(target_arch = "m68k", target_arch = "z80"), no_std)]

use core::hash::{Hash, Hasher};

use hirahira_core::{Buttons, COLUMNS, Column, Game, Position, ROWS, Row, Rules};

/// The seed of the reference game.
pub const SEED: u32 = 2026;
/// The ticks of the reference game: five and a half minutes at 60 ticks a second.
pub const TICKS: u32 = 20_000;
/// The fingerprint of the reference game played by the core on the Mac: the Amiga must find it again.
pub const REFERENCE_FINGERPRINT: u32 = 0x8007_F19C;
/// The seed of the buttons pressed at random.
pub const BUTTONS_SEED: u32 = 11;

/// 32-bit FNV-1a, the same on every machine: every integer goes in as 8 little-endian bytes, even
/// `usize` and `isize`, which are 32 bits on the 68030 and 64 on the Mac.
#[derive(Debug)]
pub struct Fingerprint(u32);

impl Fingerprint {
    const OFFSET: u32 = 0x811C_9DC5;
    const PRIME: u32 = 0x0100_0193;

    /// An empty fingerprint.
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

    #[allow(clippy::cast_sign_loss, reason = "what counts is the value of the bits, sign-extended to 64")]
    fn write_isize(&mut self, value: isize) {
        self.mix(value as i64 as u64);
    }
}

/// The core's 32-bit xorshift, for the buttons.
const fn next(state: &mut u32) -> u32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    x
}

/// The buttons of the next tick of the reference game: `state` starts from [`BUTTONS_SEED`]. The
/// game's demo on the Amiga uses them too.
pub const fn reference_buttons(state: &mut u32) -> Buttons {
    Buttons::from_bits(next(state).to_le_bytes()[0])
}

/// Plays the reference game and returns its fingerprint.
///
/// # Panics
///
/// Never: the default rules are valid.
#[must_use]
pub fn reference_game() -> u32 {
    let mut game = Game::new(Rules::default(), SEED).expect("the default rules are valid");
    let mut buttons = BUTTONS_SEED;
    let mut fingerprint = Fingerprint::new();
    for _ in 0..TICKS {
        for event in game.step(reference_buttons(&mut buttons)).iter() {
            event.hash(&mut fingerprint);
        }
    }
    seal(&game, fingerprint)
}

/// Seals the fingerprint of a game with the field, the score and the pairs: after the events of
/// all the ticks, as [`reference_game`] does.
///
/// # Panics
///
/// Never: the columns and rows are those of the field.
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

/// The reference game for C, `ULONG hirahira_reference_game(void)`, and for WebAssembly
/// (`web/smoke/reference.mjs`).
#[cfg(any(target_arch = "m68k", target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub extern "C" fn hirahira_reference_game() -> u32 {
    reference_game()
}

/// The `abort` that compiler_builtins calls in functions the core does not use: the linker wants
/// to find it even though it then discards them.
#[cfg(any(target_arch = "m68k", target_arch = "z80"))]
#[unsafe(no_mangle)]
pub extern "C" fn abort() -> ! {
    loop {}
}

/// What the program does after a panic, before it stops for good: none, or the function given
/// to [`on_panic`].
#[cfg(any(target_arch = "m68k", target_arch = "z80"))]
static mut RESCUE: Option<fn()> = None;

/// Gives `rescue` to the panic handler: the game hands the machine back to the system with it.
#[cfg(any(target_arch = "m68k", target_arch = "z80"))]
pub fn on_panic(rescue: fn()) {
    // SAFETY: a word written at the start, read only by the panic handler.
    unsafe { core::ptr::addr_of_mut!(RESCUE).write_volatile(Some(rescue)) };
}

#[cfg(any(target_arch = "m68k", target_arch = "z80"))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // SAFETY: as in `on_panic`.
    if let Some(rescue) = unsafe { core::ptr::addr_of!(RESCUE).read_volatile() } {
        rescue();
    }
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
