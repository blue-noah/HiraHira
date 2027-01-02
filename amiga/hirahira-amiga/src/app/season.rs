//! A season from the disk to the screen: read, painted in both buffers, and with everything the game
//! derives from its colours.

use hirahira_garden::Rgb;

use crate::assets;
use crate::blitter::{self, Blit, Spot};
use crate::bloom;
use crate::coded::{Tables, unpack_rows};
use crate::copper;
use crate::display::{self, Display};
use crate::field::{self, SIDE};
use crate::formats::{Banks, Cells, FIXED, Painting};
use crate::fubuki::Fubuki;
use crate::look::{self, EMA_CHANGING, FIELD, Frame};
use crate::packed::PALETTE;
use crate::sprites::{Bank, IMAGE_BYTES, IMAGE_WORDS, fill_image};
use crate::stems;
use crate::sys::graphics;
use crate::sys::{debug, exec};
use crate::unpack::unpack;

use super::canvas::Canvas;
use super::ema::{EMA_ROWS, EMA_WIDTH};
use super::images::{SETTLED, SHEET_CELLS, cells, frame_row, sheet_cell};
use super::pair::offset;
use super::panels::Planes;
use super::{FRAMES, FROST_COLUMN, FROST_KIND, KINDS, PLACES, RARE_COLUMN, RARE_KIND, World};

/// The words of one plane in a row of the flowers already planar for the sprites.
pub(super) const BANKED_WORDS: usize = 3;
/// The bytes of a frame of the flowers already planar: four planes per row.
const FRAME_BYTES: usize = SIDE * 4 * BANKED_WORDS * 2;
/// The bytes of the row extents of a frame, after the planes in the stream.
const EXTENT_BYTES: usize = SIDE * 2;

/// The width of the screen and of the row of the chunky painting.
const SCREEN: usize = display::WIDTH as usize;
/// The words of a screen row.
const SCREEN_WORDS: usize = SCREEN / 16;

/// The unpacking buffer: the whole buffer on screen, which is black while painting and is
/// rewritten in full at the end, and costs no Chip RAM. It holds the 64 KB window and more than
/// the longest run ([`unpack_rows`]): the painting goes through it moving the window once. Its last
/// 8 KB are the tables of the codes.
const UNPACK_BUFFER: usize = SCREEN * display::HEIGHT as usize * blitter::DEPTH / 8 - size_of::<Tables>();
const _: () = assert!(UNPACK_BUFFER >= 3 * 65_536);

/// The frames of a season already planar: all those of all the places.
pub(super) const FLOWER_FRAMES: usize = PLACES * FRAMES;

/// Unpacks stream `packed` of a frame already planar, in the slots of the flower's bank
/// ([`Banks`]), into image `image` in Chip RAM ([`sprite::fill_image`]), and its row extents into
/// `extents`; empty if it is missing.
///
/// # Safety
///
/// `image` is ours, [`IMAGE_BYTES`] long, aligned to 8 bytes, and the DMA does not read it.
pub(super) unsafe fn unpack_image(packed: Option<&[u8]>, image: u32, extents: &mut [[u8; 2]; SIDE]) {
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
}

/// Row `row` of the painting is being painted: the loader, if there is one, hears of it.
fn painted(fubuki: Option<&mut Fubuki>, row: usize) {
    if let Some(fubuki) = fubuki {
        fubuki.painted(u32::try_from(row).unwrap_or(0), display::HEIGHT);
    }
}

/// The season change shows the loader if it takes longer than this, fades included: 3 s.
pub(super) const LOADER_FIELDS: u32 = 150;
/// The fields of a season change besides the painting and the work after it: the fades out and in,
/// and the switches between the bare machine and the system. Measured: on the 68030 a change takes
/// 2.9 s, of which 1.8 s are the work.
pub(super) const CHANGE_FIELDS: u32 = 50;

/// A step of the loader, if there is one and its time has come ([`Fubuki::pulse`]).
fn pulse(fubuki: &mut Option<&mut Fubuki>) {
    if let Some(fubuki) = fubuki {
        fubuki.pulse();
    }
}

/// How many fields the rows of a painting take on this machine, before they are measured, and the
/// work after them: 2.6 s and 1.4 s on the 68020 of the stock A1200, 1.1 s and 0.5 s from the
/// 68030 on, measured in Copperline with the loader open (ADR 0036).
pub(super) fn paint_fields() -> (u32, u32) {
    if exec::has_68030() { (55, 25) } else { (130, 72) }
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

impl World {
    /// The painting of season `shown`, with the screen dark: unpacked row by row into the ring,
    /// which is in the buffer on screen, black; each row converted straight to planes in the back
    /// buffer, then copied with the blitter into the other one. The blitter also copies the painting
    /// under the field and under the ema into the game's Chip RAM; of the chunky only the part under
    /// the card of the question is kept, and the planes under the service ema. The veil is the average colour of the painting under the field, one
    /// pixel in four, taken while the rows go by.
    #[optimize(size)]
    pub(super) fn paint(&mut self, display: &mut Display, mut fubuki: Option<&mut Fubuki>) {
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
        // SAFETY: the end of the same buffer, after `UNPACK_BUFFER`, at an even address.
        let tables = unsafe { &mut *((front.base + UNPACK_BUFFER as u32) as *mut Tables) };
        let (field_x, field_y) = (usize::from(FIELD.x.cast_unsigned()), usize::from(FIELD.y.cast_unsigned()));
        let mut veil = Sampled::new();
        let _ = unpack_rows(painting.packed, tables, buffer, SCREEN, |row, pixels| {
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

    /// Season `shown` in the block, read if needed, and the head of its painting in the colours.
    /// False if it cannot be read.
    #[optimize(size)]
    pub(super) fn bring_season(&mut self, fubuki: Option<&mut Fubuki>) -> bool {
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
    pub(super) fn breathe(&self) {
        if let Some(painting) = Painting::parse(self.loader.head()) {
            crate::living::prepare(&painting, self.shown);
        }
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
