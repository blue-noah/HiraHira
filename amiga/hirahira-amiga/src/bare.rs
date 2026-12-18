//! The bare machine, an experiment (`HiraHira DEMO BARE`): while the game plays the system is
//! stopped, and the game drives the chipset alone, without calling the ROM in every field.
//!
//! The game takes the machine after the screen is open and the first season painted, and gives it
//! back to the system at every season change, which reads from disk and paints with the system,
//! and at the end. Meanwhile:
//!
//! - the vertical blank is counted by our level 3 interrupt (`call.s`), which also restarts the
//!   copper from the system list of the field that begins, as the system does when interlaced,
//!   and loads the colours that changed;
//! - the blit queue runs from the same interrupt, without `QBlit`;
//! - the keys come from our level 2 interrupt, which reads the keyboard on CIA-A;
//! - the time is counted in beam lines, 64 µs each, instead of the EClock.
//!
//! The next season is not read while the game runs: the system that reads it is stopped. It is
//! read at the season change, with the screen dark.

/// The colours the game loads: the 64 of the screen.
pub const COLOURS: usize = 64;

/// The state shared with the interrupts in `call.s`: the offsets there follow these fields.
#[repr(C)]
#[derive(Debug)]
pub struct State {
    /// 1 while the machine is ours.
    pub active: u32,
    /// The vertical blanks since the start.
    pub fields: u32,
    /// The system's copper lists of the long field and of the short one.
    pub lists: [u32; 2],
    /// The blit node being run, or 0.
    pub node: u32,
    /// 1 when the last blit of the node has ended.
    pub done: u32,
    /// 1 when the colours below are to be loaded at the next vertical blank.
    pub pending: u32,
    /// `BPLCON3` of the screen, bank 0 and `LOCT` off.
    pub bplcon3: u32,
    /// The ring of the keys: where the interrupt writes and where the game reads.
    pub head: u32,
    pub tail: u32,
    pub keys: [u8; 32],
    /// The 64 colours as the chipset takes them: for each bank of 32, the high nibbles, then the
    /// low ones.
    pub palette: [u16; 2 * COLOURS],
    /// What the system had: `INTENA`, the vector base, the vectors of levels 2 and 3.
    pub intena: u32,
    pub vbr: u32,
    pub level2: u32,
    pub level3: u32,
    /// 1 if the command line asks for the bare machine.
    pub requested: u32,
    /// The clock when the machine was taken, and the beam then: the time goes on from there.
    pub base: u32,
    pub base_lines: u32,
    /// What to add to the EClock after the machine is given back, so that time never jumps.
    pub offset: u32,
}

/// The colours of a `LoadRGB32` table, from colour `first` on, into `palette` in the chipset's
/// order. The table is the count in the high word and the first colour in the low one, then three
/// left-aligned longs per colour.
pub fn convert(table: &[u32], palette: &mut [u16; 2 * COLOURS]) {
    let Some((&head, colours)) = table.split_first() else {
        return;
    };
    let (count, first) = ((head >> 16) as usize, (head & 0xFFFF) as usize);
    for (index, rgb) in colours.as_chunks::<3>().0.iter().take(count).enumerate() {
        let colour = first + index;
        if colour >= COLOURS {
            break;
        }
        let nibble = |value: u32, shift: u32| u16::try_from((value >> shift) & 15).unwrap_or(0);
        let high = nibble(rgb[0], 28) << 8 | nibble(rgb[1], 28) << 4 | nibble(rgb[2], 28);
        let low = nibble(rgb[0], 24) << 8 | nibble(rgb[1], 24) << 4 | nibble(rgb[2], 24);
        let (bank, slot) = (colour / 32, colour % 32);
        palette[bank * 64 + slot] = high;
        palette[bank * 64 + 32 + slot] = low;
    }
}

/// EClock ticks, at 709 379 Hz, of `lines` beam lines of 64 µs: 45.406 each.
#[must_use]
pub const fn ticks(lines: u32) -> u32 {
    lines.wrapping_mul(45).wrapping_add(lines.wrapping_mul(13) >> 5)
}

/// The beam lines since the start: 312 and a half per field, interlaced.
#[must_use]
pub const fn lines(fields: u32, line: u32) -> u32 {
    fields.wrapping_mul(312).wrapping_add(fields >> 1).wrapping_add(line)
}

#[cfg(target_arch = "m68k")]
pub use machine::*;

