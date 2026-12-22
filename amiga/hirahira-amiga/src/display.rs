//! The screen: Intuition PAL hires interlaced 640 × 512 with 6 bitplanes, 64 colours plus those the
//! copper reloads in bands ([`crate::copper`]), with the double buffer of `AllocScreenBuffer`, a
//! borderless backdrop window for the keys and the hidden pointer, and the hardware sprites for
//! what moves. System calls (ADR 0024), with what had to be done by hand for the sprites described
//! in [`Sprites`], and the buffer swap without `ChangeScreenBuffer` described in [`crate::hooks`]:
//! with the AROS ROM it cost 3.3 ms per field on the 68030 and 11.5 on the stock A1200, and with
//! Kickstart 3.1 it does not bring the new jump of the `UCopList` onto the screen, so not the new
//! colours either.

use crate::blits::Queue;
use crate::blitter::Surface;
use crate::copper::{self, Channel, Placed, Plan, Program, Words};
use crate::hooks::{Hooks, Planes};
use crate::sprites::{Chain, DUMMY_LINE, Origin, Target, Write};
use crate::sys::exec;
use crate::sys::graphics::{self, Graphics};
use crate::sys::intuition::{self, Intuition};
use crate::sys::{Ptr, offsets, peek8, peek16, peek32, poke32};

/// Width of the screen.
pub const WIDTH: u32 = 640;
/// Height of the screen.
pub const HEIGHT: u32 = 512;
/// Bitplanes.
pub const DEPTH: u32 = 6;
/// Colours.
pub const COLOURS: usize = 1 << DEPTH;
/// The screen mode.
const MODE: u32 = graphics::PAL_HIRES_LACE;

/// Why the screen does not open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The AGA chipset is missing, or the PAL hires interlaced mode with 64 colours.
    NoAga,
    /// The screen, the window or the buffers do not open.
    NoScreen,
    /// The buffers are not interleaved, or the memory for the blit queue is missing.
    Blitter,
    /// The system's copper lists lack the bitplane pointers or the jump to ours.
    Copper,
}

/// What changed in the program since the list not shown was last written ([`Display::recolour`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recolour {
    /// Only the colours the copper alone loads, the bloom and the sprite banks.
    Copper,
    /// The other colours too, or the instructions.
    All,
    /// All the colours, which the game has already written into the list
    /// ([`Display::colour_words`]).
    Written,
}

/// The palette for `LoadRGB32`: how many colours and from which, three longs per colour, a zero.
#[derive(Debug)]
pub struct Palette {
    table: [u32; 1 + COLOURS * 3 + 1],
}

impl Palette {
    /// A black palette.
    #[must_use]
    pub const fn new() -> Self {
        Self { table: [0; 1 + COLOURS * 3 + 1] }
    }

    /// All the colours at `level` sixteenths (16: full), the rest of the way towards the washi
    /// `veil`: the first from RGB bytes, `rgb`, the others black. Black through the light is the
    /// same for all of them, worked out once: in a step of a fade only the first 64 colours are not
    /// black, and the light of the other 192 cost a tenth of a field on the stock A1200.
    pub fn fill(&mut self, rgb: &[[u8; 3]], level: u32, veil: [u8; 3]) {
        self.table[0] = u32::try_from(COLOURS).unwrap_or(0) << 16;
        let light = crate::fubuki::Veil::new(veil, level);
        let longs = |colour: [u8; 3]| light.apply(colour).map(|byte| u32::from_be_bytes([byte; 4]));
        let (given, black) =
            self.table[1..=COLOURS * 3].as_chunks_mut::<3>().0.split_at_mut(rgb.len().min(COLOURS));
        for (slots, colour) in given.iter_mut().zip(rgb) {
            *slots = longs(*colour);
        }
        black.fill(longs([0; 3]));
        self.table[1 + COLOURS * 3] = 0;
    }

    fn as_ptr(&self) -> *const u32 {
        self.table.as_ptr()
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self::new()
    }
}

/// The open screen, with its two buffers.
#[derive(Debug)]
pub struct Display {
    gfx: Graphics,
    intuition: Intuition,
    screen: Ptr,
    window: Ptr,
    /// The empty pointer: 64 wide if there is `pointerclass`, otherwise the old one.
    pointer: Pointer,
    sprites: Option<Sprites>,
    buffers: [Ptr; 2],
    /// The planes of the two buffers.
    planes: [Planes; 2],
    /// The system's copper lists, of the long field and of the short one, with the places where the
    /// buffer is swapped.
    system: [Option<SystemList>; 2],
    /// The buffer being drawn on; the other is on screen.
    back: usize,
    /// Our copper list that the system jumps to now.
    shown_list: u32,
    /// True if the previous buffer stays on screen until the next vertical blank.
    old_shown: bool,
    /// True after [`Display::show`].
    shown: bool,
    /// The chains copied into Chip RAM since [`Display::take_copies`], for the service ema.
    copies: u32,
    /// The blit queue of the frame: [`Display::swap`] waits for it.
    queue: Option<Queue>,
    /// The keys held down: the game takes the machine only with none ([`crate::bare`]).
    held: crate::bare::Held,
    /// True with the AROS ROM, where loading the palette remakes the system lists: for a field
    /// the screen shows one colour alone.
    remakes: bool,
}

/// A copper list of the system: where it starts, and its places.
#[derive(Clone, Copy, Debug)]
struct SystemList {
    start: *mut u16,
    hooks: Hooks,
}

/// The instructions read at most in a system list, looking for its end.
const SYSTEM_MAX_INSTRUCTIONS: usize = 4096;
/// How far a system pointer can be from the plane: two interleaved rows.
const SYSTEM_REACH: u32 = 2 * WIDTH / 8 * DEPTH;

/// The empty pointer from before `pointerclass`: control, one transparent row and end, in Chip
/// RAM.
const POINTER_BYTES: u32 = 12;

/// The empty pointer.
#[derive(Debug)]
enum Pointer {
    /// None yet.
    None,
    /// A `pointerclass` object 64 pixels wide, with its empty BitMap. That way the system sets
    /// 64-pixel-wide sprites in `FMODE` for the whole screen.
    Wide { object: Ptr, bit_map: Ptr },
    /// The data of `SetPointer`, 16 wide: then the hardware sprites are not used.
    Narrow(Ptr),
}

/// The game's sprite channels, in the order of the chains: 2+3 attached for the pair's pivot, 4+5
/// for the satellite, each 64 pixels wide; 6 for the petals. 0 belongs to the pointer; 1 and 7 are
/// free, since the landing squares are in the field.
pub const NUMBERS: [u32; CHANNELS] = [2, 3, 4, 5, 6];
/// How many channels the game uses.
pub const CHANNELS: usize = 5;
const _: () = assert!(NUMBERS[PETALS] as usize == crate::petals::CHANNELS[0]);
/// The first chain of the pair: the pivot, even and odd, then the satellite.
pub const PAIR: usize = 0;
/// The chain of the petals.
pub const PETALS: usize = 4;
/// The words of a channel's chain in Chip RAM.
pub const CHAIN_WORDS: usize = 1024;
/// The channels' chains, in our memory.
pub type Chains = [Chain<CHAIN_WORDS>; CHANNELS];
/// The chipset registers are at `$DFF000`.
const CUSTOM: u32 = 0x00DF_F000;

