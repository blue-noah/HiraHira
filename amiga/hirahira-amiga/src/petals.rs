//! The petals the wind carries away when a group blooms, on the even sprite 6: small, in
//! three colours, with pixels twice as big as in lowres, reused vertically with the DMA chain ([`crate::sprites::Chain`]). The motion is
//! the desktop's (`hirahira_game`, `particles.rs`), in fixed point and measured in cells: they
//! start with a push to the right and a little upwards, the wind carries them to the right and
//! gravity makes them fall slowly; on top of that they sway sideways and spin, with four
//! drawings, and at the end of their life they become small.
//!
//! **The colours.** A single sprite has three colours, slots 4 × (n / 2) + 1–3 of the even bank
//! (224–239, [`crate::sprites::SPARE`]): the channel has the petals of one kind of flower, or of
//! the frost, in its tones (`app.rs`). With the hires screen the other channels serve the pair,
//! or stay free for later: if a new group is of another kind, the earlier petals end.
//!
//! **The chains.** The petals of a channel are sorted from the top and joined into pieces: two
//! petals close together vertically share a piece if together they are at most 64 pixels wide,
//! otherwise the second one is not shown for that frame. Between one piece and the next there is
//! at least one blank line, in which the DMA reads the control words of the next piece.

use core::ops::Range;

use hirahira_core::Random;

use crate::look::{FLOWER, SCREEN_HEIGHT, SCREEN_WIDTH};
use crate::motion::{PIXEL, TURN, sine};
use crate::sprites::{FIRST_ROW, Strip, WIDTH};

/// The channel of the petals: an even sprite, with the colours of the even bank.
pub const CHANNELS: [usize; 1] = [6];
/// The most petals in flight.
pub const MAX: usize = 16;
/// The lines of the petal image of a channel: all the petals one below the other.
pub const STRIP_LINES: usize = MAX * LINES;
/// The most pieces of a channel.
pub const SEGMENTS: usize = MAX;

/// The drawings of a spinning petal, and the small one at the end: `1` the body, `2` the light,
/// `3` the shadow. With pixels [`SCALE`] times as big, about a third of a cell as on the desktop;
/// at most [`WIDE`] wide and at most [`TALL`] tall, in screen pixels.
pub const ART: [&[&str]; FRAMES] = [
    &[".1122..", "111122.", "1111113", ".13333."],
    &["..122", ".1122", "11113", "1113.", ".33.."],
    &["1112222", ".33333."],
    &["221..", "2211.", "31111", ".3111", "..33."],
    &["12", "13"],
];
/// A piece of the chain, on the screen: its left and right edges, its top line and the line below
/// the last one; and its first line in the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Piece {
    left: i16,
    right: i16,
    top: i16,
    bottom: i16,
    start: usize,
}

impl Piece {
    const EMPTY: Self = Self { left: 0, right: 0, top: 0, bottom: 0, start: 0 };
}

/// The drawings.
pub const FRAMES: usize = 5;
/// How big a pixel of the drawings is, in screen pixels.
pub const SCALE: usize = 2;
/// The width and the height of a petal, at most.
pub const WIDE: i16 = 7 * 2;
/// The height.
pub const TALL: i16 = 5 * 2;
const _: () = assert!(WIDE as usize == 7 * SCALE && TALL as usize == 5 * SCALE);
#[allow(clippy::cast_sign_loss, reason = "positive")]
const LINES: usize = TALL as usize;

/// The drawings as the sprite reads them, made when compiling: for each screen row of a drawing
/// the words of planes 0 and 1, its leftmost pixel in the highest bit. [`Petals::layout`] puts
/// them straight into the planes of the strip, shifted and masked: on the stock A1200 drawing
/// pixel by pixel into a chunky image and converting all of it at every field cost more than the
/// rest of the petals.
const PLANES: [[[u16; 2]; LINES]; FRAMES] = planes_of(ART);
/// The screen rows of each drawing.
const HEIGHTS: [usize; FRAMES] = {
    let mut heights = [0; FRAMES];
    let mut frame = 0;
    while frame < FRAMES {
        heights[frame] = ART[frame].len() * SCALE;
        frame += 1;
    }
    heights
};

