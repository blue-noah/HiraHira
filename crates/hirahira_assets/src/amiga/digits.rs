//! Le cifre del punteggio dell'ema, a pennello come sul desktop.
//!
//! La forma è quella di `digits.rs` del renderer (ADR 0016): sette segmenti, ognuno un tratto di
//! pennello che parte da un capo e arriva all'altro, che si sovrappongono negli angoli, con la
//! cifra che pende appena a destra e gli orizzontali che salgono. Qui ogni tratto è una
//! pennellata che si assottiglia verso la fine, campionata 8 × 8 volte per pixel e stretta di
//! 15/16 in orizzontale come il font. La copertura diventa i toni dell'inchiostro sulla carta, con
//! l'attacco di ogni tratto nell'inchiostro scuro, ognuno sul colore più vicino tra i tre fissi
//! dello schermo ([`TEXT_INKS`]).
//!
//! Le cifre si scrivono in una tavola `.hhs` di 10 celle in una riga, dalla `0` alla `9`, e in un
//! `.metrics` come quello del font ([`font`](super::font)), con il primo carattere `0` e 10
//! caratteri. La linea di base è il fondo delle cifre.

use super::font::LEVELS;
use super::palette::TEXT_INKS;
use super::planar::Sheet;

/// I segmenti accesi per ogni cifra: a (alto), b, c (destra), d (basso), e, f (sinistra), g (centro).
const DIGITS: [u8; 10] = [
    0b011_1111, 0b000_0110, 0b101_1011, 0b100_1111, 0b110_0110, 0b110_1101, 0b111_1101, 0b000_0111,
    0b111_1111, 0b110_1111,
];
/// Dove parte e dove arriva ogni segmento nel quadrato della cifra, nell'ordine a, b, c, d, e, f,
/// g: da sinistra a destra e dall'alto in basso, come si scrive.
const SEGMENTS: [([f32; 2], [f32; 2]); 7] = [
    ([0.0, 0.0], [1.0, 0.0]),
    ([1.0, 0.0], [1.0, 0.5]),
    ([1.0, 0.5], [1.0, 1.0]),
    ([0.0, 1.0], [1.0, 1.0]),
    ([0.0, 0.5], [0.0, 1.0]),
    ([0.0, 0.0], [0.0, 0.5]),
    ([0.0, 0.5], [1.0, 0.5]),
];
/// Larghezza di una cifra rispetto all'altezza.
const WIDTH: f32 = 0.5;
/// Spazio tra le cifre rispetto all'altezza.
const GAP: f32 = 0.34;
/// Di quanto la cifra pende a destra in cima, rispetto all'altezza.
const SKEW: f32 = 0.06;
/// Di quanto i tratti si allungano a ogni capo, rispetto all'altezza.
const OVERLAP: f32 = 0.03;
/// Di quanto i tratti orizzontali salgono verso destra, rispetto all'altezza.
const RISE: f32 = 0.035;
/// Lo spessore dei tratti orizzontali e verticali, rispetto all'altezza.
const STROKES: [f32; 2] = [0.12, 0.16];
/// Di quanto si assottiglia il pennello alla fine del tratto.
const TAPER: f32 = 0.55;
/// La parte del tratto, dall'inizio, dove l'inchiostro è scuro.
const ATTACK: f32 = 0.3;
/// I pixel PAL sono larghi: le cifre si stringono di 15/16.
const SQUEEZE: f32 = 15.0 / 16.0;
/// Il margine attorno alla cifra nella cella.
const PAD: u16 = 2;
/// I campioni per lato di un pixel.
const SAMPLES: u16 = 8;

/// Un tratto: da dove a dove, e quanto è largo all'inizio.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stroke {
    from: [f32; 2],
    to: [f32; 2],
    width: f32,
}

impl Stroke {
    /// Dove il punto cade lungo il tratto, da 0 a 1, se la pennellata lo copre.
    fn covers(&self, point: [f32; 2]) -> Option<f32> {
        let along = [self.to[0] - self.from[0], self.to[1] - self.from[1]];
        let offset = [point[0] - self.from[0], point[1] - self.from[1]];
        let length = along[0].mul_add(along[0], along[1] * along[1]).max(f32::EPSILON);
        let t = (offset[0].mul_add(along[0], offset[1] * along[1]) / length).clamp(0.0, 1.0);
        let distance = (offset[0] - along[0] * t).hypot(offset[1] - along[1] * t);
        let radius = self.width / 2.0 * (1.0 - (1.0 - TAPER) * t);
        (distance <= radius).then_some(t)
    }
}

