//! The painting colours with the copper: 32 per band of rows, chosen for all the bands together.
//!
//! The screen has 64 colours. The file's 24 fixed ones are ink, paper and flowers, 8 belong to
//! the bloom; the painting's 32 sit in two groups of [`GROUP`], A (32–47) and B (48–63), which the
//! game's copper reloads in turn every [`BAND_ROWS`] frame rows. Each group lives for two bands
//! and each band sees 32 painting colours: [`SETS`] sets of 16 colours in all.
//!
//! - Set 0 lives only in band 0, in slot B.
//! - Set k ≥ 1 is loaded at the start of band k − 1, in slot A if k − 1 is even and B if it is
//!   odd ([`slot`]), and lives in bands k − 1 and k.
//! - At the top of the screen A ← set 1 and B ← set 0 are loaded; in band b, from 1 to 15, the
//!   slot of b is reloaded with set b + 1. In the first [`LOAD_ROWS`] rows of the band the copper
//!   is still writing that slot: it is not used there ([`row`]).
//!
//! **The choice**: set 0 is the median cut of band 0. Then, band by band, the new set b + 1 is
//! chosen with a grouped k-means ([`refine_groups`]): the pixels of band b, without the reload
//! rows, can take set b (already fixed) and the new one; those of the next band, with weight ½,
//! only the new one, because set b is no longer there. So each set serves well the two bands it
//! lives in. Each colour is rounded to 24 bits, like the AGA registers.
//!
//! **The dithering** is serpentine Floyd–Steinberg at half strength ([`STRENGTH`]), in Oklab: each
//! painting pixel chooses among the colours valid at its row, never among 0–31. The mount is not
//! dithered: ink and paper stay 0–2, its other pixels take the nearest colour among those of the
//! row, and count in the choice of the colours like the painting.
//!
//! **Pixels that pack** (issue #242): among the colours that are as good as the nearest, or worse by less
//! than the eye sees ([`SLACK`]), a pixel takes the one that goes on with a piece already drawn above it
//! ([`Copy`]), and the dithering carries the difference on. The LZ then finds longer copies: the four
//! gardens take 12 % less room on the disk, and the game reads them as before.
//!
//! **The order of the colours** inside a set does not show on the screen, but the LZ sees it: at the
//! end each set takes the order of the one before it in its slot ([`Painting::align`]), so that a
//! tone keeps its index down the screen and the packer finds longer copies.

use super::colour::{Lab, Rgb, distance, lab, nearest, rgb_of};
use super::layout::{SCREEN_HEIGHT, SCREEN_WIDTH};
use super::pack::pack;
use super::palette::{PAINTING_START, ROUNDS, STATIC};
use super::quantize::{Group, median_cut, refine_groups};

/// The frame rows of a band.
pub const BAND_ROWS: usize = 32;
/// The rows at the top of a band in which the copper reloads a group.
pub const LOAD_ROWS: usize = 4;
/// The bands of the screen.
pub const BANDS: usize = HEIGHT / BAND_ROWS;
/// The painting's colour sets: one more than the bands.
pub const SETS: usize = BANDS + 1;
/// The colours of a group.
pub const GROUP: usize = 16;
/// The strength of the dithering.
pub const STRENGTH: f32 = 0.5;
/// How much further than the nearest colour, in Oklab, a colour that packs better can be. Looked at on
/// the four gardens: 0.01 does not show even three times as large, 0.03 draws streaks.
pub const SLACK: f32 = 0.01;
/// The rows above, and the columns on each side, in which a piece to go on with is looked for.
const ABOVE: (usize, usize) = (12, 24);
/// The most pixels compared to choose the piece.
const COMPARED: usize = 11;

const WIDTH: usize = SCREEN_WIDTH.cast_unsigned() as usize;
const HEIGHT: usize = SCREEN_HEIGHT.cast_unsigned() as usize;

/// The slot of set `set`: 0 for A, 1 for B.
#[must_use]
pub const fn slot(set: usize) -> usize {
    if set == 0 { 1 } else { (set - 1) % 2 }
}

