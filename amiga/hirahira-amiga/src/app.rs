//! The game on the Amiga: it opens the libraries and the screen, prepares painting and flowers,
//! and every field it reads the controls, advances the core and writes the sprites; every other
//! field it draws the field in the back buffer and swaps buffers.
//!
//! **Time.** The screen is interlaced: 50 fields a second, 25 frames. The core always runs at 60
//! ticks a second, 6 every 5 fields ([`Pace`]). The sprites move every field, the field and the
//! ema are redrawn every frame.
//!
//! **Colours.** They all go through [`Colours`]: the 24 fixed ones and the 32 of the painting's
//! first band in the system palette, with `LoadRGB32`; the band sets, the bloom and the sprite
//! banks in the `UCopList` ([`crate::copper`]). The fades scale them all together.

use core::hash::Hash;

use hirahira_amiga_core::{
    BUTTONS_SEED, Fingerprint, REFERENCE_FINGERPRINT, SEED, TICKS, reference_buttons, seal,
};
use hirahira_core::{Buttons, Cell, Column, Event, Events, Game, Phase, Position, Row, Rules, VISIBLE_ROWS};
use hirahira_garden::{Date, Rgb, Season};

use crate::assets;
use crate::blitter::{self, Blit, Buffers, Cookie, Image, Source, Spot, Square, Stalks, Surface};
use crate::bloom;
use crate::chipset;
use crate::controls::{Controls, Frames, Joystick, Pace, Pad, REPORT};
use crate::copper::{self, Program};
use crate::copper::{Group, Words};
use crate::debug::{self as overlay, Mode, Overlay, PARTS, Part as Cost, Sample, State};
use crate::display::{self, CHANNELS, Chains, Display, PAIR, PETALS, Palette, Recolour};
use crate::extras::Quiet;
use crate::field::{self, CELL_PIXELS, CELL_WORDS, COLUMNS, GAME_CELLS, SIDE, Stack, Wind};
use crate::formats::{Banks, Cells, FIXED, Metrics, Painting, Sheet};
use crate::fubuki::{self, Fubuki, Veil};
use crate::game::cascade::Cascade;
use crate::gusts;
use crate::loader::Loader;
use crate::look::{
    self, CELL_HEIGHT, CELL_WIDTH, DIGIT_HEIGHT, EMA_CHANGING, FIELD, Frame, LABEL, Look, Placed, SCORE,
    Sprite, Sprites,
};
use crate::memory::{Memory, Owned};
use crate::packed::{PALETTE, PackedCell};
use crate::paula;
use crate::petals::{self, Kind, Petals};
use crate::planar;
use crate::plants::Plants;
use crate::pond::screen::Pond;
use crate::question::{self, Card, Question};
use crate::save::{Save, Seasons};
use crate::service::{self, Band, Machine, Pieces as ServicePieces, Tablet};
use crate::sprites::{
    self as sprite, BANK, Bank, Chain, Content, Distances, IMAGE_BYTES, IMAGE_WORDS, Indexed, Origin,
    Placement, SPARE, Shape, Shown, Strip, Write, fill_image, image_word, single_colours, visible,
};
use crate::start::{Host, RETURN_ERROR, RETURN_FAIL, RETURN_OK, SAVE, STACK, Start, stack, today};
use crate::stems::{self, SIDES, STAGES, Side};
use crate::stick::{Act, Stick};
use crate::sway::{self, Slots};
use crate::sys::dos::Dos;
use crate::sys::graphics::{self, Graphics};
use crate::sys::intuition::Intuition;
use crate::sys::lowlevel::LowLevel;
use crate::sys::timer::Timer;
use crate::sys::{Ptr, debug, exec, offsets, peek16, peek32};
use crate::today::Play;
use crate::trace;
use crate::unpack::{unpack, unpack_rows};

/// The frames of the season change: the painting fades out, changes, fades back in.
const FADE_FRAMES: u32 = 8;

/// The flower places and the frames of a sheet; the frost is in the column after the places.
const PLACES: usize = 6;
const FRAMES: usize = 6;
const FROST_COLUMN: usize = PLACES;
const RARE_COLUMN: usize = PLACES + 1;
/// The frames of the rare blossom, in the order of its images: open, open by a third and bud.
const RARE_FRAMES: [Frame; 3] = [Frame::Open, Frame::OneThird, Frame::Bud];
/// The kinds of flower the wind blows away: the six places, the frost and the rare blossom.
const KINDS: usize = PLACES + 2;
const FROST_KIND: usize = PLACES;
const RARE_KIND: usize = PLACES + 1;
/// The rare blossom among the kinds of [`BloomRun::kinds`], and the grains of pollen it lets go of.
const RARE: u8 = RARE_KIND as u8 + 1;
const POLLEN: u8 = 4;
/// The petals' three colours in the sprite banks: the body, the light and the shadow.
const PETAL_TONES: core::ops::Range<usize> = {
    let first = SPARE + single_colours(petals::CHANNELS[0]) - copper::SPRITE_FIRST;
    first..first + 3
};
/// The words of one plane in a row of the flowers already planar for the sprites.
const BANKED_WORDS: usize = 3;
/// The bytes of a frame of the flowers already planar: four planes per row.
const FRAME_BYTES: usize = SIDE * 4 * BANKED_WORDS * 2;
/// The bytes of the row extents of a frame, after the planes in the stream.
const EXTENT_BYTES: usize = SIDE * 2;
/// The words of the list's fixed slots that the pair's banks change in two preparations before a
/// vertical blank, at most: for each slot the start of the line and the three slots of the
/// reload. Beyond that they are all rewritten.
const PAIR_WORDS: usize = 2 * 7 * copper::ENTRIES;

/// The pair's banks prepared and not yet in the lists: the words of the fixed slots to rewrite,
/// or all of them, and where the slots will jump.
#[derive(Clone, Copy)]
struct PairWrite {
    words: [(usize, u16); PAIR_WORDS],
    count: usize,
    all: bool,
    lows: [[u16; copper::ENTRIES]; 2],
    ready: bool,
    /// Whether the chains arrived late: the banks wait for the beam to pass the pair.
    held: Option<Held>,
    /// The first and the last line of the banks in the lists.
    lines: (u16, u16),
}

/// The banks of chains that arrived late, seen only from the next field, or that were ready only once
/// the beam had reached the pair: they wait in this field for the beam to pass the last line of the
/// pair, old and new.
#[derive(Clone, Copy)]
struct Held {
    /// The parity of the chains' field.
    parity: u8,
    /// When they were written, in E-clock ticks.
    at: u32,
    /// The last line of the pair, old or new.
    bottom: u16,
}

impl PairWrite {
    fn push(&mut self, at: usize, word: u16) {
        if let Some(slot) = self.words.get_mut(self.count) {
            *slot = (at, word);
            self.count += 1;
        } else {
            self.all = true;
        }
    }
}

/// The width of the screen and of the row of the chunky painting.
const SCREEN: usize = display::WIDTH as usize;
/// The words of a screen row.
const SCREEN_WORDS: usize = SCREEN / 16;

/// The unpacking buffer: the whole buffer on screen, which is black while painting and is
/// rewritten in full at the end, and costs no Chip RAM. It holds the 64 KB window and more than
/// the longest run ([`unpack_rows`]): the painting goes through it moving the window once.
const UNPACK_BUFFER: usize = SCREEN * display::HEIGHT as usize * blitter::DEPTH / 8;
const _: () = assert!(UNPACK_BUFFER >= 3 * 65_536);

/// The painting under the card of the question before quitting, as its planes have it, kept only
/// while the card is shown or going away ([`World::show_question`]): the painting lives only in
/// the planes, and the service ema keeps its own ([`Open`]).
const UNDER_CARD: usize = question::WIDTH / 8 * display::DEPTH as usize * question::HEIGHT;

/// The bytes of the painting under the service ema: its six planes, row by row.
const UNDER_TABLET: usize = service::WORDS * 2 * display::DEPTH as usize * service::HEIGHT;

/// The service ema while it is open: its image, the painting under it, and its words.
struct Open {
    tablet: Tablet,
    under: [u8; UNDER_TABLET],
    /// None in the cleared memory, until they are read.
    pieces: Option<ServicePieces<'static>>,
    /// What a band of rows costs, in EClock ticks ([`World::tablet_step`]).
    band: Band,
}

impl Open {
    /// The service ema in memory of its own, closed ([`Tablet`]) and with zeros under it, taken when
    /// D opens it and given back when it closes. Its pieces point into the words `words` of
    /// `service.hhe`, which the loader keeps ([`Loader::words`]): none if the memory is missing or
    /// they are not those of the tablet.
    fn new(words: &'static [u8]) -> Option<Owned<Self>> {
        // SAFETY: all zeros are a valid Open.
        let mut open = unsafe { Owned::<Self>::new(Owned::<Self>::room()?) };
        open.pieces.insert(ServicePieces::new(words)).read().then_some(open)
    }

    /// The words of plane `plane` of row `row` under the tablet, in `under`.
    const fn row(plane: usize, row: usize) -> core::ops::Range<usize> {
        let at = (row * display::DEPTH as usize + plane) * service::WORDS * 2;
        at..at + service::WORDS * 2
    }

    /// Keeps row `row` of the screen, if the tablet covers it, from `planes`.
    fn keep(&mut self, row: usize, planes: &Planes) {
        if let Some(row) = row.checked_sub(service::CORNER.1).filter(|&row| row < service::HEIGHT) {
            for plane in 0..display::DEPTH as usize {
                planes.take(plane, row, &mut self.under[Self::row(plane, row)]);
            }
        }
    }

    /// Puts the painting back under the tablet, in `planes`.
    fn restore(&self, planes: &Planes) {
        for row in 0..service::HEIGHT {
            for plane in 0..display::DEPTH as usize {
                planes.put(plane, row, 0, &self.under[Self::row(plane, row)]);
            }
        }
    }
}

/// The field images: the open and budding flowers of each place, the frost, the rare blossom in its
/// frames, then every kind blown away by the wind, in the bloom colours.
const COOKIES: usize = SETTLED + KINDS;
/// The field images in the flowers' own colours, and the first of the rare blossom's.
const SETTLED: usize = RARES + RARE_FRAMES.len();
const RARES: usize = BLOSSOMS + 1;
/// In the field and in the ema the flowers are open or in bud (the previews): the other frames,
/// the birth and the rotation, belong only to the pair, on the sprites.
const FIELD_FRAMES: [Frame; 2] = [Frame::Open, Frame::Bud];
/// The frames of a season already planar: all those of all the places.
const FLOWER_FRAMES: usize = PLACES * FRAMES;
/// The sway frames kept for each kind of flower, at most: the angles of the second disk.
const SWAY_ANGLES: usize = 12;
/// The sway frames kept, already planar ([`sway::Slots`]).
const SWAY_IMAGES: usize = sway::KINDS * SWAY_ANGLES;
/// How long after the vertical blank a loop that should draw passes the frame to the next loop,
/// in thousandths of a second: on the 68030 the ticks usually end within 3 ms, and when a pair
/// lands they take from 8 to 11.
const DEFER_AFTER_MS: u32 = 6;
/// The task's priority during the game: one above input.device.
const GAME_PRIORITY: i8 = 21;
/// Up to where a loop that draws, after the ticks, usually fits in the field, in thousandths of a
/// second: on the 68030 it is about 7.
const DRAW_FITS_MS: u32 = 12;
/// The lines kept, besides preparing the chains, for writing them after the vertical blank.
const REPREPARE_MARGIN: u32 = 8;
const BLOSSOMS: usize = PLACES * FIELD_FRAMES.len();
/// The score digits.
const DIGITS: usize = 10;
/// The cells of a season's flower sheet that the game reads, packed ([`PackedCell`]): the six
/// places in their six frames, then the frost's bud and the rare blossom's frames ([`sheet_cell`]).
const SHEET_CELLS: usize = PLACES * FRAMES + 1 + RARE_FRAMES.len();

/// Where the cell of column `column` and row `row` of the flower sheet is among the packed ones.
const fn sheet_cell(column: usize, row: usize) -> Option<usize> {
    if column < PLACES && row < FRAMES {
        Some(column * FRAMES + row)
    } else if column == FROST_COLUMN && row == frame_row(Frame::Bud) {
        Some(PLACES * FRAMES)
    } else if column == RARE_COLUMN {
        let mut at = 0;
        while at < RARE_FRAMES.len() {
            if frame_row(RARE_FRAMES[at]) == row {
                return Some(PLACES * FRAMES + 1 + at);
            }
            at += 1;
        }
        None
    } else {
        None
    }
}

/// In Chip RAM, for the blitter, in interleaved planes: the painting under the field and under the
/// parts of the ema that change; then the field images of the flowers and the frost, each with its
/// mask, and those of the flowers blown away, which have the shape of the same kind at rest and use
/// its mask; then the landing squares: the mask and the solid colour of each place
/// ([`Square`]); then the half stems, each with its mask ([`crate::stems`]).
struct Planar;

impl Planar {
    const FIELD: usize = 0;
    const FIELD_ROW: usize = field::WIDTH / 8;
    const EMA: usize = Self::FIELD + Self::FIELD_ROW * blitter::DEPTH * field::HEIGHT;
    const EMA_ROW: usize = EMA_WIDTH / 8;
    const COOKIES: usize = Self::EMA + Self::EMA_ROW * blitter::DEPTH * EMA_ROWS;
    const IMAGE: usize = Cookie::bytes(CELL_WORDS, SIDE);
    const COOKIE: usize = 2 * Self::IMAGE;
    /// The field images with a mask of their own: those in the flowers' own colours.
    const MASKED: usize = SETTLED;
    const BLOWN: usize = Self::COOKIES + Self::MASKED * Self::COOKIE;
    const MASKS: usize = Self::BLOWN + (COOKIES - Self::MASKED) * Self::IMAGE;
    const SOLIDS: usize = Self::MASKS + Square::MASK_BYTES;
    const STEMS: usize = Self::SOLIDS + PLACES * Square::SOLID_BYTES;
    const SIZE: usize = Self::STEMS + STAGES * Self::STEM;
    /// The halves of a stem in one stage.
    const STEM: usize = {
        let (mut bytes, mut side) = (0, 0);
        while side < SIDES {
            let (words, rows) = Side::ALL[side].size();
            bytes += 2 * Cookie::bytes(words, rows);
            side += 1;
        }
        bytes
    };
}

/// The blocks in Chip RAM for the blitter: the planar painting and the field images ([`Planar`]),
/// the digit images; and the size of a digit, in words and rows: all as wide as the widest cell,
/// with one word more for the shift.
fn chip_blocks() -> ((usize, usize), (Option<Memory>, Option<Memory>)) {
    let glyph = Metrics::parse(assets::metrics()).map_or((1, 1), |metrics| {
        (usize::from(metrics.cell.0).div_ceil(16) + 1, usize::from(metrics.cell.1))
    });
    let chip = (
        Memory::new(Planar::SIZE, exec::MEMF_CHIP | exec::MEMF_CLEAR),
        Memory::new(DIGITS * 2 * Cookie::bytes(glyph.0, glyph.1), exec::MEMF_CHIP | exec::MEMF_CLEAR),
    );
    (glyph, chip)
}

/// The field image of a sprite, if there is one.
const fn cookie_index(sprite: Sprite) -> Option<usize> {
    match sprite {
        // There is no other frame in the field: if there were, the open flower.
        Sprite::Blossom { place, frame } => {
            Some(place as usize % PLACES * FIELD_FRAMES.len() + matches!(frame, Frame::Bud) as usize)
        }
        Sprite::Frost => Some(BLOSSOMS),
        Sprite::Rare { birth } => Some(RARES + birth as usize),
        Sprite::Blown { place: Some(place) } => Some(SETTLED + place as usize % PLACES),
        Sprite::Blown { place: None } => Some(SETTLED + FROST_KIND),
        Sprite::BlownRare => Some(SETTLED + RARE_KIND),
        Sprite::Outline { .. } => None,
    }
}

/// The image in the field of a sprite, if there is one: from the flowers `cookies` or from the
/// squares `squares`.
fn field_image(sprite: Sprite, cookies: &[Cookie; COOKIES], squares: &[Square; PLACES]) -> Option<Image> {
    match sprite {
        Sprite::Outline { place } => Some(Image::Square(squares[usize::from(place) % PLACES])),
        sprite => cookie_index(sprite).map(|index| Image::Cookie(cookies[index])),
    }
}

/// The packed cells of the flower sheet in `block`, made for them ([`SHEET_CELLS`]).
fn cells(block: &Memory) -> &[PackedCell; SHEET_CELLS] {
    debug_assert!(block.bytes().len() >= SHEET_CELLS * PackedCell::BYTES);
    // SAFETY: the block of the sheet, SHEET_CELLS cells long; a cell is bytes only.
    unsafe { &*block.at(0) }
}

/// The planes of a 640 × 512 BitMap with 6 planes, to write into with the CPU.
struct Planes {
    planes: [*mut u8; display::DEPTH as usize],
    bytes_per_row: usize,
}

impl Planes {
    /// # Safety
    ///
    /// `bit_map` is a BitMap with 6 planes.
    unsafe fn of(bit_map: Ptr) -> Self {
        // SAFETY: the BitMap is valid, as the caller promises.
        unsafe {
            Self {
                planes: core::array::from_fn(|plane| {
                    peek32(bit_map, offsets::BIT_MAP_PLANES + 4 * plane) as *mut u8
                }),
                bytes_per_row: usize::from(peek16(bit_map, offsets::BIT_MAP_BYTES_PER_ROW)),
            }
        }
    }

    /// Converts to planes and writes `words` words per row from pixel `x` (on a word) and from row
    /// `y`, for `rows` rows: the chunky pixels from `pixels`, with rows `stride` long.
    fn write(&self, pixels: &[u8], stride: usize, (x, y): (usize, usize), words: usize, rows: usize) {
        for row in 0..rows {
            let line = (y + row) * self.bytes_per_row + x / 8;
            let Some(source) = pixels.get(row * stride..row * stride + 16 * words) else {
                continue;
            };
            #[allow(clippy::cast_ptr_alignment, reason = "the plane rows start on a word")]
            let planes = core::array::from_fn(|plane| self.planes[plane].wrapping_add(line).cast::<u16>());
            // SAFETY: the rectangle is inside the BitMap (layout tests), which is not on screen or
            // does not change while being read.
            unsafe { planar::row6(source, &planes) };
        }
    }

    /// Where word `word` of row `row` of the service ema is in plane `plane`.
    fn tablet(&self, plane: usize, row: usize, word: usize) -> *mut u8 {
        let (x, y) = service::CORNER;
        self.planes[plane].wrapping_add((y + row) * self.bytes_per_row + x / 8 + 2 * word)
    }

    /// Writes the bytes `bytes`, as they are, into row `row` of the service ema in plane `plane`,
    /// from word `word`.
    fn put(&self, plane: usize, row: usize, word: usize, bytes: &[u8]) {
        let bytes = &bytes[..bytes.len().min(2 * (service::WORDS - word.min(service::WORDS)))];
        // SAFETY: inside the tablet's rectangle of the BitMap (layout tests).
        unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), self.tablet(plane, row, word), bytes.len()) };
    }

    /// Writes the words `words` into row `row` of the service ema in plane `plane`, from word
    /// `word`.
    fn put_words(&self, plane: usize, row: usize, word: usize, words: &[u16]) {
        #[allow(clippy::cast_ptr_alignment, reason = "the plane rows start on a word")]
        let target = self.tablet(plane, row, word).cast::<u16>();
        for (at, &value) in words.iter().take(service::WORDS.saturating_sub(word)).enumerate() {
            // SAFETY: inside the tablet's rectangle of the BitMap (layout tests).
            unsafe { target.add(at).write(value) };
        }
    }

    /// The word of plane `plane` of row `row` of plant `slot` of the garden, after writing `word`
    /// there, if there is one.
    fn plant(&self, slot: usize, row: usize, plane: usize, word: Option<u16>) -> u16 {
        let (x, y) = look::layout::plant(i16::try_from(slot).unwrap_or(0));
        let (x, y) = (usize::from(x.cast_unsigned()), usize::from(y.cast_unsigned()));
        #[allow(clippy::cast_ptr_alignment, reason = "a plant is on a word (layout tests)")]
        let at = self.planes[plane].wrapping_add((y + row) * self.bytes_per_row + x / 8).cast::<u16>();
        // SAFETY: a plant is inside the BitMap, below the field (layout tests).
        unsafe {
            if let Some(word) = word {
                at.write(word);
            }
            at.read()
        }
    }

    /// Where the bytes of plane `plane` of row `row` of the card of the question are.
    fn card(&self, plane: usize, row: usize) -> *mut u8 {
        let (x, y) = question::CORNER;
        self.planes[plane].wrapping_add((y + row) * self.bytes_per_row + x / 8)
    }

    /// Copies the planes under the card into `under` ([`UNDER_CARD`] bytes), or back from it.
    fn card_planes(&self, under: *mut u8, back: bool) {
        const ROW: usize = question::WIDTH / 8;
        for row in 0..question::HEIGHT {
            for plane in 0..display::DEPTH as usize {
                let kept = under.wrapping_add((row * display::DEPTH as usize + plane) * ROW);
                let (from, to) =
                    if back { (kept, self.card(plane, row)) } else { (self.card(plane, row), kept) };
                // SAFETY: inside the card's rectangle of the BitMap (layout tests) and inside the
                // UNDER_CARD bytes of `under`.
                unsafe { core::ptr::copy_nonoverlapping(from, to, ROW) };
            }
        }
    }

    /// Reads row `row` of the service ema in plane `plane` into `bytes`, as it is.
    fn take(&self, plane: usize, row: usize, bytes: &mut [u8]) {
        let count = bytes.len().min(2 * service::WORDS);
        // SAFETY: inside the tablet's rectangle of the BitMap (layout tests).
        unsafe { core::ptr::copy_nonoverlapping(self.tablet(plane, row, 0), bytes.as_mut_ptr(), count) };
    }
}

/// What is in the ema: the previews and the score.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Ema {
    previews: [Option<Placed>; 4],
    score: u32,
}

impl Ema {
    fn of(sprites: &[Placed], score: u32) -> Self {
        let mut previews = [None; 4];
        let outside = sprites.iter().filter(|placed| placed.x >= FIELD.right());
        for (slot, placed) in previews.iter_mut().zip(outside) {
            *slot = Some(*placed);
        }
        Self { previews, score }
    }

    /// Only what is seen in part `part` of the ema ([`EMA_PARTS`]).
    const fn part(self, part: usize) -> Self {
        if part == 0 { Self { score: 0, ..self } } else { Self { previews: [None; 4], ..self } }
    }
}

