//! The blitter on interleaved planes: the descriptions of the blits, the images with their mask
//! and the blits of a field cell. The hardware is not touched here, and everything is tested on
//! the Mac, also with a model of the blitter in the tests; the queue that sends them to the chip
//! is in `blits.rs`.
//!
//! **Interleaved:** in a line of the screen the 6 planes come one after the other, 80 bytes each
//! ([`Surface`]). A blit of `rows` lines does `rows × 6` of them, one per plane, and goes from
//! one plane to the next with the modulo of a plane's line: a flower is a single blit over all
//! the planes.
//!
//! **The images** ([`Cookie`]) have the image and the mask in the same order, line by line and
//! plane by plane: the mask, the same in all 6 planes, is repeated six times. It costs memory,
//! but it is what makes a flower a single blit. On the right there is always at least one
//! transparent pixel for every pixel of shift: the 40 pixels of a flower in the 3 words of its
//! cell, shifted by 4, the digits with one more word. So the bits that the shift carries from one
//! line into the next are zeros of the mask.
//!
//! **What a blit does:** D = A·B + ¬A·C ([`COOKIE`]): where the mask A is 1 the image B goes,
//! elsewhere what was there stays, C. To copy a rectangle A is not read: it is `0xFFFF`
//! ([`Blit::adat`]), cut by the masks of the first and the last word, which leave the pixels of
//! the neighbouring cells. The masks cut A before the shift; the bits that enter the first word
//! of a blit come from the value written into `BLTADAT` and `BLTBDAT` before starting, zero.
//!
//! **The cells** are 48 pixels wide, three whole words and only those: a cell is copied with A
//! alone, and no blit touches the pixels of the neighbour.
//!
//! **The landing squares** ([`Square`]) sit in an empty cell, with only the painting under them:
//! the blit takes C from the planar painting in Chip RAM, not from the screen, and writes the
//! whole cell in one go, all planes, square and painting together. There is no need to put the
//! painting back first.

use crate::field::{CELL_PIXELS, CELL_WORDS, COLUMNS, INSET, SIDE, Span, Stack};
use crate::formats::CLEAR;
use crate::gusts::{shift, strips};
use crate::look::{Sprite, outline};
use crate::planar::convert;
use crate::stems::{SIDES, STAGES, Side};

/// The planes of the screen.
pub const DEPTH: usize = 6;
/// The bit of a pixel of [`Cookie::line`] that is not transparent: the plane after the screen's,
/// which the conversion gives with the others, and which is the mask.
pub const OPAQUE: u8 = 1 << DEPTH;
/// The minterm D = A·B + ¬A·C.
pub const COOKIE: u16 = 0xCA;
/// The minterm D = A.
const COPY: u16 = 0xF0;
const USE_A: u16 = 1 << 11;
const USE_B: u16 = 1 << 10;
const USE_C: u16 = 1 << 9;
const USE_D: u16 = 1 << 8;

/// A blit, in the order in which `hirahira_blit_next` (`call.s`) writes its registers: 40 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Blit {
    /// `BLTCON0`: the shift of A, the channels and the minterm.
    pub con0: u16,
    /// `BLTCON1`: the shift of B.
    pub con1: u16,
    /// `BLTAFWM`: the mask of the first word of every line, on A.
    pub fwm: u16,
    /// `BLTALWM`: the mask of the last one.
    pub lwm: u16,
    /// `BLTCPT`, `BLTBPT`, `BLTAPT`, `BLTDPT`.
    pub c: u32,
    /// The source B.
    pub b: u32,
    /// The source A.
    pub a: u32,
    /// The destination.
    pub d: u32,
    /// `BLTCMOD`, `BLTBMOD`, `BLTAMOD`, `BLTDMOD`: the bytes skipped at the end of every line.
    pub cmod: i16,
    /// The modulo of B.
    pub bmod: i16,
    /// The modulo of A.
    pub amod: i16,
    /// The modulo of D.
    pub dmod: i16,
    /// `BLTADAT` and `BLTBDAT` before starting: A when it is not read, and the bits that enter
    /// the first word.
    pub adat: u16,
    /// `BLTBDAT`.
    pub bdat: u16,
    /// `BLTSIZV` and `BLTSIZH`: the lines, one per plane, and the words of every line.
    pub lines: u16,
    /// The words.
    pub words: u16,
}

const _: () = assert!(size_of::<Blit>() == 40);

/// A memory of interleaved planes, from address `base`: every line has the 6 planes, one after
/// the other, `row_bytes` long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surface {
    /// The address of the first line.
    pub base: u32,
    /// The bytes of one plane in a line.
    pub row_bytes: u16,
}

#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "sizes of a screen")]
impl Surface {
    /// The bytes of a line, all planes.
    #[must_use]
    pub const fn line(&self) -> u32 {
        self.row_bytes as u32 * DEPTH as u32
    }

    /// The address of word `word` of line `y`, in the first plane.
    #[must_use]
    pub const fn at(&self, word: usize, y: usize) -> u32 {
        self.base + y as u32 * self.line() + 2 * word as u32
    }

