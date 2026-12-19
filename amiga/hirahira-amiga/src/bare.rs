//! The bare machine: while the game plays, the system's tasks stand still and the game drives the
//! vertical blank, the copper and the blitter by itself, without calling the ROM in every field.
//! It is the default; `HiraHira SYSTEM` keeps the system all the time ([`crate::arguments`]).
//!
//! The game takes the machine once the screen is open and the first season painted, and only in
//! the calm moments of a season: with the colours still, with no key held down, and with no read
//! from disk in flight. It gives it back for every season change, which reads from disk, fades and
//! paints with the system; while the coming season, or the sway frames of the second disk, are on
//! their way, it keeps the system ([`crate::loader`], ADR 0030); and at the end, on any path.
//! Meanwhile:
//!
//! - the vertical blank is counted by our level 3 interrupt (`call.s`), which also points
//!   `COP2LC` at the system list of the field that begins, as the system does when interlaced:
//!   `COP1LC` stays the system's `copinit`, which jumps there, and the system never writes it
//!   again, so the game never touches it;
//! - the blit queue runs from the same interrupt, without `QBlit`;
//! - the keys come from the keyboard's serial port of CIA-A, through ciaa.resource: the game's
//!   handler takes the place of keyboard.device's for the time it holds the machine;
//! - the levels 2 and 6 stay the system's, so its timers on the CIAs and the expansion boards keep
//!   being served, and the other interrupts wait until the system has the machine again;
//! - the time is counted in beam lines, 64 µs each, instead of the EClock.
//!
//! The keys: the machine is taken only with no key held down, so that the system never misses
//! the release of a key it saw pressed. A key pressed while the game holds the machine and released
//! afterwards reaches the system only as a release, which does nothing.

/// The state shared with the interrupts in `call.s`: the offsets there follow these fields, up to
/// `level3`.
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
    /// The ring of the keys: where the interrupt writes and where the game reads.
    pub head: u32,
    pub tail: u32,
    pub keys: [u8; 32],
    /// What the system had: `INTENA`, the vector base, the vector of level 3.
    pub intena: u32,
    pub vbr: u32,
    pub level3: u32,
    /// 1 if the game may take the machine: not with `SYSTEM`, and not if the system's copper lists
    /// are not where the game expects them.
    pub requested: u32,
    /// The clock when the machine was taken, and the beam then: the time goes on from there.
    pub base: u32,
    pub base_lines: u32,
    /// What to add to the EClock after the machine is given back, so that time never jumps.
    pub offset: u32,
    /// ciaa.resource, and the interrupt of the keyboard's serial port that the game put aside.
    pub ciaa: u32,
    pub keyboard: u32,
    /// The game's interrupt for the serial port: a `struct Interrupt`, 22 bytes.
    pub interrupt: [u32; 6],
    /// The system's lists and where the screen starts in them, when they were last checked.
    pub checked: [u32; 4],
    /// How many times the machine was taken.
    pub taken: u32,
}

/// The offsets of the fields that `call.s` reads, in bytes.
pub const OFFSETS: [(usize, usize); 10] = [
    (core::mem::offset_of!(State, fields), 4),
    (core::mem::offset_of!(State, lists), 8),
    (core::mem::offset_of!(State, node), 16),
    (core::mem::offset_of!(State, done), 20),
    (core::mem::offset_of!(State, head), 24),
    (core::mem::offset_of!(State, tail), 28),
    (core::mem::offset_of!(State, keys), 32),
    (core::mem::offset_of!(State, intena), 64),
    (core::mem::offset_of!(State, vbr), 68),
    (core::mem::offset_of!(State, level3), 72),
];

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

/// The keys held down, from the raw codes with their release bit, wherever they come from: from
/// Intuition while the system has the machine, from the game's interrupt while the game has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held(u128);

impl Held {
    /// The codes of real keys: from 0x68 on the keyboard sends messages, not keys.
    const KEYS: u16 = 0x68;

    /// A raw code: pressed or, with bit 7, released.
    pub const fn key(&mut self, code: u16) {
        let raw = code & 0x7F;
        if raw >= Self::KEYS {
            return;
        }
        if code & 0x80 == 0 {
            self.0 |= 1 << raw;
        } else {
            self.0 &= !(1 << raw);
        }
    }

