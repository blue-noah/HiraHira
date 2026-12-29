//! The hardware sprites for what moves, on the interlaced hires screen: the falling pair on
//! sprites 2+3 and 4+5 attached, 128 pixels wide; the petals of a bloom on sprite 6. Sprites 1 and
//! 7 are free; 0 belongs to the pointer. The flowers at rest and the squares where the pair will
//! land stay in the field ([`crate::field`]). Here is the part that does not touch the system and
//! is tested on the Mac: the colours, the images and the data chains that the sprite DMA reads row
//! by row.
//!
//! **The colours.** `BPLCON4` gives the odd sprites, and the even ones attached to an odd one, a
//! bank of 16 colours, and the even ones bank 224–239 ([`SPARE`]). Two attached sprites have 15
//! colours plus transparent; a single sprite has 3, slots 4 × (n / 2) + 1–3 of its bank. Each
//! flower of the season has its own bank, in colours 64–175, with the frames already in planes in
//! its slots: the pair takes the flower's bank row by row, and where two different flowers are on
//! the same rows the copper switches bank in the middle of the row, in the gap between them
//! ([`plan`]). Only a row without a point between the two flowers makes the pair take a merged
//! bank, 240–255 ([`BANK`]): [`Bank::choose`] picks the 15 colours among the fixed colours of the
//! two flowers when a pair of two kinds is born.
//!
//! **Hires and interlaced.** With `SPRES` at hires in `BPLCON3` a sprite pixel is a screen pixel,
//! and the horizontal position has the lowres half pixel in `SH1`. Vertically the sprites count
//! the rows of the field: one field shows the even rows of the screen, the other the odd ones. So
//! the chains have different rows in each field, and the game rewrites them into Chip RAM every
//! field, before the beam reaches the sprites ([`Chain::segment`]).
//!
//! **The chains.** A sprite's DMA reads the control words, position and height, then the rows of
//! the image, then the control words again: the same sprite is reused further down, after at least
//! one empty row of the field. The copper, with a `UCopList`, points each channel at a dummy row at
//! the top of the screen ([`DUMMY_LINE`]); after that, the whole chain is in our memory.

use crate::copper::{self, Change, Plan};
use crate::field::SIDE;
use crate::formats::CLEAR;
use crate::look::FIELD;
use crate::planar;

/// The first colour of the bank of the odd and attached sprites.
pub const BANK: usize = 240;
/// The first colour of the bank of the even sprites.
pub const SPARE: usize = 224;
/// The three colours of a single sprite, in its bank: from slot 4 × (n / 2) + 1.
#[must_use]
pub const fn single_colours(channel: usize) -> usize {
    4 * (channel / 2) + 1
}
/// The colours of two attached sprites, besides transparent.
pub const SLOTS: usize = 15;
/// The width of a sprite, in pixels: 64, with the `FMODE` the system sets for the pointer.
pub const WIDTH: i16 = 64;
/// The field row, from the first of the screen, of the dummy row that the copper gives each
/// channel.
pub const DUMMY_LINE: i16 = 2;
/// The first screen row where a sprite can start: two field rows after the dummy row, the one in
/// which the DMA reads the control words.
pub const FIRST_ROW: i16 = 2 * (DUMMY_LINE + 2);

/// The colours of a flower of the sheet, pixel by pixel, shifted by one: 0 is transparent, `c +
/// 1` fixed colour `c`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Indexed {
    /// The colours, row by row.
    pub pixels: [[u8; SIDE]; SIDE],
}

impl Indexed {
    /// An empty flower.
    pub const EMPTY: Self = Self { pixels: [[0; SIDE]; SIDE] };

    /// The colours of the cell of a chunky sheet, from the corner, with stride `stride`.
    #[must_use]
    pub fn of(pixels: &[u8], stride: usize) -> Self {
        let mut indexed = Self::EMPTY;
        for (y, row) in indexed.pixels.iter_mut().enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                let colour = pixels.get(y * stride + x).copied().unwrap_or(CLEAR);
                *pixel = if colour == CLEAR { 0 } else { (colour & 63).saturating_add(1).min(63) };
            }
        }
        indexed
    }

    /// How many pixels use each colour, added to `usage`; zero too, the transparent one, which
    /// [`Bank::choose`] does not look at.
    pub fn count(&self, usage: &mut [u32; 64]) {
        for &pixel in self.pixels.as_flattened() {
            usage[usize::from(pixel & 63)] += 1;
        }
    }
}

/// The 15 colours of the bank for a pair: which fixed colour goes into each slot of the bank, and
/// which slot each fixed colour ends up in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bank {
    /// The fixed colour of each slot, from 1 to 15; 0 if the slot is free.
    pub colours: [u8; SLOTS],
    /// The slot of each fixed colour, from 1 to 15; 0 for transparent and the unused colours.
    pub slot: [u8; 64],
}

impl Bank {
    /// Picks at most 15 colours among those used by `usage` pixels, merging the least used into the
    /// nearest in `rgb`, the fixed colours.
    #[must_use]
    pub fn choose<N: Near + ?Sized>(usage: &[u32; 64], rgb: &N) -> Self {
        Self::choose_few(usage, rgb, SLOTS)
    }

    /// Like [`Bank::choose`], but at most `slots` colours, from 1 to 15.
    #[must_use]
    pub fn choose_few<N: Near + ?Sized>(usage: &[u32; 64], rgb: &N, slots: usize) -> Self {
        let slots = slots.clamp(1, SLOTS);
        let mut usage = *usage;
        usage[0] = 0;
        // Where each colour goes: to itself until it is merged.
        let mut target: [u8; 64] = core::array::from_fn(|index| u8::try_from(index).unwrap_or(0));
        // Only the used colours: on the 68020 the choice is made for every new pair, and it counts.
        let mut alive = [0_usize; 64];
        let mut count = 0;
        for index in (1..64).filter(|&index| usage[index] > 0) {
            alive[count] = index;
            count += 1;
        }
        while count > slots {
            // The least used, and among those the highest.
            let Some(at) = (0..count).min_by_key(|&at| (usage[alive[at]], 64 - alive[at])) else {
                break;
            };
            let rare = alive[at];
            alive[at] = alive[count - 1];
            count -= 1;
            let Some(near) =
                alive[..count].iter().copied().min_by_key(|&index| (rgb.distance(rare, index), index))
            else {
                break;
            };
            usage[near] += usage[rare];
            usage[rare] = 0;
            let (rare, near) = (u8::try_from(rare).unwrap_or(0), u8::try_from(near).unwrap_or(0));
            for goes in &mut target {
                if *goes == rare {
                    *goes = near;
                }
            }
        }
        let mut bank = Self { colours: [0; SLOTS], slot: [0; 64] };
        let mut next = 0;
        for index in (1..64).filter(|&index| usage[index] > 0) {
            if let Some(colour) = bank.colours[..slots].get_mut(next) {
                *colour = u8::try_from(index).unwrap_or(0);
                next += 1;
            }
        }
        for (index, goes) in target.iter().enumerate().skip(1) {
            if let Some(slot) = bank.colours.iter().position(|colour| colour == goes) {
                bank.slot[index] = u8::try_from(slot + 1).unwrap_or(0);
            }
        }
        bank
    }

    /// The slot, from 1 to 15, of fixed colour `colour`, or of the bank colour that replaces it; if
    /// `colour` is not in the bank, of the nearest bank colour. 0 if the bank is empty.
    #[must_use]
    pub fn slot_of(&self, colour: u8, rgb: &[[u8; 3]]) -> u8 {
        let colour = usize::from(colour) % 64;
        match self.slot[colour] {
            0 => {
                let used = self.colours.iter().filter(|fixed| **fixed != 0).copied();
                used.min_by_key(|&fixed| distance(rgb, colour, usize::from(fixed)))
                    .map_or(0, |near| self.slot[usize::from(near)])
            }
            slot => slot,
        }
    }

    /// Puts into slot `slot`, from 1 to 15, the colour of [`Bank::slot_of`] for `colour`, swapping
    /// it with the one that was there: the images made afterwards follow the new slots.
    pub fn pin(&mut self, colour: u8, slot: u8, rgb: &[[u8; 3]]) {
        let from = self.slot_of(colour, rgb);
        let (Some(a), Some(b)) = (usize::from(from).checked_sub(1), usize::from(slot).checked_sub(1)) else {
            return;
        };
        if a == b || b >= SLOTS {
            return;
        }
        self.colours.swap(a, b);
        for goes in &mut self.slot {
            if *goes == from {
                *goes = slot;
            } else if *goes == slot {
                *goes = from;
            }
        }
    }
}

/// The distances between the fixed colours: computed from the colours at every choice, or read from a table.
pub trait Near {
    /// The distance between fixed colours `left` and `right`.
    fn distance(&self, left: usize, right: usize) -> u32;
}

impl Near for [[u8; 3]] {
    fn distance(&self, left: usize, right: usize) -> u32 {
        distance(self, left, right)
    }
}

impl<const N: usize> Near for [[u8; 3]; N] {
    fn distance(&self, left: usize, right: usize) -> u32 {
        distance(self, left, right)
    }
}

/// The fixed colours, shifted by one, whose distances are kept in a table: the flowers use only
/// the first 24 ([`Indexed`]), the rest are computed when asked for.
const TABLED: usize = 32;

/// The distances between the fixed colours, computed once per painting: on the 68030 it picks
/// the colours in a fifth of the time. Those between the first [`TABLED`] colours are in a
/// table of 4 KB, the others are computed from the colours, kept here: the table of all 64 took
/// 16 KB, in Chip RAM on the stock A1200, for colours the flowers never use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Distances {
    table: [[u32; TABLED]; TABLED],
    rgb: [[u8; 3]; 64],
    /// How many colours `rgb` has: the distance to one beyond them is `u32::MAX`.
    len: usize,
}

impl Distances {
    /// The distances between the fixed colours `rgb`.
    #[must_use]
    pub fn of(rgb: &[[u8; 3]]) -> Self {
        let mut distances = Self { table: [[0; TABLED]; TABLED], rgb: [[0; 3]; 64], len: 0 };
        distances.fill(rgb);
        distances
    }

    /// Fills them in place.
    pub fn fill(&mut self, rgb: &[[u8; 3]]) {
        self.len = rgb.len().min(self.rgb.len());
        self.rgb[..self.len].copy_from_slice(&rgb[..self.len]);
        for (left, row) in self.table.iter_mut().enumerate() {
            for (right, value) in row.iter_mut().enumerate() {
                *value = distance(rgb, left, right);
            }
        }
    }
}

impl Near for Distances {
    fn distance(&self, left: usize, right: usize) -> u32 {
        match self.table.get(left).and_then(|row| row.get(right)) {
            Some(&value) => value,
            None => distance(&self.rgb[..self.len], left, right),
        }
    }
}

/// The distance between two fixed colours, weighted as the eye sees: green counts more.
fn distance(rgb: &[[u8; 3]], left: usize, right: usize) -> u32 {
    let (Some(left), Some(right)) = (rgb.get(left), rgb.get(right)) else {
        return u32::MAX;
    };
    [2, 4, 3]
        .iter()
        .zip(left.iter().zip(right))
        .map(|(weight, (a, b))| weight * u32::from(a.abs_diff(*b)).pow(2))
        .sum()
}

