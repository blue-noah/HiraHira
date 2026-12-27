//! The V9968's ports and registers.

unsafe extern "C" {
    /// `OUT (port), value`.
    pub fn port_out(port: u8, value: u8);
    /// `IN (port)`.
    pub fn port_in(port: u8) -> u8;
    /// The next [`rom_out`] starts from `bank` of the ROM and writes to `port`. The interrupts stay
    /// off until then.
    fn rom_source(bank: u8, port: u8);
    /// Sends `length` bytes of the ROM to the port, from `address` in page 2, a multiple of 256,
    /// on through the banks.
    fn rom_out(address: u16, length: u16);
    /// Copies 32 bytes of the ROM from `address`, in page 2, from the bank of [`rom_source`].
    fn rom_read(address: u16, to: *mut u8);
    /// Waits for the command engine and gives it the 15 bytes of R#32–R#46.
    fn command(registers: *const u8);
    /// Writes `length` bytes to the sprites' hidden table, [`HIDDEN_TABLE`], from [`SPRITES_AT`].
    fn sprites_out(attributes: *const u8, length: u16);
}

/// The first port of the VDP built into the machine.
const BUILT_IN: u8 = 0x98;
/// The first port of a V9968 on a cartridge, beside the machine's own VDP.
const CARTRIDGE: u8 = 0x88;

/// The first port of the V9968, for `game.s` and openMSX's script too.
#[unsafe(no_mangle)]
pub static mut VDP_PORT: u8 = 0;

// The ports, from the first.
/// The VRAM.
const DATA: u8 = 0;
/// The registers and the status.
const CONTROL: u8 = 1;
/// The palette.
const PALETTE: u8 = 2;
/// The V9968's own port: the interrupt flags and the lock of the extended registers.
const INTERRUPTS: u8 = 4;
/// Its bit for the frame's interrupt: read, whether there is one; written, it clears it.
const FRAME: u8 = 1;
/// The ID the V9968 gives in S#1 when it is unlocked and in its extended mode.
const V9968: u8 = 3;

fn port(offset: u8) -> u8 {
    // SAFETY: written only by `find`, at the start.
    unsafe { VDP_PORT + offset }
}

fn output(offset: u8, value: u8) {
    // SAFETY: only the VDP's ports; the control port with the interrupts off.
    unsafe { port_out(port(offset), value) };
}

fn input(offset: u8) -> u8 {
    // SAFETY: as in `output`.
    unsafe { port_in(port(offset)) }
}

fn register(number: u8, value: u8) {
    output(CONTROL, value);
    output(CONTROL, 0x80 | number);
}

/// Status register `number`; then S#0 again, as the BIOS expects.
fn status(number: u8) -> u8 {
    register(15, number);
    let value = input(CONTROL);
    register(15, 0);
    value
}

/// Looks for the V9968, first in the machine and then on a cartridge: whether there is one. The
/// functions after this one talk to the one it found. The interrupts are off.
pub fn find() -> bool {
    [BUILT_IN, CARTRIDGE].into_iter().any(|first| {
        // SAFETY: the only place that writes it.
        unsafe { VDP_PORT = first };
        unlock()
    })
}

/// Unlocks the V9968's extended registers and puts it in its extended mode, as its Technical Data
/// Book says (sections 2.7 and 3.1): whether it is a V9968.
fn unlock() -> bool {
    output(INTERRUPTS, 0); // bit 7 = 0: the lock off
    register(21, 0x3A); // V58 = 0: the extended mode; the other bits as HRA!'s demos have them
    (status(1) >> 1) & 0x1F == V9968
}

/// A part of the assets in the ROM: its bank, its address in page 2 and its bytes.
#[derive(Clone, Copy)]
pub struct Part {
    pub bank: u8,
    pub address: u16,
    pub length: u16,
}

impl Part {
    /// Block `block` of 256 bytes after the first one.
    pub const fn block(self, block: u8) -> Self {
        let block = (self.address >> 8 & 0x3F) + block as u16;
        Self { bank: self.bank + (block >> 6) as u8, address: 0x8000 | (block & 0x3F) << 8, length: 256 }
    }

    /// The page of season `season`, four banks each, after the first one.
    pub const fn season(self, season: u8) -> Self {
        Self { bank: self.bank + 4 * season, ..self }
    }

    /// To the VRAM, from `address` of the 64 KB page `page`.
    pub fn load(self, page: u8, address: u16) {
        self.source(DATA);
        register(14, page << 2 | (address >> 14) as u8);
        output(CONTROL, address as u8);
        output(CONTROL, (address >> 8) as u8 & 0x3F | 0x40);
        self.send();
    }

