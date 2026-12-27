//! The plants of the garden (ADR 0041) at the foot of the field, on the lower rod of the kakejiku:
//! one per column, they open one after the other from the left as the garden grows, and close again
//! when a full field halves it.
//!
//! On the desktop a plant grows continuously; here it has four stages, drawn small from the masters
//! ([`Images`], `hirahira_assets::amiga::plants`), and passes from one to the next no faster than
//! one plant every [`STEP_TICKS`]. A plant is one word wide and on a word of the planes, so the CPU
//! writes it into a buffer with 96 words, and only when it changes: between one change and the next
//! the plants cost a comparison.

use crate::look::layout::{PLANT, PLANTS};

/// The stages of a plant, from the bud to the open flower.
pub const STAGES: usize = 4;
/// The rows of a plant.
pub const ROWS: usize = PLANT.cast_unsigned() as usize;
/// The planes of the screen.
pub const PLANES: usize = 6;
/// The words of a row of an image: the mask, then the first five planes; the sixth has nothing.
const WORDS: usize = PLANES;
/// The bytes of a season's images, unpacked.
pub const BYTES: usize = PLANTS * STAGES * ROWS * WORDS * 2;
/// The ticks between one step of the plants and the next.
const STEP_TICKS: u32 = 10;
/// The mark of a buffer that has no plant there yet.
const NONE: u8 = u8::MAX;

/// The images of a season, place by place, stage by stage, row by row, big-endian.
pub type Images = [u8; BYTES];

/// The plants: the images of the season, the painting under them, how far each has grown and what
/// each buffer shows.
#[derive(Clone, Debug)]
pub struct Plants {
    images: Images,
    under: [[[u16; PLANES]; ROWS]; PLANTS],
    /// Whether this game has a garden to grow.
    growing: bool,
    stages: [u8; PLANTS],
    drawn: [[u8; PLANTS]; 2],
    /// For each buffer, whether it may show them as they were: the only thing a frame looks at.
    stale: [bool; 2],
    stepped: u32,
}

impl Plants {
    /// No plants.
    pub const NEW: Self = Self {
        images: [0; BYTES],
        under: [[[0; PLANES]; ROWS]; PLANTS],
        growing: false,
        stages: [0; PLANTS],
        drawn: [[NONE; PLANTS]; 2],
        stale: [false; 2],
        stepped: 0,
    };

    /// The memory of the season's images, to unpack them there.
    pub const fn images_mut(&mut self) -> &mut Images {
        &mut self.images
    }

    /// A new painting, without plants on it, whose words `word` gives for a plant, a row and a plane:
    /// all in bud again, and to be drawn in both buffers.
    #[cfg_attr(target_arch = "m68k", optimize(size))]
    pub fn plant(&mut self, word: impl Fn(usize, usize, usize) -> u16) {
        for (slot, under) in self.under.iter_mut().enumerate() {
            for (row, words) in under.iter_mut().enumerate() {
                *words = core::array::from_fn(|plane| word(slot, row, plane));
            }
        }
        self.stages = [0; PLANTS];
        self.drawn = [[NONE; PLANTS]; 2];
        self.stale = [self.growing; 2];
    }

    /// The garden has grown by `grown` out of `garden`, at tick `now`: the first plant that is not at
    /// its stage takes a step towards it. With `garden` 0 there is no garden, and no plants.
    pub fn grow(&mut self, grown: u16, garden: u16, now: u32) {
        if garden == 0 {
            return;
        }
        if !self.growing {
            self.growing = true;
            self.stale = [true; 2];
        }
        if now.wrapping_sub(self.stepped) < STEP_TICKS {
            return;
        }
        for (slot, stage) in (0_u8..).zip(&mut self.stages) {
            let wanted = stage_of(slot, grown, garden);
            if *stage != wanted {
                *stage = if *stage < wanted { *stage + 1 } else { *stage - 1 };
                self.stepped = now;
                self.stale = [true; 2];
                return;
            }
        }
    }

    /// Whether buffer `buffer` has plants to be drawn.
    #[must_use]
    pub const fn stale(&self, buffer: usize) -> bool {
        self.stale[buffer]
    }

    /// Writes into buffer `buffer` the plants that it does not show as they are, with `put`: the
    /// plant, the row, the plane and the word. How many it wrote.
    pub fn draw(&mut self, buffer: usize, mut put: impl FnMut(usize, usize, usize, u16)) -> usize {
        if !core::mem::take(&mut self.stale[buffer]) {
            return 0;
        }
        let mut written = 0;
        for (slot, &stage) in self.stages.iter().enumerate() {
            if self.drawn[buffer][slot] == stage {
                continue;
            }
            self.drawn[buffer][slot] = stage;
            written += 1;
            let first = (slot * STAGES + usize::from(stage) % STAGES) * ROWS * WORDS * 2;
            let rows = self.images[first..first + ROWS * WORDS * 2].as_chunks::<{ WORDS * 2 }>().0;
            for (row, (words, under)) in rows.iter().zip(&self.under[slot]).enumerate() {
                let word = |at: usize| u16::from_be_bytes([words[2 * at], words[2 * at + 1]]);
                let mask = word(0);
                for (plane, &below) in under.iter().enumerate() {
                    let flower = if plane + 1 < WORDS { word(plane + 1) } else { 0 };
                    put(slot, row, plane, below & !mask | flower);
                }
            }
        }
        written
    }
}