/// A chunky image for the sprites, `W` pixels wide and `H` rows high: in each pixel the slot in the
/// bank, 0 transparent.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C, align(4))]
pub struct Chunky<const W: usize, const H: usize> {
    /// The rows.
    pub lines: [[u8; W]; H],
    /// The rows in use.
    pub height: usize,
}

#[cfg(test)]
impl<const W: usize, const H: usize> Chunky<W, H> {
    /// An empty image, zero high.
    pub const EMPTY: Self = Self { lines: [[0; W]; H], height: 0 };

    /// Clears the first `height` rows, for a new image.
    pub fn clear(&mut self, height: usize) {
        self.height = height.min(H);
        for line in &mut self.lines[..self.height] {
            *line = [0; W];
        }
    }

    /// Puts a flower with its corner at (`x`, `y`), in the slots of `bank`, over what is there; the
    /// pixels outside are lost.
    pub fn place(&mut self, indexed: &Indexed, bank: &Bank, x: i32, y: i32) {
        for (row, pixels) in indexed.pixels.iter().enumerate() {
            let Some(line) = usize::try_from(y + i32::try_from(row).unwrap_or(0))
                .ok()
                .and_then(|at| self.lines[..self.height].get_mut(at))
            else {
                continue;
            };
            for (column, &pixel) in pixels.iter().enumerate() {
                let slot = bank.slot[usize::from(pixel & 63)];
                let at = usize::try_from(x + i32::try_from(column).unwrap_or(0)).ok();
                if let (true, Some(target)) = (slot != 0, at.and_then(|at| line.get_mut(at))) {
                    *target = slot;
                }
            }
        }
    }

    /// Puts a small drawing, row by row, with each pixel `scale` × `scale` big: `.` transparent,
    /// `1`–`3` the colours of a single sprite.
    pub fn art(&mut self, rows: &[&str], x: usize, y: usize, scale: usize) {
        for (row, text) in rows.iter().enumerate() {
            for (column, pixel) in text.bytes().enumerate() {
                let value = pixel.wrapping_sub(b'0');
                if !(1..=3).contains(&value) {
                    continue;
                }
                for dy in 0..scale {
                    let Some(line) = self.lines[..self.height].get_mut(y + row * scale + dy) else {
                        continue;
                    };
                    for dx in 0..scale {
                        if let Some(target) = line.get_mut(x + column * scale + dx) {
                            *target = value;
                        }
                    }
                }
            }
        }
    }
}

/// The planes of an image for the sprites: for each row the four planes, `WORDS` words each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strip<const WORDS: usize, const H: usize> {
    /// The rows: per plane, the words from the left.
    pub lines: [[[u16; WORDS]; 4]; H],
    /// The rows in use.
    pub height: usize,
}

impl<const WORDS: usize, const H: usize> Strip<WORDS, H> {
    /// An empty image, zero high.
    pub const EMPTY: Self = Self { lines: [[[0; WORDS]; 4]; H], height: 0 };

    /// Flower `indexed` in the slots of `bank`, with the top left corner: like [`Chunky::place`]
    /// into an empty image and then [`Self::convert`], but without the chunky image, and only the
    /// words the flower covers. On the 68030 it cost about 5 ms per flower, and the pair redoes two
    /// of them at every frame of the birth or of the rotation.
    pub fn flower(&mut self, indexed: &Indexed, bank: &Bank) {
        const WIDE: usize = SIDE.div_ceil(16) * 16;
        self.height = SIDE.min(H);
        for (line, pixels) in self.lines.iter_mut().zip(&indexed.pixels) {
            let mut slots = [0_u8; WIDE];
            for (slot, &pixel) in slots.iter_mut().zip(pixels) {
                *slot = bank.slot[usize::from(pixel & 63)];
            }
            for words in line.iter_mut() {
                for word in words.iter_mut().skip(WIDE / 16) {
                    *word = 0;
                }
            }
            line_planes(line, &slots);
        }
    }

    /// The planes of chunky image `chunky`, `16 × WORDS` wide.
    #[cfg(test)]
    pub fn convert<const W: usize>(&mut self, chunky: &Chunky<W, H>) {
        self.height = chunky.height;
        for (line, pixels) in self.lines.iter_mut().zip(&chunky.lines).take(chunky.height) {
            line_planes(line, pixels);
        }
    }
}

/// The 4 planes of a sprite row from pixels `pixels`, at most `WORDS` words. On the Amiga with the
/// row c2p in assembler, one call per row: planes 4 and 5, which the sprites do not have, go into a
/// scratch word. One call per group of 16 pixels cost twice as much.
fn line_planes<const WORDS: usize>(line: &mut [[u16; WORDS]; 4], pixels: &[u8]) {
    let pixels = &pixels[..pixels.len().min(WORDS * 16) / 16 * 16];
    #[cfg(target_arch = "m68k")]
    {
        let mut spare = [0_u16; WORDS];
        let [a, b, c, d] = line;
        let planes = [
            a.as_mut_ptr(),
            b.as_mut_ptr(),
            c.as_mut_ptr(),
            d.as_mut_ptr(),
            spare.as_mut_ptr(),
            spare.as_mut_ptr(),
        ];
        // SAFETY: each plane has WORDS words, and the groups are at most WORDS.
        unsafe { planar::row6(pixels, &planes) };
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        let [a, b, c, d] = line;
        planar::row(pixels, &mut [a.as_mut_slice(), b.as_mut_slice(), c.as_mut_slice(), d.as_mut_slice()]);
    }
}

/// The `SPRxCTL` bit of the horizontal position at 35 ns, AGA only.
const SH0: u16 = 0x0008;

/// Where the screen is for the sprite DMA: the horizontal position of pixel 0 and the field row of
/// row 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin {
    /// `HSTART` of pixel 0, in lowres pixels.
    pub h: u16,
    /// `VSTART` of row 0, in field rows.
    pub v: u16,
}

impl Origin {
    /// The PAL Intuition screen at the top: `DIWSTRT` at $2C81, so `HSTART` 128 and `VSTART` 44.
    pub const PAL: Self = Self { h: 128, v: 44 };

    /// The control words of a sprite with its corner at hires pixel `x` and at field row `line` from
    /// the top of the screen, `lines` field rows high, attached to the previous one if `attached`.
    #[must_use]
    pub fn control(self, x: i16, line: i16, lines: u16, attached: bool) -> (u16, u16) {
        let hires = (u32::from(self.h) * 2).wrapping_add_signed(i32::from(x));
        let start = u32::from(self.v).wrapping_add_signed(i32::from(line));
        crate::chipset::sprite_control(hires, start, start + u32::from(lines), attached)
    }
}

/// Where a piece goes in a field: which of every two rows, the control words, the first field row
/// and how many, and the first row of the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    /// 0 if the field takes rows `lines.start`, `+ 2`…, 1 if it starts from `lines.start + 1`: also
    /// the variant of the chain in Chip RAM.
    pub variant: u8,
    /// `SPRxPOS` and `SPRxCTL`.
    pub control: (u16, u16),
    /// The first field row.
    pub line: i16,
    /// The rows of the field.
    pub count: usize,
    /// The first row of the strip.
    pub from: usize,
}

impl Placement {
    /// The same piece, half a hires pixel further right if `half`: the 35 ns bit of `SPRxCTL`.
    #[must_use]
    pub const fn shifted(mut self, half: bool) -> Self {
        if half {
            self.control.1 |= SH0;
        }
        self
    }

    /// The piece with rows `lines` of the strip and the first on screen at `(x, top)`, in field
    /// `parity`; nothing if the field has none of its rows.
    #[must_use]
    pub fn of(
        origin: Origin,
        (x, top): (i16, i16),
        lines: core::ops::Range<usize>,
        parity: u8,
        odd: bool,
    ) -> Option<Self> {
        let parity = i16::from(parity & 1);
        // The first screen row of the field, and how many.
        let skip = (parity - top).rem_euclid(2);
        let first = top + skip;
        let available = i16::try_from(lines.len()).unwrap_or(0) - skip;
        let count = (available + 1) / 2;
        if count <= 0 {
            return None;
        }
        let line = first.div_euclid(2);
        Some(Self {
            variant: u8::try_from(skip).unwrap_or(0),
            control: origin.control(x, line, u16::try_from(count).unwrap_or(0), odd),
            line,
            count: usize::try_from(count).unwrap_or(0),
            from: lines.start + usize::try_from(skip).unwrap_or(0),
        })
    }
}

/// What a variant of a chain in Chip RAM holds, apart from the control words: the image, with a
/// number that changes with every new image, and its rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Content {
    /// The number of the image.
    pub image: u32,
    /// The rows of the strip, `lines` of [`Placement::of`].
    pub lines: (u16, u16),
}

/// Where a channel points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// An empty chain, which ends at once.
    Empty,
    /// One of the two variants of its chain.
    Variant(u8),
    /// The rows of an image of the pair, read where they are ([`Write::Direct`]).
    Direct,
}

/// What to write into Chip RAM for a channel, after the vertical blank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Write {
    /// Nothing: Chip RAM is already right.
    Keep,
    /// The channel points to the empty chain.
    Empty,
    /// Only the control words of the variant, which already has the right rows.
    Control {
        /// The variant.
        variant: u8,
        /// `SPRxPOS` and `SPRxCTL`.
        control: (u16, u16),
    },
    /// Only the pointer, to the variant, whose chain was written before the vertical blank
    /// ([`Shown::written_ahead`]).
    Point {
        /// The variant.
        variant: u8,
    },
    /// No chain: the copper points the channel at the first row of the piece in an image
    /// ([`image_word`]) and writes the piece's control words itself, so a new image, a piece
    /// cut by the top of the field or one that moves costs only the four words in the copper
    /// lists.
    Direct {
        /// The address of the first row.
        address: u32,
        /// `SPRxPOS` and `SPRxCTL`.
        control: (u16, u16),
    },
    /// The whole chain, prepared in our memory, in the variant.
    Full {
        /// The variant.
        variant: u8,
        /// What it holds: nothing if it is made of several pieces, which are not reused.
        content: Option<Content>,
        /// `SPRxPOS` and `SPRxCTL` of the first piece.
        control: (u16, u16),
    },
}

impl Write {
    /// Where the channel points after the write; nothing if it does not change.
    #[must_use]
    pub const fn target(&self) -> Option<Target> {
        match *self {
            Self::Keep => None,
            Self::Empty => Some(Target::Empty),
            Self::Direct { .. } => Some(Target::Direct),
            Self::Control { variant, .. } | Self::Point { variant } | Self::Full { variant, .. } => {
                Some(Target::Variant(variant))
            }
        }
    }
}

/// What is in Chip RAM for a channel with a single piece: the two variants of the chain, one for
/// each of the two rows in every two, and where it points. When the piece moves without changing
/// image or rows, rewriting its control words is enough: four bytes instead of the chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    contents: [Option<Content>; 2],
    controls: [(u16, u16); 2],
    target: Target,
}

impl Shown {
    /// At the start: empty variants and the channel on the first, cleared like the empty chain.
    pub const NEW: Self = Self { contents: [None; 2], controls: [(0, 0); 2], target: Target::Variant(0) };

