//! The timeline of the start: a mark for every phase, with the time and the memory, so that the
//! start can be measured in the emulator and on a real machine alike.
//!
//! A mark is a line, the same for every version of the game:
//!
//! ```text
//! HH <milliseconds> <phase> [key=value ...]
//! ```
//!
//! The milliseconds are the EClock's, which starts with timer.device, early in the machine's own
//! boot. The values are whole numbers: `bytes`, what the phase read; `chip` and `fast`, what is in
//! use by the game; `chip_free`, `fast_free` and `chip_largest`, the largest free block;
//! `chip_low`, the lowest free Chip RAM seen so far, at every mark and after every block the game
//! takes ([`crate::memory`]).
//!
//! What the player does leaves a line too ([`event`]): `buttons held=<bits>`, `pause on=1`,
//! `question open=1`, `sound on=0`, `service page=1`, `petal chosen=2`, `panel open=1`; and so does a
//! rare blossom that is born, `rare born=1`, and the volume the sound starts at, `volume level=4`.
//!
//! In the emulator the lines go to its console as they are made, at no cost in emulated time but
//! the asking for the memory. With `LOG` on the command line they are kept in memory, [`LINES`] at
//! most, and sent to the serial port at 9600 baud at the end of the start and when the game is left
//! ([`flush`]): sent at once, a line would cost 80 ms. Otherwise a mark is one comparison.
//!
//! What came before the game's first instruction is told by the boot block of disk 1 (`boot.s`) and
//! by the stub (`stub.s`), which note the EClock and leave it to the game.

/// The length of a line, at most.
pub const LINE: usize = 160;
/// The lines kept for the serial port.
pub const LINES: usize = 48;

/// What a mark tells besides its phase: only the values that are there are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    pub ms: u32,
    /// One value of its own, with its name.
    pub value: Option<(&'static [u8], u32)>,
    pub memory: Option<Usage>,
}

/// The memory at a mark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub chip: u32,
    pub fast: u32,
    pub chip_free: u32,
    pub fast_free: u32,
    pub chip_largest: u32,
    pub chip_low: u32,
}

/// Writes text into a line, and leaves out what does not fit.
struct Writer<'a> {
    line: &'a mut [u8; LINE],
    length: usize,
}

impl Writer<'_> {
    fn text(&mut self, text: &[u8]) {
        for &byte in text {
            // The last byte stays zero, for the emulator's console.
            if self.length < LINE - 1 {
                self.line[self.length] = byte;
                self.length += 1;
            }
        }
    }

    fn number(&mut self, mut value: u32) {
        let mut digits = [0; 10];
        let mut first = digits.len();
        loop {
            first -= 1;
            digits[first] = b'0' + u8::try_from(value % 10).unwrap_or(0);
            value /= 10;
            if value == 0 {
                break;
            }
        }
        self.text(&digits[first..]);
    }

    fn pair(&mut self, key: &[u8], value: u32) {
        self.text(b" ");
        self.text(key);
        self.text(b"=");
        self.number(value);
    }
}

/// The line of phase `phase` into `line`, with its newline: how long it is. What follows is zero.
#[cfg_attr(target_arch = "m68k", optimize(size))]
pub fn write(phase: &[u8], mark: &Mark, line: &mut [u8; LINE]) -> usize {
    line.fill(0);
    let mut writer = Writer { line, length: 0 };
    writer.text(b"HH ");
    writer.number(mark.ms);
    writer.text(b" ");
    writer.text(phase);
    if let Some((key, value)) = mark.value {
        writer.pair(key, value);
    }
    if let Some(memory) = &mark.memory {
        let values: [(&[u8], u32); 6] = [
            (b"chip", memory.chip),
            (b"fast", memory.fast),
            (b"chip_free", memory.chip_free),
            (b"fast_free", memory.fast_free),
            (b"chip_largest", memory.chip_largest),
            (b"chip_low", memory.chip_low),
        ];
        for (key, value) in values {
            writer.pair(key, value);
        }
    }
    writer.text(b"\n");
    writer.length
}

#[cfg(target_arch = "m68k")]
pub use self::machine::{Before, event, flush, low, mark, start};

#[cfg(target_arch = "m68k")]
mod machine {
    use super::{LINE, LINES, Mark, Usage, write};
    use crate::sys::timer::Timer;
    use crate::sys::{debug, exec};

    /// What the stub noted before it unpacked the game: the EClock and the free Chip and Fast RAM,
    /// with what the program itself takes counted as free.
    #[derive(Clone, Copy, Debug)]
    pub struct Before {
        pub ticks: u32,
        pub chip: u32,
        pub fast: u32,
    }

    /// The state: only the game's task touches it.
    struct State {
        timer: Option<Timer>,
        console: bool,
        serial: bool,
        before: Before,
        low: u32,
        kept: usize,
        lines: [(&'static [u8], Mark); LINES],
    }

    static mut STATE: State = State {
        timer: None,
        console: false,
        serial: false,
        before: Before { ticks: 0, chip: 0, fast: 0 },
        low: u32::MAX,
        kept: 0,
        lines: [(b"", Mark { ms: 0, value: None, memory: None }); LINES],
    };

    /// The state, if the marks are wanted.
    fn state() -> Option<&'static mut State> {
        // SAFETY: only the game's task calls this module, and no reference outlives a call.
        let state = unsafe { &mut *core::hint::black_box(&raw mut STATE) };
        (state.console || state.serial).then_some(state)
    }