#[cfg(target_arch = "m68k")]
mod machine {
    use super::State;
    use crate::sys::{Ptr, exec, peek32};
    use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};

    unsafe extern "C" {
        fn hirahira_bare_vbr() -> u32;
        fn hirahira_bare_on();
        fn hirahira_bare_off();
        fn hirahira_bare_qblit(node: Ptr);
        fn hirahira_bare_wait_field();
        fn hirahira_bare_wait_done();
    }

    /// The state, for the interrupts too.
    #[unsafe(no_mangle)]
    static mut hirahira_bare: State = State {
        active: 0,
        fields: 0,
        lists: [0; 2],
        node: 0,
        done: 1,
        pending: 0,
        bplcon3: 0x0C00,
        head: 0,
        tail: 0,
        keys: [0; 32],
        palette: [0; 2 * super::COLOURS],
        intena: 0,
        vbr: 0,
        level2: 0,
        level3: 0,
        requested: 0,
        base: 0,
        base_lines: 0,
        offset: 0,
    };

    /// Through `black_box`: the m68k backend cannot select a volatile store into a global plus
    /// an offset.
    fn state() -> *mut State {
        core::hint::black_box(addr_of_mut!(hirahira_bare))
    }

    /// Asks for the bare machine (command line `BARE`).
    pub fn request(bare: bool) {
        // SAFETY: a word of our state, before the interrupts.
        unsafe { write_volatile(addr_of_mut!((*state()).requested), u32::from(bare)) };
    }

    /// True if the command line asked for the bare machine.
    #[must_use]
    pub fn requested() -> bool {
        // SAFETY: a word of our state.
        unsafe { read_volatile(addr_of!((*state()).requested)) != 0 }
    }

    /// True while the machine is ours.
    #[must_use]
    pub fn active() -> bool {
        // SAFETY: a word of our state.
        unsafe { read_volatile(addr_of!((*state()).active)) != 0 }
    }

    /// The system lists of the two fields, from `GfxBase`, if the screen's instructions `starts`
    /// are inside them: with another ROM the experiment does not start.
    fn lists(gfx: Ptr, starts: [*mut u16; 2]) -> Option<[u32; 2]> {
        // SAFETY: GfxBase is open; LOFlist and SHFlist are at 50 and 54.
        let lists = unsafe { [peek32(gfx, 50), peek32(gfx, 54)] };
        let inside = |list: u32, start: *mut u16| {
            if list == 0 || start.is_null() {
                return false;
            }
            let mut at = list as *const u16;
            for _ in 0..8192 {
                if at.cast_mut() == start {
                    return true;
                }
                // SAFETY: a copper list of the system, read up to its end.
                let (first, second) = unsafe { (read_volatile(at), read_volatile(at.add(1))) };
                if first == 0xFFFF && second == 0xFFFE {
                    return false;
                }
                // SAFETY: as above, two words further.
                at = unsafe { at.add(2) };
            }
            false
        };
        (inside(lists[0], starts[0]) && inside(lists[1], starts[1])).then_some(lists)
    }

    /// `BPLCON3` of the long field's list, bank 0 and `LOCT` off; `$0C00` if it has none.
    fn bplcon3(list: u32) -> u32 {
        let mut at = list as *const u16;
        for _ in 0..8192 {
            // SAFETY: as in `lists`.
            let (first, second) = unsafe { (read_volatile(at), read_volatile(at.add(1))) };
            if first == 0xFFFF && second == 0xFFFE {
                break;
            }
            if first & 1 == 0 && first & 0x1FE == 0x106 {
                return u32::from(second & !0xE200);
            }
            // SAFETY: as above.
            at = unsafe { at.add(2) };
        }
        0x0C00
    }

    /// Takes the machine: false, and nothing changes, if the system lists are not where expected.
    pub fn take(gfx: Ptr, starts: [*mut u16; 2], palette: &[u16; 2 * super::COLOURS], now: u32) -> bool {
        let Some(lists) = lists(gfx, starts) else {
            request(false);
            return false;
        };
        // SAFETY: Supervisor() with our function, which only reads the VBR.
        let vbr = unsafe { hirahira_bare_vbr() };
        exec::forbid();
        // SAFETY: our state, not yet seen by the interrupts.
        unsafe {
            let state = state();
            (*state).lists = lists;
            (*state).bplcon3 = bplcon3(lists[0]);
            (*state).vbr = vbr;
            (*state).palette = *palette;
            (*state).base = now;
            (*state).base_lines = beam_lines();
            hirahira_bare_on();
        }
        true
    }

    /// Gives the machine back to the system; `raw` reads its EClock, so that time goes on from
    /// ours.
    pub fn release(raw: impl Fn() -> u32) {
        if !active() {
            return;
        }
        wait_blits();
        let now = clock();
        // SAFETY: the vectors and interrupts saved by `take`.
        unsafe { hirahira_bare_off() };
        exec::permit();
        // SAFETY: a word of our state.
        unsafe { (*state()).offset = now.wrapping_sub(raw()) };
    }

    /// The vertical blanks counted.
    #[must_use]
    pub fn fields() -> u32 {
        // SAFETY: a word of our state, written by the interrupt.
        unsafe { read_volatile(addr_of!((*state()).fields)) }
    }

    /// Waits for the next vertical blank.
    pub fn wait_field() {
        // SAFETY: reads our state only.
        unsafe { hirahira_bare_wait_field() };
    }

    /// The time in EClock ticks, from the beam, going on from the clock at [`take`]: the fields
    /// counted and the line of this one.
    #[must_use]
    pub fn clock() -> u32 {
        // SAFETY: words of our state, written only by `take`.
        let (base, base_lines) = unsafe { ((*state()).base, (*state()).base_lines) };
        base.wrapping_add(super::ticks(beam_lines().wrapping_sub(base_lines)))
    }

    /// The EClock of the system, `raw`, moved by what the bare machine has added.
    #[must_use]
    pub fn eclock(raw: u32) -> u32 {
        // SAFETY: a word of our state.
        raw.wrapping_add(unsafe { (*state()).offset })
    }

    /// The beam lines since the start: the fields counted and the line of this one. A vertical
    /// blank not yet served counts already.
    fn beam_lines() -> u32 {
        loop {
            let before = fields();
            // SAFETY: VPOSR, VHPOSR and INTREQR, read only.
            let (high, low, request) = unsafe {
                (
                    read_volatile(0x00DF_F004 as *const u16),
                    read_volatile(0x00DF_F006 as *const u16),
                    read_volatile(0x00DF_F01E as *const u16),
                )
            };
            if fields() == before {
                let line = u32::from(high & 7) << 8 | u32::from(low >> 8);
                let fields = before + u32::from(request & 0x20 != 0 && line < 100);
                return super::lines(fields, line);
            }
        }
    }

    /// The next key, as Intuition's `RAWKEY` code.
    #[must_use]
    pub fn next_key() -> Option<u16> {
        let state = state();
        // SAFETY: the ring: the interrupt moves the head, the game the tail.
        unsafe {
            let tail = read_volatile(addr_of!((*state).tail));
            if read_volatile(addr_of!((*state).head)) == tail {
                return None;
            }
            let code = read_volatile(addr_of!((*state).keys).cast::<u8>().add(tail as usize));
            write_volatile(addr_of_mut!((*state).tail), (tail + 1) & 31);
            Some(u16::from(code))
        }
    }

    /// Colours from a `LoadRGB32` table, loaded at the next vertical blank.
    ///
    /// # Safety
    ///
    /// `table` is a `LoadRGB32` table ending with a zero.
    pub unsafe fn load(table: *const u32) {
        // SAFETY: the caller's table; its length is in the first word.
        let table = unsafe {
            let count = (*table >> 16) as usize;
            core::slice::from_raw_parts(table, 1 + count * 3)
        };
        let state = state();
        // SAFETY: the interrupt does not load while `pending` is 0, and it cannot run halfway:
        // it is the one interrupting.
        unsafe {
            write_volatile(addr_of_mut!((*state).pending), 0);
            super::convert(table, &mut (*state).palette);
            write_volatile(addr_of_mut!((*state).pending), 1);
        }
    }

    /// The palette last given, to keep it across the season change.
    #[must_use]
    pub fn palette() -> [u16; 2 * super::COLOURS] {
        // SAFETY: our state.
        unsafe { (*state()).palette }
    }

    /// Runs the blits of a `QBlit` node, the first now and the others from the interrupt.
    ///
    /// # Safety
    ///
    /// `node` is a node of [`crate::blits`], which lives until [`wait_blits`].
    pub unsafe fn q_blit(node: Ptr) {
        // SAFETY: the caller's node.
        unsafe { hirahira_bare_qblit(node) };
    }

    /// Waits for the node's last blit, and for the blitter.
    pub fn wait_blits() {
        // SAFETY: reads our state only.
        unsafe { hirahira_bare_wait_done() };
        wait_blitter();
    }

    /// Waits for the blitter, from `DMACONR`.
    pub fn wait_blitter() {
        // SAFETY: DMACONR, read only, twice for the old Agnus.
        unsafe {
            let _ = read_volatile(0x00DF_F002 as *const u16);
            while read_volatile(0x00DF_F002 as *const u16) & 0x4000 != 0 {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_go_to_their_bank_in_high_and_low_nibbles() {
        let mut palette = [0; 2 * COLOURS];
        let table = [2 << 16 | 31, 0x1234_5678, 0x9ABC_DEF0, 0xF0F0_F0F0, 0xFFFF_FFFF, 0, 0x8000_0000, 0];
        convert(&table, &mut palette);
        assert_eq!(palette[31], 0x19F);
        assert_eq!(palette[32 + 31], 0x2A0);
        assert_eq!(palette[64], 0xF08);
        assert_eq!(palette[64 + 32], 0xF00);
    }

    #[test]
    fn colours_past_the_screen_are_left_out() {
        let mut palette = [7; 2 * COLOURS];
        convert(&[1 << 16 | 64, 0xFFFF_FFFF, 0, 0], &mut palette);
        assert_eq!(palette, [7; 2 * COLOURS]);
        convert(&[], &mut palette);
        assert_eq!(palette, [7; 2 * COLOURS]);
    }

    #[test]
    fn a_field_of_lines_is_the_eclock_of_a_fiftieth_of_a_second() {
        let field = ticks(lines(2, 0)) / 2;
        assert!((14_180..14_195).contains(&field), "{field}");
        assert_eq!(lines(3, 10), 3 * 312 + 1 + 10);
    }
}