    /// What to write to show `content` at `placement`, or nothing with `None`.
    #[must_use]
    pub fn plan(&self, placement: Option<&Placement>, content: Content) -> Write {
        let Some(placement) = placement else {
            return if self.target == Target::Empty { Write::Keep } else { Write::Empty };
        };
        let variant = placement.variant;
        let index = usize::from(variant & 1);
        if self.contents[index] != Some(content) {
            return Write::Full { variant, content: Some(content), control: placement.control };
        }
        if self.controls[index] == placement.control && self.target == Target::Variant(variant) {
            Write::Keep
        } else {
            Write::Control { variant, control: placement.control }
        }
    }

    /// The variant that `write` can be written into before the vertical blank, while the channel
    /// shows the other one: the DMA does not read it in this field. Nothing for the variant shown,
    /// or for a write that is not a whole chain.
    #[must_use]
    pub fn ahead(&self, write: &Write) -> Option<u8> {
        match *write {
            Write::Full { variant, .. } if self.target != Target::Variant(variant) => Some(variant),
            _ => None,
        }
    }

    /// Remembers whole chain `write`, written into its variant before the vertical blank: the
    /// variant holds it from now, the channel points to it after the vertical blank with
    /// [`Write::Point`], which this returns.
    pub fn written_ahead(&mut self, write: &Write) -> Write {
        let Write::Full { variant, content, control } = *write else {
            return *write;
        };
        let index = usize::from(variant & 1);
        self.contents[index] = content;
        self.controls[index] = control;
        Write::Point { variant }
    }

    /// The variant for a chain that changes every field: the one not shown, so that it can be
    /// written before the vertical blank.
    #[must_use]
    pub fn hidden_variant(&self) -> u8 {
        u8::from(self.target == Target::Variant(0))
    }

    /// Remembers the write just made.
    pub fn apply(&mut self, write: &Write) {
        match *write {
            Write::Keep => {}
            Write::Empty => self.target = Target::Empty,
            Write::Direct { .. } => self.target = Target::Direct,
            Write::Control { variant, control } => {
                self.controls[usize::from(variant & 1)] = control;
                self.target = Target::Variant(variant);
            }
            Write::Point { variant } => self.target = Target::Variant(variant),
            Write::Full { variant, content, control } => {
                let index = usize::from(variant & 1);
                self.contents[index] = content;
                self.controls[index] = control;
                self.target = Target::Variant(variant);
            }
        }
    }
}

/// The words of a row of a 64-pixel-wide sprite: two planes of four words.
const LINE_WORDS: usize = 8;
/// A row in a chain: planes 0 and 1.
pub type Line = [[u16; 4]; 2];

/// The data chain of a channel for a field, as the DMA reads it, in words: the dummy row, then for
/// each piece the control words and the rows, then the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chain<const N: usize> {
    words: [u16; N],
    cursor: usize,
    /// The field row below the last piece: the next one starts at least one row later.
    below: i16,
}

impl<const N: usize> Chain<N> {
    /// An empty chain.
    pub const EMPTY: Self = Self { words: [0; N], cursor: LINE_WORDS, below: i16::MIN };

    /// Prepares a chain in cleared memory, without building it on the stack.
    ///
    /// # Safety
    ///
    /// `chain` points to cleared memory of ours, as big as a chain.
    pub unsafe fn init(chain: *mut Self) {
        // SAFETY: the caller guarantees it; words at zero are already right.
        unsafe {
            core::ptr::addr_of_mut!((*chain).cursor).write(LINE_WORDS);
            core::ptr::addr_of_mut!((*chain).below).write(i16::MIN);
        }
    }

    /// Starts again after the dummy row.
    pub const fn begin(&mut self) {
        self.cursor = LINE_WORDS;
        self.below = i16::MIN;
    }

    fn push(&mut self, value: u16) {
        if let Some(word) = self.words.get_mut(self.cursor) {
            *word = value;
            self.cursor += 1;
        }
    }

    /// The control words, at the 64-bit width: each followed by three empty words.
    fn control(&mut self, (pos, ctl): (u16, u16)) {
        for word in [pos, 0, 0, 0, ctl, 0, 0, 0] {
            self.push(word);
        }
    }

    /// The control words of piece `placement`, before its rows. False, and nothing written, if it
    /// touches the piece above or if there is no room for it and for the end.
    fn open(&mut self, placement: &Placement) -> bool {
        if placement.line <= self.below || self.cursor + LINE_WORDS * (placement.count + 2) > N {
            return false;
        }
        self.control(placement.control);
        self.below = placement.line + i16::try_from(placement.count).unwrap_or(i16::MAX);
        true
    }

    /// Adds a piece of `strip`, rows `lines` with the first on screen at `corner`: only those of
    /// field `parity`. `half` picks the 64-wide half of a 128-wide strip, `odd` planes 2 and 3 of an
    /// attached sprite.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments, reason = "the coordinates of a piece")]
    pub fn segment<const WORDS: usize, const H: usize>(
        &mut self,
        origin: Origin,
        corner: (i16, i16),
        strip: &Strip<WORDS, H>,
        lines: core::ops::Range<usize>,
        parity: u8,
        half: usize,
        odd: bool,
    ) {
        if let Some(placement) = Placement::of(origin, corner, lines, parity, odd) {
            self.put(&placement, strip, half, odd);
        }
    }

    /// Adds piece `placement` of `strip`: the control words, then its rows. Nothing if it touches
    /// the piece above or if there is no room for it and for the end.
    pub fn put<const WORDS: usize, const H: usize>(
        &mut self,
        placement: &Placement,
        strip: &Strip<WORDS, H>,
        half: usize,
        odd: bool,
    ) {
        if !self.open(placement) {
            return;
        }
        let planes = if odd { 2 } else { 0 };
        // There is room, checked above: the rows are copied in blocks of four words, without the
        // check on each word, which on the 68020 cost more than the copy.
        let rows = strip.lines[..strip.height].iter().skip(placement.from).step_by(2).take(placement.count);
        let start = self.cursor;
        let end = start + LINE_WORDS * rows.len();
        for (line, row) in self.words[start..end].as_chunks_mut::<LINE_WORDS>().0.iter_mut().zip(rows) {
            for (slot, plane) in line.as_chunks_mut::<4>().0.iter_mut().zip([planes, planes + 1]) {
                match row[plane].get(4 * half..4 * half + 4) {
                    Some(words) => slot.copy_from_slice(words),
                    None => slot.fill(0),
                }
            }
        }
        self.cursor = end;
    }

    /// Adds piece `placement` with its rows empty, to draw into: nothing as in [`Self::put`].
    pub fn blank(&mut self, placement: &Placement) -> Option<&mut [Line]> {
        if !self.open(placement) {
            return None;
        }
        let start = self.cursor;
        self.cursor += LINE_WORDS * placement.count;
        let rows = self.words[start..self.cursor].as_chunks_mut::<4>().0.as_chunks_mut::<2>().0;
        rows.fill([[0; 4]; 2]);
        Some(rows)
    }

    /// Adds piece `placement` of image `image` ([`fill_image`]), for the odd sprite if `odd`: like
    /// [`Self::put`], with the rows already as the DMA reads them, one after the other.
    pub fn put_image(&mut self, placement: &Placement, image: &[u16], odd: bool) {
        let count = i16::try_from(placement.count).unwrap_or(i16::MAX);
        if placement.line <= self.below || self.cursor + LINE_WORDS * (placement.count + 2) > N {
            return;
        }
        let from = body_at(placement.from, odd) + (placement.from >> 1) * LINE_WORDS;
        let Some(rows) = image.get(from..from + LINE_WORDS * placement.count) else {
            return;
        };
        self.control(placement.control);
        self.below = placement.line + count;
        let start = self.cursor;
        self.words[start..start + rows.len()].copy_from_slice(rows);
        self.cursor = start + rows.len();
    }

    /// Ends the chain: control words at zero.
    pub fn end(&mut self) {
        self.control((0, 0));
    }

    /// The words written, from the dummy row to the end.
    #[must_use]
    pub fn words(&self) -> &[u16] {
        &self.words[..self.cursor.min(N)]
    }
}

/// The part of a sprite `height` high with its corner at `corner` that shows: in the field, and
/// after the dummy row. The corner of the part, and its rows.
#[must_use]
pub fn visible(corner: (i16, i16), height: usize) -> Option<((i16, i16), core::ops::Range<usize>)> {
    let top = FIELD.y.max(FIRST_ROW);
    let skip = usize::try_from(top - corner.1).unwrap_or(0);
    let bottom = usize::try_from(FIELD.bottom() - corner.1).unwrap_or(0).min(height);
    (skip < bottom).then_some(((corner.0, corner.1.max(top)), skip..bottom))
}

/// The rows of a frame of the pair that one field shows: one in two.
pub const BODY_ROWS: usize = SIDE.div_ceil(2);
/// The words of a body: the rows of a frame that one field shows, for one sprite of the attached
/// two, [`LINE_WORDS`] each as the DMA reads them, then the end, control words at zero.
pub const BODY_WORDS: usize = (BODY_ROWS + 1) * LINE_WORDS;
/// The words of an image of the pair in Chip RAM: four bodies, for the even and the odd rows of
/// the frame and for the even and the odd sprite of the attached two ([`body_at`]).
pub const IMAGE_WORDS: usize = 4 * BODY_WORDS;
/// The bytes of an image of the pair.
pub const IMAGE_BYTES: usize = 2 * IMAGE_WORDS;

/// Where the body of the rows of parity `parity` for the odd sprite, if `odd`, starts in an image,
/// in words.
#[must_use]
pub const fn body_at(parity: usize, odd: bool) -> usize {
    (2 * (parity & 1) + odd as usize) * BODY_WORDS
}

/// Writes into `image`, [`IMAGE_WORDS`] long, the bodies of the frame `raw`, unpacked as in the
/// `.hhb`: for each row the four planes, `words` big-endian words each. Planes 0 and 1 go to the
/// even sprite, 2 and 3 to the odd one; each plane becomes four words, the rest at zero.
pub fn fill_image(raw: &[u8], words: usize, image: &mut [u16]) {
    image.fill(0);
    let words = words.min(4);
    for row in 0..SIDE {
        for plane in 0..4 {
            let at = body_at(row, plane >= 2) + (row >> 1) * LINE_WORDS + (plane & 1) * 4;
            for word in 0..words {
                let from = ((row * 4 + plane) * words + word) * 2;
                if let (Some(slot), Some(&[high, low])) = (image.get_mut(at + word), raw.get(from..from + 2))
                {
                    *slot = u16::from_be_bytes([high, low]);
                }
            }
        }
    }
}

/// The word of an image where the channel can start reading piece `placement` of the frame, for
/// the odd sprite if `odd`: the body of the parity of its first row, from that row. Nothing if the
/// piece stops before the last row of its parity, cut below: after it the DMA would not find the
/// end.
#[must_use]
pub const fn image_word(placement: &Placement, odd: bool) -> Option<usize> {
    if placement.from + 2 * placement.count < SIDE {
        return None;
    }
    Some(body_at(placement.from, odd) + (placement.from >> 1) * LINE_WORDS)
}