/// The sets in slots A and B at row `y`, and the slot the copper is reloading, if any.
#[must_use]
pub const fn row(y: usize) -> ([usize; 2], Option<usize>) {
    let band = y / BAND_ROWS;
    let mut sets = [0; 2];
    sets[slot(band + 1)] = band + 1;
    sets[1 - slot(band + 1)] = band;
    let loading = band > 0 && y % BAND_ROWS < LOAD_ROWS;
    (sets, if loading { Some(slot(band + 1)) } else { None })
}

/// What a screen pixel wants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// The painting, to be dithered: the colour in Oklab.
    Painted(Lab),
    /// The mount, on the nearest colour of the row: the colour in Oklab.
    Mount(Lab),
    /// A fixed screen colour: ink or paper.
    Fixed(u8),
}

/// A painting ready for the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Painting {
    /// Colours 0–23: ink, paper and flowers.
    pub statics: Vec<Rgb>,
    /// The painting's colour sets, [`SETS`] of [`GROUP`].
    pub sets: Vec<Vec<Rgb>>,
    /// The index of each pixel, from 0 to 63, row by row.
    pub pixels: Vec<u8>,
}

impl Painting {
    /// The 64 screen colours at row `y`: in the reload rows, the slot being reloaded already has
    /// the new set. The bloom is black.
    #[must_use]
    pub fn colours(&self, y: usize) -> Vec<Rgb> {
        let mut colours = self.statics.clone();
        colours.resize(usize::from(PAINTING_START), [0; 3]);
        for set in row(y).0 {
            colours.extend(&self.sets[set]);
        }
        colours
    }

    /// The same picture, with the colours of each set in the order the LZ packs best: each in the
    /// place of the colour it resembles in the set the slot had before, two bands above. The pairs
    /// are found by swaps, as long as one brings them nearer: their distance in Oklab, weighed by
    /// the pixels of both. A painting already in order stays as it is.
    #[must_use]
    pub fn align(mut self) -> Self {
        let mut counts = vec![[0_u32; GROUP]; SETS];
        self.each_painted(|set, index, _| counts[set][index] += 1);
        // For each set, the old place of the colour in each new place.
        let mut orders: Vec<[usize; GROUP]> = vec![core::array::from_fn(|at| at); SETS];
        for set in 2..SETS {
            let above = orders[set - 2];
            let cost = |mine: usize, place: usize| {
                let theirs = above[place];
                let (a, b) = (lab(self.sets[set][mine]), lab(self.sets[set - 2][theirs]));
                let distance: f64 = (0..3).map(|axis| f64::from(a[axis] - b[axis]).powi(2)).sum();
                (distance * f64::from(counts[set][mine]) * f64::from(counts[set - 2][theirs])).sqrt()
            };
            let order = &mut orders[set];
            let mut swapped = true;
            while swapped {
                swapped = false;
                for a in 1..GROUP {
                    for b in 0..a {
                        let now = cost(order[a], a) + cost(order[b], b);
                        if cost(order[b], a) + cost(order[a], b) < now - 1e-9 {
                            order.swap(a, b);
                            swapped = true;
                        }
                    }
                }
            }
        }
        self.each_painted(|set, index, pixel| {
            let place = orders[set].iter().position(|&old| old == index).unwrap_or(index);
            *pixel = *pixel - u8::try_from(index).unwrap_or(0) + u8::try_from(place).unwrap_or(0);
        });
        for (set, order) in self.sets.iter_mut().zip(&orders) {
            *set = order.iter().map(|&old| set[old]).collect();
        }
        self
    }

    /// Every pixel in the painting's colours, with its set and its place in it, to `each`.
    fn each_painted(&mut self, mut each: impl FnMut(usize, usize, &mut u8)) {
        for (y, line) in self.pixels.chunks_mut(WIDTH).enumerate() {
            let sets = row(y).0;
            for pixel in line {
                if let Some(at) = pixel.checked_sub(PAINTING_START).map(usize::from) {
                    each(sets[at / GROUP], at % GROUP, pixel);
                }
            }
        }
    }

    /// The `.hhp` file.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let stream = pack(&self.pixels);
        let mut file = b"HHPN".to_vec();
        #[allow(clippy::cast_possible_truncation, reason = "small constants")]
        let header = [
            1,
            WIDTH as u16,
            HEIGHT as u16,
            BAND_ROWS as u16,
            LOAD_ROWS as u16,
            SETS as u16,
            u16::from(PAINTING_START),
            GROUP as u16,
        ];
        for value in header {
            file.extend(value.to_be_bytes());
        }
        file.extend(u32::try_from(stream.len()).unwrap_or(u32::MAX).to_be_bytes());
        file.extend(self.statics.iter().flatten());
        file.extend(self.sets.iter().flatten().flatten());
        file.extend(stream);
        file
    }
}