/// Everything the ema comes from: the score and the flowers of the next two pairs, by place. On
/// the stock A1200 redoing the ema and comparing it cost 0.8 ms per draw, and it changes only with
/// every new pair and every point.
type EmaKey = (u32, [Option<(u8, u8)>; 2]);

/// The two parts of the ema that change, in screen rows: the niches with the previews, which
/// change with every new pair, and the paper with the score. They are redone one at a time.
const EMA_PARTS: [(i16, i16); 2] = [(EMA_CHANGING.y, LABEL.y), (LABEL.y, EMA_CHANGING.bottom())];

/// A flower of the pair as it is drawn in its image: the place, the frame and, for the open flower,
/// the sway frame: 0 for none, otherwise the index of the image among the sway frames plus one.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Flower {
    place: u8,
    frame: Frame,
    sway: u8,
}

/// The parts of the ema that change, in chunky.
#[allow(clippy::cast_sign_loss, reason = "positive sizes (layout tests)")]
const EMA_WIDTH: usize = EMA_CHANGING.width as usize;
#[allow(clippy::cast_sign_loss, reason = "positive sizes (layout tests)")]
const EMA_ROWS: usize = EMA_CHANGING.height as usize;

/// The field in our own memory: what is in each of its cells, and what is in each cell of each
/// buffer, to redo with the blitter only the cells that changed. Then the hardware sprites: the
/// season's flowers colour by colour, the images and the chains.
struct Canvas {
    /// The field images in Chip RAM ([`COOKIES`]), the landing squares of each place, and the digit
    /// images.
    cookies: [Cookie; COOKIES],
    squares: [Square; PLACES],
    stems: Stalks,
    digit_cookies: [Cookie; DIGITS],
    /// The card shown, of the question before quitting or of the pause, or the painting goes back in its
    /// place ([`Under`]), and the buffers that do not show it as it is yet.
    question_card: Option<(Card, Option<question::Row>)>,
    question_stale: [bool; 2],
    composed: [Option<Stack>; field::CELLS],
    /// The sprites and cells of the frame being drawn, kept here so as not to copy them.
    frame_sprites: Sprites,
    frame_stacks: [Stack; field::CELLS],
    /// What is in `frame_stacks`, to redo only the stacks that change.
    cells: field::Cells,
    /// When each cell of the bloom's gust lights up and bursts (ADR 0032).
    cascade: Cascade,
    /// Whether `composed` is already like `frame_stacks`, and the cells that may not be.
    settled: bool,
    unsettled: [bool; field::CELLS],
    /// For each buffer, whether its cells are already those of `composed`, and those that may not
    /// be: the only ones to look at until the buffer has to be repainted in full.
    synced: [bool; 2],
    stale: [[bool; field::CELLS]; 2],
    drawn: Buffers<Stack, { field::CELLS }>,
    ema: Buffers<Ema, { EMA_PARTS.len() }>,
    /// What the ema of the last draw comes from ([`EmaKey`]), and for each buffer whether it has it.
    ema_from: Option<EmaKey>,
    ema_synced: [bool; 2],
    /// How many pixels each colour uses in the frames of each place, and in the open flowers and the frost.
    usage: [[u32; 64]; PLACES],
    open_usage: [[u32; 64]; KINDS],
    /// The fixed colours shifted by one, as in [`Indexed`], and their distances.
    shifted: [Rgb; 64],
    distances: Distances,
    /// The light, body and shadow tones of each kind, as fixed colours.
    tones: [[u8; 3]; KINDS],
    /// The pair's bank, and for which places.
    bank: Bank,
    bank_for: Option<(u8, u8)>,
    /// The banks of every pair of different places, chosen once at the season change
    /// ([`World::capture`]): on the 68020 choosing one cost a few milliseconds with every new pair,
    /// in the loop that draws.
    banks: [Bank; PLACES * PLACES],
    /// The two flowers of the pair, the pivot and the satellite, each in two attached sprites 64
    /// wide and with its own position: turning and sliding change only the control words.
    flowers: [Option<(Flower, bool)>; 2],
    /// Where the image of each flower of the pair is in Chip RAM, among the frames already planar
    /// or the sway frames, if it is not in the merged bank.
    flower_at: [Option<u32>; 2],
    /// The pieces of the pair read where they are, without a chain, for the measures.
    direct: u32,
    /// The images of the flowers in the merged bank.
    flower_strips: [Strip<4, SIDE>; 2],
    /// How many times the pair has taken a frame already planar, for the measures.
    unpacked: u32,
    /// The row extents of the two flowers' frames, from the frame's stream.
    extents: [[[u8; 2]; SIDE]; 2],
    /// The pair's banks down the screen for the next field, those already in the program and in the
    /// blocks (if `committed` is true) and where they are, and what is left to write in the lists.
    plan: copper::Plan,
    written: copper::Plan,
    committed: bool,
    placed: copper::Placed,
    pending: PairWrite,
    /// All the season's frames already planar, in the flowers' banks, in Chip RAM at `frames_at`
    /// as the DMA reads them ([`sprite::fill_image`]), with the row extents here, unpacked once at
    /// the season change ([`Canvas::unpack_frames`]). Unpacking them when they were needed took a
    /// third of the stock A1200's CPU.
    frames_at: u32,
    /// That Chip RAM.
    frames: Memory,
    frame_extents: [[[u8; 2]; SIDE]; FLOWER_FRAMES],
    /// The sway frames already planar, in Chip RAM at `sway_at` (0 without the second disk), with
    /// their row extents: [`SWAY_ANGLES`] for each place of [`sway::Slots`].
    sway_at: u32,
    sway_extents: [[[u8; 2]; SIDE]; SWAY_IMAGES],
    swaying: Swaying,
    /// The sprite images: a new number for every new image, and those of the pair.
    /// What is in Chip RAM for each channel, and what to write there.
    images: u32,
    flower_images: [u32; 2],
    shown: [Shown; CHANNELS],
    writes: [Write; CHANNELS],
    /// The bloom colour table: from fixed colour to reserved colour.
    bloom_map: [u8; 256],
    /// The light of the flash and the average tone of the veil under the field.
    light: Rgb,
    veil: Rgb,
    chains: Chains,
    /// The plants of the garden at the foot of the field (ADR 0041).
    plants: Plants,
}

impl Canvas {
    /// The service ema and the card of the question, or the painting coming back in place of the
    /// card, into buffer `back` if it does not have them yet: with the CPU while the blitter works
    /// elsewhere. Of the tablet only what changed ([`Tablet::copy`]).
    fn write_panels(
        &mut self,
        display: &Display,
        back: usize,
        tablet: Option<&mut Owned<Open>>,
        under: Option<Ptr>,
    ) {
        // SAFETY: the buffer is a BitMap with 6 planes.
        let planes = unsafe { Planes::of(display.bit_map(back)) };
        if self.question_stale[back] {
            let (x, y) = question::CORNER;
            if let Some((card, chosen)) = self.question_card {
                // The card a row at a time, from its packed bytes.
                let mut row = [0; question::WIDTH];
                for line in 0..question::HEIGHT {
                    question::unpack_row(assets::card(card), line, &mut row);
                    if let Some(chosen) = chosen {
                        question::mark(chosen, line, &mut row);
                    }
                    planes.write(&row, question::WIDTH, (x, y + line), question::WIDTH / 16, 1);
                }
            } else if let Some(under) = under {
                planes.card_planes(under, true);
            }
            self.question_stale[back] = false;
        }
        if let Some(open) = tablet {
            let tablet = &mut open.tablet;
            if tablet.stale(back) {
                tablet.copy(back, |(plane, row, word, words)| planes.put_words(plane, row, word, words));
            }
        }
    }
}

/// Unpacks stream `packed` of a frame already planar, in the slots of the flower's bank
/// ([`Banks`]), into image `image` in Chip RAM ([`sprite::fill_image`]), and its row extents into
/// `extents`; empty if it is missing.
///
/// # Safety
///
/// `image` is ours, [`IMAGE_BYTES`] long, aligned to 8 bytes, and the DMA does not read it.
unsafe fn unpack_image(packed: Option<&[u8]>, image: u32, extents: &mut [[u8; 2]; SIDE]) {
    let mut bytes = [0_u8; FRAME_BYTES + EXTENT_BYTES];
    if packed.and_then(|packed| unpack(packed, &mut bytes)).is_none() {
        bytes.fill(0);
    }
    for (extent, pair) in extents.iter_mut().zip(bytes[FRAME_BYTES..].as_chunks::<2>().0) {
        *extent = *pair;
    }
    // SAFETY: as the caller promises.
    let image = unsafe { core::slice::from_raw_parts_mut(image as *mut u16, IMAGE_WORDS) };
    fill_image(&bytes[..FRAME_BYTES], BANKED_WORDS, image);
}

impl Canvas {
    /// The image of flower `index` of the pair, the pivot or the satellite, redone only when the
    /// place, the frame or the bank changes: the flower's own bank, copied from the flowers already
    /// planar, or if `merged` the pair's merged bank.
    ///
    /// Inlined into [`World::prepare_pair`], as before the sway: as a function of its own, the
    /// merged bank, the heaviest image, took 2 ms more on the 68030, and the petals skipped a field
    /// or two in the reference game.
    #[allow(clippy::inline_always, reason = "on the 68030 the merged bank took 2 ms more")]
    #[inline(always)]
    fn flower_image(&mut self, index: usize, flower: Flower, merged: bool, sheet: &[PackedCell]) {
        if self.flowers[index] == Some((flower, merged)) {
            return;
        }
        if merged {
            // The merged bank: only in a field with a line without a point, rarely.
            let indexed = Self::indexed(sheet, flower);
            self.flower_strips[index].flower(&indexed, &self.bank);
            self.flower_at[index] = None;
        } else if flower.sway > 0 && self.sway_at != 0 {
            let image = usize::from(flower.sway - 1) % SWAY_IMAGES;
            self.flower_at[index] = Some(offset(self.sway_at, image * IMAGE_BYTES));
            self.extents[index] = self.sway_extents[image];
        } else {
            // The frame stays where it is: copying it went through `memcpy` with every new frame.
            let frame = usize::from(flower.place) % PLACES * FRAMES + frame_row(flower.frame);
            self.unpacked += 1;
            self.flower_at[index] = Some(offset(self.frames_at, frame * IMAGE_BYTES));
            self.extents[index] = self.frame_extents[frame];
        }
        self.flowers[index] = Some((flower, merged));
        self.images = self.images.wrapping_add(1);
        self.flower_images[index] = self.images;
    }

    /// Unpacks all the season's frames already planar, from `banks`. The pair no longer shows the
    /// ones it showed.
    fn unpack_frames(&mut self, banks: Option<&Banks>, fubuki: &mut Option<&mut Fubuki>) {
        for (index, extents) in self.frame_extents.iter_mut().enumerate() {
            pulse(fubuki);
            let packed = banks.and_then(|banks| banks.packed(index / FRAMES, index % FRAMES));
            let image = offset(self.frames_at, index * IMAGE_BYTES);
            // SAFETY: the block of the frames, which the pair does not show in the season change.
            unsafe { unpack_image(packed, image, extents) };
        }
        self.flowers = [None; 2];
    }

    /// What to write for flower `flower` of the pair, the odd sprite of the two if `odd`, to show
    /// it at `placement`, rows `lines`: if it can, the image read where it is, in Chip RAM, and
    /// only the copper changes (true); otherwise the chain, as for the other sprites.
    fn pair_write(
        &mut self,
        flower: usize,
        odd: bool,
        placement: Option<&Placement>,
        lines: (u16, u16),
    ) -> bool {
        let channel = PAIR + 2 * flower + usize::from(odd);
        let at = self.flower_at[flower];
        let direct = placement.zip(at).and_then(|(placement, at)| {
            let word = image_word(placement, odd)?;
            Some(Write::Direct { address: offset(at, 2 * word), control: placement.control })
        });
        if let Some(direct) = direct {
            self.writes[channel] = direct;
            return true;
        }
        let content = Content { image: self.flower_images[flower], lines };
        let write = self.shown[channel].plan(placement, content);
        if let (Write::Full { .. }, Some(placement)) = (write, placement) {
            let chain = &mut self.chains[channel];
            chain.begin();
            match at {
                Some(at) => {
                    // SAFETY: an image of ours in Chip RAM, IMAGE_WORDS long.
                    let image = unsafe { core::slice::from_raw_parts(at as *const u16, IMAGE_WORDS) };
                    chain.put_image(placement, image, odd);
                }
                None => chain.put(placement, &self.flower_strips[flower], 0, odd),
            }
            chain.end();
        }
        self.writes[channel] = write;
        false
    }
}

/// Address `base` plus `bytes`: in the blocks of the images, smaller than 64 KB.
#[allow(clippy::cast_possible_truncation, reason = "less than 64 KB")]
const fn offset(base: u32, bytes: usize) -> u32 {
    base + bytes as u32
}

impl Canvas {
    /// The frame `flower` of the packed sheet `sheet`, with the colours shifted by one.
    #[cold]
    fn indexed(sheet: &[PackedCell], flower: Flower) -> Indexed {
        let cell = sheet_cell(usize::from(flower.place) % PLACES, frame_row(flower.frame));
        cell.and_then(|cell| sheet.get(cell)).map_or(Indexed::EMPTY, PackedCell::indexed)
    }
}

/// Writes `value` into every element of `array`, one at a time: an array written whole goes
/// through the stack first, and those of the cells are a few KB.
///
/// # Safety
///
/// `array` must be valid for writing.
unsafe fn fill<T: Copy, const N: usize>(array: *mut [T; N], value: T) {
    for index in 0..N {
        // SAFETY: inside the array, valid for writing as the caller promises.
        unsafe { array.cast::<T>().add(index).write(value) };
    }
}

impl Canvas {
    /// In memory of its own, too large for the stack. Out of line: the values it writes pass through
    /// its frame, which would otherwise stay on the stack under the whole game, in `run`'s.
    #[inline(never)]
    #[optimize(size)]
    fn new() -> Option<Owned<Self>> {
        let images = Memory::new(FLOWER_FRAMES * IMAGE_BYTES, exec::MEMF_CHIP | exec::MEMF_CLEAR)?;
        let room = Owned::<Self>::room()?;
        let memory = room.at::<Self>(0);
        // SAFETY: our memory, cleared: the zeros are fine, the rest is written here.
        unsafe {
            fill(core::ptr::addr_of_mut!((*memory).composed), None);
            core::ptr::addr_of_mut!((*memory).frame_sprites).write(Sprites::new());
            fill(core::ptr::addr_of_mut!((*memory).frame_stacks), Stack::EMPTY);
            core::ptr::addr_of_mut!((*memory).cells).write(field::Cells::NEW);
            core::ptr::addr_of_mut!((*memory).cascade).write(Cascade::default());
            // Buffers::UNKNOWN slot by slot: as one value it is a constant of 3.4 KB.
            for buffer in 0..2 {
                fill(core::ptr::addr_of_mut!((*memory).drawn.shown[buffer]), None);
                fill(core::ptr::addr_of_mut!((*memory).ema.shown[buffer]), None);
            }
            core::ptr::addr_of_mut!((*memory).ema_from).write(None);
            core::ptr::addr_of_mut!((*memory).bank_for).write(None);
            core::ptr::addr_of_mut!((*memory).flower_at).write([None; 2]);
            core::ptr::addr_of_mut!((*memory).swaying).write(Swaying::NONE);
            core::ptr::addr_of_mut!((*memory).frames_at).write(images.start() as u32);
            core::ptr::addr_of_mut!((*memory).frames).write(images);
            core::ptr::addr_of_mut!((*memory).flowers).write([None; 2]);
            copper::Plan::place(core::ptr::addr_of_mut!((*memory).plan));
            copper::Plan::place(core::ptr::addr_of_mut!((*memory).written));
            core::ptr::addr_of_mut!((*memory).committed).write(false);
            core::ptr::addr_of_mut!((*memory).pending).write(PairWrite {
                words: [(0, 0); PAIR_WORDS],
                count: 0,
                all: false,
                lows: [[0; copper::ENTRIES]; 2],
                ready: false,
                held: None,
                lines: (1, 0),
            });
            core::ptr::addr_of_mut!((*memory).placed)
                .write(copper::Placed { blocks: [(0, 0); copper::ENTRIES], late: 0 });
            core::ptr::addr_of_mut!((*memory).shown).write([Shown::NEW; CHANNELS]);
            core::ptr::addr_of_mut!((*memory).writes).write([Write::Keep; CHANNELS]);
            for index in 0..CHANNELS {
                Chain::init(core::ptr::addr_of_mut!((*memory).chains[index]));
            }
            Some(Owned::new(room))
        }
    }
}

/// The season change in progress: the painting fades out, changes, fades back in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fade {
    /// Nothing to do.
    Still,
    /// Fading out: the frames passed.
    Out(u32),
    /// Dark and changed: the buffers to redraw in full before fading back in.
    Dark(u32),
    /// Fading back in.
    In(u32),
}

/// All the screen's colours, as the game wants them, before the fade.
struct Colours {
    /// The 24 fixed ones, and the bloom.
    screen: [Rgb; 32],
    /// The sprite banks, 224–255.
    sprites: [Rgb; copper::SPRITE_COUNT],
    /// The flower banks, 64–175, one per flower of the season.
    flowers: [Rgb; copper::FLOWER_COUNT],
    /// How bright everything is, in sixteenths: the rest of the way the colours are the washi of
    /// `veil`, which the game fades out to and in from ([`fubuki::toward`]).
    level: u32,
    veil: Rgb,
    /// The copper program, with the colour values.
    program: Program,
    palette: Palette,
    /// To be rewritten in the `UCopList` and in the palette before the next buffer swap.
    dirty: bool,
    /// Only the colours the copper loads, the bloom and the sprites, changed: rewriting those in
    /// the program and the list is enough, without recomputing the rest or reloading the palette.
    copper: bool,
    /// How many more times to load the system palette: two, because with the AROS ROM
    /// `LoadRGB32` changes only the copper list of the buffer on screen.
    loads: u8,
}

impl Colours {
    /// All black, at full light, to be loaded, written into `colours`, which is cleared: the
    /// colours, the program ([`Program::EMPTY`] is all zeros) and the palette stay at zero, and
    /// only the rest is written. A constant of 10 KB in the executable before.
    ///
    /// # Safety
    ///
    /// `colours` is valid for writing and cleared.
    unsafe fn place(colours: *mut Self) {
        use core::ptr::addr_of_mut;
        // SAFETY: as the caller guarantees; zero is a valid value of every field not written.
        unsafe {
            addr_of_mut!((*colours).level).write(16);
            addr_of_mut!((*colours).veil).write(fubuki::WASHI[0]);
            addr_of_mut!((*colours).dirty).write(true);
            addr_of_mut!((*colours).copper).write(false);
            addr_of_mut!((*colours).loads).write(2);
        }
    }

    /// In the program, the colours that only the copper loads: the bloom, the sprite banks and, if
    /// `flowers`, those of the flowers; with `words`, in that list too.
    fn copper_colours(&mut self, flowers: bool, words: Option<Words>) {
        let light = Veil::new(self.veil, self.level);
        // The flower banks change only with the painting and the light, which rewrite all the colours.
        self.program.light_screen(
            &self.screen,
            &self.sprites,
            flowers.then_some(&self.flowers),
            light,
            words,
        );
    }
}

/// A flower of the pair as it is seen: the corner in the field, the rows of the image, the half
/// pixel, and the flower.
type Seen = ((i16, i16), core::ops::Range<usize>, bool, Flower);

/// The sway frames of the second disk ([`crate::extras`]): which ones are unpacked, of which
/// season, in which order; for the measures, how many were unpacked and how many flowers of the
/// pair were shown with one.
#[derive(Clone, Copy)]
struct Swaying {
    slots: Slots,
    season: Option<usize>,
    angles: [i16; sway::MOST],
    count: usize,
    order: [usize; sway::MOST],
    unpacked: u32,
    shown: u32,
    /// How long unpacking a frame usually lasts, in EClock ticks: an average.
    cost: u32,
}

impl Swaying {
    /// Without the second disk.
    const NONE: Self = Self {
        slots: Slots::NEW,
        season: None,
        angles: [0; sway::MOST],
        count: 0,
        order: [0; sway::MOST],
        unpacked: 0,
        shown: 0,
        cost: 0,
    };
}

/// The sway frames ready, for choosing those of the pair ([`sway::nearest`]).
#[derive(Clone, Copy)]
struct SwayChoice {
    slots: Slots,
    angles: [i16; sway::MOST],
    count: usize,
}

impl SwayChoice {
    /// The sway frame of kind `kind` nearest to `tenths` of a degree, among those unpacked, as
    /// the index of its image: none if the open flower is nearer.
    fn image(&self, kind: u8, tenths: i16) -> Option<u8> {
        let slot = self.slots.slot(kind)?;
        let angle = sway::nearest(tenths, &self.angles[..self.count], self.slots.ready(kind))?;
        u8::try_from(slot * SWAY_ANGLES + angle).ok()
    }
}

/// How the pair took its colours, in prepared fields, and how many pairs had the merged bank: the
/// fallback, the only moment when colours are chosen during the game.
#[derive(Clone, Copy, Debug, Default)]
struct Merges {
    /// Pairs of two different kinds, for which the merged bank was chosen.
    pairs: u32,
    /// Fields with the pair.
    fields: u32,
    /// Fields with two banks, and those with a mid-line switch.
    split: u32,
    mid_line: u32,
    /// Fields with the merged bank, because in a line two different flowers left no point.
    merged: u32,
    /// Fields in which the merged bank was needed but its colours had not arrived yet: the line
    /// without a point stays with the left flower.
    early: u32,
    /// The lines without a point, in all.
    blind: u32,
    /// Fields in which, by the timing count, the copper is late for at least one switch, and the switches.
    /// The switches in the blocks, in all and at most in one field.
    blocks: u32,
    most: u32,
}

/// The field counts, for measuring the speed.
#[derive(Default)]
struct Stats {
    /// The loading of the last painting: unpacking and conversion to planes together, then the copy
    /// into the other buffer, in µs.
    unpack: u32,
    c2p: u32,
    /// The UCopList instructions that differ from the program.
    copper_wrong: u32,
    /// The measures per moment of the game: calm, bloom, petals, season change.
    moments: [Moment; 4],
    /// The work of the calm loops, in milliseconds, those that draw and those that do not: for the
    /// median and the 90th percentile.
    calm_rounds: [[u32; ROUND_MS]; 2],
    /// The bare machine's bookkeeping.
    bare: BareStats,
    /// The most petals in flight at once.
    petals_most: usize,
    /// The service ema: drawing a page when it opens, and its values twice a second, in µs.
    tablet_open: Part,
    tablet_update: Part,
}

