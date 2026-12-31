//! What the CPU writes straight into the planes of the screen: the service ema and the card of the
//! question, with the painting kept under them.

use crate::assets;
use crate::debug::{Mode, Sample, State};
use crate::display::{self, Display};
use crate::look;
use crate::memory::{Memory, Owned};
use crate::paula;
use crate::planar;
use crate::question::{self, Card};
use crate::service::{self, Band, Pieces as ServicePieces, Tablet};
use crate::start::stack;
use crate::sys::{Ptr, exec, offsets, peek16, peek32};

use super::World;
use super::canvas::Canvas;
use super::measures::{Points, Stamps, mark, memory_report, micros};

/// The painting under the card of the question before quitting, as its planes have it, kept only
/// while the card is shown or going away ([`World::show_question`]): the painting lives only in
/// the planes, and the service ema keeps its own ([`Open`]).
const UNDER_CARD: usize = question::WIDTH / 8 * display::DEPTH as usize * question::HEIGHT;

/// The bytes of the painting under the service ema: its six planes, row by row.
const UNDER_TABLET: usize = service::WORDS * 2 * display::DEPTH as usize * service::HEIGHT;

/// The service ema while it is open: its image, the painting under it, and its words.
pub(super) struct Open {
    pub(super) tablet: Tablet,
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
    pub(super) fn keep(&mut self, row: usize, planes: &Planes) {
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

/// The planes of a 640 × 512 BitMap with 6 planes, to write into with the CPU.
pub(super) struct Planes {
    planes: [*mut u8; display::DEPTH as usize],
    bytes_per_row: usize,
}

impl Planes {
    /// # Safety
    ///
    /// `bit_map` is a BitMap with 6 planes.
    pub(super) unsafe fn of(bit_map: Ptr) -> Self {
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
    pub(super) fn write(
        &self,
        pixels: &[u8],
        stride: usize,
        (x, y): (usize, usize),
        words: usize,
        rows: usize,
    ) {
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
    pub(super) fn plant(&self, slot: usize, row: usize, plane: usize, word: Option<u16>) -> u16 {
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

impl Canvas {
    /// The service ema and the card of the question, or the painting coming back in place of the
    /// card, into buffer `back` if it does not have them yet: with the CPU while the blitter works
    /// elsewhere. Of the tablet only what changed ([`Tablet::copy`]).
    pub(super) fn write_panels(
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

/// The ms after the start of a loop by which the service ema has finished drawing: the field lasts
/// 20.
const TABLET_UNTIL: u32 = 18;

impl World {
    /// A new painting while the card of the question is shown, or going away: what is under it is
    /// now this one, from the planes of `planes`.
    pub(super) fn keep_under_card(&self, planes: &Planes) {
        if let Some(under) = &self.under {
            planes.card_planes(under.start(), false);
        }
    }

    /// The service ema's part of a loop, out of the loop's code: closed, the loop pays only for the
    /// test that leads here.
    #[cold]
    #[inline(never)]
    #[optimize(size)]
    pub(super) fn serve(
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

    /// The question before quitting is asked, or the game paused, or neither any more: the card is
    /// written, or the painting goes back in its place, in both buffers. The held keys are forgotten, so that the pair does
    /// not move by itself on the way back. What is under the card is kept in memory taken with the
    /// system when it is asked, as the service ema's ([`World::toggle_debug`]), and given back once
    /// the card has gone ([`World::read_keys`]). Without that memory the game does not stop, or, if the
    /// menu or the question were asked for, it ends: true then, as nothing else would leave it.
    #[cold]
    #[inline(never)]
    #[optimize(size)]
    pub(super) fn show_question(&mut self, display: &mut Display) -> bool {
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
    pub(super) fn toggle_debug(&mut self, display: &mut Display) {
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
}
