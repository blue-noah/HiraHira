//! The living colours (ADR 0037): the painting breathes. A very faint wave of light, ±3 %, runs
//! down the bands like the shadow of a cloud passing, by changing the values of the painting's
//! colours that the copper already reloads band by band ([`crate::copper`]): no instruction is
//! added, and the converter does not change.
//!
//! **The wave.** Each of the [`SETS`] colour sets has its own light, a level from 0 to
//! [`LEVELS`] − 1 around [`MIDDLE`], the colours as the converter made them: one level is 1/256
//! of each channel, so a step changes a channel by one unit of 8 bits at most, and the wave never
//! shows a step. The light of set k at field t is a sine, `WAVE[t / 2 − 8 k]` ([`level`]): a
//! period of 512 fields, 10.24 s, and a wavelength of 32 sets, two screens, so that two
//! neighbouring sets, which share a band, never differ by more than two levels (0.8 %). The
//! phase comes from the vertical blanks counted, never from the game's loop: a skipped field
//! neither slows the wave nor makes it jump.
//!
//! **The season** colours the light ([`TINTS`]): in summer and in autumn red swings more than blue,
//! so the light warms as it grows and the shade cools; in winter the other way round.
//!
//! **The gleam.** When a rare blossom is gathered (ADR 0042) a light crosses the painting once, from
//! the top to the bottom, like the sun between two clouds ([`gleam_level`]): each set rises from its
//! level to the last of the [`GLEAMS`] above the wave's, [`COARSE`] times as far apart, and comes back.
//!
//! **The table.** All the heavy work is done at the season change ([`Breath::prepare_set`]): for
//! every set, every level and every colour, the two words the copper writes (`0RGB` of the high
//! and of the low bits, [`crate::copper::split`]). In play a set that changes level costs its 32
//! words read and, of those that change, about 14, each written into both copper lists; a field
//! changes at most [`BUDGET`] sets, one level at a time ([`Breath::step`]). At each step of the
//! wave only the sets it moves are looked at ([`CHANGES`]), about two: a field with nothing left
//! to do costs nothing.
//! On the Amiga the table has memory of its own only while the game plays: it is allocated once
//! the loader has closed and freed before it opens again, when Chip RAM is short.
//!
//! **The water** ([`crate::water`]) ripples on its own: the table has its colours the same at every
//! level, so the wave never writes them, and each set with water in it takes a step in its turn.
//!
//! **Who writes.** The game's loop, as it starts waiting for the vertical blank, serves the field
//! that comes next, in time it would otherwise spend waiting ([`ahead`]): on the stock A1200 the
//! first accesses to the chips seem to wait for the blitter, and that time must not be taken from
//! the drawing. The vertical blank interrupt, the one that drives Paula (our level 3 on the bare
//! machine, an exec server with the system), counts the fields, and serves them itself only when
//! the loop has not done it for [`BEHIND`] fields. When the game skips fields the wave falls
//! behind, still a level at a time, and catches up when the loop has time again: it slows down,
//! and never jumps.
//!
//! **Without tearing.** A colour is two words, and the copper reads the set's words once a field,
//! at the start of its band ([`reload_rows`]): a set is written only while the beam is not near
//! those rows ([`safe`]), otherwise it waits for the next field. Right after the blank the beam is
//! above the screen, and everything is safe. The game rewrites a whole list only at the season
//! change, for the fades, and when the system remakes its own: while it does, the interrupt leaves
//! the lists alone ([`crate::display`]), and right after it the game puts back the words of the
//! living colours into that list. During a fade the wave stands still: the game computes the
//! colours from the table at the levels shown, through the fade's veil, so that the fade always
//! multiplies the animated value, and the wave starts again only once the list at full light is on
//! screen.

use hirahira_garden::Rgb;

use crate::water::{self, Water};

use crate::copper::{self, BAND_ROWS, Colour, GROUP, Program, SETS};

/// The light levels of a set: the wave's, then those of the gleam alone.
pub const LEVELS: usize = 17 + GLEAMS;
/// The levels above the wave's, and how many of the wave's each is worth.
pub const GLEAMS: usize = 8;
pub const COARSE: u32 = 3;
/// The level of the colours as they are.
pub const MIDDLE: u8 = 8;
/// The sets the vertical blank changes, at most, in a field.
pub const BUDGET: usize = 2;
/// The same while a light crosses the painting.
pub const GLEAM_BUDGET: usize = 3;
/// The fields between a set and the next as the light crosses, and those in which it rises over a set.
const GLEAM_STEP: u32 = 12;
const GLEAM_RISE: u32 = 64;
/// The fields it takes to cross them all.
#[allow(clippy::cast_possible_truncation, reason = "17 sets")]
pub const GLEAM: u32 = GLEAM_STEP * (SETS as u32 - 1) + 2 * GLEAM_RISE;

/// The level of set `set` when the wave wants `wave` and a light has been crossing for `age` fields:
/// from the wave's to the last, and back.
#[must_use]
#[allow(clippy::cast_possible_truncation, reason = "at most the levels, and 17 sets")]
pub const fn gleam_level(set: usize, age: u32, wave: u8) -> u8 {
    let since = age.saturating_sub(GLEAM_STEP * set as u32);
    let left = (2 * GLEAM_RISE).saturating_sub(since);
    let risen = if since < left { since } else { left };
    wave + (risen * (LEVELS as u32 - 1 - wave as u32) / GLEAM_RISE) as u8
}

/// Every how many fields the wave moves on by a step, as a shift: 2, a period of 512 fields.
pub const SPEED: u32 = 1;
/// The steps of the wave between two neighbouring sets: a wavelength of 32 sets.
pub const SPREAD: u8 = 8;

/// How much each channel swings, in sixteenths, season by season: spring, summer, autumn, winter.
pub const TINTS: [[u8; 3]; 4] = [[16, 15, 13], [16, 13, 9], [16, 12, 9], [11, 13, 16]];