/// The bare machine's bookkeeping ([`crate::bare`]).
#[derive(Clone, Copy, Default)]
struct BareStats {
    /// The loops played with the machine taken, per moment.
    loops: [u32; 4],
    /// When the reads that follow a painting started, in EClock ticks, until they are over; then
    /// how long they took, in ms: the most and the sum, and how many.
    reads_from: Option<u32>,
    reads_most: u32,
    reads_total: u32,
    reads: u32,
}

/// One loop, in µs, for the report on the console: the parts as they were before the service ema
/// (ADR 0035), so that the measures can be compared with those of before.
#[derive(Clone, Copy)]
struct Round {
    /// The whole work, from the vertical blank.
    work: u32,
    /// The game's ticks, with the chains put in place.
    ticks: u32,
    /// The drawing, in the loops that draw.
    draw: Option<u32>,
    /// The colours and the buffer swap, in the loops that draw.
    colours: u32,
    /// The sprites.
    sprites: u32,
    /// The wait for the blits, the sound and the sway frames, in the loops that draw.
    blits: Option<u32>,
    /// The fields that passed without a loop, by the core's count.
    skipped: u32,
    /// The sprites that reached Chip RAM late.
    late: bool,
}

impl Round {
    /// The loop between `points`, which drew if `drawing`, after `skipped` fields without a loop,
    /// with the sprites `late` or not.
    fn of(points: &Points, drawing: bool, (skipped, late): (u32, bool), frequency: u32) -> Self {
        let micros = |from: u32, to: u32| micros(to.wrapping_sub(from), frequency);
        Self {
            work: micros(points.begin, points.end),
            ticks: micros(points.begin, points.ticked),
            draw: drawing.then(|| micros(points.ticked, points.drawn)),
            colours: micros(points.drawn, points.coloured),
            sprites: micros(points.coloured, points.prepared),
            blits: drawing.then(|| micros(points.prepared, points.end)),
            skipped,
            late,
        }
    }
}

/// The EClock at the edges of the parts of a loop, beside those the loop takes anyway
/// ([`Points`]): taken only while the service ema is open.
#[derive(Clone, Copy, Default)]
struct Stamps {
    /// The chains in Chip RAM, Paula's registers written, the core's ticks done, the buffers
    /// swapped, the sound moved on.
    committed: u32,
    written: u32,
    ticked: u32,
    swapped: u32,
    sounded: u32,
}

/// The EClock at the edges the loop takes anyway.
#[derive(Clone, Copy)]
struct Points {
    begin: u32,
    ticked: u32,
    drawn: u32,
    coloured: u32,
    prepared: u32,
    end: u32,
}

impl Stamps {
    /// The loop for the service ema, every part in every loop: the chains, the banks, the next
    /// chains and the sway frames are the sprites; Paula's registers and the engine the sound; the
    /// drawing has its waits for the buffer and the blitter, and at the season change the new
    /// painting.
    fn parts(&self, points: &Points, frequency: u32, copies: u32, late: bool) -> Sample {
        let span = |from: u32, to: u32| to.wrapping_sub(from);
        let mut parts = [0; PARTS];
        parts[Cost::Game as usize] = span(self.written, self.ticked);
        parts[Cost::Sprites as usize] = span(points.begin, self.committed)
            + span(self.ticked, points.ticked)
            + span(points.coloured, points.prepared)
            + span(self.sounded, points.end);
        parts[Cost::Sound as usize] = span(self.committed, self.written) + span(self.swapped, self.sounded);
        parts[Cost::Draw as usize] = span(points.ticked, points.drawn) + span(points.prepared, self.swapped);
        parts[Cost::Colours as usize] = span(points.drawn, points.coloured);
        Sample {
            work: micros(span(points.begin, points.end), frequency),
            parts: parts.map(|ticks| micros(ticks, frequency)),
            late,
            copies,
        }
    }
}

/// The EClock of `timer`, if `measuring`: the parts of the service ema cost nothing while it is
/// closed.
fn mark(timer: Option<Timer>, measuring: bool) -> u32 {
    match timer {
        Some(timer) if measuring => timer.read_e_clock().0,
        _ => 0,
    }
}

/// The ms after the start of a loop by which the service ema has finished drawing: the field lasts
/// 20.
const TABLET_UNTIL: u32 = 18;
/// The Chip RAM that must stay free when the words of the service ema take theirs while the loader
/// is open: with AROS on the stock A1200 about 137 KB are left then, 45 KB before the loader's
/// pictures moved into `HiraHira.dat`.
const WORDS_SPARE: u32 = 32 * 1024;

/// The milliseconds of the histogram of the loops: the last one holds those above.
const ROUND_MS: usize = 32;

/// The millisecond under which `share` thousandths of the loops of histogram `rounds` fall.
#[inline(never)]
#[optimize(size)]
fn percentile(rounds: &[u32], share: u32) -> u32 {
    let total: u32 = rounds.iter().sum();
    let mut seen = 0;
    for (ms, count) in rounds.iter().enumerate() {
        seen += count;
        if seen * 1000 >= total * share {
            return u32::try_from(ms).unwrap_or(0);
        }
    }
    0
}

/// The measures of a moment of the game, loop by loop.
#[derive(Clone, Copy, Default)]
struct Moment {
    /// The loop runs: one per field, if none is skipped.
    fields: u32,
    /// The fields that passed without a loop.
    skipped: u32,
    /// The fields in which the sprites reached Chip RAM after the dummy line.
    late: u32,
    /// The chains prepared for the wrong parity, redone in a hurry.
    reprepared: u32,
    /// The chains prepared for the wrong parity, shown as they are because there was no time to
    /// redo them before the sprites start.
    crossed: u32,
    /// The work of a loop, after the vertical blank; then its parts, in µs.
    work: Part,
    ticks: Part,
    draw: Part,
    colours: Part,
    sprites: Part,
    /// The wait for the frame's blits, before the buffer swap.
    blits: Part,
}

/// The time of one part of the work, in µs.
#[derive(Clone, Copy, Default)]
struct Part {
    total: u32,
    max: u32,
    count: u32,
}

impl Part {
    fn average(&self) -> u32 {
        self.total / self.count.max(1)
    }
}

impl Part {
    fn add(&mut self, micros: u32) {
        self.total = self.total.saturating_add(micros);
        self.max = self.max.max(micros);
        self.count += 1;
    }
}

/// The whole game, in our own memory: the CLI stack stays small.
#[allow(clippy::struct_excessive_bools, reason = "switches of the command line and states apart")]
struct World {
    gfx: Graphics,
    timer: Option<Timer>,
    game: Game,
    look: Look,
    /// The best seasons, with those of this game.
    seasons: Seasons,
    pace: Pace,
    frames: Frames,
    controls: Controls,
    /// The joystick, what it asks of the cards, and the fields that the last loop took.
    stick: Stick,
    /// The Play button of a CD32 pad, while the port is read from the registers.
    pad: Pad,
    act: Option<Act>,
    passed: u32,
    start: Season,
    shown: usize,
    target: usize,
    fade: Fade,
    redraw: [bool; 2],
    colours: Colours,
    /// The planes under the card of the question, only while it is shown or going away
    /// ([`UNDER_CARD`]). Then the flower sheet, packed ([`World::sheet`]); the painting under the field and the
    /// ema and the field images, planar in Chip RAM ([`Planar`]); the digit images, also in Chip
    /// RAM, with their size in words and rows, made once from the digit sheet
    /// ([`World::build_digits`]).
    under: Option<Memory>,
    planar: Memory,
    glyphs: Memory,
    glyph: (usize, usize),
    sheet: Memory,
    /// The seasons from disk, one at a time, with the colours of the painting on screen.
    loader: Loader,
    /// True if a season could not be read: the game ends.
    unreadable: bool,
    canvas: Owned<Canvas>,
    stats: Stats,
    demo: Option<Demo>,
    /// Grows with every gust and every wave that starts in the core.
    gusts: u32,
    /// The tick of the next gust that crosses the garden, or now while it does, and that of the next
    /// thing that crosses the air, with whether the gust carries it ([`crate::gusts`]).
    gust_at: u32,
    crossing: (u32, bool),
    /// The loop drew a frame ([`World::prepare_petals`]).
    drew: bool,
    bloom: Option<BloomRun>,
    bloom_shown: [Rgb; bloom::COUNT],
    /// The light of the rare blossoms in the lists ([`bloom::breath`]).
    rare_light: u8,
    petals: Petals,
    /// The fields in which the pair's merged bank and the petals wait for their new colours to
    /// arrive.
    merged_wait: u8,
    petal_wait: u8,
    /// How many times the pair takes its colours in each way, for the measures.
    merges: Merges,
    /// The field the chains are ready for.
    prepared: Option<u8>,
    /// How long preparing the chains usually lasts, in EClock ticks: an average.
    sprites_cost: u32,
    field_count: u32,
    /// True if the previous loop put off the drawing ([`World::draw_now`]).
    deferred: bool,
    /// How long a loop that draws usually lasts, after the core's ticks, in EClock ticks: an
    /// average.
    draw_rest: Option<u32>,
    /// `BLTPRI` on for the blit queue (command line `NASTY`).
    nasty: bool,
    /// `PLAIN`: no Hana-fubuki loader while loading and at the season change.
    plain: bool,
    /// The question before quitting: while it is asked the core does not tick.
    question: Question,
    /// Today's garden has met its last gust.
    ended: bool,
    /// The buttons of the loop before, for the timeline.
    held: Buttons,
    /// The debug layer, and the start of the previous loop, in EClock ticks.
    debug: Overlay,
    previous_begin: u32,
    /// The machine the service ema names and the free Chip RAM, in bytes, measured when the
    /// system has the machine: with the screen open and after every season painted.
    machine: Machine,
    chip_free: u32,
    /// The service ema, while it is open.
    tablet: Option<Owned<Open>>,
}

/// A bloom: which gust or wave of the core it belongs to, how many ticks ago it started and how
/// many it lasts, from which tick it has its colours, the link of the chain, the colours it starts
/// from, the kind of every cell the wind blows away (0 if none, otherwise the kind plus one) and
/// how many cells each kind has.
#[derive(Clone, Copy)]
struct BloomRun {
    gust: u32,
    ticks: u16,
    total: u16,
    ready_at: u16,
    chain: u8,
    ready: bool,
    start: [Rgb; bloom::COUNT],
    kinds: [u8; field::CELLS],
    counts: [u8; KINDS],
    /// How far the preparation has got, one step per frame.
    step: Step,
    /// When the last blossom bursts, in ticks of the gust: the flash holds until then.
    last: u16,
    /// The petals each cell lets go of when it bursts, and the ticks of the gust up to which they
    /// have been let go.
    petals: [u8; field::CELLS],
    petals_until: u16,
    /// The sprite channel of the petals, once they have their colours.
    channel: Option<usize>,
    /// How many of the reserved colours it has: one less while a rare blossom has the last.
    slots: usize,
}

/// The steps of preparing the bloom.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The flowers blown away are counted, by kind.
    Scan,
    /// The colours and the bloom map are chosen.
    Map,
    /// The images of the flowers blown away, from the given half of a kind on: kind and half.
    Images(u8),
}

impl BloomRun {
    const fn new(gust: u32, total: u16, chain: u8) -> Self {
        Self {
            gust,
            ticks: 0,
            total,
            ready_at: 0,
            chain,
            ready: false,
            start: [[0; 3]; bloom::COUNT],
            kinds: [0; field::CELLS],
            counts: [0; KINDS],
            step: Step::Scan,
            last: 0,
            petals: [0; field::CELLS],
            petals_until: 0,
            channel: None,
            slots: bloom::COUNT,
        }
    }

    /// The bloom's time since it was ready, with the charge of its cascade, and how long it lasts
    /// from there.
    fn glow(&self, charge: u16) -> bloom::Glow {
        let from = |ticks: u16| ticks.saturating_sub(self.ready_at);
        bloom::Glow {
            ticks: from(self.ticks),
            charge: from(charge),
            hold: from(self.last),
            total: from(self.total).max(1),
        }
    }
}

/// The cells recomposed at most in one frame, besides the full redraw of the painting change.
const CELLS_PER_FRAME: usize = 6;

/// The demo: the reference game, with its buttons tick by tick.
struct Demo {
    buttons: u32,
    ticks: u32,
    fingerprint: Fingerprint,
    /// The rare blossoms born.
    rare: u32,
}

/// What `run` makes for the World.
struct Pieces {
    gfx: Graphics,
    timer: Option<Timer>,
    game: Game,
    start: Season,
    planar: Memory,
    glyphs: Memory,
    glyph: (usize, usize),
    sheet: Memory,
    loader: Loader,
    canvas: Owned<Canvas>,
    demo: bool,
    nasty: bool,
    plain: bool,
}

/// Writes the World into `memory`, from `pieces`, field by field: the colours, with their 10 KB,
/// are mostly zeros, which the cleared memory already has ([`Colours::place`]). As one value the
/// World was built on the stack first, and its colours were a 10 KB constant in the executable.
///
/// # Safety
///
/// `memory` is as large as a World, cleared, ours and not in use.
#[inline(never)]
#[optimize(size)]
unsafe fn place(memory: *mut World, pieces: Pieces) {
    use core::ptr::addr_of_mut;
    let Pieces { gfx, timer, game, start, planar, glyphs, glyph, sheet, loader, canvas, demo, nasty, plain } =
        pieces;
    let shown = look::painting(start);
    // SAFETY: as the caller guarantees; every field is written, the colours by `Colours::place`.
    unsafe {
        addr_of_mut!((*memory).gfx).write(gfx);
        addr_of_mut!((*memory).timer).write(timer);
        addr_of_mut!((*memory).game).write(game);
        addr_of_mut!((*memory).look).write(Look::new());
        addr_of_mut!((*memory).seasons).write(Seasons::default());
        addr_of_mut!((*memory).pace).write(Pace::default());
        addr_of_mut!((*memory).frames).write(Frames::default());
        addr_of_mut!((*memory).controls).write(Controls::default());
        addr_of_mut!((*memory).stick).write(Stick::default());
        addr_of_mut!((*memory).pad).write(Pad::default());
        addr_of_mut!((*memory).act).write(None);
        addr_of_mut!((*memory).passed).write(1);
        addr_of_mut!((*memory).start).write(start);
        addr_of_mut!((*memory).shown).write(shown);
        addr_of_mut!((*memory).target).write(shown);
        addr_of_mut!((*memory).fade).write(Fade::Still);
        addr_of_mut!((*memory).redraw).write([true; 2]);
        Colours::place(addr_of_mut!((*memory).colours));
        addr_of_mut!((*memory).under).write(None);
        addr_of_mut!((*memory).planar).write(planar);
        addr_of_mut!((*memory).glyphs).write(glyphs);
        addr_of_mut!((*memory).glyph).write(glyph);
        addr_of_mut!((*memory).sheet).write(sheet);
        addr_of_mut!((*memory).loader).write(loader);
        addr_of_mut!((*memory).unreadable).write(false);
        addr_of_mut!((*memory).canvas).write(canvas);
        addr_of_mut!((*memory).stats).write(Stats::default());
        addr_of_mut!((*memory).demo).write(demo.then(|| Demo {
            buttons: BUTTONS_SEED,
            ticks: 0,
            fingerprint: Fingerprint::new(),
            rare: 0,
        }));
        addr_of_mut!((*memory).gusts).write(0);
        addr_of_mut!((*memory).gust_at).write(0);
        addr_of_mut!((*memory).drew).write(false);
        addr_of_mut!((*memory).crossing).write((0, false));
        addr_of_mut!((*memory).bloom).write(None);
        addr_of_mut!((*memory).bloom_shown).write([[0; 3]; bloom::COUNT]);
        addr_of_mut!((*memory).rare_light).write(u8::MAX);
        addr_of_mut!((*memory).petals).write(Petals::NEW);
        addr_of_mut!((*memory).merged_wait).write(0);
        addr_of_mut!((*memory).merges).write(Merges::default());
        addr_of_mut!((*memory).petal_wait).write(0);
        addr_of_mut!((*memory).prepared).write(None);
        addr_of_mut!((*memory).sprites_cost).write(0);
        addr_of_mut!((*memory).field_count).write(0);
        addr_of_mut!((*memory).deferred).write(false);
        addr_of_mut!((*memory).draw_rest).write(None);
        addr_of_mut!((*memory).nasty).write(nasty);
        addr_of_mut!((*memory).plain).write(plain);
        addr_of_mut!((*memory).question).write(Question::default());
        addr_of_mut!((*memory).ended).write(false);
        addr_of_mut!((*memory).held).write(Buttons::NONE);
        addr_of_mut!((*memory).debug).write(Overlay::NEW);
        addr_of_mut!((*memory).previous_begin).write(0);
        addr_of_mut!((*memory).machine).write(machine());
        addr_of_mut!((*memory).chip_free).write(exec::avail_mem(exec::MEMF_CHIP));
        addr_of_mut!((*memory).tablet).write(None);
    }
}

/// The position in the core of visible cell `index`, counted from the top left as the stacks.
fn position_of(index: usize) -> Option<Position> {
    let row = VISIBLE_ROWS.checked_sub(1 + u8::try_from(index / COLUMNS).ok()?)?;
    let column = u8::try_from(index % COLUMNS).ok()?;
    Some(Position::new(Column::new(column)?, Row::new(row)?))
}

/// Row `row` of the painting is being painted: the loader, if there is one, hears of it.
fn painted(fubuki: Option<&mut Fubuki>, row: usize) {
    if let Some(fubuki) = fubuki {
        fubuki.painted(u32::try_from(row).unwrap_or(0), display::HEIGHT);
    }
}

/// The season change shows the loader if it takes longer than this, fades included: 3 s.
const LOADER_FIELDS: u32 = 150;
/// The fields of a season change besides the painting and the work after it: the fades out and in,
/// and the switches between the bare machine and the system. Measured: on the 68030 a change takes
/// 2.9 s, of which 1.8 s are the work.
const CHANGE_FIELDS: u32 = 50;

/// A step of the loader, if there is one and its time has come ([`Fubuki::pulse`]).
fn pulse(fubuki: &mut Option<&mut Fubuki>) {
    if let Some(fubuki) = fubuki {
        fubuki.pulse();
    }
}

/// The machine for the service ema: the processor from exec's `AttnFlags`, the ROM from exec's
/// version.
#[optimize(size)]
fn machine() -> Machine {
    /// `AttnFlags` and `lib_Version` of ExecBase.
    const ATTN_FLAGS: usize = 296;
    const VERSION: usize = 20;
    // SAFETY: ExecBase is always there.
    let (flags, version) = unsafe { (peek16(exec::base(), ATTN_FLAGS), peek16(exec::base(), VERSION)) };
    // AROS's exec is version 50 or later, the Kickstarts up to 47 (as `Display::remakes`).
    let aros = version >= 50;
    debug::print(
        b"machine: AttnFlags %lx, exec %ld, AROS %ld\n\0",
        &[u32::from(flags), u32::from(version), u32::from(aros)],
    );
    Machine::new(flags, version, aros)
}

/// How many fields the rows of a painting take on this machine, before they are measured, and the
/// work after them: 2.6 s and 1.4 s on the 68020 of the stock A1200, 1.1 s and 0.5 s from the
/// 68030 on, measured in Copperline with the loader open (ADR 0036).
fn paint_fields() -> (u32, u32) {
    if exec::has_68030() { (55, 25) } else { (130, 72) }
}

/// The 68030's data cache: turned on with `None`, returning the previous bits; put back as it was
/// with those bits. AROS leaves it off, and without it every variable on the stack costs an access
/// to Fast RAM. On the 68020 there is none, and the call does nothing.
fn data_cache(before: Option<u32>) -> u32 {
    let bits = exec::CACRF_ENABLE_D | exec::CACRF_DBE;
    exec::cache_control(before.unwrap_or(bits), bits)
}

/// Waits for the next vertical blank, with the sound told ([`paula::waiting`]); [`paula::write`],
/// after the chains, tells it the wait is over. Before waiting, the living colours of the next
/// field, in the time the loop would spend waiting ([`crate::living::ahead`]).
fn wait_field(display: &mut Display) {
    paula::waiting();
    crate::living::ahead();
    display.wait_field();
}

/// The free Chip RAM and the largest block, on the emulator's console.
fn memory_report(format: &'static [u8]) {
    debug::print(
        format,
        &[exec::avail_mem(exec::MEMF_CHIP), exec::avail_mem(exec::MEMF_CHIP | exec::MEMF_LARGEST)],
    );
}

/// Writes them, with no requester if the disk is protected or full: then they last until the game is
/// left.
#[optimize(size)]
fn write_save(dos: Option<Dos>, save: &Save) {
    let Some(dos) = dos else { return };
    let mut quiet = Quiet::new();
    quiet.on();
    let file = dos.open_new(SAVE);
    let mut written = 0;
    if file != 0 {
        // SAFETY: the file just opened, then closed.
        unsafe {
            written = dos.write(file, &save.bytes());
            dos.close(file);
        }
    }
    quiet.off();
    debug::print(b"save: %ld bytes written\n\0", &[written]);
}

/// The second part of the program: from the pond to a game and back, until Quit; the demo plays once,
/// and so does the game if the pond does not open. Called by the first part ([`crate::start`]).
///
/// # Safety
///
/// `start` is the first part's, which waits until this returns.
#[unsafe(no_mangle)]
#[inline(never)]
#[optimize(size)]
pub unsafe extern "C" fn hirahira_game(start: *mut Start) -> i32 {
    // SAFETY: as the caller guarantees.
    let start = unsafe { &mut *start };
    let mut first = true;
    // Today's garden has just ended: the pond comes back with its table.
    let mut of_day = None;
    loop {
        let before = start.kept;
        let (result, again) = round(start, first, &mut of_day);
        if start.kept != before && !start.arguments.demo {
            write_save(start.host.dos, &start.kept);
        }
        if !again {
            return result;
        }
        first = false;
    }
}

/// The title screen from its pictures, `file`, with memory of its own that goes back before the game
/// takes any: opened behind the loader, which goes on until it is ready, then fades to the washi from
/// which the pond appears. Meanwhile the disk reads the first season. None if it does not open: then
/// the game starts without it.
#[optimize(size)]
fn title(start: &mut Start, file: &Memory, loader: &mut Loader) -> Option<Pond> {
    let Host { gfx, intuition, .. } = start.host;
    let (fubuki, painting) = (&mut start.fubuki, start.painting);
    loader.start_ahead(painting);
    let pulse = &mut || {
        loader.poll();
        fubuki.iter_mut().for_each(|fubuki| fubuki.pulse());
    };
    let pond = Pond::open(gfx, intuition, file.bytes(), fubuki::WASHI[painting], pulse)?;
    if let Some(fubuki) = fubuki {
        fubuki.finish();
    }
    if !pond.show() {
        return None;
    }
    trace::mark(b"pond", None);
    Some(pond)
}