/// The words of [`PLANES`] from the drawings.
#[allow(clippy::cast_possible_truncation, reason = "bits 15 down to 2: a petal is 14 pixels wide")]
const fn planes_of(art: [&[&str]; FRAMES]) -> [[[u16; 2]; LINES]; FRAMES] {
    let mut planes = [[[0; 2]; LINES]; FRAMES];
    let mut frame = 0;
    while frame < FRAMES {
        let mut row = 0;
        while row < art[frame].len() {
            let pixels = art[frame][row].as_bytes();
            let mut column = 0;
            while column < pixels.len() {
                let value = pixels[column].wrapping_sub(b'0');
                if matches!(value, 1..=3) {
                    let mut at = 0;
                    while at < SCALE * SCALE {
                        let line = row * SCALE + at / SCALE;
                        let bit = 15 - (column * SCALE + at % SCALE);
                        planes[frame][line][0] |= ((value & 1) as u16) << bit;
                        planes[frame][line][1] |= ((value >> 1) as u16) << bit;
                        at += 1;
                    }
                }
                column += 1;
            }
            row += 1;
        }
        frame += 1;
    }
    planes
}

/// Puts drawing `frame` into the planes of `strip` with its corner at pixel `column` of row
/// `line`, over what is there, as the chunky drawing converted would: the pixels outside are lost.
fn draw<const H: usize>(strip: &mut Strip<4, H>, frame: usize, column: usize, line: usize) {
    let (word, shift) = (column / 16, column % 16);
    let end = (line + HEIGHTS[frame]).min(strip.height);
    let Some(rows) = strip.lines.get_mut(line..end) else {
        return;
    };
    put_rows(rows, &PLANES[frame], word, shift);
}

/// Puts the rows `drawing`, planes 0 and 1, into `rows` from word `word`, shifted right by
/// `shift` pixels, only where they have their pixels. On the Amiga in assembler (`call.s`): on the
/// stock A1200 LLVM's loop, which kept its counter on the stack, was the largest part of the
/// petals' sprites.
#[cfg(target_arch = "m68k")]
fn put_rows(rows: &mut [[[u16; 4]; 4]], drawing: &[[u16; 2]], word: usize, shift: usize) {
    if word >= 4 {
        return;
    }
    let count = u32::try_from(rows.len().min(drawing.len())).unwrap_or(0);
    // The plane's last word: the long word written from there would reach into the next plane.
    let clip = if word == 3 { 0xFFFF_0000 } else { u32::MAX };
    #[allow(clippy::cast_possible_truncation, reason = "a shift below 16")]
    // SAFETY: `count` rows of both, and the long words written stay inside each row of 4 planes:
    // from word 3 the second half is written as it was.
    unsafe {
        hirahira_petal(
            rows.as_mut_ptr().cast::<u16>().add(word),
            drawing.as_ptr().cast(),
            count,
            shift as u32,
            clip,
        );
    }
}

#[cfg(target_arch = "m68k")]
unsafe extern "C" {
    /// [`put_rows`] in assembler.
    fn hirahira_petal(rows: *mut u16, drawing: *const u16, count: u32, shift: u32, clip: u32);
}

/// The same in Rust, on the Mac: what the assembler must do.
#[cfg(not(target_arch = "m68k"))]
fn put_rows(rows: &mut [[[u16; 4]; 4]], drawing: &[[u16; 2]], word: usize, shift: usize) {
    for (row, &[low, high]) in rows.iter_mut().zip(drawing) {
        let mask = (u32::from(low | high) << 16) >> shift;
        let [plane_0, plane_1, ..] = row;
        put(plane_0, word, (u32::from(low) << 16) >> shift, mask);
        put(plane_1, word, (u32::from(high) << 16) >> shift, mask);
    }
}

