//! The game's copper list: the colours the system does not load and those that change down the
//! screen. It is a system `UCopList` ([`crate::display`]); here is the program, without calls, and
//! it is tested on the Mac.
//!
//! **The screen has 64 colours on 6 planes**, and the painting sees more of them: two groups of 16,
//! A in colours 32–47 and B in 48–63, which the copper reloads in turn every [`BAND_ROWS`] frame
//! rows (16 field rows). Each group lives for two bands, 64 rows, and each band sees 32 colours of
//! the painting: [`SETS`] sets of 16 colours in all. Set 0 lives only in the first band, in slot B;
//! set k ≥ 1 is loaded at the start of band k − 1, in slot A if k − 1 is even and in B if it is odd
//! ([`slot_of_set`]). In the first rows of a band the group being reloaded is not used: the
//! quantisation in `hirahira_assets` has already seen to that.
//!
//! **A 24-bit colour** is written in two goes, with `BPLCON3`: the bank of 32 colours and `LOCT` at
//! zero for the four high bits of each channel, then `LOCT` at one for the four low bits
//! ([`split`]).
//!
//! **What the list loads at the top**, before the first row of the field: the channel pointers to
//! their chains with the dummy row, `BPLCON4` with the sprite banks, the colours of the first band,
//! the 8 bloom colours (24–31) and the two sprite banks (224–255): with 6 planes the system list
//! loads only colours 0–63. Then, at each band, the group that changes, and the entries for
//! switching the `BPLCON4` bank of the falling pair ([`ENTRIES`], [`Program::pair`]). After the
//! field the flower banks, 64–175: only the pair's sprites need them, in the field, and the
//! registers keep them until the next field.
//!
//! **The pair's banks** change row by row, even in the middle of a row: each flower takes its
//! colours from its own bank, and two different flowers on the same rows split the row at an empty
//! point between them, on the copper's 8-pixel grid ([`Plan`]). At the start of each entry of
//! [`SPLITS`] the list has a `MOVE` of `BPLCON4` for the start of the row; in the two rows of a
//! band's reload, inside the reload, three fixed slots, wait and `MOVE`, for the point of the first
//! row, the start of the second and its point ([`RELOAD_CUTS`]); then a jump, `COP2LC` and
//! `COPJMP2`, to a block outside the list with the entry's other changes, which comes back with
//! another jump. Without changes the jump goes to a block that just comes back. Blocks and returns
//! belong to the game ([`crate::display`]); here there is only where the jumps are
//! ([`Instruction::Jump`]) and where they return to ([`Program::resume`]): the block of the last
//! entry before beam line 256 returns to the wait for line 255, because the later waits only have
//! the 8 low bits of the line.
//!
//! **The copper's timing**: each instruction takes [`CLOCKS_PER_INSTRUCTION`] colour clocks with 6
//! hires planes, and a `MOVE` after a wait changes the pixel at the wait's position (measured in
//! Copperline: 0 ± 1 pixel). [`Program::pair`] redoes the count for each change, and says how many
//! arrive after their last pixel.
//!
//! **Fades** change the values of the instructions, not the instructions: [`Program::colour`] says
//! which instructions carry a colour, and the game rewrites them in the list that is not on
//! screen, then swaps them ([`crate::display`]). That way no band is left half done. The living
//! colours ([`crate::living`]) change the values of the painting's colours too, from the vertical
//! blank and in both lists, where [`Program::value_words`] says.

use hirahira_garden::Rgb;

use crate::fubuki::Veil;

/// The frame rows of a band.
pub const BAND_ROWS: usize = 32;
/// The bands of the screen, 512 rows high.
pub const BANDS: usize = 16;
/// The colour sets of the painting: one more than the bands.
pub const SETS: usize = BANDS + 1;
/// The colours of a group.
pub const GROUP: usize = 16;
/// The first colour of the painting: group A, then B.
pub const PAINTING_FIRST: usize = 32;
/// The colours reserved for the bloom.
pub const BLOOM_FIRST: usize = 24;
/// How many colours the bloom has.
pub const BLOOM_COUNT: usize = 8;
/// The first colour of the sprite banks: 224–239 for the even sprites alone, 240–255 for the odd
/// ones and for the attached ones.
pub const SPRITE_FIRST: usize = 224;
/// The colours of the two sprite banks.
pub const SPRITE_COUNT: usize = 32;
/// The first colour of the flower banks, one per flower of the season: 16 colours each, the first
/// transparent.
pub const FLOWER_FIRST: usize = 64;
/// The flower banks: the six places and the frost.
pub const FLOWER_BANKS: usize = 7;
/// The colours of the flower banks, transparent ones included.
pub const FLOWER_COUNT: usize = 16 * FLOWER_BANKS;
/// The field rows from which `BPLCON4` can switch bank for the falling pair: the start of each
/// band, and the first row past beam line 255 (the screen starts at 44), where the list waits for
/// the last line before counting from zero.
pub const SPLITS: [u16; BANDS + 1] = {
    let mut lines = [0; BANDS + 1];
    let mut band = 0;
    let mut at = 0;
    while band < BANDS {
        #[allow(clippy::cast_possible_truncation, reason = "field rows")]
        let line = (band * BAND_ROWS / 2) as u16;
        if line > WRAP_LINE && at == band {
            lines[at] = WRAP_LINE;
            at += 1;
        }
        lines[at] = line;
        at += 1;
        band += 1;
    }
    lines
};
/// The field row of the screen that is beam line 256, with the PAL screen at the top.
pub const WRAP_LINE: u16 = 256 - 44;
/// The row after the field: from here the copper loads the flower banks, which are needed only in
/// the field and stay in the registers until the next field.
pub const FLOWER_LINE: u16 = 248;
/// The pair's entries, one per row of [`SPLITS`].
pub const ENTRIES: usize = BANDS + 1;
/// The instructions of a group's reload: `BPLCON3`, the 16 high colours, `BPLCON3` with `LOCT`,
/// the 16 low ones and the base `BPLCON3`.
pub const RELOAD_MOVES: usize = 3 + 2 * GROUP;
/// After how many instructions of the reload the pair's three fixed slots sit: the point of the
/// first row of the band, the start of the second and its point. Counted with
/// [`CLOCKS_PER_INSTRUCTION`]: the first arrives before colour clock 108 (the first possible point,
/// 8 pixels after a flower at the left edge of the field), the second before the first pixel of
/// the next row even if the first point is at the right edge, and the reload ends before the first
/// pixel of the third row, which is the first to use it.
pub const RELOAD_CUTS: [usize; 3] = [7, 21, 24];
/// The colour clocks of a copper instruction with 6 hires planes: measured, 8 per `MOVE`.
pub const CLOCKS_PER_INSTRUCTION: i32 = 8;
/// The extra colour clocks of a jump, while the copper reads from the new address.
pub const JUMP_CLOCKS: i32 = 8;
/// The colour clocks of a PAL line.
pub const LINE_CLOCKS: i32 = 227;
/// From where a `MOVE` of `BPLCON4` after a wait at colour clock `at` of the line shows: from hires
/// screen pixel `4 * at - SWITCH_ORIGIN`. The `MOVE` writes 4 colour clocks after the wait, and the
/// new bank arrives 2 colour clocks after the pixel of that moment: measured in Copperline with the
/// VCD capture of the registers and the screen of the same field.
pub const SWITCH_ORIGIN: i32 = 248;
/// The pair's bank changes in a field, at most.
pub const MAX_CHANGES: usize = 64;

/// The chipset registers, as offsets from `$DFF000` (the `UCopList` wants them that way).
pub mod registers {
    /// `BPLCON3`: colour bank, `LOCT`, sprite resolution.
    pub const BPLCON3: u16 = 0x106;
    /// `BPLCON4`: the colour banks of the sprites.
    pub const BPLCON4: u16 = 0x10C;
    /// `COLOR00`: the first of the 32 registers of the chosen bank.
    pub const COLOR00: u16 = 0x180;
    /// `SPR0PTH`: the channel pointers, four bytes each.
    pub const SPR0PTH: u16 = 0x120;
    /// `SPR0POS`: position and control of the channels, eight bytes each.
    pub const SPR0POS: u16 = 0x140;
    /// `FMODE`: how many words the chipset reads for each bitplane and sprite access.
    pub const FMODE: u16 = 0x1FC;
    /// `NO-OP`: a register that does nothing.
    pub const NO_OP: u16 = 0x1FE;
    /// `COP2LCH` and `COP2LCL`: where the copper jumps with `COPJMP2`.
    pub const COP2LCH: u16 = 0x084;
    /// The low half of `COP2LC`.
    pub const COP2LCL: u16 = 0x086;
    /// `COPJMP2`: writing to it makes the copper jump to `COP2LC`.
    pub const COPJMP2: u16 = 0x08A;
}

/// The `FMODE` bits for 64-pixel-wide sprites: `SPR32` and `SPAGEM`.
pub const FMODE_WIDE_SPRITES: u16 = 0x000C;

/// Base `BPLCON3`: `PF2OF` at the system value (3) and hires sprites, `SPRES` = 10.
pub const BPLCON3_BASE: u16 = 0x0C00 | 0x0080;
/// `LOCT`: colour writes change the four low bits.
const LOCT: u16 = 0x0200;
/// `BPLCON4`: even sprites from 224, odd and attached ones from 240.
pub const BPLCON4_BANKS: u16 = 0x00EF;
const _: () = assert!(BPLCON4_BANKS as usize == (SPRITE_FIRST >> 4 << 4) | ((SPRITE_FIRST + 16) >> 4));