    /// The modulo of a blit `words` words wide.
    #[must_use]
    pub const fn modulo(&self, words: usize) -> i16 {
        self.row_bytes as i16 - 2 * words as i16
    }
}

/// A point of a [`Surface`]: the word and the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    /// The memory.
    pub surface: Surface,
    /// The word from the left.
    pub word: usize,
    /// The line.
    pub y: usize,
}

impl Spot {
    const fn address(&self) -> u32 {
        self.surface.at(self.word, self.y)
    }
}

/// An image with its mask, in interleaved planes, `words` words wide and `rows` tall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cookie {
    /// The image: for every line the 6 planes.
    pub image: u32,
    /// The mask, in the same order.
    pub mask: u32,
    /// The words of a line of one plane.
    pub words: u16,
    /// The lines.
    pub rows: u16,
}

impl Cookie {
    /// The bytes of the image, and as many of the mask.
    #[must_use]
    pub const fn bytes(words: usize, rows: usize) -> usize {
        words * 2 * DEPTH * rows
    }

    /// Writes into `image` and `mask` the chunky pixels `pixels`, with lines `stride` long,
    /// `width` wide and `rows` tall, in `words` words: [`CLEAR`] is transparent, the other colours
    /// go through `map` if there is one. Small and out of line: the game uses it only for the
    /// digits, once at the start.
    #[inline(never)]
    #[optimize(size)]
    pub fn build(
        image: &mut [u8],
        mask: &mut [u8],
        (pixels, stride): (&[u8], usize),
        (width, rows): (usize, usize),
        words: usize,
        map: Option<&[u8; 256]>,
    ) {
        for row in 0..rows {
            for group in 0..words {
                let mut chunky = [0_u8; 16];
                let mut bits = 0_u16;
                for (at, pixel) in chunky.iter_mut().enumerate() {
                    let x = group * 16 + at;
                    let colour = if x < width {
                        pixels.get(row * stride + x).copied().unwrap_or(CLEAR)
                    } else {
                        CLEAR
                    };
                    if colour != CLEAR {
                        *pixel = map.map_or(colour, |map| map[usize::from(colour)]);
                        bits |= 0x8000 >> at;
                    }
                }
                let planes = convert(&chunky);
                for (plane, word) in planes.iter().take(DEPTH).enumerate() {
                    let at = ((row * DEPTH + plane) * words + group) * 2;
                    if let (Some(image), Some(mask)) = (image.get_mut(at..at + 2), mask.get_mut(at..at + 2)) {
                        image.copy_from_slice(&word.to_be_bytes());
                        mask.copy_from_slice(&bits.to_be_bytes());
                    }
                }
            }
        }
    }

    /// Writes into `image`, and into `mask` if there is one, a line of a field image, as
    /// [`Cookie::build`] does: `pixels` has the colour in its low [`DEPTH`] bits, and [`OPAQUE`]
    /// where it is not transparent, so one conversion of 16 pixels gives the planes and the mask
    /// together. A pixel at a time, the mask and the transparent colour cost four times as much as
    /// the conversion on the stock A1200: a field image took 2.4 fields. Out of line: inlined, with
    /// the mask and without, it took 220 bytes more of the executable, in Chip RAM.
    #[inline(never)]
    pub fn line(
        pixels: &[u8; CELL_PIXELS],
        image: &mut [u8; Self::LINE],
        mut mask: Option<&mut [u8; Self::LINE]>,
    ) {
        for (group, pixels) in pixels.as_chunks::<16>().0.iter().enumerate() {
            let planes = convert(pixels);
            for (plane, word) in planes.iter().take(DEPTH).enumerate() {
                let at = (plane * CELL_WORDS + group) * 2;
                image[at..at + 2].copy_from_slice(&word.to_be_bytes());
                if let Some(mask) = mask.as_deref_mut() {
                    mask[at..at + 2].copy_from_slice(&planes[DEPTH].to_be_bytes());
                }
            }
        }
    }

    /// The bytes of a line of a field image, or of its mask.
    pub const LINE: usize = Self::bytes(CELL_WORDS, 1);
}

/// The words of a line of one plane of a square's solid colour: as many as those of a cell.
pub const SOLID_WORDS: usize = CELL_WORDS;

/// The square of where a flower will land ([`outline`]) in Chip RAM, in interleaved planes: the
/// mask, with the square in the place of the flower in the cell, [`CELL_WORDS`] words wide; and
/// the solid colour, [`SOLID_WORDS`] wide. The mask gives the shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Square {
    /// The mask.
    pub mask: u32,
    /// The solid colour.
    pub solid: u32,
}

impl Square {
    /// The bytes of a mask.
    pub const MASK_BYTES: usize = Cookie::bytes(CELL_WORDS, SIDE);
    /// The bytes of the solid colour.
    pub const SOLID_BYTES: usize = Cookie::bytes(SOLID_WORDS, SIDE);

