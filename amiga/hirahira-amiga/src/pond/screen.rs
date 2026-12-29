//! The title screen on its own Intuition screen, with the system running: opened, moved on field by
//! field until a petal is chosen, faded and closed before the game takes its memory.
//!
//! The screen is of eight planes on our own BitMap, the front playfield's 0, 2, 4 and 6 and the
//! water's 1, 3, 5 and 7. The system makes its list for 256 colours; ours, reached through a
//! `UCopList` at the first line, before the planes are fetched there, turns on the dual playfield
//! and writes the sprites and the colours.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_ptr_alignment,
    reason = "a 32-bit machine: the screen's sizes and offsets and the addresses fit in 32 bits; AllocMem aligns to 8 bytes"
)]

mod panel;

use hirahira_garden::{Date, Rgb};

use self::panel::{After, Panel};
use super::{
    BOX, CHAIN, CHANNELS, COLOURS, HEAD, HEIGHT, KOI, KOI_HEIGHT, KOI_WIDTH, LINE, PLANE, PLANES, POINTERS,
    POSES, Petal, RINGS, ROW, SECTIONS, SHADOW, WIDTH, WORDS, build, doubled, entry, koi, part, toned,
};
use crate::chipset::halves;
use crate::controls::{Choice, Joystick, RELEASE, choice};
use crate::display::Display;
use crate::fubuki::Veil;
use crate::memory::Memory;
use crate::paula;
use crate::save::Save;
use crate::sys::graphics::{self, Graphics};
use crate::sys::intuition::{self, Intuition};
use crate::sys::timer::Timer;
use crate::sys::{Ptr, exec, offsets, peek16, peek32, poke32};
use crate::today::Play;
use crate::trace;
use crate::unpack::unpack_slices;

/// The pointer's data: one empty line, 16 wide.
const POINTER: usize = 12;
/// `struct BitMap` with its eight planes.
const BIT_MAP: usize = 40;
/// The bytes of a koi's picture as sprites: its rows for four channels.
const PICTURE: usize = KOI_HEIGHT * 4 * LINE;
/// The Chip RAM of the pond: the planes, the list, the chains of both fields, the pointer.
const CHIP: usize = 2 * PLANES * PLANE + 2 * WORDS + 2 * CHANNELS * CHAIN + 8 + POINTER;
/// What stays free for the system's screen and lists.
const RESERVE: u32 = 32 * 1024;
/// How much is unpacked between two steps of the loader.
const SLICE: usize = 4096;
/// The steps of a fade, one every other field.
const LIGHT: u32 = 16;

/// The pond, open.
#[derive(Debug)]
pub struct Pond {
    gfx: Graphics,
    intuition: Intuition,
    screen: Ptr,
    window: Ptr,
    /// The front planes, then the water's, the list, the chains, the pointer: Chip RAM.
    chip: Memory,
    /// The BitMap, the palettes, the rings and the koi as sprites, in Fast RAM if there is some.
    rest: Memory,
    chosen: Petal,
    field: u32,
    /// The colour it fades in from, and out to.
    veil: Rgb,
    /// What each koi's place in the chains holds, for each parity ([`Pond::swim`]): its picture and
    /// first row, and the shadow's first row.
    held: [[Option<(usize, usize, usize)>; KOI]; 2],
}

/// The offsets in the block in Chip RAM.
const LIST: usize = 2 * PLANES * PLANE;
const CHAINS: usize = (LIST + 2 * WORDS).next_multiple_of(8);
const BLANK: usize = CHAINS + 2 * CHANNELS * CHAIN;
/// The offsets in the other block. The koi's section is unpacked at its end, then laid out.
const PALETTES: usize = BIT_MAP;
const RING_BYTES: usize = (PALETTES + 3 * COLOURS).next_multiple_of(8);
const WORDS_AT: usize = RING_BYTES + SECTIONS[3];
const PICTURES: usize = (WORDS_AT + SECTIONS[5]).next_multiple_of(8);
const SHADOWS: usize = PICTURES + POSES * PICTURE;
const REST: usize = SHADOWS + POSES * PICTURE;

