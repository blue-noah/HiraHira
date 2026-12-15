//! I colori del dipinto con il copper: 32 per fascia di righe, scelti per tutte le fasce insieme.
//!
//! Lo schermo ha 64 colori. I 24 fissi del file sono inchiostro, carta e fiori, 8 sono dello
//! sboccio; i 32 del dipinto stanno in due gruppi da [`GROUP`], A (32–47) e B (48–63), che il
//! copper del gioco ricarica a turno ogni [`BAND_ROWS`] righe di quadro. Ogni gruppo vive due
//! fasce e ogni fascia vede 32 colori del dipinto: in tutto [`SETS`] insiemi da 16 colori.
//!
//! - L'insieme 0 vive solo nella fascia 0, nel posto B.
//! - L'insieme k ≥ 1 si carica all'inizio della fascia k − 1, nel posto A se k − 1 è pari e B se
//!   è dispari ([`slot`]), e vive nelle fasce k − 1 e k.
//! - In cima allo schermo si caricano A ← insieme 1 e B ← insieme 0; nella fascia b, da 1 a 15, si
//!   ricarica il posto di b con l'insieme b + 1. Nelle prime [`LOAD_ROWS`] righe della fascia il
//!   copper sta ancora scrivendo quel posto: lì non si usa ([`row`]).
//!
//! **La scelta**: l'insieme 0 è il median cut della fascia 0. Poi, fascia per fascia, l'insieme
//! nuovo b + 1 si sceglie con un k-means a gruppi ([`refine_groups`]): i pixel della fascia b, tolte
//! le righe di ricarica, possono prendere l'insieme b (già fermo) e il nuovo; quelli della fascia
//! dopo, con peso ½, solo il nuovo, perché l'insieme b lì non c'è più. Così ogni insieme serve
//! bene le due fasce in cui vive. Ogni colore si arrotonda a 24 bit, come i registri AGA.
//!
//! **La retinatura** è Floyd–Steinberg a serpentina a metà forza ([`STRENGTH`]), in Oklab: ogni
//! pixel del dipinto sceglie tra i colori validi alla sua riga, mai tra 0–31. La montatura non si
//! retina: inchiostro e carta restano 0–2, gli altri suoi pixel prendono il colore più vicino tra
//! quelli della riga, e contano nella scelta dei colori come il dipinto.

use super::colour::{Lab, Rgb, lab, nearest, rgb_of};
use super::layout::{SCREEN_HEIGHT, SCREEN_WIDTH};
use super::pack::pack;
use super::palette::{PAINTING_START, ROUNDS, STATIC};
use super::quantize::{Group, median_cut, refine_groups};

/// Le righe di quadro di una fascia.
pub const BAND_ROWS: usize = 32;
/// Le righe in cima a una fascia in cui il copper ricarica un gruppo.
pub const LOAD_ROWS: usize = 4;
/// Le fasce dello schermo.
pub const BANDS: usize = HEIGHT / BAND_ROWS;
/// Gli insiemi di colori del dipinto: uno in più delle fasce.
pub const SETS: usize = BANDS + 1;
/// I colori di un gruppo.
pub const GROUP: usize = 16;
/// La forza della retinatura.
pub const STRENGTH: f32 = 0.5;

const WIDTH: usize = SCREEN_WIDTH.cast_unsigned() as usize;
const HEIGHT: usize = SCREEN_HEIGHT.cast_unsigned() as usize;

/// Il posto dell'insieme `set`: 0 per A, 1 per B.
#[must_use]
pub const fn slot(set: usize) -> usize {
    if set == 0 { 1 } else { (set - 1) % 2 }
}

/// Gli insiemi nei posti A e B alla riga `y`, e il posto che il copper sta ricaricando, se c'è.
#[must_use]
pub const fn row(y: usize) -> ([usize; 2], Option<usize>) {
    let band = y / BAND_ROWS;
    let mut sets = [0; 2];
    sets[slot(band + 1)] = band + 1;
    sets[1 - slot(band + 1)] = band;
    let loading = band > 0 && y % BAND_ROWS < LOAD_ROWS;
    (sets, if loading { Some(slot(band + 1)) } else { None })
}

/// Che cosa vuole un pixel dello schermo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// Il dipinto, da retinare: il colore in Oklab.
    Painted(Lab),
    /// La montatura, sul colore più vicino della riga: il colore in Oklab.
    Mount(Lab),
    /// Un colore fisso dello schermo: inchiostro o carta.
    Fixed(u8),
}

/// Un dipinto pronto per lo schermo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Painting {
    /// I colori 0–23: inchiostro, carta e fiori.
    pub statics: Vec<Rgb>,
    /// Gli insiemi di colori del dipinto, [`SETS`] da [`GROUP`].
    pub sets: Vec<Vec<Rgb>>,
    /// L'indice di ogni pixel, da 0 a 63, riga per riga.
    pub pixels: Vec<u8>,
}

impl Painting {
    /// I 64 colori dello schermo alla riga `y`: nelle righe di ricarica, il posto che si ricarica
    /// ha già l'insieme nuovo. Lo sboccio è nero.
    #[must_use]
    pub fn colours(&self, y: usize) -> Vec<Rgb> {
        let mut colours = self.statics.clone();
        colours.resize(usize::from(PAINTING_START), [0; 3]);
        for set in row(y).0 {
            colours.extend(&self.sets[set]);
        }
        colours
    }

