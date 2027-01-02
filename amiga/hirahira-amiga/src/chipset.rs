//! The AGA chipset: its registers, the words of the copper lists, and the few registers the game
//! reads and writes by hand. The rest of the crate says what to do with them.

/// The registers, as offsets from `$DFF000` (the `UCopList` wants them that way).
pub mod registers {
    /// `DMACONR`: the DMA channels on, and bit 14 while the blitter works.
    pub const DMACONR: u16 = 0x002;
    /// `VPOSR`: the long field in bit 15, the high bits of the beam line in the low ones.
    pub const VPOSR: u16 = 0x004;
    /// `VHPOSR`: the low byte of the beam line, then the colour clock.
    pub const VHPOSR: u16 = 0x006;
    /// `JOY1DAT`: the joystick's port.
    pub const JOY1DAT: u16 = 0x00C;
    /// `POTGOR`: the pins 5 and 9 of the two ports.
    pub const POTGOR: u16 = 0x016;
    /// `POTGO`: what those pins are held at.
    pub const POTGO: u16 = 0x034;
    /// `INTREQR`: the interrupts asked for.
    pub const INTREQR: u16 = 0x01E;
    /// `BLTCON0`: the shift of A, the channels and the minterm.
    pub const BLTCON0: u16 = 0x040;
    /// `BLTCON1`: the shift of B.
    pub const BLTCON1: u16 = 0x042;
    /// `BLTAFWM`: the mask of the first word of every line, on A.
    pub const BLTAFWM: u16 = 0x044;
    /// `BLTALWM`: the mask of the last one.
    pub const BLTALWM: u16 = 0x046;
    /// `BLTCPT`: the pointer of C, a long.
    pub const BLTCPT: u16 = 0x048;
    /// `BLTBPT`.
    pub const BLTBPT: u16 = 0x04C;
    /// `BLTAPT`.
    pub const BLTAPT: u16 = 0x050;
    /// `BLTDPT`.
    pub const BLTDPT: u16 = 0x054;
    /// `BLTSIZE`: the lines and the words; writing it starts the blit.
    pub const BLTSIZE: u16 = 0x058;
    /// `BLTCMOD`: the bytes C skips at the end of every line.
    pub const BLTCMOD: u16 = 0x060;
    /// `BLTBMOD`.
    pub const BLTBMOD: u16 = 0x062;
    /// `BLTAMOD`.
    pub const BLTAMOD: u16 = 0x064;
    /// `BLTDMOD`.
    pub const BLTDMOD: u16 = 0x066;
    /// `COP2LCH` and `COP2LCL`: where the copper jumps with `COPJMP2`.
    pub const COP2LCH: u16 = 0x084;
    /// The low half of `COP2LC`.
    pub const COP2LCL: u16 = 0x086;
    /// `COPJMP2`: writing to it makes the copper jump to `COP2LC`.
    pub const COPJMP2: u16 = 0x08A;
    /// `DMACON`: turns DMA channels on, with bit 15, or off.
    pub const DMACON: u16 = 0x096;
    /// `AUD0LC`: channel 0's registers; each channel's are 16 bytes after the previous one's.
    pub const AUD0LC: u16 = 0x0A0;
    /// `BPL1PTH`: the bitplane pointers, four bytes each.
    pub const BPL1PTH: u16 = 0x0E0;
    /// `BPLCON0`: the planes and the screen mode.
    pub const BPLCON0: u16 = 0x100;
    /// `BPLCON2`: the priorities of playfields and sprites.
    pub const BPLCON2: u16 = 0x104;
    /// `BPLCON3`: colour bank, `LOCT`, sprite resolution.
    pub const BPLCON3: u16 = 0x106;
    /// `BPL2MOD`: the bytes the even planes skip at the end of every line.
    pub const BPL2MOD: u16 = 0x10A;
    /// `BPLCON4`: the colour banks of the sprites.
    pub const BPLCON4: u16 = 0x10C;
    /// `SPR0PTH`: the channel pointers, four bytes each.
    pub const SPR0PTH: u16 = 0x120;
    /// `SPR0POS`: position and control of the channels, eight bytes each.
    pub const SPR0POS: u16 = 0x140;
    /// `COLOR00`: the first of the 32 registers of the chosen bank.
    pub const COLOR00: u16 = 0x180;
    /// `FMODE`: how many words the chipset reads for each bitplane and sprite access.
    pub const FMODE: u16 = 0x1FC;
    /// `NO-OP`: a register that does nothing.
    pub const NO_OP: u16 = 0x1FE;
}

