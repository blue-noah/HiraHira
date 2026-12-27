//! The first part of the program: what AmigaDOS loads, and nothing more than it takes to show the
//! loader, Hana-fubuki, as soon as possible (ADR 0045). It opens the libraries, puts the loader on
//! the screen from pictures of its own ([`crate::pictures`]), then reads `HiraHira.gme` while the petals
//! fly: the sounds, and the theme begins; the second part of the program ([`crate::part`]), which
//! is the game; and, already in the second part, the title screen. Everything the two parts share,
//! code and data, is here once: the same loader goes on moving, and the same theme playing, from one
//! part to the other.
//!
//! What is here is what `_start` reaches without going through [`hirahira_game`]: the build finds it
//! by itself and prints it, piece by piece (`make game`). A call from here to something big brings
//! it here: look at that list after a change.

use core::ops::Range;

use hirahira_garden::Date;

use crate::arguments::Arguments;
use crate::fubuki::Fubuki;
use crate::loader::{Reader, Step};
use crate::memory::Memory;
use crate::part::{self, Part};
use crate::paula;
use crate::save::{self, Save};
use crate::sys::dos::Dos;
use crate::sys::graphics::Graphics;
use crate::sys::intuition::Intuition;
use crate::sys::lowlevel::LowLevel;
use crate::sys::timer::{self, Timer};
use crate::sys::{Ptr, exec, offsets, peek32};
use crate::{display, look, pictures, trace};

/// The AmigaDOS return codes.
pub const RETURN_OK: i32 = 0;
pub const RETURN_ERROR: i32 = 10;
pub const RETURN_FAIL: i32 = 20;

/// The stack needed, in bytes: it is asked for with `Stack` before launching the game. The game
/// uses at most about 8 KB, with the system's calls (`stack used` in the report); the rest is
/// margin.
pub const STACK: u32 = 12 * 1024;

/// The speed of a floppy, in bytes a field, until the first long piece has been timed.
const FLOPPY: (u32, u32) = (330, 1);
/// About how much there is to read, until the head of the file tells.
const GUESS: u32 = 184 * 1024;
/// How long a piece must be to tell the speed of the disk.
const LONG: u32 = 32 * 1024;
/// The bytes of the first packet: the head of `HiraHira.gme` and the sounds.
const OPENING: usize = (part::HEAD + include_bytes!("../../../assets/build/amiga/sounds.hha").len())
    .next_multiple_of(part::BLOCK);
/// The fields the second part and the title screen take to be unpacked, for the time left.
const UNPACKING: [u32; 2] = [140, 30];

/// What the first part has begun, and the second goes on with.
pub struct Start {
    pub host: Host,
    pub arguments: Arguments,
    /// The choices and the best seasons.
    pub kept: Save,
    /// The painting of the season the game starts in.
    pub painting: usize,
    /// `HiraHira.gme`; and where its pieces are, all zeros until its head is read.
    file: Reader,
    pieces: [Range<usize>; 3],
    /// The piece on its way, or just arrived: dropped after the reader, which waits for the packet.
    coming: Option<Memory>,
    /// The loader on the screen, if there is one.
    pub fubuki: Option<Fubuki>,
}

#[expect(improper_ctypes, reason = "both sides are Rust, compiled together")]
unsafe extern "C" {
    /// The second part: the game, until it is left. The gate between the two: the build puts it, and
    /// what only it reaches, in the second.
    fn hirahira_game(start: *mut Start) -> i32;
}

impl Start {
    /// Everything up to the game: the file opened, the theme, the second part in memory; the title
    /// screen's pictures are on their way.
    #[optimize(size)]
    fn begin(&mut self) -> Option<Part> {
        if let Some(fubuki) = &mut self.fubuki {
            fubuki.estimate.rate = Some(FLOPPY);
            fubuki.estimate.read.1 = GUESS;
            fubuki.estimate.after_rows = UNPACKING[usize::from(exec::has_68030())];
        }
        if !matches!(self.wait(), Some((Step::Open, 1..))) {
            return None;
        }
        self.post(OPENING)?;
        let opening = self.arrived(b"sounds-read")?;
        self.pieces = part::pieces(opening.bytes())?;
        let [_, code, title] = self.pieces.clone();
        if let Some(fubuki) = &mut self.fubuki {
            fubuki.estimate.read.1 = (title.end - code.start) as u32;
        }
        if !self.arguments.demo {
            self.kept = read_save(self.host.dos);
        }
        self.theme(&opening);
        drop(opening);
        self.post(code.len())?;
        let code = self.arrived(b"game-read")?;
        // Without room for the title screen's pictures the game starts without it.
        let _ = self.title();
        let fubuki = &mut self.fubuki;
        // SAFETY: the file is made with this program (`make game`), and is loaded only here.
        let part =
            unsafe { Part::load(code.bytes(), || fubuki.iter_mut().for_each(|fubuki| fubuki.pulse())) }?;
        trace::mark(b"game-unpacked", None);
        Some(part)
    }