impl Pond {
    /// Opens the pond in front. None if there is no memory, the pictures cannot be read or the
    /// screen does not open: then the game starts without it.
    #[must_use]
    #[optimize(size)]
    pub fn open(
        gfx: Graphics,
        intuition: Intuition,
        file: &[u8],
        veil: Rgb,
        pulse: &mut dyn FnMut(),
    ) -> Option<Self> {
        if exec::avail_mem(exec::MEMF_CHIP) < CHIP as u32 + RESERVE {
            return None;
        }
        let chip = Memory::if_free(CHIP, exec::MEMF_CHIP | exec::MEMF_CLEAR)?;
        let rest = Memory::if_free(REST, exec::MEMF_PUBLIC | exec::MEMF_CLEAR)?;
        let null = core::ptr::null_mut();
        let mut pond = Self {
            gfx,
            intuition,
            screen: null,
            window: null,
            chip,
            rest,
            chosen: Petal::Play,
            field: 0,
            veil,
            held: [[None; KOI]; 2],
        };
        pond.open_screen(file, pulse).then_some(pond)
    }

    /// Unpacks the pictures from the title screen's file.
    #[optimize(size)]
    fn read(&mut self, bytes: &[u8], pulse: &mut dyn FnMut()) -> bool {
        let Some(water) = Memory::if_free(SECTIONS[1], exec::MEMF_PUBLIC) else {
            return false;
        };
        let Some((head, _)) = bytes.split_first_chunk::<HEAD>() else { return false };
        // SAFETY: blocks as big as said, and ours; the pictures' area holds twice the koi's section,
        // which is unpacked in its second half.
        unsafe {
            let koi = self.rest.start().add(REST - SECTIONS[4]);
            let targets = [
                self.rest.start().add(PALETTES),
                water.start(),
                self.chip.start(),
                self.rest.start().add(RING_BYTES),
                koi,
                self.rest.start().add(WORDS_AT),
            ];
            for (index, (target, size)) in targets.into_iter().zip(SECTIONS).enumerate() {
                let packed = entry(head, index).and_then(|(at, length)| bytes.get(at..at + length));
                let out = core::slice::from_raw_parts_mut(target, size);
                if packed.and_then(|packed| unpack_slices(packed, out, SLICE, &mut *pulse)) != Some(size) {
                    return false;
                }
            }
            pulse();
            self.double_water(core::slice::from_raw_parts(water.start(), SECTIONS[1]));
            pulse();
            self.lay_koi(core::slice::from_raw_parts(koi, SECTIONS[4]));
        }
        true
    }

    /// The water's planes, each byte of the file on two bytes and two rows.
    #[optimize(size)]
    fn double_water(&self, water: &[u8]) {
        let mut wide = [0_u16; 256];
        for (byte, slot) in (0..=255).zip(&mut wide) {
            *slot = doubled(byte);
        }
        for (row, bytes) in water.chunks_exact(ROW / 2).enumerate() {
            let mut line = [0_u16; ROW / 2];
            for (slot, &byte) in line.iter_mut().zip(bytes) {
                *slot = wide[usize::from(byte)];
            }
            // Row by row the first plane, then the others.
            let at = PLANES * PLANE + 2 * row * ROW;
            for at in [at, at + ROW] {
                // SAFETY: inside the water's planes, on an even address.
                unsafe { self.chip.at::<[u16; ROW / 2]>(at).write(line) };
            }
        }
    }

    /// The koi's pictures as rows of sprites: for each picture, row and channel the two planes.
    #[optimize(size)]
    fn lay_koi(&self, planes: &[u8]) {
        let width = KOI_WIDTH / 8;
        let plane = width * KOI_HEIGHT * POSES;
        for row in 0..KOI_HEIGHT * POSES {
            let half = |index: usize, side: usize| -> [u8; 8] {
                let at = plane * index + row * width + 8 * side;
                core::array::from_fn(|byte| planes[at + byte])
            };
            // The picture is read whole before it is written: the source ends where the last of
            // these rows does, and goes on more slowly than the writing.
            let rows: [[[u8; 8]; 2]; 4] = core::array::from_fn(|channel| {
                core::array::from_fn(|bit| half(channel % 2 * 2 + bit, channel / 2))
            });
            // SAFETY: inside the pictures' area: 64 bytes a row, one row at a time.
            unsafe { self.rest.at::<[[[u8; 8]; 2]; 4]>(PICTURES + row * 4 * LINE).write(rows) };
        }
        for row in 0..KOI_HEIGHT * POSES {
            // SAFETY: as above; the shadows' area starts where the source was, already laid out.
            unsafe {
                let rows = self.rest.at::<[[[u32; 2]; 2]; 4]>(PICTURES + row * 4 * LINE).read();
                let any = |side: usize, half: usize| {
                    let (even, odd) = (rows[2 * side], rows[2 * side + 1]);
                    even[0][half] | even[1][half] | odd[0][half] | odd[1][half]
                };
                // Every pixel of the koi in the fifteenth colour: in all four planes.
                let side = |side: usize| [[any(side, 0), any(side, 1)]; 2];
                self.rest.at::<[[[u32; 2]; 2]; 4]>(SHADOWS + row * 4 * LINE).write([
                    side(0),
                    side(0),
                    side(1),
                    side(1),
                ]);
            }
        }
    }

