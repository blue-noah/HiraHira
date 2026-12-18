//! The formats of the assets in `assets/build/amiga` (the folder's README): `.hhp` for the
//! paintings, `.hhs` for the flower and digit sheets, `.metrics` for the digit metrics. The pixels
//! are chunky, one byte each, compressed with the LZ format of [`crate::unpack`]. Read only,
//! without allocating: the functions return views on the embedded bytes.

/// Reads a big-endian 16-bit integer.
fn word(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*data.get(at)?, *data.get(at + 1)?]))
}

/// Reads a big-endian 32-bit integer.
fn long(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes([*data.get(at)?, *data.get(at + 1)?, *data.get(at + 2)?, *data.get(at + 3)?]))
}

/// The painting's fixed colours: ink, paper and the season's flowers, from 0 to 23.
pub const FIXED: usize = 24;

/// A `.hhp` painting: size, colours and pixels still compressed. The painting's colours come in
/// sets of 16 that the copper loads in bands ([`crate::copper`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Painting<'a> {
    /// Width.
    pub width: u16,
    /// Height.
    pub height: u16,
    /// The rows of a band.
    pub band_rows: u16,
    /// The reload rows at the top of a band.
    pub load_rows: u16,
    /// How many colour sets.
    pub sets: u16,
    /// The painting's first colour.
    pub first: u16,
    /// The colours of a set.
    pub group: u16,
    /// The fixed colours, RGB.
    pub fixed: &'a [u8],
    /// The colours of the sets, RGB, set after set.
    pub colours: &'a [u8],
    /// The compressed pixels.
    pub packed: &'a [u8],
}

impl<'a> Painting<'a> {
    /// Reads a `.hhp`: none if it is not a version 1 `HHPN` with all its bytes.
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

    /// Colour `index` of set `set`.
    #[must_use]
    pub fn colour(&self, set: usize, index: usize) -> [u8; 3] {
        let at = (set * usize::from(self.group) + index) * 3;
        self.colours.get(at..at + 3).map_or([0; 3], |rgb| [rgb[0], rgb[1], rgb[2]])
    }

    /// Fixed colour `index`.
    #[must_use]
    pub fn fixed(&self, index: usize) -> [u8; 3] {
        let at = index * 3;
        self.fixed.get(at..at + 3).map_or([0; 3], |rgb| [rgb[0], rgb[1], rgb[2]])
    }

    /// The pixels, how many there are.
    #[must_use]
    pub const fn pixels(&self) -> usize {
        self.width as usize * self.height as usize
    }
}

/// The transparent pixel of the sheets.
pub const CLEAR: u8 = 0xFF;

/// A `.hhs` sheet: equal cells in columns and rows, pixels still compressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sheet<'a> {
    /// Width and height of a cell.
    pub cell: (u16, u16),
    /// Columns.
    pub columns: u16,
    /// Rows.
    pub rows: u16,
    /// The compressed pixels.
    pub packed: &'a [u8],
}

impl<'a> Sheet<'a> {
    /// Reads a `.hhs`: none if it is not a version 1 `HHSH` with all its bytes.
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

    /// The width of the sheet, in pixels: also the stride from one row to the next.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.cell.0 as usize * self.columns as usize
    }

    /// The pixels, how many there are.
    #[must_use]
    pub const fn pixels(&self) -> usize {
        self.width() * self.cell.1 as usize * self.rows as usize
    }
}

/// The flowers for a season's sprites, `.hhb`: for each flower a bank of 15 colours and the
/// frames already in the four planes of the attached sprites, compressed, each with the extents of
/// its rows after the planes: the first and the last pixel drawn, `$FF` and 0 in an empty row.
/// After them, at the end of the file, version 3 has the sway frames: the game does not read them
/// ([`crate::assets::parts`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Banks<'a> {
    /// The side of a frame.
    pub side: u16,
    /// The flowers.
    pub flowers: u16,
    /// The frames of a flower, before the sway frames.
    pub frames: u16,
    /// The words of a plane in a row.
    pub words: u16,
    /// The RGB colours, 15 per flower.
    pub colours: &'a [u8],
    /// The compressed frames, one stream per frame with its 16-bit length in front, flower after
    /// flower: row after row the four planes, then the two extents of each row.
    pub streams: &'a [u8],
}

impl<'a> Banks<'a> {
    /// The colours of a bank, besides transparent.
    pub const COLOURS: usize = 15;