/// The game's hardware sprites, with system calls where they work and by hand where they do not.
/// Tested in Copperline with the AROS ROM:
///
/// - **The channels** are reserved with `GetSprite`, as the system asks, so nobody else uses them.
/// - **The width** of 64 pixels is set by the system: the empty pointer is a `pointerclass` object
///   64 wide (`POINTERA_WordWidth` 4), and from there the system writes the sprite bits into
///   `FMODE` for the whole screen, without touching the bitplane ones.
/// - **The data** is not: with the AROS ROM `AllocSpriteDataA` gives an `ExtSprite` without data and
///   rejects `SPRITEA_Attached`, `ChangeExtSpriteA` with that sprite locks up the machine a few
///   frames later, and `MoveSprite` writes the positions into the registers instead of the data.
///   So the data chains of the sprites, with the control words, are written by the game into its
///   Chip RAM ([`crate::sprites::Chain`]).
/// - **The colours and the channel pointers**: a `UCopList` on the screen's ViewPort
///   ([`crate::copper::Program`]). At the top it points each channel at its chain with `CMOVE`s of
///   `SPRxPT`, and writes `SPRxPOS` and `SPRxCTL` of a dummy row ([`DUMMY_LINE`]): the system's
///   copper reaches the ViewPort after the DMA has already read the frame's control words, and
///   only this way does it read new ones. Then the sprite banks with `BPLCON4`, hires sprites with
///   `BPLCON3`, and the colours: those of the top and, at every band, those of the painting.
///   The `UCopList` is only a jump to one of our two lists, which the system copies into its
///   lists of the two fields; to change the colours the other list is written
///   ([`Display::recolour`]) and the game changes the jump there, together with the buffer
///   ([`Display::swap`], [`crate::hooks`]).
/// - **When to write**: a piece takes one row in two, and which ones depends on the field and on
///   its top row; each channel therefore has two chains in Chip RAM, one per variant. Right after
///   the vertical blank ([`Display::commit`]) each channel gets the whole chain written if the
///   image changes, only the two control words if the piece moves, and the channel pointer in the
///   two copper lists if the variant changes. The falling pair has no chain at all if it can:
///   its images are in Chip RAM as the DMA reads them, and the copper points the channel at the
///   first row of the piece and writes its control words ([`crate::sprites::Write::Direct`]): a
///   new image, a newborn pair, a sway frame or a move cost four words in the two lists.
/// - **The pair's banks**: the row-by-row `BPLCON4` changes that do not fit in the fixed slots of
///   the list go into blocks outside the list ([`crate::copper`]), in separate Chip RAM, all in
///   one 64 KB page ([`Jumps`]): each entry always jumps, to its block or to its return, and the
///   game changes only the low half of the address, one word. That way the copper, even if it
///   reads the list while the game writes it, always jumps to a whole block. The blocks are
///   written when the field is prepared, in the area the jumps do not point to
///   ([`Display::write_pair`]); after the vertical blank the words of the fixed slots and the
///   jumps are left ([`Display::jump_pair`]). The block of the last entry before beam line 256
///   returns to the wait for line 255 ([`crate::copper::Program::resume`]).
#[derive(Debug)]
struct Sprites {
    /// In Chip RAM: the `SimpleSprite`s of the reserved channels, then the chains, aligned to 8
    /// bytes for the 64-bit DMA.
    memory: Ptr,
    taken: [bool; CHANNELS],
    origin: Origin,
    /// The instructions of the `UCopList`, to rewrite where it jumps.
    instructions: Ptr,
    /// Which of our two copper lists is the one of the `UCopList`.
    current: usize,
    /// Which of the two lists have the whole current program, besides the screen colours: only in
    /// those is rewriting the screen colours enough.
    whole: [bool; 2],
    /// The shape of the program each list was last written with whole ([`Program::shape`]): in a
    /// list with the program's shape rewriting the values of the colours is enough.
    shapes: [u32; 2],
    /// Where each channel points in the copper lists, and the control words written there: the
    /// empty chain or one of its two variants, with the dummy row, or an image of the pair with
    /// the control words of its piece.
    aimed: [(u32, (u16, u16)); CHANNELS],
    /// The control words of the dummy row.
    dummy: (u16, u16),
    /// The pair's jumps.
    jumps: Jumps,
}

/// The Chip RAM of the pair's jumps, in a 64 KB page: for each of the two real lists the entries'
/// returns, three instructions each, then two areas for the blocks. The game writes the blocks of
/// a field into the area the list does not use, then makes the entries jump there: the other area
/// stays whole as long as the copper can read it, until the next vertical blank.
#[derive(Debug)]
struct Jumps {
    memory: Ptr,
    /// The area of blocks of each list that the entries jump into now.
    area: [usize; 2],
}

/// The chain of channel `index` for `target` in the Chip RAM of the sprites at `memory`: an image
/// read where it is has none, and gets the empty one.
fn sprites_chain(memory: Ptr, index: usize, target: Target) -> Ptr {
    memory.wrapping_add(match target {
        Target::Empty | Target::Direct => EMPTY_AT,
        Target::Variant(variant) => SPRITES_HEAD + (index * 2 + usize::from(variant & 1)) * CHAIN_WORDS * 2,
    })
}

/// The words of an entry's return: `COP2LCH`, `COP2LCL` and `COPJMP2`.
const RETURN_WORDS: usize = 6;
/// The words of an area of blocks: for each change a wait and a `MOVE`, and the return of each
/// entry.
const AREA_WORDS: usize = 4 * copper::MAX_CHANGES + RETURN_WORDS * copper::ENTRIES;
/// The words of the jumps of a list: the returns and the two areas.
const JUMP_LIST_WORDS: usize = RETURN_WORDS * copper::ENTRIES + 2 * AREA_WORDS;
#[allow(clippy::cast_possible_truncation, reason = "about 3 KB")]
const JUMPS_BYTES: u32 = (2 * JUMP_LIST_WORDS * 2) as u32;

/// The Chip RAM of the sprites: the `SimpleSprite`s in 96 bytes, then the chains, two per channel,
/// one for each of the two rows in every two ([`crate::sprites::Shown`]), then the empty chain and
/// the lists.
const SPRITES_HEAD: usize = 96;
/// A `CopIns`: the code, then two words.
const COPINS_SIZE: usize = 6;
const _: () = assert!(CHANNELS * offsets::SIMPLE_SPRITE_SIZE <= SPRITES_HEAD);
#[allow(clippy::cast_possible_truncation, reason = "about 14 KB")]
const SPRITES_BYTES: u32 = (EMPTY_AT + EMPTY_WORDS * 2 + 2 * LIST_WORDS * 2) as u32;
/// The empty chain: the dummy row and the end, all at zero.
const EMPTY_WORDS: usize = 16;
const EMPTY_AT: usize = SPRITES_HEAD + CHANNELS * 2 * CHAIN_WORDS * 2;
/// The words of one of our copper lists: two per instruction, plus the wait for line 256 and the
/// end.
const LIST_WORDS: usize = crate::copper::LIST_WORDS;
/// The registers of the jump to the second copper list.
const COP2LCH: u32 = 0x084;
const COP2LCL: u32 = 0x086;
const COPJMP2: u32 = 0x08A;