/// The colours `colours` rounded to 24 bits, and padded to [`GROUP`] with the last one (or black).
fn group(colours: Vec<Lab>) -> Vec<Lab> {
    let mut colours: Vec<Lab> = colours.into_iter().map(|colour| lab(rgb_of(colour))).collect();
    let last = colours.last().copied().unwrap_or([0.0; 3]);
    colours.resize(GROUP, last);
    colours
}

/// The colours of the painting and mount pixels in the rows `rows`.
fn samples(targets: &[Target], rows: core::ops::Range<usize>) -> Vec<Lab> {
    targets[rows.start * WIDTH..rows.end * WIDTH]
        .iter()
        .filter_map(|target| match target {
            Target::Painted(colour) | Target::Mount(colour) => Some(*colour),
            Target::Fixed(_) => None,
        })
        .collect()
}

/// The colours of a row, with their index on the screen, and the colour a pixel wants.
struct Wanted<'a> {
    indices: &'a [u8],
    colours: &'a [Lab],
    colour: Lab,
}

impl Wanted<'_> {
    /// The place among the row's colours of the pixel `index`, if it is at most `limit` from the colour.
    fn near(&self, index: u8, limit: f32) -> Option<usize> {
        let place = self.indices.iter().position(|other| *other == index)?;
        (distance(self.colours[place], self.colour).sqrt() <= limit).then_some(place)
    }
}

/// The piece above that a row is going on with: how many pixels back it is, if there is one.
#[derive(Default)]
struct Copy {
    back: Option<usize>,
}

impl Copy {
    /// The colour for the pixel at `at`, which wants `wanted`, among those of its row: that of the piece
    /// it goes on with, if it is good enough; or else that of the piece above most like the pixels just
    /// drawn, to the left if `forward`; or else the nearest.
    fn choose(&mut self, pixels: &[u8], at: usize, forward: bool, wanted: &Wanted) -> usize {
        let best = nearest(wanted.colours, wanted.colour);
        let limit = distance(wanted.colours[best], wanted.colour).sqrt() + SLACK;
        let follow = |back: usize| wanted.near(pixels[at.checked_sub(back)?], limit);
        if let Some(place) = self.back.and_then(follow) {
            return place;
        }
        let x = at % WIDTH;
        let drawn = if forward { x } else { WIDTH - 1 - x }.min(COMPARED);
        let (rows, columns) = ABOVE;
        let mut found = (0, None);
        for back in (1..=rows).flat_map(|row| row * WIDTH - columns..=row * WIDTH + columns) {
            let Some(place) = follow(back) else { continue };
            let same = (1..=drawn)
                .map(|step| if forward { at - step } else { at + step })
                .take_while(|before| {
                    before.checked_sub(back).is_some_and(|from| pixels[from] == pixels[*before])
                })
                .count();
            let score = 1 + 2 * same + usize::from(place == best);
            if score > found.0 {
                found = (score, Some((back, place)));
            }
        }
        self.back = found.1.map(|(back, _)| back);
        found.1.map_or(best, |(_, place)| place)
    }
}

/// The colour sets for the screen `targets`, in Oklab, already at 24 bits.
#[must_use]
pub fn sets(targets: &[Target]) -> Vec<Vec<Lab>> {
    let mut sets = vec![group(median_cut(&samples(targets, 0..BAND_ROWS), GROUP))];
    let both = [true; 2 * GROUP];
    let only_new: Vec<bool> = (0..2 * GROUP).map(|at| at >= GROUP).collect();
    for band in 0..BANDS {
        let top = band * BAND_ROWS;
        let here = samples(targets, top + if band > 0 { LOAD_ROWS } else { 0 }..top + BAND_ROWS);
        let next = if band + 1 < BANDS {
            samples(targets, top + BAND_ROWS..top + 2 * BAND_ROWS)
        } else {
            Vec::new()
        };
        let start = group(median_cut(&[here.as_slice(), &next].concat(), GROUP));
        let centres = [sets[band].clone(), start].concat();
        let groups = [
            Group { colours: &here, weight: 1.0, allowed: &both },
            Group { colours: &next, weight: 0.5, allowed: &only_new },
        ];
        let refined = refine_groups(&groups, centres, &only_new, ROUNDS);
        sets.push(group(refined[GROUP..].to_vec()));
    }
    sets
}

