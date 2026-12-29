//! The title screen, the koi pond (ADR 0039): what does not need the machine. The screen itself is
//! in [`screen`].
//!
//! Hires interlaced, 640 × 512, in dual playfield: in front the title, the pads and the petals of
//! the menu, behind the water, and between them the koi with their shadows, all sprites. Nothing in
//! the playfields moves, so there is one buffer: only the sprites' chains change, and the front
//! playfield where the choice moves.

#[cfg(target_arch = "m68k")]
pub mod screen;

use crate::chipset::registers::{BPLCON0, BPLCON2, BPLCON3, BPLCON4, COLOR00, FMODE, SPR0POS, SPR0PTH};
use crate::chipset::{END, LOCT, PAST_255, WAIT, halves, sprite_control};
use crate::fubuki::Veil;

/// The screen.
pub const WIDTH: usize = 640;
pub const HEIGHT: usize = 512;
/// The bytes of a plane's row, and of a plane.
pub const ROW: usize = WIDTH / 8;
pub const PLANE: usize = ROW * HEIGHT;
/// The planes of each playfield.
pub const PLANES: usize = 4;
/// The koi's pictures.
pub const POSES: usize = 8;
pub const KOI_WIDTH: usize = 128;
pub const KOI_HEIGHT: usize = 80;
/// The rings' picture: bytes a row, and rows.
pub const RINGS: (usize, usize) = (28, 144);
/// The bytes of the sections of the file: the palettes, the water, the front, the rings, the koi, the
/// words.
pub const SECTIONS: [usize; 6] = [
    3 * COLOURS,
    PLANE,
    PLANE * PLANES,
    RINGS.0 * RINGS.1,
    KOI_WIDTH / 8 * KOI_HEIGHT * POSES * PLANES,
    16 * 1024,
];
/// The bytes of the head: the mark, the version, the count, then twelve a section.
pub const HEAD: usize = 8 + 12 * SECTIONS.len();
/// The colours of the file: 16 of the water, 15 of the front, 15 of the koi.
pub const COLOURS: usize = 46;

/// Where section `index` is in the file and its packed bytes, if the head is as it should be.
#[must_use]
#[cfg_attr(target_arch = "m68k", optimize(size))]
pub fn entry(head: &[u8; HEAD], index: usize) -> Option<(usize, usize)> {
    if head[..8] != *b"HHPD\x00\x01\x00\x06" {
        return None;
    }
    let long = |at: usize| u32::from_be_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]) as usize;
    let at = 8 + 12 * index;
    (long(at + 8) == SECTIONS[index]).then(|| (long(at), long(at + 4)))
}

/// A petal of the menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Petal {
    #[default]
    Play,
    Settings,
    Scores,
    Quit,
}

/// The petals in their places: two rows of two.
const PETALS: [Petal; 4] = [Petal::Play, Petal::Settings, Petal::Scores, Petal::Quit];

impl Petal {
    /// The petal reached by moving `right` and `down` by one, or back: at the edges it stays.
    #[must_use]
    pub const fn moved(self, right: i32, down: i32) -> Self {
        let at = self as usize;
        let column = if right > 0 {
            1
        } else if right < 0 {
            0
        } else {
            at % 2
        };
        let row = if down > 0 {
            1
        } else if down < 0 {
            0
        } else {
            at / 2
        };
        PETALS[row * 2 + column]
    }

    /// The first byte and the first row of the petal's box, [`BOX`] big.
    #[must_use]
    pub const fn corner(self) -> (usize, usize) {
        [(23, 196), (43, 206), (25, 316), (44, 322)][self as usize]
    }

    /// The first byte and the first row of its rings.
    #[must_use]
    pub const fn rings(self) -> (usize, usize) {
        [(18, 166), (38, 176), (20, 286), (39, 292)][self as usize]
    }
}

