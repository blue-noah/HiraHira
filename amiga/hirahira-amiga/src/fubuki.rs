//! Hana-fubuki (花吹雪), the loader (ADR 0036): shown while the game works, at the start while
//! the first season is read from disk and painted, and at a long season change.
//!
//! A screen of its own in front of the game's, lores 320 × 256 in AGA dual playfield. **In front**,
//! four planes: the title in EB Garamond, ひらひら under it at the start, the vertical inscription
//! on the right with its red seal, the line of the time left, and the ensō that the petals paint as
//! the work goes on, slot by slot ([`Slot`]). **Behind**, three planes, double-buffered: a storm of
//! petals turning around the middle and coming towards the viewer ([`Storm`]), the far ones small
//! and lost in the fog of the paper, drawn by the blitter; the nearest, 16 to 30 pixels, are 32-
//! pixel sprites in front of them. The depth is all in the colours: a petal knows only its class,
//! and the class is a fog level, a colour that the copper mixes with the paper of each band of 8
//! lines ([`Layout`]). The colour 0 changes at every line, in 24 bits: the paper's gradient.
//!
//! At every step the storm moves on, the bobs of two steps ago are cleared from the buffer behind
//! and the new ones drawn, the sprites' chains written, and the buffers swapped in the system's
//! copper list ([`Hooks`]), outside the lines in which the copper reads it. A step is a field on
//! the 68030, where the storm calms down while the game paints; on the stock A1200 the bobs move
//! every other step while the disk is read, and while the game paints the storm settles into the
//! paper and only the ensō goes on. At every tenth of the
//! work a bell rings, from the loader's theme ([`crate::paula`]). At the end the storm fades into
//! the paper, the rest of the ensō is stamped, and everything fades to the washi from which the
//! game appears ([`toward`]).
//!
//! The pictures, the shapes, the colours and the tables come from `loader.hhl`
//! (`crates/hirahira_assets/src/amiga/loader.rs`), at the start of `HiraHira.dat`: when the loader
//! opens it reads the head and only the three sections it shows ([`entry`]). Here they are read and
//! put together, tested on the Mac. The screen itself is in [`screen`].

/// The screen's size, in lores pixels.
pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 256;
/// The bytes of a row of a plane.
pub const ROW: usize = WIDTH / 8;
/// The front planes and the back ones.
pub const FRONT: usize = 4;
pub const BACK: usize = 3;
/// The bytes of a front plane, and of a back buffer, interleaved.
pub const PLANE: usize = ROW * HEIGHT;
pub const BACK_BYTES: usize = PLANE * BACK;
/// The first row a petal may cover: the copper is still writing the first ones.
pub const TOP: i32 = 4;
/// The screen's first line on the beam.
pub const ORIGIN_V: u32 = 44;
/// `HSTART` of the screen's first pixel.
pub const ORIGIN_H: i32 = 128;

/// An RGB colour.
pub type Rgb = [u8; 3];

/// The washi of each season, spring to winter: the tone the game's colours fade from and to.
pub const WASHI: [Rgb; 4] = [[0xF2, 0xEA, 0xE0], [0xEC, 0xEF, 0xE4], [0xF1, 0xE6, 0xD3], [0xE6, 0xEB, 0xF0]];

/// From `from` to `to` by `share` 256ths.
#[must_use]
pub fn mix(from: Rgb, to: Rgb, share: u32) -> Rgb {
    let share = share.min(256);
    core::array::from_fn(|channel| {
        let value = (u32::from(from[channel]) * (256 - share) + u32::from(to[channel]) * share) / 256;
        u8::try_from(value).unwrap_or(u8::MAX)
    })
}

/// The colour `rgb` at `level` sixteenths of its light, the rest of the way towards the washi
/// `veil`: the game fades out to the paper and back in from it.
#[must_use]
pub fn toward(rgb: Rgb, veil: Rgb, level: u32) -> Rgb {
    Veil::new(veil, level).apply(rgb)
}

/// The light of a fade, from the washi `veil` to the colours: made once for all the colours of a
/// step, it costs one 16-bit multiplication per channel, as much as a fade to black.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Veil {
    base: [u16; 3],
    level: u16,
}

impl Veil {
    /// The veil `veil` at `level` sixteenths of the colours' light.
    #[must_use]
    pub fn new(veil: Rgb, level: u32) -> Self {
        let level = u16::try_from(level.min(16)).unwrap_or(16);
        Self { base: veil.map(|value| u16::from(value) * (16 - level)), level }
    }

    /// The colour `rgb` through the veil.
    #[must_use]
    pub fn apply(self, rgb: Rgb) -> Rgb {
        core::array::from_fn(|channel| {
            let value = (u16::from(rgb[channel]) * self.level + self.base[channel]) >> 4;
            u8::try_from(value).unwrap_or(u8::MAX)
        })
    }
}

/// The work still to do, and how long it should take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Estimate {
    /// The fields since the work began.
    pub fields: u32,
    /// The bytes read so far, or guessed, and still to read; the speed of the disk, bytes in so
    /// many fields, once measured.
    pub read: (u32, u32),
    pub rate: Option<(u32, u32)>,
    /// The painting: the rows done, out of how many, the field it began at and the one its rows
    /// were all done at.
    pub rows: (u32, u32),
    pub painting_from: Option<u32>,
    pub rows_done_at: Option<u32>,
    /// How many fields the rows of a painting take on this machine, before they are measured, and
    /// how many the work after them, the flowers and their colours.
    pub paint_fields: u32,
    pub after_rows: u32,
}

impl Estimate {
    /// The fields still to wait, if they can be told: from the speed of the disk, once measured,
    /// and from the painting's, once it has begun.
    #[must_use]
    pub fn fields_left(&self) -> Option<u32> {
        let (_, left) = self.read;
        let reading = if left == 0 {
            0
        } else {
            let (bytes, fields) = self.rate?;
            u32::try_from(u64::from(left) * u64::from(fields) / u64::from(bytes.max(1))).unwrap_or(u32::MAX)
        };
        let (done, rows) = self.rows;
        let painting = match (self.painting_from, self.rows_done_at) {
            (_, Some(at)) => self.after_rows.saturating_sub(self.fields.saturating_sub(at)),
            (Some(from), None) if done >= 32 => {
                let fields = self.fields.saturating_sub(from);
                rows.saturating_sub(done) * fields / done + self.after_rows
            }
            _ => self.paint_fields * rows.saturating_sub(done) / rows.max(1) + self.after_rows,
        };
        Some(reading.saturating_add(painting))
    }