/// The screen `targets`, [`SCREEN_WIDTH`] wide, with the fixed colours `statics` (0–23).
///
/// # Panics
///
/// If `targets` does not cover the screen or the fixed colours are not [`STATIC`].
#[must_use]
pub fn quantize(targets: &[Target], statics: Vec<Rgb>) -> Painting {
    assert_eq!(targets.len(), WIDTH * HEIGHT, "one pixel per screen dot");
    assert_eq!(statics.len(), STATIC, "there are {STATIC} fixed colours");
    let sets = sets(targets);
    let mut work: Vec<Lab> = targets
        .iter()
        .map(|target| match target {
            Target::Painted(colour) | Target::Mount(colour) => *colour,
            Target::Fixed(_) => [0.0; 3],
        })
        .collect();
    let mut pixels = vec![0_u8; WIDTH * HEIGHT];
    for y in 0..HEIGHT {
        let (row_sets, loading) = row(y);
        let mut indices = Vec::with_capacity(2 * GROUP);
        let mut colours = Vec::with_capacity(2 * GROUP);
        for (place, set) in row_sets.into_iter().enumerate().filter(|(place, _)| Some(*place) != loading) {
            for (at, colour) in sets[set].iter().enumerate() {
                indices.push(u8::try_from(usize::from(PAINTING_START) + place * GROUP + at).unwrap_or(0));
                colours.push(*colour);
            }
        }
        let forward = y % 2 == 0;
        let mut copy = Copy::default();
        for step in 0..WIDTH {
            let x = if forward { step } else { WIDTH - 1 - step };
            let at = y * WIDTH + x;
            match targets[at] {
                Target::Fixed(index) => pixels[at] = index,
                Target::Mount(colour) => pixels[at] = indices[nearest(&colours, colour)],
                Target::Painted(_) => {
                    let colour = work[at];
                    let wanted = Wanted { indices: &indices, colours: &colours, colour };
                    let chosen = copy.choose(&pixels, at, forward, &wanted);
                    pixels[at] = indices[chosen];
                    let error = [0, 1, 2].map(|axis| (colour[axis] - colours[chosen][axis]) * STRENGTH);
                    let ahead = if forward { x + 1 } else { x.wrapping_sub(1) };
                    let behind = if forward { x.wrapping_sub(1) } else { x + 1 };
                    for (column, line, share) in [
                        (ahead, y, 7.0 / 16.0),
                        (behind, y + 1, 3.0 / 16.0),
                        (x, y + 1, 5.0 / 16.0),
                        (ahead, y + 1, 1.0 / 16.0),
                    ] {
                        if column < WIDTH
                            && line < HEIGHT
                            && matches!(targets[line * WIDTH + column], Target::Painted(_))
                        {
                            let cell = &mut work[line * WIDTH + column];
                            for axis in 0..3 {
                                cell[axis] += error[axis] * share;
                            }
                        }
                    }
                }
            }
        }
    }
    let sets = sets.iter().map(|set| set.iter().map(|colour| rgb_of(*colour)).collect()).collect();
    Painting { statics, sets, pixels }.align()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amiga::pack::unpack;
    use crate::amiga::palette::SCREEN;

    #[test]
    fn the_sets_take_turns_in_the_two_slots_band_after_band() {
        assert_eq!((0..5).map(slot).collect::<Vec<_>>(), [1, 0, 1, 0, 1]);
        assert_eq!(row(0), ([1, 0], None), "at the top A ← 1 and B ← 0");
        assert_eq!(row(31), ([1, 0], None));
        assert_eq!(row(32), ([1, 2], Some(1)), "band 1 reloads B with set 2");
        assert_eq!(row(35), ([1, 2], Some(1)));
        assert_eq!(row(36), ([1, 2], None));
        assert_eq!(row(64), ([3, 2], Some(0)), "band 2 reloads A with set 3");
        assert_eq!(row(511), ([15, 16], None));
        assert_eq!((BANDS, SETS), (16, 17));
    }

    /// A screen that fades from red at the top to blue at the bottom, with a strip of mount and
    /// one of ink.
    fn targets() -> Vec<Target> {
        (0..WIDTH * HEIGHT)
            .map(|at| {
                let (x, y) = (at % WIDTH, at / WIDTH);
                #[allow(clippy::cast_possible_truncation, reason = "few values")]
                let fade = (y * 255 / (HEIGHT - 1)) as u8;
                let shade = u8::try_from(x % 64).unwrap();
                match x {
                    0..8 => Target::Fixed(2),
                    8..16 => Target::Mount(lab([200, 170, 90])),
                    _ => Target::Painted(lab([255 - fade, 40 + shade, fade])),
                }
            })
            .collect()
    }

    #[test]
    fn every_pixel_uses_only_the_colours_of_its_row_and_the_painting_never_the_fixed_ones() {
        let targets = targets();
        let painting = quantize(&targets, vec![[9, 9, 9]; STATIC]);
        assert_eq!(painting.sets.len(), SETS);
        assert!(painting.sets.iter().all(|set| set.len() == GROUP));
        for y in 0..HEIGHT {
            let (_, loading) = row(y);
            for x in 0..WIDTH {
                let pixel = painting.pixels[y * WIDTH + x];
                if x < 8 {
                    assert_eq!(pixel, 2, "the paper stays fixed");
                    continue;
                }
                assert!(pixel >= PAINTING_START && usize::from(pixel) < SCREEN, "{x} {y}: {pixel}");
                let place = usize::from(pixel - PAINTING_START) / GROUP;
                assert_ne!(Some(place), loading, "{x} {y}: a slot being reloaded");
            }
        }
        // The colours follow the fade: red at the top, blue at the bottom.
        let colour = |x: usize, y: usize| painting.colours(y)[usize::from(painting.pixels[y * WIDTH + x])];
        assert!(colour(300, 2)[0] > 200 && colour(300, 509)[2] > 200, "red at the top, blue at the bottom");
        // The mount sits on the nearest colour, without dithering.
        let gold = colour(12, 300);
        assert!(gold.iter().zip([200, 170, 90]).all(|(got, want)| got.abs_diff(want) < 24), "{gold:?}");
        assert_eq!(painting.colours(0).len(), SCREEN);
        assert_eq!(painting.colours(0)[24..32], [[0; 3]; 8], "the bloom is black");
    }

    #[test]
    fn the_file_has_its_header_the_colours_and_the_packed_pixels() {
        let targets = targets();
        let painting = quantize(&targets, (0..STATIC).map(|at| [u8::try_from(at).unwrap(); 3]).collect());
        let file = painting.encode();
        let word = |at: usize| u16::from_be_bytes([file[at], file[at + 1]]);
        assert_eq!(&file[..4], b"HHPN");
        assert_eq!(
            (1..10).map(|at| word(2 * at + 2)).collect::<Vec<_>>()[..8],
            [1, 640, 512, 32, 4, 17, 32, 16]
        );
        let length = u32::from_be_bytes(file[20..24].try_into().unwrap()) as usize;
        assert_eq!(file.len(), 912 + length);
        assert_eq!(file[24..27], [0, 0, 0]);
        assert_eq!(file[93..96], [23, 23, 23]);
        assert_eq!(file[96..99], painting.sets[0][0]);
        let mut pixels = vec![0; WIDTH * HEIGHT];
        assert_eq!(unpack::unpack(&file[912..], &mut pixels), Some(pixels.len()));
        assert_eq!(pixels, painting.pixels);
    }

    /// The painting of a `.hhp` file.
    fn read(file: &[u8]) -> Painting {
        let rgbs = |bytes: &[u8]| bytes.as_chunks::<3>().0.to_vec();
        let mut pixels = vec![0; WIDTH * HEIGHT];
        assert_eq!(unpack::unpack(&file[912..], &mut pixels), Some(pixels.len()));
        let sets = rgbs(&file[96..912]).chunks(GROUP).map(<[Rgb]>::to_vec).collect();
        Painting { statics: rgbs(&file[24..96]), sets, pixels }
    }

    /// The colour of every pixel, as the screen shows it.
    fn shown(painting: &Painting) -> Vec<Rgb> {
        let colours: Vec<_> = (0..HEIGHT).map(|y| painting.colours(y)).collect();
        let pixels = painting.pixels.iter().enumerate();
        pixels.map(|(at, &pixel)| colours[at / WIDTH][usize::from(pixel)]).collect()
    }

    #[test]
    fn sets_out_of_order_come_back_in_order_with_the_same_picture_in_fewer_bytes() {
        let painting = quantize(&targets(), vec![[9, 9, 9]; STATIC]);
        assert!(painting.clone().align() == painting, "in order already");
        // Set k turned by 5 k places.
        let mut mixed = painting.clone();
        mixed.each_painted(|set, index, pixel| {
            *pixel = *pixel - u8::try_from(index).unwrap() + u8::try_from((index + 5 * set) % GROUP).unwrap();
        });
        for (at, set) in mixed.sets.iter_mut().enumerate() {
            set.rotate_right(5 * at % GROUP);
        }
        assert!(shown(&mixed) == shown(&painting), "the same picture");
        let aligned = mixed.clone().align();
        assert!(shown(&aligned) == shown(&painting), "still the same");
        assert!(aligned.encode().len() < mixed.encode().len());
    }

    #[test]
    fn the_paintings_of_the_repository_are_in_order() {
        for season in ["spring", "summer", "autumn", "winter"] {
            let path = format!("{}/../../assets/build/amiga/garden-{season}.hhp", env!("CARGO_MANIFEST_DIR"));
            let painting = read(&std::fs::read(path).unwrap());
            assert!(painting.clone().align() == painting, "{season}");
        }
    }

    #[test]
    fn a_pixel_goes_on_with_the_piece_above_only_if_its_colour_is_as_good() {
        let colours = [[0.5, 0.0, 0.0], [0.508, 0.0, 0.0], [0.6, 0.0, 0.0]];
        let indices = [32, 33, 34];
        let wanted =
            |lightness| Wanted { indices: &indices, colours: &colours, colour: [lightness, 0.0, 0.0] };
        // The row above has 33 33 34 34, and this one starts with 33 33.
        let mut pixels = vec![0; 2 * WIDTH];
        pixels[100..104].copy_from_slice(&[33, 33, 34, 34]);
        pixels[WIDTH + 100..WIDTH + 102].copy_from_slice(&[33, 33]);
        let mut copy = Copy::default();
        assert_eq!(copy.choose(&pixels, WIDTH + 1, true, &wanted(0.5)), 0, "nothing above: the nearest");
        assert_eq!(copy.back, None);
        assert_eq!(copy.choose(&pixels, WIDTH + 101, true, &wanted(0.5)), 1, "a little further, but above");
        assert_eq!(copy.back, Some(WIDTH));
        assert_eq!(copy.choose(&pixels, WIDTH + 102, true, &wanted(0.6)), 2, "it goes on");
        assert_eq!(copy.choose(&pixels, WIDTH + 103, true, &wanted(0.5)), 1, "34 is too far: another piece");
        // Backwards, the pixels just drawn are on the right.
        pixels[WIDTH + 100..WIDTH + 104].copy_from_slice(&[0, 0, 34, 34]);
        let mut copy = Copy::default();
        assert_eq!(copy.choose(&pixels, WIDTH + 101, false, &wanted(0.5)), 1);
        assert_eq!(copy.back, Some(WIDTH));
    }

    #[test]
    fn a_flat_screen_pads_every_set_with_its_one_colour() {
        let grey = lab([120, 120, 120]);
        let flat = vec![Target::Painted(grey); WIDTH * HEIGHT];
        let chosen = sets(&flat);
        assert!(chosen.iter().flatten().all(|colour| (colour[0] - grey[0]).abs() < 1e-3));
        let empty = vec![Target::Fixed(0); WIDTH * HEIGHT];
        assert!(sets(&empty).iter().flatten().all(|colour| rgb_of(*colour) == [0; 3]), "no pixels, black");
    }

    #[test]
    #[should_panic(expected = "there are 24 fixed colours")]
    fn the_wrong_number_of_fixed_colours_is_refused() {
        let _ = quantize(&targets(), vec![[0; 3]; 3]);
    }

    #[test]
    #[should_panic(expected = "one pixel per screen dot")]
    fn a_screen_of_the_wrong_size_is_refused() {
        let _ = quantize(&[], vec![[0; 3]; STATIC]);
    }
}
