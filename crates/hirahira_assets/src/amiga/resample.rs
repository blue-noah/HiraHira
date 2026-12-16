//! Il ricampionamento di qualità: da un'immagine grande, in luce lineare con l'alfa
//! premoltiplicata, a una piccola, con un passo diverso in orizzontale e in verticale.
//!
//! Serve a ridurre i modelli dei fiori (tessere di 1280 pixel) direttamente alla cella di 40 e i
//! dipinti allo schermo, in una passata sola: i pixel PAL sono larghi 16/15, e il passo
//! orizzontale più lungo di quello verticale stringe l'immagine come vuole lo schermo. Il costo
//! non conta: si fa una volta, quando si preparano gli asset.
//!
//! Il centro dell'immagine grande va al centro di quella piccola; ogni pixel piccolo raccoglie i
//! pixel grandi attorno al suo centro con i pesi del filtro ([`Filter`]), misurati in pixel
//! piccoli. Fuori dall'immagine grande tutto è trasparente. Dopo i filtri con i lobi negativi i
//! valori si riportano dentro i limiti: l'alfa tra 0 e 1, il colore tra 0 e l'alfa.

use core::f32::consts::PI;

/// Un pixel in luce lineare con l'alfa premoltiplicata: rosso, verde, blu e alfa.
pub type Linear = [f32; 4];

/// Un filtro di riduzione.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filter {
    /// L'area esatta: ogni pixel piccolo è la media dei pixel grandi che copre, contando le parti.
    Area,
    /// Lanczos con tre lobi: nitido, con un poco di alone sui salti netti.
    Lanczos3,
    /// La cubica di Mitchell e Netravali, B = C = 1/3: un compromesso tra nitidezza e aloni.
    Mitchell,
    /// L'area esatta, poi una maschera di contrasto di questa forza sui vicini (1 2 1).
    Sharpened(f32),
}

impl Filter {
    /// Il nome del filtro, per le tabelle.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Self::Area => "area".to_owned(),
            Self::Lanczos3 => "lanczos3".to_owned(),
            Self::Mitchell => "mitchell".to_owned(),
            Self::Sharpened(amount) => format!("area+contrasto {amount:.2}"),
        }
    }

    /// Il raggio del filtro, in pixel piccoli (o grandi, quando si ingrandisce).
    const fn radius(self) -> f32 {
        match self {
            Self::Area | Self::Sharpened(_) => 0.5,
            Self::Lanczos3 => 3.0,
            Self::Mitchell => 2.0,
        }
    }

    /// Il peso di un pixel grande di larghezza `width` (in pixel piccoli) il cui centro dista
    /// `offset` pixel piccoli dal centro di quello piccolo.
    fn weight(self, offset: f32, width: f32) -> f32 {
        match self {
            // Quanto del pixel grande cade nel pixel piccolo.
            Self::Area | Self::Sharpened(_) => {
                let (low, high) = (offset - width / 2.0, offset + width / 2.0);
                (high.min(0.5) - low.max(-0.5)).max(0.0)
            }
            Self::Lanczos3 => lanczos(offset, 3.0) * width,
            Self::Mitchell => mitchell(offset) * width,
        }
    }
}

/// Lanczos con `lobes` lobi.
fn lanczos(x: f32, lobes: f32) -> f32 {
    if x.abs() >= lobes {
        return 0.0;
    }
    sinc(x) * sinc(x / lobes)
}

fn sinc(x: f32) -> f32 {
    if x.abs() < 1e-6 { 1.0 } else { (PI * x).sin() / (PI * x) }
}

