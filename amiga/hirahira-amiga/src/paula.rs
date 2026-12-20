//! Paula, the sound chip (ADR 0031): the four channels taken from `audio.device`, the bank of
//! `sounds.hha` unpacked into Chip RAM, and the [`Engine`], which goes on by a field each field and
//! whose registers the vertical blank interrupt writes into Paula itself.
//!
//! **The interrupt.** With the system running, an interrupt server on the vertical blank,
//! `hirahira_audio_server` in `audio.s`; with the machine taken over, the game's own level 3
//! interrupt calls `hirahira_audio_blank`. Either way the field counts the blank. If the game's
//! loop is waiting for it ([`waiting`]), that is all: right after the vertical blank the game has to
//! put the sprites' chains in place before the beam reaches them, and the loop then writes Paula's
//! registers itself ([`write`]). Otherwise, if the loop has not done it in the field before, the
//! interrupt writes them, as [`Engine::registers`] says, and only if the engine has changed
//! something since. On the stock A1200 the whole field of the engine at the blank, about 20 lines,
//! made the chains late, and even the call at every blank, with the sound off, cost the calm
//! skipped fields. All this is in assembler: it runs at every field, in the time of the game.
//!
//! **The game's loop** moves the engine on ([`advance`]), after the chains: it reads the
//! commands the game has put in the ring ([`event`], [`toggle`], [`pause`]) and runs
//! [`Engine::advance`] once for each vertical blank since the last time, when the loop has the
//! time for it. If the engine falls [`FALLBACK`] fields behind, as while the system holds the
//! machine for a read, the interrupt moves it on itself, so that the music keeps its time.
//!
//! **The channels** are allocated with `OpenDevice`, as the system wants, at the highest
//! priority: no other program takes them while the game plays. If another program holds them, the
//! game plays in silence. On a system without `audio.device` the game takes the chip anyway: no
//! one else can be playing through it.
//!
//! **The filter.** The A1200 has a low-pass filter at 3.3 kHz, switched with the power LED, and
//! the system leaves it on: it would take away the bells, the jingles and the birds that the
//! desktop has. While the game plays the filter is off, as in most Amiga games, and at the end it
//! goes back as it was.
//!
//! **M** turns the sound off and on, as on the desktop; while the question before quitting is
//! asked the sound goes on at a quarter of its volume, distant, as the desktop's pause.

use core::ptr;

use hirahira_core::Event;
use hirahira_garden::Season;

use crate::sound::{self, Bank, Command, Engine};
use crate::sys::{Ptr, exec};
use crate::unpack::unpack;

unsafe extern "C" {
    fn hirahira_call4(base: *mut u8, offset: i32, d0: u32, d1: u32, a0: u32, a1: u32) -> u32;
    /// The interrupt server, in `audio.s`.
    fn hirahira_audio_server();
}

/// The M key.
pub const KEY: u16 = 0x37;
/// The chipset registers.
const CUSTOM: usize = 0x00DF_F000;
const DMACON: usize = 0x096;
const DMACONR: usize = 0x002;
/// CIA-A's port A: bit 1 is the power LED and the filter, off when set.
const CIAA_PRA: usize = 0x00BF_E001;
const FILTER_OFF: u8 = 1 << 1;
/// Channel 0's registers; each channel's are 16 bytes after the previous one's.
const AUD0LC: usize = 0x0A0;
/// The vertical blank interrupt of exec.
const INTB_VERTB: u32 = 5;
/// `NT_INTERRUPT`.
const NT_INTERRUPT: u8 = 2;
/// The bytes of an `IOAudio`, and where its fields are.
const IOAUDIO: u32 = 68;
const IO_REPLY_PORT: usize = 14;
const LN_PRI: usize = 9;
const IO_ERROR: usize = 31;
const IOA_DATA: usize = 34;
const IOA_LENGTH: usize = 38;
/// `ADIOERR_ALLOCFAILED`: the channels are someone else's.
const ALLOCATION_FAILED: i8 = -10;
/// The bytes of the ring of commands: a power of two.
const RING: usize = 32;

/// The channels asked of `audio.device`: all four.
static CHANNELS: [u8; 1] = [0x0F];

