//! The falling pair on the hardware sprites: its images, its chains and the banks its colours come
//! from, line by line, prepared before the vertical blank and written after it.

use crate::copper;
use crate::display::{Display, PAIR, PETALS};
use crate::field::SIDE;
use crate::look::Frame;
use crate::packed::PackedCell;
use crate::sprites::{
    self as sprite, BANK, Content, IMAGE_BYTES, IMAGE_WORDS, Indexed, Origin, Placement, Shape, Write,
    image_word, visible,
};
use crate::sys::timer::Timer;

use super::canvas::Canvas;
use super::colours::Fade;
use super::images::{cells, frame_row, sheet_cell};
use super::swaying::SWAY_IMAGES;
use super::{FRAMES, PLACES, World};

/// The words of the list's fixed slots that the pair's banks change in two preparations before a
/// vertical blank, at most: for each slot the start of the line and the three slots of the
/// reload. Beyond that they are all rewritten.
pub(super) const PAIR_WORDS: usize = 2 * 7 * copper::ENTRIES;

/// The pair's banks prepared and not yet in the lists: the words of the fixed slots to rewrite,
/// or all of them, and where the slots will jump.
#[derive(Clone, Copy)]
pub(super) struct PairWrite {
    pub(super) words: [(usize, u16); PAIR_WORDS],
    pub(super) count: usize,
    pub(super) all: bool,
    pub(super) lows: [[u16; copper::ENTRIES]; 2],
    pub(super) ready: bool,
    /// Whether the chains arrived late: the banks wait for the beam to pass the pair.
    pub(super) held: Option<Held>,
    /// The first and the last line of the banks in the lists.
    pub(super) lines: (u16, u16),
}

/// The banks of chains that arrived late, seen only from the next field, or that were ready only once
/// the beam had reached the pair: they wait in this field for the beam to pass the last line of the
/// pair, old and new.
#[derive(Clone, Copy)]
pub(super) struct Held {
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

/// The lines kept, besides preparing the chains, for writing them after the vertical blank.
const REPREPARE_MARGIN: u32 = 8;

/// A flower of the pair as it is drawn in its image: the place, the frame and, for the open flower,
/// the sway frame: 0 for none, otherwise the index of the image among the sway frames plus one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Flower {
    place: u8,
    frame: Frame,
    sway: u8,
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
pub(super) const fn offset(base: u32, bytes: usize) -> u32 {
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

/// A flower of the pair as it is seen: the corner in the field, the rows of the image, the half
/// pixel, and the flower.
type Seen = ((i16, i16), core::ops::Range<usize>, bool, Flower);

impl World {
    /// True if the chains for this field can still be redone before the sprites start, by how long
    /// preparing them usually lasts. If not, those ready for the other parity are shown: on the
    /// screen the pair moves by one line of the interlaced frame for a field, while redone late it
    /// would stay where it was for a field. On the stock A1200 redoing them never fits; on the
    /// 68030 almost always.
    pub(super) fn reprepare_fits(&self, display: &Display, frequency: u32) -> bool {
        // A field is 313 lines, a fiftieth of the EClock frequency; a second at most.
        let lines = self.sprites_cost.min(frequency) * 313 / (frequency / 50).max(1);
        lines + REPREPARE_MARGIN < display.lines_to_sprites()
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
    pub(super) fn prepare_late(&mut self, display: &mut Display) {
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
    pub(super) fn prepare_sprites(&mut self, parity: u8, display: &mut Display, ahead: bool) {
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
    pub(super) fn commit_pair(&mut self, display: &mut Display) -> bool {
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
    pub(super) fn release_banks(&mut self, display: &mut Display) {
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
    pub(super) fn prepare_pair(&mut self, parity: u8) {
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
}

/// Recomposes the parts of the ema that change: over the painting, the previews in the niches and
/// the brushed score, centred on the paper.
/// The lines of a strip as a pair, for [`Content`].
fn span(lines: &core::ops::Range<usize>) -> (u16, u16) {
    (u16::try_from(lines.start).unwrap_or(u16::MAX), u16::try_from(lines.end).unwrap_or(u16::MAX))
}
