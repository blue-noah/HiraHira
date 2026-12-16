//! Le misure della qualità: quanto un'immagine dell'Amiga si allontana dal riferimento ideale, e
//! dove. Le usa l'esempio `amiga_quality` (`assets/build/amiga-quality/README.md`).
//!
//! - **La differenza** è il ΔE in Oklab moltiplicato per 100 ([`delta_e`]): la distanza euclidea
//!   tra due colori, che somiglia a quella che vede l'occhio. Una differenza di circa 2 è appena
//!   visibile tra due campiture accostate.
//! - **Le zone** ([`zones`]) dicono dove sta la perdita: l'orlo di una forma o un salto di colore,
//!   un dettaglio piccolo, una sfumatura, una campitura piatta.
//! - **Le tavole** si leggono con le etichette di un font a pixel di 5 × 7 ([`write`]) e le mappe
//!   di calore della differenza ([`heat`]).
//! - **I banchi** dello sboccio e degli sprite fondono i colori meno usati con il più vicino, come
//!   fa il gioco ([`merge`]).

use image::imageops::{self, FilterType};
use image::{Rgb32FImage, RgbImage, Rgba32FImage};

use super::colour::{Lab, Rgb};

/// Un pixel in luce lineare con l'alfa premoltiplicata: rosso, verde, blu e alfa.
pub type Linear = [f32; 4];

/// Le zone in cui si divide un'immagine per dire dove sta la perdita.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// L'orlo di una forma, o un salto netto di colore.
    Edge,
    /// Un dettaglio piccolo: un pixel che si stacca dai vicini.
    Detail,
    /// Una sfumatura: il colore cambia piano.
    Gradient,
    /// Una campitura piatta.
    Flat,
}

/// Le zone, nell'ordine delle tabelle.
pub const ZONES: [Zone; 4] = [Zone::Edge, Zone::Detail, Zone::Gradient, Zone::Flat];

impl Zone {
    /// Il nome della zona, per le tabelle.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Edge => "bordo",
            Self::Detail => "dettaglio",
            Self::Gradient => "sfumatura",
            Self::Flat => "piatto",
        }
    }
}

/// Il salto di colore tra due pixel vicini, in ΔE, da cui un pixel è sull'orlo.
pub const EDGE: f32 = 12.0;
/// Di quanto un pixel si deve staccare dalla media dei vicini, in ΔE, per essere un dettaglio.
pub const DETAIL: f32 = 4.0;
/// Il cambio di colore tra vicini, in ΔE, da cui una zona non è più piatta ma sfumata.
pub const GRADIENT: f32 = 0.6;
/// L'alfa sotto cui un pixel è trasparente e sopra 1 − `CLEAR` pieno: in mezzo è sull'orlo.
pub const CLEAR: f32 = 0.02;

/// La differenza tra due colori Oklab, × 100.
#[must_use]
pub fn delta_e(first: Lab, second: Lab) -> f32 {
    super::colour::distance(first, second).sqrt() * 100.0
}

/// Le differenze pixel per pixel tra due immagini Oklab della stessa misura.
#[must_use]
pub fn deltas(first: &[Lab], second: &[Lab]) -> Vec<f32> {
    first.iter().zip(second).map(|(a, b)| delta_e(*a, *b)).collect()
}

/// Media, 95° percentile e massimo di un insieme di differenze.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    /// Quanti valori.
    pub count: usize,
    /// La media.
    pub mean: f32,
    /// Il valore sotto cui sta il 95 % dei valori.
    pub p95: f32,
    /// Il massimo.
    pub max: f32,
}

/// Il riassunto delle differenze `values`; tutto zero se non ce ne sono.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "medie e indici di immagini"
)]
pub fn summary(values: impl IntoIterator<Item = f32>) -> Summary {
    let mut sorted: Vec<f32> = values.into_iter().collect();
    if sorted.is_empty() {
        return Summary::default();
    }
    sorted.sort_by(f32::total_cmp);
    let count = sorted.len();
    let mean = (sorted.iter().map(|value| f64::from(*value)).sum::<f64>() / count as f64) as f32;
    let p95 = sorted[((count - 1) as f32 * 0.95).round() as usize];
    Summary { count, mean, p95, max: sorted[count - 1] }
}