/// La cubica di Mitchell e Netravali con B = C = 1/3.
fn mitchell(x: f32) -> f32 {
    const B: f32 = 1.0 / 3.0;
    const C: f32 = 1.0 / 3.0;
    let x = x.abs();
    if x < 1.0 {
        ((12.0 - 9.0 * B - 6.0 * C) * x * x * x + (-18.0 + 12.0 * B + 6.0 * C) * x * x + (6.0 - 2.0 * B))
            / 6.0
    } else if x < 2.0 {
        ((-B - 6.0 * C) * x * x * x
            + (6.0 * B + 30.0 * C) * x * x
            + (-12.0 * B - 48.0 * C) * x
            + (8.0 * B + 24.0 * C))
            / 6.0
    } else {
        0.0
    }
}

/// Come si mettono l'immagine grande e quella piccola una sull'altra: quanti pixel grandi per
/// pixel piccolo, in orizzontale e in verticale, e dove va il centro dell'immagine grande, in
/// pixel piccoli dal centro di quella piccola.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mapping {
    /// I pixel grandi per pixel piccolo, in orizzontale e in verticale.
    pub step: [f32; 2],
    /// Lo spostamento del centro, in pixel piccoli.
    pub shift: [f32; 2],
}

impl Mapping {
    /// Lo stesso passo nelle due direzioni, centrato.
    #[must_use]
    pub const fn uniform(step: f32) -> Self {
        Self { step: [step, step], shift: [0.0, 0.0] }
    }
}

/// I pixel grandi che pesano su ogni pixel piccolo di una riga o di una colonna: l'indice del
/// primo e i pesi. I pesi si normalizzano contando anche i pixel fuori dall'immagine, che sono
/// trasparenti: così un orlo sfuma verso il vuoto invece di schiarirsi.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "misure di immagini"
)]
fn taps(source: usize, target: usize, step: f32, shift: f32, filter: Filter) -> Vec<(usize, Vec<f32>)> {
    let (source_size, target_size) = (source as f32, target as f32);
    // Quando si ingrandisce, i nuclei si misurano in pixel grandi, non piccoli: altrimenti tra due
    // pixel grandi il nucleo non ne vedrebbe nessuno. L'area resta in pixel piccoli.
    let scale = match filter {
        Filter::Area | Filter::Sharpened(_) => step,
        Filter::Lanczos3 | Filter::Mitchell => step.max(1.0),
    };
    let width = 1.0 / scale;
    (0..target)
        .map(|index| {
            let centre = (index as f32 + 0.5 - target_size / 2.0 - shift) * step + source_size / 2.0;
            let reach = filter.radius() * scale + 1.0;
            let (from, to) = ((centre - reach).floor() as i64, (centre + reach).ceil() as i64);
            let mut total = 0.0;
            let mut first = None;
            let mut weights = Vec::new();
            for pixel in from..to {
                let weight = filter.weight((pixel as f32 + 0.5 - centre) / scale, width);
                total += weight;
                if let Some(inside) = usize::try_from(pixel).ok().filter(|inside| *inside < source) {
                    first.get_or_insert(inside);
                    weights.push(weight);
                }
            }
            (first.unwrap_or(0), weights.into_iter().map(|weight| weight / total).collect())
        })
        .collect()
}

/// L'immagine `source`, larga `width`, ricampionata a `target` (larghezza e altezza) con il filtro
/// e la sovrapposizione dati, con i pixel riportati nei limiti ([`bound`]).
#[must_use]
pub fn resample(
    source: &[Linear],
    width: usize,
    target: (usize, usize),
    mapping: Mapping,
    filter: Filter,
) -> Vec<Linear> {
    convolve(source, width, target, mapping, filter).into_iter().map(bound).collect()
}

