//! I formati degli asset di `assets/build/amiga` (README della cartella): `.hhp` per i dipinti,
//! `.hhs` per le tavole di fiori e cifre, `.metrics` per le misure delle cifre. I pixel sono
//! chunky, un byte l'uno, compressi con il formato LZ di [`crate::unpack`]. Solo lettura, senza
//! allocare: le funzioni restituiscono viste sui byte incorporati.

/// Legge un intero a 16 bit big-endian.
fn word(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*data.get(at)?, *data.get(at + 1)?]))
}

/// Legge un intero a 32 bit big-endian.
fn long(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes([*data.get(at)?, *data.get(at + 1)?, *data.get(at + 2)?, *data.get(at + 3)?]))
}

/// I colori fissi del dipinto: inchiostro, carta e i fiori della stagione, da 0 a 23.
pub const FIXED: usize = 24;

/// Un dipinto `.hhp`: misure, colori e pixel ancora compressi. I colori del dipinto vengono a
/// insiemi di 16 che il copper carica a fasce ([`crate::copper`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Painting<'a> {
    /// Larghezza.
    pub width: u16,
    /// Altezza.
    pub height: u16,
    /// Le righe di una fascia.
    pub band_rows: u16,
    /// Le righe di ricarica in cima a una fascia.
    pub load_rows: u16,
    /// Quanti insiemi di colori.
    pub sets: u16,
    /// Il primo colore del dipinto.
    pub first: u16,
    /// I colori di un insieme.
    pub group: u16,
    /// I colori fissi, RGB.
    pub fixed: &'a [u8],
    /// I colori degli insiemi, RGB, insieme dopo insieme.
    pub colours: &'a [u8],
    /// I pixel compressi.
    pub packed: &'a [u8],
}

impl<'a> Painting<'a> {
    /// Legge un `.hhp`: nulla se non è un `HHPN` della versione 1 con tutti i suoi byte.
    #[must_use]
    pub fn parse(file: &'a [u8]) -> Option<Self> {
        if file.get(0..4)? != b"HHPN" || word(file, 4)? != 1 {
            return None;
        }
        let sets = word(file, 14)?;
        let group = word(file, 18)?;
        let colours = usize::from(sets) * usize::from(group) * 3;
        let packed = usize::try_from(long(file, 20)?).ok()?;
        let data = 24 + FIXED * 3;
        Some(Self {
            width: word(file, 6)?,
            height: word(file, 8)?,
            band_rows: word(file, 10)?,
            load_rows: word(file, 12)?,
            sets,
            first: word(file, 16)?,
            group,
            fixed: file.get(24..data)?,
            colours: file.get(data..data + colours)?,
            packed: file.get(data + colours..data + colours + packed)?,
        })
    }

    /// Il colore `index` dell'insieme `set`.
    #[must_use]
    pub fn colour(&self, set: usize, index: usize) -> [u8; 3] {
        let at = (set * usize::from(self.group) + index) * 3;
        self.colours.get(at..at + 3).map_or([0; 3], |rgb| [rgb[0], rgb[1], rgb[2]])
    }

    /// Il colore fisso `index`.
    #[must_use]
    pub fn fixed(&self, index: usize) -> [u8; 3] {
        let at = index * 3;
        self.fixed.get(at..at + 3).map_or([0; 3], |rgb| [rgb[0], rgb[1], rgb[2]])
    }

    /// I pixel, quanti sono.
    #[must_use]
    pub const fn pixels(&self) -> usize {
        self.width as usize * self.height as usize
    }
}

/// Il pixel trasparente delle tavole.
pub const CLEAR: u8 = 0xFF;

/// Una tavola `.hhs`: celle uguali in colonne e righe, pixel ancora compressi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sheet<'a> {
    /// Larghezza e altezza di una cella.
    pub cell: (u16, u16),
    /// Colonne.
    pub columns: u16,
    /// Righe.
    pub rows: u16,
    /// I pixel compressi.
    pub packed: &'a [u8],
}

