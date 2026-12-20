//! The service ema: the debug tablet (ADR 0034). A washi tablet like the card of the question
//! before quitting, 192 × 136 below it, with the measures of [`crate::debug`] in EB Garamond:
//! page 1 with the few numbers that matter, big, page 2 with the detail.
//!
//! **Where.** At (432, 372), 4 pixels below the card of the question and aligned to its left
//! edge, on the column of the ema: it covers only painting, never the field nor the parts of the
//! ema that change, and the pair's sprites never pass there.
//!
//! **The colours.** The fixed colours 0–2, the same in every band and season: the full ink, the
//! ink at 2/3 and the washi paper, on planes 0 and 1 only. What goes past a limit is in the dark
//! ice, colour 23, the same in every season too ([`WARNING`]): planes 0, 1, 2 and 4. No horizontal
//! line is one row tall: every bar and rim has two rows or more and starts on an even one, so it
//! does not flicker when interlaced.
//!
//! **The words** are pre-rendered by `hirahira-assets` (`service.hhe`, [`Pieces`]): the game
//! carries neither the font nor a rasteriser. Here they are put together into an image of the
//! tablet, three planes ([`Image`]): page drawing, slots and the copy into the screen, without
//! system calls, tested on the Mac.
//!
//! **The cost.** Opening a page draws all of it and writes the six planes in each buffer, once.
//! Then, twice a second, only the slots whose values changed are drawn again and copied, in the
//! planes they use.

use crate::debug::{Mode, PARTS, Values};

/// The top left corner on the screen: on a word, on an even row.
pub const CORNER: (usize, usize) = (432, 372);
/// The width of the tablet, a multiple of 16.
pub const WIDTH: usize = 192;
/// The height, even.
pub const HEIGHT: usize = 136;
/// The words of a row.
pub const WORDS: usize = WIDTH / 16;
/// The screen colour of what goes past a limit: the dark ice of the frost.
pub const WARNING: u8 = 23;

/// The margin of the text from the edges, and the rim.
const LEFT: i32 = 10;
#[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation, reason = "192")]
const RIGHT: i32 = WIDTH as i32 - LEFT;
const RIM: i32 = 2;
/// The limit of a field, 20 ms, in tenths.
const BUDGET: u32 = 200;
/// The ms gauge of page 1 reaches 40 ms; the bar of page 2 at least as much.
const SCALE: u32 = 400;

/// The pieces of `service.hhe`, in the order of `hirahira_assets::amiga::service::pieces`.
pub mod piece {
    /// The figures 0–9 and the comma, at 38, 18, 16 and 14 px.
    pub const FIGURES_38: usize = 0;
    /// At 18 px.
    pub const FIGURES_18: usize = 11;
    /// At 16 px.
    pub const FIGURES_16: usize = 22;
    /// At 14 px.
    pub const FIGURES_14: usize = 33;
    /// The comma after the figures.
    pub const COMMA: usize = 10;
    /// The full stop and the slash at 14 px.
    pub const DOT: usize = 44;
    /// The slash.
    pub const SLASH: usize = 45;
    /// "fps" at 16 px, then the four moments.
    pub const FPS: usize = 46;
    /// "calma", "fioritura", "petali", "stagione".
    pub const MOMENTS: usize = 47;
    /// The labels at 14 px.
    pub const OF_50: usize = 51;
    /// "momento".
    pub const MOMENT: usize = 52;
    /// "ms per campo".
    pub const MS_PER_FIELD: usize = 53;
    /// "20".
    pub const TWENTY: usize = 54;
    /// " media".
    pub const AVERAGE: usize = 55;
    /// "peggiore ".
    pub const WORST: usize = 56;
    /// "campi saltati, ultimi 10 s".
    pub const SKIPPED: usize = 57;
    /// "costo per parte, ms".
    pub const COST: usize = 58;
    /// " su 20".
    pub const OF_20: usize = 59;
    /// "gioco", "disegno", "sprite", "colori", "suono", "altro".
    pub const PARTS: usize = 60;
    /// " · copie ".
    pub const COPIES: usize = 66;
    /// " · tardi ".
    pub const LATE: usize = 67;
    /// "petali in volo ".
    pub const IN_FLIGHT: usize = 68;
    /// "/16".
    pub const OF_16: usize = 69;
    /// "Paula ".
    pub const PAULA: usize = 70;
    /// "/4".
    pub const OF_4: usize = 71;
    /// "Chip libera ".
    pub const CHIP: usize = 72;
    /// " KB".
    pub const KB: usize = 73;
    /// "pila ".
    pub const STACK: usize = 74;
    /// " · ".
    pub const SEPARATOR: usize = 75;
    /// "Kick ".
    pub const KICK: usize = 76;
    /// "AROS".
    pub const AROS: usize = 77;
    /// "640×512i".
    pub const SCREEN: usize = 78;
    /// "68EC020", "68020", "68030", "68040", "68060".
    pub const CPUS: usize = 79;
    /// How many pieces.
    pub const COUNT: usize = 84;
}

/// How a piece is written: the roles of `service.hhe`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The full ink and the ink at 2/3.
    Ink,
    /// The ink at 2/3.
    Faded,
    /// The dark ice.
    Warning,
}

impl Role {
    const fn bit(self) -> u8 {
        match self {
            Self::Ink => 1,
            Self::Faded => 2,
            Self::Warning => 4,
        }
    }

    /// The masks of the role and the colour each writes.
    const fn masks(self) -> &'static [Colour] {
        match self {
            Self::Ink => &[Colour::Ink, Colour::Faded],
            Self::Faded => &[Colour::Faded],
            Self::Warning => &[Colour::Warning],
        }
    }

    /// The ink, or the warning if `over`.
    const fn ink(over: bool) -> Self {
        if over { Self::Warning } else { Self::Ink }
    }
}

/// The colours of the tablet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    /// Colour 0.
    Ink,
    /// Colour 1.
    Faded,
    /// Colour 2.
    Paper,
    /// Colour [`WARNING`].
    Warning,
}

/// A piece of `service.hhe`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Glyph<'a> {
    roles: u8,
    /// The advance, in sixteenths of a pixel.
    advance: i32,
    left: i32,
    top: i32,
    words: usize,
    rows: usize,
    text: &'a [u8],
    masks: &'a [u8],
}

/// The pieces of `service.hhe`: where each one is in the file.
#[derive(Clone, Copy, Debug)]
pub struct Pieces<'a> {
    file: &'a [u8],
    at: [u32; piece::COUNT],
}