/// Come [`resample`], ma senza riportare i pixel nei limiti: per chi poi divide per l'alfa, come i
/// dipinti, dove agli orli i lobi negativi possono portare l'alfa sopra 1.
#[must_use]
pub fn convolve(
    source: &[Linear],
    width: usize,
    target: (usize, usize),
    mapping: Mapping,
    filter: Filter,
) -> Vec<Linear> {
    let height = source.len() / width.max(1);
    let columns = taps(width, target.0, mapping.step[0], mapping.shift[0], filter);
    let rows = taps(height, target.1, mapping.step[1], mapping.shift[1], filter);
    // Prima in orizzontale: ogni riga grande diventa larga `target.0`.
    let mut narrow = vec![[0.0_f32; 4]; target.0 * height];
    for y in 0..height {
        let line = &source[y * width..(y + 1) * width];
        for (x, (first, weights)) in columns.iter().enumerate() {
            let mut sum = [0.0_f32; 4];
            for (pixel, weight) in line[*first..].iter().zip(weights) {
                for channel in 0..4 {
                    sum[channel] += pixel[channel] * weight;
                }
            }
            narrow[y * target.0 + x] = sum;
        }
    }
    // Poi in verticale.
    let mut out = vec![[0.0_f32; 4]; target.0 * target.1];
    for (y, (first, weights)) in rows.iter().enumerate() {
        for x in 0..target.0 {
            let mut sum = [0.0_f32; 4];
            for (row, weight) in (*first..).zip(weights) {
                let pixel = narrow[row * target.0 + x];
                for channel in 0..4 {
                    sum[channel] += pixel[channel] * weight;
                }
            }
            out[y * target.0 + x] = sum;
        }
    }
    if let Filter::Sharpened(amount) = filter {
        out = sharpen(&out, target.0, amount);
    }
    out
}

/// La maschera di contrasto: ogni pixel si allontana di `amount` volte dalla media dei vicini
/// pesata 1 2 1 in orizzontale e in verticale. Agli orli il pixel si ripete.
#[must_use]
pub fn sharpen(pixels: &[Linear], width: usize, amount: f32) -> Vec<Linear> {
    let height = pixels.len() / width.max(1);
    let at = |x: usize, y: usize| pixels[y * width + x];
    (0..pixels.len())
        .map(|index| {
            let (x, y) = (index % width, index / width);
            let mut blurred = [0.0_f32; 4];
            for (dy, wy) in [(-1_isize, 1.0_f32), (0, 2.0), (1, 1.0)] {
                for (dx, wx) in [(-1_isize, 1.0_f32), (0, 2.0), (1, 1.0)] {
                    let nx = x.saturating_add_signed(dx).min(width - 1);
                    let ny = y.saturating_add_signed(dy).min(height - 1);
                    let pixel = at(nx, ny);
                    for channel in 0..4 {
                        blurred[channel] += pixel[channel] * wx * wy / 16.0;
                    }
                }
            }
            let pixel = pixels[index];
            core::array::from_fn(|channel| pixel[channel] + amount * (pixel[channel] - blurred[channel]))
        })
        .collect()
}

/// Il pixel dentro i limiti: l'alfa tra 0 e 1, il colore tra 0 e l'alfa.
#[must_use]
pub fn bound([r, g, b, a]: Linear) -> Linear {
    let alpha = a.clamp(0.0, 1.0);
    [r.clamp(0.0, alpha), g.clamp(0.0, alpha), b.clamp(0.0, alpha), alpha]
}