/// The words of the panels, after the ten digits.
pub mod word {
    pub const SETTINGS: usize = 10;
    pub const BEST: usize = 11;
    pub const SOUND: usize = 12;
    pub const PACE: usize = 13;
    pub const BACK: usize = 14;
    pub const ON: usize = 15;
    pub const OFF: usize = 16;
    /// The first of the five paces.
    pub const PACES: usize = 17;
    pub const NONE: usize = 22;
    pub const ENDLESS: usize = 23;
    pub const TODAY: usize = 24;
    pub const DAY: usize = 25;
    pub const MONTH: usize = 26;
    pub const YEAR: usize = 27;
}

/// A word of the panels: its size and its pixels, two bits each, every row from a byte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Word<'a> {
    pub width: usize,
    pub height: usize,
    pixels: &'a [u8],
}

impl<'a> Word<'a> {
    /// Word `index` of the section, empty if it is not there.
    #[must_use]
    #[cfg_attr(target_arch = "m68k", optimize(size))]
    pub fn find(section: &'a [u8], index: usize) -> Self {
        let mut rest = section;
        for at in 0..=index {
            let [a, b, c, d, pixels @ ..] = rest else { break };
            let (width, height) =
                (usize::from(u16::from_be_bytes([*a, *b])), usize::from(u16::from_be_bytes([*c, *d])));
            let Some((own, next)) = pixels.split_at_checked(width.div_ceil(4) * height) else { break };
            if at == index {
                return Self { width, height, pixels: own };
            }
            rest = next;
        }
        Self::default()
    }

    /// The tone at `x`, `y`: 0 clear, 1 the ink, 2 and 3 softer.
    #[must_use]
    pub fn tone(&self, x: usize, y: usize) -> u8 {
        self.pixels.get(y * self.width.div_ceil(4) + x / 4).map_or(0, |byte| byte >> (6 - 2 * (x % 4)) & 3)
    }
}

/// The bytes a row and the rows of a petal's box.
pub const BOX: (usize, usize) = (18, 90);

/// The planes of eight pixels of the front with the petal's three tones lit, 2–4 to 1–3, or, if
/// not `lit`, put back.
#[must_use]
pub const fn toned([a, b, c, d]: [u8; PLANES], lit: bool) -> [u8; PLANES] {
    if lit {
        let two = !d & !c & b & !a;
        let three = !d & !c & b & a;
        let four = !d & c & !b & !a;
        [(a | two | four) & !three, (b | four) & !two, c & !four, d]
    } else {
        let one = !d & !c & !b & a;
        let two = !d & !c & b & !a;
        let three = !d & !c & b & a;
        [(a | two) & !one & !three, (b | one) & !three, c | three, d]
    }
}

/// A koi of the pond at a moment: its picture and its corner on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Koi {
    pub pose: usize,
    pub x: i32,
    pub y: i32,
}

/// The koi, from the top.
pub const KOI: usize = 3;
/// How far a koi swims, from one side of the screen to the other, in pixels, and the fields it
/// takes for each.
const SWIM: u32 = WIDTH as u32 + KOI_WIDTH as u32;
const SLOW: u32 = 2;
/// How far one goes on out of sight, so that all have gone before the first comes back.
const REST: u32 = 64;
/// The highest row of the first koi, how far apart the koi are, and how far each goes down.
const TOP: u32 = 138;
const LANE: u32 = 100;
const FALL: u32 = 60;
/// The fields of a picture of the swimming.
const STROKE: u32 = 22;
/// Where the shadow falls.
pub const SHADOW: (i32, i32) = (8, 12);

