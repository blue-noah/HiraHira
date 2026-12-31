//! The petals the wind carries away when a group blooms, on the even sprite 6: small, in
//! three colours, with pixels twice as big as in lowres, reused vertically with the DMA chain ([`crate::sprites::Chain`]). The motion is
//! the desktop's (`hirahira_game`, `particles.rs`), in fixed point and measured in cells: they
//! start with a push to the right and a little upwards, the wind carries them to the right and
//! gravity makes them fall slowly; on top of that they sway sideways and spin, with four
//! drawings, and at the end of their life they become small.
//!
//! **The colours.** A single sprite has three colours, slots 4 × (n / 2) + 1–3 of the even bank
//! (224–239, [`crate::sprites::SPARE`]): the channel has the petals of one kind of flower, or of
//! the frost, in its tones (`app/blooming.rs`). With the hires screen the other channels serve the pair,
//! or stay free for later: if a new group is of another kind, the earlier petals end.
//!
//! **The gold** (ADR 0042): when a rare blossom is born or gathered the petals in flight turn to the
//! gold of its pollen, a step at each frame drawn ([`Petals::gild`], [`Petals::gilt`]), because the
//! channel has the colours of one kind only. At its birth a few stars twinkle around it, on the
//! same channel ([`Petals::sparkle`]).
//!
//! **The chains.** The petals of a channel are sorted from the top and joined into pieces: two
//! petals close together vertically share a piece if together they are at most 64 pixels wide,
//! otherwise the second one is not shown for that frame. Between one piece and the next there is
//! at least one blank line, in which the DMA reads the control words of the next piece. The rows
//! of the field are drawn straight into the chain ([`Petals::chain`]).

use hirahira_core::Random;
use hirahira_garden::Rgb;

use crate::look::layout::EMA;
use crate::look::{FLOWER, SCREEN_HEIGHT, SCREEN_WIDTH};
use crate::motion::{PIXEL, TURN, sine};
use crate::sprites::{Chain, FIRST_ROW, Line, Origin, Placement, WIDTH};

/// The channel of the petals: an even sprite, with the colours of the even bank.
pub const CHANNELS: [usize; 1] = [6];
/// The most petals in flight.
pub const MAX: usize = 16;

/// The drawings of a spinning petal, the small one at the end, and a star of the sparkle, wide and
/// closed: `1` the body, `2` the light, `3` the shadow. With pixels [`SCALE`] times as big, about a third of a cell as on the desktop;
/// at most [`WIDE`] wide and at most [`TALL`] tall, in screen pixels.
pub const ART: [&[&str]; FRAMES] = [
    &[".1122..", "111122.", "1111113", ".13333."],
    &["..122", ".1122", "11113", "1113.", ".33.."],
    &["1112222", ".33333."],
    &["221..", "2211.", "31111", ".3111", "..33."],
    &["12", "13"],
    &["..1..", "..2..", "12221", "..2..", "..1.."],
    &[".1.", "121", ".1."],
    &["..1..", ".121.", "11211", ".323.", "..3.."],
    &["1.1..", "1121.", ".1211", "..23.", "....3"],
    &["..1..", "3121.", ".2211", "3121.", "..1.."],
    &["..1.1", ".1211", "1121.", ".32..", "3...."],
    &["1.1", ".2.", "1.1"],
    &[".1.", "121", ".1."],
];
/// The turns of a petal; then the small one and the two of a star.
const TURNS: usize = 4;
const LITTLE: usize = TURNS;
const STAR: usize = TURNS + 1;
/// A leaf, that turns as a petal does, and a flake of snow, in two.
const LEAF: usize = STAR + 2;
const FLAKE: usize = LEAF + TURNS;