fn word(file: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*file.get(at)?, *file.get(at + 1)?]))
}

impl<'a> Pieces<'a> {
    /// The pieces of a version 1 file with [`piece::COUNT`] of them, if it is one.
    #[must_use]
    pub fn parse(file: &'a [u8]) -> Option<Self> {
        if file.get(..4)? != b"HHSE" || word(file, 4)? != 1 || usize::from(word(file, 6)?) != piece::COUNT {
            return None;
        }
        let mut pieces = Self { file, at: [0; piece::COUNT] };
        let mut at = 8;
        for index in 0..piece::COUNT {
            pieces.at[index] = u32::try_from(at).ok()?;
            let glyph = pieces.glyph(index)?;
            let masks =
                (0..3).filter(|bit| glyph.roles >> bit & 1 == 1).count() + usize::from(glyph.roles & 1);
            at =
                glyph.masks.as_ptr() as usize - file.as_ptr() as usize + masks * glyph.words * glyph.rows * 2;
        }
        (at == file.len()).then_some(pieces)
    }

    fn glyph(&self, index: usize) -> Option<Glyph<'a>> {
        let file = self.file;
        let at = *self.at.get(index)? as usize;
        let number = |offset: usize| word(file, at + offset);
        let length = usize::from(*file.get(at + 12)?);
        let text = file.get(at + 13..at + 13 + length)?;
        let start = (at + 13 + length).next_multiple_of(2);
        Some(Glyph {
            roles: *file.get(at + 1)?,
            advance: i32::from(number(2)?),
            left: i32::from(number(4)?.cast_signed()),
            top: i32::from(number(6)?.cast_signed()),
            words: usize::from(number(8)?),
            rows: usize::from(number(10)?),
            text,
            masks: file.get(start..)?,
        })
    }

    /// The advance of piece `index`, in sixteenths of a pixel.
    fn advance(&self, index: usize) -> i32 {
        self.glyph(index).map_or(0, |glyph| glyph.advance)
    }
}

/// A rectangle of the tablet, from `x0, y0` included to `x1, y1` excluded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl Rect {
    #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation, reason = "the tablet")]
    const ALL: Self = Self { x0: 0, y0: 0, x1: WIDTH as i32, y1: HEIGHT as i32 };

    const fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        Self { x0, y0, x1, y1 }
    }

    const fn meets(&self, other: &Self) -> bool {
        self.x0 < other.x1 && other.x0 < self.x1 && self.y0 < other.y1 && other.y0 < self.y1
    }

    /// The bits of word `word` of a row inside the rectangle.
    fn bits(&self, word: usize) -> u16 {
        #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation, reason = "12 words")]
        let first = 16 * word as i32;
        let (from, to) = ((self.x0 - first).clamp(0, 16), (self.x1 - first).clamp(0, 16));
        if from >= to {
            return 0;
        }
        let ones = |count: i32| if count >= 16 { u16::MAX } else { !(u16::MAX >> count) };
        ones(to) & !ones(from)
    }

    /// The words the rectangle touches.
    #[allow(clippy::cast_sign_loss, reason = "clamped")]
    fn words(&self) -> core::ops::Range<usize> {
        (self.x0.max(0) as usize / 16)..((self.x1.max(0) as usize).div_ceil(16)).min(WORDS)
    }

    #[allow(clippy::cast_sign_loss, reason = "clamped")]
    fn rows(&self) -> core::ops::Range<usize> {
        (self.y0.max(0) as usize).min(HEIGHT)..(self.y1.max(0) as usize).min(HEIGHT)
    }
}

/// The tablet in three planes: planes 0 and 1 of the screen, and the warning, which goes into
/// planes 2 and 4. Paper is plane 1 alone.
#[derive(Clone, Copy, Debug)]
pub struct Image {
    /// The planes, row by row.
    pub planes: [[[u16; WORDS]; HEIGHT]; 3],
    /// Where drawing is allowed.
    clip: Rect,
    /// The warning colour was written.
    warned: bool,
}

impl Image {
    /// All paper.
    pub const PAPER: Self = Self {
        planes: [[[0; WORDS]; HEIGHT], [[u16::MAX; WORDS]; HEIGHT], [[0; WORDS]; HEIGHT]],
        clip: Rect::ALL,
        warned: false,
    };

    /// The colour of pixel (x, y), for the tests and the previews.
    #[must_use]
    pub fn colour(&self, x: usize, y: usize) -> Colour {
        let bit = |plane: usize| self.planes[plane][y][x / 16] >> (15 - x % 16) & 1 == 1;
        match (bit(0), bit(1), bit(2)) {
            (false, false, _) => Colour::Ink,
            (true, false, _) => Colour::Faded,
            (false, true, _) => Colour::Paper,
            (true, true, _) => Colour::Warning,
        }
    }

    /// Colour `colour` on the bits `bits` of word `word` of row `y`, inside the clip.
    fn put(&mut self, y: i32, word: usize, bits: u16, colour: Colour) {
        if y < self.clip.y0 || y >= self.clip.y1 || word >= WORDS {
            return;
        }
        let bits = bits & self.clip.bits(word);
        #[allow(clippy::cast_sign_loss, reason = "inside the clip")]
        let y = y as usize;
        let [zero, one, warning] = &mut self.planes;
        let (zero, one, warning) = (&mut zero[y][word], &mut one[y][word], &mut warning[y][word]);
        let (set_zero, set_one) = match colour {
            Colour::Ink => (false, false),
            Colour::Faded => (true, false),
            Colour::Paper => (false, true),
            Colour::Warning => (true, true),
        };
        *zero = if set_zero { *zero | bits } else { *zero & !bits };
        *one = if set_one { *one | bits } else { *one & !bits };
        if colour == Colour::Warning {
            *warning |= bits;
            self.warned |= bits != 0;
        } else {
            *warning &= !bits;
        }
    }

    /// A rectangle in `colour`, every other column from its left if `striped`.
    fn rect(&mut self, rect: Rect, colour: Colour, striped: bool) {
        let rect = Rect::new(rect.x0.max(0), rect.y0, rect.x1, rect.y1);
        if rect.x0 >= rect.x1 {
            return;
        }
        // The columns of the same parity as the left edge.
        let pattern = if rect.x0 % 2 == 0 { 0xAAAA } else { 0x5555 };
        for y in rect.y0..rect.y1 {
            for word in rect.words() {
                let bits = rect.bits(word) & if striped { pattern } else { u16::MAX };
                self.put(y, word, bits, colour);
            }
        }
    }