impl Display {
    /// Turns AGA on if needed, opens the screen behind the others with this palette, the window and
    /// the buffers.
    ///
    /// # Errors
    ///
    /// [`Problem`] if AGA is missing or the screen does not open; whatever had opened is closed.
    #[inline(never)]
    #[optimize(size)]
    pub fn open(
        gfx: Graphics,
        intuition: Intuition,
        palette: &Palette,
        program: &mut Program,
        nasty: bool,
    ) -> Result<Self, Problem> {
        if !aga(gfx) {
            return Err(Problem::NoAga);
        }
        let mut display = Self {
            gfx,
            intuition,
            screen: core::ptr::null_mut(),
            window: core::ptr::null_mut(),
            pointer: Pointer::None,
            sprites: None,
            buffers: [core::ptr::null_mut(); 2],
            planes: [[0; DEPTH as usize]; 2],
            system: [None; 2],
            back: 1,
            shown_list: 0,
            old_shown: false,
            shown: false,
            copies: 0,
            queue: None,
            remakes: crate::sys::exec::version() >= 50,
            held: crate::bare::Held::default(),
        };
        if !display.open_all(palette, program) {
            return Err(Problem::NoScreen);
        }
        let interleaved = (0..2).all(|index| {
            // SAFETY: the BitMaps of the buffers, open.
            let (row, first, second) = unsafe {
                let bit_map = display.bit_map(index);
                (
                    peek16(bit_map, offsets::BIT_MAP_BYTES_PER_ROW),
                    peek32(bit_map, offsets::BIT_MAP_PLANES),
                    peek32(bit_map, offsets::BIT_MAP_PLANES + 4),
                )
            };
            u32::from(row) == WIDTH / 8 * DEPTH && second.wrapping_sub(first) == WIDTH / 8
        });
        display.queue = Queue::new(gfx, nasty);
        if !interleaved || display.queue.is_none() {
            return Err(Problem::Blitter);
        }
        for index in 0..2 {
            let base = display.surface(index).base;
            display.planes[index] =
                core::array::from_fn(|plane| base + WIDTH / 8 * u32::try_from(plane).unwrap_or(0));
        }
        if let Some(sprites) = &display.sprites {
            display.shown_list = sprites.list(sprites.current) as u32;
            // The living colours write the painting's words into both lists from the vertical
            // blank ([`crate::living`]).
            crate::living::attach([sprites.list(0), sprites.list(1)], sprites.origin.v, program);
        }
        Ok(display)
    }

    fn open_all(&mut self, palette: &Palette, program: &mut Program) -> bool {
        use intuition::{
            CUSTOM_SCREEN, IDCMP_RAWKEY, SA_BEHIND, SA_COLORS32, SA_DEPTH, SA_DISPLAY_ID, SA_DRAGGABLE,
            SA_EXCLUSIVE, SA_HEIGHT, SA_INTERLEAVED, SA_QUIET, SA_SHOW_TITLE, SA_TITLE, SA_TYPE, SA_WIDTH,
            TAG_DONE, WA_ACTIVATE, WA_BACKDROP, WA_BORDERLESS, WA_CUSTOM_SCREEN, WA_HEIGHT, WA_IDCMP,
            WA_LEFT, WA_NO_CARE_REFRESH, WA_RMB_TRAP, WA_SIMPLE_REFRESH, WA_TOP, WA_WIDTH,
        };
        let title = b"HiraHira\0";
        let screen_tags = [
            SA_DISPLAY_ID,
            MODE,
            SA_WIDTH,
            WIDTH,
            SA_HEIGHT,
            HEIGHT,
            SA_DEPTH,
            DEPTH,
            SA_COLORS32,
            palette.as_ptr() as u32,
            SA_INTERLEAVED,
            1,
            SA_TYPE,
            CUSTOM_SCREEN,
            SA_QUIET,
            1,
            SA_SHOW_TITLE,
            0,
            SA_DRAGGABLE,
            0,
            SA_EXCLUSIVE,
            1,
            SA_BEHIND,
            1,
            SA_TITLE,
            title.as_ptr() as u32,
            TAG_DONE,
        ];
        // SAFETY: the tags end with TAG_DONE; palette and title outlive the call.
        self.screen = unsafe { self.intuition.open_screen(&screen_tags) };
        if self.screen.is_null() {
            return false;
        }
        let window_tags = [
            WA_CUSTOM_SCREEN,
            self.screen as u32,
            WA_LEFT,
            0,
            WA_TOP,
            0,
            WA_WIDTH,
            WIDTH,
            WA_HEIGHT,
            HEIGHT,
            WA_BORDERLESS,
            1,
            WA_BACKDROP,
            1,
            WA_ACTIVATE,
            1,
            WA_RMB_TRAP,
            1,
            WA_NO_CARE_REFRESH,
            1,
            WA_SIMPLE_REFRESH,
            1,
            WA_IDCMP,
            IDCMP_RAWKEY,
            TAG_DONE,
        ];
        // SAFETY: the tags end with TAG_DONE and the screen is open.
        self.window = unsafe { self.intuition.open_window(&window_tags) };
        if self.window.is_null() {
            return false;
        }
        self.pointer = self.hide_pointer();
        if matches!(self.pointer, Pointer::None) {
            return false;
        }
        for (index, flags) in [(0, intuition::SB_SCREEN_BITMAP), (1, 0)] {
            // SAFETY: the screen is open.
            let buffer = unsafe { self.intuition.alloc_screen_buffer(self.screen, flags) };
            if buffer.is_null() {
                return false;
            }
            self.buffers[index] = buffer;
        }
        if matches!(self.pointer, Pointer::Wide { .. }) {
            self.sprites = self.take_sprites(program);
        }
        true
    }

    /// Hides the pointer with an empty one 64 wide, if there is `pointerclass`, or 16 wide.
    fn hide_pointer(&self) -> Pointer {
        use intuition::{
            POINTERA_BIT_MAP, POINTERA_WORD_WIDTH, POINTERA_X_RESOLUTION, POINTERXRESN_LORES, TAG_DONE,
            WA_POINTER,
        };
        let bit_map = self.gfx.alloc_bit_map((64, 1), 2, graphics::BMF_CLEAR, core::ptr::null_mut());
        if !bit_map.is_null() {
            let tags = [
                POINTERA_BIT_MAP,
                bit_map as u32,
                POINTERA_WORD_WIDTH,
                4,
                POINTERA_X_RESOLUTION,
                POINTERXRESN_LORES,
                TAG_DONE,
            ];
            // SAFETY: the tags end with TAG_DONE and the BitMap lives as long as the object.
            let object = unsafe { self.intuition.new_object(b"pointerclass\0", &tags) };
            if !object.is_null() {
                // SAFETY: the window is open; the object lives as long as the window uses it.
                unsafe {
                    self.intuition.set_window_pointer(self.window, &[WA_POINTER, object as u32, TAG_DONE]);
                };
                return Pointer::Wide { object, bit_map };
            }
            // SAFETY: nobody uses it.
            unsafe { self.gfx.free_bit_map(bit_map) };
        }
        let data = exec::alloc_mem(POINTER_BYTES, exec::MEMF_CHIP | exec::MEMF_CLEAR);
        if data.is_null() {
            return Pointer::None;
        }
        // SAFETY: the window is open and the pointer stays in Chip RAM while the window lives.
        unsafe { self.intuition.set_pointer(self.window, data, 1, 16) };
        Pointer::Narrow(data)
    }

