//! The card on its own screen, with the system's calls: opened, drawn field by field, faded to
//! the paper and closed.

use super::{
    ALPHABET, BLOOM, BLOOM_SIZE, BLOSSOM, BLOSSOMS, DEPTH, Estimate, FADED, HEART, HEIGHT, INK, LETTERS,
    LIGHT, NOTES, PAPER, PETAL, Rgb, SEAL, SLOT, SLOT_HEIGHT, STEP_FIELDS, STEPS, TITLE_HEIGHT, TITLE_WIDTH,
    TITLES, WIDTH, blossom, branch, ink, palette, words,
};
use crate::paula::Chime;
use crate::sys::graphics::{self, Graphics};
use crate::sys::intuition::{self, Intuition};
use crate::sys::{Ptr, exec, offsets, peek16, peek32};

/// The pointer's data: one empty line, 16 wide, in Chip RAM.
const POINTER_BYTES: u32 = 12;

/// `sc_RastPort.rp_BitMap` of a Screen.
const SCREEN_BIT_MAP: usize = 88;

/// The fields of the fade to the paper.
const FADE_FIELDS: u32 = 6;

/// The line of the words: from pixel 40, 240 pixels wide, in bytes.
const SAY_LEFT: usize = 40;
const SAY_BYTES: usize = 240 / 8;

/// The petals drifting across the paper.
const DRIFTS: usize = 3;

/// The top of the line of the time left.
const WORDS_TOP: i32 = 204;

/// A petal drifting down: where it is, in sixteenths of a pixel, and the pixels it has drawn.
#[derive(Clone, Copy, Debug, Default)]
struct Drift {
    x: i32,
    y: i32,
    phase: i32,
    drawn: [(i32, i32); 4],
    count: usize,
}

/// The card, open.
#[derive(Debug)]
pub struct Card {
    gfx: Graphics,
    intuition: Intuition,
    screen: Ptr,
    window: Ptr,
    pointer: Ptr,
    planes: [*mut u8; DEPTH],
    row_bytes: usize,
    colours: [Rgb; 8],
    /// The title, from 0, "HiraHira", then the seasons.
    title: usize,
    /// The pieces of the work, the time they should take and the fields passed.
    pub estimate: Estimate,
    /// The progress drawn, in 1024ths, and the branch's columns drawn.
    shown: u32,
    drawn: i32,
    /// How far each blossom has opened.
    steps: [u8; BLOSSOMS],
    drifts: [Drift; DRIFTS],
    random: u32,
    /// The seconds said, if any.
    seconds: Option<u32>,
    chime: Option<Chime>,
    notes: usize,
    /// The vertical blanks counted by CIA-A at the last look, to tell the fields passed while
    /// painting; the card's own ticks; the field of the last words said.
    blanks: u32,
    ticks: u32,
    said_at: Option<u32>,
}

impl Card {
    /// Opens the card of season `season` in front, with title `title` (0 "HiraHira", then the
    /// seasons' names) and, if `chime`, its notes: none if the screen does not open.
    #[must_use]
    pub fn open(
        gfx: Graphics,
        intuition: Intuition,
        season: usize,
        title: usize,
        chime: bool,
    ) -> Option<Self> {
        let colours = palette(season);
        // The screen opens behind the others, all paper, the pointer's colours too: it comes to
        // the front only when the card is drawn, in one go.
        let mut table = [0_u32; TABLE];
        load_table(&mut table, &colours, colours[usize::from(PAPER)], 0);
        let mut card = Self {
            gfx,
            intuition,
            screen: core::ptr::null_mut(),
            window: core::ptr::null_mut(),
            pointer: core::ptr::null_mut(),
            planes: [core::ptr::null_mut(); DEPTH],
            row_bytes: 0,
            colours,
            title,
            estimate: Estimate::default(),
            shown: 0,
            drawn: 0,
            steps: [0; BLOSSOMS],
            drifts: [Drift::default(); DRIFTS],
            random: 0x1234_5679,
            seconds: None,
            chime: None,
            notes: 0,
            blanks: blanks(),
            ticks: 0,
            said_at: None,
        };
        if !card.open_screen(&table) {
            return None;
        }
        card.frame();
        card.title();
        for index in 0..DRIFTS {
            card.drifts[index] = card.new_drift(i32::try_from(index).unwrap_or(0) * 80);
        }
        card.light(16);
        // SAFETY: the screen is open.
        unsafe { card.intuition.screen_to_front(card.screen) };
        if chime {
            card.chime = Chime::open();
        }
        Some(card)
    }