/// La sfocatura gaussiana di deviazione `sigma` pixel, in orizzontale e in verticale, fino a tre
/// deviazioni. Agli orli il pixel si ripete.
#[must_use]
pub fn gaussian(pixels: &[[f32; 3]], width: usize, sigma: f32) -> Vec<[f32; 3]> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "raggi piccoli")]
    let radius = (3.0 * sigma).ceil().max(1.0) as usize;
    #[allow(clippy::cast_precision_loss, reason = "raggi piccoli")]
    let kernel: Vec<f32> = (0..=2 * radius)
        .map(|index| {
            let x = index as f32 - radius as f32;
            (-x * x / (2.0 * sigma * sigma)).exp()
        })
        .collect();
    let total: f32 = kernel.iter().sum();
    let kernel: Vec<f32> = kernel.iter().map(|weight| weight / total).collect();
    let height = pixels.len() / width.max(1);
    let pass = |source: &[[f32; 3]], horizontal: bool| -> Vec<[f32; 3]> {
        (0..source.len())
            .map(|index| {
                let (x, y) = (index % width, index / width);
                let mut sum = [0.0_f32; 3];
                for (tap, weight) in kernel.iter().enumerate() {
                    let offset = tap.cast_signed() - radius.cast_signed();
                    let (nx, ny) = if horizontal {
                        (x.saturating_add_signed(offset).min(width - 1), y)
                    } else {
                        (x, y.saturating_add_signed(offset).min(height - 1))
                    };
                    let pixel = source[ny * width + nx];
                    for channel in 0..3 {
                        sum[channel] += pixel[channel] * weight;
                    }
                }
                sum
            })
            .collect()
    };
    pass(&pass(pixels, true), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILTERS: [Filter; 4] = [Filter::Area, Filter::Lanczos3, Filter::Mitchell, Filter::Sharpened(0.5)];

    fn close(first: f32, second: f32) -> bool {
        (first - second).abs() < 1e-4
    }

    #[test]
    fn a_flat_image_stays_flat_with_every_filter_and_step() {
        let source = vec![[0.25, 0.5, 0.125, 1.0]; 64 * 64];
        for filter in FILTERS {
            for mapping in [Mapping::uniform(8.0), Mapping { step: [8.5, 8.0], shift: [0.0, 0.0] }] {
                let out = resample(&source, 64, (6, 6), mapping, filter);
                // Al centro il filtro cade tutto dentro l'immagine.
                let middle = out[3 * 6 + 3];
                assert!(close(middle[0], 0.25) & close(middle[3], 1.0));
            }
        }
    }

    #[test]
    fn outside_the_image_is_transparent() {
        // Un'immagine piena di 8 × 8, ridotta di 4 in una di 4 × 4 con il passo 4: due pixel pieni
        // al centro, il bordo per metà fuori.
        let source = vec![[1.0, 1.0, 1.0, 1.0]; 64];
        let out = resample(&source, 8, (4, 4), Mapping::uniform(4.0), Filter::Area);
        assert!(close(out[5][3], 1.0));
        let wide = resample(&source, 8, (6, 6), Mapping::uniform(4.0), Filter::Area);
        assert!(close(wide[0][3], 0.0), "l'angolo è fuori");
        assert!(close(wide[6 + 1][3], 0.0), "il secondo è ancora fuori");
        assert!(close(wide[2 * 6 + 2][3], 1.0));
    }

    #[test]
    fn the_area_filter_counts_the_parts_of_the_pixels() {
        // Una riga di 3 pixel, 0 1 0, ridotta a 2 con il passo 1,5: ogni pixel piccolo copre un
        // pixel e mezzo, e prende metà del pixel acceso.
        let source = vec![[0.0; 4], [1.0; 4], [0.0; 4]];
        let out = resample(&source, 3, (2, 1), Mapping { step: [1.5, 1.0], shift: [0.0, 0.0] }, Filter::Area);
        assert!(close(out[0][3], 1.0 / 3.0) && close(out[1][3], 1.0 / 3.0), "{out:?}");
    }

    #[test]
    fn enlarging_keeps_a_flat_image_and_interpolates_a_step() {
        let source = vec![[0.5, 0.5, 0.5, 1.0]; 16 * 16];
        for filter in FILTERS {
            let out = resample(&source, 16, (64, 64), Mapping::uniform(0.25), filter);
            assert!(close(out[32 * 64 + 32][0], 0.5));
        }
        let step = [[0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0]];
        let out =
            resample(&step, 2, (8, 1), Mapping { step: [0.25, 1.0], shift: [0.0, 0.0] }, Filter::Mitchell);
        assert!(out[3][0] > out[1][0] && out[6][0] > out[3][0], "{out:?}");
    }

    #[test]
    fn the_shift_moves_the_image() {
        let mut source = vec![[0.0; 4]; 16];
        source[0] = [1.0; 4];
        // Il pixel acceso è il primo di 16; con lo spostamento di 6 pixel piccoli verso destra cade
        // nel settimo di 16.
        let out =
            resample(&source, 16, (16, 1), Mapping { step: [1.0, 1.0], shift: [6.0, 0.0] }, Filter::Area);
        assert!(close(out[6][3], 1.0), "{out:?}");
    }

    #[test]
    fn sharp_filters_overshoot_and_are_bounded() {
        // Un salto netto: i lobi negativi di Lanczos lo farebbero uscire dai limiti.
        let source: Vec<Linear> = (0..64).map(|x| if x < 32 { [0.0; 4] } else { [1.0; 4] }).collect();
        for filter in FILTERS {
            let out = resample(&source, 64, (16, 1), Mapping { step: [4.0, 1.0], shift: [0.0, 0.0] }, filter);
            assert!(out.iter().all(|pixel| (0.0..=1.0).contains(&pixel[3]) && pixel[0] <= pixel[3]));
        }
        let same = |first: Linear, second: Linear| first.iter().zip(second).all(|(a, b)| close(*a, b));
        assert!(same(bound([2.0, -1.0, 0.5, 0.4]), [0.4, 0.0, 0.4, 0.4]));
        assert!(same(bound([0.5, 0.5, 0.5, -0.2]), [0.0; 4]));
    }

    #[test]
    fn the_kernels_have_their_known_values() {
        assert!(
            close(lanczos(0.0, 3.0), 1.0) && close(lanczos(1.0, 3.0), 0.0) && close(lanczos(3.5, 3.0), 0.0)
        );
        assert!(lanczos(1.5, 3.0) < 0.0, "il primo lobo negativo");
        assert!(
            close(mitchell(0.0), 16.0 / 18.0)
                && close(mitchell(1.0), 1.0 / 18.0)
                && close(mitchell(2.5), 0.0)
        );
        assert!(mitchell(1.5) < 0.0);
        assert_eq!(Filter::Sharpened(0.25).name(), "area+contrasto 0.25");
        assert_eq!(Filter::Area.name(), "area");
        assert_eq!(Filter::Lanczos3.name(), "lanczos3");
        assert_eq!(Filter::Mitchell.name(), "mitchell");
    }

    #[test]
    fn sharpening_pushes_a_pixel_away_from_its_neighbours() {
        let mut pixels = vec![[0.5, 0.5, 0.5, 1.0]; 9];
        pixels[4] = [0.6, 0.6, 0.6, 1.0];
        let out = sharpen(&pixels, 3, 1.0);
        // La media pesata attorno al centro: (4 × 0,6 + 12 × 0,5) / 16.
        let blurred = (4.0 * 0.6 + 12.0 * 0.5) / 16.0;
        assert!(close(out[4][0], 0.6 + (0.6 - blurred)));
        assert!(out[0][0] < 0.5, "i vicini si allontanano dall'altra parte");
    }

    #[test]
    fn a_gaussian_keeps_a_flat_field_and_spreads_a_dot() {
        assert!(gaussian(&[[0.5; 3]; 25], 5, 1.0).iter().all(|pixel| close(pixel[1], 0.5)));
        let mut dot = vec![[0.0; 3]; 49];
        dot[24] = [1.0; 3];
        let spread = gaussian(&dot, 7, 0.8);
        let total: f32 = spread.iter().map(|pixel| pixel[0]).sum();
        assert!(close(total, 1.0) && spread[24][0] < 1.0 && spread[23][0] > 0.0);
        let tiny = gaussian(&dot, 7, 0.1);
        assert!(close(tiny[24][0], 1.0), "un raggio di almeno un pixel, quasi tutto al centro");
    }
}