impl<'a> Sheet<'a> {
    /// Legge un `.hhs`: nulla se non è un `HHSH` della versione 1 con tutti i suoi byte.
    #[must_use]
    pub fn parse(file: &'a [u8]) -> Option<Self> {
        if file.get(0..4)? != b"HHSH" || word(file, 4)? != 1 {
            return None;
        }
        let packed = usize::try_from(long(file, 16)?).ok()?;
        Some(Self {
            cell: (word(file, 6)?, word(file, 8)?),
            columns: word(file, 10)?,
            rows: word(file, 12)?,
            packed: file.get(20..20 + packed)?,
        })
    }

    /// La larghezza della tavola, in pixel: anche il passo tra una riga e l'altra.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.cell.0 as usize * self.columns as usize
    }

    /// I pixel, quanti sono.
    #[must_use]
    pub const fn pixels(&self) -> usize {
        self.width() * self.cell.1 as usize * self.rows as usize
    }
}

/// I fiori per gli sprite di una stagione, `.hhb`: per ogni fiore un banco di 15 colori e i
/// fotogrammi già nei quattro piani degli sprite uniti, compressi, ognuno con gli estremi delle sue
/// righe dopo i piani: il primo e l'ultimo pixel che si disegnano, `$FF` e 0 in una riga vuota.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Banks<'a> {
    /// Il lato di un fotogramma.
    pub side: u16,
    /// I fiori.
    pub flowers: u16,
    /// I fotogrammi di un fiore.
    pub frames: u16,
    /// Le parole di un piano in una riga.
    pub words: u16,
    /// I colori RGB, 15 per fiore.
    pub colours: &'a [u8],
    /// I fotogrammi compressi, un flusso per fotogramma con la sua lunghezza a 16 bit davanti,
    /// fiore dopo fiore: riga dopo riga i quattro piani, poi i due estremi di ogni riga.
    pub streams: &'a [u8],
}

impl<'a> Banks<'a> {
    /// I colori di un banco, oltre al trasparente.
    pub const COLOURS: usize = 15;

    /// Legge un `.hhb`: nulla se non è un `HHBK` della versione 2 con tutti i suoi byte.
    #[must_use]
    pub fn parse(file: &'a [u8]) -> Option<Self> {
        if file.get(0..4)? != b"HHBK" || word(file, 4)? != 2 {
            return None;
        }
        let flowers = word(file, 8)?;
        let colours = 14 + usize::from(flowers) * Self::COLOURS * 3;
        let banks = Self {
            side: word(file, 6)?,
            flowers,
            frames: word(file, 10)?,
            words: word(file, 12)?,
            colours: file.get(14..colours)?,
            streams: file.get(colours..)?,
        };
        let last = usize::from(banks.frames).checked_sub(1)?;
        banks.packed(usize::from(flowers).checked_sub(1)?, last).map(|_| banks)
    }

    /// Il flusso compresso del fotogramma `frame` del fiore `flower`: nulla se non c'è tutto.
    #[must_use]
    pub fn packed(&self, flower: usize, frame: usize) -> Option<&'a [u8]> {
        let mut at = 0;
        for _ in 0..flower * usize::from(self.frames) + frame {
            at += 2 + usize::from(word(self.streams, at)?);
        }
        let length = usize::from(word(self.streams, at)?);
        self.streams.get(at + 2..at + 2 + length)
    }

    /// Il colore `slot`, da 0 a 14, del banco del fiore `flower`; nero fuori.
    #[must_use]
    pub fn colour(&self, flower: usize, slot: usize) -> [u8; 3] {
        let at = (flower * Self::COLOURS + slot) * 3;
        match self.colours.get(at..at + 3) {
            Some(&[red, green, blue]) if slot < Self::COLOURS => [red, green, blue],
            _ => [0; 3],
        }
    }

    /// I byte dei piani di un fotogramma decompresso: 2 per parola, `words` parole per piano, 4
    /// piani per riga. Dopo, nel flusso, gli estremi: 2 byte per riga.
    #[must_use]
    pub const fn bytes(&self) -> usize {
        self.side as usize * 4 * self.words as usize * 2
    }
}

