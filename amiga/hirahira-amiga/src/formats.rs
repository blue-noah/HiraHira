//! I formati degli asset di `assets/build/amiga` (README della cartella): ILBM per i dipinti,
//! `.planes` per le tavole di fiori e font, `.metrics` per le misure del font. Solo lettura, senza
//! allocare: le funzioni restituiscono viste sui byte incorporati.

/// Legge un intero a 16 bit big-endian.
fn word(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*data.get(at)?, *data.get(at + 1)?]))
}

/// Legge un intero a 32 bit big-endian.
fn long(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes([*data.get(at)?, *data.get(at + 1)?, *data.get(at + 2)?, *data.get(at + 3)?]))
}

/// Un'immagine ILBM: misure, palette e corpo, ancora compresso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ilbm<'a> {
    /// Larghezza in pixel.
    pub width: u16,
    /// Altezza in righe.
    pub height: u16,
    /// Piani.
    pub planes: u8,
    /// Vero se ogni riga ha anche un piano di maschera, da saltare.
    pub masked: bool,
    /// Vero se il corpo è compresso con ByteRun1.
    pub compressed: bool,
    /// La palette, tre byte per colore.
    pub colours: &'a [u8],
    /// Il corpo: righe di piani.
    pub body: &'a [u8],
}

impl<'a> Ilbm<'a> {
    /// Legge un file `FORM ILBM`: nulla se non lo è, o se mancano `BMHD` e `BODY`.
    #[must_use]
    pub fn parse(data: &'a [u8]) -> Option<Self> {
        if data.get(0..4)? != b"FORM" || data.get(8..12)? != b"ILBM" {
            return None;
        }
        let end = (usize::try_from(long(data, 4)?).ok()? + 8).min(data.len());
        let mut header = None;
        let mut colours: &[u8] = &[];
        let mut body = None;
        let mut at = 12;
        while at + 8 <= end {
            let size = usize::try_from(long(data, at + 4)?).ok()?;
            let chunk = data.get(at + 8..at + 8 + size)?;
            match data.get(at..at + 4)? {
                b"BMHD" => header = Some(chunk),
                b"CMAP" => colours = chunk,
                b"BODY" => body = Some(chunk),
                _ => {}
            }
            at += 8 + size + (size & 1);
        }
        let header = header?;
        Some(Self {
            width: word(header, 0)?,
            height: word(header, 2)?,
            planes: *header.get(8)?,
            masked: *header.get(9)? == 1,
            compressed: *header.get(10)? == 1,
            colours,
            body: body?,
        })
    }

    /// I byte di una riga di un piano.
    #[must_use]
    pub const fn row_bytes(&self) -> usize {
        (self.width as usize).div_ceil(16) * 2
    }

    /// Decomprime il corpo e passa ogni riga di ogni piano a `row(piano, riga, byte)`, dall'alto.
    /// Falso se il corpo finisce prima o le righe sono più larghe di 64 byte.
    pub fn decode(&self, mut row: impl FnMut(usize, usize, &[u8])) -> bool {
        let row_bytes = self.row_bytes();
        let mut buffer = [0_u8; 64];
        let Some(line) = buffer.get_mut(..row_bytes) else {
            return false;
        };
        let stored = usize::from(self.planes) + usize::from(self.masked);
        let mut body = self.body;
        for y in 0..usize::from(self.height) {
            for plane in 0..stored {
                let Some(rest) = (if self.compressed { unpack(body, line) } else { copy(body, line) }) else {
                    return false;
                };
                body = rest;
                if plane < usize::from(self.planes) {
                    row(plane, y, line);
                }
            }
        }
        true
    }
}

/// Copia una riga non compressa: il resto del corpo.
fn copy<'a>(body: &'a [u8], line: &mut [u8]) -> Option<&'a [u8]> {
    line.copy_from_slice(body.get(..line.len())?);
    body.get(line.len()..)
}

/// Decomprime una riga in ByteRun1: il resto del corpo.
fn unpack<'a>(mut body: &'a [u8], line: &mut [u8]) -> Option<&'a [u8]> {
    let mut at = 0;
    while at < line.len() {
        let (&head, rest) = body.split_first()?;
        let count = i8::from_be_bytes([head]);
        if count >= 0 {
            let run = usize::from(count.unsigned_abs()) + 1;
            line.get_mut(at..at + run)?.copy_from_slice(rest.get(..run)?);
            body = rest.get(run..)?;
            at += run;
        } else if count != i8::MIN {
            let run = usize::from(count.unsigned_abs()) + 1;
            let (&value, after) = rest.split_first()?;
            line.get_mut(at..at + run)?.fill(value);
            body = after;
            at += run;
        } else {
            body = rest;
        }
    }
    Some(body)
}