    /// How far the work has gone, in 1024ths, by time: the fields passed out of those passed and
    /// still to wait.
    #[must_use]
    pub fn progress(&self) -> u32 {
        let Some(left) = self.fields_left() else {
            return 0;
        };
        u32::try_from(u64::from(self.fields) * 1024 / u64::from(self.fields + left).max(1)).unwrap_or(1024)
    }
}

/// A big-endian word of `bytes` at `at`, 0 outside.
#[must_use]
pub fn word(bytes: &[u8], at: usize) -> u32 {
    bytes.get(at..at + 2).map_or(0, |pair| u32::from(pair[0]) << 8 | u32::from(pair[1]))
}

/// A big-endian long of `bytes` at `at`, 0 outside.
#[must_use]
pub fn long(bytes: &[u8], at: usize) -> u32 {
    word(bytes, at) << 16 | word(bytes, at + 2)
}

/// The sections of `loader.hhl`.
pub const COMMON: usize = 0;
/// The front playfield of the start; those of the seasons follow.
pub const FRONTS: usize = 1;
/// The colours and the shapes of spring; the other seasons follow.
pub const SEASONS: usize = 6;
/// The version of the file.
const VERSION: u32 = 1;

/// The sections of `loader.hhl`, at most.
pub const SECTIONS: usize = 10;
/// The bytes of the head of `loader.hhl` with the table of its sections: what the game reads
/// first, to know where the sections it needs are.
pub const HEAD: usize = 8 + 12 * SECTIONS;

/// Where section `index` of `loader.hhl` is, from the head `head`: its offset in the file, its
/// bytes packed and its size unpacked.
#[must_use]
pub fn entry(head: &[u8], index: usize) -> Option<(usize, usize, usize)> {
    if head.get(..4)? != b"HHLD" || word(head, 4) != VERSION || index >= word(head, 6) as usize {
        return None;
    }
    let entry = 8 + 12 * index;
    head.get(entry..entry + 12)?;
    Some((long(head, entry) as usize, long(head, entry + 4) as usize, long(head, entry + 8) as usize))
}

/// The places of the ensō.
pub const SLOTS: usize = 262;
/// The pieces of the line of the time left: the digits, "about", "seconds", "a moment".
pub const PIECES: usize = 13;
const ABOUT: usize = 10;
const SECONDS: usize = 11;
const MOMENT: usize = 12;
/// The entries of the sine and of the depth tables.
pub const SINES: usize = 1024;
pub const DEPTHS: usize = 256;

/// A place of the ensō: its centre, its tone (0 the deepest) and its stamp (size × 8 +
/// orientation).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Slot {
    pub x: i32,
    pub y: i32,
    pub tone: u8,
    pub stamp: u8,
}

/// A piece of the line of the time left: where its tones are, its advance in sixteenths of a
/// pixel, its width and height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Piece {
    pub at: usize,
    pub advance: u32,
    pub width: usize,
    pub height: usize,
}

/// The common section, unpacked: the slots, the pieces and the storm's tables.
#[derive(Clone, Copy, Debug)]
pub struct Common<'a> {
    bytes: &'a [u8],
    pub pieces: [Piece; PIECES],
    /// The tables, copied out of the file once: read for every petal in every field.
    sine: [i16; SINES],
    scale: [u16; DEPTHS],
    approach: [u16; DEPTHS],
    turn: [u16; DEPTHS],
    class: [u8; DEPTHS],
    radius: [u16; 256],
}

impl<'a> Common<'a> {
    /// The section in `bytes`, if it is whole.
    #[must_use]
    pub fn parse(bytes: &'a [u8]) -> Option<Self> {
        let mut common = Self::empty();
        common.read(bytes).then_some(common)
    }

    /// Reads the section in `bytes` into this one, in place: it is too big for the game's stack.
    /// False if it is not whole.
    pub fn read(&mut self, bytes: &'a [u8]) -> bool {
        if word(bytes, 0) as usize != SLOTS {
            return false;
        }
        let mut at = 2 + 6 * SLOTS;
        if word(bytes, at) as usize != PIECES {
            return false;
        }
        at += 2;
        for piece in &mut self.pieces {
            let (Some(&width), Some(&height)) = (bytes.get(at + 2), bytes.get(at + 3)) else {
                return false;
            };
            *piece = Piece {
                at: at + 4,
                advance: word(bytes, at),
                width: usize::from(width),
                height: usize::from(height),
            };
            at += 4 + piece.width * piece.height;
        }
        if bytes.len() < at + 2 * SINES + 9 * DEPTHS {
            return false;
        }
        self.bytes = bytes;
        self.fill(at);
        true
    }

    /// No section: nothing in it.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            bytes: &[],
            pieces: [Piece { at: 0, advance: 0, width: 0, height: 0 }; PIECES],
            sine: [0; SINES],
            scale: [0; DEPTHS],
            approach: [0; DEPTHS],
            turn: [0; DEPTHS],
            class: [0; DEPTHS],
            radius: [0; 256],
        }
    }

    /// The tables from byte `at` of the section.
    #[allow(clippy::cast_possible_truncation, reason = "words of the file")]
    fn fill(&mut self, at: usize) {
        let bytes = self.bytes;
        for (index, sine) in self.sine.iter_mut().enumerate() {
            *sine = (word(bytes, at + 2 * index) as u16).cast_signed();
        }
        let depths = at + 2 * SINES;
        for (table, values) in [&mut self.scale, &mut self.approach, &mut self.turn].into_iter().enumerate() {
            for (index, value) in values.iter_mut().enumerate() {
                *value = word(bytes, depths + table * 2 * DEPTHS + 2 * index) as u16;
            }
        }
        self.class.copy_from_slice(&bytes[depths + 6 * DEPTHS..depths + 7 * DEPTHS]);
        for (index, radius) in self.radius.iter_mut().enumerate() {
            *radius = word(bytes, depths + 7 * DEPTHS + 2 * index) as u16;
        }
    }

    /// Slot `index` of the ensō.
    #[must_use]
    pub fn slot(&self, index: usize) -> Slot {
        let at = 2 + 6 * index.min(SLOTS - 1);
        Slot {
            x: word(self.bytes, at).cast_signed(),
            y: word(self.bytes, at + 2).cast_signed(),
            tone: self.bytes[at + 4],
            stamp: self.bytes[at + 5],
        }
    }

    /// The tone of pixel (`x`, `y`) of piece `piece`.
    #[must_use]
    pub fn tone(&self, piece: &Piece, x: usize, y: usize) -> u8 {
        self.bytes[piece.at + y * piece.width + x]
    }

    /// The sine of `angle`, 1024ths of a turn, in 1/16 384.
    #[must_use]
    #[inline]
    pub fn sine(&self, angle: u32) -> i32 {
        i32::from(self.sine[angle as usize & (SINES - 1)])
    }

    /// The scale at depth index `index` (depth / 64): pixels per world unit, in 1/256.
    #[must_use]
    #[inline]
    pub fn scale(&self, index: usize) -> u32 {
        u32::from(self.scale[index & (DEPTHS - 1)])
    }

    /// How far a petal at depth index `index` comes towards the viewer in a field, in depth units.
    #[must_use]
    #[inline]
    pub fn approach(&self, index: usize) -> u32 {
        u32::from(self.approach[index & (DEPTHS - 1)])
    }

    /// How far it turns in a field, in 1/65 536 of a turn.
    #[must_use]
    #[inline]
    pub fn turn(&self, index: usize) -> u32 {
        u32::from(self.turn[index & (DEPTHS - 1)])
    }

    /// Its class: 0 to 7 a bob, 8 to 11 a sprite.
    #[must_use]
    #[inline]
    pub fn class(&self, index: usize) -> u8 {
        self.class[index & (DEPTHS - 1)]
    }

    /// The radius of a new petal for a random byte `random`, in 1/256 of a world unit.
    #[must_use]
    pub fn radius(&self, random: u8) -> u32 {
        u32::from(self.radius[usize::from(random)])
    }
}

