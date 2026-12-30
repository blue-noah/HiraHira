//! The keys and the joystick: what they do to the cards, and the port read from the registers.

use crate::chipset;
use crate::controls::{Joystick, REPORT};
use crate::debug as overlay;
use crate::display::Display;
use crate::paula;
use crate::question::{self, Card};
use crate::trace;

use super::World;

impl World {
    /// The keys pressed since the previous loop: D for the debug layer, M for the sound, Q and the
    /// answers for the question, the rest for the controls. True if the game ends: yes to the
    /// question, or no memory to ask it.
    pub(super) fn read_keys(&mut self, display: &mut Display) -> bool {
        // The card has gone from both buffers: what was under it is given back, with the system.
        if self.under.is_some() && !self.question.is_open() && self.canvas.question_stale == [false; 2] {
            self.release_bare(display);
            self.under = None;
        }
        if let Some(act) = self.act.take() {
            let before = self.question.card();
            let step = self.question.act(act);
            if self.follow(display, before, step) {
                return true;
            }
        }
        while let Some(code) = display.next_key() {
            if code == overlay::KEY {
                self.toggle_debug(display);
                trace::event(b"service", b"page", self.debug.mode as u32);
                continue;
            }
            if code == paula::KEY {
                paula::toggle();
                trace::event(b"sound", b"on", u32::from(!paula::muted()));
                if self.question.row().is_some() && self.show_question(display) {
                    return true;
                }
                continue;
            }
            let before = self.question.card();
            let step = self.question.key(code);
            if step == question::Step::Pass {
                self.controls.key(code);
            } else if self.follow(display, before, step) {
                return true;
            }
        }
        false
    }

    /// Follows what a key or the joystick did to the cards, of which `before` was in front. True if the
    /// game ends.
    #[cold]
    #[inline(never)]
    #[optimize(size)]
    fn follow(&mut self, display: &mut Display, before: Option<Card>, step: question::Step) -> bool {
        let card = self.question.card();
        if before != card {
            let shown = |which| u32::from(card == Some(which));
            trace::event(b"question", b"open", shown(Card::Quit));
            trace::event(b"pause", b"on", shown(Card::Pause));
            trace::event(b"menu", b"open", shown(Card::Menu));
        }
        match step {
            question::Step::Shown | question::Step::Resumed => self.show_question(display),
            question::Step::Sound => {
                paula::toggle();
                trace::event(b"sound", b"on", u32::from(!paula::muted()));
                self.show_question(display)
            }
            question::Step::Quit => true,
            question::Step::Pass | question::Step::Ignored => false,
        }
    }
}

/// The joystick without lowlevel.library: `JOY1DAT`, CIA-A port A and `POTGOR` are read.
pub(super) fn read_registers() -> Joystick {
    // SAFETY: three read-only registers, which every Amiga has, and the one that keeps the pins of
    // the second buttons high while nobody presses them, as the system leaves it.
    unsafe {
        chipset::write16(chipset::registers::POTGO, 0xFF00);
        let joy1dat = chipset::read(chipset::registers::JOY1DAT);
        let ciaa = core::ptr::read_volatile(0x00BF_E001 as *const u8);
        Joystick::from_registers(joy1dat, ciaa, chipset::read(chipset::registers::POTGOR))
    }
}

/// What the CD32 pad says of its own buttons ([`Pad`]): the pin of the second axis asks it for them,
/// and each pulse on the pin of fire brings the next. With no pad there it reads the second button.
#[cfg_attr(target_arch = "m68k", optimize(size))]
pub(super) fn pad_report() -> u16 {
    const PRA: *mut u8 = 0x00BF_E001 as *mut u8;
    const DDRA: *mut u8 = 0x00BF_E201 as *mut u8;
    const FIRE: u8 = 1 << 7;
    let mut report = 0;
    // SAFETY: the pin of fire is an output, and the port in the pad's mode, only in here; the other bits
    // of the two registers stay as they are, and no interrupt of the game or of the system it left on
    // writes them.
    unsafe {
        DDRA.write_volatile(DDRA.read_volatile() | FIRE);
        PRA.write_volatile(PRA.read_volatile() & !FIRE);
        chipset::write16(chipset::registers::POTGO, 0x6F00);
        for bit in 0..REPORT {
            // The pad's register is slow: a read of the CIA lasts about a microsecond on every processor.
            for _ in 0..8 {
                PRA.read_volatile();
            }
            report |= (chipset::read(chipset::registers::POTGOR) >> 14 & 1) << bit;
            PRA.write_volatile(PRA.read_volatile() | FIRE);
            PRA.write_volatile(PRA.read_volatile() & !FIRE);
        }
        DDRA.write_volatile(DDRA.read_volatile() & !FIRE);
        chipset::write16(chipset::registers::POTGO, 0xFF00);
    }
    report
}
