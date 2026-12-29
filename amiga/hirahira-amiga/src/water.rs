//! The water of the paintings ripples: a few of the painting's colours are, in their bands, almost
//! only in its pond or stream, and each of them glints and darkens in turn, as the desktop's shader
//! does on the crests of its ripples (`hirahira_render`, `shader.wgsl`). Nothing is drawn: it is the
//! copper that loads other values for those colours ([`crate::living`]).
//!
//! Neighbouring tones are at different points of the ripple, so the light seems to run over the
//! water. The wave of light of the whole painting leaves these colours alone.

use hirahira_garden::Rgb;

use crate::copper::GROUP;
use crate::living::{MIDDLE, pack};

/// The most colour sets of a painting with water in them.
pub const POOLS: usize = 4;
/// The most colours of water in a painting.
pub const TONES: usize = 11;
/// The steps of a ripple.
pub const STEPS: usize = 16;
/// Every how many fields each set takes a step, as a shift: a ripple lasts 2.56 s, as on the
/// desktop. The sets take turns, one a field.
pub const SPEED: u32 = 3;

const _: () = assert!(POOLS <= 1 << SPEED);

/// A colour set with water in it, and which of its colours are the water's, a bit per colour.
pub type Pool = (u8, u16);

/// The water of the four paintings, season by season: the colours with at least four pixels out of
/// five in the ellipse of the water (`hirahira_render`, `weather.rs`), and none on the scroll's silk.
pub const POOLS_OF: [[Pool; POOLS]; 4] = [
    [(15, 1 << 4 | 1 << 5), (16, 1 << 2 | 1 << 5 | 1 << 7), (14, 1 << 7), (0, 0)],
    [
        (8, 1 << 5),
        (9, 1 << 3 | 1 << 6 | 1 << 10 | 1 << 14),
        (10, 1 << 2 | 1 << 6 | 1 << 8 | 1 << 10 | 1 << 14),
        (0, 0),
    ],
    [(13, 1 << 4 | 1 << 5 | 1 << 9), (14, 1 << 6 | 1 << 12), (15, 1 << 5), (0, 0)],
    [(10, 1 << 12 | 1 << 14), (11, 1 << 7), (0, 0), (0, 0)],
];

/// The light of a ripple, step by step, in 256ths over the colour as it is: long and dark in the
/// trough, short and bright on the crest.
const LIGHT: [i16; STEPS] = [-10, -8, -4, 2, 10, 20, 28, 32, 28, 20, 10, 2, -4, -8, -10, -11];

/// The ripples of a painting: the words of each colour of water at every step, pool after pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Water {
    /// The season, from 1; 0 for no water.
    season: u8,
    words: [[u32; STEPS]; TONES],
    /// The step each pool shows.
    shown: [u8; POOLS],
}

impl Water {
    /// No water: zeros, as the memory it lives in. It means something only from [`Water::fill`].
    pub const NONE: Self = Self { season: 0, words: [[0; STEPS]; TONES], shown: [0; POOLS] };

    /// The water of season `season`, whose colours come next ([`Water::prepare`]).
    pub fn fill(&mut self, season: usize) {
        #[allow(clippy::cast_possible_truncation, reason = "from 0 to 3")]
        {
            self.season = (season % POOLS_OF.len()) as u8 + 1;
        }
    }

    /// The pools of the season: none without one.
    fn pools(&self) -> &'static [Pool] {
        usize::from(self.season)
            .checked_sub(1)
            .and_then(|season| POOLS_OF.get(season))
            .map_or(&[], |pools| pools)
    }

    /// The colours of water in set `set`, a bit per colour.
    #[must_use]
    pub fn mask(&self, set: usize) -> u16 {
        self.pools().iter().filter(|pool| usize::from(pool.0) == set).fold(0, |mask, pool| mask | pool.1)
    }

    /// The colours of water with their place among [`Water::words`]: the pool, the set, the colour.
    fn tones(&self) -> impl Iterator<Item = (usize, (usize, usize, usize))> + use<> {
        let pools = self.pools();
        pools
            .iter()
            .enumerate()
            .flat_map(|(pool, &(set, mask))| {
                (0..GROUP)
                    .filter(move |colour| mask >> colour & 1 == 1)
                    .map(move |colour| (pool, usize::from(set), colour))
            })
            .enumerate()
    }

    /// The ripples of the colours of set `set`, which are `colours`.
    #[cfg_attr(target_arch = "m68k", optimize(size))]
    pub fn prepare(&mut self, set: usize, colours: &[Rgb; GROUP]) {
        for (tone, (_, _, colour)) in self.tones().filter(|(_, (_, of, _))| *of == set) {
            self.words[tone] = LIGHT.map(|light| {
                pack(colours[colour].map(|channel| {
                    let value = i32::from(channel) * (256 + i32::from(light)) / 256;
                    u8::try_from(value).unwrap_or(u8::MAX)
                }))
            });
        }
    }

    /// The pool whose turn it is at field `field`, if there is water in it, and its set.
    #[must_use]
    pub fn turn(&self, field: u32) -> Option<(usize, usize)> {
        let pool = (field % (1 << SPEED)) as usize;
        let &(set, mask) = self.pools().get(pool)?;
        (mask != 0).then_some((pool, usize::from(set)))
    }

    /// Pool `pool` takes the step of field `field`; its colours and their words go to `put`.
    #[cfg_attr(target_arch = "m68k", optimize(size))]
    pub fn step(&mut self, pool: usize, field: u32, put: impl FnMut(usize, u32)) {
        #[allow(clippy::cast_possible_truncation, reason = "sixteen steps")]
        let step = (field >> SPEED) as u8 % STEPS as u8;
        self.shown[pool] = step;
        self.show(pool, put);
    }

    /// The colours of pool `pool` as it shows them, and their words, to `put`.
    #[cfg_attr(target_arch = "m68k", optimize(size))]
    pub fn show(&self, pool: usize, mut put: impl FnMut(usize, u32)) {
        let Some(shown) = self.shown.get(pool) else {
            return;
        };
        for (tone, (_, _, colour)) in self.tones().filter(|(_, (of, ..))| *of == pool) {
            put(colour, self.words[tone][(usize::from(*shown) + 5 * tone) % STEPS]);
        }
    }

    /// The pool in set `set`, if any.
    #[must_use]
    pub fn pool_in(&self, set: usize) -> Option<usize> {
        self.pools().iter().position(|pool| usize::from(pool.0) == set && pool.1 != 0)
    }
}