/// The bob classes, the sprite classes, the stamps' sizes and their frames.
pub const BOB_CLASSES: usize = 8;
pub const BOB_FRAMES: usize = 4;
pub const SPRITE_CLASSES: usize = 4;
pub const SPRITE_FRAMES: usize = 8;
pub const STAMP_SIZES: usize = 3;
pub const STAMP_TURNS: usize = 8;
/// The bands of 8 lines.
pub const BANDS: usize = 32;
/// The bytes of a season's palette.
pub const PALETTE: usize = 3 * (HEIGHT + 2 * BANDS * 7 + 4 + 3 + 6);
/// The fog level of each class of bob.
pub const FOG_OF_CLASS: [u8; BOB_CLASSES] = [1, 1, 2, 3, 4, 5, 6, 7];

/// A shape of a season: where its rows are, its width and height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shape {
    pub at: usize,
    pub width: usize,
    pub height: usize,
}

/// A season's section, unpacked: its palette, then its shapes.
#[derive(Clone, Copy, Debug)]
pub struct Season<'a> {
    pub bytes: &'a [u8],
    pub bobs: [[Shape; BOB_FRAMES]; BOB_CLASSES],
    pub sprites: [[Shape; SPRITE_FRAMES]; SPRITE_CLASSES],
    pub stamps: [[Shape; STAMP_TURNS]; STAMP_SIZES],
}

impl<'a> Season<'a> {
    /// The section in `bytes`, if it is whole.
    #[must_use]
    pub fn parse(bytes: &'a [u8]) -> Option<Self> {
        let mut season = Self {
            bytes,
            bobs: [[Shape::default(); BOB_FRAMES]; BOB_CLASSES],
            sprites: [[Shape::default(); SPRITE_FRAMES]; SPRITE_CLASSES],
            stamps: [[Shape::default(); STAMP_TURNS]; STAMP_SIZES],
        };
        season.read(bytes).then_some(season)
    }

    /// Reads the section in `bytes` into this season, in place: the loader's is in its state, and
    /// a season built on the stack took a kilobyte of it. False if the section is not whole.
    pub fn read(&mut self, bytes: &'a [u8]) -> bool {
        let mut at = PALETTE;
        let mut next = |row_bytes: usize| -> Option<Shape> {
            let (width, height) = (usize::from(*bytes.get(at)?), usize::from(*bytes.get(at + 1)?));
            let shape = Shape { at: at + 2, width, height };
            at += 2 + row_bytes * height;
            (at <= bytes.len()).then_some(shape)
        };
        self.bytes = bytes;
        let shapes = (self.bobs.iter_mut().flatten().map(|shape| (shape, 2)))
            .chain(self.sprites.iter_mut().flatten().map(|shape| (shape, 8)))
            .chain(self.stamps.iter_mut().flatten().map(|shape| (shape, 2)));
        for (shape, row_bytes) in shapes {
            let Some(read) = next(row_bytes) else {
                return false;
            };
            *shape = read;
        }
        true
    }

    /// Colour `index` of the palette's bytes.
    fn rgb(&self, index: usize) -> Rgb {
        let at = 3 * index;
        [self.bytes[at], self.bytes[at + 1], self.bytes[at + 2]]
    }

    /// The paper at line `line`.
    #[must_use]
    pub fn paper(&self, line: usize) -> Rgb {
        self.rgb(line.min(HEIGHT - 1))
    }

    /// Tone `tone`, 1 to 7, of the ink over the paper of band `band`.
    #[must_use]
    pub fn ink(&self, band: usize, tone: usize) -> Rgb {
        self.rgb(HEIGHT + 7 * band.min(BANDS - 1) + tone.clamp(1, 7) - 1)
    }

    /// Level `level`, 1 to 7, of the fog over the paper of band `band`.
    #[must_use]
    pub fn fog(&self, band: usize, level: usize) -> Rgb {
        self.rgb(HEIGHT + 7 * BANDS + 7 * band.min(BANDS - 1) + level.clamp(1, 7) - 1)
    }

    /// The fixed colours, in the order of [`CONSTANTS`]: the ensō's four tones, its rim, the seal
    /// and its character, then the two groups of sprites, each three, for the four pairs.
    #[must_use]
    pub fn constant(&self, index: usize) -> Rgb {
        let base = HEIGHT + 14 * BANDS;
        if index < 7 {
            self.rgb(base + index)
        } else {
            // Pairs 0 and 2 pink (group 0), 1 and 3 white (group 1).
            let pair = (index - 7) / 3;
            self.rgb(base + 7 + 3 * (pair % 2) + (index - 7) % 3)
        }
    }

    /// Row `row` of shape `shape`, a word from the left, for the bobs and the stamps.
    #[must_use]
    pub fn row(&self, shape: &Shape, row: usize) -> u16 {
        u16::try_from(word(self.bytes, shape.at + 2 * row)).unwrap_or(0)
    }

    /// The rows of sprite frame `shape` as the chipset reads them, big-endian: for each row the
    /// two planes' longs.
    #[must_use]
    pub fn sprite_rows(&self, shape: &Shape) -> &[u8] {
        self.bytes.get(shape.at..shape.at + 8 * shape.height).unwrap_or(&[])
    }

    /// Row `row` of sprite frame `shape`: its two planes, from the left.
    #[must_use]
    pub fn sprite_row(&self, shape: &Shape, row: usize) -> (u32, u32) {
        let at = shape.at + 8 * row;
        (long(self.bytes, at), long(self.bytes, at + 4))
    }
}