    /// Writes into `mask` the mask of the square, in the place of the flower in the cell, the same
    /// in all 6 planes.
    pub fn mask(mask: &mut [u8]) {
        for (row, line) in mask.chunks_mut(Cookie::LINE).take(SIDE).enumerate() {
            let bits: [u16; CELL_WORDS] = core::array::from_fn(|group| {
                (0..16).fold(0, |bits, at| {
                    let x = (group * 16 + at).wrapping_sub(INSET);
                    bits << 1 | u16::from(x < SIDE && outline(x, row))
                })
            });
            for plane in line.chunks_mut(2 * CELL_WORDS) {
                for (word, bits) in plane.as_chunks_mut::<2>().0.iter_mut().zip(bits) {
                    *word = bits.to_be_bytes();
                }
            }
        }
    }

    /// Writes colour `colour` into `solid` on every pixel: in every plane all ones or all zeros.
    /// A line of a plane at a time: a division for every byte, to find its plane, took 6 fields of
    /// the season change on the stock A1200.
    pub fn solid(solid: &mut [u8], colour: u8) {
        for line in solid.chunks_mut(2 * SOLID_WORDS * DEPTH) {
            for (plane, bytes) in line.chunks_mut(2 * SOLID_WORDS).enumerate() {
                bytes.fill(if colour >> plane & 1 == 1 { 0xFF } else { 0 });
            }
        }
    }
}

/// The image of a sprite in the field: a flower with its mask, or a square.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Image {
    /// An image with its mask, on top of what is there.
    Cookie(Cookie),
    /// A landing square, drawn together with the painting underneath.
    Square(Square),
}

impl Blit {
    /// Copies `rows` lines of `words` words from `from` to `to`, all planes: of the first and the
    /// last word only the bits of `masks`. With whole words it reads only A.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "lines and words of a screen")]
    pub const fn copy(from: Spot, to: Spot, words: usize, rows: usize, masks: (u16, u16)) -> Self {
        if masks.0 == 0xFFFF && masks.1 == 0xFFFF {
            // Whole words: A into D is enough, two cycles per word instead of four.
            return Self {
                con0: USE_A | USE_D | COPY,
                con1: 0,
                fwm: 0xFFFF,
                lwm: 0xFFFF,
                c: 0,
                b: 0,
                a: from.address(),
                d: to.address(),
                cmod: 0,
                bmod: 0,
                amod: from.surface.modulo(words),
                dmod: to.surface.modulo(words),
                adat: 0,
                bdat: 0,
                lines: (rows * DEPTH) as u16,
                words: words as u16,
            };
        }
        Self {
            con0: USE_B | USE_C | USE_D | COOKIE,
            con1: 0,
            fwm: masks.0,
            lwm: masks.1,
            c: to.address(),
            b: from.address(),
            a: 0,
            d: to.address(),
            cmod: to.surface.modulo(words),
            bmod: from.surface.modulo(words),
            amod: 0,
            dmod: to.surface.modulo(words),
            adat: 0xFFFF,
            bdat: 0,
            lines: (rows * DEPTH) as u16,
            words: words as u16,
        }
    }

    /// Lines `first` to `first + rows` of the image `cookie` into `to`, shifted right by `shift`
    /// pixels, from 0 to 15: only where the mask is 1.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "lines and words of a screen")]
    pub const fn cookie(cookie: &Cookie, first: usize, rows: usize, to: Spot, shift: u16) -> Self {
        let words = cookie.words as usize;
        let skip = (first * Cookie::bytes(words, 1)) as u32;
        Self {
            con0: (shift & 15) << 12 | USE_A | USE_B | USE_C | USE_D | COOKIE,
            con1: (shift & 15) << 12,
            fwm: 0xFFFF,
            lwm: 0xFFFF,
            c: to.address(),
            b: cookie.image + skip,
            a: cookie.mask + skip,
            d: to.address(),
            cmod: to.surface.modulo(words),
            bmod: 0,
            amod: 0,
            dmod: to.surface.modulo(words),
            adat: 0,
            bdat: 0,
            lines: (rows * DEPTH) as u16,
            words: words as u16,
        }
    }
}

/// Where the field is: the screen and its corner word and line, and the painting under the
/// field, only the field, in planes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    /// The buffer shown and the one being drawn on.
    pub front: Surface,
    /// The hidden buffer.
    pub back: Surface,
    /// The painting under the field, from the corner of the field.
    pub under: Surface,
    /// The word and the line of the field's corner on the screen.
    pub corner: (usize, usize),
}

/// How many pixels a flower is shifted in its cell: the images start at bit 0 of the first word,
/// the flower 4 pixels inside the cell.
pub const FLOWER_SHIFT: u16 = crate::look::FLOWER_INSET.cast_unsigned();

/// Copies a cell from `from` to `to`: the three whole words, with A alone.
fn copy_cell(from: Spot, to: Spot, push: &mut impl FnMut(Blit)) {
    push(Blit::copy(from, to, CELL_WORDS, SIDE, (0xFFFF, 0xFFFF)));
}

