//! The formats of the assets in `assets/build/amiga` (the folder's README): `.hhp` for the
//! paintings, `.hhs` for the flower and digit sheets, `.hhc` for the flower cells the game draws,
//! each on a palette of its own and in nibbles, `.hhb` for the flowers of the sprites,
//! `.metrics` for the digit metrics, and the extras of the second disk, `HiraHira.ext`
//! ([`Extras`]). The pixels are chunky, one byte each, or planar for the sprites, compressed with
//! the LZ format of [`crate::unpack`]. Read only, without allocating: the functions return views
//! on the bytes.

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
    /// The compressed pixels ([`crate::coded`]).
    pub packed: &'a [u8],
}

impl<'a> Painting<'a> {
    /// Reads a `.hhp`: none if it is not a version 2 `HHPN` with all its bytes.
    #[must_use]
    pub fn parse(file: &'a [u8]) -> Option<Self> {
        if file.get(0..4)? != b"HHPN" || word(file, 4)? != 2 {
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
    /// The compressed pixels ([`crate::coded`]).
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

/// A `.hhc` file: some cells of a flower sheet, each on a palette of its own and in nibbles
/// ([`crate::packed::PackedCell`]), still compressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cells<'a> {
    /// Width and height of a cell.
    pub cell: (u16, u16),
    /// The cells.
    pub cells: u16,
    /// The colours of a cell's palette.
    pub colours: u16,
    /// The compressed cells.
    pub packed: &'a [u8],
}

impl<'a> Cells<'a> {
    /// Reads a `.hhc`: none if it is not a version 1 `HHCL` with all its bytes.
    #[must_use]
    pub fn parse(file: &'a [u8]) -> Option<Self> {
        if file.get(0..4)? != b"HHCL" || word(file, 4)? != 1 {
            return None;
        }
        let packed = usize::try_from(long(file, 16)?).ok()?;
        Some(Self {
            cell: (word(file, 6)?, word(file, 8)?),
            cells: word(file, 10)?,
            colours: word(file, 12)?,
            packed: file.get(20..20 + packed)?,
        })
    }
}

/// The flowers for a season's sprites, `.hhb`: for each flower a bank of 15 colours and the
/// frames already in the four planes of the attached sprites, compressed, each with the extents of
/// its rows after the planes: the first and the last pixel drawn, `$FF` and 0 in an empty row. The
/// sway frames of the falling pair are in the extras of the second disk ([`Sway`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Banks<'a> {
    /// The side of a frame.
    pub side: u16,
    /// The flowers.
    pub flowers: u16,
    /// The frames of a flower.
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

    /// Reads a `.hhb`: none if it is not a version 2 `HHBK` with all its frames.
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

    /// The compressed stream of frame `frame` of flower `flower`: none if it is not all there.
    #[must_use]
    pub fn packed(&self, flower: usize, frame: usize) -> Option<&'a [u8]> {
        stream(self.streams, flower * usize::from(self.frames) + frame)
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

/// Stream `index` of `streams`, each with its 16-bit length in front: none if it is not all there.
fn stream(streams: &[u8], index: usize) -> Option<&[u8]> {
    let mut at = 0;
    for _ in 0..index {
        at += 2 + usize::from(word(streams, at)?);
    }
    let length = usize::from(word(streams, at)?);
    streams.get(at + 2..at + 2 + length)
}

/// The extras of the optional second disk, `HiraHira.ext` (`extras.rs` in
/// `crates/hirahira_assets/src/amiga`): `HHEX`, the version, [`Extras::VERSION`], and the number of
/// entries, as 16-bit big-endian, then the table of contents, an [`Entry`] of
/// [`Extras::ENTRY`] bytes for each section, then the sections. The game reads the head and the
/// table first, and then only the sections it knows, season by season ([`Entry`]); the kinds it
/// does not know it skips, so the second disk can grow without breaking the games already out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extras {
    /// The entries of the table.
    pub entries: u16,
}

impl Extras {
    /// The version of the container.
    pub const VERSION: u16 = 1;
    /// The bytes of the head, before the table.
    pub const HEAD: usize = 8;
    /// The bytes of an entry.
    pub const ENTRY: usize = 16;
    /// The most entries the game reads: four seasons and many kinds.
    pub const MOST: u16 = 64;