/// The gold of the pollen, as the desktop's: the body, the light and the shadow of a petal.
pub const GOLD: [Rgb; 3] = [[250, 196, 52], [255, 238, 150], [214, 138, 20]];
/// The colours of what crosses the air, season by season: petals, specks of light, leaves and snow.
/// The body, the light and the shadow, as the desktop's (`hirahira_render`, `weather.rs`).
pub const AIR: [[Rgb; 3]; 4] = [
    [[250, 168, 196], [255, 230, 240], [214, 120, 156]],
    [[255, 245, 168], [255, 255, 219], [226, 206, 104]],
    [[224, 82, 20], [250, 153, 51], [150, 36, 18]],
    [[235, 245, 255], [255, 255, 255], [190, 208, 230]],
];
/// The frames drawn in which the petals turn to gold.
const GILDING: u8 = 12;

/// The stars of the sparkle: how far from the centre each is, in hundredths of half a flower, as on
/// the desktop, but near enough to share one piece of the chain.
const STARS: [(i16, i16); 6] = [(-55, -60), (60, -75), (70, 30), (-65, 45), (5, 85), (90, -20)];
/// How long the sparkle lasts, in ticks.
const SPARKLE: u16 = 28;
/// The most drawings shown at once.
const SHOWN: usize = MAX + STARS.len();

/// A piece of the chain, on the screen: its left and right edges, its top line and the line below
/// the last one; and the end of its petals among those shown, which start where those of the
/// piece above end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Piece {
    left: i16,
    right: i16,
    top: i16,
    bottom: i16,
    end: usize,
}

impl Piece {
    const EMPTY: Self = Self { left: 0, right: 0, top: 0, bottom: 0, end: 0 };
}

/// The drawings.
pub const FRAMES: usize = 13;
/// How big a pixel of the drawings is, in screen pixels.
pub const SCALE: usize = 2;
/// The width and the height of a petal, at most.
pub const WIDE: i16 = 7 * 2;
/// The height.
pub const TALL: i16 = 5 * 2;
const _: () = assert!(WIDE as usize == 7 * SCALE && TALL as usize == 5 * SCALE);
/// The rows of a drawing, at most.
const ROWS: usize = 5;

/// The drawings as the sprite reads them, made when compiling: for each row of a drawing the words
/// of planes 0 and 1, its leftmost pixel in the highest bit. A row is [`SCALE`] rows of the screen,
/// one in each field: both fields show the same words. [`Petals::chain`] puts them straight into
/// the chain, shifted and masked: on the stock A1200 drawing pixel by pixel into a chunky image and
/// converting all of it at every field cost more than the rest of the petals.
const PLANES: [[[u16; 2]; ROWS]; FRAMES] = planes_of(ART);
const _: () = assert!(SCALE == 2 && TALL as usize == ROWS * SCALE);