/// Koi `index` at field `field`; while it rests it waits past the right edge, in its lane. They cross in lanes, all going down together, so that two of them
/// never share a row: the sprites are enough for one koi and its shadow.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "within the screen")]
pub fn koi(index: usize, field: u32) -> Koi {
    const FIRST: [usize; KOI] = [4, 0, 6];
    let far = (field / SLOW + [400, 370, 340][index % KOI]) % (SWIM + REST);
    let resting = far >= SWIM;
    // At rest it is already at the top of its lane, and the koi above, which left before it, too.
    let far = if resting { 0 } else { far };
    let left = index == 1;
    let x = if resting {
        WIDTH as i32 + 16
    } else if left {
        WIDTH as i32 - far as i32
    } else {
        far as i32 - KOI_WIDTH as i32
    };
    let poses = if left { 4 } else { 2 };
    Koi {
        pose: FIRST[index % KOI] + ((field + 7 * index as u32) / STROKE) as usize % poses,
        x,
        y: (TOP + LANE * index as u32 + far * FALL / SWIM) as i32,
    }
}

/// The sprite channels: two attached pairs for the koi, two for the shadows.
pub const CHANNELS: usize = 8;
/// The bytes of a row of a sprite, 64 wide.
pub const LINE: usize = 16;
/// The bytes of a channel's chain: the dummy row, the koi of a field, the end.
pub const CHAIN: usize = LINE + KOI * LINE * (1 + KOI_HEIGHT / 2) + LINE;

/// Where the screen starts: beam line 44, colour clock 128 in lores pixels.
const ORIGIN: (i32, i32) = (128, 44);
/// The dummy row's line, from the screen's first: from there the DMA reads the chains. The channels
/// are first stopped, at line [`STOP_LINE`]: channel 0 is the system's pointer, and with the mouse at
/// the top it is already drawing when our list starts, and would read our chain as pixels.
const DUMMY_LINE: i32 = 7;
const STOP_LINE: i32 = 1;
/// After the colours of this line the list points the channels at the chains.
const POINT_LINE: usize = 4;
/// After those of this one it writes the colours of the front playfield and of the sprites.
const FRONT_LINE: usize = 9;

/// The part of a koi's picture shown in a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// The control words.
    pub control: (u16, u16),
    /// The first row of the picture, then every other one, and how many.
    pub first: usize,
    pub count: usize,
}

/// The rows of the picture at `y` in a field of parity `parity` (0 shows the even rows), as sprite
/// `channel` with its corner at `x`.
#[must_use]
pub fn part(channel: usize, x: i32, y: i32, parity: u8) -> Part {
    let first = (y + i32::from(parity)) & 1;
    let line = (y + first) / 2;
    let count = (HEIGHT as i32 / 2 - line).clamp(0, KOI_HEIGHT as i32 / 2);
    Part {
        control: control(x + if channel % 4 < 2 { 0 } else { 64 }, line, count, channel % 2 == 1),
        first: first.cast_unsigned() as usize,
        count: count.cast_unsigned() as usize,
    }
}

fn control(x: i32, line: i32, count: i32, attached: bool) -> (u16, u16) {
    let start = ORIGIN.1 + line;
    sprite_control(
        (2 * ORIGIN.0 + x).cast_unsigned(),
        start.cast_unsigned(),
        (start + count).cast_unsigned(),
        attached,
    )
}

/// The lines of the screen in which the water's 16 colours change once.
const BAND: usize = 8;
/// Colours 0–31 of a bank: the bands write the water's, 0 and 17–31.
const WATER: u16 = 16;
/// `BPLCON0`: eight planes, hires, dual playfield, colour, interlaced, AGA.
const CONTROL: u16 = 0x8000 | 0x0010 | 0x0400 | 0x0200 | 0x0004 | 0x0001;
/// `BPLCON3`: the back playfield's colours from 16, the sprites at the screen's pixels.
const COLOURING: u16 = 0x1000 | 0x0080;
/// The second bank of 32 colours, the sprites'.
const BANK1: u16 = 0x2000;
/// The front playfield before the sprites, the sprites before the water.
const PRIORITY: u16 = 0x0020;
/// The sprites' colours from 32.
const SPRITE_BANKS: u16 = 0x0022;
/// `FMODE`: the widest fetches of planes and sprites.
const FETCH: u16 = 0x000F;