/// Le misure del font, dal `.metrics`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metrics<'a> {
    /// Il primo carattere della tavola.
    pub first: u8,
    /// Quanti caratteri.
    pub count: u8,
    /// Larghezza e altezza di una cella.
    pub cell: (u16, u16),
    /// Colonne della tavola.
    pub columns: u16,
    /// La x della penna nella cella.
    pub origin: u16,
    /// La riga della linea di base nella cella.
    pub baseline: u16,
    /// Per carattere: avanzamento in sedicesimi di pixel e larghezza dell'inchiostro.
    glyphs: &'a [u8],
}

impl<'a> Metrics<'a> {
    /// Legge un `.metrics`: nulla se non è un `HHFM` della versione 1 con tutti i suoi caratteri.
    #[must_use]
    pub fn parse(file: &'a [u8]) -> Option<Self> {
        if file.get(0..4)? != b"HHFM" || word(file, 4)? != 1 {
            return None;
        }
        let metrics = Self {
            first: u8::try_from(word(file, 6)?).ok()?,
            count: u8::try_from(word(file, 8)?).ok()?,
            cell: (word(file, 10)?, word(file, 12)?),
            columns: word(file, 14)?,
            origin: word(file, 16)?,
            baseline: word(file, 18)?,
            glyphs: file.get(20..)?,
        };
        (metrics.glyphs.len() >= usize::from(metrics.count) * 4 && metrics.columns > 0).then_some(metrics)
    }

    /// La cella del carattere nella tavola, e il suo avanzamento in sedicesimi di pixel.
    #[must_use]
    pub fn glyph(&self, character: u8) -> Option<((u16, u16), u16)> {
        let index = character.checked_sub(self.first).filter(|index| *index < self.count)?;
        let at = usize::from(index) * 4;
        let index = u16::from(index);
        let corner = ((index % self.columns) * self.cell.0, (index / self.columns) * self.cell.1);
        Some((corner, word(self.glyphs, at)?))
    }

    /// Quanto è larga una riga, in sedicesimi di pixel.
    #[must_use]
    pub fn advance(&self, text: &[u8]) -> u32 {
        text.iter()
            .filter_map(|&character| self.glyph(character))
            .map(|(_, advance)| u32::from(advance))
            .sum()
    }

    /// La larghezza dell'inchiostro del carattere dal bordo sinistro della cella, in pixel.
    #[must_use]
    pub fn ink(&self, character: u8) -> Option<u16> {
        let index = character.checked_sub(self.first).filter(|index| *index < self.count)?;
        word(self.glyphs, usize::from(index) * 4 + 2)
    }