/// The colour registers of [`Season::constant`]: the ensō's tones 8 to 11, its rim 12, the seal 13
/// and its character 14 in the front playfield; the three colours of each sprite pair from 32.
pub const CONSTANTS: [u16; 19] = [8, 9, 10, 11, 12, 13, 14, 33, 34, 35, 37, 38, 39, 41, 42, 43, 45, 46, 47];
/// The front colours of the ensō's tones and of its rim.
pub const ENSO: u8 = 8;
pub const RIM: u8 = 12;

/// The petals of the storm, at most; the storm thins out from 80 % of the work.
/// While the game paints the storm calms down to this many petals, so many fewer each field.
pub const CALM: usize = 20;
const THINNING: usize = 4;
/// 100, not the 136 of the design: the first of its cuts, for the stock A1200 (ADR 0036).
pub const PETALS: usize = 100;
/// The petals flying to the ensō at the same time, at most.
pub const FLIGHTS: usize = 24;
/// A depth unit: 1/1024 of a world unit. The tables go by depth / 64.
const DEPTH_SHIFT: u32 = 6;
/// The farthest and the nearest depths.
const FAR: u32 = 12 * 1024;
const NEAR: u32 = 973;
/// The depths from which a petal may fly to the ensō: neither the farthest nor the nearest.
const FLY_FROM: (u32, u32) = (2662, 8704);
/// The centre of the ensō.
pub const CENTRE: (i32, i32) = (160, 120);

/// A petal of the storm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Petal {
    /// Its angle around the centre, in 1/65 536 of a turn.
    pub theta: u16,
    /// Its depth, in 1/1024 of a world unit, and its radius, in 1/256.
    pub z: u32,
    pub r: u32,
    /// The phase of its tumbling, its group of colours (0 or 1, the sprites' pink and white) and
    /// the phase of its drift.
    pub phase: u8,
    pub group: u8,
    pub drift: u16,
}

/// A petal flying to its slot of the ensō: from where, through which point, to the slot, from the
/// field it started at, for how many fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flight {
    pub from: (i32, i32),
    pub through: (i32, i32),
    pub slot: usize,
    pub start: u32,
    pub fields: u32,
    pub class: u8,
    pub phase: u8,
}

/// Something to draw in a field: a bob or a sprite of class `class`, frame `frame`, centred at
/// (`x`, `y`), of group `group`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    pub x: i32,
    pub y: i32,
    pub class: u8,
    pub frame: u8,
    pub group: u8,
}

/// The storm, with the flights and the ensō's progress.
#[derive(Clone, Debug)]
pub struct Storm {
    pub petals: [Petal; PETALS],
    /// The petals the storm keeps at most: fewer while the game paints (ADR 0036, the fifth cut).
    pub most: usize,
    pub count: usize,
    pub flights: [Option<Flight>; FLIGHTS],
    /// The next slot to fly to, and how many have been stamped.
    pub next_slot: usize,
    pub field: u32,
    random: u32,
}

impl Storm {
    /// A full storm, at every depth, from seed `seed`.
    #[must_use]
    pub fn new(common: &Common, seed: u32) -> Self {
        let mut storm = Self {
            petals: [Petal::default(); PETALS],
            most: PETALS,
            count: 0,
            flights: [None; FLIGHTS],
            next_slot: 0,
            field: 0,
            random: 0,
        };
        storm.reset(common, seed);
        storm
    }

    /// Makes this storm a full one from seed `seed`, as [`Storm::new`] does, in place: the
    /// loader's is in its state, and a storm built on the stack took 2.4 KB of it.
    pub fn reset(&mut self, common: &Common, seed: u32) {
        (self.most, self.count, self.next_slot, self.field, self.random) = (PETALS, 0, 0, 0, seed | 1);
        self.flights.fill(None);
        for _ in 0..PETALS {
            let z = NEAR + 200 + self.next() % (FAR - NEAR - 200);
            self.spawn(common, z);
        }
    }

    fn next(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }

    /// A new petal at depth `z`, if there is room.
    fn spawn(&mut self, common: &Common, z: u32) {
        if self.count == PETALS {
            return;
        }
        let random = self.next();
        #[allow(clippy::cast_possible_truncation, reason = "bytes and words of a random number")]
        let petal = Petal {
            theta: random as u16,
            z,
            r: common.radius((random >> 16) as u8),
            phase: (random >> 24) as u8 & 7,
            group: (random >> 27) as u8 & 1,
            drift: (random >> 20) as u16 & 0x3FF,
        };
        self.petals[self.count] = petal;
        self.count += 1;
    }

    /// The petals the storm holds when the work is at `progress` 1024ths: all of them until 80 %,
    /// then fewer, down to a quarter at the end.
    #[must_use]
    pub const fn target(progress: u32) -> usize {
        let progress = if progress > 1024 { 1024 } else { progress };
        if progress < 819 { PETALS } else { PETALS - (PETALS * 3 / 4) * (progress as usize - 819) / 205 }
    }

    /// A field of the storm at `progress` 1024ths of the work: the petals come nearer and turn,
    /// those past the viewer are born again far away while the storm is full, and petals fly to the
    /// ensō so that it is painted as far as the work. The slots reached come back, to stamp.
    pub fn step(
        &mut self,
        common: &Common,
        progress: u32,
        spawn: bool,
        landed: &mut [usize; FLIGHTS],
    ) -> usize {
        self.field = self.field.wrapping_add(1);
        let target = if spawn { Self::target(progress).min(self.most) } else { 0 };
        // Above the most, a few go each field, the farthest first in the array's end.
        if self.count > self.most {
            self.count = (self.count - THINNING).max(self.most);
        }
        let mut index = 0;
        while index < self.count {
            let petal = &mut self.petals[index];
            let depth = (petal.z >> DEPTH_SHIFT) as usize;
            petal.z = petal.z.saturating_sub(common.approach(depth));
            #[allow(clippy::cast_possible_truncation, reason = "the angle wraps around")]
            {
                petal.theta = petal.theta.wrapping_add(common.turn(depth) as u16);
            }
            if petal.z < NEAR {
                self.count -= 1;
                self.petals[index] = self.petals[self.count];
                if self.count < target {
                    let z = FAR + self.next() % 600;
                    self.spawn(common, z);
                }
                continue;
            }
            index += 1;
        }
        if self.count < target && self.next() & 1 == 0 {
            let z = FAR + self.next() % 600;
            self.spawn(common, z);
        }
        self.fly(common, progress);
        self.land(landed)
    }