/// A flower of the pair in a field, for its banks down the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape<'a> {
    /// The top left corner of the image on screen, before the cut above the field.
    pub corner: (i16, i16),
    /// The rows of the image that show, from the first to the last, excluded.
    pub rows: (usize, usize),
    /// Whether it sits half a pixel further right.
    pub half: bool,
    /// `BPLCON4` with its bank.
    pub bank: u16,
    /// The first and the last pixel drawn in each row of the image, outline included; the first
    /// after the last in an empty row.
    pub extents: &'a [[u8; 2]],
}

/// By how many pixels the copper can miss the point where it switches bank in the middle of a
/// row, before or after: measured in Copperline, one pixel either way.
pub const SWITCH_SLACK: i16 = 1;
/// By how many pixels more the new bank can show late: Amiberry-Lite 5.8.10, which the THEA1200 is
/// said to run, applies it 3 or 4 hires pixels after Copperline and the recent WinUAE do, by their
/// sources (issue #235). The point keeps this distance from the right flower where the gap has room.
pub const SWITCH_LATE: i16 = 4;
/// The grid of the copper's points: a wait every 2 colour clocks, 8 hires pixels.
pub const GRID: i16 = 8;
const _: () = assert!(GRID.count_ones() == 1);

/// The colour clock of a wait that switches bank from hires screen pixel `x`, on the grid: a colour
/// clock is 4 pixels wide, and the new bank shows from pixel `4 * at - SWITCH_ORIGIN`
/// ([`copper::SWITCH_ORIGIN`]).
#[must_use]
pub const fn clock_of(x: i16) -> i16 {
    #[allow(clippy::cast_possible_truncation, reason = "248")]
    let origin = copper::SWITCH_ORIGIN as i16;
    (x + origin) / 4
}

/// The grid point at which the copper can go from the bank of a flower that ends at pixel `left`
/// to that of a flower that starts at pixel `right`: at least [`SWITCH_SLACK`] pixels away from both
/// even if the copper is off by one pixel, and [`SWITCH_LATE`] more from the right one if the gap has
/// such a point; halfway through what is left.
#[must_use]
pub fn switch_point(left: i16, right: i16) -> Option<i16> {
    let (low, high) = (left + 1 + SWITCH_SLACK, right - SWITCH_SLACK);
    halfway(low, high - SWITCH_LATE).or_else(|| halfway(low, high))
}

/// The point of the grid between `low` and `high`, included, that is nearest to the middle.
fn halfway(low: i16, high: i16) -> Option<i16> {
    // In every row with two flowers, on every field: worked out by hand, without a list of candidates.
    let middle = (low + high) >> 1;
    let below = middle & !(GRID - 1);
    let above = below + GRID;
    let near = middle - below <= GRID / 2;
    let fits = |point: i16| low <= point && point <= high;
    if fits(below) && (near || !fits(above)) {
        Some(below)
    } else if fits(above) {
        Some(above)
    } else {
        None
    }
}

/// The pair's banks along field `parity` (0 the even rows of the screen): each flower takes its
/// colours from its own bank, row by row, from the start of the first row in which it shows. In a
/// row with two different flowers the bank switches in the middle of the row in the gap between
/// them ([`switch_point`]), and goes back to the left one at the start of the next row. A row
/// without a point leaves the whole row to the left flower, and is counted in [`Plan::blind`].
#[cfg(test)]
#[must_use]
pub fn plan(flowers: [Option<Shape>; 2], parity: u8) -> Plan {
    let mut plan = Plan::EMPTY;
    plan_into(flowers, parity, &mut plan);
    plan
}

/// A flower of [`Shape`] along the rows of a field, for [`plan_into`]: at each field row the image
/// row goes down by two. A flower that is not there has no rows.
#[derive(Clone, Copy)]
struct Lane<'a> {
    /// The image row at row 0 of the field.
    base: i16,
    /// The image rows that show and have extents, from the first to the last, excluded.
    rows: (i16, i16),
    /// The screen pixel of column 0 of the image, for the first pixel and for the last, which also
    /// has the half pixel.
    x: (i16, i16),
    bank: u16,
    extents: &'a [[u8; 2]],
}

impl<'a> Lane<'a> {
    const NONE: Self = Self { base: 0, rows: (0, 0), x: (0, 0), bank: 0, extents: &[] };

    fn of(shape: Option<&Shape<'a>>, parity: i16) -> Self {
        shape.map_or(Self::NONE, |shape| {
            let row = |row: usize| i16::try_from(row).unwrap_or(i16::MAX);
            let end = shape.rows.1.min(shape.extents.len());
            Self {
                base: parity - shape.corner.1,
                rows: (row(shape.rows.0), row(end)),
                x: (shape.corner.0, shape.corner.0 + i16::from(shape.half)),
                bank: shape.bank,
                extents: shape.extents,
            }
        })
    }

    /// The field rows in which the flower has image rows, from the first to the last, excluded.
    fn lines(&self) -> (i16, i16) {
        let line = |row: i16| (row - self.base + 1).div_euclid(2);
        if self.rows.0 < self.rows.1 { (line(self.rows.0), line(self.rows.1)) } else { (0, 0) }
    }

    /// Where it draws in field row `line`, if it draws: the first and the last hires screen pixel
    /// it touches, the half pixel included.
    #[inline]
    fn span(&self, line: i16) -> Option<(i16, i16)> {
        let row = 2 * line + self.base;
        if row < self.rows.0 || row >= self.rows.1 {
            return None;
        }
        let [first, last] = *self.extents.get(row.cast_unsigned() as usize)?;
        (first <= last).then(|| (self.x.0 + i16::from(first), self.x.1 + i16::from(last)))
    }
}

/// Like [`plan`], into `plan`: on the 68030 copying a plan costs almost as much as making it.
///
/// Each row is looked at only where there are two flowers of different banks. Elsewhere, up to the
/// next edge of a flower, all rows give the same bank: only the first with a flower counts, which
/// can change it, and the last, which closes the plan's rows. On the stock A1200 a row cost 100 µs,
/// and a pair one above the other has 40.
pub fn plan_into(flowers: [Option<Shape>; 2], parity: u8, plan: &mut Plan) {
    plan.clear();
    let lines = flowers.iter().flatten().map(|shape| {
        let top = shape.corner.1 + i16::try_from(shape.rows.0).unwrap_or(0);
        let bottom = shape.corner.1 + i16::try_from(shape.rows.1).unwrap_or(0);
        (top, bottom)
    });
    let (Some(top), Some(bottom)) =
        (lines.clone().map(|(top, _)| top).min(), lines.map(|(_, end)| end).max())
    else {
        return;
    };
    let parity = i16::from(parity & 1);
    let pair_lanes = flowers.each_ref().map(|shape| Lane::of(shape.as_ref(), parity));
    let [one, other] = pair_lanes.map(|lane| lane.lines());
    let end = (bottom - parity).div_euclid(2) + 1;
    let mut current = None;
    let mut line = (top - parity).div_euclid(2);
    while line < end {
        let covers = |(from, to): (i16, i16)| from <= line && line < to;
        if covers(one) && covers(other) && pair_lanes[0].bank != pair_lanes[1].bank {
            plan_line(&pair_lanes, line, plan, &mut current);
            line += 1;
            continue;
        }
        let next =
            [one.0, one.1, other.0, other.1].into_iter().filter(|&edge| edge > line).fold(end, i16::min);
        let shows = |line: &i16| pair_lanes.iter().any(|lane| lane.span(*line).is_some());
        if let Some(first) = (line.max(0)..next).find(shows) {
            plan_line(&pair_lanes, first, plan, &mut current);
            if let Some(last) = (first + 1..next).rev().find(shows) {
                plan_line(&pair_lanes, last, plan, &mut current);
            }
        }
        line = next;
    }
}