/// Una tavola `.planes`: piani grezzi in celle, con la maschera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sheet<'a> {
    /// Larghezza in pixel.
    pub width: u16,
    /// Altezza in righe.
    pub height: u16,
    /// Byte per riga di un piano.
    pub bytes_per_row: u16,
    /// Piani.
    pub depth: u16,
    /// Larghezza e altezza di una cella.
    pub cell: (u16, u16),
    /// I piani, uno dopo l'altro, e la maschera.
    pub data: &'a [u8],
}

impl<'a> Sheet<'a> {
    /// Dove cominciano i piani.
    const HEADER: usize = 24;

    /// Legge una tavola: nulla se non è un `HHPL` della versione 1 con tutti i suoi byte.
    #[must_use]
    pub fn parse(file: &'a [u8]) -> Option<Self> {
        if file.get(0..4)? != b"HHPL" || word(file, 4)? != 1 {
            return None;
        }
        let sheet = Self {
            width: word(file, 6)?,
            height: word(file, 8)?,
            bytes_per_row: word(file, 10)?,
            depth: word(file, 12)?,
            cell: (word(file, 14)?, word(file, 16)?),
            data: file.get(Self::HEADER..)?,
        };
        (sheet.data.len() >= sheet.plane_size() * (usize::from(sheet.depth) + 1)).then_some(sheet)
    }

    /// I byte di un piano.
    #[must_use]
    pub const fn plane_size(&self) -> usize {
        self.bytes_per_row as usize * self.height as usize
    }