    /// True if no key is held down.
    #[must_use]
    pub const fn none(self) -> bool {
        self.0 == 0
    }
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
        fn hirahira_bare_key();
    }

    /// The serial port's bit in the ICR of CIA-A.
    const SERIAL: u32 = 3;
    /// `NT_INTERRUPT`.
    const NT_INTERRUPT: u8 = 2;

    /// The state, for the interrupts too.
    #[unsafe(no_mangle)]
    static mut hirahira_bare: State = State {
        active: 0,
        fields: 0,
        lists: [0; 2],
        node: 0,
        done: 1,
        head: 0,
        tail: 0,
        keys: [0; 32],
        intena: 0,
        vbr: 0,
        level3: 0,
        requested: 0,
        base: 0,
        base_lines: 0,
        offset: 0,
        ciaa: 0,
        keyboard: 0,
        interrupt: [0; 6],
        checked: [0; 4],
        taken: 0,
    };

    /// Through `black_box`: the m68k backend cannot select a volatile store into a global plus
    /// an offset.
    fn state() -> *mut State {
        core::hint::black_box(addr_of_mut!(hirahira_bare))
    }

    /// Whether the game may take the machine: yes by default, no with `SYSTEM`.
    pub fn request(bare: bool) {
        // SAFETY: a word of our state, before the interrupts.
        unsafe { write_volatile(addr_of_mut!((*state()).requested), u32::from(bare)) };
    }

    /// True if the game may take the machine.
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

    /// How many times the machine was taken.
    #[must_use]
    pub fn taken() -> u32 {
        // SAFETY: a word of our state.
        unsafe { read_volatile(addr_of!((*state()).taken)) }
    }

    /// True if `start` is one of the instructions of the copper list `list`, read up to its end.
    fn inside(list: u32, start: *mut u16) -> bool {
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
    }

    /// The system lists of the two fields, from `GfxBase`, if the screen's instructions `starts`
    /// are inside them: otherwise the game does not take the machine. The lists are walked only
    /// when they or the starts changed since the last time.
    fn lists(gfx: Ptr, starts: [*mut u16; 2]) -> Option<[u32; 2]> {
        // SAFETY: GfxBase is open; LOFlist and SHFlist are at 50 and 54.
        let lists = unsafe { [peek32(gfx, 50), peek32(gfx, 54)] };
        let now = [lists[0], lists[1], starts[0] as u32, starts[1] as u32];
        let state = state();
        // SAFETY: words of our state, which the interrupts do not read.
        if unsafe { (*state).checked } == now && now[0] != 0 {
            return Some(lists);
        }
        if !(inside(lists[0], starts[0]) && inside(lists[1], starts[1])) {
            return None;
        }
        // SAFETY: as above.
        unsafe { (*state).checked = now };
        Some(lists)
    }

    /// The serial port of CIA-A to the game's handler; keyboard.device's is put aside.
    ///
    /// # Safety
    ///
    /// Between `Forbid` and the machine taken.
    unsafe fn keys_to_game() {
        let state = state();
        // SAFETY: our state; ciaa.resource found before.
        unsafe {
            let ciaa = (*state).ciaa as Ptr;
            if ciaa.is_null() {
                return;
            }
            let interrupt = addr_of_mut!((*state).interrupt).cast::<u8>();
            if (*state).interrupt[0] == 0 && (*state).interrupt[1] == 0 {
                interrupt.add(8).write(NT_INTERRUPT);
                interrupt.add(9).write(0);
                interrupt.add(10).cast::<u32>().write_unaligned(0);
                interrupt.add(14).cast::<u32>().write_unaligned(state as u32);
                interrupt.add(18).cast::<u32>().write_unaligned(hirahira_bare_key as *const () as u32);
            }
            let owner = crate::sys::cia::add_icr_vector(ciaa, SERIAL, interrupt);
            (*state).keyboard = owner as u32;
            if !owner.is_null() {
                crate::sys::cia::rem_icr_vector(ciaa, SERIAL, owner);
                let _ = crate::sys::cia::add_icr_vector(ciaa, SERIAL, interrupt);
            }
        }
    }

    /// The serial port of CIA-A back to keyboard.device.
    ///
    /// # Safety
    ///
    /// After [`keys_to_game`], with the machine given back.
    unsafe fn keys_to_system() {
        let state = state();
        // SAFETY: our state, as in `keys_to_game`.
        unsafe {
            let ciaa = (*state).ciaa as Ptr;
            if ciaa.is_null() {
                return;
            }
            let interrupt = addr_of_mut!((*state).interrupt).cast::<u8>();
            crate::sys::cia::rem_icr_vector(ciaa, SERIAL, interrupt);
            let owner = (*state).keyboard as Ptr;
            if !owner.is_null() {
                let _ = crate::sys::cia::add_icr_vector(ciaa, SERIAL, owner);
            }
        }
    }

    /// Takes the machine: false, and nothing changes, if the system lists are not where expected,
    /// and then the game keeps the system until the end. `now` is the game's clock.
    ///
    /// # Safety
    ///
    /// Inside `Forbid`, with no blit in flight; the caller has read the keys that arrived before.
    pub unsafe fn take(gfx: Ptr, starts: [*mut u16; 2], now: u32) -> bool {
        let Some(lists) = lists(gfx, starts) else {
            request(false);
            return false;
        };
        let state = state();
        // SAFETY: our state, not yet seen by the interrupts; Supervisor() with our function, which
        // only reads the VBR.
        unsafe {
            if (*state).vbr == 0 && (*state).taken == 0 {
                (*state).vbr = hirahira_bare_vbr();
            }
            if (*state).ciaa == 0 {
                (*state).ciaa = exec::open_resource(b"ciaa.resource\0") as u32;
            }
            (*state).lists = lists;
            (*state).base = now;
            (*state).base_lines = beam_lines(state);
            (*state).taken += 1;
            keys_to_game();
            hirahira_bare_on();
        }
        true
    }

    /// Gives the machine back to the system, and leaves `Forbid`; `raw` reads its EClock, so that
    /// time goes on from ours.
    pub fn release(raw: impl Fn() -> u32) {
        if !active() {
            return;
        }
        wait_blits();
        let now = clock();
        // SAFETY: the vector and the interrupts saved by `take`, then the keyboard as it was.
        unsafe {
            hirahira_bare_off();
            keys_to_system();
        }
        exec::permit();
        // SAFETY: a word of our state.
        unsafe { (*state()).offset = now.wrapping_sub(raw()) };
    }

    /// After a panic: the machine back to the system, as [`release`] but without the clock. The
    /// blitter is waited for: our interrupt no longer runs the queue.
    pub fn rescue() {
        if !active() {
            return;
        }
        wait_blitter();
        // SAFETY: as in `release`.
        unsafe {
            hirahira_bare_off();
            keys_to_system();
        }
        exec::permit();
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
        // The state's address once: through `black_box` each time it goes through the stack.
        let state = state();
        // SAFETY: words of our state, written only by `take`.
        let (base, base_lines) = unsafe { ((*state).base, (*state).base_lines) };
        base.wrapping_add(super::ticks(beam_lines(state).wrapping_sub(base_lines)))
    }

    /// The EClock of the system, `raw`, moved by what the bare machine has added.
    #[must_use]
    pub fn eclock(raw: u32) -> u32 {
        // SAFETY: a word of our state.
        raw.wrapping_add(unsafe { (*state()).offset })
    }

    /// The beam lines since the start: the fields counted and the line of this one. A vertical
    /// blank not yet served counts already.
    fn beam_lines(state: *const State) -> u32 {
        // SAFETY: a word of our state, written by the interrupt.
        let fields = || unsafe { read_volatile(addr_of!((*state).fields)) };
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
    fn the_assembly_finds_the_fields_where_the_state_has_them() {
        for (offset, expected) in OFFSETS {
            assert_eq!(offset, expected);
        }
    }

    #[test]
    fn a_field_of_lines_is_the_eclock_of_a_fiftieth_of_a_second() {
        let field = ticks(lines(2, 0)) / 2;
        assert!((14_180..14_195).contains(&field), "{field}");
        assert_eq!(lines(3, 10), 3 * 312 + 1 + 10);
    }

    #[test]
    fn a_key_is_held_from_its_press_to_its_release() {
        let mut held = Held::default();
        assert!(held.none());
        held.key(0x4D);
        held.key(0x60);
        assert!(!held.none());
        held.key(0x4D | 0x80);
        assert!(!held.none());
        held.key(0x60 | 0x80);
        assert!(held.none());
    }

    #[test]
    fn the_keyboard_s_messages_are_not_keys() {
        let mut held = Held::default();
        for code in [0x78, 0xF9, 0xFA, 0xFC, 0xFD, 0xFE] {
            held.key(code);
        }
        assert!(held.none());
        held.key(0x45 | 0x80);
        assert!(held.none());
    }
}