    /// The first 32 bytes, to the memory.
    pub fn read(self, to: &mut [u8; 32]) {
        // SAFETY: the routine is in page 1 and puts the code's bank back in page 2.
        unsafe {
            rom_source(self.bank, 0);
            rom_read(self.address, to.as_mut_ptr());
        }
    }

    /// To the extended palette, from entry `entry`: three bytes each.
    pub fn load_palette(self, entry: u8) {
        self.source(PALETTE);
        register(16, entry);
        self.send();
    }

    /// The interrupts off, and the way from the ROM to the port ready.
    fn source(self, offset: u8) {
        // SAFETY: a port of the VDP; `send` follows.
        unsafe { rom_source(self.bank, port(offset)) };
    }

    fn send(self) {
        // SAFETY: a part of the ROM; the routine is in page 1 and puts the code's bank back in
        // page 2.
        unsafe { rom_out(self.address, self.length) };
    }
}

/// Changes entry `entry` of the extended palette to the first three bytes of `colour`, in the RAM.
pub fn colour(entry: u8, colour: &[u8]) {
    debug_assert!(colour.len() >= 3);
    // The way of the ROM's parts, which leaves the RAM where it is.
    Part { bank: 1, address: colour.as_ptr() as u16, length: 3 }.load_palette(entry);
}

/// SCREEN 8 with the extended palette and the sprites of mode 3, still off: page 0 shows, the
/// sprites' attributes are at FA00h or at FE00h and their patterns at 20000h; `border` is one of the
/// screen's fixed colours. The interrupts are off.
pub fn screen(fifty: bool, border: u8) {
    // SAFETY: the interrupts are off.
    unsafe { HIDDEN_TABLE = 0x7E };
    patterns(0);
    for (number, value) in [
        (20, 0x19), // SP3, EPAL and HS, the fast commands; first, because SP3 changes how the VRAM is laid out
        (0, 0x0E),  // G7
        (1, 0x02),  // the screen off
        (2, 0x1F),  // page 0
        (5, 0xF7),  // the attributes at FA00h: the other table is the hidden one
        (11, 0x01),
        (6, 2 << 5), // the patterns at 20000h
        (7, border),
        (9, if fifty { 0x82 } else { 0x80 }), // 212 lines
        (23, 0),
        (8, 0x28), // colour 0 is a colour, the sprites on
        (25, 0),   // no YJK
        (26, 0),
        (27, 0),
    ] {
        register(number, value);
    }
}

/// The BIOS's count of the frames of the machine's own VDP, its low byte.
const JIFFY: *const u8 = 0xFC9E as *const u8;
/// H.KEYI: five bytes of code that the BIOS calls at every interrupt, with all the registers saved.
const KEYI: *mut [u8; 5] = 0xFD9A as *mut [u8; 5];
/// H.TIMI: the same, at every frame of the machine's own VDP.
const TIMI: *mut [u8; 5] = 0xFD9F as *mut [u8; 5];
/// The count of the frames of a V9968 on a cartridge.
static mut FRAMES: u8 = 0;
/// What was in the hook before our routine.
static mut NEXT: [u8; 5] = [0; 5];

/// The frames shown, modulo 256, by the VDP the game is on.
pub fn frames() -> u8 {
    let count = if port(0) == CARTRIDGE { core::ptr::addr_of!(FRAMES) } else { JIFFY };
    // SAFETY: a byte that an interrupt changes.
    unsafe { count.read_volatile() }
}

/// The high byte, with the bit that means a write, of the address of the table of sprites that does
/// not show: `game.s` writes there. [`screen`] gives it its first value: the ROM starts with every
/// static at zero, whatever is written here.
#[unsafe(no_mangle)]
pub static mut HIDDEN_TABLE: u8 = 0;
/// The first byte of the hidden table that [`sprites`] writes.
#[unsafe(no_mangle)]
pub static mut SPRITES_AT: u8 = 0;
/// R#6 for the patterns of the season's sprites.
static mut PATTERNS: u8 = 0;
/// Whether the hidden table is ready, to show from the next frame.
static mut READY: bool = false;

/// Shows the hidden table, if it is ready, between two frames: in the middle of the picture the
/// sprites that move would show both where they were and where they are. An interrupt that comes
/// late, when the picture has begun, leaves it to the next one.
fn turn_between_frames() {
    // S#2, bit 6: the beam is out of the picture, above or below.
    // SAFETY: at an interrupt.
    if unsafe { READY } && status(2) & 0x40 != 0 {
        turn_tables();
    }
}

/// Shows the hidden table, if it is ready.
fn turn_tables() {
    // SAFETY: at an interrupt, or with the interrupts off.
    unsafe {
        if READY {
            READY = false;
            register(5, if HIDDEN_TABLE == 0x7E { 0xFF } else { 0xF7 });
            HIDDEN_TABLE ^= 0x7A ^ 0x7E;
            register(6, PATTERNS);
        }
    }
}

