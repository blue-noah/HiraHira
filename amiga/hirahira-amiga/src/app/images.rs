//! The images the blitter draws, in Chip RAM: the flowers of the field, the landing squares, the stems
//! and the digits, made from the packed flower sheet of the season and from the digit sheet.

use crate::assets;
use crate::blitter::{self, Cookie, Image, Square, Surface};
use crate::bloom;
use crate::field::{self, CELL_PIXELS, CELL_WORDS, SIDE};
use crate::formats::{Metrics, Sheet};
use crate::look::{Frame, Sprite};
use crate::memory::Memory;
use crate::packed::PackedCell;
use crate::stems::{self, SIDES, STAGES, Side};
use crate::sys::exec;
use crate::unpack::unpack;

use super::ema::{EMA_ROWS, EMA_WIDTH};
use super::{FRAMES, FROST_COLUMN, FROST_KIND, KINDS, PLACES, RARE_COLUMN, RARE_FRAMES, RARE_KIND, World};

/// The field images: the open and budding flowers of each place, the frost, the rare blossom in its
/// frames, then every kind blown away by the wind, in the bloom colours.
pub(super) const COOKIES: usize = SETTLED + KINDS;
/// The field images in the flowers' own colours, and the first of the rare blossom's.
pub(super) const SETTLED: usize = RARES + RARE_FRAMES.len();
const RARES: usize = BLOSSOMS + 1;
/// In the field and in the ema the flowers are open or in bud (the previews): the other frames,
/// the birth and the rotation, belong only to the pair, on the sprites.
const FIELD_FRAMES: [Frame; 2] = [Frame::Open, Frame::Bud];
const BLOSSOMS: usize = PLACES * FIELD_FRAMES.len();
/// The score digits.
pub(super) const DIGITS: usize = 10;
/// The cells of a season's flower sheet that the game reads, packed ([`PackedCell`]): the six
/// places in their six frames, then the frost's bud and the rare blossom's frames ([`sheet_cell`]).
pub(super) const SHEET_CELLS: usize = PLACES * FRAMES + 1 + RARE_FRAMES.len();

/// Where the cell of column `column` and row `row` of the flower sheet is among the packed ones.
pub(super) const fn sheet_cell(column: usize, row: usize) -> Option<usize> {
    if column < PLACES && row < FRAMES {
        Some(column * FRAMES + row)
    } else if column == FROST_COLUMN && row == frame_row(Frame::Bud) {
        Some(PLACES * FRAMES)
    } else if column == RARE_COLUMN {
        let mut at = 0;
        while at < RARE_FRAMES.len() {
            if frame_row(RARE_FRAMES[at]) == row {
                return Some(PLACES * FRAMES + 1 + at);
            }
            at += 1;
        }
        None
    } else {
        None
    }
}

/// In Chip RAM, for the blitter, in interleaved planes: the painting under the field and under the
/// parts of the ema that change; then the field images of the flowers and the frost, each with its
/// mask, and those of the flowers blown away, which have the shape of the same kind at rest and use
/// its mask; then the landing squares: the mask and the solid colour of each place
/// ([`Square`]); then the half stems, each with its mask ([`crate::stems`]).
struct Planar;

impl Planar {
    const FIELD: usize = 0;
    const FIELD_ROW: usize = field::WIDTH / 8;
    const EMA: usize = Self::FIELD + Self::FIELD_ROW * blitter::DEPTH * field::HEIGHT;
    const EMA_ROW: usize = EMA_WIDTH / 8;
    const COOKIES: usize = Self::EMA + Self::EMA_ROW * blitter::DEPTH * EMA_ROWS;
    const IMAGE: usize = Cookie::bytes(CELL_WORDS, SIDE);
    const COOKIE: usize = 2 * Self::IMAGE;
    /// The field images with a mask of their own: those in the flowers' own colours.
    const MASKED: usize = SETTLED;
    const BLOWN: usize = Self::COOKIES + Self::MASKED * Self::COOKIE;
    const MASKS: usize = Self::BLOWN + (COOKIES - Self::MASKED) * Self::IMAGE;
    const SOLIDS: usize = Self::MASKS + Square::MASK_BYTES;
    const STEMS: usize = Self::SOLIDS + PLACES * Square::SOLID_BYTES;
    const SIZE: usize = Self::STEMS + STAGES * Self::STEM;
    /// The halves of a stem in one stage.
    const STEM: usize = {
        let (mut bytes, mut side) = (0, 0);
        while side < SIDES {
            let (words, rows) = Side::ALL[side].size();
            bytes += 2 * Cookie::bytes(words, rows);
            side += 1;
        }
        bytes
    };
}