    /// Asks the disk for the next `length` bytes, in whole blocks: none if there is no memory.
    #[optimize(size)]
    fn post(&mut self, length: usize) -> Option<()> {
        let length = length.next_multiple_of(part::BLOCK);
        let memory = self.coming.insert(Memory::if_free(length, exec::MEMF_PUBLIC)?);
        // SAFETY: the block stays in `coming` until the packet is back.
        unsafe { self.file.read(memory.start(), length as u32) };
        if let Some(fubuki) = &mut self.fubuki {
            let estimate = &mut fubuki.estimate;
            estimate.coming = Some((length as u32, estimate.fields));
        }
        Some(())
    }

    /// Waits for the piece on its way while the loader moves: none if there is none or it is not all
    /// there. The mark `phase` says when it came.
    #[optimize(size)]
    pub fn arrived(&mut self, phase: &'static [u8]) -> Option<Memory> {
        let done = self.wait();
        let memory = self.coming.take()?;
        let length = memory.bytes().len() as u32;
        if let Some(fubuki) = &mut self.fubuki {
            let estimate = &mut fubuki.estimate;
            let from = estimate.coming.take().map_or(0, |(_, from)| from);
            estimate.read = (estimate.read.0 + length, estimate.read.1.saturating_sub(length));
            if length >= LONG {
                estimate.rate = Some((length, (estimate.fields - from).max(1)));
            }
        }
        if done != Some((Step::Read, length)) {
            return None;
        }
        trace::mark(phase, Some(length));
        Some(memory)
    }

    /// Waits for the packet in flight while the loader moves: the step it made and its result.
    #[optimize(size)]
    fn wait(&mut self) -> Option<(Step, u32)> {
        let Some(fubuki) = &mut self.fubuki else { return self.file.wait() };
        while self.file.step() != Step::Idle {
            if let Some(done) = self.file.poll() {
                return Some(done);
            }
            self.host.gfx.wait_tof();
            let progress = fubuki.estimate.progress();
            fubuki.tick(progress);
        }
        None
    }

    /// Moves to byte `offset` of the file: none if it cannot.
    #[optimize(size)]
    fn seek(&mut self, offset: usize) -> Option<()> {
        self.file.seek(offset as u32);
        (!matches!(self.wait(), None | Some((_, u32::MAX)))).then_some(())
    }

    /// Asks for the title screen's pictures, which come next.
    #[optimize(size)]
    fn title(&mut self) -> Option<()> {
        if self.arguments.demo { None } else { self.post(self.pieces[2].len()) }
    }

    /// In the second round and after: the theme again, and the title screen's pictures on their way.
    #[optimize(size)]
    pub fn again(&mut self) -> Option<()> {
        self.seek(0)?;
        self.post(OPENING)?;
        let opening = self.arrived(b"sounds-read")?;
        self.theme(&opening);
        drop(opening);
        self.seek(self.pieces[2].start)?;
        self.title()
    }

    /// The theme from the first packet, unless the player wants silence.
    #[optimize(size)]
    fn theme(&self, opening: &Memory) {
        let Some(sounds) = opening.bytes().get(self.pieces[0].clone()) else { return };
        paula::sound(self.kept.sound);
        let on = paula::start(sounds, self.host.seed());
        trace::mark(if on { b"first-sound" } else { b"no-sound" }, None);
    }
}

/// What the stub leaves in d1 when the other registers hold its notes: "HHST".
const STUB_MARK: u32 = u32::from_be_bytes(*b"HHST");

