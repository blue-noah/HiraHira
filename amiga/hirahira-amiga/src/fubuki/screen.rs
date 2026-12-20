//! The loader on its own screen, with the system running: opened, moved on field by field, faded
//! to the washi and closed.
//!
//! The screen is an Intuition screen of seven planes on our own BitMap: the front planes 0, 2, 4
//! and 6 in one block, the back ones 1, 3 and 5 interleaved in the first of two buffers. The system
//! makes its copper list for a screen of 128 colours; in it the loader turns on the dual playfield
//! (`BPLCON0`), interleaves the back planes (`BPL2MOD`) and swaps their buffer ([`Hooks`]); its own
//! list, reached through a `UCopList` at the first line, writes the sprites and the colours.
//!
//! The blitter is taken with `OwnBlitter` for each batch of blits: on Kickstart 3.1
//! `trackdisk.device` decodes the tracks with it, and takes it the same way, so the floppy waits
//! at most for one batch.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_ptr_alignment,
    reason = "a 32-bit machine: the screen's sizes and offsets and the addresses fit in 32 bits; AllocMem aligns to 8 bytes"
)]

use super::{
    BACK, BACK_BYTES, BOB_CLASSES, BOB_FRAMES, CHANNELS, COMMON, Common, ENSO, Estimate, FLIGHTS,
    FOG_OF_CLASS, FRONT, FRONTS, Flight, HEAD, HEIGHT, Hooks, LIST_WORDS, Layout, Light, Mark, PER_CHANNEL,
    PLANE, RIM, ROW, SEASONS, Season, Shape, Storm, TOP, WASHI, WIDTH, assign, build, control, entry,
    stamp_row, status, status_lefts, status_width,
};
use crate::assets::LOADER_OFFSET;
use crate::loader::Loader;
use crate::paula;
use crate::sys::graphics::Graphics;
use crate::sys::intuition::{self, Intuition};
use crate::sys::timer::Timer;
use crate::sys::{Ptr, exec, offsets, peek32, poke32};
use crate::unpack::unpack;

/// The chipset's registers.
const CUSTOM: usize = 0x00DF_F000;
const DMACONR: usize = 0x002;
const BLTCON0: usize = 0x040;
const BLTCON1: usize = 0x042;
const BLTAFWM: usize = 0x044;
const BLTALWM: usize = 0x046;
const BLTCPT: usize = 0x048;
const BLTBPT: usize = 0x04C;
const BLTAPT: usize = 0x050;
const BLTDPT: usize = 0x054;
const BLTSIZE: usize = 0x058;
const BLTCMOD: usize = 0x060;
const BLTBMOD: usize = 0x062;
const BLTAMOD: usize = 0x064;
const BLTDMOD: usize = 0x066;
const COP2LCH: u32 = 0x084;
const COP2LCL: u32 = 0x086;
const COPJMP2: u32 = 0x08A;

/// The bytes of a sprite channel's chain, in each buffer.
const CHAIN_BYTES: usize = 8 + PER_CHANNEL * (8 + 8 * 32) + 8;
/// The bobs drawn in a field, at most.
const BOBS: usize = super::PETALS + FLIGHTS + 32;
/// The blits of a batch, between which the blitter goes back to the system.
const BATCH: usize = 24;
/// The pointer's data: one empty line, 16 wide, in Chip RAM.
const POINTER_BYTES: u32 = 12;
/// `struct BitMap`: bytes per row, rows, flags, depth, then the planes.
const BIT_MAP_BYTES: u32 = 40;
/// The top of the line of the time left, its rows and its margins.
const STATUS_TOP: usize = 222;
const STATUS_ROWS: usize = 18;
/// The fields of the fades.
const FADE_IN: u32 = 8;
const STORM_FADE: u32 = 16;
const WASHI_FADE: u32 = 8;
const CHANGE_FADE: u32 = 6;

/// A bob in Chip RAM: its image and mask, two words a plane row, and its height and width.
#[derive(Clone, Copy, Debug, Default)]
struct Bob {
    image: u32,
    mask: u32,
    height: u16,
    width: u16,
}

/// A rectangle drawn into a back buffer: its first word and its blit size.
#[derive(Clone, Copy, Debug, Default)]
struct Drawn {
    at: u32,
    size: u16,
}

/// The loader, open: its state in memory of its own, as it is too big for the game's stack.
#[derive(Debug)]
pub struct Fubuki {
    state: *mut State,
}

impl core::ops::Deref for Fubuki {
    type Target = State;
    fn deref(&self) -> &State {
        // SAFETY: allocated and set up in `open`, freed only in `drop`.
        unsafe { &*self.state }
    }
}

impl core::ops::DerefMut for Fubuki {
    fn deref_mut(&mut self) -> &mut State {
        // SAFETY: as above.
        unsafe { &mut *self.state }
    }
}

/// The state of the loader.
#[derive(Debug)]
pub struct State {
    gfx: Graphics,
    intuition: Intuition,
    screen: Ptr,
    window: Ptr,
    pointer: Ptr,
    bit_map: Ptr,
    /// Chip RAM: the front planes, the back buffers, the copper list, the chains, the bobs.
    front: Ptr,
    back: [Ptr; 2],
    list: Ptr,
    chains: Ptr,
    bobs_memory: Ptr,
    bobs_bytes: u32,
    /// The unpacked sections, in Fast RAM if there is some, and the front section still packed,
    /// to put the front planes back ([`State::refill`]).
    common_memory: Ptr,
    common_size: u32,
    season_memory: Ptr,
    season_size: u32,
    front_packed: Ptr,
    front_packed_size: u32,
    common: Common<'static>,
    season: Season<'static>,
    bobs: [[Bob; BOB_FRAMES]; BOB_CLASSES],
    layout: Layout,
    /// The system list and its places, once found.
    system: *mut u16,
    hooks: Option<Hooks>,
    /// The back buffer and the chains shown.
    shown: usize,
    drawn: [[Drawn; BOBS]; 2],
    drawn_count: [usize; 2],
    storm: Storm,
    /// The work to do, and how far it is shown.
    pub estimate: Estimate,
    progress: u32,
    bells: u32,
    seconds: Option<u32>,
    said_at: Option<u32>,
    blanks: u32,
    light: Light,
    /// The start (0) or a season change.
    variant: usize,
    /// Steps taken, for the measures.
    pub steps: u32,
    /// The sprites' buffer shown: they change every field, the bobs every other (ADR 0036).
    sprites_shown: usize,
    /// The clock for the measures, if the game has one, and the EClock ticks of the steps, of the
    /// longest, and of the blits.
    timer: Option<Timer>,
    cost: (u32, u32, u32),
    /// The storm has settled into the paper while the game paints: only the ensō goes on.
    settled: bool,
    /// The season's colours, packed.
    palette: super::Palette,
    /// The CIA field count at the end of the last step taken while the game works.
    rested: u32,
    /// The marks of a field: the bobs, the sprites and their channels.
    marks: [Mark; BOBS],
    sprites: [Mark; SPRITES],
    tops: [(i32, i32, u8); SPRITES],
    channels: [Option<usize>; SPRITES],
}