/// The lines of the screen in a field.
const LINES: usize = HEIGHT / 2;
/// The words of a line: two colours in two halves, with their banks; and of the wait before it.
const LINE_WORDS: usize = 12;
/// The words before the lines: the modes and the channels stopped.
const TOP_WORDS: usize = 2 * (5 + 2 * CHANNELS);
/// The words of the copper list. The first line has none of its own.
pub const WORDS: usize = TOP_WORDS + (LINES - 1) * (LINE_WORDS + 2) + 2 * (4 * CHANNELS + 4 * 16) + 2 + 2;
/// The place in the list of the first sprite pointer's value: four moves a channel.
pub const POINTERS: usize = TOP_WORDS + POINT_LINE * (LINE_WORDS + 2) + 1;

/// The water's light at the top, in 256ths.
const TOP_LIGHT: u32 = 287;

/// The colours the system writes above the screen, through `veil`: black, and the water's 15 of the
/// first line. Our list starts with that line, and before it wrote them all the beam was half way.
#[cfg_attr(target_arch = "m68k", optimize(size))]
#[must_use]
pub fn top_colour(colours: &[u8], index: usize, veil: Veil) -> [u8; 3] {
    let water = index.checked_sub(usize::from(WATER)).filter(|water| (1..16).contains(water));
    veil.apply(water.map_or([0; 3], |water| lit(colours, water, TOP_LIGHT)))
}

/// The colour `index` of the file in `share` 256ths of its light.
fn lit(colours: &[u8], index: usize, share: u32) -> [u8; 3] {
    core::array::from_fn(|axis| {
        u8::try_from(u32::from(colours[3 * index + axis]) * share / 256).unwrap_or(u8::MAX)
    })
}

/// The list, one for both fields: the dual playfield, the sprites, the colours through
/// `veil`, the water darker towards the bottom.
#[cfg_attr(target_arch = "m68k", optimize(size))]
pub fn build(colours: &[u8], chains: &[u32; CHANNELS], veil: Veil, mut put: impl FnMut(usize, u16)) -> usize {
    let mut at = 0;
    let mut raw = |[first, second]: [u16; 2]| {
        put(at, first);
        put(at + 1, second);
        at += 2;
        at
    };
    let colour = |index: usize, share: u32| veil.apply(lit(colours, index, share)).map(u32::from);
    let high = |[r, g, b]: [u32; 3]| low_word((r >> 4) << 8 | (g >> 4) << 4 | b >> 4);
    let low = |[r, g, b]: [u32; 3]| low_word((r & 15) << 8 | (g & 15) << 4 | b & 15);
    raw([BPLCON0, CONTROL]);
    raw([FMODE, FETCH]);
    raw([BPLCON2, PRIORITY]);
    raw([BPLCON4, SPRITE_BANKS]);
    raw([BPLCON3, COLOURING]);
    let (pos, ctl) = control(WIDTH as i32, STOP_LINE, 1, false);
    for channel in 0..CHANNELS as u16 {
        raw([SPR0POS + 8 * channel, pos]);
        raw([SPR0POS + 8 * channel + 2, ctl]);
    }
    // The first line has the system's colours ([`top_colour`]); then two colours a line.
    for line in 1..LINES {
        let beam = 43 + line;
        if beam == 256 {
            raw(PAST_255);
        }
        raw([low_word(low_long(beam & 0xFF)) << 8 | 0xE1, WAIT]);
        // From 1.12 at the top to 0.70 at the bottom, two colours a line: as many as the copper
        // writes before the line's first pixel. The first of the 16 is black: the background, which
        // is the border too.
        let share = TOP_LIGHT - low_long(line / BAND) * 108 / low_long(LINES / BAND);
        let index = line % BAND * 2;
        let register = if index == 0 { 0 } else { WATER + low_word(low_long(index)) };
        let pair = [
            (COLOR00 + 2 * register, colour(index, share)),
            (COLOR00 + 2 * (WATER + 1 + low_word(low_long(index))), colour(index + 1, share)),
        ];
        for nibbles in [0, LOCT] {
            raw([BPLCON3, COLOURING | nibbles]);
            for (register, value) in pair {
                raw([register, if nibbles == 0 { high(value) } else { low(value) }]);
            }
        }
        // The front playfield starts lower, the koi lower still.
        if line == FRONT_LINE {
            for (bank, first) in [(0, 16), (BANK1, 31)] {
                for nibbles in [0, LOCT] {
                    raw([BPLCON3, COLOURING | bank | nibbles]);
                    for (index, register) in (first..first + 15).zip(1_u16..) {
                        let value = colour(index, 256);
                        raw([COLOR00 + 2 * register, if nibbles == 0 { high(value) } else { low(value) }]);
                    }
                }
            }
        }
        if line == POINT_LINE {
            let (pos, ctl) = control(WIDTH as i32, DUMMY_LINE, 1, false);
            for (channel, &chain) in (0_u16..).zip(chains) {
                let [upper, lower] = halves(chain);
                raw([SPR0PTH + 4 * channel, upper]);
                raw([SPR0PTH + 4 * channel + 2, lower]);
                raw([SPR0POS + 8 * channel, pos]);
                raw([SPR0POS + 8 * channel + 2, ctl]);
            }
        }
    }
    raw(END)
}