    /// Opens the screen, its window and the blank pointer.
    fn open_screen(&mut self, table: &[u32]) -> bool {
        use intuition::{
            CUSTOM_SCREEN, SA_BEHIND, SA_COLORS32, SA_DEPTH, SA_DISPLAY_ID, SA_DRAGGABLE, SA_EXCLUSIVE,
            SA_HEIGHT, SA_QUIET, SA_SHOW_TITLE, SA_TITLE, SA_TYPE, SA_WIDTH, TAG_DONE, WA_ACTIVATE,
            WA_BACKDROP, WA_BORDERLESS, WA_CUSTOM_SCREEN, WA_HEIGHT, WA_LEFT, WA_NO_CARE_REFRESH,
            WA_RMB_TRAP, WA_SIMPLE_REFRESH, WA_TOP, WA_WIDTH,
        };
        let title = b"HiraHira\0";
        #[allow(clippy::cast_possible_truncation, reason = "320, 256 and 3")]
        let screen_tags = [
            SA_DISPLAY_ID,
            graphics::PAL_LORES,
            SA_WIDTH,
            WIDTH as u32,
            SA_HEIGHT,
            HEIGHT as u32,
            SA_DEPTH,
            DEPTH as u32,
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
        // SAFETY: the tags end with TAG_DONE; the table and the title outlive the call.
        self.screen = unsafe { self.intuition.open_screen(&screen_tags) };
        if self.screen.is_null() {
            return false;
        }
        #[allow(clippy::cast_possible_truncation, reason = "320 and 256")]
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
        if self.window.is_null() {
            return false;
        }
        if self.pointer.is_null() {
            self.pointer = exec::alloc_mem(POINTER_BYTES, exec::MEMF_CHIP | exec::MEMF_CLEAR);
        }
        if !self.pointer.is_null() {
            // SAFETY: the window is open; the data stays in Chip RAM while the window lives.
            unsafe { self.intuition.set_pointer(self.window, self.pointer, 1, 16) };
        }
        // SAFETY: the screen is open: its RastPort's BitMap, with its planes.
        unsafe {
            let bit_map = peek32(self.screen, SCREEN_BIT_MAP) as Ptr;
            self.row_bytes = usize::from(peek16(bit_map, offsets::BIT_MAP_BYTES_PER_ROW));
            for (plane, slot) in self.planes.iter_mut().enumerate() {
                *slot = peek32(bit_map, offsets::BIT_MAP_PLANES + 4 * plane) as *mut u8;
            }
        }
        self.planes.iter().all(|plane| !plane.is_null())
    }

    /// Closes the window and the screen.
    fn close_screen(&mut self) {
        // SAFETY: ours, opened in `open_screen`; the window has no messages, it asked for none.
        unsafe {
            if !self.window.is_null() {
                if !self.pointer.is_null() {
                    self.intuition.clear_pointer(self.window);
                }
                self.intuition.close_window(self.window);
                self.window = core::ptr::null_mut();
            }
            if !self.screen.is_null() {
                self.intuition.close_screen(self.screen);
                self.screen = core::ptr::null_mut();
            }
        }
        self.planes = [core::ptr::null_mut(); DEPTH];
    }

    /// Puts colour `colour` at (x, y), if it is on the card.
    fn put(&mut self, x: i32, y: i32, colour: u8) {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return;
        };
        if x >= WIDTH || y >= HEIGHT {
            return;
        }
        let (at, bit) = (y * self.row_bytes + x / 8, 0x80_u8 >> (x % 8));
        for (plane, &base) in self.planes.iter().enumerate() {
            // SAFETY: inside the plane, which is the screen's.
            unsafe {
                let byte = base.add(at);
                let value = byte.read_volatile();
                byte.write_volatile(if colour >> plane & 1 == 1 { value | bit } else { value & !bit });
            }
        }
    }