/// The sprites of a field, at most.
const SPRITES: usize = 32;

impl Fubuki {
    /// Opens the loader of season `season` in front: at the start (`variant` 0) with "HiraHira",
    /// at a season change (1 to 4) with the season's name. None if there is no memory or the
    /// screen does not open as it should: then the game works without it.
    #[must_use]
    #[optimize(size)]
    pub fn open(
        gfx: Graphics,
        intuition: Intuition,
        timer: Option<Timer>,
        season: usize,
        variant: usize,
        loader: &Loader,
    ) -> Option<Self> {
        if !room() {
            crate::sys::debug::print(
                b"fubuki: not enough memory, %ld bytes of Chip RAM and %ld in all needed\n\0",
                &[CHIP_BYTES + RESERVE, CHIP_BYTES + OTHER_BYTES + RESERVE],
            );
            return None;
        }
        let state =
            alloc(core::mem::size_of::<State>(), exec::MEMF_PUBLIC | exec::MEMF_CLEAR).cast::<State>();
        if state.is_null() {
            return None;
        }
        // SAFETY: just allocated, as big as a State and cleared; every field is written before the
        // State is used, the arrays of numbers are valid cleared.
        unsafe { State::init(state, gfx, intuition, timer, season, variant) };
        let mut fubuki = Self { state };
        let open = fubuki.start(season, variant, loader);
        crate::sys::debug::print(
            b"fubuki: open %ld, chip free %ld, largest %ld\n\0",
            &[
                u32::from(open),
                exec::avail_mem(exec::MEMF_CHIP),
                exec::avail_mem(exec::MEMF_CHIP | exec::MEMF_LARGEST),
            ],
        );
        open.then_some(fubuki)
    }
}

impl State {
    /// Writes the fields of the state at `state`, with nothing allocated yet.
    ///
    /// # Safety
    ///
    /// `state` is cleared memory as big as a State.
    unsafe fn init(
        state: *mut Self,
        gfx: Graphics,
        intuition: Intuition,
        timer: Option<Timer>,
        season: usize,
        variant: usize,
    ) {
        use core::ptr::addr_of_mut;
        // SAFETY: as the caller guarantees; the fields not written are numbers, pointers and
        // arrays of them, valid at zero.
        unsafe {
            addr_of_mut!((*state).gfx).write(gfx);
            addr_of_mut!((*state).intuition).write(intuition);
            // The rest of the section is numbers, valid cleared; it is read in place in `start`.
            addr_of_mut!((*state).common.bytes).write(&[]);
            addr_of_mut!((*state).season).write(Season {
                bytes: &[],
                bobs: [[Shape::default(); BOB_FRAMES]; BOB_CLASSES],
                sprites: [[Shape::default(); super::SPRITE_FRAMES]; super::SPRITE_CLASSES],
                stamps: [[Shape::default(); super::STAMP_TURNS]; super::STAMP_SIZES],
            });
            addr_of_mut!((*state).layout).write(Layout {
                sprites: 0,
                constants: (0, 0),
                lines: [0; HEIGHT],
                words: 0,
            });
            addr_of_mut!((*state).hooks).write(None);
            addr_of_mut!((*state).storm.flights).write([None; FLIGHTS]);
            addr_of_mut!((*state).estimate).write(Estimate::default());
            addr_of_mut!((*state).seconds).write(None);
            addr_of_mut!((*state).said_at).write(None);
            addr_of_mut!((*state).blanks).write(blanks());
            addr_of_mut!((*state).rested).write(blanks());
            addr_of_mut!((*state).light).write(Light { storm: 16, all: 0, washi: WASHI[season % 4] });
            addr_of_mut!((*state).variant).write(variant);
            addr_of_mut!((*state).channels).write([None; SPRITES]);
            addr_of_mut!((*state).timer).write(timer);
        }
    }