    fn list(&self) -> *mut u16 {
        self.chip.at(LIST)
    }

    fn chain(&self, channel: usize, parity: u8) -> Ptr {
        self.chip.start().wrapping_add(CHAINS + (channel * 2 + usize::from(parity)) * CHAIN)
    }

    /// The palettes of the file.
    fn colours(&self) -> &[u8] {
        // SAFETY: the palettes' bytes, ours and only read.
        unsafe { core::slice::from_raw_parts(self.rest.start().add(PALETTES), 3 * COLOURS) }
    }

    /// The list at `light` sixteenths, with the chains of field `parity`.
    #[optimize(size)]
    fn write_list(&self, light: u32, parity: u8) {
        let chains = core::array::from_fn(|channel| self.chain(channel, parity) as u32);
        let list = self.list();
        // SAFETY: our list, WORDS long.
        build(self.colours(), &chains, Veil::new(self.veil, light), |at, word| unsafe {
            list.add(at).write_volatile(word)
        });
    }

    /// The list reads the chains of field `parity`.
    #[optimize(size)]
    fn point(&self, parity: u8) {
        for channel in 0..CHANNELS {
            let [high, low] = halves(self.chain(channel, parity) as u32);
            let at = POINTERS + 8 * channel;
            // SAFETY: the pointers' values in our list; right after the vertical blank, the copper
            // gets there at the screen's first line.
            unsafe {
                self.list().add(at).write_volatile(high);
                self.list().add(at + 2).write_volatile(low);
            }
        }
    }

    /// The chains of the koi at field `field`, for the screen's field `parity`. Each koi has its
    /// place in the chains, whatever the others do: most fields change only the control words, and
    /// the rows only when the koi changes picture or goes down a row. A koi out of sight waits past
    /// the right edge.
    fn swim(&mut self, field: u32, parity: u8) {
        for index in 0..KOI {
            let koi = koi(index, field);
            let held = &mut self.held[usize::from(parity)][index];
            let first = |down: i32| part(0, 0, koi.y + down, parity).first;
            let holds = (koi.pose, first(0), first(SHADOW.1));
            let fresh = *held != Some(holds);
            *held = Some(holds);
            for channel in 0..CHANNELS {
                let shadow = channel >= 4;
                let ((right, down), pictures) = if shadow { (SHADOW, SHADOWS) } else { ((0, 0), PICTURES) };
                let part = part(channel, koi.x + right, koi.y + down, parity);
                // After the dummy row, which stays empty.
                let at = LINE + index * LINE * (1 + KOI_HEIGHT / 2);
                let mut at = self.chain(channel, parity).wrapping_add(at).cast::<u32>();
                // SAFETY: the chain holds the three koi whole and the end, which stays empty; the
                // rows are inside the picture.
                unsafe {
                    at.write_volatile(u32::from(part.control.0) << 16);
                    at.add(2).write_volatile(u32::from(part.control.1) << 16);
                    if !fresh {
                        continue;
                    }
                    let picture = pictures + koi.pose * PICTURE + channel % 4 * LINE;
                    let mut from: *const u32 = self.rest.at(picture + part.first * 4 * LINE);
                    for _ in 0..KOI_HEIGHT / 2 {
                        at = at.add(4);
                        at.write_volatile(from.read());
                        at.add(1).write_volatile(from.add(1).read());
                        at.add(2).write_volatile(from.add(2).read());
                        at.add(3).write_volatile(from.add(3).read());
                        from = from.add(2 * LINE);
                    }
                }
            }
        }
    }