    /// The colour at (x, y): ink outside the card, so that nothing is drawn there.
    fn get(&self, x: i32, y: i32) -> u8 {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return INK;
        };
        if x >= WIDTH || y >= HEIGHT {
            return INK;
        }
        let (at, bit) = (y * self.row_bytes + x / 8, 0x80_u8 >> (x % 8));
        let mut colour = 0;
        for (plane, &base) in self.planes.iter().enumerate() {
            // SAFETY: inside the plane, which is the screen's.
            if unsafe { base.add(at).read_volatile() } & bit != 0 {
                colour |= 1 << plane;
            }
        }
        colour
    }

    /// The kakejiku's rods, top and bottom, and its faded edges.
    fn frame(&mut self) {
        let (left, right) = (14, i32::try_from(WIDTH).unwrap_or(320) - 15);
        for x in left - 4..=right + 4 {
            for y in [12, 13, 14, 241, 242, 243] {
                self.put(x, y, INK);
            }
        }
        for y in 15..241 {
            self.put(left, y, FADED);
            self.put(right, y, FADED);
        }
    }

    /// The title, centred at the top, with the red seal after it.
    fn title(&mut self) {
        let (packed, width) = &TITLES[self.title.min(TITLES.len() - 1)];
        let (left, top) = (i32::try_from((WIDTH - TITLE_WIDTH) / 2).unwrap_or(0), 44);
        for y in 0..TITLE_HEIGHT {
            for x in 0..TITLE_WIDTH {
                if let Some(colour) = ink(packed.tone(x, y)) {
                    let (x, y) = (i32::try_from(x).unwrap_or(0), i32::try_from(y).unwrap_or(0));
                    self.put(left + x, top + y, colour);
                }
            }
        }
        let seal = left + i32::try_from((TITLE_WIDTH + width) / 2).unwrap_or(0) + 6;
        for y in 0..7 {
            for x in 0..7 {
                let inner = (x == 2 || x == 4) && (1..6).contains(&y);
                self.put(seal + x, top + 9 + y, if inner { PAPER } else { SEAL });
            }
        }
    }

    /// A field of the card: the branch grows towards progress `target` in 1024ths, the blossoms
    /// it has reached open, the petals drift, the time left is said once a second and the note
    /// fades.
    pub fn tick(&mut self, target: u32) {
        self.blanks = blanks();
        self.advance(1, target);
    }

    /// A step of the card after `fields` fields: the time passes by all of them, the drawing by
    /// one step.
    fn advance(&mut self, fields: u32, target: u32) {
        self.estimate.fields += fields;
        self.ticks += 1;
        let target = target.min(1024);
        if target > self.shown {
            self.shown += ((target - self.shown) / 6).max(1);
        }
        self.grow();
        if self.ticks.is_multiple_of(STEP_FIELDS) {
            self.bloom();
        }
        self.drift();
        if self.said_at.is_none_or(|at| self.estimate.fields >= at + 50) {
            self.said_at = Some(self.estimate.fields);
            let seconds = self.estimate.fields_left().map(|fields| fields.div_ceil(50));
            if seconds != self.seconds {
                self.say(seconds);
            }
        }
        if let Some(chime) = &mut self.chime {
            chime.fade();
        }
    }

    /// Row `row` of `rows` of the painting is being painted: a step of the card, if a field has
    /// passed since the last one.
    pub fn painted(&mut self, row: u32, rows: u32) {
        if self.estimate.painting_from.is_none() {
            self.estimate.painting_from = Some(self.estimate.fields);
        }
        self.estimate.rows = (row + 1, rows);
        if row + 1 == rows {
            self.estimate.rows_done_at = Some(self.estimate.fields);
        }
        self.pulse();
    }

    /// A step of the card, if two fields have passed since the last one, while the game works:
    /// the card moves at 25 steps a second and takes less from the painting. The fields are
    /// counted by CIA-A, which the system leaves running at every vertical blank.
    pub fn pulse(&mut self) {
        let now = blanks();
        let passed = now.wrapping_sub(self.blanks) & 0x00FF_FFFF;
        if passed >= 2 {
            self.blanks = now;
            let target = self.estimate.progress();
            self.advance(passed, target);
        }
    }

    /// The branch, up to the progress shown: a few columns a field.
    fn grow(&mut self) {
        let span = super::BRANCH_RIGHT - super::BRANCH_LEFT;
        let end = super::BRANCH_LEFT + span * i32::try_from(self.shown).unwrap_or(0) / 1024;
        let start = self.drawn.max(super::BRANCH_LEFT);
        for x in start..end.min(start + 8) {
            self.column(x);
            self.drawn = x + 1;
        }
    }

    /// Column `x` of the branch, in ink with faded edges.
    fn column(&mut self, x: i32) {
        let (y, thickness) = branch(x);
        let top = y - thickness / 2;
        for dy in 0..thickness {
            self.put(x, top + dy, INK);
        }
        for y in [top - 1, top + thickness] {
            if self.get(x, y) == PAPER {
                self.put(x, y, FADED);
            }
        }
    }

    /// The blossoms the branch has reached open a step; the first step plucks a note.
    fn bloom(&mut self) {
        for index in 0..BLOSSOMS {
            let ((x, _), along) = blossom(index);
            let reached = self.drawn > x;
            if !reached || self.steps[index] >= STEPS || along > self.shown {
                continue;
            }
            self.steps[index] += 1;
            self.open_step(index, self.steps[index]);
            if self.steps[index] == 1
                && let Some(chime) = &mut self.chime
            {
                chime.pluck(NOTES[self.notes % NOTES.len()]);
                self.notes += 1;
            }
            // One blossom a step: they open one after the other.
            break;
        }
    }

    /// Step `step` of blossom `index`: the twig and the heart, then the blossom ever more open.
    fn open_step(&mut self, index: usize, step: u8) {
        let ((x, y), _) = blossom(index);
        if step == 1 {
            let (line, thickness) = branch(x);
            let edge = if y < line { line - thickness / 2 - 1 } else { line + thickness / 2 + 1 };
            for twig in edge.min(y)..=edge.max(y) {
                self.put(x, twig, FADED);
            }
            self.put(x, y, HEART);
            return;
        }
        let half = i32::try_from(BLOOM_SIZE / 2).unwrap_or(0);
        let stage = BLOOM[usize::from(step - 2).min(BLOOM.len() - 1)];
        for (row, dy) in stage.iter().zip(-half..) {
            for (&pixel, dx) in row.iter().zip(-half..) {
                let colour = match pixel {
                    b'b' => BLOSSOM,
                    b'l' => LIGHT,
                    b'h' => HEART,
                    _ => continue,
                };
                self.put(x + dx, y + dy, colour);
            }
        }
    }

    /// A new petal, `late` fields from coming in at the top right.
    fn new_drift(&mut self, late: i32) -> Drift {
        self.random = self.random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let spread = i32::try_from(self.random >> 24).unwrap_or(0);
        Drift { x: (150 + spread) * 16, y: (-6 - late / 2) * 16, phase: spread * 4, ..Drift::default() }
    }

    /// The petals move: each rubs out the pixels it drew and draws itself where it is now, only on
    /// the paper.
    fn drift(&mut self) {
        for index in 0..DRIFTS {
            let mut drift = self.drifts[index];
            for &(x, y) in &drift.drawn[..drift.count] {
                if self.get(x, y) == PETAL {
                    self.put(x, y, PAPER);
                }
            }
            drift.count = 0;
            drift.phase += 7;
            drift.x -= 6 + crate::motion::sine(drift.phase) * 10 / 16_384;
            drift.y += 9;
            let (x, y) = (drift.x / 16, drift.y / 16);
            if y > i32::try_from(HEIGHT).unwrap_or(256) + 4 || x < -4 {
                self.drifts[index] = self.new_drift(0);
                continue;
            }
            let shape = if (drift.phase / 64) % 2 == 0 {
                [(0, 0), (1, 0), (1, 1), (2, 1)]
            } else {
                [(1, 0), (0, 1), (1, 1), (2, 0)]
            };
            for (dx, dy) in shape {
                if self.get(x + dx, y + dy) == PAPER {
                    self.put(x + dx, y + dy, PETAL);
                    drift.drawn[drift.count] = (x + dx, y + dy);
                    drift.count += 1;
                }
            }
            self.drifts[index] = drift;
        }
    }

    /// Says the time left, `seconds`, centred below the branch; nothing if it cannot be told yet.
    fn say(&mut self, seconds: Option<u32>) {
        self.seconds = seconds;
        // The line is made in memory, then written a byte at a time into the three planes, in
        // one go: pixel by pixel it took tens of milliseconds on the 68020, while the game paints,
        // and a frame could show half a word. Only words and petals are there.
        let mut mask = [[0_u8; SAY_BYTES]; SLOT_HEIGHT];
        if let Some(seconds) = seconds {
            let mut line = [0; 20];
            let text = words(seconds, &mut line);
            let (letters, advances) = &LETTERS;
            let slot = |character: u8| ALPHABET.iter().position(|&known| known == character);
            let width: usize = text
                .iter()
                .filter_map(|&character| slot(character))
                .map(|at| usize::from(advances[at]))
                .sum();
            let mut pen = (WIDTH * 16 / 2).saturating_sub(width / 2);
            for &character in text {
                let Some(at) = slot(character) else {
                    continue;
                };
                let left = ((pen + 8) / 16).saturating_sub(3);
                for (y, row) in mask.iter_mut().enumerate() {
                    for x in 0..SLOT {
                        let column = (left + x).wrapping_sub(SAY_LEFT);
                        if letters.tone(at * SLOT + x, y) != super::NOTHING && column < SAY_BYTES * 8 {
                            row[column / 8] |= 0x80 >> (column % 8);
                        }
                    }
                }
                pen += usize::from(advances[at]);
            }
        }
        let top = usize::try_from(WORDS_TOP).unwrap_or(0);
        for (y, row) in mask.iter().enumerate() {
            for (index, &plane) in self.planes.iter().enumerate() {
                let ink = FADED >> index & 1 == 1;
                for (byte, &bits) in row.iter().enumerate() {
                    // SAFETY: inside the plane, which is the screen's.
                    unsafe {
                        plane.add((top + y) * self.row_bytes + SAY_LEFT / 8 + byte).write_volatile(if ink {
                            bits
                        } else {
                            0
                        });
                    }
                }
            }
        }
    }

    /// The work is done: the card fades to the paper, from which the game's colours come, as it
    /// is: finishing the branch first would only make the change longer.
    pub fn finish(&mut self) {
        crate::sys::debug::print(
            b"card: painted in %ld fields, shown for %ld\n\0",
            &[
                self.estimate.fields.saturating_sub(self.estimate.painting_from.unwrap_or(0)),
                self.estimate.fields,
            ],
        );
        for level in (0..FADE_FIELDS).rev() {
            self.gfx.wait_tof();
            self.drift();
            if let Some(chime) = &mut self.chime {
                chime.fade();
            }
            self.light(level * 16 / FADE_FIELDS);
        }
    }

    /// The card's colours at `level` sixteenths, the rest towards the paper.
    fn light(&self, level: u32) {
        let mut table = [0_u32; TABLE];
        load_table(&mut table, &self.colours, self.colours[usize::from(PAPER)], level);
        // SAFETY: the screen is open and the table ends with a zero.
        unsafe { self.gfx.load_rgb32(self.screen.add(offsets::SCREEN_VIEW_PORT), table.as_ptr()) };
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

/// The words of a `LoadRGB32` table: the card's 8 colours, then the pointer's 3, 17 to 19, and the
/// end.
const TABLE: usize = 1 + 8 * 3 + 1 + 3 * 3 + 1;

/// The `LoadRGB32` table of `colours` at `level` sixteenths, the rest towards `paper`; the
/// pointer's colours are the paper, so that it cannot be seen before the window hides it.
fn load_table(table: &mut [u32; TABLE], colours: &[Rgb; 8], paper: Rgb, level: u32) {
    let light = super::Veil::new(paper, level);
    table[0] = 8 << 16;
    for (slots, colour) in table[1..25].as_chunks_mut::<3>().0.iter_mut().zip(colours) {
        for (slot, &byte) in slots.iter_mut().zip(&light.apply(*colour)) {
            *slot = u32::from(byte) * 0x0101_0101;
        }
    }
    // From colour 17, 0x11.
    table[25] = 3 << 16 | 0x11;
    for (slot, &byte) in table[26..35].iter_mut().zip(paper.iter().cycle()) {
        *slot = u32::from(byte) * 0x0101_0101;
    }
    table[TABLE - 1] = 0;
}

impl Drop for Card {
    fn drop(&mut self) {
        // The note first: the channel goes back before the game takes Paula.
        self.chime = None;
        self.close_screen();
        if !self.pointer.is_null() {
            // SAFETY: ours, from `open_screen`, no longer the pointer of a window.
            unsafe { exec::free_mem(self.pointer, POINTER_BYTES) };
        }
    }
}
