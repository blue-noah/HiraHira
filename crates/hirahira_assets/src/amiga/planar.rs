//! The Amiga planes: an indexed image split into bitplanes, one per bit of the index, and the raw
//! file of the sheets with the mask, ready for `BltMaskBitMapRastPort`.
//!
//! The `.planes` file, all numbers 16-bit big-endian:
//!
//! | byte | content |
//! |------|---------|
//! | 0    | `HHPL` |
//! | 4    | version, 1 |
//! | 6    | width and height of the sheet, in pixels |
//! | 10   | bytes per row of a plane: even, as the blitter wants |
//! | 12   | planes, 8 |
//! | 14   | width and height of a cell, in pixels |
//! | 18   | columns and rows of cells |
//! | 22   | zero, so that the planes start on a long word |
//! | 24   | the planes, from bit 0 to bit 7, each of `bytes per row × height` bytes, row by row |
//! | ...  | the mask, a plane like the others: 1 where the pixel is drawn |
//!
//! A plane is as large as a `BitMap` from `InitBitMap` with that width: the game loads the file
//! into chip RAM and points `Planes[0..8]` at the planes and the mask of `BltMaskBitMapRastPort`
//! at the last one.
//!
//! The `.hhs` file, a sheet in packed chunky ([`pack`]), numbers big-endian:
//!
//! | byte | content |
//! |------|---------|
//! | 0    | `HHSH` |
//! | 4    | u16: version, 1 |
//! | 6    | u16: width and height of a cell, in pixels |
//! | 10   | u16: columns and rows of cells |
//! | 14   | u16: zero |
//! | 16   | u32: the bytes of the LZ stream |
//! | 20   | the LZ stream of the indices, one byte per pixel, row by row of the whole sheet; 0xFF where nothing is drawn |

use super::pack::pack;

/// The index of the transparent pixels in the `.hhs` file.
pub const TRANSPARENT: u8 = 0xFF;

/// The bytes of a row of a plane `width` pixels wide: an even number, in 16-bit words.
#[must_use]
pub fn row_bytes(width: usize) -> usize {
    width.div_ceil(16) * 2
}