/// What the game and the interrupt share. The fields up to the engine are read by `audio.s`, at
/// the offsets checked below when the game is built.
#[repr(C)]
#[allow(clippy::struct_excessive_bools, reason = "flags written by the game or by the interrupt")]
struct Shared {
    /// The vertical blanks, counted by the interrupt; the fields the engine has gone on by in the
    /// game and in the interrupt.
    blanks: u32,
    advanced: u32,
    caught: u32,
    /// Where the bank is in Chip RAM.
    bank: u32,
    /// The vertical blanks counted when the game's loop last wrote Paula's registers ([`write`]).
    written: u32,
    /// The interrupt runs the engine; the game is moving the engine on, or writing Paula.
    on: bool,
    busy: bool,
    /// The game's loop is waiting for the vertical blank, to put its chains in place right after.
    waiting: bool,
    engine: Engine,
    /// The bank, read once.
    parsed: Option<Bank<'static>>,
    /// The commands: the game writes at `head`, the interrupt reads at `tail`.
    ring: [u8; RING],
    head: usize,
    tail: usize,
    /// Kept by the game: the sound off with M, the question asked.
    muted: bool,
    paused: bool,
    /// What a field of [`advance`] costs the game, on average, in EClock ticks.
    cost: u32,
}

// The offsets of audio.s; in the engine its notes and its `changed` flag
// come first (sound.rs checks them).
const _: () = {
    use core::mem::offset_of;
    assert!(offset_of!(Shared, blanks) == 0);
    assert!(offset_of!(Shared, advanced) == 4);
    assert!(offset_of!(Shared, caught) == 8);
    assert!(offset_of!(Shared, bank) == 12);
    assert!(offset_of!(Shared, written) == 16);
    assert!(offset_of!(Shared, on) == 20);
    assert!(offset_of!(Shared, busy) == 21);
    assert!(offset_of!(Shared, waiting) == 22);
    assert!(offset_of!(Shared, engine) == 24);
};

#[unsafe(export_name = "hirahira_shared")]
static mut SHARED: Shared = Shared {
    blanks: 0,
    advanced: 0,
    caught: 0,
    bank: 0,
    written: 0,
    on: false,
    busy: false,
    waiting: false,
    engine: Engine::OFF,
    parsed: None,
    ring: [0; RING],
    head: 0,
    tail: 0,
    muted: false,
    paused: false,
    cost: 0,
};

/// The shared state, through an address register: rustc's LLVM finds no instruction for a store
/// at an offset from a static's PC-relative address (`llvm-patches/README.md`).
#[optimize(size)]
fn shared() -> *mut Shared {
    core::hint::black_box(&raw mut SHARED)
}

/// exec's `Interrupt`: a node, its data and its code.
#[repr(C)]
struct Interrupt {
    succ: u32,
    pred: u32,
    kind: u8,
    priority: i8,
    name: *const u8,
    data: u32,
    code: unsafe extern "C" fn(),
}

static mut SERVER: Interrupt = Interrupt {
    succ: 0,
    pred: 0,
    kind: NT_INTERRUPT,
    // After the system's servers: the game's wake-up comes first.
    priority: -60,
    name: c"HiraHira sound".as_ptr().cast(),
    data: 0,
    code: hirahira_audio_server,
};

/// The sound, from [`start`] until [`stop`]: only the game's task touches it.
static mut SOUND: Option<Sound> = None;

/// Takes Paula and starts the music, as [`Sound::open`] says: true if it plays.
#[optimize(size)]
pub fn start(file: &[u8], seed: u32, season: Season) -> bool {
    let sound = Sound::open(file, seed, season);
    let on = sound.is_some();
    // SAFETY: only the game's task touches it, and the sound is opened once.
    // Through an address register, as `shared`.
    drop(unsafe { ptr::replace(core::hint::black_box(&raw mut SOUND), sound) });
    on
}

/// Gives Paula back, if the game has it.
#[optimize(size)]
pub fn stop() {
    // SAFETY: only the game's task touches it.
    drop(unsafe { ptr::replace(core::hint::black_box(&raw mut SOUND), None) });
}

/// The sound, from [`Sound::open`] until it is dropped.
#[derive(Debug)]
pub struct Sound {
    bank: Ptr,
    size: u32,
    request: Ptr,
    port: Ptr,
    device: bool,
    /// The filter was off before the game.
    filter_off: bool,
}