/// I tratti della cifra `digit` alta `height` pixel, con l'angolo in alto a sinistra in `corner`.
fn strokes(digit: usize, corner: [f32; 2], height: f32) -> Vec<Stroke> {
    let place = |[x, y]: [f32; 2]| {
        [corner[0] + (x * WIDTH + (1.0 - y) * SKEW) * height * SQUEEZE, corner[1] + y * height]
    };
    let lit = DIGITS[digit % 10];
    let mut strokes = Vec::new();
    for (segment, (from, to)) in
        SEGMENTS.into_iter().enumerate().filter(|(segment, _)| lit & (1 << segment) != 0)
    {
        let (from, to) = (place(from), place(to));
        let across = segment == 0 || segment == 3 || segment == 6;
        let length = (to[0] - from[0]).hypot(to[1] - from[1]);
        let step =
            [(to[0] - from[0]) / length * OVERLAP * height, (to[1] - from[1]) / length * OVERLAP * height];
        let rise = if across { RISE * height } else { 0.0 };
        strokes.push(Stroke {
            from: [from[0] - step[0], from[1] - step[1]],
            to: [to[0] + step[0], to[1] + step[1] - rise],
            width: STROKES[usize::from(!across)] * height,
        });
    }
    strokes
}

/// La larghezza e l'altezza di una cella per cifre alte `height`.
#[must_use]
pub fn cell(height: u16) -> (u16, u16) {
    padded_cell(height, PAD)
}

/// La cella per cifre alte `height` con il margine `pad`.
fn padded_cell(height: u16, pad: u16) -> (u16, u16) {
    let ink = (WIDTH + SKEW + STROKES[1]) * f32::from(height) * SQUEEZE;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "misure piccole")]
    let width = ink.ceil() as u16 + 2 * pad;
    (width, height + 2 * pad)
}

/// L'avanzamento da una cifra alla successiva, in pixel.
#[must_use]
pub fn advance(height: u16) -> f32 {
    (WIDTH + GAP) * f32::from(height) * SQUEEZE
}

/// La tavola delle dieci cifre alte `height` pixel: inchiostro scuro all'attacco, poi pieno, 2/3 e
/// 1/3 dove la copertura arriva a [`LEVELS`].
#[must_use]
pub fn sheet(height: u16) -> Sheet {
    padded(height, PAD)
}

/// Come [`sheet`], con il margine `pad` attorno alla cifra invece di [`PAD`]: in grande, con un
/// margine in proporzione, i tratti non escono dalla cella (il riferimento di `amiga_quality`).
#[must_use]
pub fn padded(height: u16, pad: u16) -> Sheet {
    let (width, cell_height) = padded_cell(height, pad);
    let mut sheet = Sheet::new((width, cell_height), (10, 1));
    let row = usize::from(sheet.width());
    let pad = f32::from(pad);
    for digit in 0..10 {
        let left = digit * usize::from(width);
        let strokes = strokes(digit, [pad, pad], f32::from(height));
        for y in 0..cell_height {
            for x in 0..width {
                let (mut inside, mut attack) = (0_u16, 0_u16);
                for sample in 0..SAMPLES * SAMPLES {
                    let point = [
                        f32::from(x) + (f32::from(sample % SAMPLES) + 0.5) / f32::from(SAMPLES),
                        f32::from(y) + (f32::from(sample / SAMPLES) + 0.5) / f32::from(SAMPLES),
                    ];
                    if let Some(t) = strokes.iter().filter_map(|stroke| stroke.covers(point)).reduce(f32::min)
                    {
                        inside += 1;
                        attack += u16::from(t < ATTACK);
                    }
                }
                let coverage = inside * 255 / (SAMPLES * SAMPLES);
                let Some(level) = LEVELS.iter().position(|&level| coverage >= u16::from(level)) else {
                    continue;
                };
                let at = usize::from(y) * row + left + usize::from(x);
                sheet.pixels[at] = TEXT_INKS[if level == 0 && attack * 2 > inside { 0 } else { level + 1 }];
                sheet.mask[at] = true;
            }
        }
    }
    sheet
}