/// `BPLCON4` with even sprites from 224 and odd and attached ones from the bank of flower `kind`.
#[must_use]
pub const fn flower_bplcon4(kind: usize) -> u16 {
    #[allow(clippy::cast_possible_truncation, reason = "sixteen banks")]
    let odd = ((FLOWER_FIRST / 16 + kind % FLOWER_BANKS) & 15) as u16;
    (BPLCON4_BANKS & 0xF0) | odd
}

/// An instruction of the list. With the tag in a byte, the value of a `MOVE` is at byte 4 of its 6:
/// there the assembler of the fades writes it ([`Program::light_set`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Instruction {
    /// Waits for field row `line` of the ViewPort, from colour clock `at`, even: 0 for the start of
    /// the row.
    Wait {
        /// The field row.
        line: u16,
        /// The colour clock.
        at: u8,
    },
    /// Writes `value` into register `register`.
    Move {
        /// The register, from `$DFF000`.
        register: u16,
        /// The value.
        value: u16,
    },
    /// Writes into `COP2LCL` the low half of the block of the pair's entry `entry`, different for
    /// each of the two real lists ([`Program::set_jumps`]).
    Jump {
        /// The entry.
        entry: u8,
    },
}

/// The entry of a row of [`SPLITS`] for the pair's banks: its instructions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// The field row.
    pub line: u16,
    /// The `MOVE` of `BPLCON4` after the row's wait: the start of the row.
    pub start: u16,
    /// Whether the row is the first of a band, with the reload of a group.
    pub reload: bool,
    /// The three fixed slots inside the reload, wait and `MOVE` of `BPLCON4`.
    pub slots: [(u16, u16); 3],
    /// The first of the jump's three `MOVE`s: `COP2LCH`, `COP2LCL` and `COPJMP2`. The return is to
    /// the instruction after.
    pub hook: u16,
}

/// A bank change of the pair, in the field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Change {
    /// The field row of the ViewPort.
    pub line: u16,
    /// The colour clock of the wait, even: 0 at the start of the row, before any pixel.
    pub at: u8,
    /// The value of `BPLCON4`.
    pub value: u16,
    /// The last hires screen pixel from which the new bank can start without getting a pixel of
    /// the flower that uses it wrong.
    pub limit: i16,
}

/// The pair's banks along a field: the rows in which it shows, the first and the last, and the
/// changes in order, the first at the start of the first row. Outside those rows `BPLCON4` can
/// have any bank: there the list stays as it is, and from one field to the next little is rewritten.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The first and the last field row in which a flower of the pair shows.
    pub lines: (u16, u16),
    /// The changes, by row and colour clock.
    pub changes: [Change; MAX_CHANGES],
    /// How many changes.
    pub len: usize,
    /// The rows in which two different flowers leave no grid point between them: there one of the
    /// two has the colours of the other.
    pub blind: u16,
}

impl Plan {
    /// No flower and no change.
    pub const EMPTY: Self = Self {
        lines: (1, 0),
        changes: [Change { line: 0, at: 0, value: 0, limit: 0 }; MAX_CHANGES],
        len: 0,
        blind: 0,
    };

    /// Writes [`Plan::EMPTY`] into `plan`, which is cleared: only what is not zero. As one value it
    /// is a constant of half a kilobyte, copied.
    ///
    /// # Safety
    ///
    /// `plan` is valid for writing and cleared.
    pub const unsafe fn place(plan: *mut Self) {
        // SAFETY: as the caller guarantees; zero is a valid value of every other field.
        unsafe { core::ptr::addr_of_mut!((*plan).lines).write((1, 0)) };
    }

    /// A single bank, `value`, in rows `lines`.
    #[cfg(test)]
    #[must_use]
    pub const fn single(lines: (u16, u16), value: u16) -> Self {
        let mut plan = Self::EMPTY;
        plan.make_single(lines, value);
        plan
    }

    /// Becomes a single bank, `value`, in rows `lines`.
    pub const fn make_single(&mut self, lines: (u16, u16), value: u16) {
        self.lines = lines;
        self.changes[0] = Change { line: lines.0, at: 0, value, limit: i16::MAX };
        self.len = 1;
        self.blind = 0;
    }

    /// The changes.
    #[must_use]
    pub fn changes(&self) -> &[Change] {
        &self.changes[..self.len.min(MAX_CHANGES)]
    }

    /// Goes back to no flowers and no changes, without copying the changes.
    pub const fn clear(&mut self) {
        self.lines = Self::EMPTY.lines;
        self.len = 0;
        self.blind = 0;
    }

    /// Becomes equal to `other` for [`Plan::same`], copying only the changes there are: the whole
    /// plan is more than 1000 bytes.
    pub fn copy_from(&mut self, other: &Self) {
        let changes = other.changes();
        self.changes[..changes.len()].copy_from_slice(changes);
        (self.lines, self.len, self.blind) = (other.lines, changes.len(), other.blind);
    }

    /// Whether it gives the same banks as `other`: the rows and the changes, without those past the end.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        self.lines == other.lines && self.blind == other.blind && self.changes() == other.changes()
    }

    /// Adds a change: false if there is no room.
    pub fn push(&mut self, change: Change) -> bool {
        let Some(slot) = self.changes.get_mut(self.len) else {
            return false;
        };
        *slot = change;
        self.len += 1;
        true
    }
}

/// Where [`Program::pair`] put the changes: for each entry those of its block, as a range of the
/// plan's changes, and how many arrive late by the timing count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    /// The changes of each entry's block.
    pub blocks: [(u8, u8); ENTRIES],
    /// The changes the copper makes after their last pixel.
    pub late: u16,
}

/// The four high and the four low bits of each channel of a colour, as the AGA registers want
/// them: `0RGB` for each half.
#[must_use]
pub const fn split(rgb: [u8; 3]) -> (u16, u16) {
    let [red, green, blue] = rgb;
    let high = ((red as u16 >> 4) << 8) | ((green as u16 >> 4) << 4) | (blue as u16 >> 4);
    let low = ((red as u16 & 15) << 8) | ((green as u16 & 15) << 4) | (blue as u16 & 15);
    (high, low)
}

/// The slot, 0 for A and 1 for B, that holds set `set`.
#[must_use]
pub const fn slot_of_set(set: usize) -> usize {
    if set == 0 { 1 } else { (set - 1) % 2 }
}

/// The screen colour of slot `slot` and of colour `index` of the group.
#[must_use]
pub const fn colour_of(slot: usize, index: usize) -> usize {
    PAINTING_FIRST + slot * GROUP + index
}

/// The two sets seen in band `band`, in slot A and in slot B.
#[must_use]
pub const fn sets_in_band(band: usize) -> [usize; 2] {
    let newest = band + 1;
    let other = band;
    if slot_of_set(newest) == 0 { [newest, other] } else { [other, newest] }
}

/// The instructions of a colour: the one with the high bits and the one with the low bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Slots {
    /// The index of the instruction with the high bits.
    pub high: u16,
    /// The index of the instruction with the low bits.
    pub low: u16,
}

/// The instructions, at most.
pub const MAX_INSTRUCTIONS: usize = 1100;

/// What the colour of an instruction carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    /// Colour `index` of set `set` of the painting.
    Painting {
        /// The set.
        set: usize,
        /// The colour in the group.
        index: usize,
    },
    /// Screen colour `index`, outside the painting: the bloom and the sprite banks.
    Screen(usize),
}

/// The whole program, with where each colour sits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    instructions: [Instruction; MAX_INSTRUCTIONS],
    len: usize,
    painting: [[Slots; GROUP]; SETS],
    screen: [Slots; BLOOM_COUNT + SPRITE_COUNT + FLOWER_COUNT],
    /// The pair's entries, one per row of [`SPLITS`].
    entries: [Entry; ENTRIES],
    /// The low half of the address each entry jumps to, in real list 0 and in 1: its block, or its
    /// return if it has no changes ([`crate::display`]).
    jumps: [[u16; ENTRIES]; 2],
    /// The instruction before which the real list waits for line 255, for the screen that starts
    /// at beam line `.0`: computed once.
    wrap: (u16, usize),
    /// How many times the instructions were laid out: a real list written with this shape has the
    /// same instructions, in the same places, and differs at most in values ([`Program::shape`]).
    shape: u32,
}

/// The pointers and the dummy row of a sprite channel, written at the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel {
    /// The number of the channel, from 0 to 7.
    pub number: u16,
    /// The address of its chain in Chip RAM.
    pub chain: u32,
    /// The control words of the dummy row.
    pub control: (u16, u16),
}

impl Program {
    /// The empty program: a constant value, which is copied without going through the stack.
    #[cfg(test)]
    pub const EMPTY: Self = Self {
        instructions: [Instruction::Wait { line: 0, at: 0 }; MAX_INSTRUCTIONS],
        len: 0,
        painting: [[Slots { high: 0, low: 0 }; GROUP]; SETS],
        screen: [Slots { high: 0, low: 0 }; BLOOM_COUNT + SPRITE_COUNT + FLOWER_COUNT],
        entries: [Entry { line: 0, start: 0, reload: false, slots: [(0, 0); 3], hook: 0 }; ENTRIES],
        jumps: [[0; ENTRIES]; 2],
        wrap: (0, 0),
        shape: 0,
    };

    /// The program for these sprite channels, with all colours black.
    #[cfg(test)]
    #[must_use]
    pub fn new(channels: &[Channel]) -> Self {
        let mut program = Self::EMPTY;
        program.rebuild(channels);
        program
    }