/// The level at which the wave of light holds the water.
pub const LEVEL: usize = MIDDLE as usize;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copper::{BAND_ROWS, PAINTING_FIRST, sets_in_band};
    use crate::formats::Painting;
    use crate::living::unpack;
    use crate::look::FIELD;

    /// The desktop's waters: the centre and the radii of an ellipse, in parts of the painting.
    const WATERS: [[f64; 4]; 4] =
        [[0.93, 0.89, 0.2, 0.15], [0.72, 0.6, 0.36, 0.17], [0.82, 0.8, 0.26, 0.16], [0.87, 0.66, 0.16, 0.07]];

    #[test]
    fn the_colours_that_ripple_are_almost_only_in_the_water() {
        for (season, file) in [
            &include_bytes!("../../../assets/build/amiga/garden-spring.hhp")[..],
            include_bytes!("../../../assets/build/amiga/garden-summer.hhp"),
            include_bytes!("../../../assets/build/amiga/garden-autumn.hhp"),
            include_bytes!("../../../assets/build/amiga/garden-winter.hhp"),
        ]
        .into_iter()
        .enumerate()
        {
            let painting = Painting::parse(file).unwrap();
            let (width, height) = (usize::from(painting.width), usize::from(painting.height));
            let mut pixels = vec![0; width * height];
            assert_eq!(crate::unpack::unpack(painting.packed, &mut pixels), Some(width * height));
            let mut water = Water::NONE;
            water.fill(season);
            let [x0, y0, across, down] = WATERS[season];
            let part = |at: usize, of: usize| {
                f64::from(u32::try_from(at).unwrap()) / f64::from(u32::try_from(of).unwrap())
            };
            let (mut wet, mut dry, mut silk) = (0_u32, 0_u32, 0_u32);
            for (at, &pixel) in
                pixels.iter().enumerate().filter(|(_, pixel)| usize::from(**pixel) >= PAINTING_FIRST)
            {
                let (x, y) = (at % width, at / width);
                let pixel = usize::from(pixel) - PAINTING_FIRST;
                let set = sets_in_band(y / BAND_ROWS)[pixel / GROUP];
                if water.mask(set) >> (pixel % GROUP) & 1 == 0 {
                    continue;
                }
                let (column, row) = (i16::try_from(x).unwrap(), i16::try_from(y).unwrap());
                if (FIELD.x - 12..FIELD.right() + 12).contains(&column) {
                    let field = (FIELD.x..FIELD.right()).contains(&column)
                        && (FIELD.y..FIELD.bottom()).contains(&row);
                    silk += u32::from(!field);
                    continue;
                }
                let from = ((part(x, width) - x0) / across).powi(2) + ((part(y, height) - y0) / down).powi(2);
                *(if from < 1.0 { &mut wet } else { &mut dry }) += 1;
            }
            assert!(wet > 2_000 && wet > 8 * dry && silk < 60, "season {season}: {wet} {dry} {silk}");
        }
    }

    #[test]
    fn every_pool_takes_a_step_in_its_turn_without_a_jump() {
        for season in 0..4 {
            let mut water = Water::NONE;
            water.fill(season);
            for set in 0..crate::copper::SETS {
                water.prepare(set, &[[200, 150, 240]; GROUP]);
            }
            let tones = water.tones().count();
            assert!((3..=TONES).contains(&tones));
            let mut shown = std::collections::HashMap::new();
            let mut most = 0;
            for field in 0..512 {
                let Some((pool, set)) = water.turn(field) else {
                    continue;
                };
                assert_eq!(water.pool_in(set), Some(pool));
                let mut mask = 0;
                water.step(pool, field, |colour, words| {
                    mask |= 1 << colour;
                    let rgb = unpack(words);
                    if let Some(before) = shown.insert((set, colour), rgb) {
                        most = most.max(rgb[0].abs_diff(before[0]));
                    }
                });
                assert_eq!(mask, water.mask(set));
            }
            assert_eq!(shown.len(), tones, "all of them");
            assert!((1..=9).contains(&most), "{most}");
        }
    }
}