/// The wave, a period of 256 steps: the light, from −8 to 8 levels around the middle. A sine by
/// Bhaskara's formula, `16 x (π − x) / (5 π² − 4 x (π − x))`, in integers, made when the game is
/// compiled: within 0.2 % of the sine, below half a level.
pub const WAVE: [i8; 256] = {
    let mut wave = [0; 256];
    let mut step = 0_u8;
    loop {
        let half = (step % 128) as i32;
        let product = half * (128 - half);
        let numerator = 16 * product * MIDDLE as i32;
        let denominator = 5 * 128 * 128 - 4 * product;
        let value = (numerator + denominator / 2) / denominator;
        #[allow(clippy::cast_possible_truncation, reason = "from −8 to 8")]
        {
            wave[step as usize] = if step < 128 { value as i8 } else { -value as i8 };
        }
        if step == u8::MAX {
            break wave;
        }
        step += 1;
    }
};

/// The sets whose level changes at each step of the wave, bit k for set k: at a new step only
/// those are looked at.
pub const CHANGES: [u32; 256] = {
    let mut changes = [0; 256];
    let mut step = 0_u8;
    loop {
        let mut set = 0;
        while set < SETS {
            #[allow(clippy::cast_possible_truncation, reason = "17 sets")]
            let at = step.wrapping_sub((set as u8).wrapping_mul(SPREAD));
            if WAVE[at as usize] != WAVE[at.wrapping_sub(1) as usize] {
                changes[step as usize] |= 1 << set;
            }
            set += 1;
        }
        if step == u8::MAX {
            break changes;
        }
        step += 1;
    }
};

/// The level set `set` should have at field `field`.
#[must_use]
pub const fn level(set: usize, field: u32) -> u8 {
    #[allow(clippy::cast_possible_truncation, reason = "the step in the period of 256")]
    let step = ((field >> SPEED) as u8).wrapping_sub((set as u8).wrapping_mul(SPREAD));
    MIDDLE.wrapping_add_signed(WAVE[step as usize])
}

/// The field rows in which the copper reads the words of set `set`, from the first to the last:
/// sets 0 and 1 at the top of the list, in its first rows, the others at the start of the band
/// in which they are loaded, in its first two rows and the wait of the pair's slot in the third.
#[must_use]
pub const fn reload_rows(set: usize) -> (u16, u16) {
    if set < 2 {
        (0, 8)
    } else {
        #[allow(clippy::cast_possible_truncation, reason = "512 frame rows")]
        let row = ((set - 1) * BAND_ROWS / 2) as u16;
        (row, row + 3)
    }
}

/// The beam lines before the rows of a set from which writing it is no longer safe: the time to
/// write a set, about a line on the stock A1200, with room to spare.
pub const AHEAD: u16 = 4;

/// True if the words of set `set` can be written with the beam on line `beam`, the screen starting
/// at beam line `top`: the copper is neither reading them nor about to.
#[must_use]
pub const fn safe(set: usize, beam: u16, top: u16) -> bool {
    let (first, last) = reload_rows(set);
    beam + AHEAD < top + first || beam > top + last
}

/// The two words of a colour, `0RGB` of the high and of the low bits, in one long.
#[must_use]
pub const fn pack(rgb: Rgb) -> u32 {
    let (high, low) = copper::split(rgb);
    (high as u32) << 16 | low as u32
}

/// The colour of two words made by [`pack`].
#[must_use]
pub const fn unpack(words: u32) -> Rgb {
    [nibbles(words, 8), nibbles(words, 4), nibbles(words, 0)]
}

/// The channel at `shift` of two words made by [`pack`]: its high nibble, then its low one.
const fn nibbles(words: u32, shift: u32) -> u8 {
    #[allow(clippy::cast_possible_truncation, reason = "eight bits")]
    let channel = (((words >> (16 + shift)) & 15) << 4 | ((words >> shift) & 15)) as u8;
    channel
}

/// The breathing light of the painting: the table of the levels, where the words sit in the copper
/// lists, and the level each set shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Breath {
    /// For each set, level and colour, the two words: [`pack`].
    table: [[[u32; GROUP]; LEVELS]; SETS],
    /// For each set and colour, the words of the real lists with its high and its low bits.
    places: Places,
    /// The level each set shows in the lists.
    shown: [u8; SETS],
    /// The first set looked at by the next [`Breath::step`]: none waits behind the others.
    cursor: usize,
    /// The step of the wave, `field >> SPEED`, of the last [`Breath::step`], and the sets that
    /// are not at its level yet, bit k for set k: the others are.
    phase: u32,
    pending: u32,
    /// The field at which a light started crossing the painting, if one is.
    gleam: Option<u32>,
    /// The colours of the water.
    water: Water,
    /// True once the table and the places are there.
    ready: bool,
    placed: bool,
}

/// Where the copper list has the two words of a colour, the high bits and the low ones, counted in
/// words from the list's start: below 32 768, for the assembler's indexes.
pub type Place = [u16; 2];

/// A set that moves from one level to the next: its colours before and after, and their places.
#[derive(Clone, Copy, Debug)]
pub struct Change<'a> {
    pub old: &'a [u32; GROUP],
    pub new: &'a [u32; GROUP],
    pub places: &'a [Place; GROUP],
}

impl Change<'_> {
    /// The words that change, position and value, to `emit`: for each colour the high bits, then
    /// the low ones, only those that differ from the level before, about half. On the Amiga
    /// `hirahira_living_set` in `call.s` does the same, in a loop that fits the 68020's cache.
    pub fn words(&self, mut emit: impl FnMut(usize, u16)) {
        for ((&[high, low], &old), &new) in self.places.iter().zip(self.old).zip(self.new) {
            let changed = old ^ new;
            #[allow(clippy::cast_possible_truncation, reason = "the two halves")]
            {
                if changed >> 16 != 0 {
                    emit(usize::from(high), (new >> 16) as u16);
                }
                if changed & 0xFFFF != 0 {
                    emit(usize::from(low), new as u16);
                }
            }
        }
    }
}

/// For each set and colour, where the lists have its words.
pub type Places = [[Place; GROUP]; SETS];