/// The entry point, called by `_start` with the command line arguments.
///
/// # Safety
///
/// `arguments` points to `length` bytes, as AmigaDOS passes them, and `noted` to the four registers
/// in which the stub leaves its notes.
#[unsafe(no_mangle)]
#[optimize(size)]
pub unsafe extern "C" fn hirahira_main(arguments: *const u8, length: u32, noted: *const [u32; 4]) -> i32 {
    let task = exec::this_task();
    // From the Workbench comes a message to take at once and to return on exit.
    // SAFETY: our process.
    let startup = unsafe {
        if peek32(task, offsets::PROCESS_CLI) == 0 {
            let port = task.add(offsets::PROCESS_MSG_PORT);
            exec::wait_port(port);
            exec::get_msg(port)
        } else {
            core::ptr::null_mut()
        }
    };
    // `HiraHira DEMO` plays the reference game by itself.
    let arguments = if startup.is_null() {
        // SAFETY: AmigaDOS gives the arguments and their length.
        Arguments::parse(unsafe { core::slice::from_raw_parts(arguments, length as usize) })
    } else {
        Arguments::default()
    };
    crate::bare::request(!arguments.system);
    hirahira_amiga_core::on_panic(rescue);
    // SAFETY: the registers, on the stack until the game returns.
    let [mark, ticks, chip, fast] = unsafe { noted.read() };
    let before = (mark == STUB_MARK).then_some(trace::Before { ticks, chip, fast });
    let result = run(task, arguments, before, !startup.is_null());
    // The last: `chip_low` is the lowest of the whole session.
    trace::mark(b"end", None);
    trace::flush();
    if !startup.is_null() {
        exec::forbid();
        // SAFETY: the Workbench message, returned on exit as the system wants.
        unsafe { exec::reply_msg(startup) };
    }
    result
}

/// After a panic: the machine back to the system, if the game had it, and the game's task asleep
/// for good. The system goes on, with the game's screen in front until it is flipped away.
fn rescue() {
    crate::bare::rescue();
    let _ = exec::wait(0);
}

/// The open libraries, closed in reverse order.
struct Libraries {
    dos: Ptr,
    graphics: Ptr,
    intuition: Ptr,
    lowlevel: Ptr,
}

impl Libraries {
    fn open() -> Self {
        Self {
            dos: exec::open_library(b"dos.library\0", 39),
            // Version 39 is AmigaOS 3.0, the first with AGA, AllocBitMap and SA_Colors32.
            graphics: exec::open_library(b"graphics.library\0", 39),
            intuition: exec::open_library(b"intuition.library\0", 39),
            lowlevel: exec::open_library(b"lowlevel.library\0", 40),
        }
    }
}

impl Drop for Libraries {
    fn drop(&mut self) {
        for library in [self.lowlevel, self.intuition, self.graphics, self.dos] {
            if !library.is_null() {
                // SAFETY: opened by us, and no longer used.
                unsafe { exec::close_library(library) };
            }
        }
    }
}

/// timer.device opened on the EClock.
struct TimerDevice {
    request: [u32; offsets::TIME_REQUEST_SIZE / 4],
    open: bool,
}

impl TimerDevice {
    fn open(&mut self) -> Option<Timer> {
        let request = self.request.as_mut_ptr().cast::<u8>();
        // SAFETY: a cleared timerequest, ours.
        self.open = unsafe { exec::open_device(b"timer.device\0", timer::UNIT_ECLOCK, request, 0) };
        // SAFETY: open: io_Device is the device base.
        self.open.then(|| Timer(unsafe { peek32(request, offsets::IO_DEVICE) } as Ptr))
    }
}

impl Drop for TimerDevice {
    fn drop(&mut self) {
        if self.open {
            // SAFETY: opened by this request.
            unsafe { exec::close_device(self.request.as_mut_ptr().cast()) };
        }
    }
}