/// Il file `.metrics` delle cifre: come quello del font, con il primo carattere `0`, dieci
/// caratteri in una riga, la penna a [`PAD`] e la linea di base sul fondo delle cifre; per ogni
/// cifra l'avanzamento e la larghezza dell'inchiostro dal bordo sinistro della cella.
#[must_use]
pub fn encode(sheet: &Sheet, height: u16) -> Vec<u8> {
    let mut file = b"HHFM".to_vec();
    for value in [1, u16::from(b'0'), 10, sheet.cell.0, sheet.cell.1, 10, PAD, PAD + height] {
        file.extend_from_slice(&value.to_be_bytes());
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "avanzamenti piccoli")]
    let sixteenths = (advance(height) * 16.0).round() as u16;
    let (row, width) = (usize::from(sheet.width()), usize::from(sheet.cell.0));
    for digit in 0..10 {
        let ink = (0..width)
            .filter(|x| (0..usize::from(sheet.cell.1)).any(|y| sheet.mask[y * row + digit * width + x]))
            .max()
            .map_or(0, |x| x + 1);
        file.extend_from_slice(&sixteenths.to_be_bytes());
        file.extend_from_slice(&u16::try_from(ink).unwrap_or(u16::MAX).to_be_bytes());
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(file: &[u8], at: usize) -> u16 {
        u16::from_be_bytes([file[at], file[at + 1]])
    }

    #[test]
    fn eight_lights_every_segment_and_one_only_the_right_side() {
        assert_eq!(strokes(8, [0.0, 0.0], 14.0).len(), 7);
        let one = strokes(1, [0.0, 0.0], 14.0);
        assert_eq!(one.len(), 2);
        assert!(one.iter().all(|stroke| stroke.from[0] > 5.0), "{one:?}");
        let counts: Vec<_> = (0..10).map(|digit| strokes(digit, [0.0, 0.0], 10.0).len()).collect();
        assert_eq!(counts, [6, 2, 5, 5, 4, 5, 6, 3, 7, 6]);
    }

    #[test]
    fn a_stroke_tapers_towards_its_end() {
        let stroke = Stroke { from: [0.0, 0.0], to: [10.0, 0.0], width: 2.0 };
        assert_eq!(stroke.covers([0.0, 0.9]), Some(0.0));
        assert_eq!(stroke.covers([10.0, 0.9]), None, "alla fine è più sottile");
        assert_eq!(stroke.covers([5.0, 3.0]), None);
        let dot = Stroke { from: [1.0, 1.0], to: [1.0, 1.0], width: 2.0 };
        assert_eq!(dot.covers([1.5, 1.0]), Some(0.0));
    }

    #[test]
    fn the_digits_are_brushed_in_ink_tones_with_a_dark_attack() {
        let sheet = sheet(14);
        assert_eq!(sheet.cell, cell(14));
        assert_eq!(sheet.grid, (10, 1));
        let (width, height) = (usize::from(sheet.cell.0), usize::from(sheet.cell.1));
        let row = usize::from(sheet.width());
        let tones = |digit: usize| -> Vec<u8> {
            (0..height)
                .flat_map(|y| (0..width).map(move |x| (x, y)))
                .filter(|&(x, y)| sheet.mask[y * row + digit * width + x])
                .map(|(x, y)| sheet.pixels[y * row + digit * width + x])
                .collect()
        };
        let eight = tones(8);
        for tone in [0, 1, 2] {
            assert!(eight.contains(&tone), "{tone} in {eight:?}");
        }
        assert!(tones(1).len() < tones(8).len());
        // Nessun inchiostro tocca il bordo della cella.
        for y in 0..height {
            assert!(!sheet.mask[y * row] && !sheet.mask[y * row + width - 1]);
        }
    }

    #[test]
    fn a_wider_margin_moves_the_digits_and_keeps_their_shape() {
        let (narrow, wide) = (sheet(14), padded(14, 5));
        assert_eq!(wide.cell, (narrow.cell.0 + 6, narrow.cell.1 + 6));
        let ink = |sheet: &Sheet| sheet.mask.iter().filter(|shown| **shown).count();
        assert_eq!(ink(&narrow), ink(&wide));
        let (row, wide_row) = (usize::from(narrow.width()), usize::from(wide.width()));
        assert_eq!(narrow.mask[5 * row + 7], wide.mask[8 * wide_row + 10]);
    }

    #[test]
    fn the_metrics_start_at_zero_and_advance_like_the_desktop() {
        let sheet = sheet(14);
        let file = encode(&sheet, 14);
        assert_eq!(&file[0..4], b"HHFM");
        assert_eq!(file.len(), 20 + 4 * 10);
        assert_eq!(word(&file, 6), u16::from(b'0'));
        assert_eq!((word(&file, 8), word(&file, 14)), (10, 10));
        assert_eq!((word(&file, 16), word(&file, 18)), (PAD, PAD + 14));
        assert_eq!(word(&file, 20), 176, "0,84 × 14 × 15/16 = 11,025 pixel");
        assert!((advance(14) - 11.025).abs() < 1e-3);
        let ink = |digit: usize| word(&file, 22 + 4 * digit);
        assert!(ink(8) > PAD + 6 && ink(8) < sheet.cell.0);
        assert!(ink(1) >= ink(7) - 1, "l'uno sta a destra come il sette");
    }
}