/// The words of the painting's colours in the real lists of `program`, with the screen starting at
/// beam line `top`; none if one of them is missing, or past the first 32 768 words.
#[optimize(size)]
pub fn places(program: &mut Program, top: u16) -> Option<Places> {
    let mut places = [[[0; 2]; GROUP]; SETS];
    for (set, places) in places.iter_mut().enumerate() {
        for (index, place) in places.iter_mut().enumerate() {
            let (high, low) = program.value_words(top, Colour::Painting { set, index })?;
            let (high, low) = (u16::try_from(high).ok()?, u16::try_from(low).ok()?);
            if high >= 0x8000 || low >= 0x8000 {
                return None;
            }
            *place = [high, low];
        }
    }
    Some(places)
}

/// What a [`Breath::step`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// The sets written.
    pub written: usize,
    /// The sets that wanted a new level but were left for the next field, because the copper was
    /// about to read them.
    pub deferred: usize,
}

impl Breath {
    /// Nothing ready, all zeros: on the Amiga the static that holds it, with its 27 KB table, goes
    /// into the BSS hunk and not into the executable. The levels mean something only from
    /// [`Breath::start`].
    #[allow(clippy::large_stack_arrays, reason = "a constant, which lives in a static on the Amiga")]
    pub const EMPTY: Self = Self {
        table: [[[0; GROUP]; LEVELS]; SETS],
        places: [[[0; 2]; GROUP]; SETS],
        shown: [0; SETS],
        cursor: 0,
        phase: 0,
        pending: 0,
        gleam: None,
        water: Water::NONE,
        ready: false,
        placed: false,
    };

    /// The words of the painting's colours in the real lists of `program`, with the screen
    /// starting at beam line `top` ([`places`]).
    pub fn place(&mut self, program: &mut Program, top: u16) {
        self.set_places(places(program, top).as_ref());
    }

    /// The words of the painting's colours in the real lists, if they are known.
    pub fn set_places(&mut self, places: Option<&Places>) {
        if let Some(places) = places {
            self.places = *places;
        }
        self.placed = places.is_some();
    }

    /// The table of set `set`, with the painting's colours `colours` and the season's `tint`: for
    /// every level a channel is `value · (4096 + (level − 8) · tint) / 4096`, rounded, at most 255; the
    /// levels of the gleam count [`COARSE`] each.
    /// Two multiplications per channel, the rest additions: on the stock A1200 the 17 sets take
    /// a few fields, at the season change. The table is ready after the last set.
    #[optimize(size)]
    pub fn prepare_set(&mut self, set: usize, colours: &[Rgb; GROUP], tint: [u8; 3]) {
        let Some(table) = self.table.get_mut(set) else {
            return;
        };
        for (index, rgb) in colours.iter().enumerate() {
            // For each channel the value at the lowest level, in 4096ths with the half for the
            // rounding, and what a level adds.
            let mut sums = [0_u32; 3];
            let mut steps = [0_u32; 3];
            for channel in 0..3 {
                let value = u32::from(rgb[channel]);
                let swing = u32::from(tint[channel]);
                sums[channel] = value * (4096 - u32::from(MIDDLE) * swing) + 2048;
                steps[channel] = value * swing;
            }
            for (at, levels) in table.iter_mut().enumerate() {
                let rgb = sums.map(|sum| u8::try_from((sum >> 12).min(255)).unwrap_or(u8::MAX));
                levels[index] = pack(rgb);
                let coarse = if at >= LEVELS - 1 - GLEAMS { COARSE } else { 1 };
                for (sum, step) in sums.iter_mut().zip(steps) {
                    *sum += step * coarse;
                }
            }
        }
        self.water.prepare(set, colours);
        let wet = self.water.mask(set);
        for index in (0..GROUP).filter(|index| wet >> index & 1 == 1) {
            let still = table[water::LEVEL][index];
            for levels in table.iter_mut() {
                levels[index] = still;
            }
        }
        self.ready = set + 1 == SETS;
    }

    /// The table is not ready: the painting is changing, to that of season `season`.
    pub fn forget(&mut self, season: usize) {
        self.ready = false;
        self.water.fill(season);
    }

    /// True once the table and the places are there.
    #[must_use]
    pub const fn ready(&self) -> bool {
        self.ready && self.placed
    }

    /// Every set at the level of field `field`, without writing anything: for a new table, before
    /// the game computes its colours from it.
    #[optimize(size)]
    pub fn start(&mut self, field: u32) {
        self.phase = field >> SPEED;
        self.pending = 0;
        self.gleam = None;
        for (set, shown) in self.shown.iter_mut().enumerate() {
            *shown = level(set, field);
        }
    }

    /// A light starts crossing the painting at field `field`, if none is.
    pub fn gleam(&mut self, field: u32) {
        self.gleam = self.gleam.or(Some(field));
    }

    /// The level set `set` should have at field `field`: the wave's, with the gleam over it.
    fn wanted(&self, set: usize, field: u32) -> u8 {
        let wave = level(set, field);
        self.gleam.map_or(wave, |start| gleam_level(set, field.wrapping_sub(start), wave))
    }

    /// The level set `set` shows.
    #[must_use]
    pub fn shown(&self, set: usize) -> u8 {
        self.shown.get(set).copied().unwrap_or(MIDDLE)
    }

    /// The colours of set `set` at the level shown, as the copper writes them, for the game's
    /// program and its fades: the same words as the interrupt writes ([`pack`]).
    #[must_use]
    pub fn words(&self, set: usize) -> Option<[u32; GROUP]> {
        let level = usize::from(*self.shown.get(set)?);
        self.table.get(set)?.get(level).copied()
    }