    /// Piece `index` in role `role` with its pen at `x` on the baseline `baseline`.
    #[allow(
        clippy::cast_sign_loss,
        clippy::cast_possible_wrap,
        clippy::cast_possible_truncation,
        reason = "small"
    )]
    fn piece(&mut self, pieces: &Pieces, index: usize, role: Role, x: i32, baseline: i32) {
        let Some(glyph) = pieces.glyph(index) else { return };
        if glyph.roles & role.bit() == 0 {
            return;
        }
        let size = glyph.words * glyph.rows * 2;
        let mut first = 0;
        for bit in [Role::Ink, Role::Faded, Role::Warning] {
            if bit == role {
                break;
            }
            if glyph.roles & bit.bit() != 0 {
                first += bit.masks().len();
            }
        }
        let (left, top) = (x + glyph.left, baseline + glyph.top);
        if left < 0 {
            return;
        }
        let (start, shift) = ((left / 16) as usize, (left % 16) as u32);
        for (index, &colour) in role.masks().iter().enumerate() {
            let mask = &glyph.masks[(first + index) * size..];
            for row in 0..glyph.rows {
                for column in 0..glyph.words {
                    let bits = word(mask, 2 * (row * glyph.words + column)).unwrap_or(0);
                    if bits == 0 {
                        continue;
                    }
                    let y = top + row as i32;
                    self.put(y, start + column, bits >> shift, colour);
                    if shift > 0 {
                        self.put(y, start + column + 1, bits << (16 - shift), colour);
                    }
                }
            }
        }
    }
}

/// Up to twelve pieces on a line, each with its role.
#[derive(Clone, Copy, Debug)]
struct Run {
    pieces: [(u8, Role); 12],
    len: usize,
}

impl Run {
    const EMPTY: Self = Self { pieces: [(0, Role::Ink); 12], len: 0 };

    #[allow(clippy::cast_possible_truncation, reason = "fewer than 256 pieces")]
    fn with(mut self, index: usize, role: Role) -> Self {
        if let Some(slot) = self.pieces.get_mut(self.len) {
            *slot = (index as u8, role);
            self.len += 1;
        }
        self
    }

    /// `value` in the figures from `figures`, as tenths with a comma if `tenths`; up to 9999.
    fn number(mut self, figures: usize, value: u32, tenths: bool, role: Role) -> Self {
        let value = value.min(if tenths { 99_999 } else { 9_999 });
        let mut digits = [0_u8; 5];
        let mut count = 0;
        let mut rest = value;
        while count == 0 || rest > 0 || (tenths && count < 2) {
            digits[count] = u8::try_from(rest % 10).unwrap_or(0);
            rest /= 10;
            count += 1;
        }
        for at in (0..count).rev() {
            self = self.with(figures + usize::from(digits[at]), role);
            if tenths && at == 1 {
                self = self.with(figures + piece::COMMA, role);
            }
        }
        self
    }

    fn width(&self, pieces: &Pieces) -> i32 {
        self.pieces[..self.len].iter().map(|&(index, _)| pieces.advance(usize::from(index))).sum()
    }
}

/// Where a run is put: its pen starts at x, ends at x, or is centred on x.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Anchor {
    Left,
    Right,
    Centre,
}

/// The fills of the parts, told apart without colour: full ink, ink stripes, ink at 2/3, stripes
/// at 2/3, outline. The stripes are vertical: the same in both fields.
const FILLS: [(Colour, bool); 4] =
    [(Colour::Ink, false), (Colour::Ink, true), (Colour::Faded, false), (Colour::Faded, true)];

/// The machine, for the quiet line of page 2.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Machine {
    /// The processor: 0 for the 68EC020, then 68020, 68030, 68040, 68060.
    pub cpu: u8,
    /// The digits of the Kickstart's version, as 3, 1, 4 for 3.1.4; empty with AROS.
    pub rom: &'static [u8],
}

impl Machine {
    /// From exec's `AttnFlags` and version, and whether the ROM is AROS. The 68020 of an A1200
    /// is the 68EC020: `AttnFlags` does not tell them apart.
    #[must_use]
    pub const fn new(attention: u16, version: u16, aros: bool) -> Self {
        let cpu = if attention & 0x80 != 0 {
            4
        } else if attention & 0x08 != 0 {
            3
        } else if attention & 0x04 != 0 {
            2
        } else {
            0
        };
        let rom: &'static [u8] = match (aros, version) {
            (true, _) => &[],
            (false, 0..=39) => &[3, 0],
            (false, 40..=45) => &[3, 1],
            (false, 46) => &[3, 1, 4],
            (false, _) => &[3, 2],
        };
        Self { cpu, rom }
    }
}

/// The slots of a page: rectangles drawn again when their values change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Fps,
    Moment,
    Gauge,
    Times,
    Skipped,
    Total,
    Bar,
    Legend,
    Sprites,
    Flight,
    Memory,
}

const FIRST: [(Slot, Rect); 5] = [
    (Slot::Fps, Rect::new(6, 14, 46, 46)),
    (Slot::Moment, Rect::new(104, 12, 186, 35)),
    (Slot::Gauge, Rect::new(8, 66, 186, 88)),
    (Slot::Times, Rect::new(8, 96, 186, 119)),
    (Slot::Skipped, Rect::new(144, 113, 186, 133)),
];

const SECOND: [(Slot, Rect); 6] = [
    (Slot::Total, Rect::new(112, 3, 186, 21)),
    (Slot::Bar, Rect::new(8, 17, 186, 35)),
    (Slot::Legend, Rect::new(56, 36, 186, 78)),
    (Slot::Sprites, Rect::new(44, 76, 186, 95)),
    (Slot::Flight, Rect::new(8, 90, 186, 108)),
    (Slot::Memory, Rect::new(8, 104, 186, 122)),
];

/// The slots of a page.
const fn slots(page: Mode) -> &'static [(Slot, Rect)] {
    match page {
        Mode::Off => &[],
        Mode::First => &FIRST,
        Mode::Second => &SECOND,
    }
}