    /// Petals leave the storm for the slots of the ensō up to `progress`.
    fn fly(&mut self, common: &Common, progress: u32) {
        let want = (progress.min(1024) as usize * SLOTS).div_ceil(1024);
        let view = self.view(common);
        while self.next_slot < want {
            let Some(free) = self.flights.iter().position(Option::is_none) else {
                return;
            };
            let slot = common.slot(self.next_slot);
            let start = if self.count == 0 { 0 } else { self.next() as usize % self.count };
            let found = (0..self.count).map(|step| (start + step) % self.count).find(|&index| {
                let petal = &self.petals[index];
                if !(FLY_FROM.0..FLY_FROM.1).contains(&petal.z) {
                    return false;
                }
                let mark = Self::mark(common, &view, petal);
                let (dx, dy) = (mark.x - slot.x, mark.y - slot.y);
                dx * dx + dy * dy < 130 * 130
            });
            let Some(index) = found else {
                return;
            };
            let petal = self.petals[index];
            self.count -= 1;
            self.petals[index] = self.petals[self.count];
            let mark = Self::mark(common, &view, &petal);
            // Out of the vortex, a quarter of a turn ahead of where it was going.
            let (dx, dy) = (mark.x - CENTRE.0, mark.y - CENTRE.1);
            let length = isqrt(dx * dx + dy * dy).max(1);
            let through = (mark.x - 40 * dy / length, mark.y + 40 * dx / length);
            let fields = 28 + self.next() % 8;
            self.flights[free] = Some(Flight {
                from: (mark.x, mark.y),
                through,
                slot: self.next_slot,
                start: self.field,
                fields,
                class: mark.class.min(7),
                phase: petal.phase,
            });
            self.next_slot += 1;
        }
    }

    /// The flights that have arrived, their slots in `landed`: how many.
    fn land(&mut self, landed: &mut [usize; FLIGHTS]) -> usize {
        let mut count = 0;
        for flight in &mut self.flights {
            if let Some(going) = flight
                && self.field.wrapping_sub(going.start) >= going.fields
            {
                landed[count] = going.slot;
                count += 1;
                *flight = None;
            }
        }
        count
    }

    /// Where `petal` is on the screen in this field, with its class and frame.
    #[must_use]
    pub fn place(&self, common: &Common, petal: &Petal) -> Mark {
        Self::mark(common, &self.view(common), petal)
    }

    /// What all the petals of this field share.
    #[must_use]
    pub fn view(&self, common: &Common) -> View {
        View {
            centre: self.centre(common),
            drift: self.field.wrapping_mul(17) / 4,
            slow: self.field / 5,
            fast: self.field / 4,
        }
    }

    /// Where `petal` is on the screen in the field of `view`, with its class and frame.
    #[must_use]
    #[inline]
    pub fn mark(common: &Common, view: &View, petal: &Petal) -> Mark {
        let depth = (petal.z >> DEPTH_SHIFT) as usize;
        // The radius on the screen in 1/256 of a pixel.
        let radius = ((petal.r * common.scale(depth)) >> 8).cast_signed();
        let angle = u32::from(petal.theta >> 6);
        let drift = common.sine(view.drift.wrapping_add(u32::from(petal.drift))) >> 13;
        let x = view.centre.0 + ((radius * (common.sine(angle + 256) >> 4)) >> 18) + drift;
        let y = view.centre.1 + ((((radius * (common.sine(angle) >> 4)) >> 18) * 235) >> 8);
        let class = common.class(depth);
        #[allow(clippy::cast_possible_truncation, reason = "a frame of a few")]
        let frame = if class >= 8 {
            (view.fast.wrapping_add(u32::from(petal.phase)) & 7) as u8
        } else {
            (view.slow.wrapping_add(u32::from(petal.phase)) & 3) as u8
        };
        Mark { x, y, class, frame, group: petal.group }
    }

    /// The centre of the vortex in this field: it wanders slowly around the ensō's.
    #[must_use]
    pub fn centre(&self, common: &Common) -> (i32, i32) {
        (
            CENTRE.0 + ((14 * common.sine(self.field)) >> 14),
            CENTRE.1 + ((8 * common.sine(self.field * 3 / 4 + 163)) >> 14),
        )
    }

    /// Where flight `flight` is in this field.
    #[must_use]
    pub fn flying(&self, common: &Common, flight: &Flight) -> Mark {
        let slot = common.slot(flight.slot);
        let t = (self.field.wrapping_sub(flight.start) * 256 / flight.fields.max(1)).min(256).cast_signed();
        let u = 256 - t;
        let along =
            |from: i32, through: i32, to: i32| (u * u * from + 2 * u * t * through + t * t * to) >> 16;
        #[allow(clippy::cast_possible_truncation, reason = "a frame of four")]
        let frame = ((self.field / 5 + u32::from(flight.phase)) % 4) as u8;
        Mark {
            x: along(flight.from.0, flight.through.0, slot.x),
            y: along(flight.from.1, flight.through.1, slot.y),
            class: flight.class,
            frame,
            group: 0,
        }
    }
}

/// What all the petals of a field share: the vortex's centre, the drift's angle, the frames'
/// counts, slow for the bobs and fast for the sprites.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    pub centre: (i32, i32),
    pub drift: u32,
    pub slow: u32,
    pub fast: u32,
}

/// The integer square root of `value`.
#[must_use]
pub fn isqrt(value: i32) -> i32 {
    if value <= 0 {
        return 0;
    }
    let mut root = value;
    let mut next = i32::midpoint(root, value / root);
    while next < root {
        root = next;
        next = i32::midpoint(root, value / root);
    }
    root
}

/// The sprite channels, and those of each group: pairs 0 and 2 pink, 1 and 3 white.
pub const CHANNELS: usize = 8;
pub const GROUPS: [[usize; 4]; 2] = [[0, 1, 4, 5], [2, 3, 6, 7]];
/// The petals a channel's chain holds in a field.
pub const PER_CHANNEL: usize = 6;

/// The channel of each sprite of `sprites`, sorted from the top, each `height` rows high: the first
/// of its group free from at least a row above its top; none if all four are taken, and then it is
/// drawn as a bob.
pub fn assign(sprites: &[(i32, i32, u8)], channels: &mut [Option<usize>]) {
    let mut free_from = [i32::MIN; CHANNELS];
    let mut used = [0; CHANNELS];
    for (&(top, height, group), channel) in sprites.iter().zip(channels.iter_mut()) {
        *channel = GROUPS[usize::from(group & 1)]
            .iter()
            .copied()
            .find(|&channel| free_from[channel] < top && used[channel] < PER_CHANNEL);
        if let Some(channel) = *channel {
            free_from[channel] = top + height;
            used[channel] += 1;
        }
    }
}