/// Puts the 32 bits `bits` into `words` from word `at`, only where `mask` has its bits.
#[cfg(not(target_arch = "m68k"))]
#[allow(clippy::cast_possible_truncation, reason = "the two halves of a long word")]
#[inline]
fn put(words: &mut [u16; 4], at: usize, bits: u32, mask: u32) {
    if let Some(word) = words.get_mut(at) {
        *word = *word & !((mask >> 16) as u16) | (bits >> 16) as u16;
    }
    if let Some(word) = words.get_mut(at + 1) {
        *word = *word & !(mask as u16) | bits as u16;
    }
}

/// The life of a petal, in ticks: a little more than the 100 of the desktop, because it falls
/// more slowly.
const LIFE: u16 = 110;
/// The last ticks, in which the petal is small.
const SMALL: u16 = 24;
/// A hundredth of a flower (40 pixels) per tick, in 1/256 of a pixel: the unit of the desktop's
/// speeds.
const HUNDREDTH: i32 = FLOWER as i32 * PIXEL / 100;
/// The wind and the gravity of the desktop: 0.0008 and 0.0006 cells per tick at every tick.
const WIND: i32 = HUNDREDTH * 8 / 100;
const GRAVITY: i32 = HUNDREDTH * 6 / 100;
/// The fastest fall: slow, 0.02 cells per tick.
const FALL: i32 = 2 * HUNDREDTH;
/// The sideways sway: a seventh of a cell, one cycle in 64 ticks.
const SWAY: i32 = FLOWER as i32 / 7;
const SWAY_SPEED: i32 = TURN / 64;

/// What the petals of a channel are made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The flower of the place.
    Blossom(u8),
    /// The frost.
    Frost,
}

/// A petal in flight, in 1/256 of a pixel on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Petal {
    x: i32,
    y: i32,
    speed_x: i32,
    speed_y: i32,
    age: u16,
    phase: i32,
    spin: u16,
    channel: usize,
}

impl Petal {
    /// The top left corner at this moment, in pixels, and the drawing.
    fn look(&self) -> ((i16, i16), usize) {
        let sway = SWAY * sine(self.phase + i32::from(self.age) * SWAY_SPEED) / 16_384;
        let x = self.x / PIXEL + sway - i32::from(WIDE) / 2;
        let y = self.y / PIXEL - i32::from(TALL) / 2;
        let frame = if LIFE - self.age <= SMALL {
            FRAMES - 1
        } else {
            // In 32 bits: the 16-bit product, widened, ended up in an address register, where the m68k
            // backend widened it with an AND that does not exist, before patch 0008
            // (`amiga/llvm-patches/README.md`). Kept: it costs nothing.
            let turns = u32::from(self.age) * u32::from(self.spin) / 64;
            (usize::try_from(turns).unwrap_or(0) + usize::try_from(self.phase).unwrap_or(0)) % (FRAMES - 1)
        };
        ((i16::try_from(x).unwrap_or(i16::MAX), i16::try_from(y).unwrap_or(i16::MAX)), frame)
    }
}

/// A piece of the chain of a channel: the corner on the screen and the lines of the image.
pub type Segment = ((i16, i16), Range<usize>);

/// All the petals in flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Petals {
    items: [Option<Petal>; MAX],
    /// How many items are petals: with none, as most of the time, a tick does not look at them.
    live: usize,
    kinds: [Option<Kind>; CHANNELS.len()],
    random: Random,
}

impl Petals {
    /// No petals.
    pub const NEW: Self =
        Self { items: [None; MAX], live: 0, kinds: [None; CHANNELS.len()], random: Random::new(0x2545_F491) };

    /// The kind of the petals of channel `channel`.
    #[must_use]
    pub fn kind(&self, channel: usize) -> Option<Kind> {
        self.kinds.get(channel).copied().flatten()
    }