    /// Rebuilds the program in place for these sprite channels, with all colours black. In place
    /// because it is big, about 7 KB: one more copy on the stack overflows it.
    pub fn rebuild(&mut self, channels: &[Channel]) {
        let program = self;
        program.len = 0;
        program.wrap = (0, 0);
        program.shape = program.shape.wrapping_add(1);
        program.wait(0);
        // The slot of `FMODE`, which stays a `NO-OP` until it is needed ([`Program::widen_sprites`]).
        program.push(Instruction::Move { register: registers::NO_OP, value: 0 });
        // The channels first: the DMA reads the dummy row a few lines further down.
        program.push(Instruction::Move { register: registers::BPLCON4, value: BPLCON4_BANKS });
        for channel in channels {
            let pointer = registers::SPR0PTH + 4 * channel.number;
            #[allow(clippy::cast_possible_truncation, reason = "the two halves of the address")]
            {
                program.push(Instruction::Move { register: pointer, value: (channel.chain >> 16) as u16 });
                program.push(Instruction::Move { register: pointer + 2, value: channel.chain as u16 });
            }
            let position = registers::SPR0POS + 8 * channel.number;
            program.push(Instruction::Move { register: position, value: channel.control.0 });
            program.push(Instruction::Move { register: position + 2, value: channel.control.1 });
        }
        // The first band: the two sets of slots A and B, in bank 1.
        let [first_a, first_b] = sets_in_band(0);
        program.bank(1, |program, high| {
            for (slot, set) in [first_a, first_b].into_iter().enumerate() {
                for index in 0..GROUP {
                    let at = program.colour_move(slot * GROUP + index);
                    program.note(Colour::Painting { set, index }, at, high);
                }
            }
        });
        // The bloom, in bank 0, then the sprites: they show only from the row of the field.
        program.bank(0, |program, high| {
            for index in BLOOM_FIRST..BLOOM_FIRST + BLOOM_COUNT {
                let at = program.colour_move(index);
                program.note(Colour::Screen(index), at, high);
            }
        });
        program.bank(SPRITE_FIRST / 32, |program, high| {
            for index in SPRITE_FIRST..SPRITE_FIRST + SPRITE_COUNT {
                let at = program.colour_move(index % 32);
                program.note(Colour::Screen(index), at, high);
            }
        });
        // The pair's entries: the row's wait and the bank at the start of the row; in the bands the
        // reload of the slot of their new set, with the three fixed slots inside; then the jump.
        for (entry, line) in SPLITS.into_iter().enumerate() {
            let band = usize::from(line) / (BAND_ROWS / 2);
            let reload = line > 0 && usize::from(line) == band * BAND_ROWS / 2;
            program.wait(line);
            let start =
                program.push(Instruction::Move { register: registers::BPLCON4, value: BPLCON4_BANKS });
            let mut slots = [(0, 0); 3];
            if reload {
                let set = band + 1;
                let mut cut = 0;
                for (index, (instruction, colour)) in reload_moves(set).into_iter().enumerate() {
                    if let Some(slot) = slots.get_mut(cut)
                        && RELOAD_CUTS[cut] == index
                    {
                        let wait = program.push(Instruction::Wait { line, at: 0 });
                        let switch = program
                            .push(Instruction::Move { register: registers::BPLCON4, value: BPLCON4_BANKS });
                        *slot = (wait, switch);
                        cut += 1;
                    }
                    let at = program.push(instruction);
                    if let Some((colour, high)) = colour {
                        program.note(colour, at, high);
                    }
                }
            }
            let hook = program.push(Instruction::Move { register: registers::COP2LCH, value: 0 });
            #[allow(clippy::cast_possible_truncation, reason = "18 entries")]
            program.push(Instruction::Jump { entry: entry as u8 });
            program.push(Instruction::Move { register: registers::COPJMP2, value: 0 });
            program.entries[entry] = Entry { line, start, reload, slots, hook };
        }
        // After the field the flower banks, four `BPLCON3` banks of 32 colours.
        program.wait(FLOWER_LINE);
        for bank in FLOWER_FIRST / 32..(FLOWER_FIRST + FLOWER_COUNT).div_ceil(32) {
            program.bank(bank, |program, high| {
                let colours = (bank * 32..bank * 32 + 32).filter(|index| {
                    (FLOWER_FIRST..FLOWER_FIRST + FLOWER_COUNT).contains(index) && index % 16 != 0
                });
                for index in colours {
                    let at = program.colour_move(index % 32);
                    program.note(Colour::Screen(index), at, high);
                }
            });
        }
    }

    fn push(&mut self, instruction: Instruction) -> u16 {
        let at = self.len;
        if let Some(slot) = self.instructions.get_mut(at) {
            *slot = instruction;
            self.len += 1;
        }
        u16::try_from(at).unwrap_or(u16::MAX)
    }

    fn wait(&mut self, line: u16) {
        self.push(Instruction::Wait { line, at: 0 });
    }

    fn colour_move(&mut self, register: usize) -> u16 {
        #[allow(clippy::cast_possible_truncation, reason = "32 registers")]
        self.push(Instruction::Move { register: registers::COLOR00 + 2 * (register % 32) as u16, value: 0 })
    }

    /// The colours of a bank: first the high bits, with `LOCT` at zero, then the low ones, then the
    /// base `BPLCON3`.
    fn bank(&mut self, bank: usize, mut colours: impl FnMut(&mut Self, bool)) {
        #[allow(clippy::cast_possible_truncation, reason = "eight banks")]
        let select = BPLCON3_BASE | ((bank as u16 & 7) << 13);
        self.push(Instruction::Move { register: registers::BPLCON3, value: select });
        colours(self, true);
        self.push(Instruction::Move { register: registers::BPLCON3, value: select | LOCT });
        colours(self, false);
        self.push(Instruction::Move { register: registers::BPLCON3, value: BPLCON3_BASE });
    }

    fn note(&mut self, colour: Colour, at: u16, high: bool) {
        let slots = match colour {
            Colour::Painting { set, index } => &mut self.painting[set][index],
            Colour::Screen(index) => {
                let at = if index >= SPRITE_FIRST {
                    BLOOM_COUNT + index - SPRITE_FIRST
                } else if index >= FLOWER_FIRST {
                    BLOOM_COUNT + SPRITE_COUNT + index - FLOWER_FIRST
                } else {
                    index - BLOOM_FIRST
                };
                &mut self.screen[at]
            }
        };
        if high {
            slots.high = at;
        } else {
            slots.low = at;
        }
    }

    /// Copies the values of all colours from `other`.
    #[cfg(test)]
    pub fn copy_colours(&mut self, other: &Self) {
        let painting = (0..SETS).flat_map(|set| (0..GROUP).map(move |index| Colour::Painting { set, index }));
        for colour in painting.chain(screen_colours()) {
            if let (Some(mine), Some(theirs)) = (self.colour(colour), other.colour(colour)) {
                for (at, from) in [(mine.high, theirs.high), (mine.low, theirs.low)] {
                    let value = other.value(from);
                    if let Some(Instruction::Move { value: slot, .. }) =
                        self.instructions.get_mut(usize::from(at))
                    {
                        *slot = value;
                    }
                }
            }
        }
    }

    /// Has `FMODE` written at the top as the system writes it, `system`, but with 64-pixel-wide
    /// sprites. Needed with Kickstart 3.1: there the window's 64-pixel-wide pointer is not enough,
    /// and the system leaves the sprites 16 pixels wide (`FMODE` 3), which read our 64-bit chains
    /// as an empty piece. The bitplane bits stay those of the system.
    pub fn widen_sprites(&mut self, system: u16) {
        let wide = Instruction::Move { register: registers::FMODE, value: system | FMODE_WIDE_SPRITES };
        if let Some(slot) = self.instructions.iter_mut().take(self.len).find(|instruction| {
            matches!(instruction, Instruction::Move { register: registers::NO_OP | registers::FMODE, .. })
        }) {
            *slot = wide;
            self.shape = self.shape.wrapping_add(1);
        }
    }

    /// The shape of the instructions: it changes when they are laid out again, or when one becomes
    /// another; not when only values change. A real list written whole with the shape now has the
    /// same instructions as the program, and for its colours rewriting their values is enough.
    #[must_use]
    pub const fn shape(&self) -> u32 {
        self.shape
    }

    /// The instructions, in order.
    #[must_use]
    pub fn instructions(&self) -> &[Instruction] {
        &self.instructions[..self.len]
    }

    /// The instructions that carry a colour; nothing if the colour is not in the list.
    #[must_use]
    pub fn colour(&self, colour: Colour) -> Option<Slots> {
        match colour {
            Colour::Painting { set, index } => self.painting.get(set)?.get(index).copied(),
            Colour::Screen(index @ BLOOM_FIRST..32) => self.screen.get(index - BLOOM_FIRST).copied(),
            Colour::Screen(index @ SPRITE_FIRST..256) => {
                self.screen.get(BLOOM_COUNT + index - SPRITE_FIRST).copied()
            }
            Colour::Screen(index @ FLOWER_FIRST..SPRITE_FIRST)
                if index < FLOWER_FIRST + FLOWER_COUNT && index % 16 != 0 =>
            {
                self.screen.get(BLOOM_COUNT + SPRITE_COUNT + index - FLOWER_FIRST).copied()
            }
            Colour::Screen(_) => None,
        }
    }