/// `SPRxPOS` and `SPRxCTL` of a sprite with its top left corner at (`x`, `y`) on the screen,
/// `height` rows high.
#[must_use]
pub fn control(x: i32, y: i32, height: i32) -> (u16, u16) {
    let h = (ORIGIN_H + x).clamp(0, 511).cast_unsigned();
    let start = (ORIGIN_V.cast_signed() + y).clamp(0, 511).cast_unsigned();
    let stop = (start + height.max(0).cast_unsigned()).min(511);
    let pos = (start & 0xFF) << 8 | (h >> 1) & 0xFF;
    let ctl = (stop & 0xFF) << 8 | (start >> 8 & 1) << 2 | (stop >> 8 & 1) << 1 | (h & 1);
    (u16::try_from(pos).unwrap_or(0), u16::try_from(ctl).unwrap_or(0))
}

/// The registers of the copper list.
pub mod registers {
    pub const FMODE: u16 = 0x1FC;
    pub const BPLCON0: u16 = 0x100;
    pub const BPLCON2: u16 = 0x104;
    pub const BPLCON3: u16 = 0x106;
    pub const BPLCON4: u16 = 0x10C;
    pub const BPL2MOD: u16 = 0x10A;
    pub const BPL1PTH: u16 = 0x0E0;
    pub const SPR0PTH: u16 = 0x120;
    pub const SPR0POS: u16 = 0x140;
    pub const COLOR00: u16 = 0x180;
}

/// `BPLCON3`: the back playfield's colours from 16 (`PF2OF` 4), the colour bank in the top bits and
/// `LOCT` for the low nibbles.
pub const BPLCON3: u16 = 0x1000;
pub const LOCT: u16 = 0x0200;
pub const BANK1: u16 = 0x2000;
/// `BPLCON2`: the front playfield before the sprites, the sprites before the back one.
pub const BPLCON2: u16 = 0x0020;
/// `BPLCON4`: the sprites' colours from 32, even and odd.
pub const BPLCON4: u16 = 0x0022;
/// `BPLCON0`'s dual playfield bit.
pub const DOUBLE: u16 = 0x0400;
/// `FMODE`'s sprite width bits, `SPAGEM` and `SPR32`, and the value of 32-pixel sprites.
pub const SPRITE_WIDTH: u16 = 0x000C;
pub const SPR32: u16 = 0x0004;

/// The system's `FMODE` with 32-pixel sprites: its bitplane fetch as it is. The system may have
/// chosen 64-pixel sprites, `SPAGEM` and `SPR32` both on (AROS writes `$F`).
#[must_use]
pub const fn sprite_fmode(system: u16) -> u16 {
    system & !SPRITE_WIDTH | SPR32
}
/// The sprites' line of the dummy row, from the screen's first, and its height.
pub const DUMMY_LINE: i32 = 2;

/// The places of the copper list's values: the sprites' pointers and controls, the fixed colours
/// and each line's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// The value word of `SPR0PTH`; each channel's four `MOVE`s follow, 8 words apart.
    pub sprites: usize,
    /// The value words of the fixed colours' high and low nibbles.
    pub constants: (usize, usize),
    /// The first value word of each line's colours: `COLOR00`'s high nibbles, the low ones 4 words
    /// after; in the first line of a band the inks and the fogs follow, high from 8 words after,
    /// low from 38.
    pub lines: [usize; HEIGHT],
    /// The words of the list.
    pub words: usize,
}

/// The words of a band's first line, and of the other lines, without their wait.
const BAND_WORDS: usize = 8 + 4 + 4 * 14;
const LINE_WORDS: usize = 8;
/// The inks are colours 1 to 7, the fogs 17 to 23.
const INKS: u16 = 1;
const FOGS: u16 = 17;

/// Writes the copper list with every colour the paper's top, through `put(at, word)`; `fmode` is
/// the system's, with 32-pixel sprites added, and `chains` where the channels start.
pub fn build(fmode: u16, chains: &[u32; CHANNELS], put: impl FnMut(usize, u16)) -> Layout {
    let mut layout = Layout { sprites: 0, constants: (0, 0), lines: [0; HEIGHT], words: 0 };
    build_into(fmode, chains, put, &mut layout);
    layout
}

/// Writes the copper list as [`build`] does, and its places into `layout`, in place: the loader's
/// is in its state, and the kilobyte of its lines no longer goes through the stack.
pub fn build_into(fmode: u16, chains: &[u32; CHANNELS], put: impl FnMut(usize, u16), layout: &mut Layout) {
    let mut list = Writer { at: 0, put };
    list.write(registers::FMODE, sprite_fmode(fmode));
    list.write(registers::BPLCON4, BPLCON4);
    list.write(registers::BPLCON2, BPLCON2);
    let sprites = list.at + 1;
    let (pos, ctl) = control(0, DUMMY_LINE, 1);
    for (channel, &chain) in (0_u16..).zip(chains) {
        #[allow(clippy::cast_possible_truncation, reason = "the two halves of the address")]
        {
            list.write(registers::SPR0PTH + 4 * channel, (chain >> 16) as u16);
            list.write(registers::SPR0PTH + 4 * channel + 2, chain as u16);
        }
        list.write(registers::SPR0POS + 8 * channel, pos);
        list.write(registers::SPR0POS + 8 * channel + 2, ctl);
    }
    let mut constants = [0; 2];
    for (low, slot) in [0, LOCT].into_iter().zip(&mut constants) {
        list.write(registers::BPLCON3, BPLCON3 | low);
        *slot = list.at + 1;
        for (index, &colour) in CONSTANTS.iter().enumerate() {
            if index == 7 {
                list.write(registers::BPLCON3, BPLCON3 | BANK1 | low);
            }
            list.write(registers::COLOR00 + 2 * (colour % 32), 0);
        }
    }
    for (y, line) in layout.lines.iter_mut().enumerate() {
        if y > 0 {
            let beam = ORIGIN_V as usize + y - 1;
            if beam == 256 {
                list.raw(0xFFDF, 0xFFFE);
            }
            #[allow(clippy::cast_possible_truncation, reason = "the low byte of the line")]
            list.raw(((beam & 0xFF) as u16) << 8 | 0xE1, 0xFFFE);
        }
        // The paper's two halves one after the other: between them the colour has only its high
        // nibbles, and the inks of a band take long enough to reach the next line's start.
        for low in [0, LOCT] {
            list.write(registers::BPLCON3, BPLCON3 | low);
            if low == 0 {
                *line = list.at + 1;
            }
            list.write(registers::COLOR00, 0);
        }
        if y % 8 == 0 {
            for low in [0, LOCT] {
                list.write(registers::BPLCON3, BPLCON3 | low);
                for base in [INKS, FOGS] {
                    for tone in 0..7 {
                        list.write(registers::COLOR00 + 2 * (base + tone), 0);
                    }
                }
            }
        }
    }
    list.write(registers::BPLCON3, BPLCON3);
    list.raw(0xFFFF, 0xFFFE);
    (layout.sprites, layout.constants, layout.words) = (sprites, (constants[0], constants[1]), list.at);
}