impl Sound {
    /// Takes Paula and starts the music of season `season` with seed `seed`, from `file`,
    /// `sounds.hha` from the second disk: none if the bank does not unpack, there is no Chip RAM
    /// for it, or the channels are someone else's.
    #[optimize(size)]
    #[inline(never)]
    pub fn open(file: &[u8], seed: u32, season: Season) -> Option<Self> {
        if file.len() < 4 {
            return None;
        }
        let size = u32::from_be_bytes([file[0], file[1], file[2], file[3]]);
        let bank = exec::alloc_mem(size, exec::MEMF_CHIP);
        if bank.is_null() {
            return None;
        }
        let mut sound = Self {
            bank,
            size,
            request: ptr::null_mut(),
            port: ptr::null_mut(),
            device: false,
            filter_off: false,
        };
        // SAFETY: just allocated with `size` bytes.
        let bytes = unsafe { core::slice::from_raw_parts_mut(bank, size as usize) };
        if unpack(&file[4..], bytes) != Some(size as usize) {
            return None;
        }
        let parsed = Bank::parse(bytes)?;
        if !sound.allocate() {
            return None;
        }
        let shared = shared();
        // SAFETY: the interrupt is not running yet: the game alone touches the state, still as the
        // executable was loaded but for the ring and the volume: the game opens the sound once,
        // when the sounds have arrived from the second disk, while it plays.
        unsafe {
            // The cues of before are gone; the volume, muted or paused meanwhile, stays.
            (*shared).tail = (*shared).head;
            (*shared).engine.seed(seed);
            (*shared).engine.start(&parsed, sound::season(season.set().sound));
            (*shared).bank = bank as u32;
            (*shared).parsed = Bank::parse(core::slice::from_raw_parts(bank, size as usize));
            (*shared).on = true;
            let server = &raw mut SERVER;
            add_int_server(server.cast());
            let port = CIAA_PRA as *mut u8;
            let before = ptr::read_volatile(port);
            sound.filter_off = before & FILTER_OFF != 0;
            ptr::write_volatile(port, before | FILTER_OFF);
        }
        master();
        Some(sound)
    }