/// The square `square` in an empty cell, into `to`, with the painting from `under`: a single blit
/// with C from the painting, the whole cell and all the planes.
#[allow(clippy::cast_possible_truncation, reason = "sizes of a cell")]
const fn square_cell(square: Square, under: Spot, to: Spot) -> Blit {
    Blit {
        con0: USE_A | USE_B | USE_C | USE_D | COOKIE,
        con1: 0,
        fwm: 0xFFFF,
        lwm: 0xFFFF,
        c: under.address(),
        b: square.solid,
        a: square.mask,
        d: to.address(),
        cmod: under.surface.modulo(CELL_WORDS),
        bmod: 0,
        amod: 0,
        dmod: to.surface.modulo(CELL_WORDS),
        adat: 0,
        bdat: 0,
        lines: (SIDE * DEPTH) as u16,
        words: CELL_WORDS as u16,
    }
}

/// The flower `image` in its cell `to`, leaning by `lean` in a gust: in strips, each shifted a pixel
/// more than the one below. Out of line: the cells drawn without it do not pay for it.
#[cold]
#[inline(never)]
fn bent(image: &Cookie, to: Spot, lean: i8, push: &mut dyn FnMut(Blit)) {
    let mut first = 0;
    for (strip, &rows) in strips(lean).iter().enumerate() {
        let rows = usize::from(rows);
        push(Blit::cookie(image, first, rows, Spot { y: to.y + first, ..to }, shift(lean, strip)));
        first += rows;
    }
}

/// The images of the half stems, on each side of a cell ([`Side::ALL`]) in each stage.
pub type Stalks = [[Cookie; STAGES]; SIDES];

/// Where to take a cell from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The buffer shown already has the cell as it is: it is copied.
    Front,
    /// It is redone: the painting, then the flowers.
    Under,
}

/// What is on top of the painting in the two buffers, slot by slot (the cells of the field, the
/// parts of the ema): from this every draw knows whether the slot is already right, whether the
/// other buffer already has it to copy, or whether it must be redone from the painting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Buffers<T: Copy + PartialEq, const N: usize> {
    /// Per buffer, what is in every slot; `None` if there is only the painting or it is not known.
    pub shown: [[Option<T>; N]; 2],
}

impl<T: Copy + PartialEq, const N: usize> Buffers<T, N> {
    /// Two buffers about which nothing is known.
    #[cfg(test)]
    pub const UNKNOWN: Self = Self { shown: [[None; N]; 2] };

    /// A new painting, written afresh into both buffers: there is nothing on top of it any more
    /// in either of them. Forgetting only the buffer that is redrawn first is not enough: the
    /// other would claim it still has the earlier cells, and the first would copy them from
    /// there, that is the bare painting.
    pub fn repaint(&mut self) {
        // In place: a new array would go through the stack.
        self.shown.iter_mut().for_each(|shown| shown.fill(None));
    }

    /// Brings slot `at` of buffer `back` to `want`: nothing if it is already there, otherwise
    /// where to take it from, and marks it.
    /// By reference: on the Amiga every copy of a stack goes through `memcpy`.
    pub fn bring(&mut self, back: usize, at: usize, want: &T) -> Option<Source> {
        let (back, front) = (back & 1, 1 - (back & 1));
        let holds = |shown: &[Option<T>; N]| shown.get(at).and_then(Option::as_ref) == Some(want);
        if holds(&self.shown[back]) {
            return None;
        }
        let source = if holds(&self.shown[front]) { Source::Front } else { Source::Under };
        if let Some(place) = self.shown[back].get_mut(at) {
            *place = Some(*want);
        }
        Some(source)
    }
}

impl Field {
    /// Cell `index` in the hidden buffer, with the blits that `push` adds: copied from the buffer
    /// shown, or redone from the painting with the images of the stack `stack`, taken from
    /// `image`, over its half stems, from `stems`. A square at the bottom of the stack is drawn together with the painting.
    pub fn cell(
        &self,
        index: usize,
        stack: &Stack,
        source: Source,
        image: impl Fn(Sprite) -> Option<Image>,
        stems: &Stalks,
        mut push: impl FnMut(Blit),
    ) {
        let (row, column) = (index / COLUMNS, index % COLUMNS);
        let word = Span::of(column).word;
        let at =
            |surface: Surface, (x, y): (usize, usize)| Spot { surface, word: x + word, y: y + row * SIDE };
        let target = at(self.back, self.corner);
        if source == Source::Front {
            copy_cell(at(self.front, self.corner), target, &mut push);
            return;
        }
        let mut layers = stack.layers().peekable();
        let square =
            layers.peek().filter(|layer| layer.dy == 0).and_then(|layer| match image(layer.sprite) {
                Some(Image::Square(square)) => Some(square),
                _ => None,
            });
        if let Some(square) = square {
            layers.next();
            push(square_cell(square, at(self.under, (0, 0)), target));
        } else {
            copy_cell(at(self.under, (0, 0)), target, &mut push);
        }
        for ((side, stage), stems) in Side::ALL.into_iter().zip(stack.stubs().to_le_bytes()).zip(stems) {
            let Some(stem) = usize::from(stage).checked_sub(1).and_then(|stage| stems.get(stage)) else {
                continue;
            };
            let (word, line) = side.corner();
            let to = Spot { word: target.word + word, y: target.y + line, ..target };
            push(Blit::cookie(stem, 0, usize::from(stem.rows), to, 0));
        }
        for layer in layers {
            let Some(Image::Cookie(image)) = image(layer.sprite) else {
                continue;
            };
            // The lines of the cell the sprite covers, and the first of its own.
            let dy = isize::from(layer.dy);
            let top = dy.max(0).cast_unsigned();
            let bottom = (SIDE.cast_signed() + dy).min(SIDE.cast_signed()).max(0).cast_unsigned();
            if bottom <= top {
                continue;
            }
            let first = (top.cast_signed() - dy).cast_unsigned();
            if stack.lean() != 0 && dy == 0 {
                bent(&image, target, stack.lean(), &mut push);
                continue;
            }
            let to = Spot { y: target.y + top, ..target };
            push(Blit::cookie(&image, first, bottom - top, to, FLOWER_SHIFT));
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::items_after_statements,
    clippy::large_stack_arrays,
    clippy::needless_range_loop,
    reason = "tests on small, known sizes"
)]
pub mod model {
    //! The blitter as the Hardware Reference Manual describes it, as much as the tests need: the
    //! masks on A before the shift, the bits shifted in from the previous word of the same
    //! channel, the moduli at the end of every line.