    /// Puts colour `rgb` into its instructions.
    pub fn set(&mut self, colour: Colour, rgb: [u8; 3]) {
        let Some(slots) = self.colour(colour) else {
            return;
        };
        let (high, low) = split(rgb);
        for (at, value) in [(slots.high, high), (slots.low, low)] {
            if let Some(Instruction::Move { value: slot, .. }) = self.instructions.get_mut(usize::from(at)) {
                *slot = value;
            }
        }
    }

    /// Puts the 16 colours `colours` of painting set `set`, through `light`, into their
    /// instructions: [`Program::set`] for the whole set at once. With `words`, also into their
    /// values in that real list.
    pub fn light_set(&mut self, set: usize, colours: Group<'_>, light: Veil, words: Option<Words>) {
        let target = self.target(words);
        if let Some(slots) = self.painting.get(set)
            && self.built()
        {
            // SAFETY: in a program built whole every colour's instructions are `MOVE`s, and the
            // words are as `Words::new` promises.
            unsafe { light_slots(&mut self.instructions, slots, colours, light, target) };
        }
    }

    /// Puts the colours the copper alone loads, through `light`, into their instructions: the
    /// bloom from `screen`, the sprite banks from `sprites` and, if there are, the flower banks
    /// from `flowers`, without their transparent colours. [`Program::set`] for a bank at once. With
    /// `words`, also into their values in that real list.
    pub fn light_screen(
        &mut self,
        screen: &[Rgb; 32],
        sprites: &[Rgb; SPRITE_COUNT],
        flowers: Option<&[Rgb; FLOWER_COUNT]>,
        light: Veil,
        words: Option<Words>,
    ) {
        if !self.built() {
            return;
        }
        let target = self.target(words);
        let (bloom, rest) = self.screen.split_at(BLOOM_COUNT);
        let (sprite_slots, flower_slots) = rest.split_at(SPRITE_COUNT);
        // SAFETY: in a program built whole every colour's instructions are `MOVE`s, and the
        // transparent flower colours, which have none, are left out.
        unsafe {
            light_slots(&mut self.instructions, bloom, Group::Rgb(&screen[BLOOM_FIRST..]), light, target);
            light_slots(&mut self.instructions, sprite_slots, Group::Rgb(sprites), light, target);
            for (slots, rgbs) in
                flower_slots.chunks(16).zip(flowers.into_iter().flat_map(|flowers| flowers.chunks(16)))
            {
                light_slots(&mut self.instructions, &slots[1..], Group::Rgb(&rgbs[1..]), light, target);
            }
        }
    }

    /// The words of a real list for [`light_slots`], with the instruction before which it waits for
    /// line 255.
    fn target(&mut self, words: Option<Words>) -> Option<(*mut u16, usize)> {
        let words = words?;
        if self.wrap.0 != words.top {
            self.wrap = (words.top, self.wrap_index(words.top));
        }
        Some((words.list, self.wrap.1))
    }

    /// Whether every push of [`Program::rebuild`] found room: then each colour's instructions
    /// noted are `MOVE`s of the program.
    fn built(&self) -> bool {
        self.len > 0 && self.len < MAX_INSTRUCTIONS
    }

    /// Points channel `channel`, in the order of [`Self::rebuild`], at the data at `address`, with
    /// control words `control`: those of the dummy row for a chain, those of the piece for an
    /// image read where it is ([`crate::sprites::Write::Direct`]). The instructions that change,
    /// and their new values, to rewrite in the real lists: the others stay as they are.
    pub fn place(&mut self, channel: usize, address: u32, (pos, ctl): (u16, u16)) -> [Option<(u16, u16)>; 4] {
        #[allow(clippy::cast_possible_truncation, reason = "the two halves of the address")]
        let values = [(address >> 16) as u16, address as u16, pos, ctl];
        // After the wait, the slots of `FMODE` and `BPLCON4`.
        let first = 3 + 4 * channel;
        core::array::from_fn(|word| {
            let at = u16::try_from(first + word).unwrap_or(u16::MAX);
            match self.instructions.get_mut(first + word) {
                Some(Instruction::Move { value, .. }) if *value == values[word] => None,
                Some(Instruction::Move { value, .. }) => {
                    *value = values[word];
                    Some((at, values[word]))
                }
                _ => Some((at, values[word])),
            }
        })
    }

    /// The pair's entries, one per row of [`SPLITS`].
    #[must_use]
    pub const fn entries(&self) -> &[Entry; ENTRIES] {
        &self.entries
    }

    /// Makes every entry of real list `list` jump to low half `jumps`, in 64 KB page `page`: the
    /// high half, the same for all jumps, so the copper never reads a half-written address
    /// ([`crate::display`]).
    pub fn set_jumps(&mut self, list: usize, page: u16, jumps: [u16; ENTRIES]) {
        if let Some(slot) = self.jumps.get_mut(list) {
            *slot = jumps;
        }
        for entry in self.entries {
            if let Some(Instruction::Move { value, .. }) = self.instructions.get_mut(usize::from(entry.hook))
            {
                *value = page;
            }
        }
    }

    /// Changes the jump of entry `entry` in real list `list`: the word to rewrite, with the screen
    /// starting at beam line `top`, and the value; nothing if it does not change.
    pub fn jump(&mut self, top: u16, list: usize, entry: usize, low: u16) -> Option<(usize, u16)> {
        let slot = self.jumps.get_mut(list)?.get_mut(entry)?;
        if *slot == low {
            return None;
        }
        *slot = low;
        let at = self.entries.get(entry)?.hook + 1;
        Some((self.word(top, at) + 1, low))
    }

    /// The word of the real list for instruction `at`, with the screen starting at beam line
    /// `top`: two per instruction, and two more after the wait for line 255.
    pub fn word(&mut self, top: u16, at: u16) -> usize {
        if self.wrap.0 != top {
            self.wrap = (top, self.wrap_index(top));
        }
        2 * usize::from(at) + 2 * usize::from(usize::from(at) >= self.wrap.1)
    }

    /// All the words of the real list that [`Program::pair`] can change, position and value, to
    /// `emit`: for when it is no longer known which ones changed.
    pub fn pair_words(&mut self, top: u16, mut emit: impl FnMut(usize, u16)) {
        for index in 0..ENTRIES {
            let entry = self.entries[index];
            let slots = entry.slots.iter().filter(|_| entry.reload);
            for at in core::iter::once(entry.start).chain(slots.flat_map(|(wait, switch)| [*wait, *switch])) {
                let word = self.word(top, at);
                match self.instructions.get(usize::from(at)) {
                    Some(Instruction::Wait { line, at }) => emit(word, wait_word(top, *line, *at)),
                    Some(Instruction::Move { value, .. }) => emit(word + 1, *value),
                    _ => {}
                }
            }
        }
    }

    /// The word of the real list that the block of entry `entry` returns to, with the screen
    /// starting at beam line `top`: the instruction after the jump, or the wait for line 255 if the
    /// instruction after is the first past it. Without that wait the copper, still before 256,
    /// would pass straight through the waits of all the lines past it, which only have the 8 low bits.
    pub fn resume(&mut self, top: u16, entry: usize) -> usize {
        let back = self.entries.get(entry).map_or(0, |entry| entry.hook + 3);
        let word = self.word(top, back);
        if usize::from(back) == self.wrap.1 { word - 2 } else { word }
    }