    /// Reads the head: none if it is not a version 1 `HHEX`, or if the table is too long.
    #[must_use]
    pub fn parse(head: &[u8]) -> Option<Self> {
        if head.get(0..4)? != b"HHEX" || word(head, 4)? != Self::VERSION {
            return None;
        }
        let entries = word(head, 6)?;
        (entries <= Self::MOST).then_some(Self { entries })
    }

    /// The bytes of the head and the table.
    #[must_use]
    pub const fn table_bytes(&self) -> usize {
        Self::HEAD + Self::ENTRY * self.entries as usize
    }

    /// Entry `index` of the table, from `file`, which starts with the head and the table.
    #[must_use]
    pub fn entry(&self, file: &[u8], index: usize) -> Option<Entry> {
        if index >= usize::from(self.entries) {
            return None;
        }
        let at = Self::HEAD + Self::ENTRY * index;
        Some(Entry {
            season: word(file, at)?,
            kind: word(file, at + 2)?,
            base: long(file, at + 4)?,
            offset: long(file, at + 8)?,
            length: long(file, at + 12)?,
        })
    }
}

/// An entry of the table of the extras: the season, the kind of section, the fingerprint of the
/// file of the first disk it was made for, and where the section is in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The season, 0 spring to 3 winter.
    pub season: u16,
    /// The kind: [`Entry::SWAY`], or one the game does not know and skips.
    pub kind: u16,
    /// The 32-bit FNV-1a fingerprint ([`fingerprint`]) of the file of the first disk the section
    /// belongs to: for the sway frames, the season's `.hhb`.
    pub base: u32,
    /// Where the section starts, from the start of the file.
    pub offset: u32,
    /// Its bytes.
    pub length: u32,
}

impl Entry {
    /// The sway frames of the falling pair ([`Sway`]). Kind 2 held the sounds until they moved to
    /// the first disk (ADR 0036).
    pub const SWAY: u16 = 1;
}

/// The 32-bit FNV-1a fingerprint of `bytes`, at compile time too: the base of a section of the
/// extras.
#[must_use]
pub const fn fingerprint(bytes: &[u8]) -> u32 {
    let mut hash = 0x811C_9DC5_u32;
    let mut at = 0;
    while at < bytes.len() {
        hash = (hash ^ bytes[at] as u32).wrapping_mul(0x0100_0193);
        at += 1;
    }
    hash
}

/// The sway frames of a season, a section of the extras: the open flower of each of the seven
/// kinds turned by a few angles, in the bank of the season's `.hhb` ([`Banks`]). The side of a
/// frame, the flowers, the words of a plane in a row and the angles, as 16-bit big-endian; the
/// angles, in degrees, signed, positive clockwise on the screen like frames 4 and 5; then flower
/// after flower and angle after angle the stream of the frame, with its 16-bit length in front, as
/// in the `.hhb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sway<'a> {
    /// The side of a frame.
    pub side: u16,
    /// The flowers.
    pub flowers: u16,
    /// The words of a plane in a row.
    pub words: u16,
    /// The angles, as signed 16-bit big-endian words.
    angles: &'a [u8],
    /// The compressed frames.
    streams: &'a [u8],
}

impl<'a> Sway<'a> {
    /// The most angles the game keeps.
    pub const MOST: usize = 16;

    /// Reads a section: none if it is short or has more than [`Sway::MOST`] angles.
    #[must_use]
    pub fn parse(section: &'a [u8]) -> Option<Self> {
        let count = usize::from(word(section, 6)?);
        if count > Self::MOST {
            return None;
        }
        let sway = Self {
            side: word(section, 0)?,
            flowers: word(section, 2)?,
            words: word(section, 4)?,
            angles: section.get(8..8 + 2 * count)?,
            streams: section.get(8 + 2 * count..)?,
        };
        Some(sway)
    }