#[allow(clippy::cast_possible_truncation, reason = "12 bits at most")]
const fn low_word(value: u32) -> u16 {
    value as u16
}

#[allow(clippy::cast_possible_truncation, reason = "a few bands")]
const fn low_long(value: usize) -> u32 {
    value as u32
}

/// A byte of four pixels each doubled: the water's grid is half the screen's.
#[must_use]
pub const fn doubled(byte: u8) -> u16 {
    let mut wide = byte as u16;
    wide = (wide | wide << 4) & 0x0F0F;
    wide = (wide | wide << 2) & 0x3333;
    wide = (wide | wide << 1) & 0x5555;
    wide | wide << 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_petals_are_two_rows_of_two_and_the_edges_hold() {
        assert_eq!(Petal::Play.moved(1, 0), Petal::Settings);
        assert_eq!(Petal::Settings.moved(1, 0), Petal::Settings);
        assert_eq!(Petal::Settings.moved(0, 1), Petal::Quit);
        assert_eq!(Petal::Quit.moved(-1, 0), Petal::Scores);
        assert_eq!(Petal::Scores.moved(0, -1), Petal::Play);
    }

    #[test]
    fn lighting_moves_the_three_tones_and_nothing_else() {
        for colour in 0..16_u8 {
            let planes = core::array::from_fn(|plane| if colour >> plane & 1 == 1 { 0xFF } else { 0 });
            let of = |planes: [u8; 4]| (0..4).map(|plane| (planes[plane] & 1) << plane).sum::<u8>();
            let lit = toned(planes, true);
            assert_eq!(of(lit), if (2..=4).contains(&colour) { colour - 1 } else { colour });
            if (2..=4).contains(&colour) {
                assert_eq!(toned(lit, false), planes);
            }
        }
    }

    #[test]
    fn the_koi_never_share_a_channel_s_line_and_stay_between_title_and_hint() {
        for field in 0..(SWIM + REST) * SLOW {
            for parity in 0..2 {
                // The koi are on four channels and the shadows on the others.
                for (channel, down) in [(0, 0), (4, SHADOW.1)] {
                    let mut below = DUMMY_LINE + 1;
                    for index in 0..KOI {
                        let koi = koi(index, field);
                        assert!(koi.y >= 138 && koi.y + KOI_HEIGHT as i32 <= 480);
                        let part = part(channel, koi.x, koi.y + down, parity);
                        let line = i32::from(part.control.0 >> 8)
                            + if part.control.1 & 4 == 0 { 0 } else { 256 }
                            - 44;
                        // A line to read the next control words.
                        assert!(line > below, "field {field}, koi {index}: {line} after {below}");
                        below = line + part.count as i32;
                    }
                }
            }
        }
    }

    #[test]
    fn a_picture_is_split_between_the_fields() {
        let (even, odd) = (part(0, 0, 141, 0), part(0, 0, 141, 1));
        assert_eq!((even.first, odd.first), (1, 0));
        assert_eq!(even.control.0 >> 8, 44 + 71);
        assert_eq!(odd.control.0 >> 8, 44 + 70);
        // At the bottom the picture stops with the screen.
        assert_eq!(part(3, 0, 500, 0).count, 6);
        assert_eq!(part(3, 0, 500, 0).control.1 & 0x80, 0x80);
    }

    #[test]
    fn the_list_is_as_long_as_said_and_names_the_chains() {
        let colours = [200; 3 * COLOURS];
        let mut words = vec![0; WORDS];
        let chains = core::array::from_fn(|channel| 0x0012_3400 + channel as u32);
        assert_eq!(build(&colours, &chains, Veil::new([0; 3], 16), |at, word| words[at] = word), WORDS);
        assert_eq!(&words[POINTERS - 1..POINTERS + 3], [SPR0PTH, 0x12, SPR0PTH + 2, 0x3400]);
        assert_eq!(words[WORDS - 2..], END);
        // The waits go down the screen.
        let lines: Vec<u16> = words
            .chunks(2)
            .filter(|pair| pair[1] == WAIT && pair[0] & 0xFF == 0xE1)
            .map(|pair| pair[0] >> 8)
            .collect();
        assert_eq!(lines.len(), LINES - 1);
        assert_eq!(lines.iter().filter(|line| **line < 44).count(), 43);
    }

    #[test]
    fn the_first_line_has_its_colours_before_the_list_begins() {
        let colours: [u8; 3 * COLOURS] = core::array::from_fn(|at| (at * 5 % 256).try_into().unwrap_or(0));
        let veil = Veil::new([0; 3], 16);
        // The list writes no colour before its first wait: the system has them all.
        let mut words = vec![0; WORDS];
        build(&colours, &[0; CHANNELS], veil, |at, word| words[at] = word);
        let before = words.chunks(2).take_while(|pair| pair[1] != WAIT);
        assert_eq!(before.filter(|pair| (COLOR00..COLOR00 + 64).contains(&pair[0])).count(), 0);
        // Black around the picture and in front, then the water at its brightest.
        assert!((0..=16).chain(32..64).all(|index| top_colour(&colours, index, veil) == [0; 3]));
        assert_eq!(top_colour(&colours, 17, veil), [16, 22, 28]);
    }

    #[test]
    fn a_byte_of_water_doubles() {
        assert_eq!(doubled(0b1010_0001), 0b1100_1100_0000_0011);
        assert_eq!(doubled(0xFF), 0xFFFF);
    }

    #[test]
    fn a_word_is_found_after_the_others() {
        // Five pixels by one, then two by two.
        let section = [0, 5, 0, 1, 0b0001_1011, 0b0100_0000, 0, 2, 0, 2, 0b0100_0000, 0b0011_0000, 0];
        let first = Word::find(&section, 0);
        assert_eq!((0..5).map(|x| first.tone(x, 0)).collect::<Vec<_>>(), [0, 1, 2, 3, 1]);
        let second = Word::find(&section, 1);
        assert_eq!((second.width, second.height, second.tone(0, 0), second.tone(1, 1)), (2, 2, 1, 3));
        assert_eq!(Word::find(&section, 2), Word::default());
        assert_eq!(Word::default().tone(3, 3), 0);
    }

    #[test]
    fn the_head_of_another_file_is_refused() {
        let mut head = [0; HEAD];
        assert_eq!(entry(&head, 0), None);
        head[..8].copy_from_slice(b"HHPD\x00\x01\x00\x06");
        head[8..20].copy_from_slice(&[0, 0, 0, 68, 0, 0, 0, 9, 0, 0, 0, 138]);
        assert_eq!(entry(&head, 0), Some((68, 9)));
        assert_eq!(entry(&head, 1), None);
    }
}