/// The pond and a game: the return code, and whether to go back to the pond. The `first` time the
/// loader is on the screen and the theme plays; then both the sounds and the pond are read again.
/// `of_day` is the day of today's garden, if it has been played to its end.
#[optimize(size)]
fn round(start: &mut Start, first: bool, of_day: &mut Option<Date>) -> (i32, bool) {
    let host = start.host;
    let Host { dos, gfx, intuition, joystick, timer, .. } = host;
    let arguments = start.arguments;
    let demo = arguments.demo;
    let say = &|text: &[u8]| host.say(text);
    let season = Season::on(0, if demo { arguments.start() } else { today(dos) });
    start.painting = look::painting(season);
    let pictures = if first || start.again().is_some() { start.arrived(b"pond-read") } else { None };
    let Some(Ok(mut loader)) = dos.map(Loader::open) else {
        say(b"HiraHira cannot open HiraHira.dat next to it.\n\0");
        return (RETURN_FAIL, false);
    };
    let mut again = false;
    let pond = pictures.and_then(|file| title(start, &file, &mut loader));
    // The loader leaves only now that the pond is in front, or that there is none.
    start.fubuki = None;
    let kept = &mut start.kept;
    let mut play = Play::Endless;
    if let Some(mut pond) = pond {
        let stick = || {
            joystick.map_or_else(read_registers, |joystick| Joystick::from_port(joystick.read_joy_port(1)))
        };
        let shown = of_day.take();
        let Some(chosen) = pond.choose(stick, || loader.poll(), timer, kept, shown) else {
            drop(pond);
            paula::stop();
            return (RETURN_OK, false);
        };
        play = chosen;
        again = true;
    }
    let Some(memory) = Owned::<World>::room() else {
        say(b"HiraHira is out of memory.\n\0");
        return (RETURN_FAIL, false);
    };
    let canvas = Canvas::new();
    let sheet = Memory::new(SHEET_CELLS * PackedCell::BYTES, exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
    let (glyph, chip) = chip_blocks();
    let cache = data_cache(None);
    // The demo plays the reference game, whose rules are the core's own.
    let rules = match play {
        Play::Endless if demo && !arguments.garden => Rules::default(),
        Play::Endless => kept.rules(),
        Play::Today(_) => Rules::today(),
    };
    let seed = play.seed().unwrap_or_else(|| if demo { SEED } else { host.seed() });
    let result = match (Game::new(rules, seed), canvas, sheet, chip) {
        (Ok(game), Some(canvas), Some(sheet), (Some(planar), Some(glyphs))) => {
            let pieces = Pieces {
                gfx,
                timer,
                game,
                start: season,
                planar,
                glyphs,
                glyph,
                sheet,
                loader,
                canvas,
                demo,
                nasty: arguments.nasty,
                plain: arguments.plain,
            };
            // SAFETY: our memory, as large as a World, which `place` writes whole.
            let mut world = unsafe {
                place(memory.at(0), pieces);
                Owned::<World>::new(memory)
            };
            world.seasons = Seasons::new(match play {
                Play::Endless => kept.best,
                Play::Today(day) => {
                    trace::event(b"today", b"seed", seed);
                    kept.garden.of(day)
                }
            });
            let result = world.play(intuition, joystick, say);
            let best = world.seasons.best;
            match play {
                Play::Endless => kept.best = best,
                Play::Today(day) => {
                    kept.garden.keep(day, best);
                    *of_day = world.ended.then_some(day);
                }
            }
            kept.sound = !paula::muted();
            result
        }
        (Err(_), _, _, _) => RETURN_FAIL,
        _ => {
            say(b"HiraHira is out of memory.\n\0");
            RETURN_FAIL
        }
    };
    data_cache(Some(cache));
    // Paula goes back, if the game did not get to play.
    paula::stop();
    (result, again && result == RETURN_OK)
}

/// The brightness of a colour, as the eye sees it, to order the tones.
fn luma(rgb: Rgb) -> u32 {
    2 * u32::from(rgb[0]) + 5 * u32::from(rgb[1]) + u32::from(rgb[2])
}

/// The light, body and shadow tones of the pixels counted in `usage`, colours shifted by one:
/// among the colours used by at least 3 % of the pixels, the lightest, the most used and the
/// darkest. As fixed colours.
fn tones_of(usage: &[u32; 64], shifted: &[Rgb; 64]) -> [u8; 3] {
    let total: u32 = usage[1..].iter().sum();
    let used = (1..64).filter(|&colour| usage[colour] > 0 && usage[colour] * 100 >= total * 3);
    let light = used.clone().max_by_key(|&colour| luma(shifted[colour])).unwrap_or(1);
    let body = used.clone().max_by_key(|&colour| usage[colour]).unwrap_or(1);
    let shadow = used.min_by_key(|&colour| luma(shifted[colour])).unwrap_or(1);
    [light, body, shadow].map(|colour| u8::try_from(colour - 1).unwrap_or(0))
}

/// The centre on the screen of cell `index` of the field, from the top left.
fn centre_of(index: usize) -> (i16, i16) {
    let (row, column) = (index / COLUMNS, index % COLUMNS);
    (
        FIELD.x + i16::try_from(column).unwrap_or(0) * CELL_WIDTH + CELL_WIDTH / 2,
        FIELD.y + i16::try_from(row).unwrap_or(0) * CELL_HEIGHT + CELL_HEIGHT / 2,
    )
}

/// The colours the petals have.
fn tones(colours: &Colours) -> [Rgb; 3] {
    let [body, light, shadow] = [0, 1, 2].map(|tone| colours.sprites[PETAL_TONES.start + tone]);
    [body, light, shadow]
}

/// The row of the flower sheet for a frame.
const fn frame_row(frame: Frame) -> usize {
    match frame {
        Frame::Open => 0,
        Frame::TwoThirds => 1,
        Frame::OneThird => 2,
        Frame::Bud => 3,
        Frame::Turned30 => 4,
        Frame::Turned60 => 5,
    }
}

/// The millionths of a second of `ticks` of the EClock at `frequency`: thousandths and remainder
/// apart, because multiplying by a thousand first overflowed after six seconds.
fn micros(ticks: u32, frequency: u32) -> u32 {
    let per_milli = (frequency / 1000).max(1);
    (ticks / per_milli).saturating_mul(1000) + ticks % per_milli * 1000 / per_milli
}

impl World {
    #[optimize(size)]
    fn play(&mut self, intuition: Intuition, joystick: Option<LowLevel>, say: &dyn Fn(&[u8])) -> i32 {
        // The screen opens first, all washi, the pointer too, before the painting's colours are
        // read: the loader opens after it and comes to the front, so that with AROS the chips are
        // set up for the loader, the screen opened last.
        self.colours.veil = fubuki::WASHI[self.shown % 4];
        self.colours.level = 0;
        self.colours.palette.fill(&[], 0, self.colours.veil);
        self.build_digits();
        memory_report(b"chip free before the screen %ld, largest %ld\n\0");
        // The display stays where `Display::open` wrote it, in its `Result`: moved out, its
        // kilobyte was on the stack two and three times over.
        let mut opened =
            Display::open(self.gfx, intuition, &self.colours.palette, &mut self.colours.program, self.nasty);
        let display = match &mut opened {
            Ok(display) => display,
            Err(problem) => {
                say(display_problem(*problem));
                return RETURN_FAIL;
            }
        };
        if !display.has_sprites() {
            drop(opened);
            say(b"HiraHira needs sprites 2 to 6.\n\0");
            return RETURN_FAIL;
        }
        memory_report(b"chip free with the screen %ld, largest %ld\n\0");
        self.chip_free = exec::avail_mem(exec::MEMF_CHIP);
        // The loader, Hana-fubuki, in front while the season is read and painted (ADR 0036).
        let mut fubuki = (!self.plain)
            .then(|| {
                let read = &mut |pieces: &mut [(u32, &mut [u8])]| self.loader.read_pictures(pieces);
                Fubuki::open(self.gfx, intuition, self.timer, self.shown, 0, read)
            })
            .flatten();
        if let Some(fubuki) = &mut fubuki {
            (fubuki.estimate.paint_fields, fubuki.estimate.after_rows) = paint_fields();
        }
        self.stamp(b"start: loader open at %ld ms\n\0");
        if !self.bring_season(fubuki.as_mut()) {
            drop(fubuki);
            drop(opened);
            say(b"HiraHira cannot read HiraHira.dat.\n\0");
            return RETURN_FAIL;
        }
        self.find_extras();
        // The words of the service ema, after the painting and before the next season, if the
        // memory is there with the loader open.
        self.loader.want_words(WORDS_SPARE);
        self.stamp(b"start: season read, extras found at %ld ms\n\0");
        memory_report(b"chip free with the screen and the loader %ld, largest %ld\n\0");
        // `Display::open` has made the copper program with black colours: now the season's, at
        // level 0, all the washi.
        self.load_colours(None);
        self.colours.dirty = true;
        self.stats.copper_wrong = display.copper_mismatches(&self.colours.program);
        self.paint(display, fubuki.as_mut());
        // The first frame ready in both buffers before showing the screen, still the washi; then
        // it fades in.
        for _ in 0..2 {
            display.wait_safe();
            self.draw(display);
            self.flush_colours(display);
            display.swap();
        }
        self.stamp(b"start: painted and drawn at %ld ms\n\0");
        if let Some(fubuki) = &mut fubuki {
            fubuki.finish();
        }
        drop(fubuki);
        self.breathe();
        self.reserve_extras();
        // The words of the service ema, if there was no memory for them while the loader was open.
        self.loader.want_words(0);
        // The season's music takes over from the theme at its next chord.
        paula::begin(self.start.after(self.game.seasons_passed()));
        let shown = display.show();
        self.stamp(b"start: shown at %ld ms\n\0");
        trace::mark(b"game", None);
        trace::flush();
        memory_report(b"chip free in play %ld, largest %ld\n\0");
        if shown.is_err() {
            drop(opened);
            say(b"HiraHira cannot find its bitplanes in the copper lists of the system.\n\0");
            return RETURN_FAIL;
        }
        let fmode = display.fmode();
        debug::print(b"fmode %lx (ffffffff: never written)\n\0", &[fmode.map_or(u32::MAX, u32::from)]);
        // With Kickstart 3.1 the system leaves the sprites 16 wide: our list widens them.
        if let Some(fmode) = fmode
            && fmode & chipset::SPRITE_WIDTH != chipset::SPRITE_WIDTH
        {
            self.colours.program.widen_sprites(fmode);
            self.colours.dirty = true;
        }
        self.fade = Fade::In(0);
        // During the game the game goes ahead of input.device (priority 20): at the vertical blank
        // the sprite chains are written at once, before the dummy line, and not after the system's
        // work, which with AROS made them arrive late in one field out of seven. The system still
        // runs, when the game waits for the vertical blank or the blitter, every field.
        let task = exec::this_task();
        let priority = exec::set_task_pri(task, GAME_PRIORITY);
        let result = self.run_fields(display, joystick);
        self.release_bare(display);
        paula::stop();
        let _ = exec::set_task_pri(task, priority);
        if self.unreadable {
            drop(opened);
            say(b"HiraHira cannot read HiraHira.dat.\n\0");
            return RETURN_FAIL;
        }
        self.report();
        // The emulator's console writes the lines a little later: wait a few fields.
        for _ in 0..10 {
            self.gfx.wait_tof();
        }
        drop(opened);
        result
    }

    /// After the core's ticks: one step of the reading from disk, then the machine to the game in
    /// the calm and back to the system for the season change. True if a key read meanwhile ends
    /// the game.
    fn steer_bare(&mut self, display: &mut Display) -> bool {
        self.loader.poll();
        self.reads_over();
        if self.fade != Fade::Still {
            self.release_bare(display);
            return false;
        }
        self.take_bare(display)
    }

    /// Takes the machine ([`crate::bare`]), if the game may: with the colours still, no key held
    /// down and no read from disk in flight. True if a key read meanwhile ends the game.
    fn take_bare(&mut self, display: &mut Display) -> bool {
        if crate::bare::active()
            || !crate::bare::requested()
            || self.fade != Fade::Still
            || !display.no_key_held()
            || self.loader.reading()
        {
            return false;
        }
        display.queue().wait();
        self.gfx.wait_blit();
        exec::forbid();
        // After Forbid() Intuition sends no more keys: the ones that came meanwhile are read now,
        // and if one of them is still held down the system keeps the machine.
        if self.read_keys(display) {
            exec::permit();
            return true;
        }
        let now = self.eclock();
        // SAFETY: inside Forbid, with the blit queue empty and the keys read.
        let taken =
            display.no_key_held() && unsafe { crate::bare::take(self.gfx.0, display.system_lists(), now) };
        if taken {
            debug::print(b"bare: taken at %ld ms\n\0", &[self.micros(now) / 1000]);
        } else {
            exec::permit();
        }
        false
    }

    /// Gives the system back the machine, if the game has it: after the blit queue, which the
    /// game's interrupt runs.
    fn release_bare(&self, display: &mut Display) {
        if !crate::bare::active() {
            return;
        }
        display.queue().wait();
        let timer = self.timer;
        crate::bare::release(move || timer.map_or(0, |timer| timer.raw_e_clock().0));
        debug::print(b"bare: given back at %ld ms\n\0", &[self.micros(self.eclock()) / 1000]);
    }

    /// The EClock, if `measuring`.
    fn mark(&self, measuring: bool) -> u32 {
        mark(self.timer, measuring)
    }

    fn eclock(&self) -> u32 {
        self.timer.map_or(0, |timer| timer.read_e_clock().0)
    }

    /// The time, in ms from the EClock's start, on the emulator's console with `format`.
    fn stamp(&self, format: &'static [u8]) {
        debug::print(format, &[self.micros(self.eclock()) / 1000]);
    }

    fn micros(&self, ticks: u32) -> u32 {
        micros(ticks, self.timer.map_or(709_379, |timer| timer.read_e_clock().1))
    }

    /// The painting of season `shown`, with the screen dark: unpacked row by row into the ring,
    /// which is in the buffer on screen, black; each row converted straight to planes in the back
    /// buffer, then copied with the blitter into the other one. The blitter also copies the painting
    /// under the field and under the ema into the game's Chip RAM; of the chunky only the part under
    /// the card of the question is kept, and the planes under the service ema. The veil is the average colour of the painting under the field, one
    /// pixel in four, taken while the rows go by.
    #[optimize(size)]
    fn paint(&mut self, display: &mut Display, mut fubuki: Option<&mut Fubuki>) {
        // SAFETY: season `shown` is in the block, brought by `bring_season`, and nothing else
        // arrives in the block until `start`, at the end, when its bytes are no longer needed.
        let season = unsafe { self.loader.season() };
        let [painting, blossoms, sprites, plants] = assets::parts(self.shown, season);
        let Some(painting) = Painting::parse(painting) else {
            return;
        };
        let begin = self.eclock();
        let back = display.bit_map(display.back());
        // SAFETY: the buffer is a 640 × 512 BitMap with 6 planes.
        let planes = unsafe { Planes::of(back) };
        let mut tablet = self.tablet.as_mut();
        let front = display.surface(1 - display.back());
        // SAFETY: the buffer on screen, black, contiguous because interleaved; at the end it is
        // rewritten in full with the blitter.
        let buffer = unsafe { core::slice::from_raw_parts_mut(front.base as *mut u8, UNPACK_BUFFER) };
        let (field_x, field_y) = (usize::from(FIELD.x.cast_unsigned()), usize::from(FIELD.y.cast_unsigned()));
        let mut veil = Sampled::new();
        let _ = unpack_rows(painting.packed, buffer, SCREEN, |row, pixels| {
            painted(fubuki.as_deref_mut(), row);
            planes.write(pixels, SCREEN, (0, row), SCREEN_WORDS, 1);
            if let Some(open) = &mut tablet {
                open.keep(row, &planes);
            }
            if (field_y..field_y + field::HEIGHT).contains(&row) && (row - field_y) % 4 == 0 {
                let under = pixels.get(field_x..field_x + field::WIDTH).unwrap_or(&[]);
                veil.add(&painting, row, under.iter().step_by(4).copied());
            }
        });
        self.canvas.veil = veil.average(&painting);
        self.keep_under_card(&planes);
        // The plants, over the painting that is under them, before anything is drawn on it.
        let _ = unpack(plants, self.canvas.plants.images_mut());
        self.canvas.plants.plant(|slot, row, plane| planes.plant(slot, row, plane, None));
        let unpacked = self.eclock();
        let front_map = display.bit_map(1 - display.back());
        // SAFETY: two 640 × 512 BitMaps with 6 planes, and the one on screen is black.
        unsafe {
            self.gfx.blt_bit_map(
                back,
                (0, 0),
                front_map,
                (0, 0),
                (display::WIDTH, display::HEIGHT),
                graphics::MINTERM_COPY,
            );
        }
        self.gfx.wait_blit();
        let back = display.surface(display.back());
        let (under_field, under_ema) = self.under_surfaces();
        let all = (0xFFFF, 0xFFFF);
        let field_word = field_x / 16;
        let (ema_x, ema_y) =
            (usize::from(EMA_CHANGING.x.cast_unsigned()), usize::from(EMA_CHANGING.y.cast_unsigned()));
        let queue = display.queue();
        queue.push(Blit::copy(
            Spot { surface: back, word: field_word, y: field_y },
            Spot { surface: under_field, word: 0, y: 0 },
            field::WIDTH / 16,
            field::HEIGHT,
            all,
        ));
        queue.push(Blit::copy(
            Spot { surface: back, word: ema_x / 16, y: ema_y },
            Spot { surface: under_ema, word: 0, y: 0 },
            EMA_WIDTH / 16,
            EMA_ROWS,
            all,
        ));
        queue.run();
        self.stats.unpack = self.micros(unpacked.wrapping_sub(begin));
        self.stats.c2p = self.micros(self.eclock().wrapping_sub(unpacked));
        debug::print(
            b"painting %ld: unpack and c2p %ld us, copy %ld us\n\0",
            &[u32::try_from(self.shown).unwrap_or(0), self.stats.unpack, self.stats.c2p],
        );
        // The cells the game draws, already on their palettes and in nibbles: straight into the
        // block, which has room for them alone.
        if let Some(cells) = Cells::parse(blossoms).filter(|cells| {
            [cells.cell.0, cells.cell.1, cells.cells, cells.colours].map(usize::from)
                == [SIDE, SIDE, SHEET_CELLS, PALETTE]
        }) {
            let _ = unpack(cells.packed, self.sheet.bytes_mut());
        }
        let banks = Banks::parse(sprites);
        if let Some(banks) = &banks
            && banks.bytes() == FRAME_BYTES
        {
            for (offset, rgb) in self.colours.flowers.iter_mut().enumerate() {
                *rgb = match offset % 16 {
                    0 => [0; 3],
                    slot => banks.colour(offset / 16, slot - 1),
                };
            }
        }
        // The flowers for the sprites: all the frames already planar, unpacked once for the
        // season.
        self.canvas.unpack_frames(banks.as_ref(), &mut fubuki);
        pulse(&mut fubuki);
        self.capture(&painting, &mut fubuki);
        // The block is free: the coming season arrives while the game runs.
        let next = look::painting(self.start.after(self.game.seasons_passed().saturating_add(1)));
        self.loader.start(next);
        // The sway frames of the new season, from the second disk: until they arrive, none.
        if let Some(extras) = self.loader.extras() {
            extras.start(self.shown);
        }
        self.canvas.swaying.season = None;
        self.stats.bare.reads_from = Some(self.eclock());
        self.chip_free = exec::avail_mem(exec::MEMF_CHIP);
    }

    /// A new painting while the card of the question is shown, or going away: what is under it is
    /// now this one, from the planes of `planes`.
    fn keep_under_card(&self, planes: &Planes) {
        if let Some(under) = &self.under {
            planes.card_planes(under.start(), false);
        }
    }

    /// If the reads that followed the painting are over: how long they took.
    fn reads_over(&mut self) {
        let Some(from) = self.stats.bare.reads_from else {
            return;
        };
        if self.loader.reading() {
            return;
        }
        let ms = self.micros(self.eclock().wrapping_sub(from)) / 1000;
        let bare = &mut self.stats.bare;
        bare.reads_from = None;
        bare.reads_most = bare.reads_most.max(ms);
        bare.reads_total = bare.reads_total.saturating_add(ms);
        bare.reads += 1;
    }

    /// Looks for the extras of the second disk, after the first season of disk 1 has arrived, and
    /// with them takes the Chip RAM of the sway frames: without one or the other the game plays as
    /// with disk 1 alone.
    #[inline(never)]
    #[optimize(size)]
    fn find_extras(&mut self) {
        let Some(extras) = self.loader.find_extras(offset(0, SWAY_IMAGES * IMAGE_BYTES)) else {
            debug::print(b"extras: none\n\0", &[]);
            return;
        };
        let (_, bytes) = extras.images();
        debug::print(
            b"extras: found in place %ld, section block %ld bytes, sway frames %ld bytes of Chip RAM\n\0",
            &[extras.place, extras.size(), bytes],
        );
    }

    /// The memory of the extras, once the loader has closed: from then on their frames are read.
    #[optimize(size)]
    fn reserve_extras(&mut self) {
        let Some(extras) = self.loader.extras() else {
            return;
        };
        if extras.reserve() {
            let (images, _) = extras.images();
            self.canvas.sway_at = images;
        } else {
            debug::print(b"extras: no memory for the sway frames\n\0", &[]);
        }
    }

    /// The sway frames of the season, if they have arrived: what [`World::prepare_pair`] needs to
    /// choose among them.
    fn sway_ready(&self) -> Option<SwayChoice> {
        let swaying = &self.canvas.swaying;
        (swaying.season == Some(self.shown)).then_some(SwayChoice {
            slots: swaying.slots,
            angles: swaying.angles,
            count: swaying.count.min(SWAY_ANGLES),
        })
    }

    /// The time left before the next field: first the sound, which must keep its time
    /// ([`World::sound_step`]), then the sway frames ([`World::sway_step`]). When the sound was done,
    /// if `measuring`.
    fn spare_time(
        &mut self,
        drawing: bool,
        (begin, prepared): (u32, u32),
        frequency: u32,
        measuring: bool,
    ) -> u32 {
        if paula::on() {
            self.sound_step(drawing, (begin, prepared), frequency);
        }
        let sounded = self.mark(measuring);
        self.sway_step(drawing, begin, frequency);
        sounded
    }

    /// The sound moved on by the fields passed ([`paula::advance`]), at the end of a loop, by as many
    /// as, started at `begin` and with its sprites prepared at `prepared`, it still has the time for
    /// before the next field; in the season change; or by one if the sound is about to fall behind.
    /// Without sound it is not called.
    #[inline(never)]
    #[optimize(size)]
    fn sound_step(&mut self, drawing: bool, (begin, prepared): (u32, u32), frequency: u32) {
        let behind = paula::behind_now();
        if behind == 0 {
            return;
        }
        // In the calm, only in the time left before the next field, with a quarter of it to spare:
        // a loop that ran past the field because of the sound skipped a field; one field when it is
        // about to fall so far behind that the interrupt would move it on. In the season change
        // every loop draws: the sound goes on at the end of each, three fields at most, rather than
        // in the interrupt, where it would delay the task.
        let fields = if self.fade == Fade::Still {
            let spare = ((frequency / 50) * 3 / 4).saturating_sub(prepared.wrapping_sub(begin));
            let fields = behind.min(spare / paula::cost().max(1));
            if fields > 0 {
                fields
            } else if behind >= paula::FALLBACK - 1 {
                1
            } else {
                return;
            }
        } else {
            behind.min(3)
        };
        paula::advance(fields);
        if !drawing {
            paula::cost_was(self.eclock().wrapping_sub(prepared) / fields);
        }
    }

    /// One step of the sway frames, at the end of every loop: the reading from the second disk,
    /// the places of the kinds of the pair and of the next one, and one frame unpacked, if a place
    /// is not shown, the loop did not draw and, started at `begin`, still has the time for it
    /// before the next field. On the stock A1200 a frame costs a few milliseconds, and unpacking
    /// one in every loop that does not draw added several hundred skipped fields to the calm.
    #[inline(never)]
    fn sway_step(&mut self, drawing: bool, begin: u32, frequency: u32) {
        let Some(extras) = self.loader.extras() else {
            return;
        };
        extras.poll();
        let canvas = &mut *self.canvas;
        let swaying = &mut canvas.swaying;
        let Some(section) = extras.sway(self.shown) else {
            return;
        };
        if swaying.season != Some(self.shown) {
            if usize::from(section.side) != SIDE || usize::from(section.words) != BANKED_WORDS {
                return;
            }
            swaying.season = Some(self.shown);
            swaying.slots = Slots::NEW;
            swaying.angles = core::array::from_fn(|index| section.angle(index));
            swaying.count = section.count().min(sway::MOST);
            sway::order(&swaying.angles[..swaying.count], &mut swaying.order);
            debug::print(
                b"extras: the sway frames of painting %ld have arrived\n\0",
                &[u32::try_from(self.shown).unwrap_or(0)],
            );
        }
        let pair = match self.game.phase() {
            Phase::Playing(pair) => Some(pair.kinds()),
            _ => None,
        };
        let next = self.game.next_pairs().first().copied();
        let wanted = [
            pair.map(|kinds| kinds.pivot.index()),
            pair.map(|kinds| kinds.satellite.index()),
            next.map(|kinds| kinds.pivot.index()),
            next.map(|kinds| kinds.satellite.index()),
        ];
        swaying.slots.assign(wanted);
        let start = self.timer.map_or(0, |timer| timer.read_e_clock().0);
        let spare = (frequency / 50) * 4 / 5;
        if drawing || start.wrapping_sub(begin).saturating_add(swaying.cost) > spare {
            return;
        }
        let order = &swaying.order[..swaying.count];
        let Some((slot, kind, angle)) = swaying.slots.next(wanted, order) else {
            return;
        };
        let first = offset(canvas.sway_at, slot * SWAY_ANGLES * IMAGE_BYTES);
        let shown = |at: &Option<u32>| {
            at.is_some_and(|at| (first..offset(first, SWAY_ANGLES * IMAGE_BYTES)).contains(&at))
        };
        if canvas.flower_at.iter().any(shown) {
            // The place still has the frames of a flower shown: later.
            return;
        }
        if angle < SWAY_ANGLES {
            let index = slot * SWAY_ANGLES + angle;
            // SAFETY: the place is not shown, nor chosen until the frame is unpacked.
            unsafe {
                unpack_image(
                    section.packed(usize::from(kind), angle),
                    offset(canvas.sway_at, index * IMAGE_BYTES),
                    &mut canvas.sway_extents[index],
                );
            }
            swaying.unpacked += 1;
            // At most a field: one wrong reading of the clock would leave a cost that never fits again,
            // and no other frame would be unpacked to correct it.
            let cost = self.timer.map_or(0, |timer| timer.read_e_clock().0).wrapping_sub(start);
            let cost = cost.min(frequency / 50);
            swaying.cost = (swaying.cost.saturating_mul(7).saturating_add(cost) / 8).max(1);
        }
        swaying.slots.done(slot, angle);
    }

    /// Season `shown` in the block, read if needed, and the head of its painting in the colours.
    /// False if it cannot be read.
    #[optimize(size)]
    fn bring_season(&mut self, fubuki: Option<&mut Fubuki>) -> bool {
        if let Some(fubuki) = fubuki {
            let from = fubuki.estimate.fields;
            // When the pieces arrived, and how many bytes then: from the second, the speed of the
            // disk, without the wait for the first bytes; the rest arrives in one packet, at that
            // speed.
            let mut pieces: [Option<(u32, u32)>; 2] = [None; 2];
            loop {
                match self.loader.arrived(self.shown) {
                    Ok(true) => break,
                    Ok(false) => {
                        let (arrived, total) = self.loader.progress();
                        let now = fubuki.estimate.fields;
                        match pieces {
                            [None, _] if arrived > 0 => pieces[0] = Some((now, arrived)),
                            [Some((_, first)), None] if arrived > first => pieces[1] = Some((now, arrived)),
                            _ => {}
                        }
                        if let [Some((at, first)), Some((then, second))] = pieces {
                            let rate = (second - first, (then - at).max(1));
                            fubuki.estimate.rate = Some(rate);
                            let guess = second + (now - then) * rate.0 / rate.1;
                            let guess = guess.min(total - 1);
                            fubuki.estimate.read = (guess, total - guess);
                        } else {
                            fubuki.estimate.read = (arrived, total - arrived);
                        }
                        self.gfx.wait_tof();
                        let progress = fubuki.estimate.progress();
                        fubuki.tick(progress);
                    }
                    Err(_) => return false,
                }
            }
            let (arrived, _) = self.loader.progress();
            fubuki.estimate.read = (arrived, 0);
            debug::print(
                b"loader: read %ld bytes in %ld fields\n\0",
                &[arrived, fubuki.estimate.fields.saturating_sub(from)],
            );
        }
        let Ok(season) = self.loader.wait(self.shown) else {
            return false;
        };
        let [painting, ..] = assets::parts(self.shown, season);
        let Some(parsed) = Painting::parse(painting) else {
            return false;
        };
        let head = painting.len() - parsed.packed.len();
        self.loader.keep_head(head)
    }

    /// The planar painting under the field and under the ema, in Chip RAM.
    fn under_surfaces(&self) -> (Surface, Surface) {
        let base = self.planar.start() as u32;
        #[allow(clippy::cast_possible_truncation, reason = "30 and 16 bytes")]
        (
            Surface { base: base + Planar::FIELD as u32, row_bytes: Planar::FIELD_ROW as u16 },
            Surface { base: base + Planar::EMA as u32, row_bytes: Planar::EMA_ROW as u16 },
        )
    }

    /// The field images in `range`, from the flower sheet, in Chip RAM: their lines `lines`.
    #[optimize(size)]
    fn build_cookies(&mut self, range: core::ops::Range<usize>, lines: core::ops::Range<usize>) {
        let canvas = &mut *self.canvas;
        let base = self.planar.start();
        let sheet = cells(&self.sheet);
        let frost = (FROST_COLUMN, frame_row(Frame::Bud));
        for index in range {
            // The cell, and the bloom's colours for the flowers blown away.
            let ((column, row), map) = match index {
                index if index < BLOSSOMS => {
                    let frame = FIELD_FRAMES[index % FIELD_FRAMES.len()];
                    ((index / FIELD_FRAMES.len() % PLACES, frame_row(frame)), None)
                }
                index if index == BLOSSOMS => (frost, None),
                index if index < SETTLED => ((RARE_COLUMN, frame_row(RARE_FRAMES[index - RARES])), None),
                index => {
                    let cell = match index - SETTLED {
                        FROST_KIND => frost,
                        RARE_KIND => (RARE_COLUMN, frame_row(Frame::Open)),
                        place => (place, frame_row(Frame::Open)),
                    };
                    (cell, Some(&canvas.bloom_map))
                }
            };
            let Some(cell) = sheet_cell(column, row).and_then(|cell| sheet.get(cell)) else {
                continue;
            };
            // The image, and the mask: its own, or for a flower blown away that of the same kind at
            // rest, made with the season.
            let (at, shape, own) = if index < Planar::MASKED {
                let at = Planar::COOKIES + index * Planar::COOKIE;
                (at, at + Planar::IMAGE, true)
            } else {
                let shaped = match index - SETTLED {
                    FROST_KIND => BLOSSOMS,
                    RARE_KIND => RARES,
                    place => place * FIELD_FRAMES.len(),
                };
                let at = Planar::BLOWN + (index - Planar::MASKED) * Planar::IMAGE;
                (at, Planar::COOKIES + shaped * Planar::COOKIE + Planar::IMAGE, false)
            };
            // SAFETY: the block is Planar::SIZE long, and the blitter does not read it now: the queue
            // is waited for before every buffer swap, and the images are redone only before drawing.
            let image = unsafe { core::slice::from_raw_parts_mut(base.add(at), Planar::IMAGE) };
            // A row at a time, from the packed cell, with the colours already through the map and
            // the mask in them; the pixels right of the flower stay transparent.
            let mut colours = cell.opaque(map);
            if index == RARES {
                // Its gold breathes, in a colour of its own.
                for colour in &mut colours {
                    if *colour == bloom::RARE_GOLD | blitter::OPAQUE {
                        *colour = bloom::RARE_SLOT as u8 | blitter::OPAQUE;
                    }
                }
            }
            let mut line = [0; CELL_PIXELS];
            let images = image.as_chunks_mut::<{ Cookie::LINE }>().0.iter_mut().enumerate();
            for (y, image) in images.skip(lines.start).take(lines.len()) {
                if let Some(flower) = line.first_chunk_mut() {
                    cell.row(y, &colours, flower);
                }
                // SAFETY: the row of the image's own mask, inside the block, as above.
                let mask = own.then(|| unsafe {
                    &mut *base.add(shape + y * Cookie::LINE).cast::<[u8; Cookie::LINE]>()
                });
                Cookie::line(&line, image, mask);
            }
            #[allow(clippy::cast_possible_truncation, reason = "Chip RAM addresses and sizes")]
            {
                canvas.cookies[index] = Cookie {
                    image: base as u32 + at as u32,
                    mask: base as u32 + shape as u32,
                    words: CELL_WORDS as u16,
                    rows: SIDE as u16,
                };
            }
        }
    }

    /// The landing squares in Chip RAM: the mask, and for each place the solid colour of its light
    /// tone, one of the colours of the season's flowers.
    fn build_squares(&mut self) {
        let canvas = &mut *self.canvas;
        let base = self.planar.start();
        let at = |offset: usize, bytes: usize| {
            // SAFETY: inside the block, Planar::SIZE long; the blitter does not read it now, as in
            // `build_cookies`.
            unsafe { core::slice::from_raw_parts_mut(base.add(offset), bytes) }
        };
        Square::mask(at(Planar::MASKS, Square::MASK_BYTES));
        for (place, square) in canvas.squares.iter_mut().enumerate() {
            let offset = Planar::SOLIDS + place * Square::SOLID_BYTES;
            Square::solid(at(offset, Square::SOLID_BYTES), canvas.tones[place][0]);
            #[allow(clippy::cast_possible_truncation, reason = "Chip RAM addresses")]
            {
                *square =
                    Square { mask: base as u32 + Planar::MASKS as u32, solid: base as u32 + offset as u32 };
            }
        }
    }

    /// The half stems in Chip RAM, each with its mask.
    #[optimize(size)]
    fn build_stems(&mut self) {
        let canvas = &mut *self.canvas;
        let mut offset = Planar::STEMS;
        for (stage, (index, side)) in
            (0..STAGES).flat_map(|stage| Side::ALL.into_iter().enumerate().map(move |side| (stage, side)))
        {
            let ((word, top), (words, rows)) = (side.corner(), side.size());
            let bytes = Cookie::bytes(words, rows);
            // SAFETY: inside the block, Planar::SIZE long; the blitter does not read it now, as in
            // `build_cookies`.
            let block =
                unsafe { core::slice::from_raw_parts_mut(self.planar.start().add(offset), 2 * bytes) };
            let (image, mask) = block.split_at_mut(bytes);
            for y in 0..rows {
                let line = core::array::from_fn(|x| match side.tone(stage, x, top + y) {
                    0 => 0,
                    tone => stems::COLOUR + tone - 1 | blitter::OPAQUE,
                });
                let (mut whole, mut covered) = ([0; Cookie::LINE], [0; Cookie::LINE]);
                Cookie::line(&line, &mut whole, Some(&mut covered));
                // Of every plane, the words of the half.
                for plane in 0..blitter::DEPTH {
                    let from = (plane * CELL_WORDS + word) * 2;
                    let to = (y * blitter::DEPTH + plane) * words * 2;
                    image[to..to + words * 2].copy_from_slice(&whole[from..from + words * 2]);
                    mask[to..to + words * 2].copy_from_slice(&covered[from..from + words * 2]);
                }
            }
            #[allow(clippy::cast_possible_truncation, reason = "Chip RAM addresses and sizes")]
            {
                let image = self.planar.start() as u32 + offset as u32;
                canvas.stems[index][stage] =
                    Cookie { image, mask: image + bytes as u32, words: words as u16, rows: rows as u16 };
            }
            offset += 2 * bytes;
        }
    }

    /// The digit images, from the digit sheet, in Chip RAM: once, at the start, the same in every
    /// season. The sheet is unpacked into memory of its own, given back at once.
    #[optimize(size)]
    fn build_digits(&mut self) {
        let (Some(metrics), Some(sheet)) =
            (Metrics::parse(assets::metrics()), Sheet::parse(assets::digits()))
        else {
            return;
        };
        let Some(mut digits) = Memory::new(sheet.pixels(), exec::MEMF_PUBLIC | exec::MEMF_CLEAR) else {
            return;
        };
        if unpack(sheet.packed, digits.bytes_mut()).is_none() {
            return;
        }
        let (words, rows) = self.glyph;
        let cell = (usize::from(metrics.cell.0), usize::from(metrics.cell.1));
        let bytes = Cookie::bytes(words, rows);
        let base = self.glyphs.start();
        let canvas = &mut *self.canvas;
        for (index, character) in (b'0'..=b'9').enumerate() {
            let Some(((cx, cy), _)) = metrics.glyph(character) else {
                continue;
            };
            let at = usize::from(cy) * sheet.width() + usize::from(cx);
            let pixels = digits.bytes().get(at..).unwrap_or(&[]);
            // SAFETY: the block has room for DIGITS images with masks; the blitter does not read it.
            let (image, mask) = unsafe {
                (
                    core::slice::from_raw_parts_mut(base.add(2 * index * bytes), bytes),
                    core::slice::from_raw_parts_mut(base.add((2 * index + 1) * bytes), bytes),
                )
            };
            Cookie::build(image, mask, (pixels, sheet.width()), (cell.0, cell.1.min(rows)), words, None);
            #[allow(clippy::cast_possible_truncation, reason = "Chip RAM addresses and sizes")]
            {
                canvas.digit_cookies[index] = Cookie {
                    image: base as u32 + (2 * index * bytes) as u32,
                    mask: base as u32 + ((2 * index + 1) * bytes) as u32,
                    words: words as u16,
                    rows: rows as u16,
                };
            }
        }
    }

    /// The painting's colours and what the game derives from the season: the flowers colour by
    /// colour for the sprites, the tones of each kind, the light and the veil for the bloom.
    fn capture(&mut self, painting: &Painting, fubuki: &mut Option<&mut Fubuki>) {
        let canvas = &mut *self.canvas;
        canvas.composed.fill(None);
        canvas.settled = false;
        canvas.unsettled = [true; field::CELLS];
        canvas.synced = [false; 2];
        canvas.shifted = [[0; 3]; 64];
        for (colour, rgb) in canvas.shifted.iter_mut().skip(1).take(FIXED).enumerate() {
            *rgb = painting.fixed(colour);
        }
        canvas.distances.fill(&canvas.shifted);
        let sheet = cells(&self.sheet);
        let cell = |column: usize, row: usize| sheet_cell(column, row).and_then(|cell| sheet.get(cell));
        canvas.usage = [[0; 64]; PLACES];
        canvas.open_usage = [[0; 64]; KINDS];
        for index in 0..PLACES * FRAMES {
            pulse(fubuki);
            let (place, frame) = (index % PLACES, index / PLACES);
            if let Some(cell) = cell(place, frame) {
                if frame == 0 {
                    // The open flower, counted once for both.
                    cell.count(&mut canvas.open_usage[place]);
                    for (total, open) in canvas.usage[place].iter_mut().zip(&canvas.open_usage[place]) {
                        *total += open;
                    }
                } else {
                    cell.count(&mut canvas.usage[place]);
                }
            }
        }
        if let Some(frost) = cell(FROST_COLUMN, frame_row(Frame::Bud)) {
            frost.count(&mut canvas.open_usage[FROST_KIND]);
        }
        if let Some(rare) = cell(RARE_COLUMN, frame_row(Frame::Open)) {
            rare.count(&mut canvas.open_usage[RARE_KIND]);
        }
        // The banks of the pairs of two kinds: the colours used by the two places together, in an
        // order that does not matter.
        for pivot in 0..PLACES {
            for satellite in pivot + 1..PLACES {
                pulse(fubuki);
                let mut usage = canvas.usage[pivot];
                for (count, more) in usage.iter_mut().zip(&canvas.usage[satellite]) {
                    *count += more;
                }
                let bank = Bank::choose(&usage, &canvas.distances);
                canvas.banks[pivot * PLACES + satellite] = bank;
                canvas.banks[satellite * PLACES + pivot] = bank;
            }
        }
        for (tones, usage) in canvas.tones.iter_mut().zip(&canvas.open_usage) {
            *tones = tones_of(usage, &canvas.shifted);
        }
        canvas.light = bloom::mix(painting.fixed(2), [255, 250, 235], 128);
        canvas.bank_for = None;
        canvas.flowers = [None; 2];
        self.bloom = None;
        pulse(fubuki);
        self.build_cookies(0..SETTLED, 0..SIDE);
        pulse(fubuki);
        self.build_squares();
        self.build_stems();
        pulse(fubuki);
        // The colours: the fixed ones, and the band sets in the copper.
        for (index, rgb) in self.colours.screen.iter_mut().take(FIXED).enumerate() {
            *rgb = painting.fixed(index);
        }
        for (rgb, green) in self.colours.screen[usize::from(stems::COLOUR)..].iter_mut().zip(stems::GREENS) {
            *rgb = green;
        }
        self.colours.dirty = true;
    }

    /// The table of the breathing light of the painting shown (ADR 0037), once the loader has
    /// closed: it stands still until the fade in is over.
    fn breathe(&self) {
        if let Some(painting) = Painting::parse(self.loader.head()) {
            crate::living::prepare(&painting, self.shown);
        }
    }

    /// Puts the colours, at the fade's light, into the copper program and into the palette; with
    /// `list`, into that list too.
    #[optimize(size)]
    fn load_colours(&mut self, list: Option<Words>) {
        let Some(painting) = Painting::parse(self.loader.head()) else {
            return;
        };
        let colours = &mut self.colours;
        let level = colours.level;
        // The fixed colours, the bloom and the two groups of the painting: the rest is black.
        let mut all = [[0_u8; 3]; copper::PAINTING_FIRST + 2 * copper::GROUP];
        for (slot, rgb) in all.iter_mut().zip(&colours.screen) {
            *slot = *rgb;
        }
        // The painting's colours as the living colours show them, at the levels they have now,
        // so that the fade multiplies the animated value (ADR 0037); without them as painted.
        let painted =
            |set| -> [Rgb; copper::GROUP] { core::array::from_fn(|index| painting.colour(set, index)) };
        // The first band, in the system palette: the copper reloads it the same at the top.
        for (slot, set) in copper::sets_in_band(0).into_iter().enumerate() {
            let rgbs = crate::living::words(set)
                .map_or_else(|| painted(set), |words| words.map(crate::living::unpack));
            for (index, rgb) in rgbs.into_iter().enumerate() {
                all[copper::colour_of(slot, index)] = rgb;
            }
        }
        colours.palette.fill(&all, level, colours.veil);
        let light = Veil::new(colours.veil, level);
        for set in 0..copper::SETS {
            match crate::living::words(set) {
                Some(words) => colours.program.light_set(set, Group::Packed(&words), light, list),
                None => colours.program.light_set(set, Group::Rgb(&painted(set)), light, list),
            }
        }
        colours.copper_colours(true, list);
    }

    /// Shows the back buffer; the living colours run again, or go on running, if the list it brings
    /// is at full light.
    fn swap(&self, display: &mut Display) {
        display.swap();
        crate::living::run(self.colours.level == 16);
    }

    /// If the colours changed, brings them into the `UCopList` and into the system palette: they
    /// reach the screen with the next buffer swap.
    fn flush_colours(&mut self, display: &mut Display) {
        if self.colours.dirty {
            // In a fade the living colours stand still, before its first list is written; they
            // start again once the list at full light is on screen, after the swap.
            if self.colours.level != 16 {
                crate::living::run(false);
            }
            // In a list with the program's instructions the colours go straight into their words:
            // on the stock A1200 writing the whole list cost half a field in each step of a fade.
            let words = display.colour_words(&self.colours.program);
            self.load_colours(words);
            let change = if words.is_some() { Recolour::Written } else { Recolour::All };
            display.recolour(&self.colours.program, change);
            self.colours.dirty = false;
            self.colours.copper = false;
            self.colours.loads = 2;
        } else if self.colours.copper {
            self.colours.copper_colours(false, None);
            display.recolour(&self.colours.program, Recolour::Copper);
            self.colours.copper = false;
        }
        // Where `LoadRGB32` remakes the system lists, as with AROS, for a field the screen shows
        // one colour alone, grey in a fade to the washi: in a fade only the copper changes
        // the colours, and the system palette follows at its ends.
        let fading = display.remakes() && !matches!(self.colours.level, 0 | 16);
        if self.colours.loads > 0 && !fading {
            display.load(&self.colours.palette);
            self.colours.loads -= 1;
        }
    }

    /// The measures of a loop, in the game's moment, for the report.
    fn record(&mut self, round: &Round, (reprepared, crossed): (bool, bool)) {
        self.stats.bare.loops[self.moment() as usize] += u32::from(crate::bare::active());
        let moment = &mut self.stats.moments[self.moment() as usize];
        moment.fields += 1;
        moment.skipped += round.skipped;
        moment.late += u32::from(round.late);
        moment.reprepared += u32::from(reprepared);
        moment.crossed += u32::from(crossed);
        moment.work.add(round.work);
        moment.ticks.add(round.ticks);
        if let Some(draw) = round.draw {
            moment.draw.add(draw);
            moment.colours.add(round.colours);
        }
        moment.sprites.add(round.sprites);
        if self.moment() == overlay::Moment::Calm {
            let ms = usize::try_from(round.work / 1000).unwrap_or(ROUND_MS).min(ROUND_MS - 1);
            self.stats.calm_rounds[usize::from(round.draw.is_none())][ms] += 1;
        }
        let moment = &mut self.stats.moments[self.moment() as usize];
        if let Some(blits) = round.blits {
            moment.blits.add(blits);
        }
    }

    /// The service ema's part of a loop, out of the loop's code: closed, the loop pays only for the
    /// test that leads here.
    #[cold]
    #[inline(never)]
    #[optimize(size)]
    fn serve(
        &mut self,
        display: &mut Display,
        (stamps, points): (&Stamps, &Points),
        (begin, frequency): (u32, u32),
        late: bool,
    ) {
        let copies = display.take_copies();
        self.tablet_step(begin, frequency);
        self.measure(&stamps.parts(points, frequency, copies, late), begin, frequency);
    }

    /// A loop for the service ema, which started at `begin`: twice a second its values change.
    fn measure(&mut self, sample: &Sample, begin: u32, frequency: u32) {
        if !self.debug.record(sample, begin.wrapping_sub(self.previous_begin), frequency) {
            return;
        }
        let state = State {
            moment: self.moment(),
            petals: u32::try_from(self.petals.live()).unwrap_or(0),
            voices: paula::voices(),
            chip: self.chip_free / 1024,
            stack: stack::used(),
        };
        self.debug.finish(&state, frequency);
        if let Some(open) = &mut self.tablet {
            open.tablet.update(&self.debug.values);
        }
    }

    /// The service ema draws what waits, its page or the slots whose values changed, a band of
    /// rows at a time, with what the loop that started at `begin` leaves of the field: a band
    /// starts only if, at the cost of the dearest of late ([`Band`]), it ends [`TABLET_UNTIL`] ms
    /// after the start at the latest. On the stock A1200 a band costs a few ms, on the 68030 about
    /// one.
    fn tablet_step(&mut self, begin: u32, frequency: u32) {
        let until = frequency / 1000 * TABLET_UNTIL;
        if let Some(open) = &mut self.tablet
            && let Open { tablet, pieces: Some(pieces), band, .. } = &mut **open
        {
            while tablet.waiting() {
                let from = mark(self.timer, true);
                if !band.fits(from.wrapping_sub(begin), until) {
                    band.waited();
                    break;
                }
                if !tablet.step(pieces, self.machine) {
                    break;
                }
                let cost = mark(self.timer, true).wrapping_sub(from);
                band.drawn(cost);
                self.stats.tablet_update.add(micros(cost, frequency));
            }
        }
    }

    /// The keys pressed since the previous loop: D for the debug layer, M for the sound, Q and the
    /// answers for the question, the rest for the controls. True if the game ends: yes to the
    /// question, or no memory to ask it.
    fn read_keys(&mut self, display: &mut Display) -> bool {
        // The card has gone from both buffers: what was under it is given back, with the system.
        if self.under.is_some() && !self.question.is_open() && self.canvas.question_stale == [false; 2] {
            self.release_bare(display);
            self.under = None;
        }
        if let Some(act) = self.act.take() {
            let before = self.question.card();
            let step = self.question.act(act);
            if self.follow(display, before, step) {
                return true;
            }
        }
        while let Some(code) = display.next_key() {
            if code == overlay::KEY {
                self.toggle_debug(display);
                trace::event(b"service", b"page", self.debug.mode as u32);
                continue;
            }
            if code == paula::KEY {
                paula::toggle();
                trace::event(b"sound", b"on", u32::from(!paula::muted()));
                if self.question.row().is_some() && self.show_question(display) {
                    return true;
                }
                continue;
            }
            let before = self.question.card();
            let step = self.question.key(code);
            if step == question::Step::Pass {
                self.controls.key(code);
            } else if self.follow(display, before, step) {
                return true;
            }
        }
        false
    }

    /// Follows what a key or the joystick did to the cards, of which `before` was in front. True if the
    /// game ends.
    #[cold]
    #[inline(never)]
    #[optimize(size)]
    fn follow(&mut self, display: &mut Display, before: Option<Card>, step: question::Step) -> bool {
        let card = self.question.card();
        if before != card {
            let shown = |which| u32::from(card == Some(which));
            trace::event(b"question", b"open", shown(Card::Quit));
            trace::event(b"pause", b"on", shown(Card::Pause));
            trace::event(b"menu", b"open", shown(Card::Menu));
        }
        match step {
            question::Step::Shown | question::Step::Resumed => self.show_question(display),
            question::Step::Sound => {
                paula::toggle();
                trace::event(b"sound", b"on", u32::from(!paula::muted()));
                self.show_question(display)
            }
            question::Step::Quit => true,
            question::Step::Pass | question::Step::Ignored => false,
        }
    }

    fn run_fields(&mut self, display: &mut Display, joystick: Option<LowLevel>) -> i32 {
        let frequency = self.timer.map_or(709_379, |timer| timer.read_e_clock().1);
        loop {
            if self.read_keys(display) {
                return RETURN_OK;
            }
            let stick = joystick
                .filter(|_| !crate::bare::active())
                .map(|joystick| self.pad.seen(Joystick::from_port(joystick.read_joy_port(1))))
                .unwrap_or_else(|| self.pad.read(read_registers(), pad_report));
            // What it asks of the cards waits for the next loop: the core has to see the second button,
            // which turns the pair back, before the menu opens.
            let (stick, act) = self.stick.read(stick, self.passed, self.question.is_open());
            self.act = act;
            let buttons = self.controls.buttons(stick);
            if buttons != self.held {
                self.held = buttons;
                trace::event(b"buttons", b"held", u32::from(buttons.bits()));
            }
            self.prepare_late(display);
            wait_field(display);
            let begin = self.eclock();
            // The parts for the service ema, only while it is open ([`Stamps`]).
            let measuring = self.debug.mode != Mode::Off;
            let mut stamps = Stamps::default();
            let parity = Display::parity();
            let crossed = self.prepared == Some(parity ^ 1) && !self.reprepare_fits(display, frequency);
            let reprepared = self.prepared != Some(parity) && !crossed;
            // After a skipped field the chains are redone in a hurry, if there is time before the
            // sprites start ([`World::reprepare_fits`]): first the pair and the squares, written at
            // once, so that they do not arrive late; then the petals, which cost more.
            if reprepared {
                self.prepare_pair(parity);
            }
            let late = self.commit_pair(display);
            if reprepared {
                self.prepare_petals(parity);
            }
            let canvas = &mut *self.canvas;
            let mut petals = [Write::Keep; CHANNELS];
            petals[PETALS] = canvas.writes[PETALS];
            let _ = display.commit(&petals, &canvas.chains, &mut self.colours.program);
            stamps.committed = mark(self.timer, measuring);
            paula::write();
            stamps.written = mark(self.timer, measuring);
            for (shown, write) in canvas.shown.iter_mut().zip(&canvas.writes) {
                shown.apply(write);
            }
            self.prepared = None;
            let fields = self.timer.map_or(1, |timer| {
                let (now, frequency) = timer.read_e_clock();
                self.frames.passed(now, frequency / 50)
            });
            self.passed = fields;
            // While the question is asked, or the game is paused, it stands still: the fields go on, the core waits.
            let fields = if self.question.is_open() { 0 } else { fields };
            for _ in 0..fields {
                for _ in 0..self.pace.ticks() {
                    if let Some(result) = self.tick(buttons) {
                        return result;
                    }
                }
            }
            stamps.ticked = self.mark(measuring);
            self.release_banks(display);
            if self.steer_bare(display) {
                return RETURN_OK;
            }
            let ticked = self.eclock();
            let (mut drawn, mut coloured) = (ticked, ticked);
            let drawing = self.draw_now(ticked.wrapping_sub(begin), frequency);
            if drawing {
                display.wait_safe();
                self.fade_step(display);
                if self.unreadable {
                    return RETURN_FAIL;
                }
                self.draw(display);
                drawn = self.eclock();
                self.flush_colours(display);
                coloured = self.eclock();
            }
            // The sprites of the next field while the blitter finishes the frame.
            self.merged_wait = self.merged_wait.saturating_sub(1);
            self.petal_wait = self.petal_wait.saturating_sub(1);
            self.release_banks(display);
            // Only in the season change, and only if this field's chains did not arrive late: then
            // the channels would still show the previous variants.
            let ahead = self.fade != Fade::Still && !late;
            self.drew = drawing;
            self.prepare_sprites(parity ^ 1, display, ahead);
            self.prepared = Some(parity ^ 1);
            let prepared = self.eclock();
            if drawing {
                self.swap(display);
            }
            stamps.swapped = self.mark(measuring);
            // The sound and the sway frames last, in the time left before the next field.
            stamps.sounded = self.spare_time(drawing, (begin, prepared), frequency, measuring);
            let end = self.eclock();
            let cost = prepared.wrapping_sub(coloured);
            self.sprites_cost = self.sprites_cost.saturating_mul(7).saturating_add(cost) / 8;
            let points = Points { begin, ticked, drawn, coloured, prepared, end };
            let round = Round::of(&points, drawing, (fields.saturating_sub(1), late), frequency);
            if drawing {
                let rest = end.wrapping_sub(ticked);
                self.draw_rest = Some(self.draw_rest.map_or(rest, |average| (average * 7 + rest) / 8));
            }
            self.record(&round, (reprepared, crossed));
            if measuring {
                self.serve(display, (&stamps, &points), (begin, frequency), late);
            }
            self.previous_begin = begin;
        }
    }

    /// True if the chains for this field can still be redone before the sprites start, by how long
    /// preparing them usually lasts. If not, those ready for the other parity are shown: on the
    /// screen the pair moves by one line of the interlaced frame for a field, while redone late it
    /// would stay where it was for a field. On the stock A1200 redoing them never fits; on the
    /// 68030 almost always.
    fn reprepare_fits(&self, display: &Display, frequency: u32) -> bool {
        // A field is 313 lines, a fiftieth of the EClock frequency; a second at most.
        let lines = self.sprites_cost.min(frequency) * 313 / (frequency / 50).max(1);
        lines + REPREPARE_MARGIN < display.lines_to_sprites()
    }

    /// True if this loop draws: one in two. If, however, the core's ticks have already taken much
    /// of the field, `elapsed` EClock ticks since the vertical blank, as when a pair lands, the
    /// frame passes to the next loop, once only, and from there it starts again one in two. Only
    /// where the drawing usually fits in the field: on the stock A1200 it would not help.
    fn draw_now(&mut self, elapsed: u32, frequency: u32) -> bool {
        self.field_count = self.field_count.wrapping_add(1);
        if self.field_count % 2 != 0 {
            return false;
        }
        let ms = frequency / 1000;
        let fits = self.draw_rest.is_some_and(|rest| rest < ms * DRAW_FITS_MS);
        if !self.deferred && fits && elapsed > ms * DEFER_AFTER_MS {
            self.deferred = true;
            self.field_count = self.field_count.wrapping_sub(1);
            return false;
        }
        self.deferred = false;
        true
    }

    /// A tick of the core. In the demo the buttons are those of the reference game, and after its
    /// 20 000 ticks it exits: 0 if the fingerprint is the Mac's, 10 if not.
    fn tick(&mut self, buttons: Buttons) -> Option<i32> {
        // Today's garden ends when its last gust has carried it away.
        if self.ended && self.game.phase() != Phase::Sweeping {
            return Some(RETURN_OK);
        }
        let buttons = match &mut self.demo {
            Some(demo) => reference_buttons(&mut demo.buttons),
            None => buttons,
        };
        // The events are read where the core keeps them, and a new gust is told by its event, as
        // the core enters a gust only with `Cleared` or `SeasonOver`: copying the events and the
        // phase before and after, with its mask of the cells, cost three memcpy per tick on the
        // stock A1200.
        let events: *const Events = self.game.step(buttons);
        // SAFETY: the events stay in the game, which from here to the end of `observe` is only read.
        let events = unsafe { &*events };
        let mut season_changed = false;
        let mut gust = false;
        for event in events.iter() {
            season_changed |= event == Event::SeasonChanged;
            if event == Event::SeasonOver {
                self.seasons.over(self.game.score());
                self.ended = self.game.rules().pairs != 0;
                if self.ended {
                    trace::event(b"garden", b"score", self.game.score());
                }
            }
            if event == Event::RareBorn {
                trace::event(b"rare", b"born", 1);
            }
            gust |= matches!(event, Event::Cleared { .. } | Event::SeasonOver);
            paula::event(event, self.start.after(self.game.seasons_passed()));
            if let Some(demo) = &mut self.demo {
                demo.rare += u32::from(event == Event::RareBorn);
                event.hash(&mut demo.fingerprint);
            }
        }
        self.look.observe(events.iter(), &self.game);
        if gust {
            self.gusts = self.gusts.wrapping_add(1);
        }
        self.bloom_tick();
        self.petals.tick();
        if self.look.ticks() >= self.crossing.0 {
            self.cross_air();
        }
        // While the season changes the plants stay as they are: the garden is already the next one's.
        if self.fade == Fade::Still && !season_changed {
            self.canvas.plants.grow(self.game.grown(), self.game.rules().garden, self.look.ticks());
        }
        if season_changed {
            self.target = look::painting(self.start.after(self.game.seasons_passed()));
            if self.fade == Fade::Still && self.target != self.shown {
                paula::calm(false);
                self.colours.veil = fubuki::WASHI[self.target % 4];
                self.fade = Fade::Out(0);
                self.stamp(b"change: fade out from %ld ms\n\0");
            }
        }
        let demo = self.demo.as_mut()?;
        demo.ticks += 1;
        if demo.ticks < TICKS {
            return None;
        }
        let fingerprint = seal(&self.game, core::mem::take(&mut demo.fingerprint));
        let reference = self.game.rules().garden == 0;
        if reference {
            debug::print(b"demo %08lx want %08lx\n\0", &[fingerprint, REFERENCE_FINGERPRINT]);
        } else {
            let (born, seasons) = (demo.rare, u32::from(self.game.seasons_passed()));
            debug::print(
                b"demo with a garden: %08lx, rare blossoms born %ld, seasons %ld, score %ld\n\0",
                &[fingerprint, born, seasons, self.game.score()],
            );
        }
        let merges = self.merges;
        debug::print(
            b"pair banks: fields %ld, with changes %ld, mid line %ld; frames taken %ld\n\0",
            &[merges.fields, merges.split, merges.mid_line, self.canvas.unpacked],
        );
        debug::print(
            b"pair banks: lines without a point %ld, fields merged %ld, merged not ready %ld (pairs %ld)\n\0",
            &[merges.blind, merges.merged, merges.early, merges.pairs],
        );
        debug::print(b"pair banks: block changes %ld, most %ld\n\0", &[merges.blocks, merges.most]);
        Some(if !reference || fingerprint == REFERENCE_FINGERPRINT { RETURN_OK } else { RETURN_ERROR })
    }

    /// A step of the season change: all the colours fade out, the painting is changed with the
    /// screen black, and they fade back in.
    fn fade_step(&mut self, display: &mut Display) {
        self.fade = match self.fade {
            Fade::Still => Fade::Still,
            Fade::Out(frame) if frame < FADE_FRAMES => {
                self.colours.level = 16 - ((frame + 1) * 16 / FADE_FRAMES).min(16);
                self.colours.dirty = true;
                Fade::Out(frame + 1)
            }
            Fade::Out(_) => {
                self.shown = self.target;
                self.stamp(b"change: faded out at %ld ms\n\0");
                // The system palette all washi, before a screen opens over it.
                self.colours.level = 0;
                self.load_colours(None);
                display.load(&self.colours.palette);
                // The season is read and painted with the system; the table of the breathing light
                // gives its memory to the loader.
                crate::living::release();
                self.release_bare(display);
                // The loader of the new season, in front while it is read and painted, if the game
                // has to wait for the disk, or if the whole change takes more than 3 s: always on the
                // stock A1200, not on the 68030 (ADR 0036). Without it, or without Chip RAM for it,
                // the washi alone.
                let (rows, after) = paint_fields();
                let long = !matches!(self.loader.arrived(self.shown), Ok(true))
                    || rows + after + CHANGE_FIELDS > LOADER_FIELDS;
                let mut fubuki = (!self.plain && long)
                    .then(|| {
                        Fubuki::open(
                            self.gfx,
                            display.intuition(),
                            self.timer,
                            self.shown,
                            1 + self.shown % 4,
                            &mut |pieces: &mut [(u32, &mut [u8])]| self.loader.read_pictures(pieces),
                        )
                    })
                    .flatten();
                if let Some(fubuki) = &mut fubuki {
                    (fubuki.estimate.paint_fields, fubuki.estimate.after_rows) = (rows, after);
                }
                self.stamp(b"change: loader open at %ld ms\n\0");
                memory_report(b"chip free at the change %ld, largest %ld\n\0");
                if !self.bring_season(fubuki.as_mut()) {
                    self.unreadable = true;
                    return;
                }
                self.paint(display, fubuki.as_mut());
                self.stamp(b"change: work done at %ld ms\n\0");
                if let Some(mut fubuki) = fubuki {
                    fubuki.finish();
                    // Closed before the screen comes back to the front: closing it remakes the
                    // system's lists, and the places for the buffers with them.
                    drop(fubuki);
                    if display.show().is_err() {
                        debug::print(b"change: the screen came back without its copper\n\0", &[]);
                    }
                }
                self.breathe();
                // The petals of the season before end here, with the screen dark, and with them the
                // colours of their kind.
                self.petals.clear();
                // The rare blossom takes the gold of the new season before the fade in.
                self.rare_light = u8::MAX;
                self.stamp(b"change: painted at %ld ms\n\0");
                memory_report(b"chip free in play %ld, largest %ld\n\0");
                // The new painting is in both buffers, with nothing on top.
                let canvas = &mut *self.canvas;
                canvas.drawn.repaint();
                canvas.synced = [false; 2];
                canvas.ema.repaint();
                canvas.ema_synced = [false; 2];
                self.redraw = [true; 2];
                Fade::Dark(0)
            }
            Fade::Dark(frame) if frame < 2 => Fade::Dark(frame + 1),
            Fade::Dark(_) => {
                self.stamp(b"change: fade in from %ld ms\n\0");
                Fade::In(0)
            }
            Fade::In(frame) if frame < FADE_FRAMES => {
                self.colours.level = ((frame + 1) * 16 / FADE_FRAMES).min(16);
                self.colours.dirty = true;
                Fade::In(frame + 1)
            }
            Fade::In(_) => {
                self.stamp(b"change: faded in at %ld ms\n\0");
                trace::mark(b"season-shown", None);
                if self.target == self.shown {
                    paula::calm(true);
                    Fade::Still
                } else {
                    Fade::Out(0)
                }
            }
        };
    }

    /// A tick of the bloom: its time, the core's from the start of the gust, and the petals of the
    /// cells that burst.
    fn bloom_tick(&mut self) {
        if self.bloom.is_none() {
            return;
        }
        let gust = self.gust();
        let elapsed = self.game.progress().elapsed;
        let Some(run) = &mut self.bloom else {
            return;
        };
        if Some(run.gust) != gust {
            // The gust is over: the colours still fade towards the veil.
            run.ticks = run.ticks.saturating_add(1).min(run.total);
            return;
        }
        run.ticks = elapsed.min(run.total);
        if run.step != Step::Scan && run.ticks >= run.petals_until {
            self.blow_petals();
        }
    }

    /// The gust that crosses the garden bends the blossoms at the top and the plants. While the game
    /// has a gust of its own they stay as they are.
    #[inline(never)]
    #[optimize(size)]
    fn bend(&mut self) {
        let now = self.look.ticks();
        self.gust_at = gusts::next(now);
        let leans = gusts::leans(now);
        let canvas = &mut *self.canvas;
        canvas.plants.bend(leans);
        if canvas.cells.bend(leans, &mut canvas.frame_stacks, &mut canvas.unsettled) {
            canvas.settled = false;
        }
    }

    /// Something of the season sets out across the air, when it is time and the game is calm.
    #[inline(never)]
    #[optimize(size)]
    fn cross_air(&mut self) {
        let now = self.look.ticks();
        let (at, gust) = core::mem::replace(&mut self.crossing, gusts::crossing(now));
        if at == 0 || self.fade != Fade::Still || self.bloom.is_some() {
            return;
        }
        #[allow(clippy::cast_possible_truncation, reason = "from 0 to 3")]
        let season = (self.shown % 4) as u8;
        if self.petals.cross(season, gust) {
            self.colours.sprites[PETAL_TONES].copy_from_slice(&petals::AIR[usize::from(season)]);
            self.colours.copper = true;
            self.petal_wait = 4;
        }
    }

    /// The gust or wave in progress in the core, if any.
    fn gust(&self) -> Option<u32> {
        matches!(self.game.phase(), Phase::Clearing(_) | Phase::Sweeping).then_some(self.gusts)
    }

    /// Which cells of a bloom let go of petals, and how many: of the kind with the most cells, two
    /// per cell, one if there are many cells, and with many more cells only some, evenly, so
    /// that they are never more than [`petals::MAX`].
    fn choose_petals(run: &mut BloomRun) {
        let Some(most) = (0..KINDS).filter(|&kind| run.counts[kind] > 0).max_by_key(|&kind| run.counts[kind])
        else {
            return;
        };
        let cells = usize::from(run.counts[most]);
        let each: u8 = if cells * 2 <= petals::MAX { 2 } else { 1 };
        let stride = (cells * usize::from(each)).div_ceil(petals::MAX).max(1);
        let wanted = u8::try_from(most + 1).unwrap_or(0);
        let chosen =
            run.kinds.iter().enumerate().filter(|(_, kind)| **kind == wanted).map(|(index, _)| index);
        for index in chosen.step_by(stride) {
            run.petals[index] = each;
        }
        // A rare blossom gathered lets go of its pollen.
        if run.counts[RARE_KIND] > 0 {
            for (petals, _) in run.petals.iter_mut().zip(&run.kinds).filter(|(_, kind)| **kind == RARE) {
                *petals = POLLEN;
            }
        }
    }

    /// The petals of the cells of the bloom that burst since the last time, following the cascade,
    /// on sprite 6 with the colours of the kind with the most cells, given at the first.
    fn blow_petals(&mut self) {
        let Some(run) = &mut self.bloom else {
            return;
        };
        let (from, to) = (run.petals_until, run.ticks);
        run.petals_until = to + 1;
        let channel = if let Some(channel) = run.channel {
            channel
        } else {
            let Some(most) =
                (0..KINDS).filter(|&kind| run.counts[kind] > 0).max_by_key(|&kind| run.counts[kind])
            else {
                return;
            };
            let kind = match most {
                FROST_KIND => Kind::Frost,
                RARE_KIND => Kind::Rare,
                place => Kind::Blossom(u8::try_from(place).unwrap_or(0)),
            };
            let (channel, recoloured) = self.petals.claim(kind);
            if recoloured {
                let canvas = &mut *self.canvas;
                let [light, body, shadow] = canvas.tones[most];
                for (rgb, tone) in self.colours.sprites[PETAL_TONES].iter_mut().zip([body, light, shadow]) {
                    *rgb = canvas.shifted[usize::from(tone) + 1];
                }
                self.colours.copper = true;
                self.petal_wait = 4;
            }
            run.channel = Some(channel);
            channel
        };
        let cascade = &self.canvas.cascade;
        for (index, &each) in run.petals.iter().enumerate().filter(|(_, each)| **each > 0) {
            let Some(position) = position_of(index) else {
                continue;
            };
            let start = cascade.burst(position).start;
            if start < from || start > to {
                continue;
            }
            if run.kinds[index] == RARE {
                self.petals.gild(tones(&self.colours));
                crate::living::gleam();
            }
            let centre = centre_of(index);
            for _ in 0..each {
                self.petals.spawn(channel, centre);
            }
        }
        self.stats.petals_most = self.stats.petals_most.max(self.petals.live());
    }

    /// How each core cell the wind carries away is drawn at this moment of the bloom: at rest
    /// until the wind reaches it and the colours of the bloom are ready, lit up until it bursts,
    /// then gone. Without a bloom of the gust in progress the gust's cells stay at rest.
    fn winds(&self, gust: Option<u32>) -> [Wind; GAME_CELLS] {
        let mut winds = [Wind::Rest; GAME_CELLS];
        let Some(run) = self.bloom.as_ref().filter(|run| gust.is_some() && Some(run.gust) == gust) else {
            return winds;
        };
        // Only the cells with a flower the wind carries away: the others are drawn as they are.
        for (index, _) in run.kinds.iter().enumerate().filter(|(_, kind)| **kind > 0) {
            let Some(position) = position_of(index) else {
                continue;
            };
            let at = usize::from(position.row.index()) * COLUMNS + usize::from(position.column.index());
            let burst = self.canvas.cascade.burst(position);
            winds[at] = if run.ticks >= burst.start {
                Wind::Gone
            } else if run.ready && run.ticks >= burst.light {
                Wind::Lit
            } else {
                Wind::Rest
            };
        }
        winds
    }

    /// This frame's bloom: the previous one ends when no cell has its colours any more, one starts
    /// if the core has a gust, it is prepared, and the reserved colours go to the right point of
    /// the flash or of the fade.
    fn update_bloom(&mut self) {
        let gust = self.gust();
        if let Some(run) = self.bloom
            && Some(run.gust) != gust
        {
            let canvas = &mut *self.canvas;
            let blown_left =
                (canvas.composed.iter().chain(&canvas.drawn.shown[0]).chain(&canvas.drawn.shown[1]))
                    .flatten()
                    .any(Stack::is_blown);
            if !blown_left {
                self.bloom = None;
            }
        }
        match (self.bloom, gust) {
            (None, Some(gust)) => {
                self.bloom = Some(BloomRun::new(gust, self.game.progress().total, self.game.chain()));
                return;
            }
            (Some(mut run), _) if !run.ready => {
                if Some(run.gust) == gust {
                    self.prepare_bloom(&mut run);
                    self.bloom = Some(run);
                } else {
                    self.bloom = None;
                }
                return;
            }
            _ => {}
        }
        let Some(run) = self.bloom else {
            return;
        };
        let canvas = &mut *self.canvas;
        let glow = run.glow(canvas.cascade.pace().charge);
        let shades = run.start.map(|start| bloom::shade(start, canvas.light, canvas.veil, glow, run.chain));
        if shades != self.bloom_shown {
            for (&slot, &rgb) in bloom::SLOTS.iter().zip(&shades).take(run.slots) {
                self.colours.screen[slot] = rgb;
            }
            self.forget_rare_light(run.slots);
            self.bloom_shown = shades;
            self.colours.copper = true;
        }
    }

    /// A bloom with all the reserved colours, `slots`, took the rare blossom's too: its light has to be written again.
    const fn forget_rare_light(&mut self, slots: usize) {
        if slots == bloom::COUNT {
            self.rare_light = u8::MAX;
        }
    }

    /// Which flowers the wind blows away, then the reserved colours and the colour table: two
    /// pieces, in two frames.
    fn prepare_bloom(&mut self, run: &mut BloomRun) {
        if run.step == Step::Scan {
            let phase = self.game.phase();
            let board = self.game.board();
            for position in Position::all().filter(|position| position.row.is_visible()) {
                let blown = match phase {
                    Phase::Clearing(mask) => mask.contains(position),
                    _ => true,
                };
                let kind = match board.cell(position) {
                    Cell::Blossom(variety) if blown => usize::from(variety.index()) % PLACES,
                    Cell::Frost if blown => FROST_KIND,
                    Cell::Rare if blown => RARE_KIND,
                    _ => continue,
                };
                let row = usize::from(VISIBLE_ROWS - 1 - position.row.index());
                run.kinds[row * COLUMNS + usize::from(position.column.index())] =
                    u8::try_from(kind + 1).unwrap_or(0);
                run.counts[kind] += 1;
            }
            // When each cell lights up and bursts: a clear from where a flower arrived last, the
            // wave from the top left.
            let timing = self.game.rules().timing;
            let canvas = &mut *self.canvas;
            canvas.cascade = match phase {
                Phase::Clearing(mask) => canvas.cells.origin(&mask).map_or_else(Cascade::default, |origin| {
                    Cascade::clear(
                        Position::all().filter(|position| mask.contains(*position)),
                        origin,
                        timing.clear_ticks,
                    )
                }),
                _ => Cascade::sweep(timing.sweep_ticks, timing.clear_ticks),
            };
            run.last =
                run.kinds.iter().enumerate().filter(|(_, kind)| **kind > 0).fold(0, |last, (index, _)| {
                    position_of(index).map_or(last, |position| last.max(canvas.cascade.burst(position).start))
                });
            Self::choose_petals(run);
            run.step = Step::Map;
            return;
        }
        let canvas = &mut *self.canvas;
        if run.step == Step::Map {
            run.slots = bloom::COUNT - usize::from(canvas.cells.rares());
            let mut usage = [0_u32; 64];
            for (&count, kind_usage) in run.counts.iter().zip(&canvas.open_usage) {
                for (total, pixels) in usage.iter_mut().zip(kind_usage) {
                    *total += u32::from(count) * pixels;
                }
            }
            let colours = bloom::Colours::choose(&usage, &canvas.distances, run.slots);
            run.start = colours.start.map(|colour| canvas.shifted[usize::from(colour) % 64]);
            canvas.bloom_map = core::array::from_fn(|index| u8::try_from(index).unwrap_or(0));
            for &(shifted, reserved) in colours.pairs() {
                if let Some(fixed) = shifted.checked_sub(1) {
                    canvas.bloom_map[usize::from(fixed)] = reserved;
                }
            }
            run.step = Step::Images(0);
            return;
        }
        // The flowers blown away, in the new colours: only the kinds of the gust, half an image per
        // frame. A whole one, with the rest of the frame, ran past the field on the stock A1200.
        // The blit queue is idle: they are drawn afterwards.
        while let Step::Images(next) = run.step
            && usize::from(next) < 2 * KINDS
        {
            let (kind, half) = (usize::from(next) / 2, usize::from(next) % 2);
            run.step = Step::Images(next + 1);
            if run.counts[kind] > 0 {
                self.build_cookies(
                    SETTLED + kind..SETTLED + kind + 1,
                    half * SIDE / 2..(half + 1) * SIDE / 2,
                );
                return;
            }
        }
        // The bloom's first frame is the flower as it was.
        for (&slot, &rgb) in bloom::SLOTS.iter().zip(&run.start).take(run.slots) {
            self.colours.screen[slot] = rgb;
        }
        self.forget_rare_light(run.slots);
        self.bloom_shown = run.start;
        self.colours.copper = true;
        run.ready = true;
        run.ready_at = run.ticks;
    }

    /// The bank of the pair of places `places`: its colours in the sprite banks.
    fn choose_bank(&mut self, places: (u8, u8)) {
        let canvas = &mut *self.canvas;
        let (pivot, satellite) = (usize::from(places.0) % PLACES, usize::from(places.1) % PLACES);
        canvas.bank = canvas.banks[pivot * PLACES + satellite];
        for (slot, &colour) in canvas.bank.colours.iter().enumerate() {
            self.colours.sprites[BANK - copper::SPRITE_FIRST + 1 + slot] =
                canvas.shifted[usize::from(colour) % 64];
        }
        canvas.bank_for = Some(places);
        // The images in the previous merged bank are no longer valid; those in the flower banks are.
        for held in &mut canvas.flowers {
            if held.is_some_and(|(_, merged)| merged) {
                *held = None;
            }
        }
        self.colours.copper = true;
        // The colours arrive with the next buffer swap: until then the merged bank is not
        // used.
        self.merged_wait = 3;
        self.merges.pairs += 1;
    }

    /// Before waiting for the vertical blank: if the loop ended after the last one, the field
    /// being waited for has the parity of the one in which the loop started, and the chains ready
    /// are for the other one. They are redone now, while waiting: after the vertical blank, on the
    /// stock A1200, they arrived late almost always. If another vertical blank passes while they
    /// are being redone, they are redone once more: the field being waited for is the other one
    /// again, and there is the whole field to prepare it.
    fn prepare_late(&mut self, display: &mut Display) {
        for _ in 0..2 {
            let next = Display::parity() ^ 1;
            if self.prepared.is_none_or(|prepared| prepared == next) {
                return;
            }
            self.release_banks(display);
            let ahead = self.fade != Fade::Still;
            self.prepare_sprites(next, display, ahead);
            self.prepared = Some(next);
        }
    }

    /// The sprite chains for field `parity`: the falling pair, to the pixel, the squares and the
    /// petals.
    /// If `ahead`, the whole chains for a variant not shown are written at once, and after the
    /// vertical blank only their pointers change: less to do before the sprites start. It pays
    /// only in the season change, where with AROS the task wakes up as late as 40 lines after the
    /// vertical blank. Elsewhere, on the stock A1200, copying ahead costs more than it saves:
    /// it runs while the blitter draws, and some chains are copied again after a skipped field.
    fn prepare_sprites(&mut self, parity: u8, display: &mut Display, ahead: bool) {
        self.prepare_pair(parity);
        self.place_banks(display);
        self.prepare_petals(parity);
        if ahead {
            let canvas = &mut *self.canvas;
            for (index, (write, shown)) in canvas.writes.iter_mut().zip(&mut canvas.shown).enumerate() {
                if let Some(variant) = shown.ahead(write) {
                    display.write_ahead(index, variant, &canvas.chains[index]);
                    *write = shown.written_ahead(write);
                }
            }
        }
    }

    /// Puts the pair's banks prepared by [`World::prepare_pair`] into the copper program, and their
    /// blocks into the free area of the lists, if they change: after the vertical blank only the
    /// words of the fixed slots and the jumps are left ([`World::commit_pair`]). True if they changed.
    fn place_banks(&mut self, display: &mut Display) -> bool {
        let canvas = &mut *self.canvas;
        // The waiting banks have their blocks in the free area: they are not touched.
        if canvas.pending.held.is_some() || canvas.committed && canvas.plan.same(&canvas.written) {
            return false;
        }
        let program = &mut self.colours.program;
        let pending = &mut canvas.pending;
        canvas.placed = program.pair(Origin::PAL.v, &canvas.plan, |at, word| pending.push(at, word));
        pending.lows = display.write_pair(program, &canvas.plan, &canvas.placed);
        pending.ready = true;
        canvas.written.copy_from(&canvas.plan);
        canvas.committed = true;
        true
    }

    /// Writes the pair's chains, and its banks down the screen in the copper lists, right after
    /// the vertical blank: true if it finished late, and then the banks wait for the beam to pass
    /// the pair ([`World::release_banks`]). Of the banks, only the words of the fixed slots and the
    /// jumps are here: the blocks are already written ([`World::place_banks`]), unless a field was
    /// skipped: that takes time, and if meanwhile the beam has reached the pair the banks wait too.
    fn commit_pair(&mut self, display: &mut Display) -> bool {
        // The banks put off from the previous field, with its chains, before the new ones.
        if self.canvas.pending.held.is_some() {
            self.apply_banks(display);
        }
        let canvas = &mut *self.canvas;
        // The petals wait: set aside for this commit, without copying all the writes.
        let petals = core::mem::replace(&mut canvas.writes[PETALS], Write::Keep);
        let late = display.commit(&canvas.writes, &canvas.chains, &mut self.colours.program);
        canvas.writes[PETALS] = petals;
        // After a skipped field the banks are put in only now, after the chains.
        let placed = self.place_banks(display);
        let now = self.eclock();
        let canvas = &mut *self.canvas;
        if canvas.pending.ready {
            let (old, new) = (canvas.pending.lines, canvas.written.lines);
            if late || placed && display.beam_from(copper::first_entry(old).min(copper::first_entry(new))) {
                // The sprites of this field stay those of before, and so do their banks; or the copper
                // is already among the banks of before, and has to find them whole.
                let bottom = old.1.max(new.1);
                canvas.pending.held = Some(Held { parity: Display::parity(), at: now, bottom });
                self.release_banks(display);
            } else {
                self.apply_banks(display);
            }
        }
        late
    }

    /// Writes the prepared banks into the lists: the words of the fixed slots, then the jumps to the blocks.
    fn apply_banks(&mut self, display: &mut Display) {
        let canvas = &mut *self.canvas;
        let program = &mut self.colours.program;
        let pending = &mut canvas.pending;
        if pending.all {
            let mut words = [(0, 0); PAIR_WORDS];
            let mut count = 0;
            program.pair_words(Origin::PAL.v, |at, word| {
                if let Some(slot) = words.get_mut(count) {
                    *slot = (at, word);
                    count += 1;
                }
            });
            display.poke(&words[..count]);
        } else {
            display.poke(&pending.words[..pending.count]);
        }
        display.jump_pair(program, &pending.lows);
        pending.ready = false;
        pending.all = false;
        pending.count = 0;
        pending.held = None;
        pending.lines = canvas.written.lines;
        let merges = &mut self.merges;
        let placed = &canvas.placed;
        let blocks = placed.blocks.iter().map(|(from, to)| u32::from(to.saturating_sub(*from))).sum();
        merges.blocks += blocks;
        merges.most = merges.most.max(blocks);
    }

    /// Writes the waiting banks ([`Held`]) as soon as the beam has passed the pair in their field,
    /// or if the field is already over.
    fn release_banks(&mut self, display: &mut Display) {
        let Some(held) = self.canvas.pending.held else {
            return;
        };
        let (now, frequency) = self.timer.map_or((0, 709_379), Timer::read_e_clock);
        let same = Display::parity() == held.parity && now.wrapping_sub(held.at) < frequency / 50;
        if !same || display.beam_below(held.bottom) {
            self.apply_banks(display);
        }
    }

    /// The pair's chains for field `parity`, and the banks they take their colours from: each
    /// flower its own, line by line, and where two different flowers are on the same lines the
    /// mid-line switch in the gap between them ([`sprite::plan`]). Only if a line has no point does
    /// the pair take the merged bank, chosen when a pair of two kinds is born.
    fn prepare_pair(&mut self, parity: u8) {
        let pair = self.look.pair(&self.game, self.pace.fifths());
        let now = pair.map(|(place, _)| (place.kinds.pivot.index(), place.kinds.satellite.index()));
        let next = self.game.next_pairs().first().map(|kinds| (kinds.pivot.index(), kinds.satellite.index()));
        let bank_for = self.canvas.bank_for;
        match (now, next) {
            (Some(now), _) if now.0 != now.1 && bank_for != Some(now) => self.choose_bank(now),
            // Without a pair, the colours of the next one arrive before it.
            (None, Some(next)) if next.0 != next.1 && bank_for != Some(next) => self.choose_bank(next),
            _ => {}
        }
        let ready = self.merged_wait == 0 && now.is_some() && self.canvas.bank_for == now;
        let sway = self.sway_ready();
        let canvas = &mut *self.canvas;
        let origin = Origin::PAL;
        // Where each flower is seen: the pivot in sprites 2 and 3, in front, the satellite in 4 and 5.
        let placed: [Option<Seen>; 2] = core::array::from_fn(|flower| {
            pair.and_then(|(place, frame)| {
                let (corner, kind, half, tenths) = if flower == 0 {
                    (place.pivot, place.kinds.pivot, place.halves.0, place.sway.0)
                } else {
                    (place.satellite, place.kinds.satellite, place.halves.1, place.sway.1)
                };
                let kind = kind.index();
                let swayed =
                    if frame == Frame::Open { sway.and_then(|sway| sway.image(kind, tenths)) } else { None };
                let flower = Flower { place: kind, frame, sway: swayed.map_or(0, |image| image + 1) };
                visible(corner, SIDE).map(|(corner, lines)| (corner, lines, half, flower))
            })
        });
        let sheet = cells(&self.sheet);
        // The row extents of the flowers: they come with the image in the flower's bank, which
        // is made only for a new flower; the one in the merged bank has the same extents.
        for (flower, seen) in placed.iter().enumerate() {
            if let Some((_, _, _, flower_of)) = seen {
                canvas.swaying.shown += u32::from(flower_of.sway > 0);
                // The merged bank shows the open flower without sway: while it lasts, a new sway
                // angle would only make it again at every field.
                let unswayed = Flower { sway: 0, ..*flower_of };
                let held = canvas.flowers[flower]
                    .is_some_and(|(held, merged)| held == *flower_of || merged && held == unswayed);
                if !held {
                    canvas.flower_image(flower, *flower_of, false, sheet);
                }
            }
        }
        let shapes: [Option<Shape>; 2] = core::array::from_fn(|flower| {
            placed[flower].as_ref().map(|(corner, lines, half, flower_of)| Shape {
                corner: (corner.0, corner.1 - i16::try_from(lines.start).unwrap_or(0)),
                rows: (lines.start, lines.end),
                half: *half,
                bank: copper::flower_bplcon4(usize::from(flower_of.place) % PLACES),
                extents: &canvas.extents[flower],
            })
        });
        let plan = &mut canvas.plan;
        sprite::plan_into(shapes, parity, plan);
        let mut fused = false;
        if pair.is_some() {
            let counts = &mut self.merges;
            counts.fields += 1;
            counts.blind += u32::from(plan.blind);
            if plan.blind > 0 && ready {
                fused = true;
                counts.merged += 1;
                plan.make_single(plan.lines, copper::BPLCON4_BANKS);
            } else if plan.blind > 0 {
                counts.early += 1;
            }
            counts.split += u32::from(plan.len > 1);
            counts.mid_line += u32::from(plan.changes().iter().any(|change| change.at > 0));
        }
        // By reference: moved out of the array, the flowers went through the stack word by word.
        for (flower, placed) in placed.iter().enumerate() {
            if let Some((_, _, _, flower_of)) = placed {
                // The merged bank has no sway frames: the open flower.
                let flower_of = if fused { Flower { sway: 0, ..*flower_of } } else { *flower_of };
                canvas.flower_image(flower, flower_of, fused, sheet);
            }
            let lines = placed.as_ref().map_or((0, 0), |(_, lines, _, _)| span(lines));
            for odd in [false, true] {
                let placement = placed.as_ref().and_then(|(corner, lines, half, _)| {
                    Placement::of(origin, *corner, lines.clone(), parity, odd)
                        .map(|piece| piece.shifted(*half))
                });
                canvas.direct += u32::from(canvas.pair_write(flower, odd, placement.as_ref(), lines));
            }
        }
    }

    /// The petal chain, on sprite 6, for field `parity`: several pieces that change every field,
    /// the whole chain.
    fn prepare_petals(&mut self, parity: u8) {
        let canvas = &mut *self.canvas;
        let origin = Origin::PAL;
        let flying = self.petal_wait == 0 && !self.petals.is_empty();
        if flying && self.drew && self.petals.quiet() {
            // What crosses the air moves in the loops that do not draw, one field in two: a chain in the
            // others too made the stock A1200 skip fields.
            canvas.writes[PETALS] = Write::Keep;
        } else if flying {
            let chain = &mut canvas.chains[PETALS];
            chain.begin();
            self.petals.chain(0, origin, parity, chain);
            chain.end();
            // In turn in the two variants: the one not shown can be written before the vertical blank.
            let variant = canvas.shown[PETALS].hidden_variant();
            canvas.writes[PETALS] = Write::Full { variant, content: None, control: (0, 0) };
        } else {
            canvas.writes[PETALS] = canvas.shown[PETALS].plan(None, Content { image: 0, lines: (0, 0) });
        }
    }

    /// The frame in the back buffer: the ema and the changed cells, with the blits queued, which
    /// the blitter does while the CPU goes on; [`Display::swap`] waits for them. Then the debug
    /// panel, with the CPU.
    fn draw(&mut self, display: &mut Display) {
        let back = display.back();
        let whole = self.redraw[back];
        if whole {
            // The new painting is already in the planes of both buffers ([`Self::paint`]), and
            // cells and ema are already forgotten in both: here all the cells are redone, without
            // a limit, and the panel.
            self.redraw[back] = false;
            if let Some(open) = &mut self.tablet {
                open.tablet.repaint(back);
            }
            self.canvas.question_stale[back] = self.question.is_open();
        }
        let (under_field, under_ema) = self.under_surfaces();
        let surfaces = [display.surface(back), display.surface(1 - back)];
        let next = self.game.next_pairs();
        let pair = |index: usize| next.get(index).map(|kinds| (kinds.pivot.index(), kinds.satellite.index()));
        let key = (self.game.score(), [pair(0), pair(1)]);
        let canvas = &mut *self.canvas;
        if canvas.ema_from != Some(key) {
            canvas.ema_from = Some(key);
            canvas.ema_synced = [false; 2];
        }
        // The ema is redone only if it changed since the buffer took it, or if it is repainted.
        if whole || !canvas.ema_synced[back] {
            // The sprite list keeps only the previews: the cells come from the game, below.
            canvas.frame_sprites.clear();
            look::previews_into(&self.game, &mut canvas.frame_sprites);
            let ema = Ema::of(canvas.frame_sprites.as_slice(), self.game.score());
            for part in 0..EMA_PARTS.len() {
                let ema = ema.part(part);
                if let Some(source) = canvas.ema.bring(back, part, &ema) {
                    ema_blits(&ema, part, source, (surfaces[0], surfaces[1], under_ema), canvas, |blit| {
                        display.queue().push(blit);
                    });
                }
            }
            canvas.ema_synced[back] = true;
        }
        self.update_bloom();
        let gust = self.gust();
        // The flowers the wind blows away, cell by cell as the cascade says.
        let winds = self.winds(gust);
        let canvas = &mut *self.canvas;
        // The cell stacks straight from the game, without the sprite list: in the field, without
        // the pair, every sprite stays still in its cell. Only those that change are redone
        // ([`field::Cells`]).
        if canvas.cells.update(
            &self.game,
            &winds,
            // While petals fly the draws have no time to spare: the stems wait.
            (self.look.ticks(), self.petals.quiet()),
            &mut canvas.frame_stacks,
            &mut canvas.unsettled,
        ) {
            canvas.settled = false;
        }
        if self.look.ticks() >= self.gust_at && gust.is_none() && self.fade == Fade::Still {
            self.bend();
        }
        let canvas = &mut *self.canvas;
        if !canvas.settled {
            let budget = if whole { field::CELLS } else { CELLS_PER_FRAME };
            let stale = &mut canvas.stale;
            let (brought, left) = field::advance(
                &canvas.frame_stacks,
                &mut canvas.composed,
                &mut canvas.unsettled,
                budget,
                |index| {
                    stale[0][index] = true;
                    stale[1][index] = true;
                },
            );
            canvas.settled = left == 0;
            if brought > 0 {
                canvas.synced = [false; 2];
            }
        }
        let geometry = blitter::Field {
            front: surfaces[1],
            back: surfaces[0],
            under: under_field,
            corner: (usize::from(FIELD.x.cast_unsigned()) / 16, usize::from(FIELD.y.cast_unsigned())),
        };
        let (cookies, landing) = (&canvas.cookies, &canvas.squares);
        let cookie = |sprite: Sprite| field_image(sprite, cookies, landing);
        // The buffer already has the cells of `composed` if they have not changed since it took
        // them: only the changed ones are looked at, or all of them if the buffer is repainted.
        if whole || !canvas.synced[back] {
            let stale = &mut canvas.stale[back];
            for (index, want) in canvas.composed.iter().enumerate() {
                if !whole && !stale[index] {
                    continue;
                }
                stale[index] = false;
                let Some(want) = want else {
                    continue;
                };
                if let Some(source) = canvas.drawn.bring(back, index, want) {
                    geometry
                        .cell(index, want, source, cookie, &canvas.stems, |blit| display.queue().push(blit));
                }
            }
            canvas.synced[back] = true;
        }
        display.queue().start();
        if canvas.plants.stale(back) {
            // SAFETY: the buffer being drawn is a BitMap with 6 planes.
            let planes = unsafe { Planes::of(display.bit_map(back)) };
            canvas.plants.draw(back, |slot, row, plane, word| {
                let _ = planes.plant(slot, row, plane, Some(word));
            });
        }
        canvas.write_panels(display, back, self.tablet.as_mut(), self.under.as_ref().map(Memory::start));
        if canvas.cells.rares() || !self.petals.is_empty() {
            self.light_rares(display);
        }
    }

    /// The light of the rare blossoms: their gold breathes, one just born twinkles and lets go of
    /// some pollen, and the petals in flight turn to gold with it.
    #[inline(never)]
    #[optimize(size)]
    fn light_rares(&mut self, display: &mut Display) {
        if let Some(at) = self.canvas.cells.born() {
            let centre = centre_of(at);
            self.petals.gild(tones(&self.colours));
            self.petals.sparkle(centre);
            for _ in 1..POLLEN {
                self.petals.spawn(0, centre);
            }
        } else if let Some(at) = self.canvas.cells.opening() {
            self.petals.follow(centre_of(at));
        }
        if let Some(gold) = self.petals.gilt() {
            self.colours.sprites[PETAL_TONES].copy_from_slice(&gold);
            // Straight into the lists: writing all the colours for each step cost the stock A1200 skipped fields.
            let written = self.fade == Fade::Still
                && PETAL_TONES.zip(gold).all(|(tone, rgb)| {
                    display.touch(&mut self.colours.program, copper::SPRITE_FIRST + tone, rgb)
                });
            self.colours.copper |= !written;
        }
        // A bloom that started without a rare blossom still has the colour, until its last cell is gone.
        let free = self.bloom.is_none_or(|run| run.slots < bloom::COUNT);
        let light = bloom::breath(self.look.ticks());
        if self.canvas.cells.rares() && free && light != self.rare_light {
            let gold = self.canvas.shifted[usize::from(bloom::RARE_GOLD) + 1];
            let rgb = bloom::gilded(gold, light);
            self.colours.screen[bloom::RARE_SLOT] = rgb;
            self.rare_light = light;
            // In a fade each step writes all the colours under its veil, this one too. On the 68030 the beam is
            // still at the top of the screen here: the colour goes with the swap.
            if self.fade == Fade::Still {
                self.colours.copper |= !display.touch(&mut self.colours.program, bloom::RARE_SLOT, rgb);
            }
        }
    }

    /// The question before quitting is asked, or the game paused, or neither any more: the card is
    /// written, or the painting goes back in its place, in both buffers. The held keys are forgotten, so that the pair does
    /// not move by itself on the way back. What is under the card is kept in memory taken with the
    /// system when it is asked, as the service ema's ([`World::toggle_debug`]), and given back once
    /// the card has gone ([`World::read_keys`]). Without that memory the game does not stop, or, if the
    /// menu or the question were asked for, it ends: true then, as nothing else would leave it.
    #[cold]
    #[inline(never)]
    #[optimize(size)]
    fn show_question(&mut self, display: &mut Display) -> bool {
        let shown = self.question.is_open();
        if shown && self.under.is_none() {
            self.release_bare(display);
            let Some(under) = Memory::new(UNDER_CARD, exec::MEMF_PUBLIC | exec::MEMF_CLEAR) else {
                let leave = self.question.card() != Some(Card::Pause);
                self.question.cancel();
                return leave;
            };
            // SAFETY: the buffer on screen is a BitMap with 6 planes; under the card both buffers
            // have the painting alone.
            unsafe { Planes::of(display.bit_map(1 - display.back())) }.card_planes(under.start(), false);
            self.under = Some(under);
        }
        paula::pause(shown);
        self.controls.release_all();
        let canvas = &mut *self.canvas;
        let silent = paula::muted();
        canvas.question_card = self.question.card().map(|card| {
            (if card == Card::Menu && silent { Card::Silent } else { card }, self.question.row())
        });
        canvas.question_stale = [true; 2];
        false
    }

    /// D: the debug layer moves to the next mode, and the service ema opens on its page; when
    /// off, the painting goes back in its place in both buffers. The memory of the tablet is taken
    /// and given back with the system: the machine goes back to it, and the game takes it again
    /// in the next calm field ([`World::steer_bare`]).
    #[cold]
    #[inline(never)]
    #[optimize(size)]
    fn toggle_debug(&mut self, display: &mut Display) {
        self.debug.press();
        match self.debug.mode {
            Mode::Off => {
                if let Some(open) = self.tablet.take() {
                    for buffer in 0..2 {
                        // SAFETY: the buffer is a BitMap with 6 planes.
                        open.restore(&unsafe { Planes::of(display.bit_map(buffer)) });
                    }
                    self.release_bare(display);
                    drop(open);
                }
            }
            page => {
                let from = mark(self.timer, true);
                if self.tablet.is_none() {
                    self.release_bare(display);
                    let Some(mut open) = self.loader.words().and_then(Open::new) else {
                        self.debug.mode = Mode::Off;
                        return;
                    };
                    // SAFETY: the buffer on screen is a BitMap with 6 planes; under the tablet
                    // both buffers have the painting alone.
                    let planes = unsafe { Planes::of(display.bit_map(1 - display.back())) };
                    for row in 0..service::HEIGHT {
                        open.keep(service::CORNER.1 + row, &planes);
                    }
                    self.tablet = Some(open);
                    memory_report(b"chip free with the service ema %ld, largest %ld\n\0");
                    // The chains copied while it was closed are not counted.
                    let _ = display.take_copies();
                }
                if let Some(open) = &mut self.tablet {
                    open.tablet.open(page, &self.debug.values);
                }
                let ticks = mark(self.timer, true).wrapping_sub(from);
                let frequency = self.timer.map_or(709_379, |timer| timer.read_e_clock().1);
                self.stats.tablet_open.add(micros(ticks, frequency));
            }
        }
    }

    /// The moment of the game, for the measures.
    fn moment(&self) -> overlay::Moment {
        if self.fade != Fade::Still {
            overlay::Moment::Change
        } else if self.bloom.is_some() || matches!(self.game.phase(), Phase::Clearing(_) | Phase::Sweeping) {
            overlay::Moment::Bloom
        } else if !self.petals.quiet() {
            overlay::Moment::Petals
        } else {
            overlay::Moment::Calm
        }
    }

    /// The speed measures, on the emulator's console.
    #[inline(never)]
    #[optimize(size)]
    fn report(&self) {
        if self.timer.is_none() {
            return;
        }
        let stats = &self.stats;
        let canvas = &*self.canvas;
        debug::print(b"stack used %ld of %ld\n\0", &[stack::used(), STACK]);
        debug::print(b"copper mismatches %ld\n\0", &[stats.copper_wrong]);
        // The living colours: a colour clock is 281.94 ns.
        let (fields, by, [written, deferred]) = crate::living::measures();
        let nanos = |clocks: u32, count: u32| {
            u32::try_from(u64::from(clocks) * 28_194 / 100 / u64::from(count.max(1))).unwrap_or(u32::MAX)
        };
        let all = by[0][1].saturating_add(by[1][1]);
        debug::print(
            b"living: fields %ld, %ld ns a field on average; sets written %ld, deferred %ld\n\0",
            &[fields, nanos(all, fields), written, deferred],
        );
        for ([served, clocks, most], name) in by.into_iter().zip([
            &b"living: by the interrupt %ld fields, %ld ns each on average, %ld ns at most\n\0"[..],
            b"living: by the loop %ld fields, %ld ns each on average, %ld ns at most\n\0",
        ]) {
            debug::print(name, &[served, nanos(clocks, served), nanos(most, 1)]);
        }
        for (index, moment) in stats.moments.iter().enumerate() {
            let name: &[u8] = match index {
                0 => b"calm   %ld fields, skipped %ld, late %ld, reprepared %ld, crossed %ld\n\0",
                1 => b"bloom  %ld fields, skipped %ld, late %ld, reprepared %ld, crossed %ld\n\0",
                2 => b"petals %ld fields, skipped %ld, late %ld, reprepared %ld, crossed %ld\n\0",
                _ => b"change %ld fields, skipped %ld, late %ld, reprepared %ld, crossed %ld\n\0",
            };
            debug::print(
                name,
                &[moment.fields, moment.skipped, moment.late, moment.reprepared, moment.crossed],
            );
            debug::print(
                b"  work avg %ld max %ld; ticks %ld %ld\n\0",
                &[moment.work.average(), moment.work.max, moment.ticks.average(), moment.ticks.max],
            );
            debug::print(b"  blits %ld %ld\n\0", &[moment.blits.average(), moment.blits.max]);
            debug::print(
                b"  draw %ld %ld; colours %ld %ld; sprites %ld %ld\n\0",
                &[
                    moment.draw.average(),
                    moment.draw.max,
                    moment.colours.average(),
                    moment.colours.max,
                    moment.sprites.average(),
                    moment.sprites.max,
                ],
            );
        }
        for (rounds, name) in stats.calm_rounds.iter().zip([
            &b"calm loop that draws: %ld, median %ld ms, 90th percentile %ld, above 19 ms %ld per mille\n\0"[..],
            b"calm loop that does not draw: %ld, median %ld ms, 90th percentile %ld, above 19 ms %ld per mille\n\0",
        ]) {
            let total: u32 = rounds.iter().sum();
            let slow: u32 = rounds[19..].iter().sum();
            let shares = [total, percentile(rounds, 500), percentile(rounds, 900), slow * 1000 / total.max(1)];
            debug::print(name, &shares);
        }
        debug::print(
            b"service ema: opened %ld times, in %ld us, at most %ld; bands %ld, drawn in %ld us, at most %ld\n\0",
            &[
                stats.tablet_open.count,
                stats.tablet_open.average(),
                stats.tablet_open.max,
                stats.tablet_update.count,
                stats.tablet_update.average(),
                stats.tablet_update.max,
            ],
        );
        debug::print(
            b"petals: most in flight %ld\n\0",
            &[u32::try_from(stats.petals_most).unwrap_or(u32::MAX)],
        );
        debug::print(
            b"sway: frames unpacked %ld, flowers shown swaying %ld; pieces of the pair without a chain %ld\n\0",
            &[canvas.swaying.unpacked, canvas.swaying.shown, canvas.direct],
        );
        let bare = &stats.bare;
        debug::print(
            b"bare: loops calm %ld, bloom %ld, petals %ld, change %ld; taken %ld\n\0",
            &[bare.loops[0], bare.loops[1], bare.loops[2], bare.loops[3], crate::bare::taken()],
        );
        debug::print(
            b"bare: reads after a painting %ld, average %ld ms, most %ld ms\n\0",
            &[bare.reads, bare.reads_total / bare.reads.max(1), bare.reads_most],
        );
    }
}

/// The average colour of pixels of the painting, as [`colour_at`] gives them. The pixels of a band
/// of the copper are counted by value, and each value's colour is taken once for the band: a colour
/// for every pixel took 15 fields of the season change on the stock A1200.
struct Sampled {
    /// The sums of the channels, and how many pixels.
    sums: [u32; 3],
    count: u32,
    /// The band the pixels counted are in, and how many of each value.
    band: usize,
    seen: [u16; 256],
}

impl Sampled {
    const fn new() -> Self {
        Self { sums: [0; 3], count: 0, band: 0, seen: [0; 256] }
    }

    /// Adds the pixels `pixels` of row `y`.
    fn add(&mut self, painting: &Painting, y: usize, pixels: impl Iterator<Item = u8>) {
        let band = (y / copper::BAND_ROWS).min(copper::BANDS - 1);
        if band != self.band {
            self.flush(painting);
            self.band = band;
        }
        for pixel in pixels {
            self.seen[usize::from(pixel)] += 1;
        }
    }

    /// The pixels counted in the band, into the sums.
    fn flush(&mut self, painting: &Painting) {
        let y = self.band * copper::BAND_ROWS;
        for (pixel, seen) in (0..=u8::MAX).zip(&mut self.seen).filter(|(_, seen)| **seen > 0) {
            let rgb = colour_at(painting, pixel, y);
            for (sum, value) in self.sums.iter_mut().zip(rgb) {
                *sum += u32::from(value) * u32::from(*seen);
            }
            self.count += u32::from(*seen);
            *seen = 0;
        }
    }

    /// The average colour.
    fn average(mut self, painting: &Painting) -> Rgb {
        self.flush(painting);
        self.sums.map(|sum| u8::try_from(sum / self.count.max(1)).unwrap_or(u8::MAX))
    }
}

/// The screen colour of pixel `pixel` of the painting on row `y`.
fn colour_at(painting: &Painting, pixel: u8, y: usize) -> Rgb {
    let pixel = usize::from(pixel);
    if pixel < copper::PAINTING_FIRST {
        return painting.fixed(pixel);
    }
    let (slot, index) = ((pixel - copper::PAINTING_FIRST) / copper::GROUP, pixel % copper::GROUP);
    let band = (y / copper::BAND_ROWS).min(copper::BANDS - 1);
    painting.colour(copper::sets_in_band(band)[slot % 2], index)
}

/// Recomposes the parts of the ema that change: over the painting, the previews in the niches and
/// the brushed score, centred on the paper.
/// The lines of a strip as a pair, for [`Content`].
fn span(lines: &core::ops::Range<usize>) -> (u16, u16) {
    (u16::try_from(lines.start).unwrap_or(u16::MAX), u16::try_from(lines.end).unwrap_or(u16::MAX))
}

/// The blits of ema `ema` in the back buffer: copied from the one shown, or redone from the
/// painting below, with the previews and the score digits on top. The surfaces: back, front, the
/// painting under the ema.
fn ema_blits(
    ema: &Ema,
    part: usize,
    source: Source,
    (back, front, under): (Surface, Surface, Surface),
    canvas: &Canvas,
    mut push: impl FnMut(Blit),
) {
    let (part_top, part_bottom) = EMA_PARTS[part];
    let x = usize::from(EMA_CHANGING.x.cast_unsigned());
    let (y, rows) =
        (usize::from(part_top.cast_unsigned()), usize::from((part_bottom - part_top).cast_unsigned()));
    let target = Spot { surface: back, word: x / 16, y };
    let all = (0xFFFF, 0xFFFF);
    if source == Source::Front {
        push(Blit::copy(Spot { surface: front, ..target }, target, EMA_WIDTH / 16, rows, all));
        return;
    }
    let below = usize::from((part_top - EMA_CHANGING.y).cast_unsigned());
    push(Blit::copy(Spot { surface: under, word: 0, y: below }, target, EMA_WIDTH / 16, rows, all));
    // An image in the ema at corner (`x`, `y`) of the screen: clipped above and below.
    let mut put = |cookie: &Cookie, (x, y): (i16, i16)| {
        let (Ok(x), top) = (usize::try_from(x), isize::from(y)) else {
            return;
        };
        let first = (isize::from(part_top) - top).max(0).cast_unsigned();
        let bottom = (isize::from(part_bottom) - top).min(isize::from(cookie.rows.cast_signed()));
        let Ok(bottom) = usize::try_from(bottom) else {
            return;
        };
        if bottom <= first || cookie.words == 0 {
            return;
        }
        let to = Spot { surface: back, word: x / 16, y: (top.cast_unsigned()) + first };
        #[allow(clippy::cast_possible_truncation, reason = "from 0 to 15")]
        push(Blit::cookie(cookie, first, bottom - first, to, (x % 16) as u16));
    };
    for placed in ema.previews.iter().flatten() {
        if let Some(index) = cookie_index(placed.sprite) {
            put(&canvas.cookies[index], (placed.x, placed.y));
        }
    }
    if part == 0 {
        return;
    }
    let Some(metrics) = Metrics::parse(assets::metrics()) else {
        return;
    };
    let mut buffer = [0; 10];
    let text = look::digits(ema.score, &mut buffer);
    let centre = u32::from(SCORE.0.cast_unsigned()) * 16;
    let mut pen = centre.saturating_sub(metrics.width(text) / 2);
    // The top of the digits is `baseline - DIGIT_HEIGHT` rows below the top of the cell.
    let raise = metrics.baseline.saturating_sub(DIGIT_HEIGHT.cast_unsigned());
    for &character in text {
        let Some((_, advance)) = metrics.glyph(character) else {
            continue;
        };
        let x = i16::try_from((pen + 8) / 16).unwrap_or(0) - metrics.origin.cast_signed();
        if let Some(cookie) =
            character.checked_sub(b'0').and_then(|digit| canvas.digit_cookies.get(usize::from(digit)))
        {
            put(cookie, (x, SCORE.1 - raise.cast_signed()));
        }
        pen += u32::from(advance);
    }
}

/// The joystick without lowlevel.library: `JOY1DAT`, CIA-A port A and `POTGOR` are read.
fn read_registers() -> Joystick {
    // SAFETY: three read-only registers, which every Amiga has, and the one that keeps the pins of
    // the second buttons high while nobody presses them, as the system leaves it.
    unsafe {
        chipset::write16(chipset::registers::POTGO, 0xFF00);
        let joy1dat = chipset::read(chipset::registers::JOY1DAT);
        let ciaa = core::ptr::read_volatile(0x00BF_E001 as *const u8);
        Joystick::from_registers(joy1dat, ciaa, chipset::read(chipset::registers::POTGOR))
    }
}

/// What the CD32 pad says of its own buttons ([`Pad`]): the pin of the second axis asks it for them,
/// and each pulse on the pin of fire brings the next. With no pad there it reads the second button.
#[cfg_attr(target_arch = "m68k", optimize(size))]
fn pad_report() -> u16 {
    const PRA: *mut u8 = 0x00BF_E001 as *mut u8;
    const DDRA: *mut u8 = 0x00BF_E201 as *mut u8;
    const FIRE: u8 = 1 << 7;
    let mut report = 0;
    // SAFETY: the pin of fire is an output, and the port in the pad's mode, only in here; the other bits
    // of the two registers stay as they are, and no interrupt of the game or of the system it left on
    // writes them.
    unsafe {
        DDRA.write_volatile(DDRA.read_volatile() | FIRE);
        PRA.write_volatile(PRA.read_volatile() & !FIRE);
        chipset::write16(chipset::registers::POTGO, 0x6F00);
        for bit in 0..REPORT {
            // The pad's register is slow: a read of the CIA lasts about a microsecond on every processor.
            for _ in 0..8 {
                PRA.read_volatile();
            }
            report |= (chipset::read(chipset::registers::POTGOR) >> 14 & 1) << bit;
            PRA.write_volatile(PRA.read_volatile() | FIRE);
            PRA.write_volatile(PRA.read_volatile() & !FIRE);
        }
        DDRA.write_volatile(DDRA.read_volatile() & !FIRE);
        chipset::write16(chipset::registers::POTGO, 0xFF00);
    }
    report
}

/// What the player reads when the game's screen cannot be opened.
fn display_problem(problem: display::Problem) -> &'static [u8] {
    match problem {
        display::Problem::NoAga => b"HiraHira needs the AGA chipset.\n\0",
        display::Problem::NoScreen => {
            b"HiraHira cannot open a 640x512 interlaced screen with 64 colours.\n\0"
        }
        display::Problem::Copper => {
            b"HiraHira cannot find its bitplanes in the copper lists of the system.\n\0"
        }
        display::Problem::Blitter => b"HiraHira needs an interleaved screen and memory for its blits.\n\0",
    }
}