    use super::{Blit, DEPTH, Surface, USE_A, USE_B, USE_C};

    fn read(memory: &[u8], at: u32) -> u16 {
        let at = at as usize;
        u16::from_be_bytes([memory[at], memory[at + 1]])
    }

    /// Performs the blit `blit` in the memory `memory`, with the addresses as indices.
    pub fn run(blit: &Blit, memory: &mut [u8]) {
        let (ash, bsh) = (u32::from(blit.con0 >> 12), u32::from(blit.con1 >> 12));
        let (mut a, mut b, mut c, mut d) = (blit.a, blit.b, blit.c, blit.d);
        let (mut a_old, mut b_old) = (u32::from(blit.adat), u32::from(blit.bdat));
        let step = |pointer: &mut u32, modulo: i16| *pointer = pointer.wrapping_add_signed(i32::from(modulo));
        for _ in 0..blit.lines {
            for word in 0..blit.words {
                let mut a_new = if blit.con0 & USE_A != 0 { read(memory, a) } else { blit.adat };
                if word == 0 {
                    a_new &= blit.fwm;
                }
                if word + 1 == blit.words {
                    a_new &= blit.lwm;
                }
                let a_word = ((a_old << 16 | u32::from(a_new)) >> ash) as u16;
                a_old = u32::from(a_new);
                let b_new = if blit.con0 & USE_B != 0 { read(memory, b) } else { blit.bdat };
                let b_word = ((b_old << 16 | u32::from(b_new)) >> bsh) as u16;
                b_old = u32::from(b_new);
                let c_word = if blit.con0 & USE_C != 0 { read(memory, c) } else { 0 };
                let minterm = blit.con0 & 0xFF;
                let mut out = 0_u16;
                for bit in 0..16 {
                    let index = (a_word >> bit & 1) << 2 | (b_word >> bit & 1) << 1 | c_word >> bit & 1;
                    out |= (minterm >> index & 1) << bit;
                }
                memory[d as usize..d as usize + 2].copy_from_slice(&out.to_be_bytes());
                for pointer in [&mut a, &mut b, &mut c, &mut d] {
                    *pointer += 2;
                }
            }
            step(&mut a, blit.amod);
            step(&mut b, blit.bmod);
            step(&mut c, blit.cmod);
            step(&mut d, blit.dmod);
        }
    }

    /// The colour of pixel (`x`, `y`) of `surface`.
    #[must_use]
    pub fn pixel(memory: &[u8], surface: Surface, x: usize, y: usize) -> u8 {
        (0..DEPTH).fold(0, |colour, plane| {
            let at = surface.at(x / 16, y) + plane as u32 * u32::from(surface.row_bytes);
            colour | u8::from(read(memory, at) >> (15 - x % 16) & 1 == 1) << plane
        })
    }

    /// Writes pixel (`x`, `y`) of `surface`.
    pub fn put(memory: &mut [u8], surface: Surface, (x, y): (usize, usize), colour: u8) {
        for plane in 0..DEPTH {
            let at = (surface.at(x / 16, y) + plane as u32 * u32::from(surface.row_bytes)) as usize;
            let mut word = u16::from_be_bytes([memory[at], memory[at + 1]]);
            let bit = 0x8000 >> (x % 16);
            if colour >> plane & 1 == 1 {
                word |= bit;
            } else {
                word &= !bit;
            }
            memory[at..at + 2].copy_from_slice(&word.to_be_bytes());
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::items_after_statements,
    clippy::large_stack_arrays,
    clippy::needless_range_loop,
    reason = "tests on small, known sizes"
)]
mod tests {
    use super::model::{pixel, put, run};
    use super::*;
    use crate::field::{self, ROWS};
    use crate::look::{CELL_HEIGHT, CELL_WIDTH, FIELD, FLOWER_INSET, Frame, Placed};