    /// Il file `.hhp`.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let stream = pack(&self.pixels);
        let mut file = b"HHPN".to_vec();
        #[allow(clippy::cast_possible_truncation, reason = "costanti piccole")]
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

/// I colori `colours` arrotondati a 24 bit, e completati a [`GROUP`] con l'ultimo (o il nero).
fn group(colours: Vec<Lab>) -> Vec<Lab> {
    let mut colours: Vec<Lab> = colours.into_iter().map(|colour| lab(rgb_of(colour))).collect();
    let last = colours.last().copied().unwrap_or([0.0; 3]);
    colours.resize(GROUP, last);
    colours
}

/// I colori dei pixel del dipinto e della montatura nelle righe `rows`.
fn samples(targets: &[Target], rows: core::ops::Range<usize>) -> Vec<Lab> {
    targets[rows.start * WIDTH..rows.end * WIDTH]
        .iter()
        .filter_map(|target| match target {
            Target::Painted(colour) | Target::Mount(colour) => Some(*colour),
            Target::Fixed(_) => None,
        })
        .collect()
}

/// Gli insiemi di colori per lo schermo `targets`, in Oklab, già a 24 bit.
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

/// Lo schermo `targets`, largo [`SCREEN_WIDTH`], con i colori fissi `statics` (0–23).
///
/// # Panics
///
/// Se `targets` non copre lo schermo o i colori fissi non sono [`STATIC`].
#[must_use]
pub fn quantize(targets: &[Target], statics: Vec<Rgb>) -> Painting {
    assert_eq!(targets.len(), WIDTH * HEIGHT, "un pixel per punto dello schermo");
    assert_eq!(statics.len(), STATIC, "i colori fissi sono {STATIC}");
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
        for step in 0..WIDTH {
            let x = if forward { step } else { WIDTH - 1 - step };
            let at = y * WIDTH + x;
            match targets[at] {
                Target::Fixed(index) => pixels[at] = index,
                Target::Mount(colour) => pixels[at] = indices[nearest(&colours, colour)],
                Target::Painted(_) => {
                    let colour = work[at];
                    let chosen = nearest(&colours, colour);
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
    Painting { statics, sets, pixels }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amiga::pack::unpack;
    use crate::amiga::palette::SCREEN;

    #[test]
    fn the_sets_take_turns_in_the_two_slots_band_after_band() {
        assert_eq!((0..5).map(slot).collect::<Vec<_>>(), [1, 0, 1, 0, 1]);
        assert_eq!(row(0), ([1, 0], None), "in cima A ← 1 e B ← 0");
        assert_eq!(row(31), ([1, 0], None));
        assert_eq!(row(32), ([1, 2], Some(1)), "la fascia 1 ricarica B con l'insieme 2");
        assert_eq!(row(35), ([1, 2], Some(1)));
        assert_eq!(row(36), ([1, 2], None));
        assert_eq!(row(64), ([3, 2], Some(0)), "la fascia 2 ricarica A con l'insieme 3");
        assert_eq!(row(511), ([15, 16], None));
        assert_eq!((BANDS, SETS), (16, 17));
    }

    /// Uno schermo che sfuma dal rosso in alto al blu in basso, con una striscia di montatura e
    /// una di inchiostro.
    fn targets() -> Vec<Target> {
        (0..WIDTH * HEIGHT)
            .map(|at| {
                let (x, y) = (at % WIDTH, at / WIDTH);
                #[allow(clippy::cast_possible_truncation, reason = "pochi valori")]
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
                    assert_eq!(pixel, 2, "la carta resta fissa");
                    continue;
                }
                assert!(pixel >= PAINTING_START && usize::from(pixel) < SCREEN, "{x} {y}: {pixel}");
                let place = usize::from(pixel - PAINTING_START) / GROUP;
                assert_ne!(Some(place), loading, "{x} {y}: un posto che si sta ricaricando");
            }
        }
        // I colori seguono la sfumatura: rosso in alto, blu in basso.
        let colour = |x: usize, y: usize| painting.colours(y)[usize::from(painting.pixels[y * WIDTH + x])];
        assert!(colour(300, 2)[0] > 200 && colour(300, 509)[2] > 200, "rosso in alto, blu in basso");
        // La montatura sta sul colore più vicino, senza retinatura.
        let gold = colour(12, 300);
        assert!(gold.iter().zip([200, 170, 90]).all(|(got, want)| got.abs_diff(want) < 24), "{gold:?}");
        assert_eq!(painting.colours(0).len(), SCREEN);
        assert_eq!(painting.colours(0)[24..32], [[0; 3]; 8], "lo sboccio è nero");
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

    #[test]
    fn a_flat_screen_pads_every_set_with_its_one_colour() {
        let grey = lab([120, 120, 120]);
        let flat = vec![Target::Painted(grey); WIDTH * HEIGHT];
        let chosen = sets(&flat);
        assert!(chosen.iter().flatten().all(|colour| (colour[0] - grey[0]).abs() < 1e-3));
        let empty = vec![Target::Fixed(0); WIDTH * HEIGHT];
        assert!(sets(&empty).iter().flatten().all(|colour| rgb_of(*colour) == [0; 3]), "senza pixel, nero");
    }

    #[test]
    #[should_panic(expected = "i colori fissi sono 24")]
    fn the_wrong_number_of_fixed_colours_is_refused() {
        let _ = quantize(&targets(), vec![[0; 3]; 3]);
    }

    #[test]
    #[should_panic(expected = "un pixel per punto dello schermo")]
    fn a_screen_of_the_wrong_size_is_refused() {
        let _ = quantize(&[], vec![[0; 3]; STATIC]);
    }
}
