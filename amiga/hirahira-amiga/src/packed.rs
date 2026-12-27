//! The season's flower sheet kept packed, a cell at a time, as the `.hhc` file of the assets has
//! it ([`crate::formats::Cells`]): each 40 × 40 cell uses at most 15 colours and [`CLEAR`], so its
//! pixels are 4-bit indices into a palette of its own. 816 bytes a cell instead of 1 600: on the
//! stock A1200 the sheet is in Chip RAM. The game reads a cell whole, to count its colours, to make
//! a field image or the merged bank of the pair, never a pixel at a time across cells.

use crate::blitter::OPAQUE;
use crate::field::SIDE;
use crate::formats::CLEAR;
use crate::sprites::Indexed;

/// The colours of a cell's palette.
pub const PALETTE: usize = 16;
/// The bytes of a row of a cell: two pixels a byte, the left one in the high nibble.
const ROW: usize = SIDE / 2;
/// A cell of the sheet: its palette, raw colours of the sheet with [`CLEAR`], and the pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct PackedCell {
    /// The colours, as in the chunky sheet; the slots not used are [`CLEAR`].
    pub palette: [u8; PALETTE],
    /// The pixels, row by row, two a byte.
    pub nibbles: [u8; ROW * SIDE],
}

impl PackedCell {
    /// The bytes of a cell.
    pub const BYTES: usize = size_of::<Self>();

    /// The colours of row `y`, through `colours`, a colour for each slot of the palette.
    pub fn row(&self, y: usize, colours: &[u8; PALETTE], line: &mut [u8; SIDE]) {
        let bytes = self.nibbles.get(y * ROW..y * ROW + ROW).unwrap_or(&[]);
        for (pair, &byte) in line.as_chunks_mut::<2>().0.iter_mut().zip(bytes) {
            *pair = [colours[usize::from(byte >> 4)], colours[usize::from(byte & 15)]];
        }
    }

    /// The palette for [`crate::blitter::Cookie::line`]: [`CLEAR`] is 0, every other colour goes through `map`, if
    /// there is one, and is [`OPAQUE`].
    #[must_use]
    pub fn opaque(&self, map: Option<&[u8; 256]>) -> [u8; PALETTE] {
        self.palette.map(|colour| match map {
            _ if colour == CLEAR => 0,
            Some(map) => map[usize::from(colour)] & (OPAQUE - 1) | OPAQUE,
            None => colour & (OPAQUE - 1) | OPAQUE,
        })
    }

    /// The colours of the cell shifted by one, as [`Indexed::of`] gives them from the chunky sheet:
    /// a byte at a time, two pixels. Out of line: only the pair's merged bank needs it, rarely, and
    /// inlined it made `prepare_pair` 1.7 KB longer.
    #[must_use]
    #[inline(never)]
    pub fn indexed(&self) -> Indexed {
        let shifted = self.palette.map(shift);
        let mut indexed = Indexed::EMPTY;
        for (pair, &byte) in
            indexed.pixels.as_flattened_mut().as_chunks_mut::<2>().0.iter_mut().zip(&self.nibbles)
        {
            *pair = [shifted[usize::from(byte >> 4)], shifted[usize::from(byte & 15)]];
        }
        indexed
    }

    /// Adds to `usage` how many pixels use each colour shifted by one, as [`Indexed::count`] does.
    /// The bytes are counted first, then each byte's count goes to its two slots: one count for two
    /// pixels, on the stock A1200 where the counts are in Chip RAM. With the open flowers counted
    /// once, the counts of a season change take 28 % less, 0.9 → 0.6 M colour clocks.
    #[inline(never)]
    pub fn count(&self, usage: &mut [u32; 64]) {
        let mut bytes = [0_u16; 256];
        for &byte in &self.nibbles {
            bytes[usize::from(byte)] += 1;
        }
        let mut slots = [0_u32; PALETTE];
        for (byte, &count) in bytes.iter().enumerate().filter(|(_, count)| **count > 0) {
            slots[byte >> 4] += u32::from(count);
            slots[byte & 15] += u32::from(count);
        }
        for (&colour, count) in self.palette.iter().zip(slots) {
            usage[usize::from(shift(colour) & 63)] += count;
        }
    }
}

