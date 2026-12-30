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

mod colours;
mod ema;
mod images;
mod measures;
mod pair;
mod panels;
mod season;
mod swaying;

use core::hash::Hash;

use hirahira_amiga_core::{
    BUTTONS_SEED, Fingerprint, REFERENCE_FINGERPRINT, SEED, TICKS, reference_buttons, seal,
};
use hirahira_core::{Buttons, Cell, Column, Event, Events, Game, Phase, Position, Row, Rules, VISIBLE_ROWS};
use hirahira_garden::{Date, Rgb, Season};

use crate::blitter::{self, Buffers, Cookie, Square, Stalks};
use crate::bloom;
use crate::chipset;
use crate::controls::{Controls, Frames, Joystick, Pace, Pad, REPORT};
use crate::copper;
use crate::debug::{self as overlay, Mode, Overlay};
use crate::display::{self, CHANNELS, Chains, Display, PETALS};
use crate::extras::Quiet;
use crate::field::{self, COLUMNS, GAME_CELLS, SIDE, Stack, Wind};
use crate::fubuki::{self, Fubuki};
use crate::game::cascade::Cascade;
use crate::gusts;
use crate::loader::Loader;
use crate::look::{self, CELL_HEIGHT, CELL_WIDTH, FIELD, Frame, Look, Sprite, Sprites};
use crate::memory::{Memory, Owned};
use crate::packed::PackedCell;
use crate::paula;
use crate::petals::{self, Kind, Petals};
use crate::plants::Plants;
use crate::pond::screen::Pond;
use crate::question::{self, Card, Question};
use crate::save::{Save, Seasons};
use crate::service::Machine;
use crate::sprites::{
    Bank, Chain, Content, Distances, IMAGE_BYTES, Origin, SPARE, Shown, Strip, Write, single_colours,
};
use crate::start::{Host, RETURN_ERROR, RETURN_FAIL, RETURN_OK, SAVE, Start, today};
use crate::stick::{Act, Stick};
use crate::sys::dos::Dos;
use crate::sys::graphics::Graphics;
use crate::sys::intuition::Intuition;
use crate::sys::lowlevel::LowLevel;
use crate::sys::timer::Timer;
use crate::sys::{debug, exec, peek16};
use crate::today::Play;
use crate::trace;

use colours::{Colours, Fade};
use ema::{EMA_PARTS, Ema, EmaKey, ema_blits};
use images::{COOKIES, DIGITS, SETTLED, SHEET_CELLS, chip_blocks, field_image};
use measures::{Merges, Points, Round, Stamps, Stats, mark, memory_report};
use pair::{Flower, PAIR_WORDS, PairWrite};
use panels::{Open, Planes};
use season::{FLOWER_FRAMES, paint_fields};
use swaying::{SWAY_IMAGES, Swaying};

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

/// How long after the vertical blank a loop that should draw passes the frame to the next loop,
/// in thousandths of a second: on the 68030 the ticks usually end within 3 ms, and when a pair
/// lands they take from 8 to 11.
const DEFER_AFTER_MS: u32 = 6;
/// The task's priority during the game: one above input.device.
const GAME_PRIORITY: i8 = 21;
/// Up to where a loop that draws, after the ticks, usually fits in the field, in thousandths of a
/// second: on the 68030 it is about 7.
const DRAW_FITS_MS: u32 = 12;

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

/// The Chip RAM that must stay free when the words of the service ema take theirs while the loader
/// is open: with AROS on the stock A1200 about 137 KB are left then, 45 KB before the loader's
/// pictures moved into `HiraHira.dat`.
const WORDS_SPARE: u32 = 32 * 1024;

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