    /// How many angles.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.angles.len() / 2
    }

    /// Angle `index`, in degrees, positive clockwise; 0 outside.
    #[must_use]
    pub fn angle(&self, index: usize) -> i16 {
        word(self.angles, 2 * index).map_or(0, u16::cast_signed)
    }

    /// The compressed stream of flower `flower` turned by angle `index`: none if it is not all there.
    #[must_use]
    pub fn packed(&self, flower: usize, index: usize) -> Option<&'a [u8]> {
        if index >= self.count() {
            return None;
        }
        stream(self.streams, flower * self.count() + index)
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
        file[5] = 3;
        assert!(Banks::parse(&file).is_none(), "version 3 had the sway frames at the end");
        file[5] = 2;
        file[3] = b'X';
        assert!(Banks::parse(&file).is_none());
    }

    fn assets(name: &str) -> Vec<u8> {
        std::fs::read(format!("{}/../../assets/build/amiga/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn the_seasons_banks_have_seven_flowers_of_six_frames() {
        for season in ["spring", "summer", "autumn", "winter"] {
            let file = assets(&format!("sprites-{season}.hhb"));
            let banks = Banks::parse(&file).unwrap();
            assert_eq!((banks.flowers, banks.frames), (7, 6), "{season}");
            let last = banks.packed(6, 5).unwrap();
            assert_eq!(last.as_ptr_range().end, file.as_ptr_range().end, "{season}");
        }
    }

    /// An extras file with two sections: a sway section for spring and one of a kind unknown.
    fn extras() -> Vec<u8> {
        let mut sway = Vec::new();
        for value in [2_u16, 2, 3, 2, (-3_i16).cast_unsigned(), 6] {
            sway.extend(value.to_be_bytes());
        }
        for stream in [&[1_u8][..], &[2, 2], &[], &[4]] {
            sway.extend(u16::try_from(stream.len()).unwrap().to_be_bytes());
            sway.extend(stream);
        }
        let mut file = b"HHEX\0\x01\0\x02".to_vec();
        let table = 8 + 2 * 16;
        for (season, kind, base, offset, length) in
            [(0_u16, 1_u16, 0xCAFE_F00D_u32, table, sway.len()), (2, 77, 0, table + sway.len(), 3)]
        {
            file.extend(season.to_be_bytes());
            file.extend(kind.to_be_bytes());
            file.extend(base.to_be_bytes());
            file.extend(u32::try_from(offset).unwrap().to_be_bytes());
            file.extend(u32::try_from(length).unwrap().to_be_bytes());
        }
        file.extend(sway);
        file.extend([9, 9, 9]);
        file
    }

    #[test]
    fn the_extras_have_a_table_of_their_sections() {
        let file = extras();
        let head = Extras::parse(&file).unwrap();
        assert_eq!((head.entries, head.table_bytes()), (2, 40));
        let first = head.entry(&file, 0).unwrap();
        assert_eq!(first, Entry { season: 0, kind: Entry::SWAY, base: 0xCAFE_F00D, offset: 40, length: 24 });
        let second = head.entry(&file, 1).unwrap();
        assert_eq!((second.season, second.kind, second.offset, second.length), (2, 77, 64, 3));
        assert_eq!(head.entry(&file, 2), None);
        assert_eq!(head.entry(&file[..30], 1), None, "a short table");
        let mut other = file.clone();
        other[5] = 2;
        assert_eq!(Extras::parse(&other), None, "another version");
        other[5] = 1;
        other[6..8].copy_from_slice(&65_u16.to_be_bytes());
        assert_eq!(Extras::parse(&other), None, "too many entries");
        assert_eq!(Extras::parse(b"HHBK\0\x01\0\x01"), None);
    }

    #[test]
    fn a_sway_section_has_its_angles_and_one_stream_per_flower_and_angle() {
        let file = extras();
        let sway = Sway::parse(&file[40..64]).unwrap();
        assert_eq!((sway.side, sway.flowers, sway.words, sway.count()), (2, 2, 3, 2));
        assert_eq!((sway.angle(0), sway.angle(1), sway.angle(2)), (-3, 6, 0));
        assert_eq!((sway.packed(0, 0), sway.packed(0, 1)), (Some(&[1][..]), Some(&[2, 2][..])));
        assert_eq!((sway.packed(1, 0), sway.packed(1, 1)), (Some(&[][..]), Some(&[4][..])));
        assert_eq!((sway.packed(0, 2), sway.packed(2, 0)), (None, None));
        assert_eq!(Sway::parse(&file[40..45]), None, "short");
        let mut many = file[40..64].to_vec();
        many[6..8].copy_from_slice(&17_u16.to_be_bytes());
        assert_eq!(Sway::parse(&many), None, "too many angles");
    }

    #[test]
    fn the_fingerprint_is_fnv_1a_at_compile_time_too() {
        const EMPTY: u32 = fingerprint(b"");
        assert_eq!(
            (EMPTY, fingerprint(b"a"), fingerprint(b"foobar")),
            (0x811C_9DC5, 0xE40C_292C, 0xBF9C_F968)
        );
    }

    /// The extras of the build: four sway sections, one per season, each made for the season's
    /// `.hhb` as it is, with twelve angles for the seven flowers, every frame unpacking whole.
    #[test]
    fn the_extras_of_the_build_have_the_sway_frames_of_every_season() {
        let file = assets("extras.hhx");
        let head = Extras::parse(&file).unwrap();
        assert_eq!(head.entries, 4);
        for (index, season) in ["spring", "summer", "autumn", "winter"].into_iter().enumerate() {
            let entry = head.entry(&file, index).unwrap();
            assert_eq!((usize::from(entry.season), entry.kind), (index, Entry::SWAY));
            assert_eq!(entry.base, fingerprint(&assets(&format!("sprites-{season}.hhb"))), "{season}");
            let at = usize::try_from(entry.offset).unwrap();
            let sway = Sway::parse(&file[at..at + usize::try_from(entry.length).unwrap()]).unwrap();
            let angles: Vec<i16> = (0..sway.count()).map(|angle| sway.angle(angle)).collect();
            assert_eq!(angles, [-25, -20, -15, -10, -6, -3, 3, 6, 10, 15, 20, 25]);
            assert_eq!((sway.side, sway.flowers, sway.words), (40, 7, 3));
            for flower in 0..7 {
                for angle in 0..12 {
                    let mut raw = [0_u8; 40 * 4 * 3 * 2 + 80];
                    let packed = sway.packed(flower, angle).unwrap();
                    assert_eq!(crate::unpack::unpack(packed, &mut raw), Some(raw.len()), "{season}");
                }
            }
        }
    }

    fn painting() -> Vec<u8> {
        let mut file = b"HHPN".to_vec();
        for value in [2_u16, 640, 512, 32, 4, 17, 32, 16] {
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
    fn the_cells_file_has_its_cells_and_their_palette() {
        let mut file = b"HHCL".to_vec();
        for value in [1_u16, 40, 40, 37, 16, 0] {
            file.extend(value.to_be_bytes());
        }
        file.extend(3_u32.to_be_bytes());
        file.extend([1, 2, 3]);
        let cells = Cells::parse(&file).unwrap();
        assert_eq!(
            (cells.cell, cells.cells, cells.colours, cells.packed),
            ((40, 40), 37, 16, &[1, 2, 3][..])
        );
        assert_eq!(Cells::parse(&file[..22]), None);
        assert_eq!(Cells::parse(b"HHSH\0\x01"), None);
        file[5] = 2;
        assert_eq!(Cells::parse(&file), None, "another version");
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