/// A colour of the sheet shifted by one, as in [`Indexed`]: [`CLEAR`] is 0.
const fn shift(colour: u8) -> u8 {
    if colour == CLEAR {
        0
    } else {
        let shifted = (colour & 63) + 1;
        if shifted > 63 { 63 } else { shifted }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blitter::Cookie;
    use crate::field::{CELL_PIXELS, CELL_WORDS};
    use crate::formats::{Cells, Sheet};
    use crate::unpack::unpack;

    /// The four seasons' sheets, chunky, and their cells the game draws.
    const SEASONS: [(&[u8], &[u8]); 4] = [
        (
            include_bytes!("../../../assets/build/amiga/blossoms-spring.hhs"),
            include_bytes!("../../../assets/build/amiga/blossoms-spring.hhc"),
        ),
        (
            include_bytes!("../../../assets/build/amiga/blossoms-summer.hhs"),
            include_bytes!("../../../assets/build/amiga/blossoms-summer.hhc"),
        ),
        (
            include_bytes!("../../../assets/build/amiga/blossoms-autumn.hhs"),
            include_bytes!("../../../assets/build/amiga/blossoms-autumn.hhc"),
        ),
        (
            include_bytes!("../../../assets/build/amiga/blossoms-winter.hhs"),
            include_bytes!("../../../assets/build/amiga/blossoms-winter.hhc"),
        ),
    ];

    /// Every cell the game draws, chunky from the sheet with its stride, and packed: the places
    /// column by column, then the frost, column 6 of row 3, and the rare blossom, column 7.
    fn cells() -> Vec<(Vec<u8>, usize, PackedCell)> {
        let mut all = Vec::new();
        for (chunky_file, cells_file) in SEASONS {
            let sheet = Sheet::parse(chunky_file).expect("a sheet");
            let mut chunky = vec![0; sheet.pixels()];
            unpack(sheet.packed, &mut chunky).expect("the sheet unpacked");
            let cells = Cells::parse(cells_file).expect("the cells");
            assert_eq!([cells.cell.0, cells.cell.1, cells.colours].map(usize::from), [SIDE, SIDE, PALETTE]);
            let mut bytes = vec![0; usize::from(cells.cells) * PackedCell::BYTES];
            assert_eq!(unpack(cells.packed, &mut bytes), Some(bytes.len()));
            let places = usize::from(sheet.columns) - 2;
            let order = (0..places)
                .flat_map(|column| (0..usize::from(sheet.rows)).map(move |row| (column, row)))
                .chain([(places, 3), (places + 1, 0), (places + 1, 2), (places + 1, 3)]);
            let stride = sheet.width();
            let mut count = 0;
            for ((column, row), cell) in order.zip(bytes.as_chunks::<{ PackedCell::BYTES }>().0) {
                let corner = row * SIDE * stride + column * SIDE;
                let packed = PackedCell {
                    palette: cell[..PALETTE].try_into().expect("a palette"),
                    nibbles: cell[PALETTE..].try_into().expect("the pixels"),
                };
                all.push((chunky[corner..].to_vec(), stride, packed));
                count += 1;
            }
            assert_eq!(count, usize::from(cells.cells));
            assert_eq!(count, places * usize::from(sheet.rows) + 4);
        }
        all
    }

    #[test]
    fn every_cell_the_game_draws_comes_back_as_in_the_chunky_sheet() {
        let map: [u8; 256] =
            core::array::from_fn(|colour| u8::try_from(colour).expect("a colour").wrapping_mul(7) ^ 3);
        for (chunky, stride, cell) in cells() {
            assert_eq!(cell.indexed(), Indexed::of(&chunky, stride));
            let (mut from_cell, mut from_chunky) = ([0_u32; 64], [0_u32; 64]);
            cell.count(&mut from_cell);
            Indexed::of(&chunky, stride).count(&mut from_chunky);
            assert_eq!(from_cell, from_chunky);
            for map in [None, Some(&map)] {
                let colours = cell.opaque(map);
                let bytes = Cookie::bytes(CELL_WORDS, SIDE);
                let (mut image, mut mask) = (vec![0; bytes], vec![0; bytes]);
                Cookie::build(&mut image, &mut mask, (&chunky, stride), (SIDE, SIDE), CELL_WORDS, map);
                for y in 0..SIDE {
                    let mut line = [0; CELL_PIXELS];
                    cell.row(y, &colours, line.first_chunk_mut().expect("a cell's row"));
                    let expected: Vec<u8> = chunky[y * stride..y * stride + SIDE]
                        .iter()
                        .map(|&colour| match map {
                            _ if colour == CLEAR => 0,
                            Some(map) => (map[usize::from(colour)] % 64) | OPAQUE,
                            None => (colour % 64) | OPAQUE,
                        })
                        .collect();
                    assert_eq!(line[..SIDE].to_vec(), expected);
                    // The line of the field image, with its mask or without, as the whole image.
                    let at = y * Cookie::LINE;
                    let (mut ours, mut our_mask) = ([1; Cookie::LINE], [1; Cookie::LINE]);
                    Cookie::line(&line, &mut ours, Some(&mut our_mask));
                    assert_eq!(
                        (&ours[..], &our_mask[..]),
                        (&image[at..at + Cookie::LINE], &mask[at..at + Cookie::LINE])
                    );
                    let mut alone = [1; Cookie::LINE];
                    Cookie::line(&line, &mut alone, None);
                    assert_eq!(alone, ours);
                }
            }
        }
    }

    #[test]
    fn a_cell_is_its_palette_and_its_nibbles_and_shifts_clear_to_zero() {
        assert_eq!(PackedCell::BYTES, 816);
        assert_eq!((shift(CLEAR), shift(0), shift(62), shift(63)), (0, 1, 63, 63));
    }
}