/// The stage of plant `slot` in a garden grown by `grown` out of `garden`: each plant takes a share
/// of the garden, one after the other, and it is open at the end of its own.
fn stage_of(slot: u8, grown: u16, garden: u16) -> u8 {
    let garden = u32::from(garden.max(1));
    #[allow(clippy::cast_possible_truncation, reason = "six plants")]
    let share = (u32::from(grown) * PLANTS as u32).saturating_sub(u32::from(slot) * garden).min(garden);
    #[allow(clippy::cast_possible_truncation, reason = "from 0 to 3")]
    let stage = (share * (STAGES as u32 - 1) / garden) as u8;
    stage
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unpack::unpack;

    #[test]
    fn the_plants_open_one_after_the_other_from_the_left() {
        assert!((0..6).all(|slot| stage_of(slot, 0, 100) == 0));
        assert_eq!([0, 1, 2].map(|slot| stage_of(slot, 17, 100)), [3, 0, 0]);
        assert_eq!([0, 1, 2, 3].map(|slot| stage_of(slot, 45, 100)), [3, 3, 2, 0]);
        assert_eq!(stage_of(5, 99, 100), 2, "the last opens only with the season");
        assert!((0..6).all(|slot| stage_of(slot, 100, 100) == 3 && stage_of(slot, 900, 100) == 3));
        assert_eq!(stage_of(0, 5, 0), 3, "without a garden it does not divide by zero");
    }

    #[test]
    fn a_plant_takes_a_step_at_a_time_forwards_and_back() {
        let mut plants = Plants::NEW;
        plants.grow(50, 100, 10);
        assert_eq!(plants.stages, [1, 0, 0, 0, 0, 0]);
        plants.grow(50, 100, 12);
        assert_eq!(plants.stages, [1, 0, 0, 0, 0, 0], "not so soon");
        for step in 2..20 {
            plants.grow(50, 100, step * STEP_TICKS);
        }
        assert_eq!(plants.stages, [3, 3, 3, 0, 0, 0]);
        for step in 20..40 {
            plants.grow(25, 100, step * STEP_TICKS);
        }
        assert_eq!(plants.stages, [3, 1, 0, 0, 0, 0], "a full field halved the garden");
    }

    #[test]
    fn each_buffer_is_written_only_where_a_plant_changed() {
        let mut plants = Plants::NEW;
        // The first plant's bud: the leftmost pixel of its first row, in colour 1.
        plants.images_mut()[..4].copy_from_slice(&[0x80, 0, 0x80, 0]);
        plants.plant(|_, _, _| 0xFFFF);
        assert_eq!(plants.draw(0, |_, _, _, _| {}), 0, "no garden, no plants");
        plants.grow(0, 100, 0);
        let mut first = [0; PLANES];
        let written = plants.draw(0, |slot, row, plane, word| {
            if slot == 0 && row == 0 {
                first[plane] = word;
            }
        });
        assert_eq!((written, first), (PLANTS, [0xFFFF, 0x7FFF, 0x7FFF, 0x7FFF, 0x7FFF, 0x7FFF]));
        assert_eq!(plants.draw(0, |_, _, _, _| {}), 0);
        plants.grow(10, 100, 50);
        assert_eq!(plants.draw(0, |slot, _, _, _| assert_eq!(slot, 0)), 1);
        assert_eq!(plants.draw(1, |_, _, _, _| {}), PLANTS, "the other buffer had none");
        plants.plant(|_, _, _| 0);
        assert_eq!((plants.stages, plants.draw(1, |_, _, _, _| {})), ([0; PLANTS], PLANTS));
    }

    #[test]
    fn every_season_s_images_grow_from_the_bud_and_stay_in_their_mask() {
        for file in [
            &include_bytes!("../../../assets/build/amiga/plants-spring.hhg")[..],
            include_bytes!("../../../assets/build/amiga/plants-summer.hhg"),
            include_bytes!("../../../assets/build/amiga/plants-autumn.hhg"),
            include_bytes!("../../../assets/build/amiga/plants-winter.hhg"),
        ] {
            let mut images = [0; BYTES];
            assert_eq!(unpack(file, &mut images), Some(BYTES));
            let words: Vec<u16> = images.as_chunks().0.iter().map(|word| u16::from_be_bytes(*word)).collect();
            let covered = |image: usize| -> u32 {
                words[image * ROWS * WORDS..][..ROWS * WORDS]
                    .chunks(WORDS)
                    .map(|row| row[0].count_ones())
                    .sum()
            };
            for place in 0..PLANTS {
                let [bud, .., open] = [0, 1, 2, 3].map(|stage| covered(place * STAGES + stage));
                assert!(bud > 0 && bud < open, "place {place}: {bud} {open}");
            }
            assert!(words.chunks(WORDS).all(|row| row[1..].iter().all(|plane| plane & !row[0] == 0)));
        }
    }
}