/// The sprites given from now on are those of `season`: 16 KB of patterns each, from 20000h.
pub fn patterns(season: u8) {
    // SAFETY: a byte that the interrupt only reads.
    unsafe { PATTERNS = (2 << 5) + (season << 3) };
}

/// Whether the last sprites given to [`sprites`] are on the screen.
pub fn sprites_shown() -> bool {
    // SAFETY: a byte that an interrupt changes.
    unsafe { !core::ptr::addr_of!(READY).read_volatile() }
}

/// The high byte of the address of the two tables of sprites.
pub const SPRITES: [u8; 2] = [0xFA, 0xFE];
/// Which of the two does not show: it stays so until the next [`sprites`], if the last ones are on the
/// screen ([`sprites_shown`]).
pub fn hidden_table() -> u8 {
    // SAFETY: a byte that an interrupt changes.
    unsafe { core::ptr::addr_of!(HIDDEN_TABLE).read_volatile() >> 2 & 1 }
}

/// Serves the frames of the V9968: at each the new sprites show. On a cartridge its frames are
/// counted too: the BIOS serves only the machine's own VDP.
/// Once, before [`screen`], with the interrupts off. The routines are in page 1, whatever bank is in
/// page 2: `msx/tools/place.py` puts them there.
pub fn serve_frames() {
    let (hook, routine): (_, extern "C" fn()) =
        if port(0) == CARTRIDGE { (KEYI, serve) } else { (TIMI, serve_built_in) };
    {
        // SAFETY: the interrupts are off; JP to the routine, which goes on with what was there. The
        // address is written whole: taken apart into bytes, the toolchain gives the same byte twice.
        unsafe {
            NEXT = hook.read();
            hook.cast::<u8>().write(0xC3);
            hook.cast::<u8>().add(1).cast::<extern "C" fn()>().write_unaligned(routine);
        }
    }
}

/// The V9968's interrupt, from H.KEYI: it leaves the V9968's registers and its S#0 alone.
extern "C" fn serve() {
    if input(INTERRUPTS) & FRAME != 0 {
        output(INTERRUPTS, FRAME);
        // SAFETY: written only here, and interrupts do not nest.
        unsafe { FRAMES = FRAMES.wrapping_add(1) };
        turn_between_frames();
    }
    go_on();
}

/// The frame of the V9968 built into the machine, from H.TIMI.
extern "C" fn serve_built_in() {
    turn_between_frames();
    go_on();
}

/// Goes on with what was in the hook.
fn go_on() {
    // SAFETY: the five bytes that were in the hook are a routine wherever they are.
    unsafe { core::mem::transmute::<*const [u8; 5], extern "C" fn()>(core::ptr::addr_of!(NEXT))() };
}

/// The screen on, with its interrupt and the sprites given until now.
pub fn show() {
    turn_tables();
    register(1, 0x62);
}

/// What a copy does with each pixel.
#[derive(Clone, Copy)]
#[repr(u8)]
pub enum Copy {
    /// `HMMM`: all of them.
    Whole = 0xD0,
    /// `LMMM` with `TIMP`: not those of colour 0.
    Stamp = 0x98,
}

/// Copies `size` pixels from `from` to `to`, x and y with 256 rows a page, by the command engine:
/// it returns as soon as the copy starts.
pub fn copy(from: (u16, u16), to: (u16, u16), size: (u16, u16), how: Copy) {
    let mut registers = [0; 15];
    for (pair, value) in
        registers.as_chunks_mut::<2>().0.iter_mut().zip([from.0, from.1, to.0, to.1, size.0, size.1])
    {
        *pair = value.to_le_bytes();
    }
    // R#44 and R#45, the colour and the direction, stay at zero: right and down.
    registers[14] = how as u8;
    // SAFETY: 15 bytes; the rectangles are inside the VRAM.
    unsafe { command(registers.as_ptr()) };
}

/// Shows `attributes`, 8 bytes a sprite, ended by [`END`], from the next frame, after the first `after`
/// sprites of the hidden table, which stay as they are.
pub fn sprites(attributes: &[u8], after: u8) {
    let ready = core::ptr::addr_of_mut!(READY);
    // SAFETY: the slice's bytes; the tables have 512 each. While it is not ready the interrupt leaves
    // the hidden table alone.
    unsafe {
        ready.write_volatile(false);
        SPRITES_AT = after * 8;
        sprites_out(attributes.as_ptr(), attributes.len() as u16);
        ready.write_volatile(true);
    }
}

/// The Y that hides its sprite and all those after it, with its high bits: what they were in the table
/// would make it another Y, and the old sprites after it would show.
pub const END: [u8; 2] = [216, 0];