/// The blocks in Chip RAM for the blitter: the planar painting and the field images ([`Planar`]),
/// the digit images; and the size of a digit, in words and rows: all as wide as the widest cell,
/// with one word more for the shift.
pub(super) fn chip_blocks() -> ((usize, usize), (Option<Memory>, Option<Memory>)) {
    let glyph = Metrics::parse(assets::metrics()).map_or((1, 1), |metrics| {
        (usize::from(metrics.cell.0).div_ceil(16) + 1, usize::from(metrics.cell.1))
    });
    let chip = (
        Memory::new(Planar::SIZE, exec::MEMF_CHIP | exec::MEMF_CLEAR),
        Memory::new(DIGITS * 2 * Cookie::bytes(glyph.0, glyph.1), exec::MEMF_CHIP | exec::MEMF_CLEAR),
    );
    (glyph, chip)
}

/// The field image of a sprite, if there is one.
pub(super) const fn cookie_index(sprite: Sprite) -> Option<usize> {
    match sprite {
        // There is no other frame in the field: if there were, the open flower.
        Sprite::Blossom { place, frame } => {
            Some(place as usize % PLACES * FIELD_FRAMES.len() + matches!(frame, Frame::Bud) as usize)
        }
        Sprite::Frost => Some(BLOSSOMS),
        Sprite::Rare { birth } => Some(RARES + birth as usize),
        Sprite::Blown { place: Some(place) } => Some(SETTLED + place as usize % PLACES),
        Sprite::Blown { place: None } => Some(SETTLED + FROST_KIND),
        Sprite::BlownRare => Some(SETTLED + RARE_KIND),
        Sprite::Outline { .. } => None,
    }
}

/// The image in the field of a sprite, if there is one: from the flowers `cookies` or from the
/// squares `squares`.
pub(super) fn field_image(
    sprite: Sprite,
    cookies: &[Cookie; COOKIES],
    squares: &[Square; PLACES],
) -> Option<Image> {
    match sprite {
        Sprite::Outline { place } => Some(Image::Square(squares[usize::from(place) % PLACES])),
        sprite => cookie_index(sprite).map(|index| Image::Cookie(cookies[index])),
    }
}

/// The packed cells of the flower sheet in `block`, made for them ([`SHEET_CELLS`]).
pub(super) fn cells(block: &Memory) -> &[PackedCell; SHEET_CELLS] {
    debug_assert!(block.bytes().len() >= SHEET_CELLS * PackedCell::BYTES);
    // SAFETY: the block of the sheet, SHEET_CELLS cells long; a cell is bytes only.
    unsafe { &*block.at(0) }
}

/// The row of the flower sheet for a frame.
pub(super) const fn frame_row(frame: Frame) -> usize {
    match frame {
        Frame::Open => 0,
        Frame::TwoThirds => 1,
        Frame::OneThird => 2,
        Frame::Bud => 3,
        Frame::Turned30 => 4,
        Frame::Turned60 => 5,
    }
}

impl World {
    /// The planar painting under the field and under the ema, in Chip RAM.
    pub(super) fn under_surfaces(&self) -> (Surface, Surface) {
        let base = self.planar.start() as u32;
        #[allow(clippy::cast_possible_truncation, reason = "30 and 16 bytes")]
        (
            Surface { base: base + Planar::FIELD as u32, row_bytes: Planar::FIELD_ROW as u16 },
            Surface { base: base + Planar::EMA as u32, row_bytes: Planar::EMA_ROW as u16 },
        )
    }