    /// Puts the pair's banks `plan` into the list, with the screen starting at beam line `top`: in
    /// the `MOVE`s at the start of the rows of [`SPLITS`] and in the fixed slots of the reloads,
    /// only in the entries with rows of the pair. To `emit` the words of the real list that change,
    /// position and value, to write into both lists. The other changes go into the entries'
    /// blocks, which the game writes: [`Placed`] says which, and how many changes arrive late by
    /// the timing count.
    pub fn pair(&mut self, top: u16, plan: &Plan, mut emit: impl FnMut(usize, u16)) -> Placed {
        let changes = plan.changes();
        let mut placed = Placed { blocks: [(0, 0); ENTRIES], late: 0 };
        let mut set = |program: &mut Self, at: u16, instruction: Instruction| {
            let Some(slot) = program.instructions.get_mut(usize::from(at)) else {
                return;
            };
            if *slot == instruction {
                return;
            }
            *slot = instruction;
            let word = program.word(top, at);
            match instruction {
                Instruction::Wait { line, at } => emit(word, wait_word(top, line, at)),
                Instruction::Move { value, .. } => emit(word + 1, value),
                Instruction::Jump { .. } => {}
            }
        };
        let bplcon4 = |value| Instruction::Move { register: registers::BPLCON4, value };
        let (mut next, mut current) = (0, BPLCON4_BANKS);
        // The copper's time, in colour clocks from line 0: the wait of entry 0 comes after the top
        // of the list.
        let first = self.entries[0].start.saturating_sub(1);
        let mut clock = i32::from(first) * CLOCKS_PER_INSTRUCTION;
        let (from, to) = plan.lines;
        let mut late = 0_u16;
        // The `MOVE` of a change at time `clock`: late if it changes the pixel after its limit.
        let mut check = |clock: i32, change: &Change| {
            let pixel = 4 * (clock - i32::from(change.line) * LINE_CLOCKS) - SWITCH_ORIGIN;
            if pixel > i32::from(change.limit) {
                late += 1;
            }
        };
        let wait = |clock: i32, line: u16, at: u8| {
            (clock + CLOCKS_PER_INSTRUCTION).max(i32::from(line) * LINE_CLOCKS + i32::from(at))
        };
        for index in 0..ENTRIES {
            let entry = self.entries[index];
            let end = SPLITS.get(index + 1).copied().unwrap_or(u16::MAX);
            let line = entry.line;
            if end <= from || line > to {
                continue;
            }
            // The row's wait and the start of the row.
            clock = wait(clock, line, 0);
            let mut take = |line: u16, split: bool| -> Option<Change> {
                let change = *changes.get(next)?;
                (change.line == line && (change.at > 0) == split).then(|| {
                    next += 1;
                    change
                })
            };
            let start = take(line, false);
            if let Some(change) = &start {
                check(clock, change);
                current = change.value;
            }
            set(self, entry.start, bplcon4(current));
            clock += CLOCKS_PER_INSTRUCTION;
            if entry.reload {
                let kinds = [(line, true), (line + 1, false), (line + 1, true)];
                let mut done = 0;
                for ((slot, (wait_at, switch)), (on, split)) in entry.slots.iter().enumerate().zip(kinds) {
                    clock += CLOCKS_PER_INSTRUCTION * i32::try_from(RELOAD_CUTS[slot] - done).unwrap_or(0);
                    done = RELOAD_CUTS[slot];
                    let change = take(on, split);
                    let (on, at) = change.map_or((line, 0), |change| (change.line, change.at));
                    set(self, *wait_at, Instruction::Wait { line: on, at });
                    clock = wait(clock, on, at);
                    if let Some(change) = &change {
                        check(clock, change);
                        current = change.value;
                    }
                    set(self, *switch, bplcon4(current));
                    clock += CLOCKS_PER_INSTRUCTION;
                }
                clock += CLOCKS_PER_INSTRUCTION * i32::try_from(RELOAD_MOVES - done).unwrap_or(0);
            }
            // The jump and the block: the changes left until the next entry, then the return.
            clock += 3 * CLOCKS_PER_INSTRUCTION + JUMP_CLOCKS;
            let from = next;
            while let Some(change) = changes.get(next).filter(|change| change.line < end) {
                clock = wait(clock, change.line, change.at);
                check(clock, change);
                current = change.value;
                clock += CLOCKS_PER_INSTRUCTION;
                next += 1;
            }
            clock += 3 * CLOCKS_PER_INSTRUCTION + JUMP_CLOCKS;
            placed.blocks[index] =
                (u8::try_from(from).unwrap_or(u8::MAX), u8::try_from(next).unwrap_or(u8::MAX));
        }
        placed.late = late;
        placed
    }

    /// The instruction before which the real list, with the screen starting at beam line `top`,
    /// waits for line 255: the first wait past it ([`crate::display`]). From there each
    /// instruction sits two words further on.
    #[must_use]
    pub fn wrap_index(&self, top: u16) -> usize {
        self.instructions()
            .iter()
            .position(|instruction| matches!(instruction, Instruction::Wait { line, .. } if top + line > 255))
            .unwrap_or(usize::MAX)
    }

    /// The words of the bloom colours and of the sprite banks in the real list, with the screen
    /// starting at beam line `top`: the position and the value, to `emit`. When only these colours
    /// change it is enough to rewrite them, not the whole list; the flower banks change only with
    /// the painting and the fade, which rewrite everything.
    pub fn screen_words(&self, top: u16, mut emit: impl FnMut(usize, u16)) {
        let wrap = if self.wrap.0 == top { self.wrap.1 } else { self.wrap_index(top) };
        let changing =
            (BLOOM_FIRST..BLOOM_FIRST + BLOOM_COUNT).chain(SPRITE_FIRST..SPRITE_FIRST + SPRITE_COUNT);
        for slots in changing.filter_map(|index| self.colour(Colour::Screen(index))) {
            for at in [slots.high, slots.low] {
                let at = usize::from(at);
                emit(
                    2 * at + 1 + 2 * usize::from(at >= wrap),
                    self.value(u16::try_from(at).unwrap_or(u16::MAX)),
                );
            }
        }
    }

    /// The words of the real list, with the screen starting at beam line `top`, that hold the
    /// values of colour `colour`: the high bits and the low bits. The living colours
    /// ([`crate::living`]) rewrite them from the vertical blank, without the rest of the list.
    pub fn value_words(&mut self, top: u16, colour: Colour) -> Option<(usize, usize)> {
        let slots = self.colour(colour)?;
        Some((self.word(top, slots.high) + 1, self.word(top, slots.low) + 1))
    }

    /// The value of instruction `at`, to rewrite it in the real list.
    #[must_use]
    pub fn value(&self, at: u16) -> u16 {
        match self.instructions.get(usize::from(at)) {
            Some(Instruction::Move { value, .. }) => *value,
            _ => 0,
        }
    }
}

/// The screen colours the program loads: the bloom, the sprite banks and the flower banks without
/// the transparent ones.
#[cfg(test)]
fn screen_colours() -> impl Iterator<Item = Colour> {
    (BLOOM_FIRST..BLOOM_FIRST + BLOOM_COUNT)
        .chain(SPRITE_FIRST..SPRITE_FIRST + SPRITE_COUNT)
        .chain((FLOWER_FIRST..FLOWER_FIRST + FLOWER_COUNT).filter(|index| index % 16 != 0))
        .map(Colour::Screen)
}

/// The words of a real list, at most: two per instruction, plus the wait for line 255 and the end.
pub const LIST_WORDS: usize = 2 * (MAX_INSTRUCTIONS + 2);

/// The first word of a wait for field row `line` from colour clock `at`, with the screen starting
/// at beam line `top`.
#[must_use]
pub const fn wait_word(top: u16, line: u16, at: u8) -> u16 {
    ((top + line) & 0xFF) << 8 | (at as u16 & 0xFE) | 1
}

/// The instructions of the reload of set `set` into its slot, in bank 1 of `BPLCON3`, with the
/// colour of each: the high bits, then the low ones.
fn reload_moves(set: usize) -> [(Instruction, Option<(Colour, bool)>); RELOAD_MOVES] {
    let select = BPLCON3_BASE | (1 << 13);
    let slot = slot_of_set(set);
    let mut moves = [(Instruction::Move { register: registers::BPLCON3, value: select }, None); RELOAD_MOVES];
    for (half, high) in [(0, true), (1, false)] {
        if high {
            moves[0].0 = Instruction::Move { register: registers::BPLCON3, value: select };
        } else {
            moves[1 + GROUP].0 = Instruction::Move { register: registers::BPLCON3, value: select | LOCT };
        }
        for index in 0..GROUP {
            #[allow(clippy::cast_possible_truncation, reason = "32 registers")]
            let register = registers::COLOR00 + 2 * ((slot * GROUP + index) % 32) as u16;
            moves[1 + half * (GROUP + 1) + index] =
                (Instruction::Move { register, value: 0 }, Some((Colour::Painting { set, index }, high)));
        }
    }
    moves[RELOAD_MOVES - 1].0 = Instruction::Move { register: registers::BPLCON3, value: BPLCON3_BASE };
    moves
}

/// The words of a real list, written with the program's shape ([`Program::shape`]), for the
/// values of the colours: in a step of a fade they are all that changes, and rewriting them costs
/// less than writing the whole list again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Words {
    list: *mut u16,
    top: u16,
}

impl Words {
    /// The words at `list`, of the real list with the screen at beam line `top`.
    ///
    /// # Safety
    ///
    /// `list` has [`LIST_WORDS`] words to write, which nothing else writes or reads while the
    /// program writes them, and the instructions of the program it is used with, from
    /// [`raw`].
    #[must_use]
    pub const unsafe fn new(list: *mut u16, top: u16) -> Self {
        Self { list, top }
    }
}

/// Colours for [`Program::light_set`]: as their components, or as the living colours keep them,
/// the high nibbles in the high word and the low ones in the low word ([`crate::living::pack`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group<'a> {
    /// The components.
    Rgb(&'a [Rgb]),
    /// The two words.
    Packed(&'a [u32]),
}

impl Group<'_> {
    fn len(self) -> usize {
        match self {
            Self::Rgb(rgbs) => rgbs.len(),
            Self::Packed(words) => words.len(),
        }
    }
}

/// Colours `colours`, through `light`, into the values of the instructions `slots`, a colour each:
/// as [`Program::set`] does colour by colour, but on the Amiga in assembler (`call.s`). With
/// `list`, also into the values of those instructions in a real list, with the wait for line 255
/// before instruction `.1`. In a step of a fade on the stock A1200 LLVM's loop, longer than the
/// 68020's cache, cost more than a field for the 424 colours.
///
/// # Safety
///
/// The instructions of `slots` are `MOVE`s of `instructions`; `list` is as [`Words::new`] says.
#[cfg(target_arch = "m68k")]
unsafe fn light_slots(
    instructions: &mut [Instruction; MAX_INSTRUCTIONS],
    slots: &[Slots],
    colours: Group<'_>,
    light: Veil,
    list: Option<(*mut u16, usize)>,
) {
    let (level, base) = light.terms();
    let (list, wrap) = list.unwrap_or((core::ptr::null_mut(), usize::MAX));
    let (from, packed) = match colours {
        Group::Rgb(rgbs) => (rgbs.as_ptr().cast::<u8>(), 0),
        Group::Packed(words) => (words.as_ptr().cast::<u8>(), 1),
    };
    let work = Lit {
        colours: from,
        slots: slots.as_ptr(),
        count: u32::try_from(slots.len().min(colours.len())).unwrap_or(0),
        instructions: instructions.as_mut_ptr(),
        level: u32::from(level),
        base: base.map(u32::from),
        list,
        wrap: u32::try_from(wrap).unwrap_or(u32::MAX),
        packed,
    };
    // SAFETY: as many colours and slots as `count`, and the caller promises the instructions.
    unsafe { hirahira_light(&raw const work) };
}

