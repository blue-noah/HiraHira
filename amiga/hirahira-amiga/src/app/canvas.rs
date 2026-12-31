//! What is in each cell of the field, of each buffer and of each sprite channel, and the drawing of a
//! frame, which redoes only what changed.

use hirahira_garden::Rgb;

use crate::blitter::{self, Buffers, Cookie, Square, Stalks};
use crate::copper;
use crate::display::{CHANNELS, Chains, Display};
use crate::field::{self, SIDE, Stack};
use crate::game::cascade::Cascade;
use crate::look::{self, FIELD, Sprite, Sprites};
use crate::memory::{Memory, Owned};
use crate::plants::Plants;
use crate::question::{self, Card};
use crate::sprites::{Bank, Chain, Distances, IMAGE_BYTES, Shown, Strip, Write};
use crate::sys::exec;

use super::colours::Fade;
use super::ema::{EMA_PARTS, Ema, EmaKey, ema_blits};
use super::images::{COOKIES, DIGITS, field_image};
use super::pair::{Flower, PAIR_WORDS, PairWrite};
use super::panels::Planes;
use super::season::FLOWER_FRAMES;
use super::swaying::{SWAY_IMAGES, Swaying};
use super::{KINDS, PLACES, World};

/// The field in our own memory: what is in each of its cells, and what is in each cell of each
/// buffer, to redo with the blitter only the cells that changed. Then the hardware sprites: the
/// season's flowers colour by colour, the images and the chains.
pub(super) struct Canvas {
    /// The field images in Chip RAM ([`COOKIES`]), the landing squares of each place, and the digit
    /// images.
    pub(super) cookies: [Cookie; COOKIES],
    pub(super) squares: [Square; PLACES],
    pub(super) stems: Stalks,
    pub(super) digit_cookies: [Cookie; DIGITS],
    /// The card shown, of the question before quitting or of the pause, or the painting goes back in its
    /// place ([`Under`]), and the buffers that do not show it as it is yet.
    pub(super) question_card: Option<(Card, Option<question::Row>)>,
    pub(super) question_stale: [bool; 2],
    pub(super) composed: [Option<Stack>; field::CELLS],
    /// The sprites and cells of the frame being drawn, kept here so as not to copy them.
    frame_sprites: Sprites,
    pub(super) frame_stacks: [Stack; field::CELLS],
    /// What is in `frame_stacks`, to redo only the stacks that change.
    pub(super) cells: field::Cells,
    /// When each cell of the bloom's gust lights up and bursts (ADR 0032).
    pub(super) cascade: Cascade,
    /// Whether `composed` is already like `frame_stacks`, and the cells that may not be.
    pub(super) settled: bool,
    pub(super) unsettled: [bool; field::CELLS],
    /// For each buffer, whether its cells are already those of `composed`, and those that may not
    /// be: the only ones to look at until the buffer has to be repainted in full.
    pub(super) synced: [bool; 2],
    stale: [[bool; field::CELLS]; 2],
    pub(super) drawn: Buffers<Stack, { field::CELLS }>,
    pub(super) ema: Buffers<Ema, { EMA_PARTS.len() }>,
    /// What the ema of the last draw comes from ([`EmaKey`]), and for each buffer whether it has it.
    ema_from: Option<EmaKey>,
    pub(super) ema_synced: [bool; 2],
    /// How many pixels each colour uses in the frames of each place, and in the open flowers and the frost.
    pub(super) usage: [[u32; 64]; PLACES],
    pub(super) open_usage: [[u32; 64]; KINDS],
    /// The fixed colours shifted by one, as in [`Indexed`], and their distances.
    pub(super) shifted: [Rgb; 64],
    pub(super) distances: Distances,
    /// The light, body and shadow tones of each kind, as fixed colours.
    pub(super) tones: [[u8; 3]; KINDS],
    /// The pair's bank, and for which places.
    pub(super) bank: Bank,
    pub(super) bank_for: Option<(u8, u8)>,
    /// The banks of every pair of different places, chosen once at the season change
    /// ([`World::capture`]): on the 68020 choosing one cost a few milliseconds with every new pair,
    /// in the loop that draws.
    pub(super) banks: [Bank; PLACES * PLACES],
    /// The two flowers of the pair, the pivot and the satellite, each in two attached sprites 64
    /// wide and with its own position: turning and sliding change only the control words.
    pub(super) flowers: [Option<(Flower, bool)>; 2],
    /// Where the image of each flower of the pair is in Chip RAM, among the frames already planar
    /// or the sway frames, if it is not in the merged bank.
    pub(super) flower_at: [Option<u32>; 2],
    /// The pieces of the pair read where they are, without a chain, for the measures.
    pub(super) direct: u32,
    /// The images of the flowers in the merged bank.
    pub(super) flower_strips: [Strip<4, SIDE>; 2],
    /// How many times the pair has taken a frame already planar, for the measures.
    pub(super) unpacked: u32,
    /// The row extents of the two flowers' frames, from the frame's stream.
    pub(super) extents: [[[u8; 2]; SIDE]; 2],
    /// The pair's banks down the screen for the next field, those already in the program and in the
    /// blocks (if `committed` is true) and where they are, and what is left to write in the lists.
    pub(super) plan: copper::Plan,
    pub(super) written: copper::Plan,
    pub(super) committed: bool,
    pub(super) placed: copper::Placed,
    pub(super) pending: PairWrite,
    /// All the season's frames already planar, in the flowers' banks, in Chip RAM at `frames_at`
    /// as the DMA reads them ([`sprite::fill_image`]), with the row extents here, unpacked once at
    /// the season change ([`Canvas::unpack_frames`]). Unpacking them when they were needed took a
    /// third of the stock A1200's CPU.
    pub(super) frames_at: u32,
    /// That Chip RAM.
    frames: Memory,
    pub(super) frame_extents: [[[u8; 2]; SIDE]; FLOWER_FRAMES],
    /// The sway frames already planar, in Chip RAM at `sway_at` (0 without the second disk), with
    /// their row extents: [`SWAY_ANGLES`] for each place of [`sway::Slots`].
    pub(super) sway_at: u32,
    pub(super) sway_extents: [[[u8; 2]; SIDE]; SWAY_IMAGES],
    pub(super) swaying: Swaying,
    /// The sprite images: a new number for every new image, and those of the pair.
    /// What is in Chip RAM for each channel, and what to write there.
    pub(super) images: u32,
    pub(super) flower_images: [u32; 2],
    pub(super) shown: [Shown; CHANNELS],
    pub(super) writes: [Write; CHANNELS],
    /// The bloom colour table: from fixed colour to reserved colour.
    pub(super) bloom_map: [u8; 256],
    /// The light of the flash and the average tone of the veil under the field.
    pub(super) light: Rgb,
    pub(super) veil: Rgb,
    pub(super) chains: Chains,
    /// The plants of the garden at the foot of the field (ADR 0041).
    pub(super) plants: Plants,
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
    pub(super) fn new() -> Option<Owned<Self>> {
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

/// The cells recomposed at most in one frame, besides the full redraw of the painting change.
const CELLS_PER_FRAME: usize = 6;

impl World {
    /// The frame in the back buffer: the ema and the changed cells, with the blits queued, which
    /// the blitter does while the CPU goes on; [`Display::swap`] waits for them. Then the debug
    /// panel, with the CPU.
    pub(super) fn draw(&mut self, display: &mut Display) {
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
}
