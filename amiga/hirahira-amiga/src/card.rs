//! The washi card shown while the game works (ADR 0033): at the start, while the first season is
//! read from disk and painted, and at the season change, while the new painting is painted.
//!
//! A sheet of washi in the season's tone, on a screen of its own in front of the game's: 320 × 256
//! in lores, three planes, 30 KB of Chip RAM, open only while it is shown. At the top the title in
//! ink, "HiraHira" at the start and the season's name at the change, with a small red seal; across
//! the middle an ink branch that grows from the left as the work goes ahead, and along it the
//! blossoms of the season open one by one as the branch reaches them; a few petals drift down
//! across the paper; below, in faded ink, how long is left, "about 12 seconds", from the bytes
//! still to read at the speed measured so far and from the painting still to do. At the start each
//! blossom that opens plays a soft plucked note, rising on a pentatonic scale ([`crate::paula`]'s
//! chime): the sounds of the game are on the second disk, and the note is synthesised.
//!
//! Everything is drawn with the CPU, a few dozen pixels per field, and the screen is closed as the
//! game's appears: the game fades in from the same paper ([`toward`]). The text is written at
//! compile time with the fonts of the assets, like the question before quitting
//! ([`crate::question`]): the title and a small alphabet for the time left.

use crate::question::{self, Font, NOTHING};

/// The card's size, in lores pixels, and its planes.
pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 256;
pub const DEPTH: usize = 3;

/// The colours of the card.
pub const PAPER: u8 = 0;
pub const FADED: u8 = 1;
pub const INK: u8 = 2;
pub const SEAL: u8 = 3;
pub const BLOSSOM: u8 = 4;
pub const LIGHT: u8 = 5;
pub const PETAL: u8 = 6;
pub const HEART: u8 = 7;

/// An RGB colour.
pub type Rgb = [u8; 3];

/// The washi of each season, spring to winter: the card's paper and the tone the game's colours
/// fade from and to.
pub const WASHI: [Rgb; 4] = [[0xF2, 0xEA, 0xE0], [0xEC, 0xEF, 0xE4], [0xF1, 0xE6, 0xD3], [0xE6, 0xEB, 0xF0]];

/// The flower of each season on the card: sakura, hydrangea, maple, plum.
const FLOWER: [Rgb; 4] = [[0xEC, 0xA2, 0xB6], [0x93, 0xA6, 0xDC], [0xD4, 0x6C, 0x42], [0xC4, 0x45, 0x5C]];

/// Sumi ink.
const SUMI: Rgb = [0x2B, 0x27, 0x25];

/// The card's eight colours for season `season`.
#[must_use]
pub fn palette(season: usize) -> [Rgb; 8] {
    let paper = WASHI[season % 4];
    let flower = FLOWER[season % 4];
    [
        paper,
        mix(paper, SUMI, 150),
        SUMI,
        [0xB4, 0x3A, 0x2E],
        flower,
        mix(flower, [0xFF; 3], 140),
        mix(flower, paper, 70),
        mix(flower, SUMI, 110),
    ]
}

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

/// The branch: from the left end to the right one, rising gently with an arch.
const BRANCH_LEFT: i32 = 40;
const BRANCH_RIGHT: i32 = 280;
const BRANCH_Y: i32 = 176;

/// The branch's centre line and its thickness at column `x`: thick at the base, thin at the tip.
#[must_use]
pub fn branch(x: i32) -> (i32, i32) {
    let span = BRANCH_RIGHT - BRANCH_LEFT;
    let along = (x - BRANCH_LEFT).clamp(0, span);
    // The arch: 4·t·(1 − t), 12 pixels at the top.
    let arch = 48 * along * (span - along) / (span * span);
    let y = BRANCH_Y - along * 22 / span - arch;
    (y, 5 - 3 * along / span)
}

/// How many blossoms the branch carries.
pub const BLOSSOMS: usize = 11;