/// La zona di ogni pixel di un'immagine `lab` larga `width`, con l'alfa `alpha` (1 per le
/// immagini piene): sull'orlo se l'alfa è a metà, se un vicino è dall'altra parte della soglia di
/// ½, o se il colore salta di [`EDGE`] verso un vicino; poi un dettaglio se si stacca dalla
/// media dei vicini di [`DETAIL`]; una sfumatura se cambia di [`GRADIENT`]; piatto il resto. I
/// vicini sono gli otto attorno, dentro l'immagine.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "al più otto vicini")]
pub fn zones(lab: &[Lab], alpha: &[f32], width: usize) -> Vec<Zone> {
    let height = lab.len() / width.max(1);
    let shown = |at: usize| alpha[at] >= 0.5;
    (0..lab.len())
        .map(|at| {
            let (x, y) = (at % width, at / width);
            let mut neighbours = Vec::with_capacity(8);
            for ny in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    if (nx, ny) != (x, y) {
                        neighbours.push(ny * width + nx);
                    }
                }
            }
            let half = alpha[at] > CLEAR && alpha[at] < 1.0 - CLEAR;
            let crossing = neighbours.iter().any(|&near| shown(near) != shown(at));
            let jump = neighbours.iter().map(|&near| delta_e(lab[at], lab[near])).fold(0.0, f32::max);
            if half || crossing || jump >= EDGE {
                return Zone::Edge;
            }
            let count = neighbours.len().max(1) as f32;
            let mean =
                [0, 1, 2].map(|axis| neighbours.iter().map(|&near| lab[near][axis]).sum::<f32>() / count);
            if delta_e(lab[at], mean) >= DETAIL {
                Zone::Detail
            } else if jump >= GRADIENT {
                Zone::Gradient
            } else {
                Zone::Flat
            }
        })
        .collect()
}

/// La perdita in una zona.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZoneLoss {
    /// La parte dei pixel che sta nella zona.
    pub pixels: f32,
    /// La differenza media nella zona.
    pub mean: f32,
    /// La parte della differenza totale che sta nella zona.
    pub error: f32,
}

/// La perdita `deltas` divisa per le zone `zones`, nell'ordine di [`ZONES`], solo dove `counted`.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "conteggi di pixel")]
pub fn by_zone(deltas: &[f32], zones: &[Zone], counted: &[bool]) -> [ZoneLoss; 4] {
    let total: f32 =
        deltas.iter().zip(counted).filter(|(_, counted)| **counted).map(|(delta, _)| delta).sum();
    let pixels = counted.iter().filter(|counted| **counted).count();
    ZONES.map(|zone| {
        let inside: Vec<f32> = deltas
            .iter()
            .zip(zones)
            .zip(counted)
            .filter(|((_, at), counted)| **at == zone && **counted)
            .map(|((delta, _), _)| *delta)
            .collect();
        let sum: f32 = inside.iter().sum();
        ZoneLoss {
            pixels: inside.len() as f32 / pixels.max(1) as f32,
            mean: sum / inside.len().max(1) as f32,
            error: if total > 0.0 { sum / total } else { 0.0 },
        }
    })
}

/// Quanti colori diversi ci sono tra `colours`.
#[must_use]
pub fn unique<T: Ord + Copy>(colours: impl IntoIterator<Item = T>) -> usize {
    let mut seen: Vec<T> = colours.into_iter().collect();
    seen.sort_unstable();
    seen.dedup();
    seen.len()
}

/// I punti della scala della mappa di calore: la differenza e il suo colore.
pub const HEAT: [(f32, Rgb); 6] = [
    (0.0, [0, 0, 0]),
    (1.0, [20, 24, 70]),
    (3.0, [40, 70, 170]),
    (6.0, [170, 50, 150]),
    (12.0, [245, 120, 40]),
    (24.0, [255, 245, 190]),
];

/// Il colore della differenza `delta` nella mappa di calore: nero se uguale, poi blu, viola,
/// arancio e bianco caldo da 24 in su.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "tra 0 e 255")]
pub fn heat(delta: f32) -> Rgb {
    let delta = delta.max(0.0);
    for pair in HEAT.windows(2) {
        let ((from, low), (to, high)) = (pair[0], pair[1]);
        if delta < to {
            let t = (delta - from) / (to - from);
            return [0, 1, 2].map(|channel| {
                (f32::from(low[channel]) + (f32::from(high[channel]) - f32::from(low[channel])) * t).round()
                    as u8
            });
        }
    }
    HEAT[HEAT.len() - 1].1
}