/// The words of [`PLANES`] from the drawings.
#[allow(clippy::cast_possible_truncation, reason = "bits 15 down to 2: a petal is 14 pixels wide")]
const fn planes_of(art: [&[&str]; FRAMES]) -> [[[u16; 2]; ROWS]; FRAMES] {
    let mut planes = [[[0; 2]; ROWS]; FRAMES];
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
                    while at < SCALE {
                        let bit = 15 - (column * SCALE + at);
                        planes[frame][row][0] |= ((value & 1) as u16) << bit;
                        planes[frame][row][1] |= ((value >> 1) as u16) << bit;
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

/// Puts drawing `frame` into `lines`, rows of a field in a chain, with its corner at pixel `column`
/// of row `line`, over what is there: the pixels outside are lost.
fn draw(lines: &mut [Line], frame: usize, column: usize, line: usize) {
    let end = (line + ART[frame].len()).min(lines.len());
    let Some(rows) = lines.get_mut(line..end) else {
        return;
    };
    put_rows(rows, &PLANES[frame], column / 16, column % 16);
}

/// Puts the rows `drawing`, planes 0 and 1, into `rows` from word `word`, shifted right by
/// `shift` pixels, only where they have their pixels. On the Amiga in assembler (`call.s`): on the
/// stock A1200 LLVM's loop, which kept its counter on the stack, was the largest part of the
/// petals' sprites.
#[cfg(target_arch = "m68k")]
fn put_rows(rows: &mut [Line], drawing: &[[u16; 2]], word: usize, shift: usize) {
    if word >= 4 {
        return;
    }
    let count = u32::try_from(rows.len().min(drawing.len())).unwrap_or(0);
    // The plane's last word: the long word written from there would reach into the next plane.
    let clip = if word == 3 { 0xFFFF_0000 } else { u32::MAX };
    #[allow(clippy::cast_possible_truncation, reason = "a shift below 16")]
    // SAFETY: `count` rows of both, and the long words written stay inside each row of 2 planes:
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
fn put_rows(rows: &mut [Line], drawing: &[[u16; 2]], word: usize, shift: usize) {
    for (row, &[low, high]) in rows.iter_mut().zip(drawing) {
        let mask = (u32::from(low | high) << 16) >> shift;
        let [plane_0, plane_1] = row;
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

/// Where what crosses the air ends, beside the ema, and below which row it goes on to the edge.
const BEHIND: i32 = EMA.x as i32 * PIXEL;
const BELOW: i32 = (EMA.bottom() + TALL) as i32 * PIXEL;

/// What the petals of a channel are made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The flower of the place.
    Blossom(u8),
    /// The frost.
    Frost,
    /// The rare blossom.
    Rare,
    /// What crosses the air in a season, from 0, spring, to 3, winter.
    Air(u8),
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
    /// It crosses the whole picture at its own pace, instead of falling and ending: in which season.
    air: Option<u8>,
}

impl Petal {
    /// Its last moments: old, or about to pass behind the ema.
    fn ending(&self) -> bool {
        match self.air {
            Some(_) => self.y < BELOW && self.x > BEHIND - 24 * PIXEL,
            None => LIFE - self.age <= SMALL,
        }
    }

    /// The top left corner at this moment, in pixels, and the drawing.
    fn look(&self) -> ((i16, i16), usize) {
        let sway = SWAY * sine(self.phase + i32::from(self.age) * SWAY_SPEED) / 16_384;
        let x = self.x / PIXEL + sway - i32::from(WIDE) / 2;
        let y = self.y / PIXEL - i32::from(TALL) / 2;
        let turning = match self.air {
            Some(1) => Some(if self.age % 48 < 32 { STAR + 1 } else { STAR }),
            Some(3) => Some(FLAKE + usize::from(self.age / 32 % 2)),
            _ if self.ending() => Some(LITTLE),
            _ => None,
        };
        let frame = if let Some(frame) = turning {
            frame
        } else {
            // In 32 bits: the 16-bit product, widened, ended up in an address register, where the m68k
            // backend widened it with an AND that does not exist, before patch 0008
            // (blue-noah/llvm-m68k-builds). Kept: it costs nothing.
            let turns = u32::from(self.age) * u32::from(self.spin) / 64;
            (usize::try_from(turns).unwrap_or(0) + usize::try_from(self.phase).unwrap_or(0)) % TURNS
                + if self.air == Some(2) { LEAF } else { 0 }
        };
        ((i16::try_from(x).unwrap_or(i16::MAX), i16::try_from(y).unwrap_or(i16::MAX)), frame)
    }
}

/// All the petals in flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Petals {
    items: [Option<Petal>; MAX],
    /// How many items are petals: with none, as most of the time, a tick does not look at them.
    live: usize,
    kinds: [Option<Kind>; CHANNELS.len()],
    random: Random,
    /// The colours the petals turn to gold from, and the frames left until they are gold.
    pale: [Rgb; 3],
    gilding: u8,
    /// The sparkle: its centre, in pixels, and its age.
    sparkle: Option<((i16, i16), u16)>,
}

/// The corner, in pixels, and the drawing of star `star` of a sparkle around `(x, y)`, `age` ticks old: they
/// spread, and open and close one after the other.
fn star((x, y): (i16, i16), age: u16, star: usize) -> ((i16, i16), usize) {
    let (across, down) = STARS[star % STARS.len()];
    // From 0.6 to 1.2 of their distance, as the desktop's sparkle grows.
    let spread = 60 + age.min(SPARKLE).cast_signed() * 60 / SPARKLE.cast_signed();
    let at = |offset: i16| offset * (FLOWER / 4) / 50 * spread / 100;
    let beat = (usize::from(age) + 3 * star) % 14;
    ((x + at(across) - 5, y + at(down) - TALL / 2), if beat < 8 { STAR } else { STAR + 1 })
}

impl Petals {
    /// No petals.
    pub const NEW: Self = Self {
        items: [None; MAX],
        live: 0,
        kinds: [None; CHANNELS.len()],
        random: Random::new(0x2545_F491),
        pale: GOLD,
        gilding: 0,
        sparkle: None,
    };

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
        // What was crossing the air goes with the petals, in their colours.
        for petal in &mut self.items {
            *petal =
                petal.filter(|petal| petal.air.is_some()).map(|petal| Petal { air: None, age: 0, ..petal });
        }
        self.live = self.items.iter().flatten().count();
        self.kinds[0] = Some(kind);
        self.gilding = 0;
        self.sparkle = None;
        (0, true)
    }

    /// None in flight any more, and the channel's colours are nobody's: at the season change, with the
    /// screen dark, because the same kind has other colours in the new season.
    pub fn clear(&mut self) {
        self.items = [None; MAX];
        self.live = 0;
        self.kinds = [None; CHANNELS.len()];
        self.gilding = 0;
        self.sparkle = None;
    }

    /// The petals in flight, which have the colours `tones`, start turning to gold: from here they are the rare
    /// blossom's. Without any in flight the gold is there at once.
    pub fn gild(&mut self, tones: [Rgb; 3]) {
        if self.kinds[0] == Some(Kind::Rare) {
            return;
        }
        self.kinds[0] = Some(Kind::Rare);
        (self.pale, self.gilding) = if self.is_empty() { (GOLD, 1) } else { (tones, GILDING) };
    }

    /// The colours of the petals in the next frame drawn, while they turn to gold.
    pub fn gilt(&mut self) -> Option<[Rgb; 3]> {
        self.gilding = self.gilding.checked_sub(1)?;
        let share = 256 - u32::from(self.gilding) * 256 / u32::from(GILDING);
        Some(core::array::from_fn(|tone| crate::bloom::mix(self.pale[tone], GOLD[tone], share)))
    }

    /// A few stars around `centre`, in pixels: a rare blossom is born there.
    pub const fn sparkle(&mut self, centre: (i16, i16)) {
        self.sparkle = Some((centre, 0));
    }

    /// The rare blossom of the sparkle is now around `centre`: the stars fall with it.
    pub const fn follow(&mut self, centre: (i16, i16)) {
        if let Some((at, _)) = &mut self.sparkle {
            *at = centre;
        }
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
            air: None,
        };
        self.items[slot] = Some(petal);
        self.live += 1;
    }

    /// Whether only what crosses the air is in flight, or nothing.
    #[must_use]
    pub const fn quiet(&self) -> bool {
        self.is_empty() || self.airy()
    }

    const fn airy(&self) -> bool {
        matches!(self.kinds[0], Some(Kind::Air(_)))
    }

    /// Something of season `season` sets out from the left edge across the air, fast if a gust
    /// carries it: nothing while petals of a bloom are in flight. True if the colours of the channel
    /// change, to those of [`AIR`].
    pub fn cross(&mut self, season: u8, gust: bool) -> bool {
        if !self.quiet() {
            return false;
        }
        let Some(slot) = self.items.iter().position(Option::is_none) else {
            return false;
        };
        let speed = if gust { 3 * PIXEL } else { 2 * PIXEL };
        // The light of summer rises; the snow falls a little faster than a petal.
        let fall = [PIXEL / 3, -PIXEL / 5, PIXEL / 3, PIXEL / 2][usize::from(season % 4)];
        let height = i32::from(SCREEN_HEIGHT);
        let from = if fall < 0 { height * 2 / 5 } else { 24 };
        let petal = Petal {
            x: 0,
            y: self.between(from * PIXEL, (from + height / 2) * PIXEL),
            speed_x: speed + self.between(0, PIXEL / 2),
            speed_y: fall + self.between(0, PIXEL / 8),
            age: 0,
            phase: self.between(0, TURN),
            spin: u16::try_from(self.between(4, 12)).unwrap_or(8),
            channel: 0,
            air: Some(season % 4),
        };
        self.items[slot] = Some(petal);
        self.live += 1;
        let kind = Some(Kind::Air(season % 4));
        self.gilding = 0;
        core::mem::replace(&mut self.kinds[0], kind) != kind
    }

    /// One tick: they move, and the old ones or those off the screen end.
    pub fn tick(&mut self) {
        if let Some((_, age)) = &mut self.sparkle {
            *age += 1;
            if *age >= SPARKLE {
                self.sparkle = None;
            }
        }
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
            let old = if petal.air.is_some() {
                petal.y < BELOW && petal.x >= BEHIND
            } else {
                petal.speed_x += WIND;
                petal.speed_y = (petal.speed_y + GRAVITY).min(FALL);
                petal.age >= LIFE
            };
            let gone =
                petal.x >= i32::from(SCREEN_WIDTH) * PIXEL || petal.y >= i32::from(SCREEN_HEIGHT) * PIXEL;
            if old || gone {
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

    /// True if there are no petals in flight, nor stars.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.live == 0 && self.sparkle.is_none()
    }

    /// The petals of channel `channel` at this moment, as the pieces of `chain` for field `parity`,
    /// from the top. Only the rows of the field are drawn, straight into the chain: through an
    /// image of both fields, copied into the chain one row in two, it took a fifth longer on the
    /// stock A1200.
    pub fn chain<const N: usize>(&self, channel: usize, origin: Origin, parity: u8, chain: &mut Chain<N>) {
        // The visible petals of the channel, from the top.
        let mut shown = [((0_i16, 0_i16), 0_usize); SHOWN];
        let mut count = 0;
        let mut show = |((x, y), frame)| {
            if x >= 0 && y >= FIRST_ROW && y + TALL <= SCREEN_HEIGHT {
                shown[count] = ((x, y), frame);
                count += 1;
            }
        };
        if let Some((centre, age)) = self.sparkle.filter(|_| channel == 0) {
            (0..STARS.len()).for_each(|at| show(star(centre, age, at)));
        }
        for petal in self.items.iter().flatten().filter(|petal| petal.channel == channel) {
            show(petal.look());
        }
        shown[..count].sort_unstable_by_key(|((_, y), _)| *y);
        // The pieces. The petals they have no room for leave the list.
        let mut pieces = [Piece::EMPTY; SHOWN];
        let mut used = 0_usize;
        let mut kept = 0;
        for at in 0..count {
            let petal = shown[at];
            let (x, y) = petal.0;
            match used.checked_sub(1).map(|last| &mut pieces[last]) {
                // Not far enough below the previous piece for a new one, after a blank line in
                // both fields: in it, if there is room.
                Some(piece) if y < piece.bottom + 4 => {
                    let (left, right) = (piece.left.min(x), piece.right.max(x + WIDE));
                    if right - left > WIDTH {
                        continue;
                    }
                    let bottom = piece.bottom.max(y + TALL);
                    *piece = Piece { left, right, bottom, end: kept + 1, ..*piece };
                }
                _ => {
                    pieces[used] =
                        Piece { left: x, right: x + WIDE, top: y, bottom: y + TALL, end: kept + 1 };
                    used += 1;
                }
            }
            shown[kept] = petal;
            kept += 1;
        }
        // From the top: where two petals overlap, the lower one is in front.
        let mut start = 0;
        for piece in &pieces[..used] {
            let petals = &shown[start..piece.end];
            start = piece.end;
            let height = usize::try_from(piece.bottom - piece.top).unwrap_or(0);
            let placement = Placement::of(origin, (piece.left, piece.top), 0..height, parity, false);
            let Some((line, rows)) =
                placement.and_then(|placement| Some((placement.line, chain.blank(&placement)?)))
            else {
                continue;
            };
            for &((x, y), frame) in petals {
                // The first row of the petal in this field, as in [`Placement::of`].
                let first = (y + 1 - i16::from(parity & 1)) >> 1;
                draw(
                    rows,
                    frame,
                    usize::try_from(x - piece.left).unwrap_or(0),
                    usize::try_from(first - line).unwrap_or(0),
                );
            }
        }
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

    /// The lines of a petal on the screen.
    const LINES: usize = ROWS * SCALE;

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
        let mut frames = [false; LITTLE + 1];
        let mut xs = Vec::new();
        for _ in 0..LIFE - 1 {
            petals.tick();
            let ((x, _), frame) = petals.items[0].unwrap().look();
            frames[frame] = true;
            xs.push(i32::from(x) - petals.items[0].unwrap().x / PIXEL);
        }
        assert_eq!(
            frames,
            [true; LITTLE + 1],
            "it spins through all the drawings, and at the end it is small"
        );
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
    fn a_new_season_leaves_no_petal_and_its_first_ones_take_their_colours() {
        let mut petals = Petals::NEW;
        petals.claim(Kind::Blossom(2));
        petals.spawn(0, centre());
        petals.sparkle(centre());
        petals.gild(AIR[0]);
        petals.clear();
        assert!(petals.is_empty() && petals.gilt().is_none());
        // The same kind, the rare one too, and what crosses the air.
        assert_eq!(petals.claim(Kind::Rare), (0, true));
        petals.clear();
        assert!(petals.cross(2, false));
        petals.clear();
        assert!(petals.cross(2, false));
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
    fn the_petals_in_flight_turn_to_gold_step_by_step_and_stay_gold_until_another_kind() {
        let pink = [[240, 100, 150], [255, 210, 225], [200, 40, 100]];
        let mut petals = Petals::NEW;
        petals.claim(Kind::Blossom(2));
        petals.spawn(0, centre());
        assert_eq!(petals.gilt(), None);
        petals.gild(pink);
        assert_eq!((petals.kind(0), petals.live()), (Some(Kind::Rare), 1), "they fly on");
        let first = petals.gilt().unwrap();
        assert!(first != pink && first != GOLD && first[0][2].abs_diff(pink[0][2]) < 12, "{first:?}");
        petals.gild(pink);
        let steps: Vec<_> = core::iter::from_fn(|| petals.gilt()).collect();
        assert_eq!((steps.len(), steps.last()), (usize::from(GILDING) - 1, Some(&GOLD)));
        assert!(steps.windows(2).all(|pair| pair[0][0][2] >= pair[1][0][2]), "never back");
        assert_eq!(petals.claim(Kind::Blossom(2)), (0, true), "the next group takes its colours");
        // With nothing in flight, the gold at once.
        petals.gild(pink);
        assert_eq!((petals.gilt(), petals.gilt()), (Some(GOLD), None));
        // A new kind while they turn: its colours stay.
        petals.claim(Kind::Frost);
        petals.spawn(0, centre());
        petals.gild(pink);
        petals.claim(Kind::Blossom(1));
        assert_eq!(petals.gilt(), None);
    }

    #[test]
    fn the_stars_of_a_birth_twinkle_in_one_piece_around_it_and_go() {
        let mut petals = Petals::NEW;
        petals.follow(centre());
        assert!(petals.is_empty(), "no stars to move");
        petals.sparkle((centre().0, centre().1 - CELL_HEIGHT));
        petals.follow(centre());
        assert_eq!(petals.sparkle, Some((centre(), 0)));
        let mut drawings = [false; FRAMES];
        for age in 0..SPARKLE {
            assert!(!petals.is_empty(), "{age}");
            let stars: Vec<_> = (0..STARS.len()).map(|at| star(centre(), age, at)).collect();
            let xs = stars.iter().map(|((x, _), _)| *x);
            assert!(xs.clone().max().unwrap() + WIDE - xs.min().unwrap() <= WIDTH, "in one sprite: {age}");
            for ((x, y), drawing) in stars {
                drawings[drawing] = true;
                assert!(
                    (x + 5 - centre().0).abs() <= FLOWER * 3 / 5
                        && (y + 5 - centre().1).abs() <= FLOWER * 3 / 5
                );
            }
            let mut chain = Chain::<1024>::EMPTY;
            petals.chain(0, Origin::PAL, 0, &mut chain);
            assert!(chain.words().len() > 8, "seen");
            petals.tick();
        }
        assert!(petals.is_empty());
        let stars = |at| (STAR..LEAF).contains(&at);
        assert!(drawings.iter().enumerate().all(|(at, seen)| *seen == stars(at)), "{drawings:?}");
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
                air: None,
            };
            petals.items[slot] = Some(petal);
        };
        place(&mut petals, 0, 200, 100);
        place(&mut petals, 1, 240, 104);
        place(&mut petals, 2, 200, 100 + TALL);
        place(&mut petals, 3, 600, 108);
        place(&mut petals, 4, 200, 400);
        let mut chain = Chain::<1024>::EMPTY;
        petals.chain(0, Origin::PAL, 0, &mut chain);
        let words = chain.words();
        // The first two in the same piece; the third touches the piece but fits; the fourth is
        // too far to the right and is not shown for now; the fifth has its own piece.
        // After the dummy row, the control words and the rows of one field: half of the lines.
        let piece = |at: usize, corner: (i16, i16), height: usize| {
            let placement = Placement::of(Origin::PAL, corner, 0..height, 0, false).unwrap();
            assert_eq!((words[at], words[at + 4]), placement.control);
            at + 8 + 8 * placement.count
        };
        let second = piece(8, (200, 100), 2 * LINES);
        assert_eq!(piece(second, (200, 400), LINES), words.len());
        assert!(words[16..24].iter().any(|word| *word != 0), "the drawing of the first petal");
        chain.begin();
        petals.chain(1, Origin::PAL, 0, &mut chain);
        assert_eq!(chain.words().len(), 8, "no petals on another channel");
    }

    #[test]
    fn a_drawing_goes_straight_to_planes_as_through_the_chunky() {
        use crate::sprites::{Chunky, Strip};
        // The chunky image has the rows of both fields, the same two by two.
        const HIGH: usize = 2 * ROWS;
        let mut random = 0x1234_5678_u32;
        for (frame, art) in ART.iter().enumerate() {
            for column in 0..=usize::try_from(WIDTH - WIDE).unwrap() {
                for line in [0, 3, ROWS + 2] {
                    // Under the drawing, pixels already there in the colours of a single sprite.
                    let mut chunky = Chunky::<64, { 2 * HIGH }>::EMPTY;
                    chunky.clear(2 * HIGH);
                    for pixel in chunky.lines.iter_mut().step_by(2).flatten() {
                        random ^= random << 13;
                        random ^= random >> 17;
                        random ^= random << 5;
                        *pixel = u8::try_from(random % 4).unwrap();
                    }
                    let field = |chunky: &Chunky<64, { 2 * HIGH }>| {
                        let mut strip = Strip::<4, { 2 * HIGH }>::EMPTY;
                        strip.convert(chunky);
                        let mut lines = [[[0; 4]; 2]; HIGH];
                        for (line, [low, high, ..]) in lines.iter_mut().zip(strip.lines.iter().step_by(2)) {
                            *line = [*low, *high];
                        }
                        lines
                    };
                    let mut lines = field(&chunky);
                    draw(&mut lines, frame, column, line);
                    chunky.art(art, column, 2 * line, SCALE);
                    assert_eq!(lines, field(&chunky), "drawing {frame} at {column}, {line}");
                }
            }
        }
    }

    /// The petals of channel `channel` as the pieces of a chain, made without the planes: through a
    /// chunky image of both fields, with the pieces found again for every petal.
    fn chunky_chain(petals: &Petals, channel: usize, parity: u8) -> Chain<1024> {
        use crate::sprites::{Chunky, Strip};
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
            pieces.push(((x, y), y + TALL, 1 << index));
        }
        let mut chunky = Chunky::<64, { MAX * LINES }>::EMPTY;
        chunky.clear(pieces.iter().map(|((_, top), bottom, _)| usize::try_from(bottom - top).unwrap()).sum());
        let mut segments = Vec::new();
        let mut start = 0;
        for ((left, top), bottom, members) in &pieces {
            for (_, ((x, y), frame)) in shown.iter().enumerate().filter(|(at, _)| members >> at & 1 == 1) {
                let line = start + usize::try_from(y - top).unwrap();
                chunky.art(ART[*frame], usize::try_from(x - left).unwrap(), line, SCALE);
            }
            let height = usize::try_from(bottom - top).unwrap();
            segments.push(((*left, *top), start..start + height));
            start += height;
        }
        let mut strip = Strip::<4, { MAX * LINES }>::EMPTY;
        strip.convert(&chunky);
        let mut chain = Chain::EMPTY;
        for (corner, lines) in segments {
            chain.segment(Origin::PAL, corner, &strip, lines, parity, 0, false);
        }
        chain
    }

    #[test]
    fn the_chain_is_the_one_made_through_the_chunky() {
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
            for parity in 0..2 {
                // What the chain held before does not show.
                let mut chain = Chain::<1024>::EMPTY;
                petals.chain(0, Origin::PAL, parity ^ 1, &mut chain);
                chain.begin();
                petals.chain(0, Origin::PAL, parity, &mut chain);
                assert_eq!(
                    chain.words(),
                    chunky_chain(&petals, 0, parity).words(),
                    "round {round}, {parity}"
                );
            }
            compared += 1;
        }
        assert!(compared > 200, "{compared}");
    }

    #[test]
    fn what_crosses_the_air_goes_from_edge_to_edge_or_ends_beside_the_ema() {
        for season in 0..4 {
            let mut petals = Petals::NEW;
            assert!(petals.cross(season, true), "new colours");
            assert!(!petals.cross(season, false));
            assert!(petals.quiet() && !petals.is_empty());
            let mut before = [None; MAX];
            let mut ticks = 0;
            while petals.live() > 0 {
                petals.tick();
                ticks += 1;
                for (petal, before) in petals.items.iter().zip(&mut before) {
                    if let Some(petal) = petal {
                        let ((x, y), frame) = petal.look();
                        assert!(frame < FRAMES);
                        assert!(
                            y + TALL < EMA.y || y > EMA.bottom() || x < EMA.x + 8,
                            "{season}: over the ema"
                        );
                        if let Some((was, high)) = before.replace((x, y)) {
                            assert!((x - was).abs() < 6 && (y - high).abs() < 4, "{season}: a jump");
                        }
                    }
                }
                assert!(ticks < 700, "it ends");
            }
        }
    }

    #[test]
    fn a_bloom_takes_what_was_crossing_the_air_along() {
        let mut petals = Petals::NEW;
        petals.cross(2, false);
        (0..60).for_each(|_| petals.tick());
        let at = petals.items[0].unwrap().look().0;
        assert_eq!(petals.claim(Kind::Blossom(1)), (0, true));
        assert_eq!((petals.live(), petals.items[0].unwrap().look().0), (1, at));
        assert!(!petals.quiet() && !petals.cross(2, true), "not while petals fly");
        (0..LIFE).for_each(|_| petals.tick());
        assert!(petals.is_empty() && petals.quiet());
    }
}