/// Field row `line` in the plan: the bank at the start of the row, if it changes, and that of the
/// right flower in the middle of the row, if it is different.
#[inline]
fn plan_line(lanes: &[Lane; 2], line: i16, plan: &mut Plan, current: &mut Option<u16>) {
    let [one, other] = lanes;
    let (start, split) = match (one.span(line), other.span(line)) {
        (None, None) => return,
        (Some(span), None) => ((one.bank, span.0), None),
        (None, Some(span)) => ((other.bank, span.0), None),
        (Some(left), Some(right)) if one.bank == other.bank => ((one.bank, left.0.min(right.0)), None),
        (Some(first), Some(second)) => {
            let (left, right) = if first.0 <= second.0 {
                ((first, one.bank), (second, other.bank))
            } else {
                ((second, other.bank), (first, one.bank))
            };
            let point = switch_point(left.0.1, right.0.0);
            plan.blind += u16::from(point.is_none());
            ((left.1, left.0.0), point.map(|point| (point, right.1, right.0.0)))
        }
    };
    let Ok(line) = u16::try_from(line) else {
        return;
    };
    if current.is_none() {
        plan.lines.0 = line;
    }
    plan.lines.1 = line;
    if *current != Some(start.0) {
        let change = Change { line, at: 0, value: start.0, limit: start.1 - SWITCH_SLACK };
        if !plan.push(change) {
            plan.blind += 1;
        }
    }
    *current = Some(start.0);
    if let Some((point, bank, first)) = split {
        let at = u8::try_from(clock_of(point)).unwrap_or(u8::MAX);
        let change = Change { line, at, value: bank, limit: first - SWITCH_SLACK };
        if !plan.push(change) {
            plan.blind += 1;
        }
        *current = Some(bank);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A disc 2·`radius` pixels wide in the centre of an image of 40 rows.
    fn disc(radius: i16) -> [[u8; 2]; SIDE] {
        core::array::from_fn(|row| {
            let dy = i16::try_from(row).unwrap() - 20;
            if dy.abs() >= radius {
                return [0xFF, 0];
            }
            let half = (0..=radius).rev().find(|half| half * half <= radius * radius - dy * dy).unwrap_or(0);
            let half = u8::try_from(half).unwrap();
            [20 - half, 19 + half]
        })
    }

    /// Where screen row `y` of `shape` draws, if it draws: the first and the last hires screen
    /// pixel it touches, the half pixel included.
    pub(super) fn span(shape: &Shape, y: i16) -> Option<(i16, i16)> {
        let row = usize::try_from(y - shape.corner.1).ok()?;
        if !(shape.rows.0..shape.rows.1).contains(&row) {
            return None;
        }
        let [first, last] = *shape.extents.get(row)?;
        (first <= last).then(|| {
            let x = shape.corner.0;
            (x + i16::from(first), x + i16::from(last) + i16::from(shape.half))
        })
    }

    #[test]
    fn the_point_is_the_one_of_the_grid_nearest_to_the_middle() {
        for low in -40..60_i16 {
            for high in low - 3..low + 40 {
                let middle = (low + high).div_euclid(2);
                let nearest = (low..=high).filter(|x| x % GRID == 0).min_by_key(|x| (x - middle).abs());
                assert_eq!(halfway(low, high), nearest, "{low} {high}");
            }
        }
    }

    /// The plan as [`plan_into`] made it before the cache round: the reference.
    fn reference(flowers: [Option<Shape>; 2], parity: u8, plan: &mut Plan) {
        plan.clear();
        let lines = flowers.iter().flatten().map(|shape| {
            let top = shape.corner.1 + i16::try_from(shape.rows.0).unwrap_or(0);
            let bottom = shape.corner.1 + i16::try_from(shape.rows.1).unwrap_or(0);
            (top, bottom)
        });
        let (Some(top), Some(bottom)) =
            (lines.clone().map(|(top, _)| top).min(), lines.map(|(_, end)| end).max())
        else {
            return;
        };
        let parity = i16::from(parity & 1);
        let mut current = None;
        for line in (top - parity).div_euclid(2)..=(bottom - parity).div_euclid(2) {
            let y = 2 * line + parity;
            let mut spans =
                flowers.iter().flatten().filter_map(|shape| span(shape, y).map(|span| (span, shape.bank)));
            let (first, second) = (spans.next(), spans.next());
            let (start, split) = match (first, second) {
                (None, _) => continue,
                (Some((span, bank)), None) => ((bank, span.0), None),
                (Some((one, bank)), Some((other, other_bank))) if bank == other_bank => {
                    ((bank, one.0.min(other.0)), None)
                }
                (Some(one), Some(other)) => {
                    let (left, right) = if one.0.0 <= other.0.0 { (one, other) } else { (other, one) };
                    let point = switch_point(left.0.1, right.0.0);
                    plan.blind += u16::from(point.is_none());
                    ((left.1, left.0.0), point.map(|point| (point, right.1, right.0.0)))
                }
            };
            let Ok(line) = u16::try_from(line) else {
                continue;
            };
            if current.is_none() {
                plan.lines.0 = line;
            }
            plan.lines.1 = line;
            if current != Some(start.0) {
                let change = Change { line, at: 0, value: start.0, limit: start.1 - SWITCH_SLACK };
                if !plan.push(change) {
                    plan.blind += 1;
                }
            }
            current = Some(start.0);
            if let Some((point, bank, first)) = split {
                let at = u8::try_from(clock_of(point)).unwrap_or(u8::MAX);
                let change = Change { line, at, value: bank, limit: first - SWITCH_SLACK };
                if !plan.push(change) {
                    plan.blind += 1;
                }
                current = Some(bank);
            }
        }
    }

    #[test]
    fn the_plan_is_the_one_of_the_reference_for_any_pair() {
        // Empty rows in the middle of the flower too: a ring, and random rows.
        let mut ring = disc(18);
        for row in [12, 13, 20, 27] {
            ring[row] = [0xFF, 0];
        }
        let mut holes = disc(14);
        for row in (3..SIDE).step_by(5) {
            holes[row] = [0xFF, 0];
        }
        let discs = [disc(16), disc(9), disc(19), [[0xFF, 0]; SIDE], ring, holes];
        let mut random = 11_u32;
        let mut next = |below: u32| {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (random >> 16) % below
        };
        for _ in 0..100_000 {
            let flower = |next: &mut dyn FnMut(u32) -> u32| {
                (next(6) > 0).then(|| {
                    let corner =
                        (i16::try_from(next(400)).unwrap() - 40, i16::try_from(next(300)).unwrap() - 60);
                    let from = usize::try_from(next(12)).unwrap();
                    let to = usize::try_from(next(44)).unwrap().max(from);
                    let banks = [0xE6, 0xE9, 0xEC];
                    Shape {
                        corner,
                        rows: (from, to),
                        half: next(2) == 0,
                        bank: banks[usize::try_from(next(3)).unwrap()],
                        extents: &discs[usize::try_from(next(6)).unwrap()],
                    }
                })
            };
            let flowers = [flower(&mut next), flower(&mut next)];
            let parity = u8::try_from(next(2)).unwrap();
            let mut want = Plan::EMPTY;
            reference(flowers, parity, &mut want);
            let made = plan(flowers, parity);
            assert!(made.same(&want), "{flowers:?} {parity}");
        }
    }

    fn shape(corner: (i16, i16), bank: u16, extents: &[[u8; 2]]) -> Shape<'_> {
        Shape { corner, rows: (0, SIDE), half: false, bank, extents }
    }

    #[test]
    fn the_point_is_on_the_grid_in_the_gap_and_far_from_the_right_flower_if_it_can() {
        assert_eq!(switch_point(100, 120), Some(104));
        assert_eq!(switch_point(100, 130), Some(112));
        // Point 112 is as near the middle, but a bank 4 pixels late would show on the right flower.
        assert_eq!(switch_point(100, 116), Some(104));
        // With no room for a late bank, the point there is.
        assert_eq!(switch_point(106, 115), Some(112));
        assert_eq!(switch_point(100, 105), Some(104));
        assert_eq!(switch_point(100, 103), None);
        // Point 104 would be one pixel from the left flower: if the copper is one pixel early the
        // switch falls on the last pixel of the flower.
        assert_eq!(switch_point(103, 112), None);
        assert_eq!(switch_point(102, 112), Some(104));
        assert_eq!(clock_of(104), 88);
    }

    #[test]
    fn two_different_flowers_side_by_side_change_bank_in_the_gap_and_back_on_every_line() {
        let extents = disc(16);
        let plan =
            plan([Some(shape((152, 100), 0xE6, &extents)), Some(shape((200, 100), 0xE9, &extents))], 0);
        // The disc goes from screen row 105 to 135: rows 53–67 of the even field.
        assert_eq!(plan.lines, (53, 67));
        assert_eq!(plan.blind, 0);
        let changes = plan.changes();
        assert_eq!(changes.len(), 2 * 15);
        // Row 106, fourteen above the centre: the disc starts at pixel 13.
        assert_eq!(changes[0], Change { line: 53, at: 0, value: 0xE6, limit: 152 + 13 - 1 });
        assert!(
            changes[1..]
                .chunks(2)
                .all(|pair| pair[0].value == 0xE9 && i16::from(pair[0].at) == clock_of(192))
        );
        assert!(changes[2..].chunks(2).all(|pair| pair[0].value == 0xE6 && pair[0].at == 0));
        // Every odd row of the screen, but only those in which a flower shows.
        let odd = super::plan(
            [Some(shape((152, 100), 0xE6, &extents)), Some(shape((200, 100), 0xE9, &extents))],
            1,
        );
        assert_eq!(odd.lines, (52, 67));
    }

    #[test]
    fn flowers_of_one_kind_or_alone_take_one_bank_from_their_first_line() {
        let extents = disc(16);
        let same =
            plan([Some(shape((152, 100), 0xE6, &extents)), Some(shape((200, 100), 0xE6, &extents))], 0);
        assert_eq!(same.changes(), &[Change { line: 53, at: 0, value: 0xE6, limit: 164 }]);
        let alone = plan([None, Some(shape((200, 100), 0xE9, &extents))], 0);
        assert_eq!((alone.lines, alone.changes()[0].value, alone.len), ((53, 67), 0xE9, 1));
        assert_eq!(plan([None, None], 0), Plan::EMPTY);
    }

    #[test]
    fn one_above_the_other_changes_bank_at_the_start_of_the_lower_lines() {
        let extents = disc(20);
        let plan =
            plan([Some(shape((152, 100), 0xE6, &extents)), Some(shape((160, 140), 0xE9, &extents))], 0);
        assert_eq!(plan.blind, 0);
        assert_eq!(
            plan.changes()[1..],
            [Change { line: 71, at: 0, value: 0xE9, limit: 160 + 12 - 1 }],
            "{:?}",
            plan.changes()
        );
    }

    #[test]
    fn lines_where_the_flowers_touch_have_no_point_and_stay_to_the_left_one() {
        let extents = disc(20);
        let plan =
            plan([Some(shape((152, 100), 0xE6, &extents)), Some(shape((190, 110), 0xE9, &extents))], 0);
        assert!(plan.blind > 0);
        assert!(plan.changes().iter().all(|change| change.at == 0 || change.value == 0xE9));
    }

    fn grey(level: u8) -> [u8; 3] {
        [level, level, level]
    }

    #[test]
    fn a_pair_with_few_colours_keeps_them_all_in_order() {
        let mut usage = [0; 64];
        usage[30] = 10;
        usage[5] = 3;
        usage[0] = 99;
        let rgb: Vec<[u8; 3]> = (0..64).map(grey).collect();
        let bank = Bank::choose(&usage, rgb.as_slice());
        assert_eq!(bank.colours[..3], [5, 30, 0]);
        assert_eq!((bank.slot[5], bank.slot[30], bank.slot[0], bank.slot[7]), (1, 2, 0, 0));
    }

    #[test]
    fn with_more_than_fifteen_colours_the_rarest_melt_into_their_nearest() {
        let mut usage = [0; 64];
        for (index, count) in usage.iter_mut().enumerate().skip(1).take(18) {
            *count = 100 + u32::try_from(index).unwrap();
        }
        // 4 is rare and close to 3; 10 is rare and close to 11.
        usage[4] = 1;
        usage[10] = 2;
        usage[17] = 3;
        let rgb: Vec<[u8; 3]> = (0..64).map(|index| grey(index * 4)).collect();
        let bank = Bank::choose(&usage, rgb.as_slice());
        assert_eq!(bank.colours.iter().filter(|colour| **colour != 0).count(), SLOTS);
        assert!(!bank.colours.contains(&4) && !bank.colours.contains(&10) && !bank.colours.contains(&17));
        assert!(bank.slot[4] == bank.slot[3] || bank.slot[4] == bank.slot[5]);
        assert!(bank.slot[10] == bank.slot[9] || bank.slot[10] == bank.slot[11]);
        assert!((1..=18).all(|index| (1..=15).contains(&bank.slot[index])), "every colour has a slot");
    }

    #[test]
    fn a_melted_colour_follows_its_nearest_when_that_melts_too() {
        let mut usage = [0; 64];
        for count in usage.iter_mut().skip(1).take(17) {
            *count = 50;
        }
        usage[1] = 1;
        usage[2] = 2;
        // 1 merges into 2, then 2 (now 3 pixels) into 3.
        let rgb: Vec<[u8; 3]> = (0..64).map(|index| grey(index * 4)).collect();
        let bank = Bank::choose(&usage, rgb.as_slice());
        assert_eq!(bank.slot[1], bank.slot[3]);
        assert_eq!(bank.slot[2], bank.slot[3]);
    }

    #[test]
    fn a_pinned_colour_moves_to_its_slot_and_the_images_follow() {
        let mut usage = [0; 64];
        for (index, count) in usage.iter_mut().enumerate().skip(1).take(12) {
            *count = u32::try_from(index).unwrap();
        }
        let rgb: Vec<[u8; 3]> = (0..64).map(|index| grey(index * 4)).collect();
        let mut bank = Bank::choose(&usage, rgb.as_slice());
        assert_eq!(bank.slot_of(5, &rgb), 5);
        bank.pin(5, 9, &rgb);
        assert_eq!((bank.slot[5], bank.colours[8]), (9, 5));
        assert_eq!((bank.slot[9], bank.colours[4]), (5, 9), "the one that was there goes to the slot of 5");
        // A colour that is not there: the nearest, 12.
        assert_eq!(bank.slot_of(14, &rgb), bank.slot[12]);
        bank.pin(14, 10, &rgb);
        assert_eq!(bank.colours[9], 12);
        let before = bank;
        bank.pin(5, 9, &rgb);
        bank.pin(5, 16, &rgb);
        assert_eq!(bank, before, "already there, or a slot that does not exist");
        let empty = Bank { colours: [0; SLOTS], slot: [0; 64] };
        assert_eq!(empty.slot_of(5, &rgb), 0);
        let mut still = empty;
        still.pin(5, 9, &rgb);
        assert_eq!(still, empty);
    }

    #[test]
    fn a_few_colours_are_enough_for_a_bloom() {
        let mut usage = [0; 64];
        for count in usage.iter_mut().skip(1).take(12) {
            *count = 5;
        }
        let rgb: Vec<[u8; 3]> = (0..64).map(|index| grey(index * 4)).collect();
        let bank = Bank::choose_few(&usage, rgb.as_slice(), 7);
        assert_eq!(bank.colours.iter().filter(|colour| **colour != 0).count(), 7);
        assert!((1..=12).all(|index| (1..=7).contains(&bank.slot[index])));
    }

    #[test]
    fn the_table_of_distances_chooses_the_same_colours_as_the_colours_themselves() {
        let rgb: [[u8; 3]; 64] = core::array::from_fn(|index| {
            let index = u8::try_from(index).unwrap();
            [index.wrapping_mul(37), index.wrapping_mul(91), index.wrapping_mul(13)]
        });
        let usage: [u32; 64] = core::array::from_fn(|index| u32::try_from(index * 7 % 11).unwrap());
        let table = Distances::of(&rgb);
        let mut filled = Distances::of(&[]);
        filled.fill(&rgb);
        assert_eq!(filled, table);
        assert_eq!(Bank::choose(&usage, &table), Bank::choose(&usage, rgb.as_slice()));
        assert_eq!(Bank::choose_few(&usage, &table, 7), Bank::choose_few(&usage, &rgb, 7));
        // In the table and beyond it, as computed from the colours; beyond the colours, the most.
        for (left, right) in [(1, 2), (31, 31), (3, 40), (40, 3), (63, 62)] {
            assert_eq!(table.distance(left, right), distance(&rgb, left, right));
        }
        let few = Distances::of(&rgb[..40]);
        assert_eq!(few.distance(3, 39), distance(&rgb, 3, 39));
        assert_eq!(
            (few.distance(3, 40), few.distance(64, 1), few.distance(1, 31)),
            (u32::MAX, u32::MAX, few.table[1][31])
        );
    }

    #[test]
    fn the_flowers_use_only_the_fixed_colours_in_the_table_of_distances() {
        for season in ["spring", "summer", "autumn", "winter"] {
            let path =
                format!("{}/../../assets/build/amiga/blossoms-{season}.hhs", env!("CARGO_MANIFEST_DIR"));
            let file = std::fs::read(path).unwrap();
            let sheet = crate::formats::Sheet::parse(&file).unwrap();
            let mut pixels = vec![0; sheet.pixels()];
            assert_eq!(crate::unpack::unpack(sheet.packed, &mut pixels), Some(pixels.len()));
            let indexed = Indexed::of(&pixels, sheet.width());
            assert!(indexed.pixels.iter().flatten().all(|&colour| usize::from(colour) < TABLED), "{season}");
        }
    }

    #[test]
    fn a_blossom_becomes_bank_slots_then_planes() {
        let mut sheet = vec![CLEAR; SIDE * SIDE];
        sheet[0] = 4;
        sheet[1] = 7;
        let indexed = Indexed::of(&sheet, SIDE);
        assert_eq!(indexed.pixels[0][..3], [5, 8, 0]);
        let mut bank = Bank { colours: [0; SLOTS], slot: [0; 64] };
        bank.slot[5] = 0b0101;
        bank.slot[8] = 0b1010;
        let mut chunky = Chunky::<128, 2>::EMPTY;
        chunky.clear(2);
        chunky.place(&indexed, &bank, 63, 1);
        assert_eq!(chunky.lines[1][63..66], [5, 10, 0]);
        let mut strip = Strip::<8, 2>::EMPTY;
        strip.convert(&chunky);
        assert_eq!(strip.lines[1][0][3], 1, "pixel 63, plane 0");
        assert_eq!(strip.lines[1][1][4], 0x8000, "pixel 64, plane 1");
        assert_eq!(strip.lines[1][2][3], 1);
        assert_eq!(strip.lines[1][3][4], 0x8000);
        chunky.clear(2);
        chunky.art(&[".12", "3"], 0, 0, 2);
        assert_eq!(chunky.lines[1][..6], [0, 0, 1, 1, 2, 2]);
    }

    #[test]
    #[allow(clippy::cast_possible_truncation, reason = "colours below 64")]
    fn a_flower_goes_straight_to_planes_as_through_the_chunky() {
        let sheet: Vec<u8> =
            (0..SIDE * SIDE).map(|at| if at % 7 == 0 { CLEAR } else { (at % 50) as u8 }).collect();
        let indexed = Indexed::of(&sheet, SIDE);
        let mut bank = Bank { colours: [0; SLOTS], slot: [0; 64] };
        for (index, slot) in bank.slot.iter_mut().enumerate() {
            *slot = (index % 16) as u8;
        }
        let mut chunky = Chunky::<64, SIDE>::EMPTY;
        let mut through = Strip::<4, SIDE>::EMPTY;
        let mut straight = Strip::<4, SIDE>::EMPTY;
        straight.lines = [[[0xFFFF; 4]; 4]; SIDE];
        chunky.clear(SIDE);
        chunky.place(&indexed, &bank, 0, 0);
        through.convert(&chunky);
        straight.flower(&indexed, &bank);
        assert_eq!(straight, through);
    }

    #[test]
    fn the_control_words_place_a_hires_sprite_on_a_field_line() {
        // Hires pixel 129 on field row 15: lowres HSTART 192, half pixel in SH1.
        assert_eq!(Origin::PAL.control(129, 15, 20, false), (0x3B60, 0x4F10));
        assert_eq!(Origin::PAL.control(130, 15, 20, true), (0x3B60, 0x4F81));
        // Past beam line 255 the high bits are needed.
        assert_eq!(Origin::PAL.control(0, 240, 20, false), (0x1C40, 0x3006));
    }

    #[test]
    fn each_field_takes_its_own_rows() {
        let mut strip = Strip::<8, 5>::EMPTY;
        strip.height = 5;
        for (row, line) in strip.lines.iter_mut().enumerate() {
            line[0][4] = u16::try_from(row).unwrap() + 1;
            line[2][4] = u16::try_from(row).unwrap() + 11;
        }
        let mut chain = Chain::<64>::EMPTY;
        chain.begin();
        // From screen row 31, five rows: 31–35.
        chain.segment(Origin::PAL, (0, 31), &strip, 0..5, 0, 1, false);
        chain.end();
        let words = chain.words();
        assert_eq!(words[..8], [0; 8], "the dummy row");
        // The even rows 32 and 34, from field row 16.
        assert_eq!(words[8..16], [0x3C40, 0, 0, 0, 0x3E00, 0, 0, 0]);
        assert_eq!(words[16..24], [2, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(words[24], 4);
        assert_eq!(words.len(), 40);
        chain.begin();
        chain.segment(Origin::PAL, (0, 31), &strip, 0..5, 1, 1, true);
        let words = chain.words();
        assert_eq!(words[8..16], [0x3B40, 0, 0, 0, 0x3E80, 0, 0, 0], "31, 33 and 35");
        assert_eq!((words[16], words[24], words[32]), (11, 13, 15));
    }

    /// A frame as unpacked from the `.hhb`, with a different word everywhere, and the same frame
    /// as a strip.
    fn frame() -> (Vec<u8>, Strip<4, SIDE>) {
        let mut raw = Vec::new();
        let mut strip = Strip::<4, SIDE>::EMPTY;
        strip.height = SIDE;
        for (row, line) in strip.lines.iter_mut().enumerate() {
            for (plane, words) in line.iter_mut().enumerate() {
                for (word, value) in words.iter_mut().enumerate().take(3) {
                    *value = u16::try_from(1000 * row + 10 * plane + word + 1).unwrap();
                    raw.extend(value.to_be_bytes());
                }
            }
        }
        (raw, strip)
    }

    #[test]
    fn an_image_holds_the_rows_of_each_field_and_sprite_as_the_dma_reads_them_then_the_end() {
        let (raw, strip) = frame();
        let mut image = [0xAAAA_u16; IMAGE_WORDS];
        fill_image(&raw, 3, &mut image);
        assert_eq!(IMAGE_BYTES, 4 * (20 + 1) * 8 * 2);
        for parity in 0..2 {
            for odd in [false, true] {
                let body = &image[body_at(parity, odd)..body_at(parity, odd) + BODY_WORDS];
                assert_eq!(body[BODY_WORDS - 8..], [0; 8], "the end");
                let planes = if odd { 2 } else { 0 };
                let row = 2 * 7 + parity;
                assert_eq!(
                    body[7 * 8..8 * 8],
                    [strip.lines[row][planes], strip.lines[row][planes + 1]].concat()
                );
            }
        }
        // For every piece that reaches the last row, the same chain as from the strip, and the
        // channel can read it where it is.
        for top in 30..34 {
            for skip in 0..5 {
                for parity in 0..2 {
                    for odd in [false, true] {
                        let placement =
                            Placement::of(Origin::PAL, (12, top), skip..SIDE, parity, odd).unwrap();
                        let (mut from_strip, mut from_image) = (Chain::<400>::EMPTY, Chain::<400>::EMPTY);
                        from_strip.put(&placement, &strip, 0, odd);
                        from_image.put_image(&placement, &image, odd);
                        assert_eq!(from_strip.words(), from_image.words());
                        let at = image_word(&placement, odd).unwrap();
                        assert_eq!(image[at..at + 8 * placement.count], from_strip.words()[16..]);
                        assert_eq!(image[at + 8 * placement.count..][..8], [0; 8], "then the end");
                    }
                }
            }
        }
        // Cut below, the DMA would not find the end: the chain is needed.
        let cut = Placement::of(Origin::PAL, (12, 30), 0..SIDE - 2, 0, false).unwrap();
        assert_eq!(image_word(&cut, false), None);
        let mut chain = Chain::<400>::EMPTY;
        chain.put_image(&cut, &image, false);
        assert_eq!(chain.words().len(), 16 + 8 * 19);
        let mut full = Chain::<24>::EMPTY;
        full.put_image(&cut, &image, false);
        assert_eq!(full.words().len(), 8, "no room");
        let mut short = Chain::<400>::EMPTY;
        short.put_image(&cut, &image[..100], false);
        assert_eq!(short.words().len(), 8, "an image too short");
    }

    #[test]
    fn a_chain_keeps_an_empty_line_between_pieces_and_never_overflows() {
        let mut strip = Strip::<4, 4>::EMPTY;
        strip.height = 4;
        let mut chain = Chain::<48>::EMPTY;
        chain.begin();
        chain.segment(Origin::PAL, (0, 20), &strip, 0..4, 0, 0, false);
        chain.segment(Origin::PAL, (0, 24), &strip, 0..2, 0, 0, false);
        assert_eq!(chain.words().len(), 8 + 8 + 16, "the second touches the first");
        chain.segment(Origin::PAL, (0, 26), &strip, 0..2, 0, 0, false);
        assert_eq!(chain.words().len(), 32, "no room for it and the end");
        chain.begin();
        chain.segment(Origin::PAL, (0, 26), &strip, 0..0, 0, 0, false);
        chain.segment(Origin::PAL, (0, 27), &strip, 0..1, 0, 0, false);
        assert_eq!(chain.words().len(), 8, "no rows in this field, no piece");
    }

    #[test]
    fn a_piece_takes_every_other_row_starting_from_its_field() {
        let even = Placement::of(Origin::PAL, (0, 31), 0..5, 0, false).unwrap();
        assert_eq!((even.variant, even.line, even.count, even.from), (1, 16, 2, 1), "32 and 34");
        let odd = Placement::of(Origin::PAL, (0, 31), 0..5, 1, true).unwrap();
        assert_eq!((odd.variant, odd.line, odd.count, odd.from), (0, 15, 3, 0), "31, 33 and 35");
        assert_eq!(odd.control, Origin::PAL.control(0, 15, 3, true));
        // One row further down, the variants swap.
        assert_eq!(Placement::of(Origin::PAL, (0, 32), 0..5, 0, false).unwrap().variant, 0);
        assert_eq!(Placement::of(Origin::PAL, (0, 26), 0..1, 1, false), None, "no odd row");
    }

    #[test]
    fn half_a_pixel_more_sets_the_35_ns_bit_only() {
        let piece = Placement::of(Origin::PAL, (129, 30), 0..40, 0, false).unwrap();
        let shifted = piece.shifted(true);
        assert_eq!(shifted.control, (piece.control.0, piece.control.1 | 0x0008));
        assert_eq!(piece.shifted(false), piece);
        assert_eq!(
            Shown::NEW.plan(Some(&shifted), Content { image: 1, lines: (0, 40) }).target(),
            Some(Target::Variant(0))
        );
    }

    #[test]
    fn a_whole_chain_for_the_variant_not_shown_is_written_ahead_and_then_only_pointed_at() {
        let content = Content { image: 1, lines: (0, 40) };
        let at = |top| Placement::of(Origin::PAL, (64, top), 0..40, 0, false).unwrap();
        let mut shown = Shown::NEW;
        let first = shown.plan(Some(&at(40)), content);
        assert_eq!(shown.ahead(&first), None, "variant 0 is the one shown");
        shown.apply(&first);
        let other = shown.plan(Some(&at(41)), content);
        assert_eq!(shown.ahead(&other), Some(1));
        let point = shown.written_ahead(&other);
        assert_eq!(point, Write::Point { variant: 1 });
        assert_eq!(point.target(), Some(Target::Variant(1)));
        // Before the pointer moves the variant already holds the chain: a new plan only moves it.
        assert_eq!(
            shown.plan(Some(&at(41)), content),
            Write::Control { variant: 1, control: at(41).control }
        );
        shown.apply(&point);
        assert_eq!(shown.plan(Some(&at(41)), content), Write::Keep);
        assert_eq!(shown.ahead(&Write::Control { variant: 0, control: (0, 0) }), None);
        assert_eq!(shown.written_ahead(&Write::Keep), Write::Keep);
    }

    #[test]
    fn a_chain_that_changes_every_field_takes_the_variant_not_shown() {
        let mut shown = Shown::NEW;
        assert_eq!(shown.hidden_variant(), 1);
        shown.apply(&Write::Point { variant: 1 });
        assert_eq!(shown.hidden_variant(), 0);
        shown.apply(&Write::Empty);
        assert_eq!(shown.hidden_variant(), 0);
    }

    #[test]
    fn a_direct_piece_leaves_the_variants_as_they_are_and_points_elsewhere() {
        let mut shown = Shown::NEW;
        let content = Content { image: 3, lines: (0, 40) };
        let placement = Placement::of(Origin::PAL, (10, 40), 0..40, 0, false).unwrap();
        let full = shown.plan(Some(&placement), content);
        shown.apply(&full);
        let direct = Write::Direct { address: 0x1234, control: (1, 2) };
        assert_eq!(direct.target(), Some(Target::Direct));
        shown.apply(&direct);
        assert_eq!(
            shown.plan(Some(&placement), content),
            Write::Control { variant: 0, control: placement.control },
            "back to the chain, which still has its rows: the pointer goes back to it"
        );
        assert_eq!(shown.plan(None, content), Write::Empty);
    }

    #[test]
    fn a_piece_that_only_moves_rewrites_its_control_words() {
        let content = Content { image: 1, lines: (0, 40) };
        let at = |top| Placement::of(Origin::PAL, (64, top), 0..40, 0, false).unwrap();
        let mut shown = Shown::NEW;
        let first = shown.plan(Some(&at(40)), content);
        assert_eq!(first, Write::Full { variant: 0, content: Some(content), control: at(40).control });
        shown.apply(&first);
        assert_eq!(shown.plan(Some(&at(40)), content), Write::Keep, "still");
        assert_eq!(
            shown.plan(Some(&at(42)), content),
            Write::Control { variant: 0, control: at(42).control },
            "two rows further down: the same variant"
        );
        // One row further down needs the other variant, still empty; then moving it is enough.
        let other = shown.plan(Some(&at(41)), content);
        assert!(matches!(other, Write::Full { variant: 1, .. }));
        shown.apply(&other);
        shown.apply(&Write::Keep);
        assert_eq!(shown.plan(Some(&at(41)), content), Write::Keep);
        assert_eq!(
            shown.plan(Some(&at(43)), content),
            Write::Control { variant: 1, control: at(43).control }
        );
        assert_eq!(
            shown.plan(Some(&at(40)), content),
            Write::Control { variant: 0, control: at(40).control }
        );
        // A new image is rewritten whole.
        assert!(matches!(shown.plan(Some(&at(43)), Content { image: 2, ..content }), Write::Full { .. }));
        // Nothing to show: the empty chain, only once.
        assert_eq!(shown.plan(None, content), Write::Empty);
        shown.apply(&Write::Empty);
        assert_eq!(shown.plan(None, content), Write::Keep);
        assert_eq!(
            shown.plan(Some(&at(41)), content),
            Write::Control { variant: 1, control: at(41).control }
        );
        assert_eq!(
            [Write::Keep, Write::Empty, Write::Control { variant: 1, control: (0, 0) }]
                .map(|write| write.target()),
            [None, Some(Target::Empty), Some(Target::Variant(1))]
        );
    }

    #[test]
    fn only_the_field_shows_sprites() {
        assert_eq!(visible((64, 30), 40), Some(((64, 30), 0..40)));
        assert_eq!(visible((64, FIELD.y - 12), 40), Some(((64, FIELD.y), 12..40)));
        assert_eq!(visible((64, FIELD.y - 40), 40), None);
        assert_eq!(visible((64, FIELD.bottom() - 10), 40), Some(((64, FIELD.bottom() - 10), 0..10)));
        const { assert!(FIELD.y >= FIRST_ROW) };
    }
}

#[cfg(test)]
mod sweep {
    use super::tests::span;
    use super::*;
    use crate::copper;
    use crate::formats::Banks;
    use crate::motion::{TURN, cosine, sine};

    const SEASONS: [&str; 4] = ["spring", "summer", "autumn", "winter"];

    /// The row extents of every frame of every flower of the season, from the real files.
    fn extents(season: &str) -> Vec<Vec<[[u8; 2]; SIDE]>> {
        let path = format!("{}/../../assets/build/amiga/sprites-{season}.hhb", env!("CARGO_MANIFEST_DIR"));
        let file = std::fs::read(path).unwrap();
        let banks = Banks::parse(&file).unwrap();
        (0..usize::from(banks.flowers))
            .map(|flower| {
                (0..usize::from(banks.frames))
                    .map(|frame| {
                        let mut bytes = vec![0; banks.bytes() + 2 * SIDE];
                        crate::unpack::unpack(banks.packed(flower, frame).unwrap(), &mut bytes).unwrap();
                        let mut rows = [[0; 2]; SIDE];
                        for (row, pair) in rows.iter_mut().zip(bytes[banks.bytes()..].chunks(2)) {
                            *row = [pair[0], pair[1]];
                        }
                        rows
                    })
                    .collect()
            })
            .collect()
    }

    /// The row extents of the sway frames of every flower of season `number`, from the second disk.
    fn swaying(number: usize) -> Vec<Vec<[[u8; 2]; SIDE]>> {
        use crate::formats::{Entry, Extras, Sway};
        let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/build/amiga/extras.hhx"));
        let file = file.unwrap();
        let head = Extras::parse(&file).unwrap();
        let entry = (0..usize::from(head.entries))
            .filter_map(|index| head.entry(&file, index))
            .find(|entry| entry.kind == Entry::SWAY && usize::from(entry.season) == number)
            .unwrap();
        let from = usize::try_from(entry.offset).unwrap();
        let sway = Sway::parse(&file[from..from + usize::try_from(entry.length).unwrap()]).unwrap();
        let planes = SIDE * 4 * usize::from(sway.words) * 2;
        let rows = |flower, angle| {
            let mut bytes = vec![0; planes + 2 * SIDE];
            crate::unpack::unpack(sway.packed(flower, angle).unwrap(), &mut bytes).unwrap();
            core::array::from_fn(|row| [bytes[planes + 2 * row], bytes[planes + 2 * row + 1]])
        };
        (0..usize::from(sway.flowers))
            .map(|flower| (0..sway.count()).map(|angle| rows(flower, angle)).collect())
            .collect()
    }

    /// Issue #235: on the THEA1200 the new bank shows up to 4 pixels late.
    #[test]
    fn a_bank_that_shows_late_does_not_touch_the_right_flower_of_a_pair_that_slides() {
        use crate::motion::{PIXEL, roomy};
        let column = i32::from(crate::look::FIELD.x + crate::look::FLOWER_INSET);
        // Where a sliding pair stops along a cell, in half pixels.
        let places: std::collections::BTreeSet<i32> =
            (0..96).map(|half| roomy(column * PIXEL + half * PIXEL / 2) / (PIXEL / 2)).collect();
        for (number, season) in SEASONS.iter().enumerate() {
            let open: Vec<_> = extents(season).iter().map(|frames| vec![frames[0]]).collect();
            for flowers in [open, swaying(number)] {
                // The furthest pixels of each flower in each row, over its frames: the worst gap.
                let widest: Vec<[[u8; 2]; SIDE]> = flowers
                    .iter()
                    .map(|frames| {
                        core::array::from_fn(|row| {
                            let drawn =
                                frames.iter().map(|frame| frame[row]).filter(|[first, last]| first <= last);
                            drawn.fold([0xFF, 0], |far, row| [far[0].min(row[0]), far[1].max(row[1])])
                        })
                    })
                    .collect();
                for (a, left) in widest.iter().enumerate() {
                    for (b, right) in widest.iter().enumerate().filter(|(b, _)| *b != a) {
                        for &place in &places {
                            let (x, half) =
                                (i16::try_from(place / 2).unwrap(), i16::try_from(place % 2).unwrap());
                            for (row, (one, two)) in left.iter().zip(right).enumerate() {
                                if one[0] > one[1] || two[0] > two[1] {
                                    continue;
                                }
                                let end = x + half + i16::from(one[1]);
                                let start = x + crate::look::CELL_WIDTH + i16::from(two[0]);
                                let point = switch_point(end, start).unwrap();
                                assert!(
                                    point + SWITCH_SLACK + SWITCH_LATE <= start && point > end + SWITCH_SLACK,
                                    "{season}, {a} and {b}, row {row}, {place} halves: {end} {point} {start}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    /// The rows without a point of pair `kinds` in frame `frame`, with the satellite at angle
    /// `angle` and the pivot `halves` half pixels from x = 200, in the two fields.
    fn blind(
        all: &[Vec<[[u8; 2]; SIDE]>],
        kinds: (usize, usize),
        frame: usize,
        angle: i32,
        halves: i32,
    ) -> u16 {
        let round = |value: i32, unit: i32| (value + unit / 2).div_euclid(unit);
        // Like `motion`: in 1/256 of a pixel, to the half pixel horizontally and to the pixel vertically.
        let x = 200 * 256 + halves * 128 + 48 * 256 * cosine(angle) / 16_384;
        let y = 200 * 256 - 40 * 256 * sine(angle) / 16_384;
        let satellite = round(x, 128);
        let shape = |corner: (i32, i32), half: bool, kind: usize| Shape {
            corner: (i16::try_from(corner.0).unwrap(), i16::try_from(corner.1).unwrap()),
            rows: (0, SIDE),
            half,
            bank: 0xE4 + u16::try_from(kind).unwrap(),
            extents: &all[kind][frame],
        };
        let shapes = [
            Some(shape((200 + halves / 2, 200), halves % 2 == 1, kinds.0)),
            Some(shape((satellite.div_euclid(2), round(y, 256)), satellite % 2 == 1, kinds.1)),
        ];
        plan(shapes, 0).blind + plan(shapes, 1).blind
    }

    /// The copper reading real list 0 of `program`, with the screen from beam line `top`, and the
    /// entries' blocks as the game writes them: the changes of `plan` placed as `placed` says, then
    /// the return. Each instruction takes [`copper::CLOCKS_PER_INSTRUCTION`] colour clocks, a jump
    /// [`copper::JUMP_CLOCKS`] more; a wait compares the 8 low bits of the beam line. The `MOVE`s of
    /// `BPLCON4`, when they take effect (colour clocks from row 0 of the screen) and the value.
    fn copper_moves(
        program: &copper::Program,
        top: u16,
        plan: &Plan,
        placed: &copper::Placed,
    ) -> Vec<(i32, u16)> {
        use copper::{CLOCKS_PER_INSTRUCTION as STEP, JUMP_CLOCKS, LINE_CLOCKS};
        let mut list = vec![0_u16; copper::LIST_WORDS];
        let length = copper::raw(program, top, 0, |at, word| list[at] = word);
        let screen = top;
        let top = i32::from(top);
        // From the vertical blank: the copper starts before the first row of the screen.
        let mut clock = -20 * LINE_CLOCKS;
        let mut moves = Vec::new();
        let wait = |clock: i32, word: u16| -> i32 {
            let (vp, hp) = (i32::from(word >> 8), i32::from(word & 0xFE));
            let mut at = clock + STEP;
            loop {
                let (line, h) = (at.div_euclid(LINE_CLOCKS), at.rem_euclid(LINE_CLOCKS));
                let v = (top + line) & 0xFF;
                if top + line >= 312 {
                    return i32::MAX / 2;
                }
                if (v, h) >= (vp, hp) {
                    return at;
                }
                at = if v == vp { line * LINE_CLOCKS + hp } else { (line + 1) * LINE_CLOCKS };
            }
        };
        let mut entry = 0;
        let mut at = 0;
        while at + 1 < length {
            let (first, second) = (list[at], list[at + 1]);
            at += 2;
            if first & 1 == 1 {
                if first == 0xFFFF {
                    break;
                }
                clock = wait(clock, first);
                continue;
            }
            match first {
                crate::chipset::registers::BPLCON4 => moves.push((clock, second)),
                0x086 => entry = usize::from(second),
                0x08A => {
                    clock += STEP + JUMP_CLOCKS;
                    let (from, to) = placed.blocks[entry];
                    for change in &plan.changes()[usize::from(from)..usize::from(to)] {
                        clock = wait(clock, copper::wait_word(screen, change.line, change.at));
                        moves.push((clock, change.value));
                        clock += STEP;
                    }
                    clock += 2 * STEP + JUMP_CLOCKS;
                }
                _ => {}
            }
            clock += STEP;
        }
        moves
    }

    /// The pixels of the flowers of `shapes` in field `parity` that the copper of `moves` does not
    /// show with their flower's bank, even if it changes one pixel early or late; without the rows
    /// in which two different flowers leave no point. And how many pixels were looked at.
    fn wrong_pixels(shapes: &[Option<Shape>; 2], parity: u8, moves: &[(i32, u16)]) -> (u32, u32) {
        use copper::LINE_CLOCKS;
        let bank_at = |clock: i32| {
            let after = moves.partition_point(|(at, _)| *at <= clock);
            moves.get(after.wrapping_sub(1)).map_or(copper::BPLCON4_BANKS, |(_, value)| *value)
        };
        let (mut wrong, mut seen) = (0, 0);
        for y in (i16::from(parity)..512).step_by(2) {
            let spans: Vec<((i16, i16), u16)> = shapes
                .iter()
                .flatten()
                .filter_map(|shape| span(shape, y).map(|span| (span, shape.bank)))
                .collect();
            if let [(one, a), (other, b)] = spans[..] {
                let (left, right) = if one.0 <= other.0 { (one, other) } else { (other, one) };
                if a != b && switch_point(left.1, right.0).is_none() {
                    continue;
                }
            }
            for shape in shapes.iter().flatten() {
                let Some((first, last)) = span(shape, y) else { continue };
                for x in first..=last {
                    let line = i32::from(y / 2);
                    let pixel = |x: i16| line * LINE_CLOCKS + (i32::from(x) + copper::SWITCH_ORIGIN) / 4;
                    seen += 1;
                    // Pixel x takes the bank written after the wait at colour clock (x + SWITCH_ORIGIN) / 4.
                    if [x - 1, x, x + 1].iter().any(|x| bank_at(pixel(*x)) != shape.bank) {
                        wrong += 1;
                    }
                }
            }
        }
        (wrong, seen)
    }

    #[test]
    fn every_pixel_of_the_falling_pair_takes_the_bank_of_its_flower_down_the_whole_screen() {
        let all = extents("summer");
        let mut program = copper::Program::new(&[]);
        program.set_jumps(0, 0, core::array::from_fn(|entry| u16::try_from(entry).unwrap()));
        let top = 44;
        let (mut wrong, mut seen, mut late) = (0, 0, 0);
        // The falling pair over the whole screen, every row, turned at every eighth of a turn and to
        // the half pixel: it goes through all the bands, their reloads and beam line 255.
        for (kinds, y) in
            [(1, 2), (4, 0), (2, 5)].into_iter().flat_map(|kinds| (0..500).map(move |y| (kinds, y)))
        {
            for (turn, halves) in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 7), (7, 9)] {
                let angle = turn * TURN / 8;
                // Open, turned by 30° and by 60°, in bud.
                let frame = [0, 4, 5, 3][usize::try_from(turn).unwrap() % 4];
                let round = |value: i32, unit: i32| (value + unit / 2).div_euclid(unit);
                let x = 230 * 256 + halves * 128 + 48 * 256 * cosine(angle) / 16_384;
                let dy = -40 * 256 * sine(angle) / 16_384;
                let satellite = round(x, 128);
                // Like `visible`: only the rows in the field show.
                let field = (i32::from(crate::look::FIELD.y), i32::from(crate::look::FIELD.bottom()));
                let shape = |corner: (i32, i32), half: bool, kind: usize| Shape {
                    corner: (i16::try_from(corner.0).unwrap(), i16::try_from(corner.1).unwrap()),
                    rows: (
                        usize::try_from((field.0 - corner.1).clamp(0, 40)).unwrap(),
                        usize::try_from((field.1 - corner.1).clamp(0, 40)).unwrap(),
                    ),
                    half,
                    bank: copper::flower_bplcon4(kind),
                    extents: &all[kind][frame],
                };
                let shapes = [
                    Some(shape((230 + halves / 2, y), halves % 2 == 1, kinds.0)),
                    Some(shape((satellite.div_euclid(2), y + round(dy, 256)), satellite % 2 == 1, kinds.1)),
                ];
                for parity in 0..2 {
                    let plan = plan(shapes, parity);
                    let placed = program.pair(top, &plan, |_, _| {});
                    late += u32::from(placed.late);
                    let moves = copper_moves(&program, top, &plan, &placed);
                    let (bad, all) = wrong_pixels(&shapes, parity, &moves);
                    wrong += bad;
                    seen += all;
                }
            }
        }
        assert_eq!((wrong, late), (0, 0), "of {seen} pixels");
        assert!(seen > 10_000_000, "{seen}");
    }

    #[test]
    fn two_different_flowers_side_by_side_always_have_a_point_in_every_season() {
        for season in SEASONS {
            let all = extents(season);
            for (one, other) in (0..6).flat_map(|one| (0..6).map(move |other| (one, other))) {
                // Open, and while they are born: to the right and to the left, at every half pixel.
                for (frame, angle, halves) in (0..4).flat_map(|frame| {
                    [0, TURN / 2]
                        .into_iter()
                        .flat_map(move |angle| (0..32).map(move |halves| (frame, angle, halves)))
                }) {
                    assert_eq!(
                        blind(&all, (one, other), frame, angle, halves),
                        0,
                        "{season} {one} {other} {frame}"
                    );
                }
            }
        }
    }

    /// The rows without a point while the pair turns: all the different flowers of every season,
    /// every frame, every degree, every half pixel. For the report: `cargo test --release sweep --
    /// --ignored --nocapture`.
    #[test]
    #[ignore = "a measure, long"]
    fn turning_pairs_without_a_point() {
        let (mut poses, mut without, mut lines, mut worst) = (0_u32, 0_u32, 0_u32, 0);
        let mut by_frame = [0_u32; 6];
        let mut by_degree = [0_u32; 360];
        for season in SEASONS {
            let all = extents(season);
            for (one, other) in (0..6).flat_map(|one| (0..6).map(move |other| (one, other))) {
                if one == other {
                    continue;
                }
                for (frame, degrees, halves) in (0..6).flat_map(|frame| {
                    (0..360).flat_map(move |degrees| (0..32).map(move |halves| (frame, degrees, halves)))
                }) {
                    let blind = blind(&all, (one, other), frame, degrees * TURN / 360, halves);
                    poses += 2;
                    if blind > 0 {
                        without += 1;
                        lines += u32::from(blind);
                        worst = worst.max(blind);
                        by_frame[frame] += 1;
                        by_degree[usize::try_from(degrees).unwrap()] += 1;
                    }
                }
            }
        }
        println!(
            "poses {poses}, with rows without a point {without}, rows {lines}, at most {worst} in a pose"
        );
        println!("per frame {by_frame:?}");
        let tens: Vec<u32> = by_degree.chunks(10).map(|ten| ten.iter().sum()).collect();
        println!("per tens of degrees {tens:?}");
    }
}