/// The same in Rust, on the Mac, for the tests: what the assembler must do.
///
/// # Safety
///
/// `list` is as [`Words::new`] says; the assembler's also needs the instructions of `slots` to be
/// `MOVE`s.
#[cfg(not(target_arch = "m68k"))]
unsafe fn light_slots(
    instructions: &mut [Instruction; MAX_INSTRUCTIONS],
    slots: &[Slots],
    colours: Group<'_>,
    light: Veil,
    list: Option<(*mut u16, usize)>,
) {
    let rgb = |index: usize| match colours {
        Group::Rgb(rgbs) => rgbs[index],
        Group::Packed(words) => crate::living::unpack(words[index]),
    };
    for (index, slots) in slots.iter().enumerate().take(colours.len()) {
        let rgb = rgb(index);
        let (high, low) = split(light.apply(rgb));
        for (at, value) in [(slots.high, high), (slots.low, low)] {
            if let Some(Instruction::Move { value: slot, .. }) = instructions.get_mut(usize::from(at)) {
                *slot = value;
            }
            if let Some((list, wrap)) = list {
                let at = usize::from(at);
                // SAFETY: a value of the list's instructions, as the caller promises.
                unsafe { list.add(2 * at + 1 + 2 * usize::from(at >= wrap)).write(value) };
            }
        }
    }
}

/// The work of `hirahira_light`, in this order (`call.s`).
#[cfg(target_arch = "m68k")]
#[repr(C)]
struct Lit {
    colours: *const u8,
    slots: *const Slots,
    count: u32,
    instructions: *mut Instruction,
    level: u32,
    base: [u32; 3],
    list: *mut u16,
    wrap: u32,
    packed: u32,
}

#[cfg(target_arch = "m68k")]
unsafe extern "C" {
    /// Colours through the light of a fade into their instructions ([`light_slots`]).
    fn hirahira_light(lit: *const Lit);
}