    /// The field images in `range`, from the flower sheet, in Chip RAM: their lines `lines`.
    #[optimize(size)]
    pub(super) fn build_cookies(&mut self, range: core::ops::Range<usize>, lines: core::ops::Range<usize>) {
        let canvas = &mut *self.canvas;
        let base = self.planar.start();
        let sheet = cells(&self.sheet);
        let frost = (FROST_COLUMN, frame_row(Frame::Bud));
        for index in range {
            // The cell, and the bloom's colours for the flowers blown away.
            let ((column, row), map) = match index {
                index if index < BLOSSOMS => {
                    let frame = FIELD_FRAMES[index % FIELD_FRAMES.len()];
                    ((index / FIELD_FRAMES.len() % PLACES, frame_row(frame)), None)
                }
                index if index == BLOSSOMS => (frost, None),
                index if index < SETTLED => ((RARE_COLUMN, frame_row(RARE_FRAMES[index - RARES])), None),
                index => {
                    let cell = match index - SETTLED {
                        FROST_KIND => frost,
                        RARE_KIND => (RARE_COLUMN, frame_row(Frame::Open)),
                        place => (place, frame_row(Frame::Open)),
                    };
                    (cell, Some(&canvas.bloom_map))
                }
            };
            let Some(cell) = sheet_cell(column, row).and_then(|cell| sheet.get(cell)) else {
                continue;
            };
            // The image, and the mask: its own, or for a flower blown away that of the same kind at
            // rest, made with the season.
            let (at, shape, own) = if index < Planar::MASKED {
                let at = Planar::COOKIES + index * Planar::COOKIE;
                (at, at + Planar::IMAGE, true)
            } else {
                let shaped = match index - SETTLED {
                    FROST_KIND => BLOSSOMS,
                    RARE_KIND => RARES,
                    place => place * FIELD_FRAMES.len(),
                };
                let at = Planar::BLOWN + (index - Planar::MASKED) * Planar::IMAGE;
                (at, Planar::COOKIES + shaped * Planar::COOKIE + Planar::IMAGE, false)
            };
            // SAFETY: the block is Planar::SIZE long, and the blitter does not read it now: the queue
            // is waited for before every buffer swap, and the images are redone only before drawing.
            let image = unsafe { core::slice::from_raw_parts_mut(base.add(at), Planar::IMAGE) };
            // A row at a time, from the packed cell, with the colours already through the map and
            // the mask in them; the pixels right of the flower stay transparent.
            let mut colours = cell.opaque(map);
            if index == RARES {
                // Its gold breathes, in a colour of its own.
                for colour in &mut colours {
                    if *colour == bloom::RARE_GOLD | blitter::OPAQUE {
                        *colour = bloom::RARE_SLOT as u8 | blitter::OPAQUE;
                    }
                }
            }
            let mut line = [0; CELL_PIXELS];
            let images = image.as_chunks_mut::<{ Cookie::LINE }>().0.iter_mut().enumerate();
            for (y, image) in images.skip(lines.start).take(lines.len()) {
                if let Some(flower) = line.first_chunk_mut() {
                    cell.row(y, &colours, flower);
                }
                // SAFETY: the row of the image's own mask, inside the block, as above.
                let mask = own.then(|| unsafe {
                    &mut *base.add(shape + y * Cookie::LINE).cast::<[u8; Cookie::LINE]>()
                });
                Cookie::line(&line, image, mask);
            }
            #[allow(clippy::cast_possible_truncation, reason = "Chip RAM addresses and sizes")]
            {
                canvas.cookies[index] = Cookie {
                    image: base as u32 + at as u32,
                    mask: base as u32 + shape as u32,
                    words: CELL_WORDS as u16,
                    rows: SIDE as u16,
                };
            }
        }
    }

    /// The landing squares in Chip RAM: the mask, and for each place the solid colour of its light
    /// tone, one of the colours of the season's flowers.
    pub(super) fn build_squares(&mut self) {
        let canvas = &mut *self.canvas;
        let base = self.planar.start();
        let at = |offset: usize, bytes: usize| {
            // SAFETY: inside the block, Planar::SIZE long; the blitter does not read it now, as in
            // `build_cookies`.
            unsafe { core::slice::from_raw_parts_mut(base.add(offset), bytes) }
        };
        Square::mask(at(Planar::MASKS, Square::MASK_BYTES));
        for (place, square) in canvas.squares.iter_mut().enumerate() {
            let offset = Planar::SOLIDS + place * Square::SOLID_BYTES;
            Square::solid(at(offset, Square::SOLID_BYTES), canvas.tones[place][0]);
            #[allow(clippy::cast_possible_truncation, reason = "Chip RAM addresses")]
            {
                *square =
                    Square { mask: base as u32 + Planar::MASKS as u32, solid: base as u32 + offset as u32 };
            }
        }
    }

