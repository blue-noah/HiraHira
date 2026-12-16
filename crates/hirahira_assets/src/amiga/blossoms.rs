//! I fiori dell'Amiga: dai modelli disegnati dal renderer (l'esempio `amiga` di
//! `hirahira_render`) a tavole di celle sui colori 0–23 dello schermo, con la maschera.
//!
//! Un modello ha una colonna per posto e una riga per fotogramma ([`FRAMES`]), in tessere
//! quadrate. Ogni tessera si riduce alla cella facendo la media dei pixel in luce lineare con
//! l'alfa premoltiplicata; un pixel si disegna se è coperto almeno a metà. L'ultima riga del
//! modello ha solo la prima tessera: il bocciolo con la brina, uguale in tutte le stagioni.
//!
//! La tavola di una stagione ha [`COLUMNS`] × [`ROWS`] celle: le colonne 0–5 sono i posti, le
//! righe i fotogrammi (aperto, aperto per 2/3 e per 1/3, bocciolo, girato di 30° e di 60°). La
//! colonna 6 ha solo la cella della riga 3: la brina, ritoccata perché si legga a colpo d'occhio
//! ([`retouch`]): quattro toni di ghiaccio per luminosità e i cristalli in bianco.
//!
//! Attorno a ogni fiore, dentro la sua cella, c'è un contorno di [`OUTLINE`] pixel sul lato in
//! ombra, a destra e sotto, come un'ombra portata: stacca il fiore dal dipinto anche dove il
//! dipinto ha lo stesso colore. Il colore è il più scuro tra quelli che coprono almeno il
//! [`OUTLINE_SHARE`] dei pixel della colonna.

use image::RgbaImage;

use super::colour::{Lab, Rgb, from_linear, lab, nearest, oklab, to_linear};
use super::palette::ICE;
use super::planar::Sheet;

/// Le colonne di un modello: i sei posti.
pub const SLOTS: u16 = 6;
/// Le righe di un modello: aperto, aperto per due terzi e per un terzo, bocciolo, girato di 30° e
/// di 60°, e la riga della brina.
pub const FRAMES: u16 = 7;
/// Le colonne di una tavola: i sei posti e la brina.
pub const COLUMNS: u16 = SLOTS + 1;
/// Le righe di una tavola: i fotogrammi senza la riga della brina.
pub const ROWS: u16 = FRAMES - 1;
/// La riga del bocciolo, dove la tavola tiene la brina.
pub const BUD: u16 = 3;
/// I toni della brina, dal più scuro: l'ombra grigio-azzurra, l'azzurro pallido e il bianco, il
/// ghiaccio della tavolozza ([`ICE`]), uguale in ogni stagione.
pub const FROST_TONES: [Rgb; 3] = [ICE[2], ICE[1], ICE[0]];
/// Dove passa la brina da un tono al successivo, sulla luminosità stirata da 0 a 1 tra il 2 % più
/// scuro e il 2 % più chiaro dei suoi pixel.
pub const FROST_STEPS: [f32; 2] = [0.3, 0.72];
/// Di quanto un pixel della brina deve essere più chiaro dei vicini per essere un cristallo.
pub const CRYSTAL: f32 = 0.05;
/// Di quanto un pixel della brina deve essere più scuro dei vicini per essere un solco tra i
/// petali, un tono più scuro.
pub const GROOVE: f32 = 0.025;
/// La copertura da cui un pixel di un fiore si disegna.
pub const SHOWN: f32 = 0.5;
/// I pixel del contorno, a destra e sotto.
pub const OUTLINE: usize = 2;
/// La parte dei pixel di una colonna che un colore deve coprire per fare il contorno.
pub const OUTLINE_SHARE: f32 = 0.03;

/// Un modello ridotto: luce lineare con l'alfa premoltiplicata.
#[derive(Clone, Debug, PartialEq)]
pub struct Shrunk {
    /// Il lato di una cella.
    pub cell: u16,
    /// I pixel, riga per riga: rosso, verde, blu e alfa.
    pub pixels: Vec<[f32; 4]>,
}