/// Il pixel `pixel` sopra il colore pieno `under`, tutti e due in luce lineare.
#[must_use]
pub fn over(pixel: Linear, under: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|channel| pixel[channel] + under[channel] * (1.0 - pixel[3]))
}

/// Un'immagine `width` × `height` in luce lineare con l'alfa premoltiplicata ridotta di `factor`
/// con il filtro `filter`; ogni pixel resta con l'alfa tra 0 e 1 e il colore tra 0 e l'alfa, anche
/// dove Lanczos va oltre.
#[must_use]
pub fn reduce(pixels: &[Linear], width: u32, height: u32, factor: u32, filter: FilterType) -> Vec<Linear> {
    let at = |x: u32, y: u32| pixels[(y * width + x) as usize];
    let image = Rgba32FImage::from_fn(width, height, |x, y| image::Rgba(at(x, y)));
    let reduced = imageops::resize(&image, width / factor, height / factor, filter);
    reduced
        .pixels()
        .map(|pixel| {
            let alpha = pixel.0[3].clamp(0.0, 1.0);
            let [r, g, b, _] = pixel.0.map(|value| value.clamp(0.0, alpha));
            [r, g, b, alpha]
        })
        .collect()
}

/// Un'immagine piena in luce lineare ingrandita o ridotta a `size` con il filtro `filter`.
#[must_use]
pub fn resize(
    pixels: &[[f32; 3]],
    (width, height): (u32, u32),
    size: (u32, u32),
    filter: FilterType,
) -> Vec<[f32; 3]> {
    let image = Rgb32FImage::from_fn(width, height, |x, y| image::Rgb(pixels[(y * width + x) as usize]));
    let resized = imageops::resize(&image, size.0, size.1, filter);
    resized.pixels().map(|pixel| pixel.0.map(|value| value.clamp(0.0, 1.0))).collect()
}

/// L'immagine piena `pixels`, larga `width`, sfocata con il nucleo binomiale 1 4 6 4 1 in
/// orizzontale e in verticale, in luce lineare: come la vede l'occhio da lontano, dove la
/// retinatura si fonde. Agli orli il pixel si ripete.
#[must_use]
pub fn blur(pixels: &[[f32; 3]], width: usize) -> Vec<[f32; 3]> {
    const KERNEL: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
    let height = pixels.len() / width.max(1);
    let pass = |source: &[[f32; 3]], horizontal: bool| -> Vec<[f32; 3]> {
        (0..source.len())
            .map(|at| {
                let (x, y) = (at % width, at / width);
                let mut sum = [0.0_f32; 3];
                for (offset, weight) in (-2_isize..=2).zip(KERNEL) {
                    let (nx, ny) = if horizontal {
                        (x.saturating_add_signed(offset).min(width - 1), y)
                    } else {
                        (x, y.saturating_add_signed(offset).min(height - 1))
                    };
                    let pixel = source[ny * width + nx];
                    for axis in 0..3 {
                        sum[axis] += pixel[axis] * weight;
                    }
                }
                sum
            })
            .collect()
    };
    pass(&pass(pixels, true), false)
}

/// A ogni colore usato da `usage` pixel, il colore in cui finisce se ne restano al più `slots`:
/// come `Bank::choose_few` degli sprite del gioco, si fonde il meno usato (e tra quelli il più
/// alto) nel più vicino ancora vivo per `distance` (e tra quelli il più basso), finché ne restano
/// `slots`. Il colore 0, il trasparente, non conta e resta 0.
#[must_use]
pub fn merge(usage: &[u32], slots: usize, distance: impl Fn(usize, usize) -> u32) -> Vec<usize> {
    let mut usage = usage.to_vec();
    if let Some(clear) = usage.first_mut() {
        *clear = 0;
    }
    let mut target: Vec<usize> = (0..usage.len()).collect();
    let mut alive: Vec<usize> = (1..usage.len()).filter(|&index| usage[index] > 0).collect();
    while alive.len() > slots.max(1) {
        let at = (0..alive.len()).min_by_key(|&at| (usage[alive[at]], usize::MAX - alive[at])).unwrap_or(0);
        let rare = alive.swap_remove(at);
        let near = alive.iter().copied().min_by_key(|&index| (distance(rare, index), index)).unwrap_or(rare);
        usage[near] += usage[rare];
        usage[rare] = 0;
        for goes in &mut target {
            if *goes == rare {
                *goes = near;
            }
        }
    }
    target
}