    /// Allocates and fills the memory of the loader and opens its screen: false if something
    /// fails, and then the drop gives back what was taken.
    #[optimize(size)]
    fn start(&mut self, season: usize, variant: usize, loader: &Loader) -> bool {
        // The head of `loader.hhl` in `HiraHira.dat`, then the three sections it shows (ADR 0036):
        // only those, and only while it is open.
        let mut head = [0_u8; HEAD];
        if !loader.read_at(LOADER_OFFSET, &mut head) {
            return false;
        }
        let (
            Some((common_at, common_packed, common_size)),
            Some((season_at, season_packed, season_size)),
            Some((front_at, front_packed, front_size)),
        ) = (entry(&head, COMMON), entry(&head, SEASONS + season % 4), entry(&head, FRONTS + variant.min(4)))
        else {
            return false;
        };
        if front_size != PLANE * FRONT || common_packed + season_packed > front_size {
            return false;
        }
        self.common_memory = alloc(common_size, exec::MEMF_PUBLIC);
        self.common_size = u32::try_from(common_size).unwrap_or(0);
        self.season_memory = alloc(season_size, exec::MEMF_PUBLIC);
        self.season_size = u32::try_from(season_size).unwrap_or(0);
        self.front_packed = alloc(front_packed, exec::MEMF_PUBLIC);
        self.front_packed_size = u32::try_from(front_packed).unwrap_or(0);
        self.bit_map = alloc(BIT_MAP_BYTES as usize, exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
        self.front = alloc(PLANE * FRONT, exec::MEMF_CHIP);
        self.back = [
            alloc(BACK_BYTES, exec::MEMF_CHIP | exec::MEMF_CLEAR),
            alloc(BACK_BYTES, exec::MEMF_CHIP | exec::MEMF_CLEAR),
        ];
        self.list = alloc(2 * LIST_WORDS, exec::MEMF_CHIP);
        self.chains = alloc(2 * CHANNELS * CHAIN_BYTES, exec::MEMF_CHIP | exec::MEMF_CLEAR);
        if [
            self.bit_map,
            self.front,
            self.back[0],
            self.back[1],
            self.list,
            self.chains,
            self.common_memory,
            self.season_memory,
            self.front_packed,
        ]
        .iter()
        .any(|memory| memory.is_null())
        {
            return false;
        }
        // SAFETY: each block was just allocated with its size; they live as long as the loader.
        // The common and season sections, packed, are read into the front planes and unpacked from
        // there before the front section is unpacked over them.
        unsafe {
            let common = core::slice::from_raw_parts_mut(self.common_memory, common_size);
            let season = core::slice::from_raw_parts_mut(self.season_memory, season_size);
            let front = core::slice::from_raw_parts_mut(self.front, PLANE * FRONT);
            let packed = core::slice::from_raw_parts_mut(self.front_packed, front_packed);
            let (common_bytes, rest) = front.split_at_mut(common_packed);
            let season_bytes = &mut rest[..season_packed];
            #[allow(clippy::cast_possible_truncation, reason = "offsets in a file of 25 KB")]
            let read = loader.read_pieces(&mut [
                (LOADER_OFFSET + common_at as u32, common_bytes),
                (LOADER_OFFSET + front_at as u32, &mut *packed),
                (LOADER_OFFSET + season_at as u32, season_bytes),
            ]);
            if !read
                || unpack(&front[..common_packed], common) != Some(common_size)
                || unpack(&front[common_packed..common_packed + season_packed], season) != Some(season_size)
                || unpack(packed, front) != Some(front_size)
            {
                return false;
            }
            if !self.common.read(core::slice::from_raw_parts(self.common_memory, common_size)) {
                return false;
            }
            let Some(season) = Season::parse(core::slice::from_raw_parts(self.season_memory, season_size))
            else {
                return false;
            };
            self.season = season;
            self.palette.fill(&self.season);
        }
        self.storm = Storm::new(&self.common, 0x5EED_0000 ^ self.blanks);
        if !self.make_bobs() {
            return false;
        }
        self.make_list();
        self.open_screen()
    }

    /// The bobs of the season in Chip RAM: for each class and frame the image in its fog's colour
    /// and the mask, both for the three planes, two words a row.
    #[optimize(size)]
    fn make_bobs(&mut self) -> bool {
        let rows: usize = self.season.bobs.iter().flatten().map(|shape| shape.height).sum();
        let bytes = 2 * rows * BACK * 4;
        self.bobs_memory = alloc(bytes, exec::MEMF_CHIP | exec::MEMF_CLEAR);
        if self.bobs_memory.is_null() {
            return false;
        }
        self.bobs_bytes = u32::try_from(bytes).unwrap_or(0);
        let mut at = self.bobs_memory;
        for (class, shapes) in self.season.bobs.iter().enumerate() {
            let fog = FOG_OF_CLASS[class];
            for (frame, shape) in shapes.iter().enumerate() {
                let length = shape.height * BACK * 4;
                let (image, mask) = (at, at.wrapping_add(length));
                for row in 0..shape.height {
                    let bits = self.season.row(shape, row);
                    for plane in 0..BACK {
                        let offset = (row * BACK + plane) * 4;
                        // SAFETY: inside the block, which is as big as all the bobs.
                        unsafe {
                            image.add(offset).cast::<u16>().write_unaligned(if fog >> plane & 1 == 1 {
                                bits
                            } else {
                                0
                            });
                            mask.add(offset).cast::<u16>().write_unaligned(bits);
                        }
                    }
                }
                self.bobs[class][frame] = Bob {
                    image: image as u32,
                    mask: mask as u32,
                    height: u16::try_from(shape.height).unwrap_or(0),
                    width: u16::try_from(shape.width).unwrap_or(0),
                };
                at = at.wrapping_add(2 * length);
            }
        }
        true
    }

    /// The copper list, with the chains empty and the colours at the washi; the chains of both
    /// buffers start with the dummy row and end.
    #[optimize(size)]
    fn make_list(&mut self) {
        let chains: [u32; CHANNELS] = core::array::from_fn(|channel| self.chain(channel, 0) as u32);
        let list = self.list.cast::<u16>();
        self.layout = build(0, &chains, |at, word| {
            // SAFETY: our list, LIST_WORDS words long.
            unsafe { list.add(at).write_volatile(word) };
        });
        self.recolour();
    }

    /// Where the chain of channel `channel` of buffer `buffer` is.
    fn chain(&self, channel: usize, buffer: usize) -> Ptr {
        self.chains.wrapping_add((channel * 2 + buffer) * CHAIN_BYTES)
    }

    /// The colours of the list at the light of now.
    fn recolour(&self) {
        self.recolour_part(false);
    }

    /// The colours, all of them or only those of the storm ([`colour`]).
    fn recolour_part(&self, storm: bool) {
        let list = self.list.cast::<u16>();
        self.palette.colour(&self.layout, self.light, storm, |at, word| {
            // SAFETY: our list, LIST_WORDS words long.
            unsafe { list.add(at).write_volatile(word) };
        });
    }

    /// Opens the screen behind, all washi, with its window and the blank pointer; puts the
    /// `UCopList` in it, brings it to the front and finds the places in the system's list.
    #[optimize(size)]
    fn open_screen(&mut self) -> bool {
        use intuition::{
            CUSTOM_SCREEN, SA_BEHIND, SA_BIT_MAP, SA_COLORS32, SA_DEPTH, SA_DISPLAY_ID, SA_DRAGGABLE,
            SA_EXCLUSIVE, SA_HEIGHT, SA_QUIET, SA_SHOW_TITLE, SA_TITLE, SA_TYPE, SA_WIDTH, TAG_DONE,
        };
        // The BitMap: 40 bytes a row, 256 rows, 7 planes.
        // SAFETY: our block of BIT_MAP_BYTES.
        unsafe {
            poke32(self.bit_map, 0, (ROW as u32) << 16 | HEIGHT as u32);
            poke32(self.bit_map, 4, 7 << 16);
            for plane in 0..7 {
                let address = if plane % 2 == 0 {
                    self.front as u32 + u32::try_from(PLANE * (plane / 2)).unwrap_or(0)
                } else {
                    self.back[0] as u32 + u32::try_from(ROW * (plane / 2)).unwrap_or(0)
                };
                poke32(self.bit_map, offsets::BIT_MAP_PLANES + 4 * plane, address);
            }
        }
        // All 128 colours at the washi, until the dual playfield is on.
        let mut table = [0_u32; 1 + 128 * 3 + 1];
        table[0] = 128 << 16;
        for (slot, &byte) in table[1..=128 * 3].iter_mut().zip(self.light.washi.iter().cycle()) {
            *slot = u32::from(byte) * 0x0101_0101;
        }
        let title = b"HiraHira\0";
        let screen_tags = [
            SA_DISPLAY_ID,
            crate::sys::graphics::PAL_LORES,
            SA_WIDTH,
            WIDTH as u32,
            SA_HEIGHT,
            HEIGHT as u32,
            SA_DEPTH,
            7,
            SA_BIT_MAP,
            self.bit_map as u32,
            SA_COLORS32,
            table.as_ptr() as u32,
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
        // SAFETY: the tags end with TAG_DONE; the BitMap, the table and the title outlive the call.
        self.screen = unsafe { self.intuition.open_screen(&screen_tags) };
        if self.screen.is_null() {
            return false;
        }
        if !self.open_window() {
            return false;
        }
        self.pointer = alloc(POINTER_BYTES as usize, exec::MEMF_CHIP | exec::MEMF_CLEAR);
        if !self.pointer.is_null() {
            // SAFETY: the window is open; the data stays in Chip RAM while the window lives.
            unsafe { self.intuition.set_pointer(self.window, self.pointer, 1, 16) };
        }
        // The window may have cleared the planes with its own idea of their rows: the front again,
        // the back empty.
        self.refill();
        if !self.install() {
            return false;
        }
        // SAFETY: the screen is open.
        unsafe { self.intuition.screen_to_front(self.screen) };
        // With AROS Intuition brings it in front later, from its input handler: only then does the
        // system write the planes into its list. A second at most.
        for _ in 0..50 {
            self.gfx.wait_tof();
            if self.find_hooks() {
                self.point(0, 0);
                return true;
            }
        }
        false
    }

    /// The window over the whole screen: borderless, behind everything, with no messages.
    #[optimize(size)]
    fn open_window(&mut self) -> bool {
        use intuition::{
            TAG_DONE, WA_ACTIVATE, WA_BACKDROP, WA_BORDERLESS, WA_CUSTOM_SCREEN, WA_HEIGHT, WA_LEFT,
            WA_NO_CARE_REFRESH, WA_RMB_TRAP, WA_SIMPLE_REFRESH, WA_TOP, WA_WIDTH,
        };
        let window_tags = [
            WA_CUSTOM_SCREEN,
            self.screen as u32,
            WA_LEFT,
            0,
            WA_TOP,
            0,
            WA_WIDTH,
            WIDTH as u32,
            WA_HEIGHT,
            HEIGHT as u32,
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
            TAG_DONE,
        ];
        // SAFETY: the tags end with TAG_DONE and the screen is open.
        self.window = unsafe { self.intuition.open_window(&window_tags) };
        !self.window.is_null()
    }

    /// The front planes from the file again, and the back buffers empty.
    #[optimize(size)]
    fn refill(&mut self) {
        // SAFETY: the front block, PLANE * FRONT bytes, and the front section packed, both ours.
        unsafe {
            let front = core::slice::from_raw_parts_mut(self.front, PLANE * FRONT);
            let packed = core::slice::from_raw_parts(self.front_packed, self.front_packed_size as usize);
            let _ = unpack(packed, front);
        }
        // SAFETY: the back block, ours.
        unsafe {
            core::ptr::write_bytes(self.back[0], 0, BACK_BYTES);
            core::ptr::write_bytes(self.back[1], 0, BACK_BYTES);
        }
    }

    /// The `UCopList` that jumps to our list at the screen's first line.
    #[optimize(size)]
    fn install(&mut self) -> bool {
        let list = exec::alloc_mem(offsets::U_COP_LIST_SIZE, exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
        if list.is_null() {
            return false;
        }
        let target = self.list as u32;
        let custom = CUSTOM as u32;
        // SAFETY: the screen is open; the UCopList is ours until it is given to the ViewPort, which
        // then frees it with the screen.
        unsafe {
            let view_port = self.screen.add(offsets::SCREEN_VIEW_PORT);
            let _ = self.gfx.u_copper_list_init(list, 8);
            self.gfx.c_wait(list, 0, 0);
            self.gfx.c_move(list, custom + COP2LCH, target >> 16);
            self.gfx.c_move(list, custom + COP2LCL, target & 0xFFFF);
            self.gfx.c_move(list, custom + COPJMP2, 0);
            self.gfx.c_wait(list, 10_000, 255);
            exec::forbid();
            poke32(view_port, offsets::VIEW_PORT_U_COP_INS, list as u32);
            exec::permit();
            self.intuition.make_screen(self.screen);
        }
        self.intuition.rethink_display();
        true
    }

    /// The system's list of the screen: `CopLStart` of its ViewPort's `DspIns`.
    fn system_list(&self) -> *mut u16 {
        // SAFETY: the screen is open; its DspIns belongs to the system, and is only read.
        unsafe {
            let instructions =
                peek32(self.screen, offsets::SCREEN_VIEW_PORT + offsets::VIEW_PORT_DSP_INS) as Ptr;
            if instructions.is_null() {
                return core::ptr::null_mut();
            }
            peek32(instructions, offsets::COP_LIST_L_START) as *mut u16
        }
    }

    /// Looks for the places in the system's list, with the back planes of buffer 0 there, and
    /// writes the system's `FMODE` into ours, with the wide sprites.
    #[optimize(size)]
    fn find_hooks(&mut self) -> bool {
        let start = self.system_list();
        if start.is_null() {
            return false;
        }
        let words = list_words(start);
        let back: [u32; BACK] =
            core::array::from_fn(|plane| self.back[0] as u32 + u32::try_from(ROW * plane).unwrap_or(0));
        let Some(hooks) = Hooks::find(words, &back) else {
            return false;
        };
        self.system = start;
        self.hooks = Some(hooks);
        // SAFETY: the value of our FMODE move, the list's second word.
        unsafe { self.list.cast::<u16>().add(1).write_volatile(super::sprite_fmode(hooks.fmode)) };
        true
    }

    /// True if the system's list still has our places and our values for buffer `buffer`.
    fn holds(&self, buffer: usize) -> bool {
        let Some(hooks) = &self.hooks else {
            return false;
        };
        if self.system_list() != self.system {
            return false;
        }
        let back = self.back[buffer] as u32;
        hooks.writes(back).iter().all(|&(at, value)| {
            // SAFETY: inside the system list, which is still the one searched.
            unsafe { self.system.add(at).read_volatile() == value }
        })
    }

    /// Shows back buffer `buffer` and its chains: the system's list and ours, outside the lines in
    /// which the copper reads them.
    fn point(&mut self, buffer: usize, sprites: usize) {
        if self.system_list() != self.system && !self.find_hooks_again() {
            return;
        }
        let Some(hooks) = self.hooks else {
            return;
        };
        let back = self.back[buffer] as u32;
        let top = u32::from(hooks.lines.0).saturating_sub(1).min(super::ORIGIN_V - 1);
        let bottom = u32::from(hooks.lines.1).max(super::ORIGIN_V + 4) + 2;
        let list = self.list.cast::<u16>();
        exec::forbid();
        while (top..=bottom).contains(&beam()) {}
        for (at, value) in hooks.writes(back) {
            // SAFETY: the places found in the system list, still there.
            unsafe { self.system.add(at).write_volatile(value) };
        }
        for channel in 0..CHANNELS {
            let chain = self.chain(channel, sprites) as u32;
            let at = self.layout.sprites + 8 * channel;
            // SAFETY: our list.
            #[allow(clippy::cast_possible_truncation, reason = "the halves of the address")]
            unsafe {
                list.add(at).write_volatile((chain >> 16) as u16);
                list.add(at + 2).write_volatile(chain as u16);
            }
        }
        exec::permit();
        (self.shown, self.sprites_shown) = (buffer, sprites);
    }

    /// The system's list has been made again: the places again, with the buffer shown.
    fn find_hooks_again(&mut self) -> bool {
        let start = self.system_list();
        if start.is_null() {
            return false;
        }
        let words = list_words(start);
        // The system wrote the BitMap's planes, those of buffer 0, or ours of the buffer shown.
        for buffer in [0, self.shown] {
            let base = self.back[buffer] as u32;
            let back: [u32; BACK] =
                core::array::from_fn(|plane| base + u32::try_from(ROW * plane).unwrap_or(0));
            if let Some(mut hooks) = Hooks::find(words, &back) {
                // The system's own values, without ours.
                hooks.bplcon0.1 &= !super::DOUBLE;
                if let Some(before) = self.hooks
                    && buffer != 0
                {
                    hooks.bpl2mod.1 = before.bpl2mod.1;
                }
                self.system = start;
                self.hooks = Some(hooks);
                return true;
            }
        }
        false
    }

    /// A field of the loader at `target` 1024ths of the work: the storm, the ensō, the time left,
    /// the bells, the buffers swapped.
    pub fn tick(&mut self, target: u32) {
        // The fields that really passed: on the stock A1200 a step with the bobs takes two.
        let now = blanks();
        let passed = (now.wrapping_sub(self.blanks) & 0x00FF_FFFF).max(1);
        self.blanks = now;
        self.advance(passed, target);
    }

    /// A step after `fields` fields.
    fn advance(&mut self, fields: u32, target: u32) {
        self.estimate.fields += fields;
        self.steps += 1;
        if paula::on() {
            paula::advance(paula::behind_now());
        }
        let target = target.min(1024);
        if target > self.progress {
            self.progress += ((target - self.progress) / 6).max(1);
        }
        self.ring(self.progress);
        if self.light.all < 16 {
            self.light.all = (self.light.all + 16 / FADE_IN).min(16);
            self.recolour();
        }
        let begin = self.clock();
        // The bobs every other step while the game waits for the disk, at every step while it
        // paints: then the steps are two fields apart at least.
        let bobs = self.estimate.painting_from.is_some() || self.steps % 2 == 0;
        if self.settled {
            self.settle();
        } else {
            self.draw(true, bobs);
        }
        let spent = self.clock().wrapping_sub(begin);
        self.cost = (self.cost.0.wrapping_add(spent), self.cost.1.max(spent), self.cost.2);
        if self.said_at.is_none_or(|at| self.estimate.fields >= at + 50) {
            self.said_at = Some(self.estimate.fields);
            let seconds = self.estimate.fields_left().map(|fields| fields.div_ceil(50));
            if seconds != self.seconds && seconds.is_some() {
                self.say(seconds.unwrap_or(0));
            }
            self.seconds = seconds;
        }
    }

    /// The bells of the tenths of the work up to `progress`.
    fn ring(&mut self, progress: u32) {
        let tenths = progress.min(1024) * 10 / 1024;
        while self.bells < tenths {
            #[allow(clippy::cast_possible_truncation, reason = "ten bells")]
            paula::cue(self.bells as u8);
            self.bells += 1;
        }
    }

    /// Row `row` of `rows` of the painting is being painted: a step, if its time has come.
    pub fn painted(&mut self, row: u32, rows: u32) {
        if self.estimate.painting_from.is_none() {
            self.estimate.painting_from = Some(self.estimate.fields);
            self.storm.most = super::CALM;
            // On the stock A1200 a step of the storm costs more than a field: there it settles into
            // the paper while the game paints, so that the painting does not wait for it.
            if !exec::has_68030() {
                self.settled = true;
                // The petals on their way to the ensō are there at once.
                for index in 0..FLIGHTS {
                    if let Some(Flight { slot, .. }) = self.storm.flights[index].take() {
                        self.stamp(slot);
                    }
                }
            }
        }
        self.estimate.rows = (row + 1, rows);
        if row + 1 == rows {
            self.estimate.rows_done_at = Some(self.estimate.fields);
        }
        self.pulse();
    }

    /// A step, if two fields have passed since the last one, or one once the storm has settled,
    /// while the game paints: the fields are counted by CIA-A, which the system leaves running at
    /// every vertical blank.
    pub fn pulse(&mut self) {
        // The music keeps its time between the steps.
        if paula::on() && paula::behind_now() > 0 {
            paula::advance(paula::behind_now());
        }
        let now = blanks();
        // Fields for the game after each step, however long the step took.
        if now.wrapping_sub(self.rested) & 0x00FF_FFFF >= if self.settled { 1 } else { 2 } {
            let passed = now.wrapping_sub(self.blanks) & 0x00FF_FFFF;
            self.blanks = now;
            let target = self.estimate.progress();
            self.advance(passed, target);
            self.rested = blanks();
        }
    }

    /// A step of the settled storm: it fades into the paper in [`STORM_FADE`] fields from the
    /// start of the painting, without a blit, and the ensō is stamped as far as the work has gone.
    fn settle(&mut self) {
        let since = self.estimate.fields.saturating_sub(self.estimate.painting_from.unwrap_or(0));
        let storm = 16 - (since * 16 / STORM_FADE).min(16);
        if storm != self.light.storm {
            self.light.storm = storm;
            self.recolour_part(true);
        }
        let want = (self.progress.min(1024) as usize * super::SLOTS).div_ceil(1024);
        while self.storm.next_slot < want {
            self.stamp(self.storm.next_slot);
            self.storm.next_slot += 1;
        }
    }

    /// The storm moved on and drawn into the back buffer not shown, the petals that have landed
    /// stamped, and the buffers swapped. New petals are born only if `spawn`.
    fn draw(&mut self, spawn: bool, bobs: bool) {
        let mut landed = [0; FLIGHTS];
        let count = self.storm.step(&self.common, self.progress, spawn, &mut landed);
        for &slot in &landed[..count] {
            self.stamp(slot);
        }
        let buffer = if bobs { 1 - self.shown } else { self.shown };
        let sprite_buffer = 1 - self.sprites_shown;
        // The marks: bobs and sprites, with the flights; without the bobs only the sprites.
        let mut bob_count = 0;
        let mut sprite_count = 0;
        let view = self.storm.view(&self.common);
        for index in 0..self.storm.count {
            let petal = &self.storm.petals[index];
            if !bobs && self.common.class((petal.z >> super::DEPTH_SHIFT) as usize) < 8 {
                continue;
            }
            let mark = Storm::mark(&self.common, &view, petal);
            if mark.class >= 8 && sprite_count < SPRITES {
                self.sprites[sprite_count] = mark;
                sprite_count += 1;
            } else if bob_count < BOBS {
                self.marks[bob_count] = Mark { class: mark.class.min(7), ..mark };
                bob_count += 1;
            }
        }
        for index in 0..FLIGHTS {
            if let Some(flight) = self.storm.flights[index]
                && bobs
                && bob_count < BOBS
            {
                self.marks[bob_count] = self.storm.flying(&self.common, &flight);
                bob_count += 1;
            }
        }
        // The sprites from the top, each on a channel of its group, or else a bob.
        self.sprites[..sprite_count].sort_unstable_by_key(|mark| mark.y);
        for index in 0..sprite_count {
            let mark = self.sprites[index];
            let shape = self.season.sprites[usize::from(mark.class - 8).min(3)][usize::from(mark.frame) % 8];
            let height = i32::try_from(shape.height).unwrap_or(0);
            self.tops[index] = (mark.y - height / 2, height, mark.group);
        }
        assign(&self.tops[..sprite_count], &mut self.channels[..sprite_count]);
        let mut ends = [8_usize; CHANNELS];
        for channel in 0..CHANNELS {
            // SAFETY: the chain of the buffer not shown: the dummy row, then nothing.
            unsafe { core::ptr::write_bytes(self.chain(channel, sprite_buffer), 0, 16) };
        }
        for index in 0..sprite_count {
            let (mark, channel) = (self.sprites[index], self.channels[index]);
            let written = channel
                .is_some_and(|channel| self.put_sprite(&mark, channel, sprite_buffer, &mut ends[channel]));
            if !written && bobs && bob_count < BOBS {
                self.marks[bob_count] = Mark { class: 7, frame: mark.frame % 4, ..mark };
                bob_count += 1;
            }
        }
        if bobs {
            self.blit(buffer, bob_count);
        }
        self.point(buffer, sprite_buffer);
    }

    /// Sprite `mark` on `channel` of `buffer`, after the `end` bytes already written: false if it
    /// does not fit on the screen.
    fn put_sprite(&self, mark: &Mark, channel: usize, buffer: usize, end: &mut usize) -> bool {
        let shape = self.season.sprites[usize::from(mark.class - 8).min(3)][usize::from(mark.frame) % 8];
        let (width, height) =
            (i32::try_from(shape.width).unwrap_or(0), i32::try_from(shape.height).unwrap_or(0));
        let (left, top) = (mark.x - width / 2, mark.y - height / 2);
        if top < TOP || top + height > HEIGHT as i32 - 1 || left < -31 || left >= WIDTH as i32 {
            return false;
        }
        let bytes = 8 + 8 * shape.height;
        if *end + bytes + 8 > CHAIN_BYTES {
            return false;
        }
        let (pos, ctl) = control(left, top, height);
        let chain = self.chain(channel, buffer).wrapping_add(*end).cast::<u32>();
        // SAFETY: inside the chain, CHAIN_BYTES long, checked above.
        unsafe {
            chain.write_volatile(u32::from(pos) << 16);
            chain.add(1).write_volatile(u32::from(ctl) << 16);
            // The file's longs are big-endian, as the 68000's.
            let rows = self.season.sprite_rows(&shape);
            core::ptr::copy_nonoverlapping(
                rows.as_ptr(),
                chain.add(2).cast::<u8>(),
                rows.len().min(8 * shape.height),
            );
            chain.add(2 + 2 * shape.height).write_volatile(0);
            chain.add(3 + 2 * shape.height).write_volatile(0);
        }
        *end += bytes;
        true
    }

    /// Clears from back buffer `buffer` the bobs of two fields ago and draws `bobs`, in batches
    /// with the blitter taken from the system.
    fn blit(&mut self, buffer: usize, count: usize) {
        let begin = self.clock();
        let back = self.back[buffer] as u32;
        let mut batch = 0;
        self.own_blitter();
        // The words of the blits set in the registers: none yet.
        let mut words = 0;
        for index in 0..self.drawn_count[buffer] {
            let drawn = self.drawn[buffer][index];
            wait_blitter();
            if words != drawn.size & 0x3F {
                words = drawn.size & 0x3F;
                // SAFETY: the blitter is ours and idle.
                unsafe { set_words(words, false) };
            }
            // SAFETY: as above; the rectangle is inside the buffer.
            unsafe {
                write16(BLTCON0, 0x0100);
                write16(BLTCON1, 0);
                write32(BLTDPT, drawn.at);
                write16(BLTSIZE, drawn.size);
            }
            batch += 1;
            if batch == BATCH {
                (batch, words) = (0, 0);
                self.breathe();
            }
        }
        self.drawn_count[buffer] = 0;
        words = 0;
        for index in 0..count {
            let mark = self.marks[index];
            let bob = self.bobs[usize::from(mark.class).min(7)][usize::from(mark.frame) % 4];
            let (width, height) = (i32::from(bob.width), i32::from(bob.height));
            let (left, top) = (mark.x - width / 2, mark.y - height / 2);
            if left < 0
                || left + 32 > WIDTH as i32
                || top < TOP
                || top + height > HEIGHT as i32
                || height == 0
            {
                continue;
            }
            let at = back + (top.cast_unsigned() * (ROW * BACK) as u32) + (left.cast_unsigned() >> 4) * 2;
            let shift = (left.cast_unsigned() & 15) as u16;
            // One word wide if the shifted bob stays inside it (ADR 0036, the second cut).
            let wide = if i32::from(shift) + width <= 16 { 1 } else { 2 };
            let size = (bob.height * BACK as u16) << 6 | wide;
            wait_blitter();
            // SAFETY: the blitter is ours and idle; the rectangle is inside the buffer.
            unsafe {
                if words != wide {
                    words = wide;
                    set_words(words, true);
                }
                write16(BLTCON0, shift << 12 | 0x0FCA);
                write16(BLTCON1, shift << 12);
                write32(BLTAPT, bob.mask);
                write32(BLTBPT, bob.image);
                write32(BLTCPT, at);
                write32(BLTDPT, at);
                write16(BLTSIZE, size);
            }
            let count = self.drawn_count[buffer];
            self.drawn[buffer][count] = Drawn { at, size };
            self.drawn_count[buffer] = count + 1;
            batch += 1;
            if batch == BATCH {
                (batch, words) = (0, 0);
                self.breathe();
            }
        }
        wait_blitter();
        self.gfx.disown_blitter();
        self.cost.2 = self.cost.2.wrapping_add(self.clock().wrapping_sub(begin));
    }

    /// EClock ticks, 0 without the clock.
    fn clock(&self) -> u32 {
        self.timer.map_or(0, |timer| timer.read_e_clock().0)
    }

    /// Takes the blitter, and waits for the blit of whoever had it before, trackdisk's for one:
    /// `OwnBlitter` returns with that still running, and a register written then would send it
    /// elsewhere.
    fn own_blitter(&self) {
        self.gfx.own_blitter();
        wait_blitter();
    }

    /// The blitter back to the system between two batches, for the disk, and ours again: the
    /// registers set for the words are set again after it.
    fn breathe(&self) {
        wait_blitter();
        self.gfx.disown_blitter();
        self.own_blitter();
    }

    /// The petal of slot `slot` stamped into the ensō.
    fn stamp(&mut self, slot: usize) {
        let slot = self.common.slot(slot);
        let size = usize::from(slot.stamp / 8).min(2);
        let shape = self.season.stamps[size][usize::from(slot.stamp % 8)];
        let (left, top) = (
            slot.x - i32::try_from(shape.width / 2).unwrap_or(0),
            slot.y - i32::try_from(shape.height / 2).unwrap_or(0),
        );
        let body = ENSO + slot.tone.min(3);
        let rim = if slot.tone == 0 { RIM } else { ENSO + slot.tone - 1 };
        for row in 0..shape.height {
            let (inner, edge) = stamp_row(&self.season, &shape, row);
            let y = top + i32::try_from(row).unwrap_or(0);
            self.paint(left, y, inner, body);
            self.paint(left, y, edge, rim);
        }
    }

    /// Colour `colour` into the front planes where `bits` are set, in row `y` from `x`.
    fn paint(&self, x: i32, y: i32, bits: u16, colour: u8) {
        if bits == 0 || y < 0 || y >= HEIGHT as i32 || x < 0 || x + 16 >= WIDTH as i32 {
            return;
        }
        let at = y.cast_unsigned() as usize * ROW + (x.cast_unsigned() as usize >> 3);
        let span = u32::from(bits) << (8 - (x & 7)).cast_unsigned();
        for plane in 0..FRONT {
            let base = self.front.wrapping_add(PLANE * plane + at);
            for byte in 0..3 {
                #[allow(clippy::cast_possible_truncation, reason = "a byte of the span")]
                let mask = (span >> (16 - 8 * byte)) as u8;
                if mask == 0 {
                    continue;
                }
                // SAFETY: inside the front plane: x + 16 < WIDTH.
                unsafe {
                    let pointer = base.add(byte);
                    let value = pointer.read_volatile();
                    pointer.write_volatile(if colour >> plane & 1 == 1 {
                        value | mask
                    } else {
                        value & !mask
                    });
                }
            }
        }
    }

    /// The line of the time left: "about N seconds", or "a moment".
    fn say(&mut self, seconds: u32) {
        let mut pieces = [0; 6];
        let count = status(seconds, &mut pieces);
        let pieces = &pieces[..count];
        let width = status_width(&self.common, pieces);
        let left = (WIDTH as u32).saturating_sub(width) / 2;
        let mut lefts = [0; 6];
        status_lefts(&self.common, pieces, left, &mut lefts);
        // Cleared, in all four planes, from byte 4 to byte 36.
        for plane in 0..FRONT {
            for row in STATUS_TOP..STATUS_TOP + STATUS_ROWS {
                // SAFETY: inside the front plane.
                unsafe { core::ptr::write_bytes(self.front.add(PLANE * plane + row * ROW + 4), 0, ROW - 8) };
            }
        }
        for (&piece, &left) in pieces.iter().zip(&lefts) {
            let piece = self.common.pieces[piece];
            for y in 0..piece.height.min(STATUS_ROWS) {
                for x in 0..piece.width {
                    let tone = self.common.tone(&piece, x, y);
                    if tone == 0 {
                        continue;
                    }
                    let column = left as usize + x;
                    if column >= WIDTH - 32 {
                        continue;
                    }
                    let (at, bit) = ((STATUS_TOP + y) * ROW + column / 8, 0x80_u8 >> (column % 8));
                    for plane in 0..3 {
                        if tone >> plane & 1 == 1 {
                            // SAFETY: inside the front plane.
                            unsafe {
                                let pointer = self.front.add(PLANE * plane + at);
                                pointer.write_volatile(pointer.read_volatile() | bit);
                            }
                        }
                    }
                }
            }
        }
    }

    /// The work is done: the ensō is finished, the storm fades into the paper and everything into
    /// the washi; at the start the season's music takes over from the theme.
    pub fn finish(&mut self) {
        crate::sys::debug::print(
            b"fubuki: painted in %ld fields, shown for %ld, %ld steps\n\0",
            &[
                self.estimate.fields.saturating_sub(self.estimate.painting_from.unwrap_or(0)),
                self.estimate.fields,
                self.steps,
            ],
        );
        // EClock ticks to microseconds: 709379 a second on PAL.
        let micros = |ticks: u32| u32::try_from(u64::from(ticks) * 1_000_000 / 709_379).unwrap_or(u32::MAX);
        let steps = self.steps.max(1);
        crate::sys::debug::print(
            b"fubuki: a step %ld us on average, %ld at most, of which blits %ld\n\0",
            &[micros(self.cost.0 / steps), micros(self.cost.1), micros(self.cost.2 / steps)],
        );
        let finish_from = self.clock();
        self.progress = 1024;
        self.ring(1024);
        // The slots not yet reached, stamped at once.
        for slot in self.storm.next_slot..super::SLOTS {
            self.stamp(slot);
        }
        self.storm.next_slot = super::SLOTS;
        let stamped = self.clock();
        let mut colours = 0_u32;
        let storm = if self.variant == 0 && self.light.storm > 0 { STORM_FADE } else { 0 };
        let washi = if self.variant == 0 { WASHI_FADE } else { CHANGE_FADE };
        for field in 0..storm + washi {
            self.gfx.wait_tof();
            if paula::on() {
                paula::advance(paula::behind_now());
            }
            if field < storm {
                self.light.storm = 16 - (field + 1) * 16 / storm;
            } else {
                let step = field - storm + 1;
                self.light.storm = self.light.storm.min(16 - step * 16 / washi);
                self.light.all = 16 - step * 16 / washi;
            }
            // Only the colours: no blit (ADR 0036); while the storm fades only its own.
            let before = self.clock();
            self.recolour_part(field < storm);
            colours = colours.wrapping_add(self.clock().wrapping_sub(before));
        }
        crate::sys::debug::print(
            b"fubuki: finish stamps %ld us, colours %ld us in %ld fields\n\0",
            &[micros(stamped.wrapping_sub(finish_from)), micros(colours), storm + washi],
        );
    }

    /// True if the system list still shows what the loader wants.
    #[must_use]
    pub fn holding(&self) -> bool {
        self.holds(self.shown)
    }
}

/// `size` bytes of memory of `flags`, null if there are none.
fn alloc(size: usize, flags: u32) -> Ptr {
    exec::alloc_if_free(u32::try_from(size).unwrap_or(u32::MAX), flags)
}

/// The Chip RAM the loader takes at most: the planes, the list, the chains, the bobs, the pointer.
const CHIP_BYTES: u32 = (PLANE * FRONT + 2 * BACK_BYTES + 2 * LIST_WORDS + 2 * CHANNELS * CHAIN_BYTES) as u32
    + BOBS_MOST
    + POINTER_BYTES;
/// The bobs' memory at most: every class and frame 14 rows high (13 in the four seasons), image
/// and mask.
const BOBS_MOST: u32 = (BOB_CLASSES * BOB_FRAMES * 14 * 2 * BACK * 4) as u32;
/// The rest at most, in Fast RAM if there is some: the state, the BitMap, the unpacked sections
/// (10 KB in common, 8 KB the largest season).
const OTHER_BYTES: u32 = core::mem::size_of::<State>() as u32 + BIT_MAP_BYTES + 20 * 1024;
/// What stays free with the loader open, for the system and the game: the screen and the window
/// take some, the game nothing more until the loader closes (the extras wait for it).
const RESERVE: u32 = 32 * 1024;

/// True if the loader fits and leaves the reserve free: else the game goes without it. Each block
/// is also allocated only if it is free ([`exec::alloc_if_free`]).
fn room() -> bool {
    exec::avail_mem(exec::MEMF_CHIP) >= CHIP_BYTES + RESERVE
        && exec::avail_mem(0) >= CHIP_BYTES + OTHER_BYTES + RESERVE
        && exec::avail_mem(exec::MEMF_CHIP | exec::MEMF_LARGEST) >= (PLANE * FRONT) as u32
}

/// The masks and the modulos for blits `words` wide, 1 or 2, of bobs (`bobs`, whose images are
/// two words a row) or of clears.
///
/// # Safety
///
/// The blitter is ours and idle.
unsafe fn set_words(words: u16, bobs: bool) {
    let modulo = (ROW - 2 * usize::from(words)) as u16;
    // SAFETY: as the caller guarantees.
    unsafe {
        write16(BLTAFWM, 0xFFFF);
        // A blit one word wide has its first word as its last: both masks apply.
        write16(BLTALWM, if words == 1 { 0xFFFF } else { 0x0000 });
        if bobs {
            write16(BLTAMOD, 4 - 2 * words);
            write16(BLTBMOD, 4 - 2 * words);
            write16(BLTCMOD, modulo);
        }
        write16(BLTDMOD, modulo);
    }
}

/// Writes a chipset word.
///
/// # Safety
///
/// `register` is a chipset register that may be written now.
unsafe fn write16(register: usize, value: u16) {
    // SAFETY: as the caller guarantees.
    unsafe { core::ptr::write_volatile((CUSTOM + register) as *mut u16, value) };
}

/// Writes a chipset pointer, high word first.
///
/// # Safety
///
/// As [`write16`].
unsafe fn write32(register: usize, value: u32) {
    // SAFETY: as the caller guarantees.
    unsafe { core::ptr::write_volatile((CUSTOM + register) as *mut u32, value) };
}

/// Waits for the blitter: `BBUSY` of `DMACONR`, read once before, as the first Agnus wants.
fn wait_blitter() {
    // SAFETY: DMACONR can be read at any time.
    unsafe {
        let register = (CUSTOM + DMACONR) as *const u16;
        let _ = core::ptr::read_volatile(register);
        while core::ptr::read_volatile(register) & 0x4000 != 0 {}
    }
}

/// The beam line, from `VPOSR` and `VHPOSR`.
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

/// The vertical blanks counted by CIA-A's time-of-day counter, 24 bits: reading the high byte
/// latches the counter until the low one is read.
fn blanks() -> u32 {
    const TOD_LOW: usize = 0x00BF_E801;
    // SAFETY: CIA-A's counter, only read; the high byte first, as the latch wants.
    unsafe {
        let high = u32::from(crate::sys::peek8(core::ptr::null_mut(), TOD_LOW + 0x200));
        let middle = u32::from(crate::sys::peek8(core::ptr::null_mut(), TOD_LOW + 0x100));
        let low = u32::from(crate::sys::peek8(core::ptr::null_mut(), TOD_LOW));
        high << 16 | middle << 8 | low
    }
}

/// The words of a system copper list, up to and including the end, at most 4 000 instructions.
fn list_words<'a>(start: *mut u16) -> &'a [u16] {
    let mut count = 0;
    while count < 4000 {
        // SAFETY: a system copper list, which ends with $FFFF $FFFE.
        let (first, second) = unsafe { (start.add(2 * count).read(), start.add(2 * count + 1).read()) };
        count += 1;
        if first == 0xFFFF && second == 0xFFFE {
            break;
        }
    }
    // SAFETY: the words read above; the system does not free them while the screen is open.
    unsafe { core::slice::from_raw_parts(start, 2 * count) }
}

impl Drop for Fubuki {
    #[optimize(size)]
    fn drop(&mut self) {
        self.close();
        // SAFETY: allocated in `open` with this size; nothing refers to it any more.
        unsafe {
            exec::free_mem(self.state.cast(), u32::try_from(core::mem::size_of::<State>()).unwrap_or(0));
        };
    }
}

impl State {
    /// Closes the screen and gives back the memory.
    #[optimize(size)]
    fn close(&mut self) {
        // SAFETY: ours, opened in `open_screen`; the window has no messages, it asked for none.
        unsafe {
            if !self.window.is_null() {
                if !self.pointer.is_null() {
                    self.intuition.clear_pointer(self.window);
                }
                self.intuition.close_window(self.window);
            }
            if !self.screen.is_null() {
                // Closing the screen the system frees the UCopList too.
                self.intuition.close_screen(self.screen);
            }
        }
        // The copper and the DMA no longer read our memory.
        self.gfx.wait_tof();
        for (memory, size) in [
            (self.pointer, POINTER_BYTES as usize),
            (self.bit_map, BIT_MAP_BYTES as usize),
            (self.front, PLANE * FRONT),
            (self.back[0], BACK_BYTES),
            (self.back[1], BACK_BYTES),
            (self.list, 2 * LIST_WORDS),
            (self.chains, 2 * CHANNELS * CHAIN_BYTES),
            (self.bobs_memory, self.bobs_bytes as usize),
            (self.common_memory, self.common_size as usize),
            (self.season_memory, self.season_size as usize),
            (self.front_packed, self.front_packed_size as usize),
        ] {
            if !memory.is_null() {
                // SAFETY: allocated in `open` with this size, no longer used.
                unsafe { exec::free_mem(memory, u32::try_from(size).unwrap_or(0)) };
            }
        }
    }
}