/// Writes a copper list word by word.
struct Writer<F> {
    at: usize,
    put: F,
}

impl<F: FnMut(usize, u16)> Writer<F> {
    /// A `MOVE` of `value` to `register`.
    fn write(&mut self, register: u16, value: u16) {
        self.raw(register, value);
    }

    /// An instruction of two words.
    fn raw(&mut self, first: u16, second: u16) {
        (self.put)(self.at, first);
        (self.put)(self.at + 1, second);
        self.at += 2;
    }
}

/// The words of the list.
pub const LIST_WORDS: usize =
    6 + 8 * 8 + 2 * (2 * 2 + 2 * CONSTANTS.len()) + 32 * BAND_WORDS + 224 * LINE_WORDS + 255 * 2 + 2 + 2 + 2;

/// The high and the low nibbles of `rgb`, as `LOCT` wants them.
#[must_use]
pub const fn nibbles(rgb: Rgb) -> (u16, u16) {
    let [r, g, b] = rgb;
    let high = ((r as u16) >> 4) << 8 | ((g as u16) >> 4) << 4 | (b as u16) >> 4;
    let low = ((r as u16) & 15) << 8 | ((g as u16) & 15) << 4 | (b as u16) & 15;
    (high, low)
}

/// How far the colours are from the paper and the washi: the storm's light in sixteenths (the fog
/// and the sprites go towards the paper) and the whole picture's (everything goes to the washi).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Light {
    pub storm: u32,
    pub all: u32,
    pub washi: Rgb,
}

/// Where a band's inks and fogs are, from the paper's high nibbles: the high nibbles, the low.
const HIGH: usize = 8;
const LOW: usize = 38;

/// A colour as one long, `$00RRGGBB`: mixed with two multiplications, not six.
#[must_use]
pub const fn pack(rgb: Rgb) -> u32 {
    (rgb[0] as u32) << 16 | (rgb[1] as u32) << 8 | rgb[2] as u32
}

/// [`mix`] of packed colours: the same result.
#[must_use]
pub const fn mix_packed(from: u32, to: u32, share: u32) -> u32 {
    let share = if share > 256 { 256 } else { share };
    let rest = 256 - share;
    let red_blue = ((from & 0xFF_00FF) * rest + (to & 0xFF_00FF) * share) >> 8 & 0xFF_00FF;
    let green = ((from & 0xFF00) * rest + (to & 0xFF00) * share) >> 8 & 0xFF00;
    red_blue | green
}

/// [`Veil::apply`] of a packed colour at `level` sixteenths towards packed `washi`.
#[must_use]
pub const fn veil_packed(rgb: u32, washi: u32, level: u32) -> u32 {
    let level = if level > 16 { 16 } else { level };
    let rest = 16 - level;
    let red_blue = ((rgb & 0xFF_00FF) * level + (washi & 0xFF_00FF) * rest) >> 4 & 0xFF_00FF;
    let green = ((rgb & 0xFF00) * level + (washi & 0xFF00) * rest) >> 4 & 0xFF00;
    red_blue | green
}

/// [`nibbles`] of a packed colour.
#[must_use]
#[allow(clippy::cast_possible_truncation, reason = "twelve bits")]
pub const fn nibbles_packed(rgb: u32) -> (u16, u16) {
    let high = (rgb >> 12 & 0xF00) | (rgb >> 8 & 0xF0) | (rgb >> 4 & 0xF);
    let low = (rgb >> 8 & 0xF00) | (rgb >> 4 & 0xF0) | (rgb & 0xF);
    (high as u16, low as u16)
}

/// The colours of a season, packed once: the fades rewrite the list every field, and the stock
/// A1200 has no time for anything slower.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    paper: [u32; HEIGHT],
    ink: [u32; BANDS * 7],
    fog: [u32; BANDS * 7],
    /// The paper in the middle of each band, where its fog melts.
    fog_paper: [u32; BANDS],
    constants: [u32; CONSTANTS.len()],
    middle: u32,
}

impl Palette {
    /// Nothing yet.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            paper: [0; HEIGHT],
            ink: [0; BANDS * 7],
            fog: [0; BANDS * 7],
            fog_paper: [0; BANDS],
            constants: [0; CONSTANTS.len()],
            middle: 0,
        }
    }

    /// The colours of `season`, in a new palette (on the host: on the Amiga [`Palette::fill`]).
    #[must_use]
    pub fn of(season: &Season) -> Self {
        let mut palette = Self::empty();
        palette.fill(season);
        palette
    }

    /// The colours of `season`, in place.
    pub fn fill(&mut self, season: &Season) {
        for (line, paper) in self.paper.iter_mut().enumerate() {
            *paper = pack(season.paper(line));
        }
        for band in 0..BANDS {
            for tone in 0..7 {
                self.ink[7 * band + tone] = pack(season.ink(band, tone + 1));
                self.fog[7 * band + tone] = pack(season.fog(band, tone + 1));
            }
            self.fog_paper[band] = pack(season.paper(band * 8 + 4));
        }
        for (index, constant) in self.constants.iter_mut().enumerate() {
            *constant = pack(season.constant(index));
        }
        self.middle = pack(season.paper(140));
    }

    /// Writes the colours at `light` into the list of `layout`, through `put(at, word)`: all of
    /// them, or with `storm` only those the storm's light changes, the fogs and the sprites.
    pub fn colour(&self, layout: &Layout, light: Light, storm: bool, mut put: impl FnMut(usize, u16)) {
        let washi = pack(light.washi);
        let level = light.all.min(16);
        let mut pair = |high: usize, low: usize, rgb: u32| {
            let (h, l) = nibbles_packed(veil_packed(rgb, washi, level));
            put(high, h);
            put(low, l);
        };
        let share = light.storm.min(16) * 16;
        for index in if storm { 7 } else { 0 }..CONSTANTS.len() {
            let rgb = self.constants[index];
            // The sprites melt into the paper with the storm.
            let rgb = if index >= 7 { mix_packed(self.middle, rgb, share) } else { rgb };
            // After the seventh a `BPLCON3` for the bank.
            let skip = usize::from(index >= 7);
            pair(layout.constants.0 + 2 * (index + skip), layout.constants.1 + 2 * (index + skip), rgb);
        }
        for (y, &at) in layout.lines.iter().enumerate() {
            if y % 8 == 0 {
                let band = y / 8;
                for tone in 0..7 {
                    if !storm {
                        pair(at + HIGH + 2 * tone, at + LOW + 2 * tone, self.ink[7 * band + tone]);
                    }
                    let fog = mix_packed(self.fog_paper[band], self.fog[7 * band + tone], share);
                    pair(at + HIGH + 2 * (7 + tone), at + LOW + 2 * (7 + tone), fog);
                }
            }
            if !storm {
                pair(at, at + 4, self.paper[y]);
            }
        }
    }
}