    /// The rings and the lit tones of the chosen petal, drawn, or taken away.
    #[optimize(size)]
    fn mark(&self, on: bool) {
        let read = |at: usize| -> [u8; PLANES] {
            // SAFETY: inside the front planes.
            core::array::from_fn(|plane| unsafe { self.chip.at::<u8>(plane * PLANE + at).read_volatile() })
        };
        let write = |at: usize, bytes: [u8; PLANES]| {
            for (plane, byte) in bytes.into_iter().enumerate() {
                // SAFETY: as above.
                unsafe { self.chip.at::<u8>(plane * PLANE + at).write_volatile(byte) };
            }
        };
        let (left, top) = self.chosen.corner();
        for at in (top..top + BOX.1).flat_map(|y| (left..left + BOX.0).map(move |x| y * ROW + x)) {
            write(at, toned(read(at), on));
        }
        let (left, top) = self.chosen.rings();
        for index in 0..RINGS.0 * RINGS.1 {
            // SAFETY: inside the rings' section.
            let ring = unsafe { self.rest.at::<u8>(RING_BYTES + index).read() };
            if ring != 0 {
                let at = (top + index / RINGS.0) * ROW + left + index % RINGS.0;
                let [a, b, c, d] = read(at);
                // Colour 8, where nothing else is drawn.
                let free = ring & !(a | b | c);
                write(at, [a, b, c, if on { d | free } else { d & !free }]);
            }
        }
    }