    const SCREEN: Surface = Surface { base: 0, row_bytes: 80 };
    const OTHER: Surface = Surface { base: 80 * 6 * 512, row_bytes: 80 };
    const UNDER: Surface = Surface { base: 2 * 80 * 6 * 512, row_bytes: 36 };
    const COOKIES: u32 = 2 * 80 * 6 * 512 + 36 * 6 * 480;

    fn memory() -> Vec<u8> {
        vec![0; COOKIES as usize + 64 * 1024]
    }

    /// A test flower: a disc with changing colours, transparent outside.
    fn flower(seed: u8) -> Vec<u8> {
        (0..SIDE * SIDE)
            .map(|at| {
                let (x, y) = ((at % SIDE) as i32 - 20, (at / SIDE) as i32 - 21);
                if x * x + y * y < 18 * 18 { (seed + (at % 7) as u8) % 64 } else { CLEAR }
            })
            .collect()
    }

    fn cookie_at(memory: &mut [u8], at: u32, pixels: &[u8], map: Option<&[u8; 256]>) -> Cookie {
        let bytes = Cookie::bytes(CELL_WORDS, SIDE);
        let (image, mask) = memory[at as usize..at as usize + 2 * bytes].split_at_mut(bytes);
        Cookie::build(image, mask, (pixels, SIDE), (SIDE, SIDE), CELL_WORDS, map);
        Cookie { image: at, mask: at + bytes as u32, words: CELL_WORDS as u16, rows: SIDE as u16 }
    }

    fn painting(x: usize, y: usize) -> u8 {
        ((x * 7 + y * 13) % 64) as u8
    }

    /// The light tone of the flower of place `place`, among the flower colours.
    fn tone(place: u8) -> u8 {
        3 + place * 3
    }

    /// The squares of the six places in `memory` from `at`: the mask, then the solid colours.
    #[test]
    fn a_square_is_written_as_a_pixel_at_a_time() {
        let mut mask = vec![1; Square::MASK_BYTES];
        Square::mask(&mut mask);
        for (at, byte) in mask.iter().enumerate() {
            let (row, plane_word, byte_of_word) = (at / Cookie::LINE, at / 2 % CELL_WORDS, at % 2);
            let word = (0..16).fold(0_u16, |bits, x| {
                let x = (plane_word * 16 + x).wrapping_sub(INSET);
                bits << 1 | u16::from(x < SIDE && outline(x, row))
            });
            assert_eq!(*byte, word.to_be_bytes()[byte_of_word], "byte {at}");
        }
        for colour in [0, 1, 0b10_1010, 63] {
            let mut solid = vec![7; Square::SOLID_BYTES];
            Square::solid(&mut solid, colour);
            for (at, byte) in solid.iter().enumerate() {
                let plane = at / (2 * SOLID_WORDS) % DEPTH;
                assert_eq!(
                    *byte,
                    if colour >> plane & 1 == 1 { 0xFF } else { 0 },
                    "colour {colour}, byte {at}"
                );
            }
        }
    }

    fn squares_at(memory: &mut [u8], at: u32) -> Vec<Square> {
        let (mask, solid) = (Square::MASK_BYTES as u32, Square::SOLID_BYTES as u32);
        Square::mask(&mut memory[at as usize..(at + mask) as usize]);
        (0..6_u8)
            .map(|place| {
                let from = at + mask + u32::from(place) * solid;
                Square::solid(&mut memory[from as usize..(from + solid) as usize], tone(place));
                Square { mask: at, solid: from }
            })
            .collect()
    }

    fn field() -> Field {
        Field { front: OTHER, back: SCREEN, under: UNDER, corner: (8, 16) }
    }