    /// The half stems in Chip RAM, each with its mask.
    #[optimize(size)]
    pub(super) fn build_stems(&mut self) {
        let canvas = &mut *self.canvas;
        let mut offset = Planar::STEMS;
        for (stage, (index, side)) in
            (0..STAGES).flat_map(|stage| Side::ALL.into_iter().enumerate().map(move |side| (stage, side)))
        {
            let ((word, top), (words, rows)) = (side.corner(), side.size());
            let bytes = Cookie::bytes(words, rows);
            // SAFETY: inside the block, Planar::SIZE long; the blitter does not read it now, as in
            // `build_cookies`.
            let block =
                unsafe { core::slice::from_raw_parts_mut(self.planar.start().add(offset), 2 * bytes) };
            let (image, mask) = block.split_at_mut(bytes);
            for y in 0..rows {
                let line = core::array::from_fn(|x| match side.tone(stage, x, top + y) {
                    0 => 0,
                    tone => stems::COLOUR + tone - 1 | blitter::OPAQUE,
                });
                let (mut whole, mut covered) = ([0; Cookie::LINE], [0; Cookie::LINE]);
                Cookie::line(&line, &mut whole, Some(&mut covered));
                // Of every plane, the words of the half.
                for plane in 0..blitter::DEPTH {
                    let from = (plane * CELL_WORDS + word) * 2;
                    let to = (y * blitter::DEPTH + plane) * words * 2;
                    image[to..to + words * 2].copy_from_slice(&whole[from..from + words * 2]);
                    mask[to..to + words * 2].copy_from_slice(&covered[from..from + words * 2]);
                }
            }
            #[allow(clippy::cast_possible_truncation, reason = "Chip RAM addresses and sizes")]
            {
                let image = self.planar.start() as u32 + offset as u32;
                canvas.stems[index][stage] =
                    Cookie { image, mask: image + bytes as u32, words: words as u16, rows: rows as u16 };
            }
            offset += 2 * bytes;
        }
    }

    /// The digit images, from the digit sheet, in Chip RAM: once, at the start, the same in every
    /// season. The sheet is unpacked into memory of its own, given back at once.
    #[optimize(size)]
    pub(super) fn build_digits(&mut self) {
        let (Some(metrics), Some(sheet)) =
            (Metrics::parse(assets::metrics()), Sheet::parse(assets::digits()))
        else {
            return;
        };
        let Some(mut digits) = Memory::new(sheet.pixels(), exec::MEMF_PUBLIC | exec::MEMF_CLEAR) else {
            return;
        };
        if unpack(sheet.packed, digits.bytes_mut()).is_none() {
            return;
        }
        let (words, rows) = self.glyph;
        let cell = (usize::from(metrics.cell.0), usize::from(metrics.cell.1));
        let bytes = Cookie::bytes(words, rows);
        let base = self.glyphs.start();
        let canvas = &mut *self.canvas;
        for (index, character) in (b'0'..=b'9').enumerate() {
            let Some(((cx, cy), _)) = metrics.glyph(character) else {
                continue;
            };
            let at = usize::from(cy) * sheet.width() + usize::from(cx);
            let pixels = digits.bytes().get(at..).unwrap_or(&[]);
            // SAFETY: the block has room for DIGITS images with masks; the blitter does not read it.
            let (image, mask) = unsafe {
                (
                    core::slice::from_raw_parts_mut(base.add(2 * index * bytes), bytes),
                    core::slice::from_raw_parts_mut(base.add((2 * index + 1) * bytes), bytes),
                )
            };
            Cookie::build(image, mask, (pixels, sheet.width()), (cell.0, cell.1.min(rows)), words, None);
            #[allow(clippy::cast_possible_truncation, reason = "Chip RAM addresses and sizes")]
            {
                canvas.digit_cookies[index] = Cookie {
                    image: base as u32 + (2 * index * bytes) as u32,
                    mask: base as u32 + ((2 * index + 1) * bytes) as u32,
                    words: words as u16,
                    rows: rows as u16,
                };
            }
        }
    }
}