/// What slot `slot` shows: drawn again when it changes.
fn key(slot: Slot, values: &Values) -> [u32; PARTS + 1] {
    let mut key = [0; PARTS + 1];
    let parts = |key: &mut [u32; PARTS + 1]| {
        key[..PARTS].copy_from_slice(&values.parts);
        key[PARTS] = values.average;
    };
    match slot {
        Slot::Fps => key[0] = values.fps,
        Slot::Moment => key[0] = values.moment as u32,
        Slot::Gauge | Slot::Times => key[..2].copy_from_slice(&[values.average, values.worst]),
        Slot::Skipped => key[0] = values.skipped,
        Slot::Total => key[0] = values.average,
        Slot::Bar | Slot::Legend => parts(&mut key),
        Slot::Sprites => key[..2].copy_from_slice(&[values.copies, values.late]),
        Slot::Flight => key[..2].copy_from_slice(&[values.petals, values.voices]),
        Slot::Memory => key[..2].copy_from_slice(&[values.chip, (values.stack + 5) / 10]),
    }
    key
}

/// A page drawn into an image, with a clip.
struct Painter<'a, 'b> {
    image: &'a mut Image,
    pieces: &'a Pieces<'b>,
}

impl Painter<'_, '_> {
    /// Run `run` at `x` on `baseline`, if it may meet the clip.
    fn run(&mut self, run: Run, x: i32, baseline: i32, anchor: Anchor) {
        let width = run.width(self.pieces);
        let mut pen = 16 * x
            - match anchor {
                Anchor::Left => 0,
                Anchor::Right => width,
                Anchor::Centre => width / 2,
            };
        let reach = Rect::new(pen / 16 - 4, baseline - 40, (pen + width) / 16 + 4, baseline + 12);
        if !reach.meets(&self.image.clip) {
            return;
        }
        for &(index, role) in &run.pieces[..run.len] {
            let index = usize::from(index);
            self.image.piece(self.pieces, index, role, (pen + 8) / 16, baseline);
            pen += self.pieces.advance(index);
        }
    }

    fn rect(&mut self, rect: Rect, colour: Colour) {
        self.image.rect(rect, colour, false);
    }

    /// The fill of part `kind`, [`FILLS`] or the outline.
    fn fill(&mut self, kind: usize, rect: Rect) {
        if rect.x1 <= rect.x0 {
            return;
        }
        if let Some(&(colour, striped)) = FILLS.get(kind) {
            self.image.rect(rect, colour, striped);
            if striped {
                self.rect(Rect::new(rect.x1 - 1, rect.y0, rect.x1, rect.y1), colour);
            }
        } else if rect.x1 - rect.x0 >= 5 {
            self.frame(rect, Colour::Ink, 2);
        } else {
            self.rect(rect, Colour::Ink);
        }
    }

    fn frame(&mut self, rect: Rect, colour: Colour, thick: i32) {
        let Rect { x0, y0, x1, y1 } = rect;
        self.rect(Rect::new(x0, y0, x1, y0 + thick), colour);
        self.rect(Rect::new(x0, y1 - thick, x1, y1), colour);
        self.rect(Rect::new(x0, y0, x0 + thick, y1), colour);
        self.rect(Rect::new(x1 - thick, y0, x1, y1), colour);
    }

    /// The pen after `figures` digits of a size.
    fn figures(&self, figures: usize, count: i32) -> i32 {
        count * self.pieces.advance(figures)
    }

    fn first(&mut self, values: &Values) {
        let digits = self.figures(piece::FIGURES_38, 2);
        let number_end = LEFT - 1 + digits / 16;
        let label = number_end + 5;
        let fps = Run::EMPTY.number(piece::FIGURES_38, values.fps, false, Role::ink(values.fps < 50));
        self.run(fps, number_end, 42, Anchor::Right);
        self.run(Run::EMPTY.with(piece::FPS, Role::Ink), label, 27, Anchor::Left);
        self.run(Run::EMPTY.with(piece::OF_50, Role::Faded), label, 42, Anchor::Left);
        let moment = piece::MOMENTS + values.moment as usize;
        self.run(Run::EMPTY.with(moment, Role::Ink), RIGHT, 27, Anchor::Right);
        self.run(Run::EMPTY.with(piece::MOMENT, Role::Faded), RIGHT, 42, Anchor::Right);
        self.run(Run::EMPTY.with(piece::MS_PER_FIELD, Role::Faded), LEFT, 64, Anchor::Left);
        let limit = self.gauge(LEFT, RIGHT - 6, 72, values);
        self.run(Run::EMPTY.with(piece::TWENTY, Role::Faded), limit, 97, Anchor::Centre);
        let average =
            Run::EMPTY.number(piece::FIGURES_18, values.average, true, Role::ink(values.average > BUDGET));
        self.run(average.with(piece::AVERAGE, Role::Faded), LEFT, 112, Anchor::Left);
        let worst = Run::EMPTY.with(piece::WORST, Role::Faded);
        self.run(worst.number(piece::FIGURES_16, values.worst, true, Role::Ink), RIGHT, 112, Anchor::Right);
        self.run(Run::EMPTY.with(piece::SKIPPED, Role::Faded), LEFT, 127, Anchor::Left);
        self.run(
            Run::EMPTY.number(piece::FIGURES_16, values.skipped, false, Role::Ink),
            RIGHT,
            127,
            Anchor::Right,
        );
    }

    /// The ms gauge, from 0 to 40: the average as the bar, the worst as a tick as tall as the bar,
    /// the limit of 20 ms as the tallest notch. Its x.
    fn gauge(&mut self, x0: i32, x1: i32, y: i32, values: &Values) -> i32 {
        #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation, reason = "within 40 ms")]
        let at = |value: u32| {
            x0 + ((value.min(SCALE) * (x1 - x0).cast_unsigned() + SCALE / 2) / SCALE).cast_signed()
        };
        let (average, limit) = (at(values.average), at(BUDGET));
        self.rect(Rect::new(x0, y + 4, x1, y + 6), Colour::Faded);
        self.rect(Rect::new(x0, y, average.min(limit), y + 10), Colour::Ink);
        if average > limit {
            // Beyond the limit, after a hair of paper.
            self.rect(Rect::new(limit + 2, y, average, y + 10), Colour::Warning);
        }
        self.rect(Rect::new(limit - 1, y - 5, limit + 1, y + 15), Colour::Ink);
        let worst = at(values.worst).clamp(x0 + 1, x1 - 1);
        let colour = if values.worst > BUDGET { Colour::Warning } else { Colour::Faded };
        self.rect(Rect::new(worst - 1, y, worst + 1, y + 10), colour);
        if values.worst > SCALE {
            // Off the scale: a small chevron.
            for step in 0..5 {
                let x = x1 + 2 + step / 2;
                self.rect(Rect::new(x, y + step, x + 1, y + step + 1), Colour::Warning);
                self.rect(Rect::new(x, y + 9 - step, x + 1, y + 10 - step), Colour::Warning);
            }
        }
        limit
    }