    /// The screen behind the others, its window and its pictures.
    #[optimize(size)]
    fn open_screen(&mut self, file: &[u8], pulse: &mut dyn FnMut()) -> bool {
        use intuition::{
            CUSTOM_SCREEN, IDCMP_RAWKEY, SA_BEHIND, SA_BIT_MAP, SA_COLORS32, SA_DEPTH, SA_DISPLAY_ID,
            SA_DRAGGABLE, SA_EXCLUSIVE, SA_HEIGHT, SA_QUIET, SA_SHOW_TITLE, SA_TITLE, SA_TYPE, SA_WIDTH,
            TAG_DONE, WA_ACTIVATE, WA_BACKDROP, WA_BORDERLESS, WA_CUSTOM_SCREEN, WA_HEIGHT, WA_IDCMP,
            WA_LEFT, WA_NO_CARE_REFRESH, WA_RMB_TRAP, WA_SIMPLE_REFRESH, WA_TOP, WA_WIDTH,
        };
        let bit_map = self.rest.start();
        // SAFETY: the BitMap's bytes, cleared: 80 bytes a row, 512 rows, 8 planes.
        unsafe {
            poke32(bit_map, 0, (ROW as u32) << 16 | HEIGHT as u32);
            poke32(bit_map, 4, 8 << 16);
            for plane in 0..2 * PLANES {
                let block = if plane % 2 == 0 { plane / 2 } else { PLANES + plane / 2 };
                poke32(
                    bit_map,
                    offsets::BIT_MAP_PLANES + 4 * plane,
                    self.chip.start() as u32 + (block * PLANE) as u32,
                );
            }
        }
        // The list writes the colours: one entry a colour, all zeros.
        let mut table = [0_u32; 1 + 64 * 3 + 1];
        table[0] = 64 << 16;
        let title = b"HiraHira\0";
        let tags = [
            SA_DISPLAY_ID,
            graphics::PAL_HIRES_LACE,
            SA_WIDTH,
            WIDTH as u32,
            SA_HEIGHT,
            HEIGHT as u32,
            SA_DEPTH,
            8,
            SA_BIT_MAP,
            bit_map as u32,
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
        self.screen = unsafe { self.intuition.open_screen(&tags) };
        if self.screen.is_null() {
            return false;
        }
        let tags = [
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
            WA_IDCMP,
            IDCMP_RAWKEY,
            TAG_DONE,
        ];
        // SAFETY: the tags end with TAG_DONE and the screen is open.
        self.window = unsafe { self.intuition.open_window(&tags) };
        if self.window.is_null() {
            return false;
        }
        // SAFETY: the window is open; the empty line stays in Chip RAM while it lives.
        unsafe { self.intuition.set_pointer(self.window, self.chip.start().add(BLANK), 1, 16) };
        // The window has cleared the planes: the pictures only now.
        if !self.read(file, pulse) {
            return false;
        }
        self.mark(true);
        self.swim(0, 0);
        self.swim(0, 1);
        self.write_list(0, 0);
        true
    }

    /// Our list in the system's display, and the pond in front, all in the colour of its veil:
    /// [`Pond::choose`] fades it in. False if there is no memory for the list. Only once the loader has
    /// faded: the system makes the list of the screen in front again too, without the loader's changes.
    #[optimize(size)]
    pub fn show(&self) -> bool {
        self.border(0);
        if !self.install() {
            return false;
        }
        // SAFETY: the screen is open.
        unsafe { self.intuition.screen_to_front(self.screen) };
        true
    }

    /// The colours at `light` sixteenths that the system writes above the picture: around it, from
    /// the veil to black, and the water's of the first line, too many for our list to write in time.
    #[optimize(size)]
    fn border(&self, light: u32) {
        // All 64: the first line shows them, our list writes from the second.
        let mut table = [0; 1 + 64 * 3 + 1];
        table[0] = 64 << 16;
        let (colours, veil) = (self.colours(), Veil::new(self.veil, light));
        for (index, slots) in table[1..=64 * 3].chunks_exact_mut(3).enumerate() {
            for (slot, value) in slots.iter_mut().zip(super::top_colour(colours, index, veil)) {
                *slot = u32::from(value) * 0x0101_0101;
            }
        }
        // SAFETY: the screen is open, and the table ends with a zero.
        unsafe { self.gfx.load_rgb32(self.screen.add(offsets::SCREEN_VIEW_PORT), table.as_ptr()) };
    }

    /// The `UCopList` that jumps to our list at the screen's first line.
    #[optimize(size)]
    fn install(&self) -> bool {
        let list = Memory::new(offsets::U_COP_LIST_SIZE, exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
        let Some(list) = list.map(Memory::leave) else {
            return false;
        };
        // SAFETY: the screen is open; the UCopList is ours until it is given to the ViewPort, which
        // then frees it with the screen.
        unsafe {
            let view_port = self.screen.add(offsets::SCREEN_VIEW_PORT);
            let _ = self.gfx.u_copper_list_init(list, 8);
            self.gfx.c_wait(list, 0, 0);
            self.gfx.c_jump(list, self.list() as u32);
            self.gfx.c_wait(list, 10_000, 255);
            exec::forbid();
            poke32(view_port, offsets::VIEW_PORT_U_COP_INS, list as u32);
            exec::permit();
            self.intuition.make_screen(self.screen);
        }
        self.intuition.rethink_display();
        true
    }

    /// The pond until a game is chosen in the panel of Play, or Quit: then none. The other two
    /// petals open their panels, which change `save`; `of_day` opens that of the scores at once, on
    /// the table of that day, after its garden. `stick` reads the joystick; `meanwhile` is
    /// called every field until then; with the
    /// `timer` it says at the end how long the koi's chains took.
    #[optimize(size)]
    pub fn choose(
        &mut self,
        stick: impl Fn() -> Joystick,
        mut meanwhile: impl FnMut(),
        timer: Option<Timer>,
        save: &mut Save,
        of_day: Option<Date>,
    ) -> Option<Play> {
        let clock = || timer.map_or(0, |timer| timer.read_e_clock().0);
        let (mut light, mut leaving): (_, Option<Option<Play>>) = (0, None);
        let mut held = stick();
        let mut panel: Option<Panel> = None;
        if of_day.is_some() {
            self.mark(false);
            self.chosen = Petal::Scores;
            self.mark(true);
            panel = Panel::open(self, self.chosen, save, of_day);
        }
        let (mut most, mut late, mut before) = (0, 0_u32, None);
        loop {
            self.gfx.wait_tof();
            let parity = Display::parity();
            self.point(parity);
            if before == Some(parity) {
                late += 1;
            }
            before = Some(parity);
            if paula::on() {
                paula::advance(paula::behind_now());
            }
            if leaving.is_none() {
                meanwhile();
            }
            self.field = self.field.wrapping_add(1);
            let begin = clock();
            self.swim(self.field, parity ^ 1);
            most = most.max(clock().wrapping_sub(begin));
            if self.field % 2 == 0 {
                match leaving {
                    None if light < LIGHT => {
                        light += 1;
                        self.write_list(light, parity);
                        self.border(light);
                    }
                    Some(play) => {
                        if light == 0 {
                            crate::sys::debug::print(
                                b"pond: %ld fields, %ld skipped, chains at most %ld EClock ticks\n\0",
                                &[self.field, late, most],
                            );
                            return play;
                        }
                        light -= 1;
                        self.write_list(light, parity);
                        self.border(light);
                    }
                    None => {}
                }
            }
            let now = stick();
            let (mut right, mut down, mut confirm) = (0, 0, now.fire && !held.fire);
            let mut close = now.blue && !held.blue;
            right += i32::from(now.right && !held.right) - i32::from(now.left && !held.left);
            down += i32::from(now.down && !held.down) - i32::from(now.up && !held.up);
            held = now;
            while let Some(code) = self.key() {
                match choice(code) {
                    Some(Choice::Across(side)) => right = side,
                    Some(Choice::Down(side)) => down = side,
                    Some(Choice::Confirm) => confirm = true,
                    Some(Choice::Sound) => {
                        save.sound = !save.sound;
                        trace::event(b"sound", b"on", u32::from(save.sound));
                        if let Some(panel) = &panel {
                            panel.draw(self, save);
                        }
                    }
                    Some(Choice::Back) => close = true,
                    Some(Choice::Quit) => leaving = leaving.or(Some(None)),
                    None => {}
                }
            }
            if let Some(play) = leaving {
                // Out to the washi of the game, or to black.
                if play.is_none() {
                    self.veil = [0; 3];
                }
                continue;
            }
            if let Some(mut open) = panel.take() {
                let after = if close { After::Closed } else { open.step(self, save, (right, down), confirm) };
                match after {
                    After::Open => panel = Some(open),
                    After::Closed => {
                        open.close(self);
                        trace::event(b"panel", b"open", 0);
                    }
                    // The card stays, and goes with the pond.
                    After::Play(play) => leaving = Some(Some(play)),
                }
                paula::sound(save.sound);
                continue;
            }
            paula::sound(save.sound);
            let chosen = self.chosen.moved(right, down);
            if chosen != self.chosen {
                self.mark(false);
                self.chosen = chosen;
                trace::event(b"petal", b"chosen", chosen as u32);
                self.mark(true);
            }
            if confirm {
                if self.chosen == Petal::Quit {
                    leaving = Some(None);
                } else {
                    panel = Panel::open(self, self.chosen, save, None);
                    trace::event(b"panel", b"open", u32::from(panel.is_some()));
                    // Without the memory for the card there is still the game.
                    if panel.is_none() && self.chosen == Petal::Play {
                        leaving = Some(Some(Play::Endless));
                    }
                }
            }
        }
    }

    /// The next key pressed, without the repeats and the releases.
    #[optimize(size)]
    fn key(&self) -> Option<u16> {
        // SAFETY: the window is open; its messages are read, then replied to.
        unsafe {
            let port = peek32(self.window, offsets::WINDOW_USER_PORT) as Ptr;
            loop {
                let message = exec::get_msg(port);
                if message.is_null() {
                    return None;
                }
                let class = peek32(message, offsets::MESSAGE_CLASS);
                let code = peek16(message, offsets::MESSAGE_CODE);
                let qualifier = peek16(message, offsets::MESSAGE_QUALIFIER);
                exec::reply_msg(message);
                if class == intuition::IDCMP_RAWKEY
                    && qualifier & intuition::IEQUALIFIER_REPEAT == 0
                    && code & RELEASE == 0
                {
                    return Some(code);
                }
            }
        }
    }
}

impl Drop for Pond {
    #[optimize(size)]
    fn drop(&mut self) {
        // SAFETY: ours, opened in `open_screen`; closing the window frees the messages left, and
        // closing the screen the UCopList.
        unsafe {
            if !self.window.is_null() {
                self.intuition.clear_pointer(self.window);
                self.intuition.close_window(self.window);
            }
            if !self.screen.is_null() {
                self.intuition.close_screen(self.screen);
            }
        }
        // The copper and the DMA no longer read our memory.
        self.gfx.wait_tof();
    }
}