/// Il modello ridotto a celle di `cell` pixel.
///
/// # Errors
///
/// Il modello non è di [`SLOTS`] × [`FRAMES`] tessere quadrate, o una tessera non è un multiplo
/// della cella.
pub fn shrink(master: &RgbaImage, cell: u16) -> Result<Shrunk, &'static str> {
    let tile = master.width() / u32::from(SLOTS);
    let size = u32::from(cell);
    if tile == 0 || master.width() != tile * u32::from(SLOTS) || master.height() != tile * u32::from(FRAMES) {
        return Err("il modello non è di 6 × 7 tessere quadrate");
    }
    if size == 0 || !tile.is_multiple_of(size) {
        return Err("la tessera non è un multiplo della cella");
    }
    let factor = tile / size;
    let (width, height) = (size * u32::from(SLOTS), size * u32::from(FRAMES));
    #[allow(clippy::cast_precision_loss, reason = "fattori piccoli")]
    let samples = (factor * factor) as f32;
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0.0_f32; 4];
            for dy in 0..factor {
                for dx in 0..factor {
                    let [r, g, b, a] = master.get_pixel(x * factor + dx, y * factor + dy).0;
                    let alpha = f32::from(a) / 255.0;
                    for (total, channel) in sum.iter_mut().zip([r, g, b]) {
                        *total += to_linear(f32::from(channel) / 255.0) * alpha;
                    }
                    sum[3] += alpha;
                }
            }
            pixels.push(sum.map(|value| value / samples));
        }
    }
    Ok(Shrunk { cell, pixels })
}

impl Shrunk {
    fn width(&self) -> usize {
        usize::from(self.cell * SLOTS)
    }

    /// I pixel di una cella, riga per riga.
    #[must_use]
    pub fn cell(&self, slot: u16, frame: u16) -> Vec<[f32; 4]> {
        let (cell, width) = (usize::from(self.cell), self.width());
        let (left, top) = (usize::from(slot) * cell, usize::from(frame) * cell);
        (top..top + cell).flat_map(|y| (left..left + cell).map(move |x| self.pixels[y * width + x])).collect()
    }

    /// I colori dei pixel che si disegnano nei fotogrammi del gioco, posto per posto: da qui si
    /// scelgono i colori dei fiori della stagione.
    #[must_use]
    pub fn samples(&self) -> Vec<Vec<Lab>> {
        (0..SLOTS)
            .map(|slot| (0..ROWS).flat_map(|frame| samples(&self.cell(slot, frame))).collect())
            .collect()
    }

    /// La tessera della brina, ridotta: la prima della riga della brina.
    #[must_use]
    pub fn frost(&self) -> Vec<[f32; 4]> {
        self.cell(0, FRAMES - 1)
    }

    /// La tavola sui colori `colours` (0–23 dello schermo), con la brina ritoccata `frost`
    /// ([`retouch`]): ogni pixel che si disegna prende il colore più vicino, poi ogni colonna il suo
    /// contorno.
    #[must_use]
    pub fn sheet(&self, frost: &[Option<Lab>], colours: &[Lab]) -> Sheet {
        let cell = usize::from(self.cell);
        let mut sheet = Sheet::new((self.cell, self.cell), (COLUMNS, ROWS));
        let width = usize::from(sheet.width());
        let mut place = |column: usize, row: usize, pixels: &[Option<Lab>]| {
            for (at, pixel) in pixels.iter().enumerate() {
                if let Some(pixel) = pixel {
                    let target = (row * cell + at / cell) * width + column * cell + at % cell;
                    sheet.pixels[target] = u8::try_from(nearest(colours, *pixel)).unwrap_or(0);
                    sheet.mask[target] = true;
                }
            }
        };
        for slot in 0..SLOTS {
            for frame in 0..ROWS {
                let pixels: Vec<Option<Lab>> = self
                    .cell(slot, frame)
                    .into_iter()
                    .map(|pixel| (pixel[3] >= SHOWN).then(|| colour(pixel)))
                    .collect();
                place(usize::from(slot), usize::from(frame), &pixels);
            }
        }
        place(usize::from(SLOTS), usize::from(BUD), frost);
        outline(&mut sheet, colours);
        sheet
    }
}

