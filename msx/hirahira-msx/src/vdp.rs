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
    /// Waits for the command engine and gives it the 15 bytes of R#32–R#46.
    fn command(registers: *const u8);
    /// Writes `length` bytes to the sprites' attributes.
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

/// SCREEN 8 with the extended palette and the sprites of mode 3, still off: page 0 shows, the
/// sprites' attributes are at FA00h and their patterns at 20000h. The interrupts are off.
pub fn screen(fifty: bool) {
    for (number, value) in [
        (20, 0x18), // SP3 and EPAL; first, because SP3 changes how the VRAM is laid out
        (0, 0x0E),  // G7
        (1, 0x02),  // the screen off
        (2, 0x1F),  // page 0
        (5, 0xF7),  // the attributes at FA00h
        (11, 0x01),
        (6, 2 << 5),                          // the patterns at 20000h
        (7, 0),                               // the border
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
/// The count of the frames of a V9968 on a cartridge.
static mut FRAMES: u8 = 0;
/// What was in H.KEYI before [`serve`].
static mut NEXT: [u8; 5] = [0; 5];

/// The frames shown, modulo 256, by the VDP the game is on.
pub fn frames() -> u8 {
    let count = if port(0) == CARTRIDGE { core::ptr::addr_of!(FRAMES) } else { JIFFY };
    // SAFETY: a byte that an interrupt changes.
    unsafe { count.read_volatile() }
}

/// Makes the frames of a V9968 on a cartridge count: the BIOS serves only the machine's own VDP.
/// Once, before [`screen`], with the interrupts off. After it the code must be in pages 1 and 2
/// whenever the interrupts are on.
pub fn serve_frames() {
    if port(0) == CARTRIDGE {
        // SAFETY: the interrupts are off; JP to `serve`, which goes on with what was there. The
        // address is written whole: taken apart into bytes, the toolchain gives the same byte twice.
        unsafe {
            NEXT = KEYI.read();
            KEYI.cast::<u8>().write(0xC3);
            KEYI.cast::<u8>().add(1).cast::<extern "C" fn()>().write_unaligned(serve);
        }
    }
}

/// The V9968's interrupt, from H.KEYI: it leaves the V9968's registers and its S#0 alone.
extern "C" fn serve() {
    if input(INTERRUPTS) & FRAME != 0 {
        output(INTERRUPTS, FRAME);
        // SAFETY: written only here, and interrupts do not nest.
        unsafe { FRAMES = FRAMES.wrapping_add(1) };
    }
    // SAFETY: the five bytes that were in H.KEYI are a routine wherever they are.
    unsafe { core::mem::transmute::<*const [u8; 5], extern "C" fn()>(core::ptr::addr_of!(NEXT))() };
}

/// The screen on, with its interrupt.
pub fn show() {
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

/// Shows `sprites`, 8 bytes each, ended by [`HIDE`].
pub fn sprites(attributes: &[u8]) {
    // SAFETY: the slice's bytes; the table, 512 bytes, and its end are below the page's end.
    unsafe { sprites_out(attributes.as_ptr(), attributes.len() as u16) };
}

/// The Y that hides its sprite and all those after it.
pub const HIDE: u8 = 216;