/// The planes of an indexed image, one after the other from bit 0, row by row.
#[must_use]
pub fn to_planes(pixels: &[u8], width: usize, height: usize, depth: u8) -> Vec<u8> {
    let stride = row_bytes(width);
    let mut planes = vec![0_u8; stride * height * usize::from(depth)];
    for (at, &pixel) in pixels.iter().enumerate().take(width * height) {
        let (x, y) = (at % width, at / width);
        for plane in 0..usize::from(depth) {
            if pixel >> plane & 1 == 1 {
                planes[(plane * height + y) * stride + x / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    planes
}

/// The pixel indices from the planes: the reverse of [`to_planes`].
#[must_use]
pub fn to_chunky(planes: &[u8], width: usize, height: usize, depth: u8) -> Vec<u8> {
    let stride = row_bytes(width);
    let mut pixels = vec![0_u8; width * height];
    for (at, pixel) in pixels.iter_mut().enumerate() {
        let (x, y) = (at % width, at / width);
        for plane in 0..usize::from(depth) {
            let byte = planes[(plane * height + y) * stride + x / 8];
            *pixel |= (byte >> (7 - x % 8) & 1) << plane;
        }
    }
    pixels
}

/// A sheet of equal cells: flower frames or letters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    /// The width and height of a cell, in pixels.
    pub cell: (u16, u16),
    /// The columns and rows of cells.
    pub grid: (u16, u16),
    /// The pixel indices of the sheet, row by row.
    pub pixels: Vec<u8>,
    /// True where the pixel is drawn.
    pub mask: Vec<bool>,
}

impl Sheet {
    /// An empty sheet: all pixels at index 0 and transparent.
    #[must_use]
    pub fn new(cell: (u16, u16), grid: (u16, u16)) -> Self {
        let size = usize::from(cell.0 * grid.0) * usize::from(cell.1 * grid.1);
        Self { cell, grid, pixels: vec![0; size], mask: vec![false; size] }
    }

    /// The width of the sheet, in pixels.
    #[must_use]
    pub fn width(&self) -> u16 {
        self.cell.0 * self.grid.0
    }

    /// The height of the sheet, in pixels.
    #[must_use]
    pub fn height(&self) -> u16 {
        self.cell.1 * self.grid.1
    }

    /// The `.hhs` file of the sheet: the indices, and [`TRANSPARENT`] outside the mask.
    #[must_use]
    pub fn chunky(&self) -> Vec<u8> {
        let pixels: Vec<u8> = self
            .pixels
            .iter()
            .zip(&self.mask)
            .map(|(&pixel, &shown)| if shown { pixel } else { TRANSPARENT })
            .collect();
        let stream = pack(&pixels);
        let mut file = b"HHSH".to_vec();
        for value in [1, self.cell.0, self.cell.1, self.grid.0, self.grid.1, 0] {
            file.extend_from_slice(&value.to_be_bytes());
        }
        file.extend(u32::try_from(stream.len()).unwrap_or(u32::MAX).to_be_bytes());
        file.extend(stream);
        file
    }

    /// The `.planes` file of the sheet, with 8 planes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let (width, height) = (usize::from(self.width()), usize::from(self.height()));
        let mut file = b"HHPL".to_vec();
        let stride = u16::try_from(row_bytes(width)).unwrap_or(u16::MAX);
        for value in
            [1, self.width(), self.height(), stride, 8, self.cell.0, self.cell.1, self.grid.0, self.grid.1, 0]
        {
            file.extend_from_slice(&value.to_be_bytes());
        }
        file.extend(to_planes(&self.pixels, width, height, 8));
        let mask: Vec<u8> = self.mask.iter().map(|&shown| u8::from(shown)).collect();
        file.extend(to_planes(&mask, width, height, 1));
        file
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_of_a_plane_is_a_whole_number_of_words() {
        assert_eq!(row_bytes(1), 2);
        assert_eq!(row_bytes(16), 2);
        assert_eq!(row_bytes(20), 4);
        assert_eq!(row_bytes(320), 40);
    }

    #[test]
    fn each_bit_of_an_index_goes_to_its_plane() {
        // Two pixels: 0b101 and 0b010, in a row of one word.
        let planes = to_planes(&[0b101, 0b010], 2, 1, 3);
        assert_eq!(planes, [0b1000_0000, 0, 0b0100_0000, 0, 0b1000_0000, 0]);
        assert_eq!(to_chunky(&planes, 2, 1, 3), [0b101, 0b010]);
    }

    #[test]
    fn pixels_go_through_the_planes_and_back_unchanged() {
        let pixels: Vec<u8> = (0..=255).chain(0..=99).collect();
        let planes = to_planes(&pixels, 19, 18, 8);
        assert_eq!(to_chunky(&planes, 19, 18, 8), pixels[..19 * 18]);
    }

    #[test]
    fn the_planes_file_has_its_header_the_eight_planes_and_the_mask() {
        let mut sheet = Sheet::new((20, 20), (2, 1));
        sheet.pixels[0] = 0xFF;
        sheet.mask[0] = true;
        sheet.mask[39] = true;
        let file = sheet.encode();
        let words: Vec<u16> =
            file[4..24].chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
        assert_eq!(&file[0..4], b"HHPL");
        assert_eq!(words, [1, 40, 20, 6, 8, 20, 20, 2, 1, 0]);
        let plane = 6 * 20;
        assert_eq!(file.len(), 24 + 9 * plane);
        for bit in 0..8 {
            assert_eq!(file[24 + bit * plane], 0x80, "bit {bit} of the first pixel");
        }
        let mask = &file[24 + 8 * plane..];
        assert_eq!(mask[0], 0x80);
        assert_eq!(mask[4], 0x01, "the last pixel of the first row");
    }

    #[test]
    fn the_chunky_file_has_its_header_and_the_packed_indices_with_the_transparent_ones() {
        let mut sheet = Sheet::new((3, 2), (2, 1));
        sheet.pixels[0] = 5;
        sheet.mask[0] = true;
        sheet.pixels[1] = 7;
        let file = sheet.chunky();
        let words: Vec<u16> =
            file[4..16].chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
        assert_eq!(&file[0..4], b"HHSH");
        assert_eq!(words, [1, 3, 2, 2, 1, 0]);
        let length = u32::from_be_bytes([file[16], file[17], file[18], file[19]]);
        assert_eq!(file.len(), 20 + usize::try_from(length).unwrap());
        let mut pixels = [0; 12];
        assert_eq!(crate::amiga::pack::unpack::unpack(&file[20..], &mut pixels), Some(12));
        assert_eq!(pixels[..3], [5, TRANSPARENT, TRANSPARENT], "outside the mask it is transparent");
    }
}
