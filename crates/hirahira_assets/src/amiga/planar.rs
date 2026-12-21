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
//!
//! The `.hhc` file, some cells of a sheet, each on a palette of its own and in nibbles
//! ([`Sheet::cells`]), numbers big-endian:
//!
//! | byte | content |
//! |------|---------|
//! | 0    | `HHCL` |
//! | 4    | u16: version, 1 |
//! | 6    | u16: width and height of a cell, in pixels |
//! | 10   | u16: the cells |
//! | 12   | u16: the colours of a palette, [`CELL_COLOURS`] |
//! | 14   | u16: zero |
//! | 16   | u32: the bytes of the LZ stream |
//! | 20   | the LZ stream of the cells, one after the other: the palette, the indices of the cell in increasing order and then [`TRANSPARENT`] up to [`CELL_COLOURS`], and the pixels row by row, two to a byte, the left one in the high nibble, each the place of its index in the palette |

use super::pack::pack;

/// The index of the transparent pixels in the `.hhs` and `.hhc` files.
pub const TRANSPARENT: u8 = 0xFF;

/// The colours of the palette of a cell in the `.hhc` file, [`TRANSPARENT`] included: one for each
/// value of a nibble.
pub const CELL_COLOURS: usize = 16;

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

    /// The indices, and [`TRANSPARENT`] outside the mask.
    fn indices(&self) -> Vec<u8> {
        self.pixels
            .iter()
            .zip(&self.mask)
            .map(|(&pixel, &shown)| if shown { pixel } else { TRANSPARENT })
            .collect()
    }

    /// The `.hhs` file of the sheet: the indices, and [`TRANSPARENT`] outside the mask.
    #[must_use]
    pub fn chunky(&self) -> Vec<u8> {
        file(*b"HHSH", [self.cell.0, self.cell.1, self.grid.0, self.grid.1], &self.indices())
    }

    /// The `.hhc` file of the cells `cells` of the sheet, (column, row), in that order: each on
    /// its palette of [`CELL_COLOURS`] indices, [`TRANSPARENT`] included, two pixels to a byte.
    /// The cells have an even width. A cell must not have more indices than its palette holds
    /// (the flowers' are kept within it by the colour choice): past the 16th they take the last.
    #[must_use]
    pub fn cells(&self, cells: &[(u16, u16)]) -> Vec<u8> {
        let indices = self.indices();
        let (width, height) = (usize::from(self.cell.0), usize::from(self.cell.1));
        let stride = usize::from(self.width());
        let mut bytes = Vec::new();
        for &(column, row) in cells {
            let corner = usize::from(row) * height * stride + usize::from(column) * width;
            let cell: Vec<u8> =
                (0..height).flat_map(|y| &indices[corner + y * stride..][..width]).copied().collect();
            let mut palette = cell.clone();
            palette.sort_unstable();
            palette.dedup();
            palette.truncate(CELL_COLOURS);
            let slot = |index: u8| {
                u8::try_from(palette.partition_point(|&colour| colour < index).min(CELL_COLOURS - 1))
                    .unwrap_or(0)
            };
            bytes.extend(palette.iter().copied().chain([TRANSPARENT; CELL_COLOURS]).take(CELL_COLOURS));
            bytes.extend(
                cell.chunks(2).map(|pair| pair.iter().fold(0, |byte, &index| byte << 4 | slot(index))),
            );
        }
        let colours = u16::try_from(CELL_COLOURS).unwrap_or(u16::MAX);
        let count = u16::try_from(cells.len()).unwrap_or(u16::MAX);
        file(*b"HHCL", [self.cell.0, self.cell.1, count, colours], &bytes)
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

/// A file of version 1 with the header `magic`, the four words `words`, a zero word, and `bytes`
/// packed, after their length.
fn file(magic: [u8; 4], words: [u16; 4], bytes: &[u8]) -> Vec<u8> {
    let stream = pack(bytes);
    let mut file = magic.to_vec();
    for value in [1].into_iter().chain(words).chain([0]) {
        file.extend_from_slice(&value.to_be_bytes());
    }
    file.extend(u32::try_from(stream.len()).unwrap_or(u32::MAX).to_be_bytes());
    file.extend(stream);
    file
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

    #[test]
    fn the_cells_file_has_its_header_and_each_cell_on_its_own_palette() {
        let mut sheet = Sheet::new((2, 2), (3, 1));
        for (at, pixel) in [(2, 9), (3, 4), (8, 4), (7, 7)] {
            sheet.pixels[at] = pixel;
            sheet.mask[at] = true;
        }
        let file = sheet.cells(&[(1, 0), (0, 0)]);
        let words: Vec<u16> =
            file[4..16].chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
        assert_eq!(&file[0..4], b"HHCL");
        assert_eq!(words, [1, 2, 2, 2, 16, 0]);
        let length = u32::from_be_bytes([file[16], file[17], file[18], file[19]]);
        assert_eq!(file.len(), 20 + usize::try_from(length).unwrap());
        let mut bytes = [0; 2 * 18];
        assert_eq!(crate::amiga::pack::unpack::unpack(&file[20..], &mut bytes), Some(36));
        // Cell (1, 0): row 0 is 9, 4; row 1 is 4, transparent. Its palette: 4, 9, transparent.
        assert_eq!(bytes[..3], [4, 9, TRANSPARENT]);
        assert!(bytes[3..16].iter().all(|&index| index == TRANSPARENT), "the rest of the palette");
        assert_eq!(bytes[16..18], [0x10, 0x02]);
        // Cell (0, 0): only 7 at the bottom right.
        assert_eq!(bytes[18..20], [7, TRANSPARENT]);
        assert_eq!(bytes[34..36], [0x11, 0x10]);
    }

    #[test]
    fn the_indices_past_a_cells_palette_take_its_last_slot() {
        let mut sheet = Sheet::new((6, 4), (1, 1));
        sheet.mask.fill(true);
        for (at, pixel) in (0..).zip(&mut sheet.pixels) {
            *pixel = at;
        }
        let file = sheet.cells(&[(0, 0)]);
        let mut bytes = [0; 16 + 12];
        assert_eq!(crate::amiga::pack::unpack::unpack(&file[20..], &mut bytes), Some(28));
        assert_eq!(bytes[..16], core::array::from_fn::<u8, 16, _>(|index| u8::try_from(index).unwrap()));
        // Pixels 0 and 1, then 14 and 15, then 16 and 17, past the palette, in slot 15.
        assert_eq!([bytes[16], bytes[23], bytes[24]], [0x01, 0xEF, 0xFF]);
    }
}