    /// Reserves the game's channels, prepares their Chip RAM and the `UCopList` of program
    /// `program`, with the channels pointed at the chains; nothing if a channel already belongs to
    /// others or the memory is missing, and then the pair goes into the field, and there are no petals.
    fn take_sprites(&self, program: &mut Program) -> Option<Sprites> {
        let memory = exec::alloc_mem(SPRITES_BYTES, exec::MEMF_CHIP | exec::MEMF_CLEAR);
        if memory.is_null() {
            return None;
        }
        let jumps = alloc_in_page(JUMPS_BYTES);
        let mut sprites = Sprites {
            memory,
            taken: [false; CHANNELS],
            origin: Origin::PAL,
            instructions: core::ptr::null_mut(),
            current: 0,
            whole: [false; 2],
            shapes: [0; 2],
            aimed: [(0, (0, 0)); CHANNELS],
            dummy: (0, 0),
            jumps: Jumps { memory: jumps, area: [0; 2] },
        };
        sprites.dummy = sprites.origin.control(0, DUMMY_LINE, 1, false);
        for (index, aimed) in sprites.aimed.iter_mut().enumerate() {
            *aimed = (sprites_chain(memory, index, Target::Variant(0)) as u32, sprites.dummy);
        }
        if jumps.is_null() {
            sprites.release(self.gfx);
            return None;
        }
        for (index, (taken, number)) in sprites.taken.iter_mut().zip(NUMBERS).enumerate() {
            // SAFETY: the SimpleSprite is in our Chip RAM as long as the channel is ours.
            let got = unsafe { self.gfx.get_sprite(memory.add(index * offsets::SIMPLE_SPRITE_SIZE), number) };
            *taken = got == number.cast_signed();
        }
        let list = exec::alloc_mem(offsets::U_COP_LIST_SIZE, exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
        if !sprites.taken.iter().all(|taken| *taken) || list.is_null() {
            if !list.is_null() {
                // SAFETY: just allocated, nobody uses it.
                unsafe { exec::free_mem(list, offsets::U_COP_LIST_SIZE) };
            }
            sprites.release(self.gfx);
            return None;
        }
        let channels: [Channel; CHANNELS] = core::array::from_fn(|index| Channel {
            number: u16::try_from(NUMBERS[index]).unwrap_or(0),
            chain: sprites.aimed[index].0,
            control: sprites.dummy,
        });
        // The colours go back to black: the game puts them back, reloading them after opening the screen.
        program.rebuild(&channels);
        sprites.install_jumps(program);
        let gfx = self.gfx;
        // SAFETY: the screen is open; the UCopList is ours until it is given to the ViewPort, which
        // then frees it with the screen.
        unsafe {
            let view_port = self.screen.add(offsets::SCREEN_VIEW_PORT);
            sprites.write_list(0, program);
            let target = sprites.list(0) as u32;
            let _ = gfx.u_copper_list_init(list, 8);
            gfx.c_wait(list, 0, 0);
            gfx.c_move(list, CUSTOM + COP2LCH, target >> 16);
            gfx.c_move(list, CUSTOM + COP2LCL, target & 0xFFFF);
            gfx.c_move(list, CUSTOM + COPJMP2, 0);
            gfx.c_wait(list, 10_000, 255);
            // UCopList: FirstCopList at 4; CopList: CopIns at 12.
            let first = peek32(list, 4) as Ptr;
            sprites.instructions = peek32(first, 12) as Ptr;
            exec::forbid();
            poke32(view_port, offsets::VIEW_PORT_U_COP_INS, list as u32);
            exec::permit();
            self.intuition.make_screen(self.screen);
            self.intuition.rethink_display();
        }
        Some(sprites)
    }

    /// The words of our copper list that differ from the program, plus the instructions of the
    /// `UCopList` that do not jump there: 0 if everything is as it should be.
    #[must_use]
    pub fn copper_mismatches(&self, program: &Program) -> u32 {
        let Some(sprites) = &self.sprites else {
            return 0;
        };
        #[allow(clippy::cast_ptr_alignment, reason = "AllocMem aligns to 8 bytes")]
        let list = sprites.list(sprites.current).cast::<u16>();
        let mut wrong = 0;
        copper::raw(program, sprites.origin.v, sprites.current, |at, word| {
            // SAFETY: our list, LIST_WORDS words long.
            wrong += usize::from(unsafe { list.add(at).read_volatile() } != word);
        });
        let target = sprites.list(sprites.current) as u32;
        for (index, register, value) in [(1, COP2LCH, target >> 16), (2, COP2LCL, target & 0xFFFF)] {
            let copins = sprites.instructions.wrapping_add(index * COPINS_SIZE);
            // SAFETY: the CopIns of our UCopList.
            let (first, second) = unsafe { (peek16(copins, 2), peek16(copins, 4)) };
            wrong += usize::from(u32::from(first & 0x1FE) != register || u32::from(second) != value);
        }
        u32::try_from(wrong).unwrap_or(u32::MAX)
    }

    /// The words of our copper list that is not shown, for the values of all the colours, if it
    /// has the shape of `program`: in a step of a fade rewriting them is enough
    /// ([`Program::light_set`]). Until [`Display::recolour`] with [`Recolour::Written`] the
    /// living colours leave the list alone.
    pub fn colour_words(&mut self, program: &Program) -> Option<Words> {
        let sprites = self.sprites.as_ref()?;
        let back = 1 - sprites.current;
        if sprites.shapes[back] != program.shape() {
            return None;
        }
        crate::living::hold(true);
        #[allow(clippy::cast_ptr_alignment, reason = "AllocMem aligns to 8 bytes")]
        let list = sprites.list(back).cast::<u16>();
        // SAFETY: our list, LIST_WORDS words long, not shown, with the program's instructions
        // since it has its shape; the living colours hold off until `recolour`.
        Some(unsafe { Words::new(list, sprites.origin.v) })
    }

    /// Brings `program` into our copper list that is not shown, as `change` says, and makes the
    /// `UCopList` jump there, for when the system remakes its lists. On screen the new jump arrives
    /// with the next [`Display::swap`], and with it the new colours, all together with the
    /// buffer. When only the values of the colours changed, not the instructions, the rows with
    /// another bank stay the same, and are not counted again.
    pub fn recolour(&mut self, program: &Program, change: Recolour) {
        let Some(sprites) = &mut self.sprites else {
            return;
        };
        let back = 1 - sprites.current;
        if change == Recolour::Written {
            // The game has already written all the colours into the list ([`Display::colour_words`]).
            crate::living::restore(sprites.list(back));
            crate::living::hold(false);
            sprites.whole = [false; 2];
            sprites.whole[back] = true;
        } else if change == Recolour::Copper && sprites.whole[back] {
            // Only the screen colours change: their words are rewritten, not the whole list.
            #[allow(clippy::cast_ptr_alignment, reason = "AllocMem aligns to 8 bytes")]
            let target = sprites.list(back).cast::<u16>();
            program.screen_words(sprites.origin.v, |at, word| {
                if at < LIST_WORDS {
                    // SAFETY: our list, LIST_WORDS words long.
                    unsafe { target.add(at).write_volatile(word) };
                }
            });
        } else {
            // While the game writes the whole list the living colours leave both alone, then go
            // back into it at the levels they show ([`crate::living`]).
            crate::living::hold(true);
            sprites.write_list(back, program);
            crate::living::restore(sprites.list(back));
            crate::living::hold(false);
            // The other list still has the previous program, if this one changed.
            sprites.whole[1 - back] &= change == Recolour::Copper;
            sprites.whole[back] = true;
        }
        let target = sprites.list(back) as u32;
        for (index, value) in [(1, target >> 16), (2, target & 0xFFFF)] {
            #[allow(clippy::cast_ptr_alignment, reason = "the CopIns sit on words")]
            let copins = sprites.instructions.wrapping_add(index * COPINS_SIZE + 4).cast::<u16>();
            // SAFETY: the CopIns of our UCopList: the value of a CMOVE.
            unsafe { copins.write_volatile(u16::try_from(value).unwrap_or(0)) };
        }
        sprites.current = back;
    }

    /// The value of `FMODE` (`$1FC`) that the system writes in its copper lists, if it writes it:
    /// how many words the chipset reads for each bitplane and sprite access.
    #[must_use]
    pub fn fmode(&self) -> Option<u16> {
        const FMODE: u16 = 0x1FC;
        self.system_lists().into_iter().filter(|start| !start.is_null()).find_map(|start| {
            // The last one, the one that stays for the screen.
            list_words(start)
                .as_chunks::<2>()
                .0
                .iter()
                .rfind(|&&[code, _]| code & 1 == 0 && code & 0x1FE == FMODE)
                .map(|&[_, value]| value)
        })
    }

    /// True if the pair goes on the hardware sprites.
    #[must_use]
    pub const fn has_sprites(&self) -> bool {
        self.sprites.is_some()
    }

    /// The sprite writes of this field, right after the vertical blank: for each channel the whole
    /// chain, prepared in `chains`, or only its control words, or nothing; then the pointers of the
    /// channels that change chain, in `program` and in both lists. True if it finished after the
    /// dummy row: then the sprites arrive one field later.
    pub fn commit(&mut self, writes: &[Write; CHANNELS], chains: &Chains, program: &mut Program) -> bool {
        let Some(sprites) = &mut self.sprites else {
            return false;
        };
        for (index, (write, chain)) in writes.iter().zip(chains).enumerate() {
            let Some(target) = write.target() else {
                continue;
            };
            #[allow(clippy::cast_ptr_alignment, reason = "AllocMem aligns to 8 bytes, the chains to 8")]
            let words = sprites.chain(index, target).cast::<u16>();
            let aim = match *write {
                Write::Direct { address, control } => (address, control),
                Write::Control { control: (pos, ctl), .. } => {
                    // SAFETY: the control words of the first piece, after the dummy row.
                    unsafe {
                        words.add(8).write_volatile(pos);
                        words.add(12).write_volatile(ctl);
                    }
                    (words as u32, sprites.dummy)
                }
                Write::Full { .. } => {
                    // SAFETY: the variant is in our Chip RAM, CHAIN_WORDS words long.
                    unsafe { copy_chain(words, chain) };
                    self.copies = self.copies.wrapping_add(1);
                    (words as u32, sprites.dummy)
                }
                Write::Keep | Write::Empty | Write::Point { .. } => (words as u32, sprites.dummy),
            };
            if sprites.aimed[index] != aim {
                sprites.aimed[index] = aim;
                for (at, value) in program.place(index, aim.0, aim.1).into_iter().flatten() {
                    for list in 0..2 {
                        #[allow(clippy::cast_ptr_alignment, reason = "AllocMem aligns to 8 bytes")]
                        let list = sprites.list(list).cast::<u16>();
                        // SAFETY: the value of MOVE `at`, among the instructions at the top of the list.
                        unsafe { list.add(2 * usize::from(at) + 1).write_volatile(value) };
                    }
                }
            }
        }
        let beam = Self::beam();
        let dummy = u32::from(sprites.origin.v) + u32::try_from(DUMMY_LINE).unwrap_or(0);
        (dummy..300).contains(&beam)
    }

    /// Writes chain `chain` of channel `index` into its variant `variant` before the vertical
    /// blank, while the channel shows the other one ([`crate::sprites::Shown::ahead`]): after the
    /// vertical blank only its pointer changes.
    pub fn write_ahead(&mut self, index: usize, variant: u8, chain: &Chain<CHAIN_WORDS>) {
        let Some(sprites) = &self.sprites else {
            return;
        };
        self.copies = self.copies.wrapping_add(1);
        #[allow(clippy::cast_ptr_alignment, reason = "AllocMem aligns to 8 bytes, the chains to 8")]
        let words = sprites.chain(index, Target::Variant(variant)).cast::<u16>();
        // SAFETY: the variant is in our Chip RAM, CHAIN_WORDS words long, and the DMA does not
        // read it in this field.
        unsafe { copy_chain(words, chain) };
    }

    /// The chains copied into Chip RAM since the last call.
    pub fn take_copies(&mut self) -> u32 {
        core::mem::take(&mut self.copies)
    }

    /// The lines the beam has left before the dummy row of the sprites, after which the chains no
    /// longer arrive in this field: none if it has passed it, or without sprites.
    #[must_use]
    pub fn lines_to_sprites(&self) -> u32 {
        let Some(sprites) = &self.sprites else {
            return 0;
        };
        let dummy = u32::from(sprites.origin.v) + u32::try_from(DUMMY_LINE).unwrap_or(0);
        dummy.saturating_sub(Self::beam())
    }

    /// True if the beam has passed screen row `line`, or is already in the vertical blank.
    #[must_use]
    pub fn beam_below(&self, line: u16) -> bool {
        let Some(sprites) = &self.sprites else {
            return true;
        };
        let top = u32::from(sprites.origin.v);
        let beam = Self::beam();
        beam > top + u32::from(line) || beam < top
    }

    /// Writes the blocks of the pair's banks `plan`, placed by `program` as `placed` says, for both
    /// lists, in the area the jumps do not point to: it can be done before the vertical blank,
    /// while the copper reads the other one. Says where each entry of each list will jump, the low
    /// half of the address, for [`Display::jump_pair`].
    pub fn write_pair(
        &mut self,
        program: &mut Program,
        plan: &Plan,
        placed: &Placed,
    ) -> [[u16; copper::ENTRIES]; 2] {
        let mut lows = [[0; copper::ENTRIES]; 2];
        let Some(sprites) = &mut self.sprites else {
            return lows;
        };
        let top = sprites.origin.v;
        let changes = plan.changes();
        for (list, lows) in lows.iter_mut().enumerate() {
            let area = 1 - sprites.jumps.area[list];
            let words = sprites.jump_words(list);
            let block = words.wrapping_add(RETURN_WORDS * copper::ENTRIES + area * AREA_WORDS);
            let mut at = 0;
            for (entry, (&(from, to), low)) in placed.blocks.iter().zip(lows.iter_mut()).enumerate() {
                let mine = changes.get(usize::from(from)..usize::from(to)).unwrap_or(&[]);
                let target = if mine.is_empty() || at + 4 * mine.len() + RETURN_WORDS > AREA_WORDS {
                    words.wrapping_add(entry * RETURN_WORDS)
                } else {
                    let start = block.wrapping_add(at);
                    for change in mine {
                        let instruction = [
                            copper::wait_word(top, change.line, change.at),
                            0xFFFE,
                            copper::registers::BPLCON4,
                            change.value,
                        ];
                        for (offset, word) in instruction.into_iter().enumerate() {
                            // SAFETY: inside the area, AREA_WORDS words long, which the copper does not read.
                            unsafe { block.add(at + offset).write_volatile(word) };
                        }
                        at += 4;
                    }
                    let back = program.resume(top, entry);
                    let address = sprites.list(list) as u32 + 2 * u32::try_from(back).unwrap_or(0);
                    // SAFETY: as above, the return after the changes.
                    unsafe { write_return(block.add(at), address) };
                    at += RETURN_WORDS;
                    start
                };
                #[allow(clippy::cast_possible_truncation, reason = "the low half of the address")]
                {
                    *low = target as u32 as u16;
                }
            }
        }
        lows
    }

    /// Makes the entries of both lists jump where `lows` says, to the blocks written by
    /// [`Display::write_pair`]: one word each, only where it changes, right after the vertical
    /// blank. They arrive in this field if the copper is not at their entries yet.
    pub fn jump_pair(&mut self, program: &mut Program, lows: &[[u16; copper::ENTRIES]; 2]) {
        let Some(sprites) = &mut self.sprites else {
            return;
        };
        let top = sprites.origin.v;
        for (list, lows) in lows.iter().enumerate() {
            #[allow(clippy::cast_ptr_alignment, reason = "AllocMem aligns to 8 bytes")]
            let target = sprites.list(list).cast::<u16>();
            for (entry, &low) in lows.iter().enumerate() {
                if let Some((word, value)) = program.jump(top, list, entry, low) {
                    // SAFETY: the value of the entry's `MOVE` of `COP2LCL`, in our list.
                    unsafe { target.add(word).write_volatile(value) };
                }
            }
            sprites.jumps.area[list] = 1 - sprites.jumps.area[list];
        }
    }

    /// Writes the words `words`, position and value, into both our copper lists: like the channel
    /// pointers in [`Display::commit`], they arrive in this field if the copper has not read them
    /// yet.
    pub fn poke(&mut self, words: &[(usize, u16)]) {
        let Some(sprites) = &self.sprites else {
            return;
        };
        for list in 0..2 {
            #[allow(clippy::cast_ptr_alignment, reason = "AllocMem aligns to 8 bytes")]
            let list = sprites.list(list).cast::<u16>();
            for &(at, value) in words.iter().filter(|(at, _)| *at < LIST_WORDS) {
                // SAFETY: a word of our list, LIST_WORDS words long.
                unsafe { list.add(at).write_volatile(value) };
            }
        }
    }

    /// The beam line, like the system's `VBeamPos` but from `VPOSR` and `VHPOSR` directly: the
    /// call, with its register structure, cost tens of µs on the stock A1200. `VPOSR` is read again
    /// until the eighth bit of the line does not change between the two reads.
    fn beam() -> u32 {
        loop {
            // SAFETY: VPOSR and VHPOSR can be read on any Amiga, without side effects.
            let (high, low, again) = unsafe {
                (
                    core::ptr::read_volatile(0x00DF_F004 as *const u16),
                    core::ptr::read_volatile(0x00DF_F006 as *const u16),
                    core::ptr::read_volatile(0x00DF_F004 as *const u16),
                )
            };
            if high & 1 == again & 1 {
                return u32::from(high & 1) << 8 | u32::from(low >> 8);
            }
        }
    }

    /// The field on screen: 0 if it is the long one, which shows the even rows.
    #[must_use]
    pub fn parity() -> u8 {
        // SAFETY: VPOSR can be read on any Amiga, without side effects.
        let vposr = unsafe { core::ptr::read_volatile(0x00DF_F004 as *const u16) };
        u8::from(vposr & 0x8000 == 0)
    }

    /// Waits for the next vertical blank.
    pub fn wait_field(&mut self) {
        self.gfx.wait_tof();
        self.old_shown = false;
    }

    /// Brings the screen in front of all: only from here does the system put its bitplanes into its
    /// copper lists, and only from here is the buffer swapped with those.
    ///
    /// # Errors
    ///
    /// [`Problem::Copper`] if the system lists lack the places to swap the buffer.
    pub fn show(&mut self) -> Result<(), Problem> {
        // SAFETY: the screen is open.
        unsafe { self.intuition.screen_to_front(self.screen) };
        self.shown = true;
        self.keep();
        if self.sprites.is_none() || self.placed() { Ok(()) } else { Err(Problem::Copper) }
    }

    /// Intuition, for the loader in front of the screen ([`crate::fubuki`]).
    #[must_use]
    pub const fn intuition(&self) -> Intuition {
        self.intuition
    }

    /// The BitMap of buffer `index`.
    #[must_use]
    pub fn bit_map(&self, index: usize) -> Ptr {
        // SAFETY: the buffer is allocated.
        unsafe { peek32(self.buffers[index], offsets::BUFFER_BIT_MAP) as Ptr }
    }

    /// Buffer `index` as interleaved planar memory, for the blitter.
    #[must_use]
    pub fn surface(&self, index: usize) -> Surface {
        // SAFETY: the BitMap of the buffer, interleaved as checked in `open`.
        let base = unsafe { peek32(self.bit_map(index), offsets::BIT_MAP_PLANES) };
        #[allow(clippy::cast_possible_truncation, reason = "80 bytes")]
        Surface { base, row_bytes: (WIDTH / 8) as u16 }
    }

    /// The blit queue.
    pub fn queue(&mut self) -> &mut Queue {
        // SAFETY: `open` does not return a Display without a queue.
        unsafe { self.queue.as_mut().unwrap_unchecked() }
    }

    /// The buffer being drawn on now.
    #[must_use]
    pub const fn back(&self) -> usize {
        self.back
    }

    /// Loads a palette into the screen's ViewPort.
    pub fn load(&mut self, palette: &Palette) {
        // SAFETY: the screen is open and the palette ends with a zero.
        unsafe { self.gfx.load_rgb32(self.screen.add(offsets::SCREEN_VIEW_PORT), palette.as_ptr()) };
        self.keep();
    }

    /// True if loading the palette remakes the system lists, as with the AROS ROM, whose exec is
    /// version 51.
    #[must_use]
    pub const fn remakes(&self) -> bool {
        self.remakes
    }

    /// Waits until the back buffer is no longer on screen.
    pub fn wait_safe(&mut self) {
        if self.old_shown {
            self.gfx.wait_tof();
            self.old_shown = false;
        }
    }

    /// Shows the back buffer, with our newest copper list, and moves on to the other. The blits
    /// finish first. The buffer arrives with the next field, or with this one if the copper has not
    /// read the pointers yet, and has the right rows in both fields even if a round skips one: each
    /// list has its own.
    pub fn swap(&mut self) {
        if let Some(queue) = self.queue.as_mut() {
            queue.wait();
        }
        let Some(sprites) = &self.sprites else {
            return;
        };
        let list = sprites.list(sprites.current) as u32;
        // Without places, before [`Display::show`], the screen is not shown: the buffer is switched
        // to the other one all the same.
        self.old_shown = self.point(self.back, list).unwrap_or(false);
        self.shown_list = list;
        self.back ^= 1;
    }

    /// If the system has remade its lists, or rewritten their values, puts the buffer back on
    /// screen and the jump to our list.
    fn keep(&mut self) {
        let front = 1 - self.back;
        if !self.holds(front, self.shown_list) {
            let _ = self.point(front, self.shown_list);
        }
    }

    /// Where the instructions of the screen's ViewPort start in the system's copper lists, of the
    /// long field and of the short one: `CopLStart` and `CopSStart` of its `DspIns`. The View's
    /// lists (`LOFCprList`) are not filled by the AROS ROM; these are, as with the Kickstart. Only
    /// with the screen in front: before that the system has not written them.
    pub fn system_lists(&self) -> [*mut u16; 2] {
        if !self.shown {
            return [core::ptr::null_mut(); 2];
        }
        // SAFETY: the screen is open and in front; its DspIns belongs to the system, and is only read.
        unsafe {
            let instructions =
                peek32(self.screen, offsets::SCREEN_VIEW_PORT + offsets::VIEW_PORT_DSP_INS) as Ptr;
            if instructions.is_null() {
                return [core::ptr::null_mut(); 2];
            }
            // The copper lists sit on words.
            [offsets::COP_LIST_L_START, offsets::COP_LIST_S_START]
                .map(|at| peek32(instructions, at) as *mut u16)
        }
    }

    /// Looks for the places in the system lists, which show one buffer or the other.
    fn find_hooks(&mut self) -> bool {
        let Some(sprites) = &self.sprites else {
            return false;
        };
        let lists = [sprites.list(0) as u32, sprites.list(1) as u32];
        for (slot, start) in self.system_lists().into_iter().enumerate() {
            self.system[slot] = None;
            if start.is_null() {
                return false;
            }
            let words = list_words(start);
            self.system[slot] = self
                .planes
                .iter()
                .find_map(|planes| Hooks::find(words, planes, &lists, SYSTEM_REACH))
                .map(|hooks| SystemList { start, hooks });
        }
        self.system.iter().all(Option::is_some)
    }

    /// True if the system lists are still those of the places, with the same registers.
    fn placed(&self) -> bool {
        self.system.iter().zip(self.system_lists()).all(|(system, start)| {
            system.is_some_and(|system| {
                system.start == start
                    && system
                        .hooks
                        .registers()
                        .iter()
                        .all(|&(at, register)| system.read(at) & 0x1FE == register)
            })
        })
    }

    /// True if the system lists are those of the places, and show buffer `buffer` and jump to
    /// `list`.
    fn holds(&self, buffer: usize, list: u32) -> bool {
        self.placed()
            && self.system.iter().flatten().all(|system| {
                system
                    .hooks
                    .writes(&self.planes[buffer], list)
                    .iter()
                    .all(|&(at, value)| system.read(at) == value)
            })
    }

    /// Writes into the system lists the pointers of buffer `buffer` and the jump to `list`, outside
    /// the rows in which the copper reads them. True if the copper had already read them in this
    /// field: then the previous buffer stays on screen until the next one; nothing if the system
    /// lists no longer have the places.
    fn point(&mut self, buffer: usize, list: u32) -> Option<bool> {
        if !self.placed() && !self.find_hooks() {
            return None;
        }
        let (top, bottom) = self.system.iter().flatten().fold((u32::MAX, 0), |(top, bottom), system| {
            (top.min(u32::from(system.hooks.lines.0)), bottom.max(u32::from(system.hooks.lines.1)))
        });
        // One row before and two after, for the MOVEs the copper executes late.
        let window = top.saturating_sub(1)..bottom + 3;
        exec::forbid();
        let mut beam = Self::beam();
        while window.contains(&beam) {
            beam = Self::beam();
        }
        for system in self.system.iter().flatten() {
            for (at, value) in system.hooks.writes(&self.planes[buffer], list) {
                // SAFETY: the places found in the system list, still there.
                unsafe { system.start.add(at).write_volatile(value) };
            }
        }
        exec::permit();
        Some(beam >= window.start)
    }

    /// The next raw keyboard code, with the release bit; nothing if there are none. First those
    /// the game's interrupt read while it had the machine ([`crate::bare`]), then, with the system,
    /// Intuition's. The repeats of a key held down are left out: the keys count as held from the
    /// press to the release, and on the bare machine there are none.
    pub fn next_key(&mut self) -> Option<u16> {
        let code = crate::bare::next_key()
            .or_else(|| if crate::bare::active() { None } else { self.intuition_key() })?;
        self.held.key(code);
        Some(code)
    }

    /// True if no key is held down, as far as the game has seen.
    #[must_use]
    pub const fn no_key_held(&self) -> bool {
        self.held.none()
    }

    /// The next `RAWKEY` code of the window, without the repeats.
    fn intuition_key(&self) -> Option<u16> {
        // SAFETY: the window is open.
        let port = unsafe { peek32(self.window, offsets::WINDOW_USER_PORT) as Ptr };
        loop {
            // SAFETY: the window's IDCMP port.
            let message = unsafe { exec::get_msg(port) };
            if message.is_null() {
                return None;
            }
            // SAFETY: an IntuiMessage just received: it is read and replied to.
            let (class, code, qualifier) = unsafe {
                (
                    peek32(message, offsets::MESSAGE_CLASS),
                    peek16(message, offsets::MESSAGE_CODE),
                    peek16(message, offsets::MESSAGE_QUALIFIER),
                )
            };
            // SAFETY: the message is no longer used.
            unsafe { exec::reply_msg(message) };
            if class == intuition::IDCMP_RAWKEY && qualifier & intuition::IEQUALIFIER_REPEAT == 0 {
                return Some(code);
            }
        }
    }
}

impl Drop for Display {
    #[optimize(size)]
    fn drop(&mut self) {
        // No more living colours in our lists, before they are freed.
        crate::living::detach();
        // The queued blits finish before everything else.
        self.queue = None;
        // Before freeing the buffers, the screen goes back to the first, the system's one, and the
        // copper no longer reads the second from the next field.
        if self.back == 0 && self.point(0, self.shown_list).is_some() {
            self.gfx.wait_tof();
            self.gfx.wait_tof();
        }
        self.gfx.wait_blit();
        // SAFETY: each resource is freed only once, if it was taken, in reverse order.
        unsafe {
            for buffer in self.buffers {
                if !buffer.is_null() {
                    self.intuition.free_screen_buffer(self.screen, buffer);
                }
            }
            if !self.window.is_null() {
                match self.pointer {
                    Pointer::Wide { .. } => {
                        self.intuition.set_window_pointer(self.window, &[intuition::WA_POINTER, 0, 0]);
                    }
                    Pointer::Narrow(_) => self.intuition.clear_pointer(self.window),
                    Pointer::None => {}
                }
                // The replies to the remaining messages.
                while self.next_key().is_some() {}
                self.intuition.close_window(self.window);
            }
            match self.pointer {
                Pointer::Wide { object, bit_map } => {
                    self.intuition.dispose_object(object);
                    self.gfx.free_bit_map(bit_map);
                }
                Pointer::Narrow(data) => exec::free_mem(data, POINTER_BYTES),
                Pointer::None => {}
            }
            if !self.screen.is_null() {
                // Closing the screen the system frees the UCopList too.
                self.intuition.close_screen(self.screen);
            }
        }
        if let Some(sprites) = &mut self.sprites {
            // The copper lists of the other screens point the channels again from the next frame:
            // then the Chip RAM of the chains can be freed.
            self.gfx.wait_tof();
            self.gfx.wait_tof();
            sprites.release(self.gfx);
        }
    }
}

impl SystemList {
    /// Word `at` of the list.
    fn read(&self, at: usize) -> u16 {
        // SAFETY: the system list, with the places found there: `at` is before the end.
        unsafe { self.start.add(at).read_volatile() }
    }
}

impl Sprites {
    /// Chain `target` of channel `index`, in Chip RAM.
    fn chain(&self, index: usize, target: Target) -> Ptr {
        sprites_chain(self.memory, index, target)
    }