    /// A field of the wave at field `field`: each set that is not at its level moves one level
    /// towards it, at most [`BUDGET`] sets, and only those `safe` says the copper is not about to
    /// read. Each set that moves goes to `write`, which writes the words that change into both
    /// lists ([`Change::words`]). Small, for the 256 bytes of the 68020's cache: on the stock A1200
    /// the code is in Chip RAM.
    #[optimize(size)]
    pub fn step(
        &mut self,
        field: u32,
        mut safe: impl FnMut(usize) -> bool,
        mut write: impl FnMut(Change<'_>),
    ) -> Step {
        let mut done = Step::default();
        if !self.ready() {
            return done;
        }
        // At a new step of the wave, the sets it moves; after more than one, all those that differ.
        let phase = field >> SPEED;
        if phase != self.phase {
            #[allow(clippy::cast_possible_truncation, reason = "the step in the period of 256")]
            let moved = if phase == self.phase.wrapping_add(1) && self.gleam.is_none() {
                CHANGES[usize::from(phase as u8)]
            } else {
                (0..SETS)
                    .filter(|&set| self.wanted(set, field) != self.shown[set])
                    .fold(0, |bits, set| bits | 1 << set)
            };
            self.pending |= moved;
            self.phase = phase;
            // Over once every set is back to the wave: the sets that are not are still pending.
            if self.gleam.is_some_and(|start| field.wrapping_sub(start) > GLEAM) {
                self.gleam = None;
            }
        }
        let budget = if self.gleam.is_some() { GLEAM_BUDGET } else { BUDGET };
        let mut left = self.pending;
        let mut set = self.cursor;
        while left != 0 {
            let bit = 1 << set;
            if left & bit != 0 {
                left &= !bit;
                if done.written == budget {
                    break;
                }
                let (target, now) = (self.wanted(set, field), self.shown[set]);
                if target == now {
                    // The wave came back to it while it waited.
                    self.pending &= !bit;
                } else if safe(set) {
                    let next = if target > now { now + 1 } else { now - 1 };
                    let levels = &self.table[set];
                    write(Change {
                        old: &levels[usize::from(now).min(LEVELS - 1)],
                        new: &levels[usize::from(next).min(LEVELS - 1)],
                        places: &self.places[set],
                    });
                    self.shown[set] = next;
                    done.written += 1;
                    if next == target {
                        self.pending &= !bit;
                    }
                    // The next field starts from the set after: none waits behind the others.
                    self.cursor = if set + 1 == SETS { 0 } else { set + 1 };
                } else {
                    done.deferred += 1;
                }
            }
            set = if set + 1 == SETS { 0 } else { set + 1 };
        }
        done
    }

    /// The water at field `field`: the set whose turn it is takes a step of its ripple, if `safe` says
    /// the copper is not about to read it; its words go to `emit` with their places in the lists.
    #[optimize(size)]
    pub fn ripple(&mut self, field: u32, safe: impl FnOnce(usize) -> bool, mut emit: impl FnMut(usize, u16)) {
        if !self.ready() {
            return;
        }
        if let Some((pool, set)) = self.water.turn(field).filter(|&(_, set)| safe(set)) {
            let places = &self.places[set];
            self.water.step(pool, field, |colour, words| put(places[colour], words, &mut emit));
        }
    }

    /// All the sets at the level shown, to `emit`: for a list the game has just rewritten.
    #[optimize(size)]
    pub fn restore(&self, mut emit: impl FnMut(usize, u16)) {
        if !self.ready() {
            return;
        }
        for set in 0..SETS {
            self.write(set, self.shown[set], &mut emit);
        }
    }

    fn write(&self, set: usize, level: u8, emit: &mut impl FnMut(usize, u16)) {
        let words = &self.table[set][usize::from(level).min(LEVELS - 1)];
        for (&place, &both) in self.places[set].iter().zip(words) {
            put(place, both, emit);
        }
        if let Some(pool) = self.water.pool_in(set) {
            self.water.show(pool, |colour, words| put(self.places[set][colour], words, emit));
        }
    }
}

/// The two words of a colour, `both`, to `emit` with their place in the lists.
#[allow(clippy::cast_possible_truncation, reason = "the two halves")]
fn put([high, low]: Place, both: u32, emit: &mut impl FnMut(usize, u16)) {
    emit(usize::from(high), (both >> 16) as u16);
    emit(usize::from(low), both as u16);
}

impl Default for Breath {
    fn default() -> Self {
        Self::EMPTY
    }
}

#[cfg(target_arch = "m68k")]
pub use machine::*;

/// The part that runs on the Amiga: the state shared with the vertical blank, the exec server and
/// the writes into the copper lists.
#[cfg(target_arch = "m68k")]
mod machine {
    use crate::chipset::beam;
    use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};

    use super::{Breath, Places, Rgb, TINTS};
    use crate::copper::{GROUP, Program, SETS};
    use crate::formats::Painting;
    use crate::memory::{Memory, Owned};
    use crate::sys::exec;

    unsafe extern "C" {
        /// The exec server, in `call.s`: [`hirahira_living_blank`], and zero for exec.
        fn hirahira_living_server();
        /// [`super::Change::words`] written into both lists, in `call.s`.
        fn hirahira_living_set(
            old: *const u32,
            new: *const u32,
            places: *const u16,
            list0: *mut u16,
            list1: *mut u16,
        );
    }

    /// What the game and the interrupt share. `call.s` reads the fields up to `busy`, at the
    /// offsets checked below.
    #[repr(C)]
    struct Shared {
        /// The vertical blanks counted, and the field last served: by the loop the one that comes
        /// next, by the interrupt the one now.
        fields: u32,
        served: u32,
        /// The wave runs: the table is ready, the lists are there, no fade.
        on: bool,
        /// The game is writing a whole list, or serving a field: the interrupt leaves them alone.
        busy: bool,
        /// [`hirahira_living_field`], from [`prepare`]: the interrupt is in the first part of the
        /// program, which so does not carry the wave (ADR 0045).
        field: Option<extern "C" fn()>,
        /// The two copper lists, in Chip RAM, and the beam line of the screen's first row.
        lists: [u32; 2],
        top: u16,
        /// The measures, for the interrupt and for the loop: the fields served, and the time of the
        /// field of the wave in colour clocks, in all and at most; the sets written and left for
        /// later.
        served_by: [u32; 2],
        clocks: [u32; 2],
        most: [u32; 2],
        written: u32,
        deferred: u32,
        /// The words of the painting's colours in the lists, if known.
        places: Option<Places>,
        /// The table and the levels, in memory of their own from [`prepare`] to [`release`]:
        /// not while the loader is open, when Chip RAM is short on the stock A1200.
        breath: Option<Owned<Breath>>,
    }

    const _: () = {
        use core::mem::offset_of;
        assert!(offset_of!(Shared, fields) == 0);
        assert!(offset_of!(Shared, served) == 4);
        assert!(offset_of!(Shared, on) == 8);
        assert!(offset_of!(Shared, busy) == 9);
        assert!(offset_of!(Shared, field) == 10);
    };