/// `BPLCON3`'s `LOCT`: colour writes change the four low bits.
pub const LOCT: u16 = 0x0200;
/// `FMODE`'s sprite width bits, `SPAGEM` and `SPR32`: both on, the sprites are 64 pixels wide.
pub const SPRITE_WIDTH: u16 = 0x000C;

/// The second word of a wait that compares the whole position.
pub const WAIT: u16 = 0xFFFE;
/// The end of a copper list.
pub const END: [u16; 2] = [0xFFFF, WAIT];
/// The wait for the end of line 255, after which the 8-bit line counter restarts from 0.
pub const PAST_255: [u16; 2] = [0xFFDF, WAIT];

/// The high and the low half of an address, as two `MOVE`s write it.
#[must_use]
#[allow(clippy::cast_possible_truncation, reason = "the two halves of an address")]
pub const fn halves(address: u32) -> [u16; 2] {
    [(address >> 16) as u16, address as u16]
}

/// `SPRxPOS` and `SPRxCTL` of a sprite at hires position `hires`, from beam line `start` to `stop`
/// excluded, attached to the previous one if `attached`.
#[must_use]
#[allow(clippy::cast_possible_truncation, reason = "the fields are masked to their bits")]
pub const fn sprite_control(hires: u32, start: u32, stop: u32, attached: bool) -> (u16, u16) {
    let h = hires >> 1;
    let pos = (start & 0xFF) << 8 | (h >> 1) & 0xFF;
    let ctl = (stop & 0xFF) << 8
        | (attached as u32) << 7
        | (hires & 1) << 4
        | (start >> 8 & 1) << 2
        | (stop >> 8 & 1) << 1
        | (h & 1);
    (pos as u16, ctl as u16)
}

/// A `MOVE` found in a copper list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    /// The beam line of the last wait before it.
    pub line: u16,
    /// The index of its value word.
    pub at: usize,
    /// The register.
    pub register: u16,
    /// The value.
    pub value: u16,
}

/// The `MOVE`s of `words`, a copper list, up to its end.
pub fn moves(words: &[u16]) -> impl Iterator<Item = Move> {
    // The line of the last wait, and its 8 bits.
    let (mut line, mut wait) = (0_u16, 0_u16);
    let pairs = words.as_chunks::<2>().0.iter().take_while(|&&pair| pair != END);
    pairs.enumerate().filter_map(move |(index, &[code, value])| {
        if code & 1 == 0 {
            return Some(Move { line, at: 2 * index + 1, register: code & 0x1FE, value });
        }
        // A wait, or a conditional skip: only the line of the waits counts.
        if value & 1 == 0 {
            let low = code >> 8;
            // After line 255 the counter restarts from 0.
            if low < wait {
                line += 0x100;
            }
            wait = low;
            line = line & !0xFF | low;
        }
        None
    })
}

/// The beam lines among which some `MOVE`s are, from the first to the last: none yet at the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lines(pub u16, pub u16);

impl Lines {
    /// No line.
    pub const NONE: Self = Self(u16::MAX, 0);

    /// Takes in `line`.
    pub fn add(&mut self, line: u16) {
        *self = Self(self.0.min(line), self.1.max(line));
    }
}

/// The beam line and its colour clock, from `VPOSR` and `VHPOSR`. The line changes two colour clocks
/// after the clock has gone back to 0: in clocks 0 and 1 the registers still have the line before, and
/// read as they are they are a line early.
#[must_use]
pub const fn beam_at(high: u16, low: u16) -> (u16, u16) {
    let (line, clock) = ((high & 1) << 8 | low >> 8, low & 0xFF);
    (if clock < 2 { line + 1 } else { line }, clock)
}

#[cfg(target_arch = "m68k")]
pub use hardware::*;

#[cfg(target_arch = "m68k")]
mod hardware {
    use super::{END, beam_at, registers};
    use core::ptr::{read_volatile, write_volatile};

    /// Where the registers are.
    pub const CUSTOM: u32 = 0x00DF_F000;

    /// Reads a register.
    ///
    /// # Safety
    ///
    /// `register` is one of those that are only read, without side effects.
    #[inline(always)]
    pub unsafe fn read(register: u16) -> u16 {
        // SAFETY: as the caller guarantees.
        unsafe { read_volatile((CUSTOM + u32::from(register)) as *const u16) }
    }

    /// Writes a register.
    ///
    /// # Safety
    ///
    /// `register` may be written now.
    #[inline(always)]
    pub unsafe fn write16(register: u16, value: u16) {
        // SAFETY: as the caller guarantees.
        unsafe { write_volatile((CUSTOM + u32::from(register)) as *mut u16, value) };
    }