    #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation, reason = "small numbers")]
    fn second(&mut self, values: &Values, machine: Machine) {
        let over = values.average > BUDGET;
        self.run(Run::EMPTY.with(piece::COST, Role::Faded), LEFT, 15, Anchor::Left);
        let total = Run::EMPTY.number(piece::FIGURES_14, values.average, true, Role::ink(over));
        self.run(total.with(piece::OF_20, Role::Faded), RIGHT, 15, Anchor::Right);
        // The stacked bar, on 40 ms or the total if more; the limit is the notch.
        let y = 21;
        let scale = values.average.max(SCALE);
        let at = |value: u32| LEFT + ((value * (RIGHT - LEFT) as u32 + scale / 2) / scale) as i32;
        let mut sum = 0;
        for (kind, part) in values.parts.iter().enumerate() {
            let a = at(sum);
            sum += part;
            let b = at(sum);
            self.fill(kind, Rect::new(a, y, if b - a >= 3 { b - 1 } else { b }, y + 10));
        }
        if values.other() > 0 {
            // "Altro": the time no part claims.
            self.rect(Rect::new(at(sum), y + 4, at(sum + values.other()), y + 6), Colour::Faded);
        }
        let limit = at(BUDGET);
        let notch = if over { Colour::Warning } else { Colour::Ink };
        self.rect(Rect::new(limit - 1, y - 3, limit + 1, y + 13), notch);
        let column = (RIGHT - LEFT - 12) / 2;
        for row in 0..=PARTS {
            let x = LEFT + (row / 3) as i32 * (column + 12);
            let baseline = 47 + (row % 3) as i32 * 13;
            if row < PARTS {
                self.fill(row, Rect::new(x, baseline - 8, x + 8, baseline));
            } else {
                self.rect(Rect::new(x, baseline - 5, x + 8, baseline - 3), Colour::Faded);
            }
            self.run(Run::EMPTY.with(piece::PARTS + row, Role::Faded), x + 12, baseline, Anchor::Left);
            let value = values.parts.get(row).copied().unwrap_or_else(|| values.other());
            self.run(
                Run::EMPTY.number(piece::FIGURES_14, value, true, Role::Ink),
                x + column,
                baseline,
                Anchor::Right,
            );
        }
        self.run(Run::EMPTY.with(piece::PARTS + 2, Role::Faded), LEFT, 88, Anchor::Left);
        let channels =
            Run::EMPTY.number(piece::FIGURES_14, 6, false, Role::Ink).with(piece::SLASH, Role::Ink);
        let channels =
            channels.number(piece::FIGURES_14, 8, false, Role::Ink).with(piece::COPIES, Role::Faded);
        let copies = channels
            .number(piece::FIGURES_14, values.copies, false, Role::Ink)
            .with(piece::LATE, Role::Faded);
        let late = copies.number(piece::FIGURES_14, values.late, false, Role::ink(values.late > 0));
        self.run(late, RIGHT, 88, Anchor::Right);
        let flight = Run::EMPTY.with(piece::IN_FLIGHT, Role::Faded);
        let flight =
            flight.number(piece::FIGURES_14, values.petals, false, Role::Ink).with(piece::OF_16, Role::Faded);
        self.run(flight, LEFT, 102, Anchor::Left);
        let voices = Run::EMPTY.with(piece::PAULA, Role::Faded);
        let voices =
            voices.number(piece::FIGURES_14, values.voices, false, Role::Ink).with(piece::OF_4, Role::Faded);
        self.run(voices, RIGHT, 102, Anchor::Right);
        let chip = Run::EMPTY.with(piece::CHIP, Role::Faded);
        let chip = chip.number(piece::FIGURES_14, values.chip, false, Role::Ink).with(piece::KB, Role::Faded);
        self.run(chip, LEFT, 116, Anchor::Left);
        let stack = Run::EMPTY.with(piece::STACK, Role::Faded);
        let stack = stack.number(piece::FIGURES_14, (values.stack + 5) / 10, false, Role::Ink);
        self.run(stack.with(piece::OF_16, Role::Faded), RIGHT, 116, Anchor::Right);
        let line = Run::EMPTY
            .with(piece::CPUS + usize::from(machine.cpu % 5), Role::Faded)
            .with(piece::SEPARATOR, Role::Faded);
        let mut line = line.with(if machine.rom.is_empty() { piece::AROS } else { piece::KICK }, Role::Faded);
        for (at, &digit) in machine.rom.iter().enumerate() {
            if at > 0 {
                line = line.with(piece::DOT, Role::Faded);
            }
            line = line.with(piece::FIGURES_14 + usize::from(digit % 10), Role::Faded);
        }
        let line = line.with(piece::SEPARATOR, Role::Faded).with(piece::SCREEN, Role::Faded);
        self.run(line, WIDTH as i32 / 2, 130, Anchor::Centre);
    }
}

/// Draws `page` with `values` into `image`, inside `clip`, on paper with the rim.
fn draw(image: &mut Image, pieces: &Pieces, page: Mode, values: &Values, machine: Machine, clip: Rect) {
    image.clip = clip;
    image.rect(clip, Colour::Paper, false);
    let mut painter = Painter { image, pieces };
    #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation, reason = "the tablet")]
    painter.frame(Rect::new(0, 0, WIDTH as i32, HEIGHT as i32), Colour::Faded, RIM);
    match page {
        Mode::Off => {}
        Mode::First => painter.first(values),
        Mode::Second => painter.second(values, machine),
    }
    image.clip = Rect::ALL;
}

/// What a buffer has to take from the image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Stale {
    /// All of it, in all six planes.
    whole: bool,
    /// The slots, one bit each.
    slots: u16,
    /// The slots with the warning colour in the buffer.
    warned: u16,
}

/// The service ema: the page shown, its image and what each buffer still has to take from it.
/// All zeros is a closed tablet: the game clears its memory and never builds one on the stack.
#[derive(Clone, Copy, Debug)]
pub struct Tablet {
    /// The image of the page.
    pub image: Image,
    page: Mode,
    values: Values,
    /// The slots with the warning colour in the image.
    warned: u16,
    stale: [Stale; 2],
}