/// The places, in the system's copper list, of the values the loader changes there: `BPLCON0` for
/// the dual playfield, `BPL2MOD` for the back planes' interleaving, the back planes' pointers to
/// swap its buffers; the beam lines of the waits around them, and the system's own values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hooks {
    pub bplcon0: (usize, u16),
    pub bpl2mod: (usize, u16),
    pub pointers: [[usize; 2]; BACK],
    pub fmode: u16,
    pub lines: (u16, u16),
}

impl Hooks {
    /// Searches `words`, a system copper list that ends with `$FFFF $FFFE`, for the places, with
    /// the back planes pointed at `back`.
    #[must_use]
    pub fn find(words: &[u16], back: &[u32; BACK]) -> Option<Self> {
        let (mut bplcon0, mut bpl2mod, mut fmode) = (None, None, 0);
        let mut pointers: [[Option<usize>; 2]; BACK] = [[None; 2]; BACK];
        let (mut wait, mut line, mut first, mut last) = (0_u16, 0_u16, u16::MAX, 0_u16);
        for (index, &[code, value]) in words.as_chunks::<2>().0.iter().enumerate() {
            if code == 0xFFFF && value == 0xFFFE {
                break;
            }
            if code & 1 == 1 {
                if value & 1 == 0 {
                    let low = code >> 8;
                    if low < wait {
                        line += 0x100;
                    }
                    wait = low;
                    line = line & !0xFF | low;
                }
                continue;
            }
            let at = 2 * index + 1;
            let register = code & 0x1FE;
            let mut found = || {
                first = first.min(line);
                last = last.max(line);
            };
            match register {
                registers::BPLCON0 if bplcon0.is_none() && value & 0x7000 != 0 => {
                    bplcon0 = Some((at, value));
                    found();
                }
                registers::BPL2MOD if bpl2mod.is_none() => {
                    bpl2mod = Some((at, value));
                    found();
                }
                registers::FMODE => fmode = value,
                _ => {
                    let plane = usize::from(register.wrapping_sub(registers::BPL1PTH) / 4);
                    let half = usize::from(register.wrapping_sub(registers::BPL1PTH) / 2 % 2);
                    if register >= registers::BPL1PTH && plane < 7 && plane % 2 == 1 {
                        let back = back[plane / 2];
                        #[allow(clippy::cast_possible_truncation, reason = "the halves of the address")]
                        let expected = if half == 0 { (back >> 16) as u16 } else { back as u16 };
                        if value == expected && pointers[plane / 2][half].is_none() {
                            pointers[plane / 2][half] = Some(at);
                            found();
                        }
                    }
                }
            }
        }
        let mut places = [[0; 2]; BACK];
        for (place, found) in places.iter_mut().zip(pointers) {
            *place = [found[0]?, found[1]?];
        }
        Some(Self { bplcon0: bplcon0?, bpl2mod: bpl2mod?, pointers: places, fmode, lines: (first, last) })
    }

    /// The writes that show back buffer `back`, with the dual playfield and the interleaving.
    #[must_use]
    pub fn writes(&self, back: u32) -> [(usize, u16); 2 + 2 * BACK] {
        let mut writes = [(0, 0); 2 + 2 * BACK];
        writes[0] = (self.bplcon0.0, self.bplcon0.1 | DOUBLE);
        #[allow(clippy::cast_possible_truncation, reason = "a modulo of a few hundred bytes")]
        {
            writes[1] = (self.bpl2mod.0, self.bpl2mod.1.wrapping_add((ROW * (BACK - 1)) as u16));
        }
        for (plane, place) in self.pointers.iter().enumerate() {
            #[allow(clippy::cast_possible_truncation, reason = "the halves of the address")]
            let address = back + u32::try_from(ROW * plane).unwrap_or(0);
            writes[2 + 2 * plane] = (place[0], (address >> 16) as u16);
            #[allow(clippy::cast_possible_truncation, reason = "the halves of the address")]
            {
                writes[3 + 2 * plane] = (place[1], address as u16);
            }
        }
        writes
    }
}

/// The text of the time left, `seconds`, as pieces: "about N seconds", or "a moment" under two.
#[must_use]
pub fn status(seconds: u32, pieces: &mut [usize; 6]) -> usize {
    if seconds < 2 {
        pieces[0] = MOMENT;
        return 1;
    }
    let mut digits = [0; 10];
    let digits = crate::look::digits(seconds.min(999), &mut digits);
    pieces[0] = ABOUT;
    let mut count = 1;
    for &digit in digits {
        pieces[count] = usize::from(digit - b'0');
        count += 1;
    }
    pieces[count] = SECONDS;
    count + 1
}

/// The space between the words, in sixteenths of a pixel.
const SPACE: u32 = 4 * 16;

/// The width of the line of `pieces`, in pixels.
#[must_use]
pub fn status_width(common: &Common, pieces: &[usize]) -> u32 {
    let mut pen = 0;
    for (index, &piece) in pieces.iter().enumerate() {
        pen += common.pieces[piece].advance;
        // A space after "about" and before "seconds".
        if index + 1 < pieces.len() && (piece >= 10 || pieces[index + 1] >= 10) {
            pen += SPACE;
        }
    }
    pen / 16
}

/// The left edges, in pixels, of `pieces` laid out from `left`.
pub fn status_lefts(common: &Common, pieces: &[usize], left: u32, lefts: &mut [u32; 6]) {
    let mut pen = left * 16;
    for (index, &piece) in pieces.iter().enumerate() {
        lefts[index] = pen / 16;
        pen += common.pieces[piece].advance;
        if index + 1 < pieces.len() && (piece >= 10 || pieces[index + 1] >= 10) {
            pen += SPACE;
        }
    }
}

/// The rows of stamp `shape` of `season` in front colours: for each row the mask of the body and
/// of the dark rim on its bottom right.
#[must_use]
pub fn stamp_row(season: &Season, shape: &Shape, row: usize) -> (u16, u16) {
    let body = season.row(shape, row);
    let below = if row + 1 < shape.height { season.row(shape, row + 1) } else { 0 };
    // The rim: where the pixel below on the right is not the shape's.
    let rim = body & !(below << 1);
    (body & !rim, rim)
}

#[cfg(target_arch = "m68k")]
pub mod screen;
#[cfg(target_arch = "m68k")]
pub use screen::Fubuki;

#[cfg(test)]
mod tests;