/// Il colore di un pixel senza l'alfa, in Oklab.
fn colour([r, g, b, alpha]: [f32; 4]) -> Lab {
    oklab([r, g, b].map(|channel| (channel / alpha.max(f32::EPSILON)).clamp(0.0, 1.0)))
}

/// I colori dei pixel che si disegnano.
#[must_use]
pub fn samples(pixels: &[[f32; 4]]) -> Vec<Lab> {
    pixels.iter().filter(|pixel| pixel[3] >= SHOWN).map(|pixel| colour(*pixel)).collect()
}

/// La brina `frost`, una cella di lato `cell`, ritoccata perché si legga a colpo d'occhio: la
/// luminosità si smussa sui vicini, così le venature fini del modello non diventano rumore, si
/// stira da 0 a 1 tra il 2 % più scuro e il 2 % più chiaro, e prende i [`FROST_TONES`] ai passi
/// [`FROST_STEPS`]. Un pixel più chiaro dei suoi vicini di [`CRYSTAL`] è un cristallo, bianco; uno
/// più scuro di [`GROOVE`] è un solco tra i petali chiusi, un tono più scuro.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "indici e medie di pochi pixel"
)]
pub fn retouch(frost: &[[f32; 4]], cell: u16) -> Vec<Option<Lab>> {
    let width = usize::from(cell);
    let lightness: Vec<Option<f32>> =
        frost.iter().map(|pixel| (pixel[3] >= SHOWN).then(|| colour(*pixel)[0])).collect();
    // La media dei vicini che si disegnano, con il pixel stesso o senza.
    let around = |at: usize, with_centre: bool| -> f32 {
        let (x, y) = (at % width, at / width);
        let mut values = Vec::new();
        for ny in y.saturating_sub(1)..=(y + 1).min(lightness.len() / width - 1) {
            for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                if with_centre || (nx, ny) != (x, y) {
                    values.extend(lightness[ny * width + nx]);
                }
            }
        }
        values.iter().sum::<f32>() / values.len().max(1) as f32
    };
    let smooth: Vec<Option<f32>> =
        (0..lightness.len()).map(|at| lightness[at].map(|_| around(at, true))).collect();
    let mut sorted: Vec<f32> = smooth.iter().flatten().copied().collect();
    sorted.sort_by(f32::total_cmp);
    let pick = |share: f32| {
        sorted.get((sorted.len().saturating_sub(1) as f32 * share) as usize).copied().unwrap_or(0.0)
    };
    let (low, high) = (pick(0.02), pick(0.98));
    let tones = FROST_TONES.map(lab);
    (0..lightness.len())
        .map(|at| {
            let value = lightness[at]?;
            let near = around(at, false);
            let level = (smooth[at].unwrap_or(value) - low) / (high - low).max(f32::EPSILON);
            let tone = FROST_STEPS.iter().position(|&step| level < step).unwrap_or(2);
            let tone = if value > near + CRYSTAL {
                2
            } else if value < near - GROOVE {
                tone.saturating_sub(1)
            } else {
                tone
            };
            Some(tones[tone])
        })
        .collect()
}

/// Il contorno di ogni colonna, in [`OUTLINE`] passate: ogni pixel vuoto con un pixel pieno a
/// sinistra o sopra, nella stessa cella, prende il colore del contorno della colonna.
fn outline(sheet: &mut Sheet, colours: &[Lab]) {
    let (width, cell) = (usize::from(sheet.width()), usize::from(sheet.cell.0));
    let height = usize::from(sheet.height());
    let tones: Vec<u8> = (0..usize::from(sheet.grid.0))
        .map(|column| {
            let mut counts = vec![0_usize; colours.len().max(1)];
            for y in 0..height {
                for x in column * cell..(column + 1) * cell {
                    if sheet.mask[y * width + x] {
                        counts[usize::from(sheet.pixels[y * width + x])] += 1;
                    }
                }
            }
            let total: usize = counts.iter().sum();
            #[allow(clippy::cast_precision_loss, reason = "conteggi piccoli")]
            let enough = |count: usize| count > 0 && count as f32 >= OUTLINE_SHARE * total as f32;
            (0..counts.len())
                .filter(|&index| enough(counts[index]))
                .min_by(|&first, &second| colours[first][0].total_cmp(&colours[second][0]))
                .and_then(|index| u8::try_from(index).ok())
                .unwrap_or(0)
        })
        .collect();
    for _ in 0..OUTLINE {
        let filled = sheet.mask.clone();
        for at in (0..filled.len()).filter(|&at| !filled[at]) {
            let (x, y) = (at % width, at / width);
            let left = x % cell > 0 && filled[at - 1];
            let above = y % cell > 0 && filled[at - width];
            if left || above {
                sheet.pixels[at] = tones[x / cell];
                sheet.mask[at] = true;
            }
        }
    }
}