    /// The channel for the petals of `kind`: if it has petals of another kind, those end. Also
    /// true if the colours of the channel change.
    pub fn claim(&mut self, kind: Kind) -> (usize, bool) {
        if self.kinds[0] == Some(kind) {
            return (0, false);
        }
        self.items = [None; MAX];
        self.live = 0;
        self.kinds[0] = Some(kind);
        (0, true)
    }

    /// A new petal on channel `channel`, around the centre `(x, y)` of a cell, in pixels: nothing
    /// if there are already [`MAX`].
    pub fn spawn(&mut self, channel: usize, (x, y): (i16, i16)) {
        let Some(slot) = self.items.iter().position(Option::is_none) else {
            return;
        };
        let spread = i32::from(FLOWER) * PIXEL * 3 / 10;
        let petal = Petal {
            x: i32::from(x) * PIXEL + self.between(-spread, spread),
            y: i32::from(y) * PIXEL + self.between(-spread, spread),
            speed_x: self.between(HUNDREDTH, 5 * HUNDREDTH),
            speed_y: -self.between(0, 3 * HUNDREDTH),
            age: 0,
            phase: self.between(0, TURN),
            spin: u16::try_from(self.between(8, 24)).unwrap_or(16),
            channel: channel.min(CHANNELS.len() - 1),
        };
        self.items[slot] = Some(petal);
        self.live += 1;
    }

    /// One tick: they move, and the old ones or those off the screen end.
    pub fn tick(&mut self) {
        if self.live == 0 {
            return;
        }
        for slot in &mut self.items {
            let Some(petal) = slot else {
                continue;
            };
            petal.age += 1;
            petal.x += petal.speed_x;
            petal.y += petal.speed_y;
            petal.speed_x += WIND;
            petal.speed_y = (petal.speed_y + GRAVITY).min(FALL);
            let gone =
                petal.x >= i32::from(SCREEN_WIDTH) * PIXEL || petal.y >= i32::from(SCREEN_HEIGHT) * PIXEL;
            if petal.age >= LIFE || gone {
                *slot = None;
                self.live -= 1;
            }
        }
    }

    /// How many petals are in flight.
    #[must_use]
    pub const fn live(&self) -> usize {
        self.live
    }

    /// True if there are no petals in flight.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.live == 0
    }

    /// The petals of channel `channel` at this moment: puts them one below the other in planes 0
    /// and 1 of `strip`, 64 pixels wide, with their drawings, and writes the pieces of the chain
    /// into `segments`, from the top. Gives how many pieces. Planes 2 and 3 are not touched: a
    /// single sprite does not read them.
    pub fn layout<const H: usize>(
        &self,
        channel: usize,
        strip: &mut Strip<4, H>,
        segments: &mut [Option<Segment>; SEGMENTS],
    ) -> usize {
        // The visible petals of the channel, from the top.
        let mut shown = [((0_i16, 0_i16), 0_usize); MAX];
        let mut count = 0;
        for petal in self.items.iter().flatten().filter(|petal| petal.channel == channel) {
            let ((x, y), frame) = petal.look();
            if x >= 0 && y >= FIRST_ROW && y + TALL <= SCREEN_HEIGHT {
                shown[count] = ((x, y), frame);
                count += 1;
            }
        }
        let shown = &mut shown[..count];
        shown.sort_unstable_by_key(|((_, y), _)| *y);
        // The pieces, and the piece of each petal shown: none if there is no room for it.
        let mut pieces = [Piece::EMPTY; SEGMENTS];
        let mut piece_of = [usize::MAX; MAX];
        let mut used = 0_usize;
        for (&((x, y), _), piece_of) in shown.iter().zip(&mut piece_of) {
            if let Some(last) = used.checked_sub(1) {
                let piece = &mut pieces[last];
                // Far enough below the previous piece: a new one, after a blank line in both
                // fields.
                if y < piece.bottom + 4 {
                    let (left, right) = (piece.left.min(x), piece.right.max(x + WIDE));
                    if right - left <= WIDTH {
                        *piece = Piece { left, right, bottom: piece.bottom.max(y + TALL), ..*piece };
                        *piece_of = last;
                    }
                    continue;
                }
            }
            if let Some(piece) = pieces.get_mut(used) {
                *piece = Piece { left: x, top: y, bottom: y + TALL, right: x + WIDE, start: 0 };
                *piece_of = used;
                used += 1;
            }
        }
        let mut start = 0;
        *segments = [const { None }; SEGMENTS];
        for (segment, piece) in segments.iter_mut().zip(&mut pieces[..used]) {
            let height = usize::try_from(piece.bottom - piece.top).unwrap_or(0);
            piece.start = start;
            *segment = Some(((piece.left, piece.top), start..start + height));
            start += height;
        }
        strip.height = start.min(H);
        for row in &mut strip.lines[..strip.height] {
            row[0] = [0; 4];
            row[1] = [0; 4];
        }
        // From the top, as the pieces: where two petals overlap, the lower one is in front.
        for (&((x, y), frame), &piece) in shown.iter().zip(&piece_of) {
            if let Some(piece) = pieces.get(piece) {
                let column = usize::try_from(x - piece.left).unwrap_or(0);
                draw(strip, frame, column, piece.start + usize::try_from(y - piece.top).unwrap_or(0));
            }
        }
        used
    }

    /// A number between `low` and `high`: the randomness of the petals is only cosmetic, separate
    /// from that of the game.
    fn between(&mut self, low: i32, high: i32) -> i32 {
        let span = u32::try_from(high - low).unwrap_or(0).max(1);
        low + i32::try_from((self.random.next_u32() >> 8) % span).unwrap_or(0)
    }
}

