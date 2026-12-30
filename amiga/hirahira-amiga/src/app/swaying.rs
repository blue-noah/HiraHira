//! The sway of the falling pair, from the extras of the second disk: which frames are unpacked, and
//! which one shows an angle.

use hirahira_core::Phase;

use crate::field::SIDE;
use crate::sprites::IMAGE_BYTES;
use crate::sway::{self, Slots};
use crate::sys::debug;

use super::World;
use super::pair::offset;
use super::season::{BANKED_WORDS, unpack_image};

/// The sway frames kept for each kind of flower, at most: the angles of the second disk.
const SWAY_ANGLES: usize = 12;
/// The sway frames kept, already planar ([`sway::Slots`]).
pub(super) const SWAY_IMAGES: usize = sway::KINDS * SWAY_ANGLES;

/// The sway frames of the second disk ([`crate::extras`]): which ones are unpacked, of which
/// season, in which order; for the measures, how many were unpacked and how many flowers of the
/// pair were shown with one.
#[derive(Clone, Copy)]
pub(super) struct Swaying {
    slots: Slots,
    pub(super) season: Option<usize>,
    angles: [i16; sway::MOST],
    count: usize,
    order: [usize; sway::MOST],
    pub(super) unpacked: u32,
    pub(super) shown: u32,
    /// How long unpacking a frame usually lasts, in EClock ticks: an average.
    cost: u32,
}

impl Swaying {
    /// Without the second disk.
    pub(super) const NONE: Self = Self {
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
pub(super) struct SwayChoice {
    slots: Slots,
    angles: [i16; sway::MOST],
    count: usize,
}

impl SwayChoice {
    /// The sway frame of kind `kind` nearest to `tenths` of a degree, among those unpacked, as
    /// the index of its image: none if the open flower is nearer.
    pub(super) fn image(&self, kind: u8, tenths: i16) -> Option<u8> {
        let slot = self.slots.slot(kind)?;
        let angle = sway::nearest(tenths, &self.angles[..self.count], self.slots.ready(kind))?;
        u8::try_from(slot * SWAY_ANGLES + angle).ok()
    }
}

impl World {
    /// Looks for the extras of the second disk, after the first season of disk 1 has arrived, and
    /// with them takes the Chip RAM of the sway frames: without one or the other the game plays as
    /// with disk 1 alone.
    #[inline(never)]
    #[optimize(size)]
    pub(super) fn find_extras(&mut self) {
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
    pub(super) fn reserve_extras(&mut self) {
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
    pub(super) fn sway_ready(&self) -> Option<SwayChoice> {
        let swaying = &self.canvas.swaying;
        (swaying.season == Some(self.shown)).then_some(SwayChoice {
            slots: swaying.slots,
            angles: swaying.angles,
            count: swaying.count.min(SWAY_ANGLES),
        })
    }

    /// One step of the sway frames, at the end of every loop: the reading from the second disk,
    /// the places of the kinds of the pair and of the next one, and one frame unpacked, if a place
    /// is not shown, the loop did not draw and, started at `begin`, still has the time for it
    /// before the next field. On the stock A1200 a frame costs a few milliseconds, and unpacking
    /// one in every loop that does not draw added several hundred skipped fields to the calm.
    #[inline(never)]
    pub(super) fn sway_step(&mut self, drawing: bool, begin: u32, frequency: u32) {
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
}