#[optimize(size)]
fn run(task: Ptr, arguments: Arguments, before: Option<trace::Before>, workbench: bool) -> i32 {
    let libraries = Libraries::open();
    let dos = (!libraries.dos.is_null()).then_some(Dos(libraries.dos));
    if libraries.graphics.is_null() || libraries.intuition.is_null() {
        if let Some(dos) = dos {
            dos.put_str(b"HiraHira needs AmigaOS 3.0 or later.\n\0");
        }
        return RETURN_FAIL;
    }
    let mut timer_device = TimerDevice { request: [0; offsets::TIME_REQUEST_SIZE / 4], open: false };
    let host = Host {
        dos,
        gfx: Graphics(libraries.graphics),
        intuition: Intuition(libraries.intuition),
        joystick: (!libraries.lowlevel.is_null()).then_some(LowLevel(libraries.lowlevel)),
        timer: timer_device.open(),
        workbench,
    };
    // SAFETY: our task.
    if !unsafe { stack::enough(task) } {
        host.say(b"HiraHira needs a bigger stack: Stack 12288\n\0");
        return RETURN_FAIL;
    }
    trace::start(host.timer, arguments.log, before);
    trace::mark(b"unpacked", None);
    // Without AGA the game says so when it opens its screen.
    let _ = display::chips(host.gfx);
    // The demo always starts in the same season, to get the same images every time.
    let painting = look::painting_on(if arguments.demo { arguments.start() } else { today(dos) });
    // The disk looks for the file while the pictures are unpacked.
    let file = dos.and_then(|dos| Reader::open(dos, b"HiraHira.gme"));
    let mut fubuki = (!arguments.plain && !arguments.demo)
        .then(|| Fubuki::open(host.gfx, host.intuition, host.timer, painting, 0, &mut pictures::read))
        .flatten();
    if let Some(fubuki) = &mut fubuki {
        fubuki.light_up();
        trace::mark(b"first-picture", None);
    }
    let result = match file {
        Some(file) => {
            let kept = Save::default();
            let pieces = [const { 0..0 }; 3];
            let mut start = Start { host, arguments, kept, painting, file, pieces, coming: None, fubuki };
            // The hunks of the second part stay until nothing of it runs any more.
            if let Some(part) = start.begin() {
                // SAFETY: the second part has just been loaded, and `start` lives until it returns.
                let result = unsafe { hirahira_game(&raw mut start) };
                // Before those hunks go: the sound, which is still there if the game could not
                // begin, and the lines for the serial port, whose names are in them.
                paula::stop();
                trace::flush();
                drop(start);
                drop(part);
                Some(result)
            } else {
                paula::stop();
                None
            }
        }
        None => None,
    };
    result.unwrap_or_else(|| {
        host.say(b"HiraHira cannot read HiraHira.gme, next to it, or needs more memory.\n\0");
        RETURN_FAIL
    })
}

/// What the game asks the system through.
#[derive(Clone, Copy)]
pub struct Host {
    pub dos: Option<Dos>,
    pub gfx: Graphics,
    pub intuition: Intuition,
    pub joystick: Option<LowLevel>,
    pub timer: Option<Timer>,
    /// Started from the Workbench: there is no console.
    pub workbench: bool,
}

impl Host {
    /// Tells the player why the game cannot go on, `text`, which ends with a newline and a zero: on
    /// the console, or in a requester if there is none.
    #[optimize(size)]
    pub fn say(&self, text: &[u8]) {
        if self.workbench {
            self.intuition.tell(b"HiraHira\0", text);
        } else if let Some(dos) = self.dos {
            dos.put_str(text);
        }
    }

    /// A seed from the time of day and the EClock.
    #[optimize(size)]
    pub fn seed(&self) -> u32 {
        let [days, minutes, ticks] = self.dos.map_or([0; 3], Dos::date_stamp);
        let clock = self.timer.map_or(0, |timer| timer.read_e_clock().0);
        (days.wrapping_mul(1440) ^ minutes.rotate_left(11) ^ ticks.rotate_left(22) ^ clock).max(1)
    }
}

/// The choices and the best seasons, next to the executable.
pub const SAVE: &[u8] = b"PROGDIR:HiraHira.sav\0";

/// The choices and the best seasons kept, or those of a first start.
#[optimize(size)]
fn read_save(dos: Option<Dos>) -> Save {
    let mut bytes = [0; save::BYTES];
    let Some((dos, file)) = dos.map(|dos| (dos, dos.open_old(SAVE))).filter(|(_, file)| *file != 0) else {
        return Save::default();
    };
    // SAFETY: the file just opened, read into a buffer as long as asked, then closed.
    let read = unsafe {
        let read = dos.read(file, bytes.as_mut_ptr(), save::BYTES as u32);
        dos.close(file);
        read
    };
    // A former version's file is shorter; an error is a length of its own.
    bytes.get(..read as usize).and_then(Save::read).unwrap_or_default()
}