    /// Quanto è larga una riga dall'inchiostro della prima lettera a quello dell'ultima, in
    /// sedicesimi di pixel: gli avanzamenti, ma dell'ultima lettera solo l'inchiostro.
    #[must_use]
    pub fn width(&self, text: &[u8]) -> u32 {
        let Some((&last, rest)) = text.split_last() else {
            return 0;
        };
        let ink = u32::from(self.ink(last).unwrap_or(0).saturating_sub(self.origin));
        self.advance(rest) + ink * 16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_banks_file_gives_its_colours_and_the_size_of_its_planes() {
        let mut file = b"HHBK".to_vec();
        for value in [2_u16, 40, 2, 2, 3] {
            file.extend(value.to_be_bytes());
        }
        file.extend((0..2 * 45).map(|index| u8::try_from(index).unwrap()));
        for stream in [&[7_u8, 9][..], &[5], &[], &[4, 4, 4]] {
            file.extend(u16::try_from(stream.len()).unwrap().to_be_bytes());
            file.extend(stream);
        }
        let banks = Banks::parse(&file).unwrap();
        assert_eq!((banks.side, banks.flowers, banks.frames, banks.words), (40, 2, 2, 3));
        assert_eq!((banks.colour(0, 0), banks.colour(1, 14)), ([0, 1, 2], [87, 88, 89]));
        assert_eq!((banks.colour(0, 15), banks.colour(2, 0)), ([0; 3], [0; 3]));
        assert_eq!((banks.packed(0, 0), banks.packed(0, 1)), (Some(&[7, 9][..]), Some(&[5][..])));
        assert_eq!((banks.packed(1, 1), banks.packed(2, 0)), (Some(&[4, 4, 4][..]), None));
        assert_eq!(banks.bytes(), 40 * 4 * 3 * 2);
        assert!(Banks::parse(&file[..file.len() - 1]).is_none());
        file[5] = 1;
        assert!(Banks::parse(&file).is_none(), "la versione 1 non ha gli estremi");
        file[5] = 2;
        file[3] = b'X';
        assert!(Banks::parse(&file).is_none());
    }

    fn painting() -> Vec<u8> {
        let mut file = b"HHPN".to_vec();
        for value in [1_u16, 640, 512, 32, 4, 17, 32, 16] {
            file.extend(value.to_be_bytes());
        }
        file.extend(3_u32.to_be_bytes());
        file.extend((0..72).map(|index| u8::try_from(index).unwrap()));
        file.extend((0..17 * 16 * 3).map(|index| u8::try_from(index % 251).unwrap()));
        file.extend([9, 8, 7, 6]);
        file
    }

    #[test]
    fn a_painting_has_its_fixed_colours_its_sets_and_its_packed_pixels() {
        let file = painting();
        let painting = Painting::parse(&file).unwrap();
        assert_eq!((painting.width, painting.height, painting.pixels()), (640, 512, 640 * 512));
        assert_eq!((painting.band_rows, painting.load_rows, painting.sets), (32, 4, 17));
        assert_eq!((painting.first, painting.group), (32, 16));
        assert_eq!(painting.fixed(1), [3, 4, 5]);
        assert_eq!(painting.fixed(24), [0; 3]);
        assert_eq!(painting.colour(1, 0), [48, 49, 50]);
        assert_eq!(painting.colour(17, 0), [0; 3]);
        assert_eq!(painting.packed, [9, 8, 7]);
        assert_eq!(Painting::parse(&file[..file.len() - 2]), None);
        assert_eq!(Painting::parse(b"HHSH"), None);
    }

    #[test]
    fn a_sheet_has_cells_in_columns_and_rows() {
        let mut file = b"HHSH".to_vec();
        for value in [1_u16, 40, 40, 7, 6, 0] {
            file.extend(value.to_be_bytes());
        }
        file.extend(2_u32.to_be_bytes());
        file.extend([1, 2]);
        let sheet = Sheet::parse(&file).unwrap();
        assert_eq!((sheet.cell, sheet.columns, sheet.rows), ((40, 40), 7, 6));
        assert_eq!((sheet.width(), sheet.pixels(), sheet.packed), (280, 280 * 240, &[1, 2][..]));
        assert_eq!(Sheet::parse(&file[..21]), None);
        assert_eq!(Sheet::parse(b"HHPN\0\x01"), None);
    }

    #[test]
    fn the_font_finds_its_glyphs_and_their_advances() {
        let mut file = b"HHFM".to_vec();
        for value in [1_u16, u16::from(b'0'), 10, 23, 32, 10, 2, 30] {
            file.extend(value.to_be_bytes());
        }
        for digit in 0..10_u16 {
            file.extend((352 + digit).to_be_bytes());
            file.extend((18 + digit).to_be_bytes());
        }
        let metrics = Metrics::parse(&file).unwrap();
        let (corner, advance) = metrics.glyph(b'7').unwrap();
        assert_eq!((corner, advance), ((7 * 23, 0), 359));
        assert_eq!(metrics.glyph(b'a'), None);
        assert_eq!(metrics.advance(b"12"), 353 + 354);
        assert_eq!(metrics.ink(b'8'), Some(26));
        assert_eq!(metrics.ink(b'a'), None);
        assert_eq!(metrics.width(b""), 0);
        assert_eq!(metrics.width(b"18"), 353 + 24 * 16);
        assert_eq!(Metrics::parse(&file[..file.len() - 2]), None);
    }

    #[test]
    fn metrics_need_their_header_and_every_glyph() {
        assert_eq!(Metrics::parse(b"HHFM\0\x02"), None);
        assert_eq!(Metrics::parse(b"HHPL"), None);
    }
}