    #[unsafe(export_name = "hirahira_living")]
    static mut SHARED: Shared = Shared {
        fields: 0,
        served: 0,
        on: false,
        busy: false,
        field: None,
        lists: [0; 2],
        top: 0,
        served_by: [0; 2],
        clocks: [0; 2],
        most: [0; 2],
        written: 0,
        deferred: 0,
        places: None,
        breath: None,
    };

    /// The shared state, through an address register, as in [`crate::paula`].
    fn shared() -> *mut Shared {
        core::hint::black_box(&raw mut SHARED)
    }

    /// exec's `Interrupt`, as in [`crate::paula`].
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
        kind: 2,
        // With the sound's, after the system's servers.
        priority: -60,
        name: c"HiraHira colours".as_ptr().cast(),
        data: 0,
        code: hirahira_living_server,
    };

    /// The colour clocks of a PAL line.
    const LINE: u32 = 227;

    /// The colour clocks since the start of the field, from the beam.
    fn clock() -> u32 {
        let (line, at) = beam();
        u32::from(line) * LINE + u32::from(at)
    }

    /// Field `field` of the wave, by the interrupt (`by` 0) or by the loop (1).
    ///
    /// # Safety
    ///
    /// `shared` is [`SHARED`]; the interrupt and the loop do not run it at the same time: the
    /// loop holds the lists ([`hold`]) while it does.
    unsafe fn serve(shared: *mut Shared, by: usize, fields: u32, start: u32) {
        // SAFETY: as the caller guarantees; the lists are in Chip RAM while `on`.
        unsafe {
            let top = (*shared).top;
            let lists = (*shared).lists.map(|list| list as *mut u16);
            let Some(breath) = &mut (*shared).breath else {
                return;
            };
            let step = breath.step(
                fields,
                |set| super::safe(set, beam().0, top),
                |change| {
                    let places = change.places.as_ptr().cast::<u16>();
                    hirahira_living_set(change.old.as_ptr(), change.new.as_ptr(), places, lists[0], lists[1]);
                },
            );
            breath.ripple(
                fields,
                |set| super::safe(set, beam().0, top),
                |at, word| lists.iter().for_each(|list| list.add(at).write_volatile(word)),
            );
            write_volatile(addr_of_mut!((*shared).served), fields);
            // The beam goes back to line 0 at the blank: a field is 312 or 313 lines.
            let end = clock();
            let clocks = if end >= start { end - start } else { end + 313 * LINE - start };
            (*shared).written += u32::try_from(step.written).unwrap_or(0);
            (*shared).deferred += u32::try_from(step.deferred).unwrap_or(0);
            let by = by & 1;
            (*shared).served_by[by] += 1;
            (*shared).clocks[by] = (*shared).clocks[by].wrapping_add(clocks);
            (*shared).most[by] = (*shared).most[by].max(clocks);
        }
    }

    /// The field of the wave from the vertical blank, when the game's loop has not served one for
    /// [`BEHIND`] fields: called by `hirahira_living_blank` in `call.s`.
    extern "C" fn hirahira_living_field() {
        let shared = shared();
        // SAFETY: in the interrupt the game's code does not run; while the game holds the lists,
        // writing them or serving a field itself, the interrupt leaves them alone.
        unsafe {
            if !read_volatile(addr_of!((*shared).busy)) && read_volatile(addr_of!((*shared).on)) {
                serve(shared, 0, read_volatile(addr_of!((*shared).fields)), clock());
            }
        }
    }

    /// The fields without the loop after which the interrupt serves them: `call.s` has the same.
    pub const BEHIND: u32 = 10;

    /// The last beam line at which the loop serves the next field: the work, and the blitter's
    /// own if the bus is taken, end before the blank, and the sprite chains after it are on time.
    const LATEST: u16 = 296;

    /// The next field of the wave from the game's loop, as it starts waiting for the vertical
    /// blank, in time it would spend waiting: the copper reads the sets ahead of the beam a field
    /// early, a level of 1/256 apart. If the loop arrives too late in the field, it leaves it.
    pub fn ahead() {
        let shared = shared();
        // SAFETY: our state; while the loop serves it holds the lists, and a vertical blank that
        // arrives meanwhile leaves them alone.
        unsafe {
            let next = read_volatile(addr_of!((*shared).fields)).wrapping_add(1);
            if !read_volatile(addr_of!((*shared).on)) || read_volatile(addr_of!((*shared).served)) == next {
                return;
            }
            let start = clock();
            if start >= u32::from(LATEST) * LINE {
                return;
            }
            write_volatile(addr_of_mut!((*shared).busy), true);
            serve(shared, 1, next, start);
            write_volatile(addr_of_mut!((*shared).busy), false);
        }
    }

    /// The copper lists to animate, with the screen starting at beam line `top`, and the words of
    /// the painting's colours in them, from `program`; the exec server on the vertical blank
    /// counts the fields from now. The wave starts only with [`run`].
    #[optimize(size)]
    pub fn attach(lists: [*mut u16; 2], top: u16, program: &mut Program) {
        let shared = shared();
        // SAFETY: our state, before the server exists; the server stays until [`detach`].
        unsafe {
            (*shared).on = false;
            (*shared).lists = lists.map(|list| list as u32);
            (*shared).top = top;
            (*shared).places = super::places(program, top);
            crate::paula::add_int_server(core::hint::black_box(&raw mut SERVER).cast());
        }
    }

    /// No more writes into the lists, the server removed and the table freed: before the lists are
    /// freed.
    #[optimize(size)]
    pub fn detach() {
        let shared = shared();
        // SAFETY: our state; once `on` is off neither the interrupt nor the loop writes.
        unsafe {
            write_volatile(addr_of_mut!((*shared).on), false);
            if (*shared).lists[0] != 0 {
                crate::paula::rem_int_server(core::hint::black_box(&raw mut SERVER).cast());
                (*shared).lists = [0; 2];
            }
        }
        release();
    }

    /// The wave runs if `on` and the table is ready: off before a fade's first list is written,
    /// on again once the list at full light is on screen.
    pub fn run(on: bool) {
        let shared = shared();
        // SAFETY: our state; a byte, read by the interrupt.
        unsafe {
            let ready = (*shared).breath.as_ref().is_some_and(|breath| breath.ready());
            let on = on && (*shared).lists[0] != 0 && ready;
            write_volatile(addr_of_mut!((*shared).on), on);
        }
    }

    /// A light crosses the painting, if the wave runs: a rare blossom has been gathered.
    #[optimize(size)]
    pub fn gleam() {
        let shared = shared();
        // SAFETY: our state; while it is held the interrupt does not read the levels.
        unsafe {
            write_volatile(addr_of_mut!((*shared).busy), true);
            if let Some(breath) = &mut (*shared).breath {
                breath.gleam(read_volatile(addr_of!((*shared).fields)));
            }
            write_volatile(addr_of_mut!((*shared).busy), false);
        }
    }

    /// The game is writing a whole list (`true`), or has finished (`false`).
    pub fn hold(busy: bool) {
        // SAFETY: a byte of our state; the interrupt only reads it.
        unsafe { write_volatile(addr_of_mut!((*shared()).busy), busy) };
    }

    /// The words of the living colours at the levels shown into the list at `list`, which the game
    /// has just rewritten, while it holds them ([`hold`]); nothing if the wave is not running.
    #[optimize(size)]
    pub(crate) fn restore(list: *mut u16) {
        let shared = shared();
        // SAFETY: our state; the list is one of ours, in Chip RAM; the interrupt does not write
        // while the game holds the lists.
        unsafe {
            if !read_volatile(addr_of!((*shared).on)) {
                return;
            }
            if let Some(breath) = &(*shared).breath {
                breath.restore(|at, value| list.add(at).write_volatile(value));
            }
        }
    }

    /// The table of the painting `painting` of season `season`, in memory of its own if there is
    /// enough, and every set at the level of the field now: after the loader has closed. The wave
    /// stops until [`run`]; without the memory it does not run, and the painting stays still.
    #[optimize(size)]
    pub fn prepare(painting: &Painting, season: usize) {
        let shared = shared();
        // SAFETY: our state; with `on` off the interrupt does not touch the table. The memory is
        // cleared, and a Breath of zeros is `Breath::EMPTY`: nothing ready.
        unsafe {
            write_volatile(addr_of_mut!((*shared).on), false);
            (*shared).field = Some(hirahira_living_field);
            if (*shared).breath.is_none() {
                let memory = Memory::if_free(size_of::<Breath>(), exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
                (*shared).breath = memory.map(|memory| Owned::new(memory));
            }
            let Some(breath) = &mut (*shared).breath else {
                return;
            };
            breath.set_places((*shared).places.as_ref());
            breath.forget(season);
            let tint = TINTS[season % TINTS.len()];
            for set in 0..SETS {
                let colours: [Rgb; GROUP] = core::array::from_fn(|index| painting.colour(set, index));
                breath.prepare_set(set, &colours, tint);
            }
            breath.start(read_volatile(addr_of!((*shared).fields)));
        }
    }

    /// No more table: the wave stops and its memory goes back, before the loader opens. The game
    /// computes the painting's colours as they are until the next [`prepare`].
    #[optimize(size)]
    pub fn release() {
        let shared = shared();
        // SAFETY: our state; with `on` off neither the interrupt nor the loop reads the table, and
        // the interrupt is not in the middle of a field: it does not let the game run until it
        // returns.
        unsafe {
            write_volatile(addr_of_mut!((*shared).on), false);
            (*shared).breath = None;
        }
    }

    /// The colours of set `set` as the wave shows them, as two words each ([`pack`]), for the
    /// game's program and its fades: a set at a time, which on the stock A1200 made the colours of
    /// a step of a fade about 40 % cheaper than looking for the table colour by colour, and as the
    /// table keeps them, which the assembler of the fades reads (`copper::Group::Packed`): turning
    /// them into components first cost a quarter of a field in each step.
    #[must_use]
    #[inline(never)]
    pub fn words(set: usize) -> Option<[u32; GROUP]> {
        let shared = shared();
        // SAFETY: our state; the levels change only when the wave runs, and then the game uses
        // this only while it holds the lists.
        unsafe { (*shared).breath.as_ref().filter(|breath| breath.ready())?.words(set) }
    }

    /// The measures: the fields counted; for the interrupt and for the loop the fields served and
    /// the time of their work, in all and at most, in colour clocks; the sets written and deferred.
    #[must_use]
    #[optimize(size)]
    pub fn measures() -> (u32, [[u32; 3]; 2], [u32; 2]) {
        let shared = shared();
        // SAFETY: our state, only read.
        unsafe {
            let by = |at: usize| [(*shared).served_by[at], (*shared).clocks[at], (*shared).most[at]];
            (
                read_volatile(addr_of!((*shared).fields)),
                [by(0), by(1)],
                [(*shared).written, (*shared).deferred],
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copper::{Channel, LIST_WORDS, raw};

    fn colours(seed: u8) -> [Rgb; GROUP] {
        core::array::from_fn(|index| {
            let index = u8::try_from(index).unwrap();
            [(index * 16).wrapping_add(seed), 255 - index * 15, index.wrapping_mul(37).wrapping_add(seed)]
        })
    }

    fn breath(program: &mut Program, tint: [u8; 3]) -> Box<Breath> {
        let mut breath = Box::new(Breath::EMPTY);
        breath.place(program, 44);
        for set in 0..SETS {
            assert!(!breath.ready());
            breath.prepare_set(set, &colours(u8::try_from(set).unwrap()), tint);
        }
        assert!(breath.ready());
        breath
    }

    fn program() -> Program {
        Program::new(&[Channel { number: 2, chain: 0x0001_0000, control: (1, 2) }])
    }

    #[test]
    fn the_changes_of_a_step_are_the_sets_whose_level_moves() {
        for step in 0..512_u32 {
            let field = step << SPEED;
            let moved = (0..SETS)
                .filter(|&set| level(set, field) != level(set, field.wrapping_sub(1 << SPEED)))
                .fold(0, |bits, set| bits | 1 << set);
            assert_eq!(CHANGES[(step % 256) as usize], moved, "step {step}");
        }
        // About two sets a step: a field writes one on average.
        let all: u32 = CHANGES.iter().map(|bits| bits.count_ones()).sum();
        assert!((400..600).contains(&all), "{all}");
    }

    #[test]
    fn the_wave_is_a_sine_of_eight_levels_with_one_level_per_step_at_most() {
        assert_eq!((WAVE[0], WAVE[64], WAVE[128], WAVE[192]), (0, 8, 0, -8));
        for step in 0..256 {
            let (now, next) = (i32::from(WAVE[step]), i32::from(WAVE[(step + 1) % 256]));
            assert!((now - next).abs() <= 1, "step {step}");
            assert_eq!(WAVE[step], -WAVE[(step + 128) % 256], "the two halves");
            let exact = 8.0 * (f64::from(u8::try_from(step).unwrap()) * core::f64::consts::PI / 128.0).sin();
            assert!((f64::from(WAVE[step]) - exact).abs() <= 0.52, "step {step}: {exact}");
        }
        assert!((0..256).all(|step| usize::from(level(0, step * 2)) < LEVELS - GLEAMS));
    }

    #[test]
    fn the_light_runs_down_the_bands_and_neighbours_never_differ_by_more_than_two_levels() {
        for field in 0..1024 {
            for set in 0..SETS {
                let now = i32::from(level(set, field));
                assert!((now - i32::from(level(set, field + 1))).abs() <= 1, "a level per field at most");
                if set + 1 < SETS {
                    assert!((now - i32::from(level(set + 1, field))).abs() <= 2, "set {set}, field {field}");
                }
            }
        }
        // What the top set shows now, the set below shows 16 fields later: down the screen.
        for field in 0..512 {
            assert_eq!(level(3, field + 16), level(2, field));
        }
        // A period is 512 fields, 10.24 s.
        assert!((0..SETS).all(|set| level(set, 100) == level(set, 612)));
        assert!((0..SETS).any(|set| level(set, 100) != level(set, 356)));
    }

    #[test]
    fn the_middle_level_is_the_painting_and_each_level_moves_a_channel_by_one_at_most() {
        let mut program = program();
        let breath = breath(&mut program, [16, 16, 16]);
        for (set, table) in breath.table.iter().enumerate() {
            let base = colours(u8::try_from(set).unwrap());
            for (index, rgb) in base.iter().enumerate() {
                assert_eq!(table[usize::from(MIDDLE)][index], pack(*rgb));
                for level in 1..LEVELS - GLEAMS {
                    let (lower, upper) = (unpack(table[level - 1][index]), unpack(table[level][index]));
                    for channel in 0..3 {
                        assert!(upper[channel] >= lower[channel]);
                        assert!(upper[channel] - lower[channel] <= 1, "set {set} colour {index}");
                    }
                }
                // ±3.125 %, rounded.
                // Then the gleam's, to +12.5 %.
                for (level, factor) in [(LEVELS - 1 - GLEAMS, 4224), (LEVELS - 1, 4608)] {
                    let top = unpack(table[level][index]);
                    for channel in 0..3 {
                        let expected = (u32::from(rgb[channel]) * factor + 2048) >> 12;
                        assert_eq!(u32::from(top[channel]), expected.min(255));
                    }
                }
            }
        }
        assert_eq!(unpack(pack([0x12, 0xAB, 0xF0])), [0x12, 0xAB, 0xF0]);
    }

    #[test]
    fn the_season_tints_the_swing_of_each_channel() {
        let mut program = program();
        let summer = breath(&mut program, TINTS[1]);
        let winter = breath(&mut program, TINTS[3]);
        let grey = |breath: &Breath, level: usize| unpack(breath.table[5][level][8]);
        let mut breath = Breath::EMPTY;
        breath.prepare_set(5, &[[200, 200, 200]; GROUP], TINTS[1]);
        let warm = unpack(breath.table[5][LEVELS - 1 - GLEAMS][0]);
        assert!(warm[0] > warm[1] && warm[1] > warm[2] && warm[2] > 200, "{warm:?}");
        let shade = unpack(breath.table[5][0][0]);
        assert!(shade[0] < shade[2], "the summer shade is cooler: {shade:?}");
        breath.prepare_set(5, &[[200, 200, 200]; GROUP], TINTS[3]);
        let cold = unpack(breath.table[5][LEVELS - 1 - GLEAMS][0]);
        assert!(cold[2] > cold[0], "{cold:?}");
        assert_ne!(grey(&summer, 16), grey(&winter, 16));
        assert!(!breath.ready(), "only one set");
    }

    #[test]
    fn the_words_written_are_those_the_copper_reads_for_the_set() {
        let mut program = program();
        let mut breath = breath(&mut program, TINTS[0]);
        breath.start(0);
        // The program with the colours of the levels shown, as the game writes it.
        for set in 0..SETS {
            for index in 0..GROUP {
                program.set(Colour::Painting { set, index }, unpack(breath.words(set).unwrap()[index]));
            }
        }
        for top in [44, 20] {
            breath.place(&mut program, top);
            let mut list = vec![0_u16; LIST_WORDS];
            raw(&program, top, 0, |at, word| list[at] = word);
            let mut restored = list.clone();
            breath.restore(|at, word| restored[at] = word);
            assert_eq!(restored, list, "restoring changes nothing");
            // A set that moves: its words are those of the program with the new colours.
            let field = (0..2048).find(|&field| level(7, field) != breath.shown(7)).unwrap();
            let mut moved = list.clone();
            let mut written = Vec::new();
            let step = breath.step(
                field,
                |set| set == 7,
                |change| {
                    change.words(|at, word| {
                        moved[at] = word;
                        written.push(at);
                    });
                },
            );
            assert_eq!(step.written, 1);
            // Only the words that change, at least one and fewer than all.
            assert!((1..2 * GROUP).contains(&written.len()), "{}", written.len());
            for index in 0..GROUP {
                program.set(Colour::Painting { set: 7, index }, unpack(breath.words(7).unwrap()[index]));
            }
            raw(&program, top, 0, |at, word| list[at] = word);
            assert_eq!(moved, list, "screen at {top}");
            breath.start(0);
            for index in 0..GROUP {
                program.set(Colour::Painting { set: 7, index }, unpack(breath.words(7).unwrap()[index]));
            }
        }
    }

    #[test]
    fn a_field_moves_at_most_two_sets_by_one_level_and_skips_the_ones_the_copper_reads() {
        let mut program = program();
        let mut breath = breath(&mut program, TINTS[2]);
        breath.start(0);
        // Far in the period: every set wants another level.
        let field = 128;
        let wanting: Vec<usize> = (0..SETS).filter(|&set| level(set, field) != breath.shown(set)).collect();
        assert!(wanting.len() > SETS - 3, "{wanting:?}");
        assert!([0, 1, 2, 3, 4, 5].iter().all(|set| wanting.contains(set)));
        let before: Vec<u8> = (0..SETS).map(|set| breath.shown(set)).collect();
        let step = breath.step(field, |_| true, |_| {});
        assert_eq!(step, Step { written: BUDGET, deferred: 0 });
        let moved: Vec<usize> = (0..SETS).filter(|&set| breath.shown(set) != before[set]).collect();
        assert_eq!(moved.len(), BUDGET);
        assert!(moved.iter().all(|&set| breath.shown(set).abs_diff(before[set]) == 1));
        // The next field starts from the set after.
        let step = breath.step(field, |set| set != 2 && set != 3, |_| {});
        assert_eq!(step, Step { written: BUDGET, deferred: 2 });
        assert_eq!((breath.shown(2), breath.shown(3)), (before[2], before[3]));
        // Without a table nothing is written.
        let mut empty = Breath::EMPTY;
        let mut words = 0;
        assert_eq!(empty.step(field, |_| true, |_| words += 1), Step::default());
        empty.restore(|_, _| words += 1);
        assert_eq!(words, 0);
    }

    #[test]
    fn the_wave_keeps_up_at_fifty_hertz_and_comes_back_to_time_after_skipped_fields() {
        let mut program = program();
        let mut breath = breath(&mut program, TINTS[0]);
        breath.start(0);
        let mut most = 0;
        for field in 1..5120 {
            breath.step(field, |_| true, |_| {});
            for set in 0..SETS {
                most = most.max(level(set, field).abs_diff(breath.shown(set)));
            }
        }
        assert!(most <= 1, "behind by {most} levels");
        // The loop and the interrupt skip 40 fields: the wave catches up one level at a time.
        let mut field = 5120 + 40;
        let mut steps = 0;
        while (0..SETS).any(|set| level(set, field) != breath.shown(set)) {
            breath.step(field, |_| true, |_| {});
            field += 1;
            steps += 1;
            assert!(steps < 100);
        }
    }

    #[test]
    fn a_gleam_crosses_the_painting_once_from_the_top_and_leaves_the_wave_as_it_was() {
        let mut program = program();
        let mut breath = breath(&mut program, TINTS[0]);
        let mut plain = breath.clone();
        breath.start(0);
        plain.start(0);
        let top = u8::try_from(LEVELS - 1).unwrap();
        let mut highest = [(0, 0); SETS];
        for field in 1..1500 {
            if field == 300 || field == 400 {
                // A second one while it crosses changes nothing.
                breath.gleam(field);
            }
            let before: Vec<u8> = (0..SETS).map(|set| breath.shown(set)).collect();
            assert!(breath.step(field, |_| true, |_| {}).written <= GLEAM_BUDGET);
            plain.step(field, |_| true, |_| {});
            for set in 0..SETS {
                assert!(breath.shown(set).abs_diff(before[set]) <= 1, "no jump");
                if breath.shown(set) > highest[set].0 {
                    highest[set] = (breath.shown(set), field);
                }
            }
            if !(300..300 + GLEAM + 20).contains(&field) {
                assert!((0..SETS).all(|set| breath.shown(set).abs_diff(plain.shown(set)) <= 1), "{field}");
            }
        }
        assert!(highest.iter().all(|&(level, _)| level + 3 >= top), "{highest:?}");
        assert!(highest.windows(2).all(|pair| pair[0].1 < pair[1].1), "downwards: {highest:?}");
        assert!((0..SETS).all(|set| gleam_level(set, 0, 5) == 5 && gleam_level(set, GLEAM, 5) == 5));
    }

    #[test]
    fn once_every_set_is_at_its_level_the_fields_of_the_same_step_cost_nothing() {
        let mut program = program();
        let mut breath = breath(&mut program, TINTS[0]);
        breath.start(0);
        let field = 200;
        while breath.step(field, |_| true, |_| {}).written > 0 {}
        let mut words = 0;
        assert_eq!(breath.step(field, |_| true, |_| words += 1), Step::default());
        // The other field of the same step of the wave: nothing is even looked at.
        let mut looked = 0;
        assert_eq!(
            breath.step(
                field + 1,
                |_| {
                    looked += 1;
                    true
                },
                |_| words += 1
            ),
            Step::default()
        );
        assert_eq!((words, looked), (0, 0));
        // A set the copper is reading is not settled: the next field tries it again.
        let next = (field..field + 1024)
            .find(|&field| (0..SETS).any(|set| level(set, field) != breath.shown(set)))
            .unwrap();
        let wanting = (0..SETS).find(|&set| level(set, next) != breath.shown(set)).unwrap();
        let step = breath.step(next, |set| set != wanting, |_| {});
        assert!(step.deferred >= 1);
        assert!(breath.step(next, |_| true, |_| {}).written >= 1);
    }

    #[test]
    fn a_set_is_written_only_far_from_the_rows_where_the_copper_reads_it() {
        let top = 44;
        // Right after the vertical blank everything is safe.
        assert!((0..SETS).all(|set| safe(set, 10, top)));
        // On the top rows the first two sets are not, the others are.
        assert!(!safe(0, top, top) && !safe(1, top + 5, top) && safe(2, top + 5, top));
        // Set 5 is loaded at row 64: not from 4 lines before to 3 after.
        assert_eq!(reload_rows(5), (64, 67));
        assert!(safe(5, top + 59, top) && !safe(5, top + 60, top) && !safe(5, top + 67, top));
        assert!(safe(5, top + 68, top));
        assert_eq!(reload_rows(SETS - 1), (240, 243));
    }
}