    /// Our copper list `index`, in Chip RAM, after the chains.
    fn list(&self, index: usize) -> Ptr {
        self.memory.wrapping_add(EMPTY_AT + EMPTY_WORDS * 2 + index * LIST_WORDS * 2)
    }

    /// The words of the jumps of list `list`: the returns, then the two areas.
    fn jump_words(&self, list: usize) -> *mut u16 {
        #[allow(clippy::cast_ptr_alignment, reason = "AllocMem aligns to 8 bytes")]
        self.jumps.memory.wrapping_add(list * JUMP_LIST_WORDS * 2).cast::<u16>()
    }

    /// Writes the returns of the entries of both lists, to the instruction after their jump, and
    /// makes all the entries jump there: the program without changes.
    fn install_jumps(&mut self, program: &mut Program) {
        let top = self.origin.v;
        #[allow(clippy::cast_possible_truncation, reason = "the high half of the address")]
        let page = (self.jumps.memory as u32 >> 16) as u16;
        for list in 0..2 {
            let words = self.jump_words(list);
            let mut lows = [0; copper::ENTRIES];
            for (entry, low) in lows.iter_mut().enumerate() {
                let back = program.resume(top, entry);
                let address = self.list(list) as u32 + 2 * u32::try_from(back).unwrap_or(0);
                let at = words.wrapping_add(entry * RETURN_WORDS);
                // SAFETY: the returns are at the start of the list's jumps; the copper does not read
                // them yet.
                unsafe { write_return(at, address) };
                #[allow(clippy::cast_possible_truncation, reason = "the low half of the address")]
                {
                    *low = at as u32 as u16;
                }
            }
            program.set_jumps(list, page, lows);
            self.jumps.area[list] = 0;
        }
    }