    /// Writes a pointer, high word first.
    ///
    /// # Safety
    ///
    /// As [`write16`].
    #[inline(always)]
    pub unsafe fn write32(register: u16, value: u32) {
        // SAFETY: as the caller guarantees.
        unsafe { write_volatile((CUSTOM + u32::from(register)) as *mut u32, value) };
    }

    /// `VPOSR` and `VHPOSR` of the same moment: `VPOSR` is read again until the eighth bit of the
    /// line does not change between the two reads. The system's `VBeamPos`, with its register
    /// structure, cost tens of µs on the stock A1200.
    #[inline(always)]
    fn position() -> (u16, u16) {
        loop {
            // SAFETY: they can be read on any Amiga, without side effects.
            let (high, low, again) =
                unsafe { (read(registers::VPOSR), read(registers::VHPOSR), read(registers::VPOSR)) };
            if high & 1 == again & 1 {
                return (high, low);
            }
        }
    }

    /// The beam line.
    #[inline(always)]
    pub fn beam_line() -> u32 {
        let (high, low) = position();
        u32::from(high & 1) << 8 | u32::from(low >> 8)
    }

    /// The beam line and its colour clock.
    #[inline(always)]
    pub fn beam() -> (u16, u16) {
        let (high, low) = position();
        beam_at(high, low)
    }

    /// Waits for the blitter: `BBUSY` of `DMACONR`, read once before, as the first Agnus wants.
    pub fn wait_blitter() {
        // SAFETY: DMACONR can be read at any time.
        unsafe {
            let _ = read(registers::DMACONR);
            while read(registers::DMACONR) & 0x4000 != 0 {}
        }
    }

    /// The words of the system's copper list at `start`, up to and including the end, at most 8192
    /// instructions.
    ///
    /// # Safety
    ///
    /// `start` is in a copper list of the system, which stays there as long as the words are used.
    pub unsafe fn list_words<'a>(start: *const u16) -> &'a [u16] {
        let mut count = 0;
        while count < 8192 {
            // SAFETY: before the end of the list.
            let pair = unsafe { [start.add(2 * count).read(), start.add(2 * count + 1).read()] };
            count += 1;
            if pair == END {
                break;
            }
        }
        // SAFETY: the words read above, which the caller keeps.
        unsafe { core::slice::from_raw_parts(start, 2 * count) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beam_never_goes_back_at_the_start_of_a_line() {
        // The clocks around the end of lines 254 and 255, as the registers show them.
        let read =
            [0xFEE1, 0xFEE2, 0xFE00, 0xFE01, 0xFF02, 0xFFE2, 0xFF00, 0xFF01].map(|low| beam_at(0, low));
        let after = [0x0002, 0x0003].map(|low| beam_at(1, low));
        let clocks: Vec<u32> =
            read.iter().chain(&after).map(|&(line, at)| u32::from(line) * 227 + u32::from(at)).collect();
        assert!(clocks.is_sorted(), "{clocks:?}");
        assert_eq!(beam_at(0, 0xFE01), (255, 1));
        assert_eq!(beam_at(1, 0x0002), (256, 2));
    }

    #[test]
    fn splits_an_address() {
        assert_eq!(halves(0x0012_3456), [0x0012, 0x3456]);
    }

    #[test]
    fn puts_the_position_bits_where_the_sprites_want_them() {
        // Hires pixel 0x203 is lores 0x101 and a half; the lines cross 255.
        assert_eq!(sprite_control(0x203, 0x0FE, 0x102, false), (0xFE80, 0x0213));
        assert_eq!(sprite_control(0x202, 0x101, 0x103, true), (0x0180, 0x0387));
    }

    #[test]
    fn finds_the_moves_with_the_line_of_their_wait() {
        let words = [
            0x0100, 0x7000, // before any wait
            0xFF01, WAIT, 0x0180, 1, // line 255
            0x1001, WAIT, 0x0182, 2, // line 256 + 16
            0x2001, 0xFFFF, 0x0184, 3, // a skip does not move the line
            0xFFFF, WAIT, 0x0186, 4, // past the end
        ];

        let found: Vec<_> = moves(&words).map(|m| (m.line, m.at, m.register, m.value)).collect();

        assert_eq!(
            found,
            [(0, 1, 0x100, 0x7000), (255, 5, 0x180, 1), (272, 9, 0x182, 2), (272, 13, 0x184, 3)]
        );
    }

    #[test]
    fn lines_grow_from_none() {
        let mut lines = Lines::NONE;
        for line in [43, 40, 44] {
            lines.add(line);
        }

        assert_eq!(lines, Lines(40, 44));
    }
}