/// The program as the copper reads it in real list `list`, 0 or 1, word by word to `emit` with its
/// position, with the beam lines counted from the first of the screen, `top`: the wait for line 255
/// before the first line past it, and the end. How many words, at most [`LIST_WORDS`].
pub fn raw(program: &Program, top: u16, list: usize, mut emit: impl FnMut(usize, u16)) -> usize {
    let mut at = 0;
    let mut push = |word: u16| {
        if at < LIST_WORDS {
            emit(at, word);
            at += 1;
        }
    };
    let mut wrapped = false;
    for instruction in program.instructions() {
        match *instruction {
            Instruction::Wait { line, at } => {
                if top + line > 255 && !wrapped {
                    push(0xFFDF);
                    push(0xFFFE);
                    wrapped = true;
                }
                push(wait_word(top, line, at));
                push(0xFFFE);
            }
            Instruction::Move { register, value } => {
                push(register & 0x1FE);
                push(value);
            }
            Instruction::Jump { entry } => {
                push(registers::COP2LCL);
                push(
                    program
                        .jumps
                        .get(list)
                        .and_then(|jumps| jumps.get(usize::from(entry)))
                        .copied()
                        .unwrap_or(0),
                );
            }
        }
    }
    push(0xFFFF);
    push(0xFFFE);
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channels() -> [Channel; 2] {
        [
            Channel { number: 2, chain: 0x0012_3456, control: (0x2E40, 0x2F00) },
            Channel { number: 7, chain: 0x0001_0008, control: (1, 2) },
        ]
    }

    #[test]
    fn a_channel_points_elsewhere_with_its_moves_only_those_that_change() {
        let mut program = Program::new(&channels());
        let dummy = (program.value(9), program.value(10));
        let changed = program.place(1, 0x0004_5678, dummy);
        assert_eq!(changed, [Some((7, 0x0004)), Some((8, 0x5678)), None, None]);
        assert_eq!(
            program.instructions()[7..9],
            [
                Instruction::Move { register: registers::SPR0PTH + 4 * 7, value: 0x0004 },
                Instruction::Move { register: registers::SPR0PTH + 4 * 7 + 2, value: 0x5678 },
            ]
        );
        assert_eq!(program.value(3), 0x0012, "the other channel does not change");
        // An image read where it is: the control words of the piece, from the copper.
        let changed = program.place(1, 0x0004_9000, (0x3C40, 0x5002));
        assert_eq!(changed, [None, Some((8, 0x9000)), Some((9, 0x3C40)), Some((10, 0x5002))]);
        assert_eq!(program.place(1, 0x0004_9000, (0x3C40, 0x5002)), [None; 4], "nothing changes");
        let mut empty = Program::EMPTY;
        assert_eq!(empty.place(0, 1, (2, 3)), [Some((3, 0)), Some((4, 1)), Some((5, 2)), Some((6, 3))]);
    }

    #[test]
    fn a_colour_is_written_high_nibbles_first_then_low() {
        assert_eq!(split([0x12, 0x34, 0x56]), (0x0135, 0x0246));
        assert_eq!(split([0xFF, 0x00, 0x80]), (0x0F08, 0x0F00));
    }

    #[test]
    fn each_set_lives_two_bands_in_turn_in_a_and_b() {
        assert_eq!(sets_in_band(0), [1, 0]);
        assert_eq!(sets_in_band(1), [1, 2]);
        assert_eq!(sets_in_band(2), [3, 2]);
        assert_eq!(sets_in_band(15), [15, 16]);
        assert_eq!((slot_of_set(0), slot_of_set(1), slot_of_set(2), slot_of_set(16)), (1, 0, 1, 1));
        assert_eq!((colour_of(0, 0), colour_of(1, 15)), (32, 63));
        assert_eq!(BPLCON4_BANKS, 0x00EF);
    }

    #[test]
    fn the_flower_banks_are_loaded_after_the_field_without_their_transparent_colours() {
        let mut program = Program::new(&channels());
        assert!(program.colour(Colour::Screen(FLOWER_FIRST)).is_none(), "the transparent one");
        assert!(program.colour(Colour::Screen(FLOWER_FIRST + FLOWER_COUNT + 1)).is_none());
        program.set(Colour::Screen(FLOWER_FIRST + 16 * 6 + 15), [0x12, 0x34, 0x56]);
        let slots = program.colour(Colour::Screen(175)).unwrap();
        let after = program
            .instructions()
            .iter()
            .position(|i| *i == Instruction::Wait { line: FLOWER_LINE, at: 0 })
            .unwrap();
        assert!(usize::from(slots.high) > after);
        assert_eq!(
            program.instructions()[usize::from(slots.high)],
            Instruction::Move { register: 0x180 + 2 * 15, value: 0x135 }
        );
        assert_eq!(program.value(slots.low), 0x246);
        // The `BPLCON3` bank of 175 is 5: the write of the high bits sits after its `BPLCON3`.
        let select = program.instructions()[..usize::from(slots.high)].iter().rev().find_map(|i| match i {
            Instruction::Move { register: 0x106, value } => Some(*value),
            _ => None,
        });
        assert_eq!(select, Some(BPLCON3_BASE | 5 << 13));
        let mut copy = Program::new(&channels());
        copy.copy_colours(&program);
        assert_eq!(copy.value(slots.low), 0x246, "the flower banks are copied too");
        assert_eq!((flower_bplcon4(0), flower_bplcon4(6), flower_bplcon4(7)), (0xE4, 0xEA, 0xE4));
    }

    fn plan(changes: &[Change]) -> Plan {
        let mut plan = Plan { lines: (changes[0].line, 230), ..Plan::EMPTY };
        for change in changes {
            assert!(plan.push(*change));
        }
        plan
    }

    fn change(line: u16, at: u8, value: u16) -> Change {
        Change { line, at, value, limit: 600 }
    }

    #[test]
    fn a_plan_placed_in_cleared_memory_is_the_empty_plan() {
        let mut memory = core::mem::MaybeUninit::<Plan>::zeroed();
        // SAFETY: cleared, as `place` wants; then every field has a value.
        let plan = unsafe {
            Plan::place(memory.as_mut_ptr());
            memory.assume_init()
        };
        assert_eq!(plan, Plan::EMPTY);
    }

    #[test]
    fn a_plan_copied_from_another_says_the_same_banks_with_old_changes_left_behind() {
        let mut long = Plan { lines: (10, 90), blind: 3, ..Plan::EMPTY };
        for line in 10..20 {
            assert!(long.push(change(line, 40, 0xE7)));
        }
        let mut short = Plan { lines: (20, 60), ..Plan::EMPTY };
        assert!(short.push(change(20, 8, 0x47)));
        let mut written = Plan::EMPTY;
        written.copy_from(&long);
        assert!(written.same(&long));
        written.copy_from(&short);
        assert!(written.same(&short) && !written.same(&long));
        assert_eq!(written.changes(), [change(20, 8, 0x47)]);
    }

    #[test]
    fn the_pair_changes_go_in_the_fixed_places_and_the_rest_in_the_blocks_around_line_255() {
        let mut program = Program::new(&channels());
        let top = 44;
        let wrap = program.wrap_index(top);
        assert_eq!(program.instructions()[wrap], Instruction::Wait { line: WRAP_LINE, at: 0 });
        // In the band of row 96: the point of 96, the start and the point of 97 in the fixed slots
        // of the reload; row 98 in the block. Then a change past beam line 255.
        let changes = [
            change(90, 0, 0xE5),
            change(96, 120, 0xE7),
            change(97, 0, 0xE5),
            change(97, 122, 0xE7),
            change(98, 0, 0xE5),
            change(98, 118, 0xE7),
            change(220, 0, 0xE8),
        ];
        let plan = plan(&changes);
        let mut words = Vec::new();
        let placed = program.pair(top, &plan, |at, word| words.push((at, word)));
        let mut list = [0_u16; LIST_WORDS];
        let length = raw(&program, top, 0, |at, word| list[at] = word);
        assert!(words.iter().all(|(at, word)| *at < length && list[*at] == *word), "the changed words");
        assert_eq!(program.value(2), BPLCON4_BANKS, "unchanged at the top");
        let entry = program.entries()[6];
        assert_eq!((entry.line, entry.reload), (96, true));
        let slots: Vec<(Instruction, u16)> = entry
            .slots
            .iter()
            .map(|(wait, switch)| (program.instructions()[usize::from(*wait)], program.value(*switch)))
            .collect();
        assert_eq!(
            slots,
            [
                (Instruction::Wait { line: 96, at: 120 }, 0xE7),
                (Instruction::Wait { line: 97, at: 0 }, 0xE5),
                (Instruction::Wait { line: 97, at: 122 }, 0xE7)
            ]
        );
        assert_eq!(placed.blocks[5], (0, 1), "row 90 in the block of row 80");
        assert_eq!(placed.blocks[6], (4, 6), "row 98 in the block of the band");
        let after = SPLITS.iter().position(|line| *line == 212).unwrap();
        assert_eq!(placed.blocks[after], (6, 7), "row 220 in the block of row 212");
        assert!(
            placed
                .blocks
                .iter()
                .enumerate()
                .all(|(at, (from, to))| [5, 6, after].contains(&at) || from == to)
        );
        assert_eq!(placed.late, 0);
        // The bank at the start of the entries' rows follows the changes, only in the pair's rows.
        assert_eq!(program.value(program.entries()[7].start), 0xE7);
        assert_eq!(program.value(program.entries()[after + 1].start), 0xE8);
        assert_eq!(program.value(program.entries()[4].start), BPLCON4_BANKS, "before the pair");
        let bottom = program.entries()[ENTRIES - 1];
        assert_eq!(program.value(bottom.start), BPLCON4_BANKS, "after the pair");
        // Without a pair nothing changes.
        words.clear();
        let placed = program.pair(top, &Plan::EMPTY, |at, word| words.push((at, word)));
        assert!(placed.blocks.iter().all(|(from, to)| from == to));
        assert_eq!(words, []);
        // A single bank: one change at the start of the first row.
        let placed = program.pair(top, &Plan::single((100, 120), 0xEF), |at, word| words.push((at, word)));
        assert_eq!(placed.blocks[6], (0, 1));
        assert_eq!(program.value(program.entries()[7].start), 0xEF);
        raw(&program, top, 0, |at, word| list[at] = word);
        assert!(words.iter().all(|(at, word)| list[*at] == *word));
        assert_eq!(Program::EMPTY.wrap_index(top), usize::MAX);
    }

    #[test]
    fn a_change_the_copper_cannot_reach_in_time_is_counted_late() {
        let mut program = Program::new(&channels());
        // The point of the first row of a band at x = 0: the reload has already started.
        let mut early = change(96, 64, 0xE7);
        early.limit = 0;
        let placed = program.pair(44, &plan(&[early]), |_, _| {});
        assert_eq!(placed.late, 1);
        // The same point in the middle of the field arrives in time, also in the next row: from pixel 272.
        let middle = Change { limit: 272, ..change(97, 130, 0xE7) };
        let placed =
            program.pair(44, &plan(&[change(96, 130, 0xE7), change(97, 0, 0xE5), middle]), |_, _| {});
        assert_eq!(placed.late, 0);
        // At the start of a row the limit is the first pixel of the flower.
        let start = Change { limit: 140, ..change(100, 0, 0xE7) };
        assert_eq!(program.pair(44, &plan(&[start]), |_, _| {}).late, 0);
    }

    #[test]
    fn each_real_list_jumps_to_its_own_blocks_from_the_same_page() {
        let mut program = Program::new(&channels());
        let lows: [u16; ENTRIES] = core::array::from_fn(|entry| 0x1000 + 6 * u16::try_from(entry).unwrap());
        program.set_jumps(0, 0x0003, lows);
        program.set_jumps(1, 0x0003, lows.map(|low| low + 0x800));
        let entry = program.entries()[4];
        for list in 0..2 {
            let mut words = [0_u16; LIST_WORDS];
            raw(&program, 44, list, |at, word| words[at] = word);
            let at = 2 * usize::from(entry.hook);
            assert_eq!(
                words[at..at + 6],
                [0x084, 3, 0x086, lows[4] + 0x800 * u16::try_from(list).unwrap(), 0x08A, 0]
            );
        }
        let (word, value) = program.jump(44, 1, 4, 0x2222).unwrap();
        assert_eq!((word, value), (2 * usize::from(entry.hook) + 3, 0x2222));
        assert_eq!(program.jump(44, 1, 4, 0x2222), None, "does not change");
        let late = program.entries()[ENTRIES - 1];
        let (word, _) = program.jump(44, 0, ENTRIES - 1, 1).unwrap();
        assert_eq!(word, 2 * usize::from(late.hook) + 3 + 2, "after the wait for line 255");
    }

    #[test]
    fn the_block_before_the_first_line_past_255_returns_to_the_wait_of_line_255() {
        let mut program = Program::new(&channels());
        let top = 44;
        let mut list = [0_u16; LIST_WORDS];
        raw(&program, top, 0, |at, word| list[at] = word);
        let before = SPLITS.iter().position(|line| *line == WRAP_LINE).unwrap() - 1;
        let back = program.resume(top, before);
        assert_eq!(list[back..back + 4], [0xFFDF, 0xFFFE, 0x0001, 0xFFFE]);
        // The others return to the instruction after the jump.
        let back = program.resume(top, before + 1);
        let hook = usize::from(program.entries()[before + 1].hook);
        assert_eq!(back, 2 * (hook + 3) + 2);
        let back = program.resume(top, 3);
        assert_eq!(list[back] & 1, 1, "the wait of the next entry");
        assert_eq!(back, 2 * usize::from(program.entries()[3].hook + 3));
    }

    #[test]
    fn the_bloom_and_sprite_colours_are_rewritten_where_the_list_has_them_around_line_255() {
        let mut program = Program::new(&channels());
        program.set(Colour::Screen(BLOOM_FIRST), [0x12, 0x34, 0x56]);
        program.set(Colour::Screen(SPRITE_FIRST + 7), [0xAB, 0xCD, 0xEF]);
        for top in [44, 20] {
            let mut list = [0_u16; LIST_WORDS];
            raw(&program, top, 0, |at, word| list[at] = word);
            let mut count = 0;
            program.screen_words(top, |at, word| {
                assert_eq!(list[at], word, "word {at}");
                count += 1;
            });
            assert_eq!(count, 2 * (BLOOM_COUNT + SPRITE_COUNT));
        }
    }

    #[test]
    fn the_program_reloads_one_group_at_the_start_of_every_band() {
        let program = Program::new(&channels());
        let waits: Vec<u16> = program
            .instructions()
            .iter()
            .filter_map(|instruction| match instruction {
                Instruction::Wait { line, .. } => Some(*line),
                _ => None,
            })
            .collect();
        // At the top row 0; each band waits for its row, and in the reload the pair's three fixed
        // slots; then row 212, beam line 256, and the row after the field.
        let mut expected = vec![0, 0];
        expected.extend((1..16).flat_map(|band| [band * 16; 4]));
        expected.insert(expected.iter().position(|line| *line == 224).unwrap(), WRAP_LINE);
        expected.push(FLOWER_LINE);
        assert_eq!(waits, expected);
        // After the wait of band 1: the pair's bank, then bank 1, 16 high colours from 16 (slot B),
        // LOCT, 16 low ones, with the three fixed slots after 7, 21 and 24 instructions; then the jump.
        let at =
            program.instructions().iter().position(|i| *i == Instruction::Wait { line: 16, at: 0 }).unwrap();
        let block: Vec<Instruction> = program.instructions()[at + 2..at + 2 + 35 + 6]
            .iter()
            .copied()
            .filter(|i| !matches!(i, Instruction::Wait { .. } | Instruction::Move { register: 0x10C, .. }))
            .collect();
        assert_eq!(program.instructions()[at + 1], Instruction::Move { register: 0x10C, value: 0xEF });
        assert_eq!(block[0], Instruction::Move { register: 0x106, value: 0x2C80 });
        assert_eq!(block[1], Instruction::Move { register: 0x180 + 2 * 16, value: 0 });
        assert_eq!(block[17], Instruction::Move { register: 0x106, value: 0x2E80 });
        assert_eq!(block[34], Instruction::Move { register: 0x106, value: 0x0C80 });
        assert_eq!(program.instructions()[at + 2 + 7], Instruction::Wait { line: 16, at: 0 });
        assert_eq!(program.instructions()[at + 2 + 41], Instruction::Move { register: 0x084, value: 0 });
        assert_eq!(program.instructions()[at + 2 + 42], Instruction::Jump { entry: 1 });
        assert!(program.instructions().len() < MAX_INSTRUCTIONS);
    }

    #[test]
    fn the_top_points_the_sprite_channels_and_sets_the_banks() {
        let program = Program::new(&channels());
        let moves = program.instructions();
        let find = |register: u16| {
            moves.iter().find_map(|instruction| match instruction {
                Instruction::Move { register: r, value } if *r == register => Some(*value),
                _ => None,
            })
        };
        assert_eq!(find(0x10C), Some(0x00EF));
        assert_eq!(find(0x128), Some(0x0012));
        assert_eq!(find(0x12A), Some(0x3456));
        assert_eq!(find(0x150), Some(0x2E40));
        assert_eq!(find(0x152), Some(0x2F00));
        assert_eq!(find(0x13C), Some(0x0001));
        assert_eq!(find(0x17A), Some(2));
    }

    #[test]
    fn narrow_system_sprites_are_widened_at_the_top_without_moving_the_colours() {
        let mut program = Program::new(&channels());
        assert_eq!(program.instructions()[1], Instruction::Move { register: 0x1FE, value: 0 });
        let before = program.clone();
        program.widen_sprites(0x0003);
        assert_eq!(program.instructions()[1], Instruction::Move { register: 0x1FC, value: 0x000F });
        program.widen_sprites(0x0001);
        assert_eq!(program.instructions()[1], Instruction::Move { register: 0x1FC, value: 0x000D });
        let changed =
            program.instructions().iter().zip(before.instructions()).filter(|(a, b)| a != b).count();
        assert_eq!(changed, 1, "the colours stay where they are");
    }

    #[test]
    #[allow(clippy::cast_possible_truncation, reason = "a byte from a number below 256")]
    fn colours_lit_a_run_at_a_time_are_those_set_one_at_a_time() {
        let rgb = |seed: usize| -> Rgb {
            core::array::from_fn(|channel| ((seed * 37 + channel * 101) % 256) as u8)
        };
        let light = Veil::new([0xF0, 0xE8, 0xD8], 5);
        let (screen, sprites, flowers): ([Rgb; 32], [Rgb; SPRITE_COUNT], [Rgb; FLOWER_COUNT]) = (
            core::array::from_fn(rgb),
            core::array::from_fn(|index| rgb(index + 40)),
            core::array::from_fn(|index| rgb(index + 80)),
        );
        let mut one = Program::new(&channels());
        let mut run = one.clone();
        for set in 0..SETS {
            let colours: [Rgb; GROUP] = core::array::from_fn(|index| rgb(set * GROUP + index));
            for (index, &colour) in colours.iter().enumerate() {
                one.set(Colour::Painting { set, index }, light.apply(colour));
            }
            if set % 2 == 0 {
                run.light_set(set, Group::Rgb(&colours), light, None);
            } else {
                run.light_set(set, Group::Packed(&colours.map(crate::living::pack)), light, None);
            }
        }
        for (index, &colour) in screen.iter().enumerate().skip(BLOOM_FIRST) {
            one.set(Colour::Screen(index), light.apply(colour));
        }
        for (offset, &colour) in sprites.iter().enumerate() {
            one.set(Colour::Screen(SPRITE_FIRST + offset), light.apply(colour));
        }
        let mut without = one.clone();
        without.light_screen(&screen, &sprites, None, light, None);
        run.light_screen(&screen, &sprites, None, light, None);
        assert_eq!(run, one, "the painting, the bloom and the sprites");
        assert_eq!(without, one);
        for (offset, &colour) in flowers.iter().enumerate() {
            one.set(Colour::Screen(FLOWER_FIRST + offset), light.apply(colour));
        }
        run.light_screen(&screen, &sprites, Some(&flowers), light, None);
        assert_eq!(run, one, "and the flowers, without the transparent ones");
        assert_ne!(one, Program::new(&channels()));
        let mut empty = Program::EMPTY;
        empty.light_set(0, Group::Rgb(&[[255; 3]; GROUP]), light, None);
        empty.light_screen(&screen, &sprites, Some(&flowers), light, None);
        assert_eq!(empty, Program::EMPTY, "a program not built has no instructions to write");
        assert_eq!(Veil::new([16, 32, 48], 12).terms(), (12, [64, 128, 192]));
    }

    #[test]
    #[allow(clippy::cast_possible_truncation, reason = "bytes from numbers below 256")]
    fn colours_lit_into_a_list_of_the_same_shape_make_it_the_list_of_the_program() {
        let light = Veil::new([0xF0, 0xE8, 0xD8], 11);
        let mut program = Program::new(&channels());
        let shape = program.shape();
        for top in [44, 20] {
            let mut list = [0_u16; LIST_WORDS];
            raw(&program, top, 1, |at, word| list[at] = word);
            let screen: [Rgb; 32] = core::array::from_fn(|index| [index as u8, 3, 200]);
            let sprites = [[9, 99, 199]; SPRITE_COUNT];
            let flowers: [Rgb; FLOWER_COUNT] = core::array::from_fn(|index| [7, index as u8, 70]);
            // SAFETY: the list's words, written only here, with the program's instructions.
            let words = Some(unsafe { Words::new(list.as_mut_ptr(), top) });
            for set in 0..SETS {
                program.light_set(set, Group::Rgb(&[[set as u8 * 15, 128, 255]; GROUP]), light, words);
            }
            program.light_screen(&screen, &sprites, Some(&flowers), light, words);
            let mut whole = [0_u16; LIST_WORDS];
            raw(&program, top, 1, |at, word| whole[at] = word);
            assert_eq!(list, whole, "screen at {top}");
        }
        assert_eq!(program.shape(), shape, "values change, not the shape");
        program.widen_sprites(3);
        assert_ne!(program.shape(), shape);
        let widened = program.shape();
        program.rebuild(&channels());
        assert_ne!(program.shape(), widened);
        assert_eq!(Program::EMPTY.shape(), 0);
    }

    #[test]
    fn the_value_of_a_move_is_at_byte_4_of_6() {
        // The assembler of the fades writes it there (`call.s`, `hirahira_light`).
        let mut instructions = [Instruction::Wait { line: 0, at: 0 }; 2];
        instructions[1] = Instruction::Move { register: 0x0180, value: 0xABCD };
        assert_eq!(size_of::<Instruction>(), 6);
        // SAFETY: the instructions as their bytes, only read.
        let bytes = unsafe { core::slice::from_raw_parts(instructions.as_ptr().cast::<u8>(), 12) };
        assert_eq!(bytes[6], 1, "the tag of a MOVE");
        assert_eq!(u16::from_ne_bytes([bytes[10], bytes[11]]), 0xABCD);
        assert_eq!(size_of::<Slots>(), 4);
    }

    #[test]
    fn a_colour_change_rewrites_only_its_two_values() {
        let mut program = Program::new(&channels());
        let before = program.clone();
        program.set(Colour::Painting { set: 5, index: 3 }, [0xAB, 0xCD, 0xEF]);
        let slots = program.colour(Colour::Painting { set: 5, index: 3 }).unwrap();
        assert_eq!((program.value(slots.high), program.value(slots.low)), (0x0ACE, 0x0BDF));
        let changed =
            program.instructions().iter().zip(before.instructions()).filter(|(a, b)| a != b).count();
        assert_eq!(changed, 2);
        // Set 5 is loaded at the start of band 4, in slot A: registers 0–15 of bank 1.
        assert!(matches!(
            program.instructions()[usize::from(slots.high)],
            Instruction::Move { register: 0x186, .. }
        ));
        for colour in [Colour::Screen(24), Colour::Screen(31), Colour::Screen(224), Colour::Screen(255)] {
            let slots = program.colour(colour).unwrap();
            assert!(slots.high < slots.low);
        }
        assert_eq!(program.colour(Colour::Screen(40)), None);
        assert_eq!(program.colour(Colour::Painting { set: 17, index: 0 }), None);
        let still = program.clone();
        program.set(Colour::Screen(3), [1, 2, 3]);
        assert_eq!(program, still, "a colour the list does not carry");
        assert_eq!(program.value(0), 0, "a wait has no value");
        let mut other = Program::new(&[]);
        other.copy_colours(&program);
        let slots = other.colour(Colour::Painting { set: 5, index: 3 }).unwrap();
        assert_eq!((other.value(slots.high), other.value(slots.low)), (0x0ACE, 0x0BDF));
    }

    #[test]
    fn the_value_words_of_a_colour_are_where_the_real_list_has_its_values_around_line_255() {
        let mut program = Program::new(&channels());
        for (set, rgb) in [(0, [0x12, 0x34, 0x56]), (9, [0xAB, 0xCD, 0xEF]), (16, [1, 2, 3])] {
            program.set(Colour::Painting { set, index: 15 }, rgb);
            for top in [44, 20] {
                let mut list = [0_u16; LIST_WORDS];
                raw(&program, top, 0, |at, word| list[at] = word);
                let (high, low) = program.value_words(top, Colour::Painting { set, index: 15 }).unwrap();
                assert_eq!((list[high], list[low]), split(rgb), "set {set}, screen at {top}");
            }
        }
        assert_eq!(program.value_words(44, Colour::Painting { set: SETS, index: 0 }), None);
    }

    #[test]
    fn the_sprite_banks_follow_their_registers() {
        let program = Program::new(&[]);
        let slots = program.colour(Colour::Screen(241)).unwrap();
        assert!(matches!(
            program.instructions()[usize::from(slots.low)],
            Instruction::Move { register: 0x1A2, .. }
        ));
        let slots = program.colour(Colour::Screen(27)).unwrap();
        assert!(matches!(
            program.instructions()[usize::from(slots.high)],
            Instruction::Move { register: 0x1B6, .. }
        ));
    }
}