/// La distanza tra due colori come la pesa il gioco per i banchi: il verde conta di più.
#[must_use]
pub fn game_distance(first: Rgb, second: Rgb) -> u32 {
    [2, 4, 3]
        .iter()
        .zip(first.iter().zip(second))
        .map(|(weight, (a, b))| weight * u32::from(a.abs_diff(b)).pow(2))
        .sum()
}

/// Le righe di ogni lettera del font a pixel, 5 × 7, dal bit 4 a sinistra.
const GLYPHS: [(char, [u8; 7]); 50] = [
    ('A', [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
    ('B', [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110]),
    ('C', [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110]),
    ('D', [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110]),
    ('E', [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111]),
    ('F', [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000]),
    ('G', [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111]),
    ('H', [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
    ('I', [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
    ('J', [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100]),
    ('K', [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001]),
    ('L', [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111]),
    ('M', [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001]),
    ('N', [0b10001, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001]),
    ('O', [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
    ('P', [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000]),
    ('Q', [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101]),
    ('R', [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001]),
    ('S', [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110]),
    ('T', [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100]),
    ('U', [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
    ('V', [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100]),
    ('W', [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010]),
    ('X', [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001]),
    ('Y', [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100]),
    ('Z', [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111]),
    ('0', [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110]),
    ('1', [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
    ('2', [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111]),
    ('3', [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110]),
    ('4', [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010]),
    ('5', [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110]),
    ('6', [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110]),
    ('7', [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000]),
    ('8', [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110]),
    ('9', [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100]),
    (' ', [0; 7]),
    ('-', [0, 0, 0, 0b11111, 0, 0, 0]),
    ('.', [0, 0, 0, 0, 0, 0b01100, 0b01100]),
    (',', [0, 0, 0, 0, 0b01100, 0b00100, 0b01000]),
    (':', [0, 0b01100, 0b01100, 0, 0b01100, 0b01100, 0]),
    ('/', [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000]),
    ('%', [0b11000, 0b11001, 0b00010, 0b00100, 0b01000, 0b10011, 0b00011]),
    ('(', [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010]),
    (')', [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000]),
    ('+', [0, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0]),
    ('=', [0, 0, 0b11111, 0, 0b11111, 0, 0]),
    ('>', [0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000]),
    ('<', [0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010]),
    ('?', [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0, 0b00100]),
];

/// La lettera del font per il carattere `character`: maiuscola, senza accento; `?` se manca.
fn glyph(character: char) -> [u8; 7] {
    let plain = match character {
        'à' | 'á' | 'ā' => 'a',
        'è' | 'é' | 'ē' => 'e',
        'ì' | 'í' | 'ī' => 'i',
        'ò' | 'ó' | 'ō' => 'o',
        'ù' | 'ú' | 'ū' => 'u',
        'Δ' => 'd',
        '×' => 'x',
        other => other,
    }
    .to_ascii_uppercase();
    GLYPHS.iter().find(|(letter, _)| *letter == plain).map_or(GLYPHS[GLYPHS.len() - 1].1, |(_, rows)| *rows)
}

/// La larghezza in pixel del testo `text` scritto con lettere ingrandite `scale` volte.
#[must_use]
pub fn text_width(text: &str, scale: u32) -> u32 {
    u32::try_from(text.chars().count()).unwrap_or(u32::MAX).saturating_mul(6 * scale)
}

/// Scrive `text` nell'immagine dall'angolo `(x, y)`, con il font a pixel ingrandito `scale` volte
/// nel colore `colour`. Quello che esce dall'immagine non si scrive.
pub fn write(image: &mut RgbImage, (x, y): (u32, u32), text: &str, scale: u32, colour: Rgb) {
    for (index, character) in (0_u32..).zip(text.chars()) {
        let rows = glyph(character);
        let left = x + index * 6 * scale;
        for (row, bits) in (0_u32..).zip(rows) {
            for column in (0..5_u32).filter(|column| bits & (0b10000 >> column) != 0) {
                for dy in 0..scale {
                    for dx in 0..scale {
                        let (px, py) = (left + column * scale + dx, y + row * scale + dy);
                        if px < image.width() && py < image.height() {
                            image.put_pixel(px, py, image::Rgb(colour));
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amiga::colour::lab;

    #[test]
    fn the_difference_is_the_oklab_distance_times_a_hundred() {
        assert!((delta_e([0.5, 0.0, 0.0], [0.53, 0.0, 0.04]) - 5.0).abs() < 1e-4);
        assert!(delta_e(lab([255, 255, 255]), lab([0, 0, 0])) > 99.0);
        assert_eq!(deltas(&[[0.1; 3], [0.2; 3]], &[[0.1; 3], [0.2, 0.2, 0.23]]).len(), 2);
    }

    #[test]
    fn a_summary_has_the_mean_the_95th_percentile_and_the_maximum() {
        let values: Vec<f32> = (1..=100_u8).map(f32::from).collect();
        let summary = summary(values);
        assert_eq!(summary.count, 100);
        assert!((summary.mean - 50.5).abs() < 1e-4);
        assert!((summary.p95 - 95.0).abs() < 1e-4);
        assert!((summary.max - 100.0).abs() < 1e-4);
        assert_eq!(super::summary(Vec::new()), Summary::default(), "la stessa istanza della media");
    }

    #[test]
    fn the_zones_tell_the_rim_a_small_detail_a_gradient_and_a_flat_field() {
        // 6 × 3: a sinistra piatto, poi una sfumatura lenta, un punto chiaro e un salto netto.
        let width = 6;
        let mut lab = vec![[0.5, 0.0, 0.0]; 18];
        for y in 0..3 {
            lab[y * width + 2] = [0.51, 0.0, 0.0];
            lab[y * width + 3] = [0.52, 0.0, 0.0];
            lab[y * width + 5] = [0.9, 0.0, 0.0];
        }
        let alpha = vec![1.0; 18];
        let zones = zones(&lab, &alpha, width);
        assert_eq!(zones[0], Zone::Flat);
        assert_eq!(zones[2], Zone::Gradient);
        assert_eq!(zones[5], Zone::Edge, "il salto");
        assert_eq!(zones[4], Zone::Edge, "accanto al salto");
        let mut dotted = vec![[0.5, 0.0, 0.0]; 9];
        dotted[4] = [0.56, 0.0, 0.0];
        assert_eq!(super::zones(&dotted, &[1.0; 9], 3)[4], Zone::Detail);
        // L'alfa: a metà è orlo, e anche dove un vicino passa la soglia.
        let mut half = [1.0; 9];
        half[0] = 0.4;
        let flat = vec![[0.5, 0.0, 0.0]; 9];
        let rim = super::zones(&flat, &half, 3);
        assert_eq!((rim[0], rim[4], rim[8]), (Zone::Edge, Zone::Edge, Zone::Flat));
        assert_eq!(Zone::Edge.name(), "bordo");
        assert_eq!(ZONES.map(Zone::name), ["bordo", "dettaglio", "sfumatura", "piatto"]);
    }

    #[test]
    fn the_loss_splits_by_zone_only_where_it_is_counted() {
        let deltas = [4.0, 2.0, 2.0, 100.0];
        let zones = [Zone::Edge, Zone::Flat, Zone::Flat, Zone::Detail];
        let losses = by_zone(&deltas, &zones, &[true, true, true, false]);
        assert!((losses[0].pixels - 1.0 / 3.0).abs() < 1e-6 && (losses[0].mean - 4.0).abs() < 1e-6);
        assert!((losses[0].error - 0.5).abs() < 1e-6);
        assert!(
            losses[1].pixels.abs() + losses[1].mean.abs() + losses[1].error.abs() < 1e-9,
            "il dettaglio non conta"
        );
        assert!((losses[3].mean - 2.0).abs() < 1e-6 && (losses[3].error - 0.5).abs() < 1e-6);
        assert!(by_zone(&[0.0], &[Zone::Flat], &[true])[3].error.abs() < 1e-9);
    }

    #[test]
    fn the_unique_colours_are_counted_once() {
        assert_eq!(unique([[1, 2, 3], [1, 2, 3], [0, 0, 0]]), 2);
        assert_eq!(unique::<u8>([]), 0);
    }

    #[test]
    fn the_heat_goes_from_black_through_blue_and_orange_to_warm_white() {
        assert_eq!(heat(0.0), [0, 0, 0]);
        assert_eq!(heat(-1.0), [0, 0, 0]);
        assert_eq!(heat(3.0), HEAT[2].1);
        assert_eq!(heat(2.0), [30, 47, 120]);
        assert_eq!(heat(30.0), HEAT[5].1);
    }

    #[test]
    fn a_premultiplied_pixel_goes_over_its_background() {
        let mixed = over([0.2, 0.1, 0.0, 0.5], [0.4, 0.4, 0.4]);
        assert!(mixed.iter().zip([0.4, 0.3, 0.2]).all(|(got, want)| (got - want).abs() < 1e-6));
    }

    #[test]
    fn a_reduction_averages_and_stays_premultiplied() {
        let pixels = vec![[0.5, 0.25, 0.0, 0.5]; 16];
        let reduced = reduce(&pixels, 4, 4, 2, FilterType::Triangle);
        assert_eq!(reduced.len(), 4);
        for pixel in &reduced {
            assert!((pixel[0] - 0.5).abs() < 1e-5 && (pixel[3] - 0.5).abs() < 1e-5);
        }
        // Lanczos va oltre ai salti: si riporta dentro.
        let step: Vec<Linear> = (0..64).map(|at| if at % 8 < 4 { [0.0; 4] } else { [1.0; 4] }).collect();
        let sharp = reduce(&step, 8, 8, 2, FilterType::Lanczos3);
        assert!(sharp.iter().all(|pixel| pixel[3] <= 1.0 && pixel[0] <= pixel[3] && pixel[0] >= 0.0));
        let full = resize(&[[0.5; 3]; 4], (2, 2), (4, 4), FilterType::Nearest);
        assert_eq!(full, vec![[0.5; 3]; 16]);
    }

    #[test]
    fn a_blur_keeps_a_flat_field_and_spreads_a_dot() {
        assert_eq!(blur(&[[0.5; 3]; 12], 4), vec![[0.5; 3]; 12]);
        let mut dot = vec![[0.0; 3]; 25];
        dot[12] = [1.0; 3];
        let spread = blur(&dot, 5);
        assert!((spread[12][0] - 36.0 / 256.0).abs() < 1e-6);
        assert!((spread[0][0] - 1.0 / 256.0).abs() < 1e-6);
        let total: f32 = spread.iter().map(|pixel| pixel[0]).sum();
        assert!((total - 1.0).abs() < 1e-5);
    }

    #[test]
    fn the_rare_colours_melt_into_the_nearest_until_few_remain() {
        // I colori 1, 2, 3 e 4, tutti su una retta: 1 e 2 vicini, 4 lontano.
        let rgb: [Rgb; 5] = [[0, 0, 0], [100, 100, 100], [104, 104, 104], [200, 200, 200], [250, 250, 250]];
        let distance = |a: usize, b: usize| game_distance(rgb[a], rgb[b]);
        let target = merge(&[50, 40, 1, 30, 20], 2, distance);
        // Il 2 (il meno usato) va nell'1, poi il 4 nel 3.
        assert_eq!(target, vec![0, 1, 1, 3, 3]);
        assert_eq!(merge(&[0, 5, 5], 4, distance), vec![0, 1, 2], "già pochi");
        // A parità d'uso si fonde il più alto, nel più vicino e a parità nel più basso.
        let target = merge(&[0, 5, 5, 5], 2, |_, _| 1);
        assert_eq!(target, vec![0, 1, 2, 1]);
        assert!(merge(&[], 1, distance).is_empty());
        assert_eq!(game_distance([1, 1, 1], [2, 3, 4]), 2 + 16 + 27);
    }

    #[test]
    fn the_pixel_font_writes_inside_the_image() {
        let mut image = RgbImage::new(40, 10);
        write(&mut image, (0, 0), "Aè?~", 1, [255, 0, 0]);
        assert_eq!(image.get_pixel(1, 0).0, [255, 0, 0], "la A in cima");
        assert_eq!(image.get_pixel(0, 0).0, [0, 0, 0]);
        assert_eq!(glyph('è'), glyph('E'));
        assert_eq!(glyph('~'), glyph('?'));
        for character in ['à', 'á', 'ā', 'é', 'ē', 'ì', 'í', 'ī', 'ò', 'ó', 'ō', 'ù', 'ú', 'ū', 'Δ', '×']
        {
            assert_ne!(glyph(character), glyph('?'), "{character}");
        }
        write(&mut image, (36, 8), "W", 2, [0, 255, 0]);
        assert_eq!(image.get_pixel(37, 9).0, [0, 255, 0], "fuori dall'immagine non scrive");
        assert_eq!(text_width("ab", 2), 24);
    }
}