    /// Reads a `.hhb`: none if it is not a version 3 `HHBK` with all the frames before the sway
    /// frames.
    #[must_use]
    pub fn parse(file: &'a [u8]) -> Option<Self> {
        if file.get(0..4)? != b"HHBK" || word(file, 4)? != 3 {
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

    /// How many bytes of the `.hhb` `file` come before its sway frames: the header, the banks and
    /// the streams of the frames of every flower, as many as the header says. At compile time,
    /// on a whole file: it fails to compile if the file is short.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "files of a few tens of KB")]
    pub const fn sheet_bytes(file: &[u8]) -> u32 {
        const fn be_word(file: &[u8], at: usize) -> usize {
            (file[at] as usize) << 8 | file[at + 1] as usize
        }
        let (flowers, frames) = (be_word(file, 8), be_word(file, 10));
        let mut at = 14 + flowers * Self::COLOURS * 3;
        let mut stream = 0;
        while stream < flowers * frames {
            at += 2 + be_word(file, at);
            stream += 1;
        }
        at as u32
    }

    /// The compressed stream of frame `frame` of flower `flower`: none if it is not all there.
    #[must_use]
    pub fn packed(&self, flower: usize, frame: usize) -> Option<&'a [u8]> {
        let mut at = 0;
        for _ in 0..flower * usize::from(self.frames) + frame {
            at += 2 + usize::from(word(self.streams, at)?);
        }
        let length = usize::from(word(self.streams, at)?);
        self.streams.get(at + 2..at + 2 + length)
    }

    /// Colour `slot`, from 0 to 14, of the bank of flower `flower`; black outside.
    #[must_use]
    pub fn colour(&self, flower: usize, slot: usize) -> [u8; 3] {
        let at = (flower * Self::COLOURS + slot) * 3;
        match self.colours.get(at..at + 3) {
            Some(&[red, green, blue]) if slot < Self::COLOURS => [red, green, blue],
            _ => [0; 3],
        }
    }

    /// The plane bytes of an unpacked frame: 2 per word, `words` words per plane, 4 planes per
    /// row. After them, in the stream, the extents: 2 bytes per row.
    #[must_use]
    pub const fn bytes(&self) -> usize {
        self.side as usize * 4 * self.words as usize * 2
    }
}

/// The font metrics, from the `.metrics`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metrics<'a> {
    /// The first character of the sheet.
    pub first: u8,
    /// How many characters.
    pub count: u8,
    /// Width and height of a cell.
    pub cell: (u16, u16),
    /// Columns of the sheet.
    pub columns: u16,
    /// The pen's x in the cell.
    pub origin: u16,
    /// The row of the baseline in the cell.
    pub baseline: u16,
    /// Per character: advance in sixteenths of a pixel and ink width.
    glyphs: &'a [u8],
}

impl<'a> Metrics<'a> {
    /// Reads a `.metrics`: none if it is not a version 1 `HHFM` with all its characters.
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

    /// The character's cell in the sheet, and its advance in sixteenths of a pixel.
    #[must_use]
    pub fn glyph(&self, character: u8) -> Option<((u16, u16), u16)> {
        let index = character.checked_sub(self.first).filter(|index| *index < self.count)?;
        let at = usize::from(index) * 4;
        let index = u16::from(index);
        let corner = ((index % self.columns) * self.cell.0, (index / self.columns) * self.cell.1);
        Some((corner, word(self.glyphs, at)?))
    }

    /// How wide a line is, in sixteenths of a pixel.
    #[must_use]
    pub fn advance(&self, text: &[u8]) -> u32 {
        text.iter()
            .filter_map(|&character| self.glyph(character))
            .map(|(_, advance)| u32::from(advance))
            .sum()
    }

    /// The width of the character's ink from the left edge of the cell, in pixels.
    #[must_use]
    pub fn ink(&self, character: u8) -> Option<u16> {
        let index = character.checked_sub(self.first).filter(|index| *index < self.count)?;
        word(self.glyphs, usize::from(index) * 4 + 2)
    }

    /// How wide a line is from the ink of the first letter to that of the last, in sixteenths of a
    /// pixel: the advances, but of the last letter only the ink.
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
        for value in [3_u16, 40, 2, 2, 3] {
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
        let sheet = file.len();
        file.extend([0, 1, 0xFF, 0xFD, 0, 1, 8, 0, 1, 9]);
        assert_eq!(Banks::sheet_bytes(&file), u32::try_from(sheet).unwrap(), "the sway frames come after");
        assert_eq!(
            Banks::parse(&file[..sheet]),
            Banks::parse(&file).map(|banks| Banks { streams: &banks.streams[..sheet - 14 - 90], ..banks })
        );
        file[5] = 2;
        assert!(Banks::parse(&file).is_none(), "version 2 is from before the sway frames");
        file[5] = 3;
        file[3] = b'X';
        assert!(Banks::parse(&file).is_none());
    }

    #[test]
    fn the_seasons_banks_are_read_up_to_the_sway_frames() {
        for season in ["spring", "summer", "autumn", "winter"] {
            let path =
                format!("{}/../../assets/build/amiga/sprites-{season}.hhb", env!("CARGO_MANIFEST_DIR"));
            let file = std::fs::read(path).unwrap();
            let sheet = usize::try_from(Banks::sheet_bytes(&file)).unwrap();
            let banks = Banks::parse(&file[..sheet]).unwrap();
            assert_eq!((banks.flowers, banks.frames), (7, 6), "{season}");
            let last = banks.packed(6, 5).unwrap();
            assert_eq!(last.as_ptr_range().end, file[..sheet].as_ptr_range().end, "{season}");
            let sway = usize::from(word(&file, sheet).unwrap());
            assert!(
                sway > 0 && file.len() > sheet + 2 + 2 * sway + 7 * sway * 2,
                "{season}: {sway} sway frames"
            );
        }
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