/// Where blossom `index` opens: its centre, above or below the branch, and how far along the
/// branch it is, in 1024ths.
#[must_use]
pub fn blossom(index: usize) -> ((i32, i32), u32) {
    let index = i32::try_from(index).unwrap_or(0);
    let count = i32::try_from(BLOSSOMS).unwrap_or(1);
    let span = BRANCH_RIGHT - BRANCH_LEFT;
    let x = BRANCH_LEFT
        + span * (2 * index + 1) / (2 * count)
        + [0, 3, -2][usize::try_from(index % 3).unwrap_or(0)];
    let (y, _) = branch(x);
    let side = if index % 2 == 0 { -11 } else { 10 };
    let along = u32::try_from((x - BRANCH_LEFT) * 1024 / span).unwrap_or(0);
    ((x, y + side), along)
}

/// A blossom opening, 11 by 11 pixels around its centre: bud, half open and open, the five
/// petals of sakura notched at their tips. `b` is the petal, `l` its light near the heart, `h` the
/// heart, `.` the paper.
pub const BLOOM: [[&[u8; BLOOM_SIZE]; BLOOM_SIZE]; 3] = [
    [
        b"...........",
        b"...........",
        b"...........",
        b".....b.....",
        b"...bbbbb...",
        b"...bbhbb...",
        b"....bbb....",
        b"....b.b....",
        b"...........",
        b"...........",
        b"...........",
    ],
    [
        b"...........",
        b"...........",
        b"....bbb....",
        b"...bbbbb...",
        b"..bblllbb..",
        b"..bblhlbb..",
        b"...blllb...",
        b"...bbbbb...",
        b"...bb.bb...",
        b"...........",
        b"...........",
    ],
    [
        b"....b.b....",
        b"....bbb....",
        b"....bbb....",
        b".bbbblbbbb.",
        b".bbblllbbb.",
        b".bbllhllbb.",
        b"..bblllbb..",
        b"..bbblbbb..",
        b"..bbbbbbb..",
        b"...bb.bb...",
        b"...........",
    ],
];

/// The side of a blossom's square.
pub const BLOOM_SIZE: usize = 11;

/// The steps of a blossom opening, a few fields apart.
pub const STEPS: u8 = 4;

/// The fields between two steps of a blossom.
pub const STEP_FIELDS: u32 = 3;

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

/// What the card says of the time left, `seconds`: "about N seconds", or "a moment" under two.
pub fn words(seconds: u32, line: &mut [u8; 20]) -> &[u8] {
    if seconds < 2 {
        let text = b"a moment";
        line[..text.len()].copy_from_slice(text);
        return &line[..text.len()];
    }
    let mut digits = [0; 10];
    let digits = crate::look::digits(seconds.min(999), &mut digits);
    let mut length = 0;
    for piece in [b"about ".as_slice(), digits, b" seconds".as_slice()] {
        line[length..length + piece.len()].copy_from_slice(piece);
        length += piece.len();
    }
    &line[..length]
}

/// The letters of the line of the time left, in [`ALPHABET`]'s order.
pub const ALPHABET: &[u8] = b"0123456789abcdemnostu ";

/// The width and height of a letter's slot in [`LETTERS`]: tall enough for the old-style
/// figures, which go below the baseline.
pub const SLOT: usize = 16;
pub const SLOT_HEIGHT: usize = 17;

/// A packed chunky picture: four pixels per byte, two bits each from the high ones, the tones of
/// [`question::draw`] with [`NOTHING`] where nothing is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Packed<const N: usize> {
    pub width: usize,
    pub bytes: [u8; N],
}

impl<const N: usize> Packed<N> {
    /// The tone of pixel (x, y).
    #[must_use]
    pub const fn tone(&self, x: usize, y: usize) -> u8 {
        let index = y * self.width + x;
        self.bytes[index / 4] >> (6 - 2 * (index % 4)) & 3
    }
}

/// `pixels` packed, `width` wide.
const fn pack<const N: usize>(pixels: &[u8], width: usize) -> Packed<N> {
    let mut bytes = [0; N];
    let mut index = 0;
    while index < pixels.len() {
        bytes[index / 4] |= (pixels[index] & 3) << (6 - 2 * (index % 4));
        index += 1;
    }
    Packed { width, bytes }
}

/// The titles: "HiraHira", then the seasons' names; and their size.
pub const TITLE_WIDTH: usize = 80;
pub const TITLE_HEIGHT: usize = 24;
const TITLE_BYTES: usize = TITLE_WIDTH * TITLE_HEIGHT / 4;
const TITLE_TEXTS: [&[u8]; 5] = [b"HiraHira", b"Spring", b"Summer", b"Autumn", b"Winter"];