/// Today, from the system clock.
#[optimize(size)]
pub fn today(dos: Option<Dos>) -> Date {
    let days = dos.map_or(0, |dos| dos.date_stamp()[0]);
    // From 1 January 1978, AmigaDOS day zero, to Unix's 1970: 2922 days.
    let seconds = (i64::from(days) + 2922) * 86_400;
    Date::from_unix_seconds(seconds)
}

/// How much stack the game uses: the free part is marked at the start, and the lowest mark that
/// was overwritten tells how deep it went. The limits are kept when it is marked: reading them
/// again would need the task, and with the machine taken the system is not there to ask.
pub mod stack {
    use super::STACK;
    use crate::sys::{Ptr, offsets, peek32};

    const MARK: u8 = 0x5A;
    const MARKS: u32 = u32::from_be_bytes([MARK; 4]);
    const GUARD: usize = 64;
    /// How much is left below the function that marks: its frame and those it calls.
    const MARGIN: usize = 2048;

    /// The lowest address marked, the top of the stack and the deepest point found so far, which
    /// only goes down; all 0 if it was not marked. Only the game's task touches them.
    static mut MARKED: [usize; 3] = [0; 3];

    /// The marks, through an address register, as `paula::shared` does.
    fn marked() -> *mut [usize; 3] {
        core::hint::black_box(&raw mut MARKED)
    }

    /// Marks the free stack below the one in use, leaving a margin.
    ///
    /// # Safety
    ///
    /// `task` is the calling task.
    pub unsafe fn paint(task: Ptr) {
        let here = 0_u8;
        let here = core::ptr::addr_of!(here) as usize;
        // SAFETY: between the bottom of the stack and here below there is nothing alive.
        unsafe {
            let lower = peek32(task, offsets::TASK_SP_LOWER) as usize;
            let upper = peek32(task, offsets::TASK_SP_UPPER) as usize;
            // Only if the stack really is the task's: from a shell the command may have another one.
            if !(lower + GUARD + MARGIN..upper).contains(&here) {
                return;
            }
            // The first bytes at the bottom are left to the system, which may keep a mark of its
            // own there; from a long word.
            let first = (lower + GUARD).next_multiple_of(4);
            for at in first..here - MARGIN {
                (at as *mut u8).write_volatile(MARK);
            }
            marked().write([first, upper, here - MARGIN]);
        }
    }

    /// True if the stack of task `task` is at least [`STACK`] long; then it marks it, for
    /// [`used`].
    ///
    /// # Safety
    ///
    /// `task` is the calling task.
    pub unsafe fn enough(task: Ptr) -> bool {
        // SAFETY: the calling task: the limits of the stack.
        let stack = unsafe {
            peek32(task, offsets::TASK_SP_UPPER).wrapping_sub(peek32(task, offsets::TASK_SP_LOWER))
        };
        if stack < STACK - 64 {
            return false;
        }
        // SAFETY: the calling task, as the caller promises.
        unsafe { paint(task) };
        true
    }

    /// The bytes of stack used at most since it was marked, from the top; 0 if it was not. Reads a
    /// long word at a time, from the bottom up to the deepest point found before: what is still
    /// marked is free.
    pub fn used() -> u32 {
        // SAFETY: only the game's task touches the marks.
        let [lower, upper, deepest] = unsafe { marked().read() };
        if lower == 0 {
            return 0;
        }
        let mut at = lower;
        // SAFETY: the stack marked by `paint`, between its bottom and the deepest point found.
        while at + 4 <= deepest && unsafe { (at as *const u32).read_volatile() } == MARKS {
            at += 4;
        }
        // The long word that is not all marks: its first byte that is not.
        // SAFETY: as above.
        while at < deepest && unsafe { (at as *const u8).read_volatile() } == MARK {
            at += 1;
        }
        let deepest = deepest.min(at);
        // SAFETY: as above.
        unsafe { marked().write([lower, upper, deepest]) };
        u32::try_from(upper - deepest).unwrap_or(u32::MAX)
    }
}
