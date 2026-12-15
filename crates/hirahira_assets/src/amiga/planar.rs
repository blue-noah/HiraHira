//! I piani dell'Amiga: un'immagine indicizzata divisa in piani di bit, uno per bit dell'indice,
//! e il file grezzo delle tavole con la maschera, pronto per `BltMaskBitMapRastPort`.
//!
//! Il file `.planes`, tutti i numeri a 16 bit big-endian:
//!
//! | byte | contenuto |
//! |------|-----------|
//! | 0    | `HHPL` |
//! | 4    | versione, 1 |
//! | 6    | larghezza e altezza della tavola, in pixel |
//! | 10   | byte per riga di un piano: pari, come vuole il blitter |
//! | 12   | piani, 8 |
//! | 14   | larghezza e altezza di una cella, in pixel |
//! | 18   | colonne e righe di celle |
//! | 22   | zero, perché i piani comincino su una parola lunga |
//! | 24   | i piani, dal bit 0 al bit 7, ognuno di `byte per riga × altezza` byte, riga per riga |
//! | ...  | la maschera, un piano come gli altri: 1 dove il pixel si disegna |
//!
//! Un piano è grande quanto una `BitMap` di `InitBitMap` con quella larghezza: il gioco carica il
//! file in chip RAM e punta `Planes[0..8]` ai piani e la maschera di `BltMaskBitMapRastPort`
//! all'ultimo.
//!
//! Il file `.hhs`, una tavola in chunky compressa ([`pack`]), i numeri big-endian:
//!
//! | byte | contenuto |
//! |------|-----------|
//! | 0    | `HHSH` |
//! | 4    | u16: versione, 1 |
//! | 6    | u16: larghezza e altezza di una cella, in pixel |
//! | 10   | u16: colonne e righe di celle |
//! | 14   | u16: zero |
//! | 16   | u32: i byte del flusso LZ |
//! | 20   | il flusso LZ degli indici, un byte per pixel, riga per riga della tavola intera; 0xFF dove non si disegna |

use super::pack::pack;

/// L'indice dei pixel trasparenti nel file `.hhs`.
pub const TRANSPARENT: u8 = 0xFF;

/// I byte di una riga di un piano largo `width` pixel: un numero pari, a parole di 16 bit.
#[must_use]
pub fn row_bytes(width: usize) -> usize {
    width.div_ceil(16) * 2
}

/// I piani di un'immagine indicizzata, uno dopo l'altro dal bit 0, riga per riga.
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

/// Gli indici dei pixel dai piani: il contrario di [`to_planes`].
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

/// Una tavola di celle uguali: fotogrammi dei fiori o lettere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    /// La larghezza e l'altezza di una cella, in pixel.
    pub cell: (u16, u16),
    /// Le colonne e le righe di celle.
    pub grid: (u16, u16),
    /// Gli indici dei pixel della tavola, riga per riga.
    pub pixels: Vec<u8>,
    /// Vero dove il pixel si disegna.
    pub mask: Vec<bool>,
}

impl Sheet {
    /// Una tavola vuota: tutti i pixel all'indice 0 e trasparenti.
    #[must_use]
    pub fn new(cell: (u16, u16), grid: (u16, u16)) -> Self {
        let size = usize::from(cell.0 * grid.0) * usize::from(cell.1 * grid.1);
        Self { cell, grid, pixels: vec![0; size], mask: vec![false; size] }
    }

    /// La larghezza della tavola, in pixel.
    #[must_use]
    pub fn width(&self) -> u16 {
        self.cell.0 * self.grid.0
    }

    /// L'altezza della tavola, in pixel.
    #[must_use]
    pub fn height(&self) -> u16 {
        self.cell.1 * self.grid.1
    }

    /// Il file `.hhs` della tavola: gli indici, e [`TRANSPARENT`] fuori dalla maschera.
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

    /// Il file `.planes` della tavola, a 8 piani.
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
        // Due pixel: 0b101 e 0b010, in una riga di una parola.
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
            assert_eq!(file[24 + bit * plane], 0x80, "il bit {bit} del primo pixel");
        }
        let mask = &file[24 + 8 * plane..];
        assert_eq!(mask[0], 0x80);
        assert_eq!(mask[4], 0x01, "l'ultimo pixel della prima riga");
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
        assert_eq!(pixels[..3], [5, TRANSPARENT, TRANSPARENT], "fuori dalla maschera è trasparente");
    }
}