impl Default for Petals {
    fn default() -> Self {
        Self::NEW
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{CELL_HEIGHT, CELL_WIDTH, FIELD};

    fn centre() -> (i16, i16) {
        (FIELD.x + CELL_WIDTH / 2, FIELD.y + 5 * CELL_HEIGHT + CELL_HEIGHT / 2)
    }

    #[test]
    fn a_petal_drifts_right_with_the_wind_falls_slowly_and_ends() {
        let mut petals = Petals::NEW;
        petals.spawn(0, centre());
        let start = petals.items[0].unwrap();
        let mut lowest = start.y;
        for _ in 0..60 {
            petals.tick();
            lowest = lowest.max(petals.items[0].unwrap().y);
        }
        let later = petals.items[0].unwrap();
        assert!(later.x > start.x + 10 * PIXEL, "the wind carries it to the right");
        assert!(later.speed_y > 0 && later.speed_y <= FALL, "it falls, slowly");
        assert!(later.y < start.y + 2 * i32::from(FLOWER) * PIXEL, "it does not drop like a stone");
        for _ in 60..LIFE {
            petals.tick();
        }
        assert!(petals.is_empty(), "after its life it ends");
    }

    #[test]
    fn a_petal_sways_spins_and_ends_small() {
        let mut petals = Petals::NEW;
        petals.spawn(0, centre());
        let mut frames = [false; FRAMES];
        let mut xs = Vec::new();
        for _ in 0..LIFE - 1 {
            petals.tick();
            let ((x, _), frame) = petals.items[0].unwrap().look();
            frames[frame] = true;
            xs.push(i32::from(x) - petals.items[0].unwrap().x / PIXEL);
        }
        assert_eq!(frames, [true; FRAMES], "it spins through all the drawings, and at the end it is small");
        let (low, high) = (xs.iter().min().unwrap(), xs.iter().max().unwrap());
        assert!(high - low >= SWAY, "it sways: {low} {high}");
    }

    #[test]
    fn petals_leaving_the_screen_end() {
        let mut petals = Petals::NEW;
        petals.spawn(1, (SCREEN_WIDTH - 1, FIELD.y + CELL_HEIGHT));
        for _ in 0..30 {
            petals.tick();
        }
        assert!(petals.is_empty());
    }

    #[test]
    fn there_are_at_most_sixteen_petals() {
        let mut petals = Petals::NEW;
        for _ in 0..40 {
            petals.spawn(0, centre());
        }
        assert_eq!(petals.items.iter().flatten().count(), MAX);
    }

    #[test]
    fn a_kind_keeps_the_channel_and_a_new_one_ends_the_petals_of_the_old() {
        let mut petals = Petals::NEW;
        assert_eq!(petals.claim(Kind::Blossom(2)), (0, true));
        assert_eq!(petals.claim(Kind::Blossom(2)), (0, false));
        petals.spawn(0, centre());
        petals.spawn(3, centre());
        assert_eq!(petals.items.iter().flatten().filter(|petal| petal.channel == 0).count(), 2);
        assert_eq!(petals.claim(Kind::Frost), (0, true));
        assert!(petals.is_empty());
        assert_eq!(petals.kind(0), Some(Kind::Frost));
        assert_eq!(petals.kind(7), None);
    }

    #[test]
    fn petals_close_together_share_a_piece_and_far_ones_get_their_own_after_a_blank_line() {
        let mut petals = Petals::NEW;
        let place = |petals: &mut Petals, slot: usize, x: i16, y: i16| {
            // Phase zero: the sine is zero and it does not sway.
            let petal = Petal {
                x: i32::from(x + WIDE / 2) * PIXEL,
                y: i32::from(y + TALL / 2) * PIXEL,
                speed_x: 0,
                speed_y: 0,
                age: 0,
                phase: 0,
                spin: 0,
                channel: 0,
            };
            petals.items[slot] = Some(petal);
        };
        place(&mut petals, 0, 200, 100);
        place(&mut petals, 1, 240, 104);
        place(&mut petals, 2, 200, 100 + TALL);
        place(&mut petals, 3, 600, 108);
        place(&mut petals, 4, 200, 400);
        let mut strip = Strip::<4, STRIP_LINES>::EMPTY;
        let mut segments = [const { None }; SEGMENTS];
        assert_eq!(petals.layout(0, &mut strip, &mut segments), 2);
        // The first two in the same piece; the third touches the piece but fits; the fourth is
        // too far to the right and is not shown for now; the fifth has its own piece.
        let (corner, lines) = segments[0].clone().unwrap();
        assert_eq!(corner, (200, 100));
        assert_eq!(lines, 0..usize::try_from(2 * TALL).unwrap());
        let (corner, lines) = segments[1].clone().unwrap();
        assert_eq!((corner, lines.len()), ((200, 400), LINES));
        assert_eq!(strip.height, lines.end);
        assert!(
            strip.lines[0][..2].iter().flatten().any(|word| *word != 0),
            "the drawing of the first petal"
        );
        assert!(petals.layout(1, &mut strip, &mut segments) == 0 && segments[0].is_none());
    }

    #[test]
    fn a_drawing_goes_straight_to_planes_as_through_the_chunky() {
        use crate::sprites::Chunky;
        const ROWS: usize = 2 * LINES;
        let mut random = 0x1234_5678_u32;
        for (frame, art) in ART.iter().enumerate() {
            for column in 0..=usize::try_from(WIDTH - WIDE).unwrap() {
                for line in [0, 3, LINES + 5] {
                    // Under the drawing, pixels already there in the colours of a single sprite.
                    let mut chunky = Chunky::<64, ROWS>::EMPTY;
                    chunky.clear(ROWS - 1);
                    for pixel in chunky.lines.iter_mut().take(ROWS - 1).flatten() {
                        random ^= random << 13;
                        random ^= random >> 17;
                        random ^= random << 5;
                        *pixel = u8::try_from(random % 4).unwrap();
                    }
                    let mut planes = Strip::<4, ROWS>::EMPTY;
                    planes.convert(&chunky);
                    draw(&mut planes, frame, column, line);
                    chunky.art(art, column, line, SCALE);
                    let mut expected = Strip::<4, ROWS>::EMPTY;
                    expected.convert(&chunky);
                    assert_eq!(planes, expected, "drawing {frame} at {column}, {line}");
                }
            }
        }
    }

    /// The petals of channel `channel` laid out as before the planes: through a chunky strip,
    /// with the pieces found again for every petal.
    fn chunky_layout(
        petals: &Petals,
        channel: usize,
    ) -> (Strip<4, STRIP_LINES>, [Option<Segment>; SEGMENTS]) {
        use crate::sprites::Chunky;
        let mut shown: Vec<((i16, i16), usize)> = petals
            .items
            .iter()
            .flatten()
            .filter(|petal| petal.channel == channel)
            .map(Petal::look)
            .filter(|((x, y), _)| *x >= 0 && *y >= FIRST_ROW && *y + TALL <= SCREEN_HEIGHT)
            .collect();
        shown.sort_by_key(|((_, y), _)| *y);
        let mut pieces: Vec<((i16, i16), i16, u32)> = Vec::new();
        for (index, &((x, y), _)) in shown.iter().enumerate() {
            match pieces.last_mut() {
                Some((_, bottom, _)) if y >= *bottom + 4 => {}
                Some(((left, _), bottom, members)) => {
                    let right = shown.iter().enumerate().filter(|(at, _)| *members >> at & 1 == 1);
                    let right = right.map(|(_, ((x, _), _))| *x + WIDE).max().unwrap().max(x + WIDE);
                    if right - (*left).min(x) <= WIDTH {
                        *left = (*left).min(x);
                        *bottom = (*bottom).max(y + TALL);
                        *members |= 1 << index;
                    }
                    continue;
                }
                None => {}
            }
            if pieces.len() < SEGMENTS {
                pieces.push(((x, y), y + TALL, 1 << index));
            }
        }
        let mut chunky = Chunky::<64, STRIP_LINES>::EMPTY;
        chunky.clear(pieces.iter().map(|((_, top), bottom, _)| usize::try_from(bottom - top).unwrap()).sum());
        let mut segments = [const { None }; SEGMENTS];
        let mut start = 0;
        for (segment, ((left, top), bottom, members)) in segments.iter_mut().zip(&pieces) {
            for (_, ((x, y), frame)) in shown.iter().enumerate().filter(|(at, _)| members >> at & 1 == 1) {
                let line = start + usize::try_from(y - top).unwrap();
                chunky.art(ART[*frame], usize::try_from(x - left).unwrap(), line, SCALE);
            }
            let height = usize::try_from(bottom - top).unwrap();
            *segment = Some(((*left, *top), start..start + height));
            start += height;
        }
        let mut strip = Strip::EMPTY;
        strip.convert(&chunky);
        (strip, segments)
    }

    #[test]
    fn the_petals_are_laid_out_as_through_the_chunky() {
        let mut petals = Petals::NEW;
        let mut compared = 0;
        for round in 0..400 {
            if round % 3 == 0 {
                let x = FIELD.x + CELL_WIDTH * i16::try_from(round % 7).unwrap();
                let y = FIELD.y + CELL_HEIGHT * i16::try_from(round % 11 + 1).unwrap();
                petals.spawn(0, (x, y));
            }
            petals.tick();
            let mut ys: Vec<i16> = petals.items.iter().flatten().map(|petal| petal.look().0.1).collect();
            ys.sort_unstable();
            ys.dedup();
            if ys.len() != petals.items.iter().flatten().count() {
                // Two petals on the same line: the order between them is not defined.
                continue;
            }
            let mut strip = Strip::<4, STRIP_LINES>::EMPTY;
            let mut segments = [const { None }; SEGMENTS];
            petals.layout(0, &mut strip, &mut segments);
            let (expected, expected_segments) = chunky_layout(&petals, 0);
            assert_eq!(segments, expected_segments, "round {round}");
            assert_eq!(strip.height, expected.height, "round {round}");
            assert_eq!(strip.lines[..strip.height], expected.lines[..strip.height], "round {round}");
            compared += 1;
        }
        assert!(compared > 200, "{compared}");
    }
}