    /// Writes `program` into list `index`.
    fn write_list(&mut self, index: usize, program: &Program) {
        self.shapes[index] = program.shape();
        #[allow(clippy::cast_ptr_alignment, reason = "AllocMem aligns to 8 bytes")]
        let target = self.list(index).cast::<u16>();
        copper::raw(program, self.origin.v, index, |at, word| {
            // SAFETY: our list, LIST_WORDS words long.
            unsafe { target.add(at).write_volatile(word) };
        });
    }

    /// Gives back the channels taken and the Chip RAM.
    fn release(&mut self, gfx: Graphics) {
        for (taken, number) in self.taken.iter_mut().zip(NUMBERS) {
            if core::mem::take(taken) {
                gfx.free_sprite(number);
            }
        }
        if !self.memory.is_null() {
            // SAFETY: allocated by `take_sprites` with this size; the DMA no longer reads it.
            unsafe { exec::free_mem(self.memory, SPRITES_BYTES) };
            self.memory = core::ptr::null_mut();
        }
        if !self.jumps.memory.is_null() {
            // SAFETY: allocated by `take_sprites` with this size; the copper no longer reads it.
            unsafe { exec::free_mem(self.jumps.memory, JUMPS_BYTES) };
            self.jumps.memory = core::ptr::null_mut();
        }
    }
}

/// The return of a block at `at`, six words: jumps to address `address` of the list.
///
/// # Safety
///
/// `at` is inside the Chip RAM of the jumps, with six free words.
unsafe fn write_return(at: *mut u16, address: u32) {
    #[allow(clippy::cast_possible_truncation, reason = "the two halves of the address")]
    let words = [
        copper::registers::COP2LCH,
        (address >> 16) as u16,
        copper::registers::COP2LCL,
        address as u16,
        copper::registers::COPJMP2,
        0,
    ];
    for (offset, word) in words.into_iter().enumerate() {
        // SAFETY: from the caller.
        unsafe { at.add(offset).write_volatile(word) };
    }
}

/// `bytes` bytes of Chip RAM that fit in one 64 KB page, or nothing: it tries again a few times,
/// and the blocks that cross from one page to another are freed at the end.
fn alloc_in_page(bytes: u32) -> Ptr {
    let mut rejected: [Ptr; 4] = [core::ptr::null_mut(); 4];
    let mut found = core::ptr::null_mut();
    for slot in &mut rejected {
        let memory = exec::alloc_mem(bytes, exec::MEMF_CHIP | exec::MEMF_CLEAR);
        if memory.is_null() {
            break;
        }
        let start = memory as u32;
        if start >> 16 == (start + bytes - 1) >> 16 {
            found = memory;
            break;
        }
        *slot = memory;
    }
    for memory in rejected.into_iter().filter(|memory| !memory.is_null()) {
        // SAFETY: just allocated above with this size, nobody uses it.
        unsafe { exec::free_mem(memory, bytes) };
    }
    found
}

/// The words of a system copper list, up to and including the end.
fn list_words<'a>(start: *mut u16) -> &'a [u16] {
    let words = start;
    let mut count = 0;
    while count < SYSTEM_MAX_INSTRUCTIONS {
        // SAFETY: a system copper list, which ends with $FFFF $FFFE.
        let (first, second) = unsafe { (words.add(2 * count).read(), words.add(2 * count + 1).read()) };
        count += 1;
        if first == 0xFFFF && second == 0xFFFE {
            break;
        }
    }
    // SAFETY: the words read above; the system does not free them while the screen is open.
    unsafe { core::slice::from_raw_parts(words, 2 * count) }
}

/// The AGA chipset turned on, and the PAL hires interlaced mode that reaches 6 bitplanes. With the
/// AROS ROM started without a system disk the chipset stays in ECS mode: `SetChipRev` is the public
/// function that C:SetPatch calls at startup.
fn aga(gfx: Graphics) -> bool {
    // SAFETY: GfxBase is open.
    let enabled = || unsafe { peek8(gfx.0, offsets::GFX_CHIP_REV_BITS) } & graphics::AA_ALICE != 0;
    if !enabled() {
        gfx.set_chip_rev(graphics::CHIP_REV_BEST);
    }
    if !enabled() {
        return false;
    }
    let handle = gfx.find_display_info(MODE);
    if handle.is_null() {
        return false;
    }
    // DimensionInfo: after the 16-byte header, MaxDepth.
    let mut dimensions = [0_u32; 32];
    let buffer = dimensions.as_mut_ptr().cast::<u8>();
    // SAFETY: the buffer is 128 bytes, more than a DimensionInfo.
    let written = unsafe { gfx.get_dimensions(handle, buffer, 128, MODE) };
    // SAFETY: MaxDepth is in the bytes written.
    written > 18 && u32::from(unsafe { peek16(buffer, 16) }) >= DEPTH
}

/// Copies chain `chain` to `words`, two words per write: half the Chip RAM accesses, which on the
/// stock A1200 the CPU shares with the screen DMA.
///
/// # Safety
///
/// `words` is a variant of ours in Chip RAM, CHAIN_WORDS words long, aligned to 4 bytes.
unsafe fn copy_chain(words: *mut u16, chain: &Chain<CHAIN_WORDS>) {
    let source = chain.words();
    let pairs = source.as_chunks::<2>().0;
    #[allow(clippy::cast_ptr_alignment, reason = "the variants start on 8 bytes")]
    let longs = words.cast::<u32>();
    for (at, &[high, low]) in pairs.iter().enumerate() {
        // SAFETY: the caller guarantees the variant.
        unsafe { longs.add(at).write_volatile(u32::from(high) << 16 | u32::from(low)) };
    }
    if let Some(&last) = source.get(2 * pairs.len()) {
        // SAFETY: as above, the last word of an odd chain.
        unsafe { words.add(2 * pairs.len()).write_volatile(last) };
    }
}