    fn ms(ticks: u32) -> u32 {
        // 709 379 Hz: PAL.
        u32::try_from(u64::from(ticks) * 1000 / 709_379).unwrap_or(u32::MAX)
    }

    /// The marks begin: `log` keeps them for the serial port; `before` is the stub's.
    #[optimize(size)]
    pub fn start(timer: Option<Timer>, log: bool, before: Option<Before>) {
        // SAFETY: as in `state`.
        let state = unsafe { &mut *core::hint::black_box(&raw mut STATE) };
        (state.timer, state.serial, state.console) = (timer, log, debug::in_emulator());
        let free = |kind| exec::avail_mem(kind);
        state.before =
            before.unwrap_or(Before { ticks: 0, chip: free(exec::MEMF_CHIP), fast: free(exec::MEMF_FAST) });
        let Some(state) = self::state() else { return };
        if let Some(ticks) = exec::public_mark(b"HiraHira.boot\0") {
            state.put(b"boot-block", Mark { ms: ms(ticks), ..Mark::default() });
        }
        if before.is_some() {
            state.put(b"first-code", Mark { ms: ms(state.before.ticks), ..Mark::default() });
        }
    }

    /// Phase `phase` is reached now, having read `bytes` if it read.
    #[inline(never)]
    #[optimize(size)]
    pub fn mark(phase: &'static [u8], bytes: Option<u32>) {
        let Some(state) = state() else { return };
        let ticks = state.timer.map_or(0, |timer| timer.read_e_clock().0);
        let (chip, fast) = (exec::avail_mem(exec::MEMF_CHIP), exec::avail_mem(exec::MEMF_FAST));
        state.low = state.low.min(chip);
        let memory = Usage {
            chip: state.before.chip.saturating_sub(chip),
            fast: state.before.fast.saturating_sub(fast),
            chip_free: chip,
            fast_free: fast,
            chip_largest: exec::avail_mem(exec::MEMF_CHIP | exec::MEMF_LARGEST),
            chip_low: state.low,
        };
        state.put(
            phase,
            Mark { ms: ms(ticks), value: bytes.map(|bytes| (&b"bytes"[..], bytes)), memory: Some(memory) },
        );
    }

    /// Something the player did, `what`, and what it changed: `key` is now `value`. No memory: it is
    /// asked in the middle of a game.
    #[inline(never)]
    #[optimize(size)]
    pub fn event(what: &'static [u8], key: &'static [u8], value: u32) {
        let Some(state) = state() else { return };
        let ticks = state.timer.map_or(0, |timer| timer.read_e_clock().0);
        state.put(what, Mark { ms: ms(ticks), value: Some((key, value)), memory: None });
    }

    /// The game has just taken a block: the lowest free Chip RAM may have changed.
    pub fn low() {
        if let Some(state) = state() {
            state.low = state.low.min(exec::avail_mem(exec::MEMF_CHIP));
        }
    }

    /// Sends the lines kept to the serial port.
    #[inline(never)]
    #[optimize(size)]
    pub fn flush() {
        let Some(state) = state().filter(|state| state.serial) else { return };
        let mut line = [0; LINE];
        for (phase, mark) in &state.lines[..core::mem::take(&mut state.kept)] {
            let length = write(phase, mark, &mut line);
            for &byte in &line[..length] {
                exec::raw_put_char(byte);
            }
        }
    }

    impl State {
        fn put(&mut self, phase: &'static [u8], mark: Mark) {
            if self.console {
                let mut line = [0; LINE];
                write(phase, &mark, &mut line);
                debug::text(&line);
            }
            if self.serial && self.kept < LINES {
                self.lines[self.kept] = (phase, mark);
                self.kept += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(phase: &[u8], mark: &Mark) -> String {
        let mut line = [1; LINE];
        let length = write(phase, mark, &mut line);
        assert!(line[length..].iter().all(|&byte| byte == 0));
        String::from_utf8(line[..length].to_vec()).unwrap()
    }

    #[test]
    fn a_mark_is_a_line_with_only_the_values_it_has() {
        assert_eq!(text(b"boot-block", &Mark::default()), "HH 0 boot-block\n");
        let read = Mark { ms: 20_150, value: Some((b"bytes", 57_101)), memory: None };
        assert_eq!(text(b"pond-read", &read), "HH 20150 pond-read bytes=57101\n");
        let usage =
            Usage { chip: 1, fast: 20, chip_free: 300, fast_free: 0, chip_largest: u32::MAX, chip_low: 7 };
        assert_eq!(
            text(b"pond", &Mark { ms: 9, value: None, memory: Some(usage) }),
            "HH 9 pond chip=1 fast=20 chip_free=300 fast_free=0 chip_largest=4294967295 chip_low=7\n"
        );
    }

    #[test]
    fn what_does_not_fit_is_left_out_and_the_last_byte_stays_zero() {
        let mut line = [1; LINE];
        assert_eq!(write(&[b'x'; 300], &Mark::default(), &mut line), LINE - 1);
        assert_eq!((line[LINE - 2], line[LINE - 1]), (b'x', 0));
    }
}