    #[test]
    fn a_cookie_keeps_its_pixels_and_masks_the_clear_ones() {
        let mut memory = memory();
        let pixels = flower(5);
        let image = cookie_at(&mut memory, COOKIES, &pixels, None);
        let surface = Surface { base: image.image, row_bytes: 6 };
        let masks = Surface { base: image.mask, row_bytes: 6 };
        for y in 0..SIDE {
            for x in 0..48 {
                let want = if x < SIDE { pixels[y * SIDE + x] } else { CLEAR };
                let (colour, masked) = (pixel(&memory, surface, x, y), pixel(&memory, masks, x, y));
                if want == CLEAR {
                    assert_eq!(masked, 0, "({x}, {y})");
                } else {
                    assert_eq!((colour, masked), (want, 63), "({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn a_copy_moves_every_plane_and_leaves_the_neighbours() {
        let mut memory = memory();
        for y in 0..60 {
            for x in 0..96 {
                put(&mut memory, OTHER, (x, y), painting(x, y));
                put(&mut memory, SCREEN, (x, y), 63 - painting(x, y));
            }
        }
        let blit = Blit::copy(
            Spot { surface: OTHER, word: 2, y: 3 },
            Spot { surface: SCREEN, word: 2, y: 3 },
            3,
            40,
            (0x00FF, 0xFFFF),
        );
        run(&blit, &mut memory);
        for y in 0..60 {
            for x in 0..96 {
                let inside = (40..80).contains(&x) && (3..43).contains(&y);
                let want = if inside { painting(x, y) } else { 63 - painting(x, y) };
                assert_eq!(pixel(&memory, SCREEN, x, y), want, "({x}, {y})");
            }
        }
    }

    #[test]
    fn a_copy_of_whole_words_reads_only_a_and_moves_the_rectangle() {
        let mut memory = memory();
        for y in 0..60 {
            for x in 0..96 {
                put(&mut memory, OTHER, (x, y), painting(x, y));
                put(&mut memory, SCREEN, (x, y), 63 - painting(x, y));
            }
        }
        let blit = Blit::copy(
            Spot { surface: OTHER, word: 1, y: 0 },
            Spot { surface: SCREEN, word: 2, y: 5 },
            3,
            20,
            (0xFFFF, 0xFFFF),
        );
        assert_eq!(blit.con0 & (USE_B | USE_C), 0, "neither B nor C");
        run(&blit, &mut memory);
        for y in 0..60 {
            for x in 0..96 {
                let inside = (32..80).contains(&x) && (5..25).contains(&y);
                let want = if inside { painting(x - 16, y - 5) } else { 63 - painting(x, y) };
                assert_eq!(pixel(&memory, SCREEN, x, y), want, "({x}, {y})");
            }
        }
    }

    const NO_STEMS: Stalks = [[Cookie { image: 0, mask: 0, words: 0, rows: 0 }; STAGES]; SIDES];

    /// The field as it was composed in chunky before the blitter: the painting, then the flowers.
    fn reference(stacks: &[Stack; field::CELLS], images: &[Vec<u8>]) -> Vec<u8> {
        let background: Vec<u8> = (0..field::WIDTH * field::HEIGHT)
            .map(|at| painting(at % field::WIDTH, at / field::WIDTH))
            .collect();
        let mut composed = field::Field { pixels: [0; field::WIDTH * field::HEIGHT] };
        struct Images<'a>(&'a [Vec<u8>]);
        impl field::Art for Images<'_> {
            fn tile(&self, sprite: Sprite) -> Option<field::Tile<'_>> {
                match sprite {
                    Sprite::Blossom { place, .. } => Some(field::Tile::Pixels {
                        pixels: &self.0[usize::from(place)],
                        stride: SIDE,
                        map: None,
                    }),
                    Sprite::Outline { place } => Some(field::Tile::Outline(tone(place))),
                    _ => None,
                }
            }
        }
        for (index, stack) in stacks.iter().enumerate() {
            composed.compose(index, stack, &background, field::WIDTH, &Images(images));
        }
        composed.pixels.to_vec()
    }

    #[test]
    fn after_a_new_painting_a_cell_that_was_in_both_buffers_is_redrawn_not_copied() {
        // The flower at the bottom of the field was in both buffers before the season change.
        let mut buffers = Buffers::<u8, 4>::UNKNOWN;
        assert_eq!(buffers.bring(0, 3, &7), Some(Source::Under));
        assert_eq!(buffers.bring(1, 3, &7), Some(Source::Front));
        assert_eq!(buffers.bring(1, 3, &7), None, "already right");
        // The new painting is written into both buffers: the first one redrawn cannot copy from
        // the other, which has only the painting.
        buffers.repaint();
        assert_eq!(buffers.bring(0, 3, &7), Some(Source::Under));
        assert_eq!(buffers.bring(1, 3, &7), Some(Source::Front), "the other copies the redone buffer");
        assert_eq!(buffers.bring(5, 9, &7), Some(Source::Under), "outside the slots nothing is marked");
    }

    #[test]
    fn cells_drawn_by_the_blitter_match_the_chunky_field() {
        let mut memory = memory();
        let field = field();
        for y in 0..field::HEIGHT {
            for x in 0..field::WIDTH {
                put(&mut memory, UNDER, (x, y), painting(x, y));
            }
        }
        // The screen dirty, outside the field too: outside it must stay as it is.
        for y in 0..512 {
            for x in 0..640 {
                put(&mut memory, SCREEN, (x, y), ((x + y) % 61) as u8);
            }
        }
        let images: Vec<Vec<u8>> = (0..6).map(|seed| flower(seed * 9)).collect();
        let bytes = 2 * Cookie::bytes(CELL_WORDS, SIDE) as u32;
        let cookies: Vec<Cookie> = images
            .iter()
            .enumerate()
            .map(|(at, pixels)| cookie_at(&mut memory, COOKIES + at as u32 * bytes, pixels, None))
            .collect();
        let squares = squares_at(&mut memory, COOKIES + 6 * bytes);
        // Settled flowers, flowers halfway between two cells and two flowers in the same cell, in
        // every column; a square between two settled flowers, and one under a falling flower.
        let mut placed = Vec::new();
        for column in 0..COLUMNS as i16 {
            let place = (column % 6) as u8;
            let sprite = Sprite::Blossom { place, frame: Frame::Open };
            let x = FIELD.x + FLOWER_INSET + column * CELL_WIDTH;
            let row = |row: i16| FIELD.y + row * CELL_HEIGHT;
            placed.push(Placed { sprite, x, y: row(11), skip: 0 });
            let square = Sprite::Outline { place: (place + 2) % 6 };
            placed.push(Placed { sprite: square, x, y: row(10), skip: 0 });
            placed.push(Placed { sprite: square, x, y: row(7), skip: 0 });
            // Squares and flowers alternating in the same row: the neighbouring cells stay right.
            let neighbour = if column % 2 == 0 { square } else { sprite };
            placed.push(Placed { sprite: neighbour, x, y: row(5), skip: 0 });
            placed.push(Placed { sprite, x, y: row(6) + 9, skip: 0 });
            placed.push(Placed { sprite, x, y: row(3) + 7 + column, skip: 0 });
            let other = Sprite::Blossom { place: (place + 1) % 6, frame: Frame::Open };
            placed.push(Placed { sprite: other, x, y: row(3) + 30, skip: 0 });
            placed.push(Placed { sprite: other, x, y: FIELD.y - 25, skip: 0 });
        }
        let mut stacks = field::stacks(&placed);
        // The flowers at the foot of the field lean, from three pixels to the left to two to the right.
        for (lean, stack) in (-3..).zip(&mut stacks[11 * COLUMNS..]) {
            *stack = stack.leaning(lean);
        }
        stacks[11 * COLUMNS] = stacks[11 * COLUMNS].leaning(crate::gusts::MOST);
        let cookie = |sprite: Sprite| match sprite {
            Sprite::Blossom { place, .. } => Some(Image::Cookie(cookies[usize::from(place)])),
            Sprite::Outline { place } => Some(Image::Square(squares[usize::from(place)])),
            _ => None,
        };
        for (index, stack) in stacks.iter().enumerate() {
            field.cell(index, stack, Source::Under, cookie, &NO_STEMS, |blit| run(&blit, &mut memory));
        }
        let want = reference(&stacks, &images);
        for y in 0..512 {
            for x in 0..640 {
                let inside = (128..128 + field::WIDTH).contains(&x) && (16..16 + field::HEIGHT).contains(&y);
                let expected =
                    if inside { want[(y - 16) * field::WIDTH + x - 128] } else { ((x + y) % 61) as u8 };
                assert_eq!(pixel(&memory, SCREEN, x, y), expected, "({x}, {y})");
            }
        }
        // And copied from the other buffer, the same.
        let copied = Field { front: SCREEN, back: OTHER, ..field };
        for index in 0..ROWS * COLUMNS {
            copied.cell(index, &stacks[index], Source::Front, cookie, &NO_STEMS, |blit| {
                run(&blit, &mut memory);
            });
        }
        for y in 16..16 + field::HEIGHT {
            for x in 128..128 + field::WIDTH {
                assert_eq!(
                    pixel(&memory, OTHER, x, y),
                    want[(y - 16) * field::WIDTH + x - 128],
                    "({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn a_map_recolours_a_cookie() {
        let mut memory = memory();
        let mut map = [0_u8; 256];
        for (index, slot) in map.iter_mut().enumerate() {
            *slot = (63 - index % 64) as u8;
        }
        let pixels = flower(3);
        let image = cookie_at(&mut memory, COOKIES, &pixels, Some(&map));
        let surface = Surface { base: image.image, row_bytes: 6 };
        assert_eq!(pixel(&memory, surface, 20, 21), 63 - pixels[21 * SIDE + 20]);
    }

    #[test]
    fn a_square_takes_one_blit_that_reads_the_painting() {
        let field = field();
        let square = Square { mask: 0x1000, solid: 0x3000 };
        let stack = field::stacks(&[Placed {
            sprite: Sprite::Outline { place: 1 },
            x: FIELD.x + FLOWER_INSET + CELL_WIDTH,
            y: FIELD.y,
            skip: 0,
        }]);
        let mut blits = Vec::new();
        field.cell(
            1,
            &stack[1],
            Source::Under,
            |_| Some(Image::Square(square)),
            &NO_STEMS,
            |blit| blits.push(blit),
        );
        assert_eq!(blits.len(), 1);
        assert_eq!((blits[0].c, blits[0].words), (UNDER.at(3, 0), 3), "C from the painting, the whole cell");
        assert_eq!((blits[0].a, blits[0].b, blits[0].d), (0x1000, 0x3000, SCREEN.at(11, 16)));
    }

    #[test]
    fn a_sprite_without_an_image_leaves_the_painting() {
        let field = field();
        let stack = field::stacks(&[Placed { sprite: Sprite::Frost, x: FIELD.x, y: FIELD.y, skip: 0 }]);
        let mut blits = Vec::new();
        field.cell(0, &stack[0], Source::Under, |_| None, &NO_STEMS, |blit| blits.push(blit));
        assert_eq!(blits.len(), 1, "only the painting, three whole words");
        assert!(blits.iter().all(|blit| blit.con0 & 0xFF == COPY || blit.a == 0));
    }
}