    /// Dove comincia il piano `plane` nei dati; la maschera è il piano `depth`.
    #[must_use]
    pub const fn plane_offset(&self, plane: usize) -> usize {
        plane * self.plane_size()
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

    const PAINTING: &[u8] = include_bytes!("../../../assets/build/amiga/garden-spring.iff");
    const BLOSSOMS: &[u8] = include_bytes!("../../../assets/build/amiga/blossoms-spring.planes");
    const FONT: &[u8] = include_bytes!("../../../assets/build/amiga/font-12.planes");
    const METRICS: &[u8] = include_bytes!("../../../assets/build/amiga/font-12.metrics");
    const DIGITS: &[u8] = include_bytes!("../../../assets/build/amiga/digits.planes");
    const DIGIT_METRICS: &[u8] = include_bytes!("../../../assets/build/amiga/digits.metrics");

    #[test]
    fn a_painting_is_a_full_screen_with_256_colours() {
        let painting = Ilbm::parse(PAINTING).unwrap();
        assert_eq!((painting.width, painting.height, painting.planes), (320, 256, 8));
        assert!(painting.compressed);
        assert!(!painting.masked);
        assert_eq!(painting.colours.len(), 256 * 3);
        assert_eq!(painting.row_bytes(), 40);
    }

    #[test]
    fn a_painting_decodes_every_row_of_every_plane() {
        let painting = Ilbm::parse(PAINTING).unwrap();
        let mut rows = 0;
        let mut painted = false;
        assert!(painting.decode(|plane, y, bytes| {
            rows += 1;
            assert!(plane < 8 && y < 256 && bytes.len() == 40);
            // Niente bande: il dipinto, dal colore 64, ha il bit 6 o il 7 acceso anche in cima.
            if y == 0 && plane >= 6 {
                painted |= bytes[..4].iter().any(|&byte| byte != 0);
            }
        }));
        assert_eq!(rows, 256 * 8);
        assert!(painted);
    }

    #[test]
    fn byterun1_copies_literals_repeats_runs_and_skips_the_no_op() {
        let body = [2, 1, 2, 3, 0xFE, 9, 0x80, 0, 7, 0xAA];
        let mut line = [0_u8; 7];
        let rest = unpack(&body, &mut line).unwrap();
        assert_eq!(line, [1, 2, 3, 9, 9, 9, 7]);
        assert_eq!(rest, [0xAA]);
    }

    #[test]
    fn a_short_body_does_not_decode() {
        let painting = Ilbm::parse(PAINTING).unwrap();
        let short = Ilbm { body: &painting.body[..100], ..painting };
        assert!(!short.decode(|_, _, _| {}));
        let raw = Ilbm { compressed: false, body: &[0; 79], width: 320, height: 1, planes: 2, ..painting };
        assert!(!raw.decode(|_, _, _| {}));
        let wide = Ilbm { width: 1024, ..painting };
        assert!(!wide.decode(|_, _, _| {}));
    }

    #[test]
    fn an_uncompressed_body_with_a_mask_skips_the_mask() {
        let body = [1, 2, 3, 4, 5, 6];
        let image = Ilbm {
            width: 16,
            height: 1,
            planes: 2,
            masked: true,
            compressed: false,
            colours: &[],
            body: &body,
        };
        let mut seen = [[0_u8; 2]; 2];
        assert!(image.decode(|plane, _, bytes| seen[plane].copy_from_slice(bytes)));
        assert_eq!(seen, [[1, 2], [3, 4]]);
    }

    #[test]
    fn other_files_are_not_paintings() {
        assert_eq!(Ilbm::parse(b"FORM\0\0\0\x04ANIM"), None);
        assert_eq!(Ilbm::parse(b"FORM\0\0\0\x04ILBM"), None);
        assert_eq!(Ilbm::parse(b"FOR"), None);
    }

    #[test]
    fn the_blossom_sheet_has_six_places_and_seven_frames_of_20_pixels() {
        let sheet = Sheet::parse(BLOSSOMS).unwrap();
        assert_eq!((sheet.width, sheet.height, sheet.bytes_per_row, sheet.depth), (120, 140, 16, 8));
        assert_eq!(sheet.cell, (20, 20));
        assert_eq!(sheet.plane_offset(8), 8 * 16 * 140);
        // La maschera copre almeno un pixel del centro di ogni fiore aperto.
        let mask = &sheet.data[sheet.plane_offset(8)..];
        let shown = |x: usize, y: usize| mask[y * 16 + x / 8] >> (7 - x % 8) & 1 == 1;
        assert!((0..6).all(|place| shown(place * 20 + 10, 10)));
    }

    #[test]
    fn a_sheet_needs_its_header_and_all_its_planes() {
        assert_eq!(Sheet::parse(&BLOSSOMS[..BLOSSOMS.len() - 1]), None);
        assert_eq!(Sheet::parse(b"HHPL\0\x02"), None);
        assert_eq!(Sheet::parse(b"ILBM"), None);
    }

    #[test]
    fn the_font_finds_its_glyphs_and_their_advances() {
        let sheet = Sheet::parse(FONT).unwrap();
        let metrics = Metrics::parse(METRICS).unwrap();
        assert_eq!((metrics.first, metrics.count, metrics.columns), (32, 95, 16));
        assert_eq!(metrics.cell, sheet.cell);
        let (corner, advance) = metrics.glyph(b'1').unwrap();
        assert_eq!(corner, (metrics.cell.0, metrics.cell.1));
        assert!(advance > 16 * 3 && advance < 16 * 12);
        assert_eq!(metrics.glyph(b'\n'), None);
        assert_eq!(metrics.glyph(0x7F), None);
        assert_eq!(metrics.advance(b"11"), 2 * u32::from(advance));
    }

    #[test]
    fn the_digits_are_ten_brushed_cells_from_zero() {
        let sheet = Sheet::parse(DIGITS).unwrap();
        let metrics = Metrics::parse(DIGIT_METRICS).unwrap();
        assert_eq!((metrics.first, metrics.count, metrics.columns), (b'0', 10, 10));
        assert_eq!(metrics.cell, sheet.cell);
        assert_eq!(sheet.width, 10 * sheet.cell.0);
        assert_eq!(metrics.baseline, metrics.origin + 14);
        let (corner, advance) = metrics.glyph(b'7').unwrap();
        assert_eq!(corner, (7 * metrics.cell.0, 0));
        assert_eq!(advance, 176);
        let ink = metrics.ink(b'8').unwrap();
        assert!(ink > metrics.origin + 6 && ink < metrics.cell.0);
        assert_eq!(metrics.ink(b'a'), None);
        assert_eq!(metrics.width(b""), 0);
        assert_eq!(metrics.width(b"8"), u32::from(ink - metrics.origin) * 16);
        assert_eq!(metrics.width(b"88"), 176 + u32::from(ink - metrics.origin) * 16);
    }

    #[test]
    fn metrics_need_their_header_and_every_glyph() {
        assert_eq!(Metrics::parse(&METRICS[..METRICS.len() - 2]), None);
        assert_eq!(Metrics::parse(b"HHFM\0\x02"), None);
        assert_eq!(Metrics::parse(b"HHPL"), None);
    }
}