/// Il colore di un pixel premoltiplicato sopra lo sfondo `under`, in sRGB: per le anteprime.
#[must_use]
pub fn over([r, g, b, alpha]: [f32; 4], under: Rgb) -> Rgb {
    let under = under.map(|channel| to_linear(f32::from(channel) / 255.0));
    let mixed = [r + under[0] * (1.0 - alpha), g + under[1] * (1.0 - alpha), b + under[2] * (1.0 - alpha)];
    mixed.map(|channel| super::colour::byte(from_linear(channel)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amiga::colour::{lab, rgb_of};

    /// Un modello con tessere di `tile` pixel: in ogni tessera, un quadrato pieno al centro di
    /// metà lato, del colore dato, e il resto trasparente.
    fn master(tile: u32, colour: [u8; 3]) -> RgbaImage {
        RgbaImage::from_fn(tile * 6, tile * 7, |x, y| {
            let (u, v) = (x % tile, y % tile);
            let inside = (tile / 4..tile * 3 / 4).contains(&u) && (tile / 4..tile * 3 / 4).contains(&v);
            if inside { image::Rgba([colour[0], colour[1], colour[2], 255]) } else { image::Rgba([0; 4]) }
        })
    }

    /// Tre colori: un rosso scuro, un rosso chiaro e un grigio.
    fn colours() -> Vec<Lab> {
        vec![lab([90, 10, 10]), lab([230, 120, 120]), lab([150, 150, 150])]
    }

    #[test]
    fn a_master_shrinks_by_averaging_its_tiles() {
        let shrunk = shrink(&master(8, [255, 255, 255]), 2).unwrap();
        assert_eq!(shrunk.pixels.len(), 12 * 14);
        // Ogni cella da 2 × 2 ha un quarto di bianco in ogni pixel.
        for pixel in &shrunk.pixels {
            assert!((pixel[3] - 0.25).abs() < 1e-6);
            assert!((pixel[0] - 0.25).abs() < 1e-6);
        }
    }

    #[test]
    fn a_master_of_the_wrong_shape_is_refused() {
        let wrong = RgbaImage::new(48, 50);
        assert_eq!(shrink(&wrong, 2), Err("il modello non è di 6 × 7 tessere quadrate"));
        assert_eq!(shrink(&RgbaImage::new(4, 7), 2), Err("il modello non è di 6 × 7 tessere quadrate"));
        assert_eq!(shrink(&RgbaImage::new(48, 56), 3), Err("la tessera non è un multiplo della cella"));
        assert_eq!(shrink(&RgbaImage::new(48, 56), 0), Err("la tessera non è un multiplo della cella"));
    }

    #[test]
    fn the_sheet_has_six_frames_of_six_slots_and_the_frost_bud_with_a_two_pixel_outline() {
        let shrunk = shrink(&master(16, [230, 120, 120]), 8).unwrap();
        let sheet = shrunk.sheet(&retouch(&shrunk.frost(), 8), &colours());
        assert_eq!((sheet.cell, sheet.grid), ((8, 8), (7, 6)));
        let width = 56;
        let at = |x: usize, y: usize| sheet.mask[y * width + x].then_some(sheet.pixels[y * width + x]);
        // La prima cella: il fiore da 2 a 5, il contorno a destra e sotto, due pixel.
        assert_eq!(at(3, 3), Some(1), "il rosso chiaro");
        assert_eq!((at(6, 3), at(7, 3)), (Some(1), Some(1)), "il contorno è l'unico colore usato");
        assert_eq!((at(3, 6), at(3, 7)), (Some(1), Some(1)));
        assert_eq!((at(1, 3), at(3, 1)), (None, None), "non a sinistra né sopra");
        assert_eq!(at(8, 3), None, "il contorno resta nella sua cella");
        // La colonna della brina: solo il bocciolo, sui toni di ghiaccio, qui il grigio.
        assert_eq!(at(6 * 8 + 3, 3 * 8 + 3), Some(2));
        assert_eq!(at(6 * 8 + 3, 3), None);
        assert_eq!(at(6 * 8 + 3, 5 * 8 + 3), None);
    }

    #[test]
    fn the_outline_takes_the_darkest_colour_used_enough_in_its_column() {
        let mut sheet = Sheet::new((4, 4), (2, 1));
        // Nella prima colonna quattro pixel chiari e uno scuro: tutti e due contano.
        for (at, pixel) in [(0, 1), (1, 1), (8, 1), (9, 0), (16, 1)] {
            sheet.pixels[at] = pixel;
            sheet.mask[at] = true;
        }
        outline(&mut sheet, &colours());
        assert_eq!(sheet.pixels[2], 0, "il più scuro");
        assert!(sheet.mask[3] && !sheet.mask[4], "due pixel, non oltre la cella");
        assert!(sheet.mask.iter().skip(4).step_by(8).all(|shown| !shown), "la seconda colonna è vuota");
    }

    #[test]
    fn the_frost_is_retouched_into_the_ice_tones_with_crystals() {
        // Una cella di 10 × 10: una sfumatura dal buio in alto al chiaro in basso, in grigi, un
        // punto chiaro a metà e un pixel vuoto.
        let grey = |lightness: f32| {
            let linear = lightness.powi(3);
            [linear, linear, linear, 1.0]
        };
        #[allow(clippy::cast_precision_loss, reason = "pochi valori")]
        let mut frost: Vec<[f32; 4]> = (0..100).map(|at| grey(0.3 + 0.07 * (at / 10) as f32)).collect();
        frost[54] = grey(0.85);
        frost[99][3] = 0.0;
        let tones = retouch(&frost, 10);
        let tone =
            |at: usize| tones[at].map(|colour| FROST_TONES.iter().position(|tone| *tone == rgb_of(colour)));
        assert_eq!(tone(5), Some(Some(0)), "il più scuro è l'ombra, anche nel solco in cima");
        assert_eq!(tone(25), Some(Some(0)));
        assert_eq!(tone(57), Some(Some(1)), "accanto al cristallo il tono resta");
        assert_eq!(tone(95), Some(Some(2)));
        assert_eq!(tone(54), Some(Some(2)), "il cristallo");
        assert_eq!(tones[99], None);
        assert_eq!(FROST_TONES, [ICE[2], ICE[1], ICE[0]]);
        assert!(retouch(&[[0.0; 4]], 1)[0].is_none());
    }

    #[test]
    fn the_frost_tile_is_the_first_of_the_last_row() {
        let shrunk = shrink(&master(8, [200, 120, 40]), 4).unwrap();
        let frost = shrunk.frost();
        assert_eq!(frost.len(), 16);
        assert_eq!(samples(&frost).len(), 4);
    }

    #[test]
    fn the_samples_are_the_shown_pixels_of_each_slot_without_the_silhouette() {
        let shrunk = shrink(&master(8, [200, 30, 30]), 4).unwrap();
        let samples = shrunk.samples();
        assert_eq!(samples.len(), 6);
        assert!(samples.iter().all(|slot| slot.len() == 6 * 4), "quattro pixel per cella, sei fotogrammi");
    }

    #[test]
    fn a_premultiplied_pixel_is_painted_over_its_background() {
        assert_eq!(over([0.0, 0.0, 0.0, 0.0], [10, 20, 30]), [10, 20, 30]);
        assert_eq!(over([1.0, 1.0, 1.0, 1.0], [10, 20, 30]), [255, 255, 255]);
    }
}