/// A title centred in its box, and how wide it is.
const fn title(font: &Font, text: &[u8]) -> (Packed<TITLE_BYTES>, usize) {
    let mut width = 0;
    let mut at = 0;
    while at < text.len() {
        width += question::advance(font, text[at]);
        at += 1;
    }
    let width = width / 16;
    let mut pixels = [NOTHING; TITLE_WIDTH * TITLE_HEIGHT];
    let _ = question::draw(&mut pixels, TITLE_WIDTH, font, text, (TITLE_WIDTH - width) / 2, 0);
    (pack(&pixels, TITLE_WIDTH), width)
}

const fn titles(font: &Font) -> [(Packed<TITLE_BYTES>, usize); 5] {
    [
        title(font, TITLE_TEXTS[0]),
        title(font, TITLE_TEXTS[1]),
        title(font, TITLE_TEXTS[2]),
        title(font, TITLE_TEXTS[3]),
        title(font, TITLE_TEXTS[4]),
    ]
}

const LETTERS_WIDTH: usize = SLOT * ALPHABET.len();
const LETTERS_BYTES: usize = LETTERS_WIDTH * SLOT_HEIGHT / 4;

/// The alphabet, one letter per slot from its left edge, and each letter's advance in sixteenths
/// of a pixel.
const fn letters(font: &Font) -> (Packed<LETTERS_BYTES>, [u8; ALPHABET.len()]) {
    let mut pixels = [NOTHING; LETTERS_WIDTH * SLOT_HEIGHT];
    let mut advances = [0; ALPHABET.len()];
    let mut index = 0;
    while index < ALPHABET.len() {
        let character = ALPHABET[index];
        // The pen a little inside the slot: the letters start at the font's origin.
        let _ = question::draw(&mut pixels, LETTERS_WIDTH, font, &[character], index * SLOT + 3, 0);
        let advance = question::advance(font, character);
        #[allow(clippy::cast_possible_truncation, reason = "at most 255")]
        {
            advances[index] = if advance > 255 { 255 } else { advance as u8 };
        }
        index += 1;
    }
    (pack(&pixels, LETTERS_WIDTH), advances)
}

/// The titles with the 18-pixel font, and how wide each is.
pub static TITLES: [(Packed<TITLE_BYTES>, usize); 5] = titles(&Font::new(
    include_bytes!("../../../assets/build/amiga/font-18.planes"),
    include_bytes!("../../../assets/build/amiga/font-18.metrics"),
));

/// The alphabet of the time left with the 14-pixel font.
pub static LETTERS: (Packed<LETTERS_BYTES>, [u8; ALPHABET.len()]) = letters(&Font::new(
    include_bytes!("../../../assets/build/amiga/font-14.planes"),
    include_bytes!("../../../assets/build/amiga/font-14.metrics"),
));

/// The colour of a tone of the fonts on the card: full ink, the rest faded. The fonts draw only
/// the two inks: the paper, tone 2, is never in them.
#[must_use]
pub const fn ink(tone: u8) -> Option<u8> {
    match tone {
        0 => Some(INK),
        NOTHING => None,
        _ => Some(FADED),
    }
}

/// The notes of the chime, a pentatonic scale rising from D5, as Paula periods for a wave of 32
/// samples (PAL clock 3 546 895 Hz).
pub const NOTES: [u16; 6] = [189, 168, 150, 126, 112, 94];

/// The chime's wave: one cycle of 32 samples, a plucked string's fundamental with its second and
/// third harmonics, softer and softer.
#[must_use]
pub fn wave() -> [i8; 32] {
    core::array::from_fn(|sample| {
        let angle = i32::try_from(sample).unwrap_or(0) * crate::motion::TURN / 32;
        let value = crate::motion::sine(angle) * 60 / 16_384
            + crate::motion::sine(2 * angle) * 30 / 16_384
            + crate::motion::sine(3 * angle) * 12 / 16_384;
        i8::try_from(value).unwrap_or(0)
    })
}

#[cfg(target_arch = "m68k")]
mod screen;
#[cfg(target_arch = "m68k")]
pub use screen::Card;

#[cfg(test)]
mod tests;