/// What [`Tablet::copy`] writes: the plane, the row and the first word in the tablet, and the
/// words.
pub type Write<'a> = (usize, usize, usize, &'a [u16]);

/// Zeros, for planes 3 and 5.
const ZEROS: [u16; WORDS] = [0; WORDS];

impl Tablet {
    /// Without a page.
    pub const NEW: Self = Self {
        image: Image::PAPER,
        page: Mode::Off,
        values: Values::NEW,
        warned: 0,
        stale: [Stale::NONE; 2],
    };

    /// Opens `page` with `values`: the whole image, for both buffers.
    pub fn open(&mut self, pieces: &Pieces, page: Mode, values: &Values, machine: Machine) {
        self.page = page;
        self.values = *values;
        self.warned = 0;
        draw(&mut self.image, pieces, page, values, machine, Rect::ALL);
        for (bit, (_, rect)) in slots(page).iter().enumerate() {
            if self.has_warning(*rect) {
                self.warned |= 1 << bit;
            }
        }
        self.stale = [Stale { whole: true, slots: 0, warned: 0 }; 2];
    }

    /// The new values: the slots that change are drawn again, for both buffers.
    pub fn update(&mut self, pieces: &Pieces, values: &Values, machine: Machine) {
        for (bit, &(slot, rect)) in slots(self.page).iter().enumerate() {
            if key(slot, values) == key(slot, &self.values) {
                continue;
            }
            self.image.warned = false;
            draw(&mut self.image, pieces, self.page, values, machine, rect);
            let warned = if self.image.warned { 1 << bit } else { 0 };
            self.warned = self.warned & !(1 << bit) | warned;
            for stale in &mut self.stale {
                stale.slots |= 1 << bit;
            }
        }
        self.values = *values;
    }

    /// True if a page is open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.page != Mode::Off
    }

    /// Closes the tablet: nothing more to copy. The painting under it is the game's to put back.
    pub fn close(&mut self) {
        self.page = Mode::Off;
        self.stale = [Stale::NONE; 2];
    }

    /// Buffer `buffer` has been painted over: it takes the whole page again, if one is open.
    pub fn repaint(&mut self, buffer: usize) {
        if self.page != Mode::Off {
            self.stale[buffer & 1] = Stale { whole: true, slots: 0, warned: 0 };
        }
    }

    fn has_warning(&self, rect: Rect) -> bool {
        rect.rows().any(|y| rect.words().any(|word| self.image.planes[2][y][word] != 0))
    }

    /// True if buffer `buffer` has something to take.
    #[must_use]
    pub fn stale(&self, buffer: usize) -> bool {
        let stale = self.stale[buffer & 1];
        stale.whole || stale.slots != 0
    }

    /// Writes into buffer `buffer` what it does not have yet, with `write`: the screen plane, the
    /// row and the first word in the tablet, and the words. Planes 0 and 1, and 2 and 4 where the
    /// warning colour is or was; all six when the page opens.
    pub fn copy(&mut self, buffer: usize, mut write: impl FnMut(Write)) {
        let stale = &mut self.stale[buffer & 1];
        let planes = &self.image.planes;
        if stale.whole {
            for y in 0..HEIGHT {
                for (plane, words) in
                    [&planes[0][y], &planes[1][y], &planes[2][y], &ZEROS, &planes[2][y], &ZEROS]
                        .into_iter()
                        .enumerate()
                {
                    write((plane, y, 0, words));
                }
            }
            *stale = Stale { whole: false, slots: 0, warned: self.warned };
            return;
        }
        for (bit, (_, rect)) in slots(self.page).iter().enumerate() {
            let mask = 1 << bit;
            if stale.slots & mask == 0 {
                continue;
            }
            let words = rect.words();
            let warning = (stale.warned | self.warned) & mask != 0;
            for y in rect.rows() {
                write((0, y, words.start, &planes[0][y][words.clone()]));
                write((1, y, words.start, &planes[1][y][words.clone()]));
                if warning {
                    write((2, y, words.start, &planes[2][y][words.clone()]));
                    write((4, y, words.start, &planes[2][y][words.clone()]));
                }
            }
        }
        stale.slots = 0;
        stale.warned = self.warned;
    }
}

impl Stale {
    const NONE: Self = Self { whole: false, slots: 0, warned: 0 };
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "the tablet"
)]
mod tests {
    use super::*;
    use crate::debug::Moment;

    const FILE: &[u8] = include_bytes!("../../../assets/build/amiga/service.hhe");

    /// The texts of the pieces, as `hirahira_assets` writes them.
    const TEXTS: [&str; piece::COUNT - piece::FPS] = [
        "fps",
        "calma",
        "fioritura",
        "petali",
        "stagione",
        "su 50",
        "momento",
        "ms per campo",
        "20",
        " media",
        "peggiore ",
        "campi saltati, ultimi 10 s",
        "costo per parte, ms",
        " su 20",
        "gioco",
        "disegno",
        "sprite",
        "colori",
        "suono",
        "altro",
        " · copie ",
        " · tardi ",
        "petali in volo ",
        "/16",
        "Paula ",
        "/4",
        "Chip libera ",
        " KB",
        "pila ",
        " · ",
        "Kick ",
        "AROS",
        "640×512i",
        "68EC020",
        "68020",
        "68030",
        "68040",
        "68060",
    ];