    /// The channels from `audio.device`: true if they are ours, or if there is no device.
    #[optimize(size)]
    fn allocate(&mut self) -> bool {
        self.port = exec::create_msg_port();
        self.request = exec::alloc_mem(IOAUDIO, exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
        if self.port.is_null() || self.request.is_null() {
            return false;
        }
        // SAFETY: the request is ours and big enough for an IOAudio.
        unsafe {
            let request = self.request;
            request.add(IO_REPLY_PORT).cast::<Ptr>().write_unaligned(self.port);
            request.add(LN_PRI).write(127);
            request.add(IOA_DATA).cast::<*const u8>().write_unaligned(CHANNELS.as_ptr());
            request.add(IOA_LENGTH).cast::<u32>().write_unaligned(1);
            self.device = exec::open_device(b"audio.device\0", 0, request, 0);
            self.device || request.add(IO_ERROR).cast::<i8>().read() != ALLOCATION_FAILED
        }
    }
}

impl Drop for Sound {
    #[optimize(size)]
    #[inline(never)]
    fn drop(&mut self) {
        let shared = shared();
        // SAFETY: once the server is removed the interrupt no longer runs the engine; then the
        // channels fall silent and go back to the system, and the bank is freed.
        unsafe {
            if (*shared).on {
                let server = &raw mut SERVER;
                rem_int_server(server.cast());
                (*shared).on = false;
                silence();
                if !self.filter_off {
                    let port = CIAA_PRA as *mut u8;
                    ptr::write_volatile(port, ptr::read_volatile(port) & !FILTER_OFF);
                }
            }
            if self.device {
                exec::close_device(self.request);
            }
            if !self.request.is_null() {
                exec::free_mem(self.request, IOAUDIO);
            }
            if !self.port.is_null() {
                exec::delete_msg_port(self.port);
            }
            exec::free_mem(self.bank, self.size);
        }
    }
}

/// `AddIntServer(INTB_VERTB, interrupt)`.
///
/// # Safety
///
/// `interrupt` is a server that stays until [`rem_int_server`].
#[optimize(size)]
unsafe fn add_int_server(interrupt: Ptr) {
    // SAFETY: as the caller guarantees.
    unsafe { hirahira_call4(exec::base(), -168, INTB_VERTB, 0, 0, interrupt as u32) };
}

/// `RemIntServer(INTB_VERTB, interrupt)`.
///
/// # Safety
///
/// `interrupt` was added with [`add_int_server`].
#[optimize(size)]
unsafe fn rem_int_server(interrupt: Ptr) {
    // SAFETY: as the caller guarantees.
    unsafe { hirahira_call4(exec::base(), -174, INTB_VERTB, 0, 0, interrupt as u32) };
}

/// The four channels off and silent.
///
/// # Safety
///
/// Paula is ours.
#[optimize(size)]
unsafe fn silence() {
    // SAFETY: the chipset registers, and the channels are ours.
    unsafe {
        ptr::write_volatile((CUSTOM + DMACON) as *mut u16, 0x000F);
        for channel in 0..4 {
            ptr::write_volatile((CUSTOM + AUD0LC + 16 * channel + 8) as *mut u16, 0);
        }
    }
}

/// Puts `command` in the ring for the next field; lost if the ring is full.
#[optimize(size)]
fn push(command: Command) {
    let shared = shared();
    // SAFETY: only the game writes `head` and the ring's free bytes; the interrupt reads them
    // after `head` has moved, and only writes `tail`.
    unsafe {
        let head = ptr::read_volatile(&raw const (*shared).head);
        let tail = ptr::read_volatile(&raw const (*shared).tail);
        let next = (head + 1) % RING;
        if next != tail {
            ptr::write_volatile(&raw mut (*shared).ring[head], command.byte());
            ptr::write_volatile(&raw mut (*shared).head, next);
        }
    }
}

/// The sound of event `event` of the core, if it has one; `season` is the one after it.
#[optimize(size)]
#[inline(never)]
pub fn event(event: Event, season: Season) {
    if let Some(command) = sound::command(event, season.set().sound) {
        push(command);
    }
}

/// The volume for the sound on or off and the question asked or not.
#[optimize(size)]
fn master() {
    let shared = shared();
    // SAFETY: only the game touches these two.
    let (muted, paused) = unsafe { ((*shared).muted, (*shared).paused) };
    push(Command::Master(if muted {
        0
    } else if paused {
        1
    } else {
        4
    }));
}

/// M: the sound off, or back on.
#[optimize(size)]
#[inline(never)]
pub fn toggle() {
    let shared = shared();
    // SAFETY: only the game touches it.
    unsafe { (*shared).muted = !(*shared).muted };
    master();
}

/// The season change begins on the screen (false), or is over (true).
#[optimize(size)]
#[inline(never)]
pub fn calm(calm: bool) {
    push(Command::Calm(calm));
}

/// The question before quitting asked, or answered: the sound distant, or back.
#[optimize(size)]
#[inline(never)]
pub fn pause(paused: bool) {
    let shared = shared();
    // SAFETY: only the game touches it.
    unsafe { (*shared).paused = paused };
    master();
}

/// The fields the engine is behind the vertical blanks.
///
/// # Safety
///
/// `shared` is [`SHARED`].
#[optimize(size)]
unsafe fn behind(shared: *mut Shared) -> u32 {
    // SAFETY: as the caller guarantees.
    unsafe {
        let blanks = ptr::read_volatile(&raw const (*shared).blanks);
        let done = ptr::read_volatile(&raw const (*shared).advanced)
            .wrapping_add(ptr::read_volatile(&raw const (*shared).caught));
        blanks.wrapping_sub(done)
    }
}

/// A field of the engine: the commands of the ring, then [`Engine::advance`].
///
/// # Safety
///
/// `shared` is [`SHARED`], the sound is on, and the game and the interrupt do not run this at the
/// same time: the interrupt does it only while `busy` is false.
#[optimize(size)]
#[inline(never)]
unsafe fn step(shared: *mut Shared) {
    // SAFETY: as the caller guarantees. The bank stays allocated while `on`.
    unsafe {
        let Some(bank) = (*shared).parsed else { return };
        let head = ptr::read_volatile(&raw const (*shared).head);
        let mut tail = (*shared).tail;
        while tail != head {
            let byte = ptr::read_volatile(&raw const (*shared).ring[tail]);
            (*shared).engine.command(&bank, Command::from_byte(byte));
            tail = (tail + 1) % RING;
        }
        ptr::write_volatile(&raw mut (*shared).tail, tail);
        (*shared).engine.advance(&bank);
    }
}

/// The fields the engine is behind the vertical blanks: the game's loop moves it on when it has
/// the time ([`advance`]), and before it is [`FALLBACK`] behind.
#[must_use]
#[optimize(size)]
pub fn behind_now() -> u32 {
    // SAFETY: the counters are only read.
    unsafe { behind(shared()) }
}

/// What a field of [`advance`] costs the game, on average, in EClock ticks.
#[must_use]
#[optimize(size)]
pub fn cost() -> u32 {
    // SAFETY: only the game touches it.
    unsafe { (*shared()).cost }
}

/// A field of [`advance`] has cost `ticks` this time.
#[optimize(size)]
pub fn cost_was(ticks: u32) {
    let shared = shared();
    // SAFETY: only the game touches it.
    unsafe { (*shared).cost = (*shared).cost.saturating_mul(7).saturating_add(ticks) / 8 };
}

/// From this many fields behind, the interrupt moves the engine on by itself: the game's loop has
/// stopped, as while it reads the disk with the system. `audio.s` has the same.
pub const FALLBACK: u32 = 10;

/// Moves the engine on by `fields` of the fields passed since the last time, from the game's loop,
/// when it has the time: never more than [`FALLBACK`], since from there the interrupt keeps up by
/// itself.
#[optimize(size)]
#[inline(never)]
pub fn advance(fields: u32) {
    let shared = shared();
    // SAFETY: while `busy` the interrupt leaves the engine alone; the counters each have one writer.
    unsafe {
        if !(*shared).on {
            return;
        }
        ptr::write_volatile(&raw mut (*shared).busy, true);
        for _ in 0..behind(shared).min(fields) {
            step(shared);
            ptr::write_volatile(&raw mut (*shared).advanced, (*shared).advanced.wrapping_add(1));
        }
        ptr::write_volatile(&raw mut (*shared).busy, false);
    }
}

/// The voices Paula is playing: the audio DMA channels on, in `DMACONR`.
#[must_use]
pub fn voices() -> u32 {
    // SAFETY: DMACONR can be read on any Amiga, without side effects.
    let bits = unsafe { ptr::read_volatile((CUSTOM + DMACONR) as *const u16) };
    (bits & 0x000F).count_ones()
}

/// The game's loop waits for the vertical blank, to put its chains in place right after: then the
/// interrupt only counts the blank, and the loop moves the engine on and writes Paula's registers
/// after its chains ([`write`], which ends the wait).
#[inline]
pub fn waiting() {
    // SAFETY: the game sets it, `hirahira_audio_write` clears it; the interrupt reads it.
    unsafe { ptr::write_volatile(&raw mut (*shared()).waiting, true) };
}

/// The sound plays: the game's loop has something to do for it.
#[inline]
#[must_use]
pub fn on() -> bool {
    // SAFETY: only read.
    unsafe { ptr::read_volatile(&raw const (*shared()).on) }
}

/// Paula's registers from the game's loop, as soon as the chains of the field are in place: then
/// the interrupt, right after the vertical blank, does not write them, and the chains are not
/// delayed. If the loop falls behind, the interrupt writes them again. The loop no longer waits
/// ([`waiting`]).
#[optimize(size)]
pub fn write() {
    unsafe extern "C" {
        fn hirahira_audio_write();
    }
    // SAFETY: `hirahira_audio_write` keeps the registers it uses and holds `busy` while it writes.
    unsafe { hirahira_audio_write() };
}

/// The interrupt has found the engine [`FALLBACK`] fields behind: it goes on by one here. Called
/// by the vertical blank's field in `audio.s`, which then writes Paula's registers as
/// [`Engine::registers`] says.
#[unsafe(no_mangle)]
#[optimize(size)]
pub extern "C" fn hirahira_audio_catch() {
    let shared = shared();
    // SAFETY: in the interrupt the game's code does not run, and the interrupt calls this only
    // while the game is not moving the engine on (`busy`).
    unsafe {
        step(shared);
        ptr::write_volatile(&raw mut (*shared).caught, (*shared).caught.wrapping_add(1));
    }
}

/// The channels the chime may take, one of them.
static ONE_CHANNEL: [u8; 4] = [1, 2, 4, 8];

/// `io_Unit` of an IORequest: the channels allocated.
const IO_UNIT: usize = 24;

/// The chime of the loading card ([`crate::card`]): one channel from `audio.device`, a plucked
/// note at a time on a wave of 32 samples synthesised in Chip RAM, which fades field by field.
/// Before the game takes Paula, which needs all four channels, the chime is dropped.
#[derive(Debug)]
pub struct Chime {
    request: Ptr,
    port: Ptr,
    wave: Ptr,
    channel: usize,
    volume: u16,
    device: bool,
}

/// The chime's wave, in bytes.
const WAVE_BYTES: u32 = 32;

impl Chime {
    /// One channel and the wave: none if there is no `audio.device` or no free channel.
    #[optimize(size)]
    pub fn open() -> Option<Self> {
        let wave = exec::alloc_mem(WAVE_BYTES, exec::MEMF_CHIP);
        let port = exec::create_msg_port();
        let request = exec::alloc_mem(IOAUDIO, exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
        let mut chime = Self { request, port, wave, channel: usize::MAX, volume: 0, device: false };
        if wave.is_null() || port.is_null() || request.is_null() {
            return None;
        }
        for (at, sample) in crate::card::wave().into_iter().enumerate() {
            // SAFETY: the wave is ours, 32 bytes.
            unsafe { wave.add(at).write(sample.cast_unsigned()) };
        }
        // SAFETY: the request is ours and big enough for an IOAudio.
        unsafe {
            request.add(IO_REPLY_PORT).cast::<Ptr>().write_unaligned(port);
            request.add(IOA_DATA).cast::<*const u8>().write_unaligned(ONE_CHANNEL.as_ptr());
            request.add(IOA_LENGTH).cast::<u32>().write_unaligned(4);
            chime.device = exec::open_device(b"audio.device\0", 0, request, 0);
            if !chime.device {
                return None;
            }
            let unit = request.add(IO_UNIT).cast::<u32>().read_unaligned();
            chime.channel = usize::try_from(unit.trailing_zeros()).unwrap_or(usize::MAX);
        }
        (chime.channel < 4).then_some(chime)
    }

    /// Plucks a note of period `period`.
    #[optimize(size)]
    pub fn pluck(&mut self, period: u16) {
        self.volume = 40;
        let base = CUSTOM + AUD0LC + 16 * self.channel;
        // SAFETY: the chipset registers of our channel; the wave stays in Chip RAM while we live.
        unsafe {
            ptr::write_volatile(base as *mut u32, self.wave as u32);
            ptr::write_volatile((base + 4) as *mut u16, u16::try_from(WAVE_BYTES / 2).unwrap_or(0));
            ptr::write_volatile((base + 6) as *mut u16, period);
            ptr::write_volatile((base + 8) as *mut u16, self.volume);
            ptr::write_volatile((CUSTOM + DMACON) as *mut u16, 0x8200 | 1 << self.channel);
        }
    }

    /// A field: the note fades, and when it is silent the channel stops.
    #[optimize(size)]
    pub fn fade(&mut self) {
        if self.volume == 0 {
            return;
        }
        self.volume = self.volume * 15 / 16;
        let base = CUSTOM + AUD0LC + 16 * self.channel;
        // SAFETY: the chipset registers of our channel.
        unsafe {
            ptr::write_volatile((base + 8) as *mut u16, self.volume);
            if self.volume == 0 {
                ptr::write_volatile((CUSTOM + DMACON) as *mut u16, 1 << self.channel);
            }
        }
    }
}

impl Drop for Chime {
    #[optimize(size)]
    fn drop(&mut self) {
        // SAFETY: the channel, if any, is ours until the device is closed; the rest is ours.
        unsafe {
            if self.channel < 4 {
                ptr::write_volatile((CUSTOM + DMACON) as *mut u16, 1 << self.channel);
                ptr::write_volatile((CUSTOM + AUD0LC + 16 * self.channel + 8) as *mut u16, 0);
            }
            if self.device {
                exec::close_device(self.request);
            }
            if !self.request.is_null() {
                exec::free_mem(self.request, IOAUDIO);
            }
            if !self.port.is_null() {
                exec::delete_msg_port(self.port);
            }
            if !self.wave.is_null() {
                exec::free_mem(self.wave, WAVE_BYTES);
            }
        }
    }
}