    fn pieces() -> Pieces<'static> {
        Pieces::parse(FILE).expect("service.hhe")
    }

    /// The stock A1200 with Kickstart 3.1 in the calm, and at the season change.
    pub const CALM: Values = Values {
        fps: 42,
        moment: Moment::Calm,
        average: 118,
        worst: 306,
        skipped: 79,
        parts: [26, 45, 31, 4, 6],
        copies: 7,
        late: 0,
        petals: 3,
        voices: 3,
        chip: 330,
        stack: 118,
    };
    pub const CHANGE: Values = Values {
        fps: 12,
        moment: Moment::Change,
        average: 823,
        worst: 1063,
        skipped: 381,
        parts: [35, 95, 29, 318, 4],
        copies: 4,
        late: 2,
        petals: 0,
        voices: 2,
        chip: 330,
        stack: 118,
    };
    const STOCK: Machine = Machine::new(0x02, 40, false);

    fn page(page: Mode, values: &Values) -> Tablet {
        let mut tablet = Tablet::NEW;
        tablet.open(&pieces(), page, values, STOCK);
        tablet
    }

    #[test]
    fn the_pieces_are_those_of_the_assets_in_order() {
        let pieces = pieces();
        for (index, text) in TEXTS.iter().enumerate() {
            let glyph = pieces.glyph(piece::FPS + index).unwrap();
            assert_eq!(glyph.text, text.as_bytes(), "{index}");
        }
        for (base, size) in [(piece::FIGURES_38, 38), (piece::FIGURES_18, 18), (piece::FIGURES_14, 14)] {
            assert_eq!(pieces.glyph(base + 7).unwrap().text, b"7");
            assert_eq!(pieces.glyph(base + piece::COMMA).unwrap().text, b",");
            assert_eq!(pieces.advance(base), pieces.advance(base + 1), "tabular figures at {size}");
        }
        assert_eq!(pieces.glyph(piece::DOT).unwrap().text, b".");
        assert_eq!(pieces.glyph(piece::SLASH).unwrap().text, b"/");
        assert!(pieces.glyph(piece::COUNT).is_none());
        assert!(Pieces::parse(&FILE[..FILE.len() - 2]).is_none(), "cut short");
        assert!(Pieces::parse(b"HHSE\0\x02\0\x54").is_none(), "another version");
        assert!(Pieces::parse(b"HHPL").is_none());
    }

    #[test]
    fn the_tablet_sits_below_the_card_on_painting_only() {
        use crate::look::layout::{EMA, SCREEN_HEIGHT, SCREEN_WIDTH, SILK};
        const { assert!(CORNER.0 % 16 == 0 && WIDTH % 16 == 0 && CORNER.1 % 2 == 0 && HEIGHT % 2 == 0) };
        let (x, y) = (i16::try_from(CORNER.0).unwrap(), i16::try_from(CORNER.1).unwrap());
        let (width, height) = (i16::try_from(WIDTH).unwrap(), i16::try_from(HEIGHT).unwrap());
        assert!(x >= SILK.right() && y >= EMA.bottom());
        assert!(x + width <= SCREEN_WIDTH && y + height <= SCREEN_HEIGHT);
        assert_eq!(CORNER.0, crate::question::CORNER.0, "aligned with the card's left edge");
        assert_eq!(CORNER.1, crate::question::CORNER.1 + crate::question::HEIGHT + 4, "4 pixels below it");
    }

    /// The colours of the image in rectangle `rect`.
    fn colours(image: &Image, rect: Rect) -> Vec<Colour> {
        rect.rows().flat_map(|y| (rect.x0..rect.x1).map(move |x| image.colour(x as usize, y))).collect()
    }

    #[test]
    fn a_page_is_washi_with_a_faded_rim_and_ink_inside() {
        for (mode, values) in
            [(Mode::First, CALM), (Mode::Second, CALM), (Mode::First, CHANGE), (Mode::Second, CHANGE)]
        {
            let image = page(mode, &values).image;
            assert!(
                colours(&image, Rect::new(0, 0, WIDTH as i32, 2))
                    .iter()
                    .all(|&colour| colour == Colour::Faded)
            );
            assert!(
                colours(&image, Rect::new(190, 0, 192, 136)).iter().all(|&colour| colour == Colour::Faded)
            );
            assert_eq!(image.colour(4, 4), Colour::Paper);
            let inside = colours(&image, Rect::new(2, 2, 190, 134));
            let count = |colour| inside.iter().filter(|&&pixel| pixel == colour).count();
            assert!(count(Colour::Ink) > 300 && count(Colour::Faded) > 600, "{mode:?}");
            let past = mode == Mode::First && values.fps < 50 || values.average > BUDGET;
            assert_eq!(count(Colour::Warning) > 0, past, "the warning only past a limit: {mode:?}");
        }
        let fast = Values { fps: 50, average: 55, worst: 172, ..CALM };
        assert!(
            !page(Mode::First, &fast).image.planes[2].iter().flatten().any(|&word| word != 0),
            "the 68030"
        );
    }

    #[test]
    fn no_line_is_one_row_tall_but_the_chevron_and_the_letters() {
        let image = page(Mode::First, &CALM).image;
        // The rim, the track, the bar: every horizontal edge on an even row.
        for y in [0, 2, 76, 78, 72, 82] {
            assert_eq!(
                image.colour(60, y) == Colour::Paper,
                image.colour(60, y + 1) == Colour::Paper,
                "row {y}"
            );
        }
    }

    #[test]
    fn page_1_shows_the_numbers_in_their_places() {
        let calm = page(Mode::First, &CALM).image;
        let change = page(Mode::First, &CHANGE).image;
        // The fps in warning below 50; the bar past the limit in warning at the change only.
        assert!(colours(&calm, FIRST[0].1).contains(&Colour::Warning));
        let beyond = Rect::new(100, 72, 130, 82);
        assert!(!colours(&calm, beyond).contains(&Colour::Warning));
        assert!(colours(&change, beyond).iter().all(|&colour| colour == Colour::Warning));
        assert!(
            colours(&calm, Rect::new(130, 72, 145, 82)).contains(&Colour::Warning),
            "the worst past 20 ms"
        );
        assert!(colours(&change, Rect::new(178, 72, 182, 82)).contains(&Colour::Warning), "the chevron");
        assert_ne!(colours(&calm, FIRST[1].1), colours(&change, FIRST[1].1), "calma, stagione");
    }

    #[test]
    fn only_the_slots_that_change_are_drawn_and_copied_again() {
        let pieces = pieces();
        let mut tablet = page(Mode::First, &CALM);
        let mut written = Vec::new();
        tablet.copy(0, |(plane, y, word, words)| written.push((plane, y, word, words.len())));
        assert_eq!(written.len(), 6 * HEIGHT, "the whole page, in six planes");
        assert!(written.iter().all(|&(_, _, word, words)| word == 0 && words == WORDS));
        assert!(tablet.stale(1) && !tablet.stale(0));
        tablet.copy(1, |_| {});
        // Only the skipped fields change: their slot, in planes 0 and 1.
        let values = Values { skipped: 80, ..CALM };
        tablet.update(&pieces, &values, STOCK);
        assert!(tablet.stale(0) && tablet.stale(1));
        let mut written = Vec::new();
        tablet.copy(0, |(plane, y, word, words)| written.push((plane, y, word, words.len())));
        let rect = FIRST[4].1;
        assert_eq!(written.len(), 2 * rect.rows().len());
        assert!(written.iter().all(|&(plane, _, word, words)| plane < 2 && word == 9 && words == 3));
        assert_eq!(tablet.image.planes, page(Mode::First, &values).image.planes, "as if drawn whole");
        // The fps at 50: the warning goes, its planes are written once more, then no longer.
        let fast = Values { fps: 50, ..values };
        tablet.update(&pieces, &fast, STOCK);
        let mut planes = Vec::new();
        tablet.copy(0, |(plane, ..)| planes.push(plane));
        assert!(planes.contains(&2) && planes.contains(&4));
        tablet.update(&pieces, &Values { fps: 49, ..fast }, STOCK);
        tablet.update(&pieces, &Values { fps: 50, ..fast }, STOCK);
        let mut again = Vec::new();
        tablet.copy(1, |(plane, ..)| again.push(plane));
        assert!(again.contains(&2), "buffer 1 still had the warning");
        tablet.update(&pieces, &Values { fps: 48, ..fast }, STOCK);
        tablet.update(&pieces, &Values { fps: 47, ..fast }, STOCK);
        let mut fresh = Vec::new();
        tablet.copy(0, |(plane, ..)| fresh.push(plane));
        assert!(fresh.contains(&4));
        tablet.update(&pieces, &fast, STOCK);
        tablet.copy(0, |_| {});
        tablet.update(&pieces, &Values { moment: Moment::Bloom, ..fast }, STOCK);
        let mut none = Vec::new();
        tablet.copy(0, |(plane, ..)| none.push(plane));
        assert!(!none.is_empty() && none.iter().all(|&plane| plane < 2));
    }

    #[test]
    fn page_2_draws_the_parts_the_machine_and_every_slot_as_a_whole_page_would() {
        let pieces = pieces();
        let mut tablet = page(Mode::Second, &CALM);
        tablet.update(&pieces, &CHANGE, STOCK);
        assert_eq!(tablet.image.planes, page(Mode::Second, &CHANGE).image.planes);
        let image = tablet.image;
        assert!(colours(&image, Rect::new(10, 21, 182, 31)).contains(&Colour::Warning), "the notch");
        let machines = [
            Machine::new(0x02, 40, false),
            Machine::new(0x06, 47, false),
            Machine::new(0x0E, 46, false),
            Machine::new(0x8E, 39, false),
            Machine::new(0x06, 51, true),
        ];
        assert_eq!(machines.map(|machine| machine.cpu), [0, 2, 3, 4, 2]);
        assert_eq!(machines.map(|machine| machine.rom.len()), [2, 2, 3, 2, 0]);
        let lines: Vec<Vec<Colour>> = machines
            .iter()
            .map(|&machine| {
                let mut tablet = Tablet::NEW;
                tablet.open(&pieces, Mode::Second, &CALM, machine);
                colours(&tablet.image, Rect::new(2, 120, 190, 134))
            })
            .collect();
        for (index, line) in lines.iter().enumerate() {
            assert!(line.contains(&Colour::Faded));
            assert!(lines[index + 1..].iter().all(|other| other != line), "{index}");
        }
        // Every part, tiny or large; and nothing to draw with the tablet closed.
        let parts = Values { parts: [1, 30, 2, 200, 1], average: 240, late: 3, ..CALM };
        assert!(
            colours(&page(Mode::Second, &parts).image, Rect::new(10, 21, 182, 31)).contains(&Colour::Ink)
        );
        let mut closed = Tablet::NEW;
        closed.open(&pieces, Mode::Off, &CALM, STOCK);
        closed.update(&pieces, &CHANGE, STOCK);
        assert!(
            colours(&closed.image, Rect::new(2, 2, 190, 134)).iter().all(|&colour| colour == Colour::Paper)
        );
    }

    #[test]
    fn numbers_have_their_figures_and_a_comma_before_the_tenths() {
        let texts = |run: Run| -> String {
            let pieces = pieces();
            run.pieces[..run.len]
                .iter()
                .map(|&(index, _)| {
                    String::from_utf8_lossy(pieces.glyph(usize::from(index)).unwrap().text).into_owned()
                })
                .collect()
        };
        assert_eq!(texts(Run::EMPTY.number(piece::FIGURES_14, 118, true, Role::Ink)), "11,8");
        assert_eq!(texts(Run::EMPTY.number(piece::FIGURES_14, 5, true, Role::Ink)), "0,5");
        assert_eq!(texts(Run::EMPTY.number(piece::FIGURES_14, 0, false, Role::Ink)), "0");
        assert_eq!(texts(Run::EMPTY.number(piece::FIGURES_16, 123_456, false, Role::Ink)), "9999");
        let mut long = Run::EMPTY;
        for _ in 0..20 {
            long = long.with(piece::DOT, Role::Faded);
        }
        assert_eq!(long.len, 12, "what does not fit is lost");
        // A role the piece does not have draws nothing.
        let mut image = Image::PAPER;
        image.piece(&pieces(), piece::FPS, Role::Warning, 20, 40);
        image.piece(&pieces(), piece::FPS, Role::Ink, -30, 40);
        assert_eq!(image.planes, Image::PAPER.planes);
    }

    /// The pages as pictures, for a look: `SERVICE_PREVIEW=<folder> cargo test -- --ignored`.
    #[test]
    #[ignore = "writes files"]
    fn preview() {
        let Ok(folder) = std::env::var("SERVICE_PREVIEW") else { return };
        let rgb = |colour| match colour {
            Colour::Ink => [38, 28, 23],
            Colour::Faded => [99, 89, 80],
            Colour::Paper => [242, 235, 217],
            Colour::Warning => [88, 112, 140],
        };
        for (name, mode, values) in [
            ("p1-calm", Mode::First, CALM),
            ("p2-calm", Mode::Second, CALM),
            ("p1-change", Mode::First, CHANGE),
            ("p2-change", Mode::Second, CHANGE),
        ] {
            let image = page(mode, &values).image;
            let mut file = format!("P6 {} {} 255\n", WIDTH * 3, HEIGHT * 3).into_bytes();
            for y in 0..HEIGHT * 3 {
                for x in 0..WIDTH * 3 {
                    file.extend(rgb(image.colour(x / 3, y / 3)));
                }
            }
            std::fs::write(format!("{folder}/{name}.ppm"), file).unwrap();
        }
    }
}
