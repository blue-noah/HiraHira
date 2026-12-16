//! I fiori dell'Amiga: dai modelli in massima qualità ([`masters`](super::masters)) alle celle a
//! pieno colore con la maschera ([`Cells`]), e da quelle a tavole sui colori 0–23 dello schermo.
//!
//! Le celle ridotte ([`Shrunk`]) hanno una colonna per posto e una riga per fotogramma
//! ([`FRAMES`]), in luce lineare con l'alfa premoltiplicata. L'ultima riga ha solo la prima cella:
//! il bocciolo con la brina, uguale in tutte le stagioni.
//!
//! **Le celle a pieno colore** ([`Shrunk::cells`]) sono il passaggio intermedio stabile, da cui si
//! scelgono i colori: per ogni pixel, vuoto, fiore o contorno, e il suo colore a 24 bit.
//!
//! - **La maschera**: un pixel si disegna se il fiore lo copre almeno per [`COVERED`], poco più di
//!   un terzo. La soglia viene dalle misure di `amiga_choice`: con le mezzetinte, sotto metà la
//!   silhouette somiglia di più al modello, e tra 0,3 e 0,4 la differenza vista cambia di un
//!   centesimo; una regola che pesa la copertura contro il colore del fiore e lo scarto del campo
//!   non fa meglio.
//! - **Le mezzetinte dell'orlo**: un pixel disegnato prende il colore del fiore sopra lo sfondo
//!   che avrà sotto ([`Backing`]), il colore medio del campo velato del dipinto della stagione:
//!   `colore · α + sfondo · (1 − α)`, come lo sfumerebbe lo shader.
//! - **Il contorno**, un'ombra portata di [`OUTLINE`] pixel sul lato in ombra, a destra e sotto,
//!   stacca il fiore dal dipinto anche dove il dipinto ha lo stesso colore. È la copertura del
//!   fiore spostata a destra e in basso ([`SHADOW`]), decisa come il fiore, nel colore scuro del
//!   posto: la media del [`OUTLINE_SHARE`] più scuro dei suoi pixel in tutti i fotogrammi, con le
//!   mezzetinte verso lo sfondo come il fiore. La brina ha il contorno nel suo tono più scuro, senza
//!   mezzetinte: resta tutta di ghiaccio, uguale in ogni stagione.
//!
//! La tavola di una stagione ([`Cells::sheet`]) ha [`COLUMNS`] × [`ROWS`] celle: le colonne 0–5 sono
//! i posti, le righe i fotogrammi (aperto, aperto per 2/3 e per 1/3, bocciolo, girato di 30° e di
//! 60°). La colonna 6 ha solo la cella della riga 3: la brina, ritoccata perché si legga a colpo
//! d'occhio ([`retouch`]), o la brina semplice ([`plain_frost`]), sui toni del ghiaccio. Ogni pixel
//! prende il colore più vicino in Oklab.

use image::RgbaImage;

use super::colour::{Lab, Rgb, from_linear, lab, linear, nearest, oklab, rgb_of, to_linear};
use super::layout::{FIELD, SCREEN_WIDTH};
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
/// La copertura da cui un pixel della brina si disegna.
pub const SHOWN: f32 = 0.5;
/// La copertura da cui un pixel del fiore o del contorno si disegna, con le mezzetinte.
pub const COVERED: f32 = 0.35;
/// I pixel del contorno, a destra e sotto.
pub const OUTLINE: usize = 2;
/// Gli spostamenti della copertura che fanno il contorno: fino a [`OUTLINE`] pixel a destra e in
/// basso, come due passate di un pixel.
pub const SHADOW: [(usize, usize); 5] = [(1, 0), (0, 1), (2, 0), (1, 1), (0, 2)];
/// La parte più scura dei pixel di un posto da cui viene il colore del contorno.
pub const OUTLINE_SHARE: f32 = 0.03;
/// La parte dei pixel del contorno di un posto da cui un colore è del contorno, nella tavola.
pub const COMMON: f32 = 0.1;
/// L'alfa di un pixel del fiore nell'immagine delle celle ([`Cells::image`]).
pub const FLOWER_ALPHA: u8 = 255;
/// L'alfa di un pixel del contorno nell'immagine delle celle.
pub const OUTLINE_ALPHA: u8 = 128;
/// I modelli ridotti alla cella: luce lineare con l'alfa premoltiplicata, [`SLOTS`] celle per riga
/// e [`FRAMES`] righe, la brina nella prima cella dell'ultima.
#[derive(Clone, Debug, PartialEq)]
pub struct Shrunk {
    /// Il lato di una cella.
    pub cell: u16,
    /// I pixel, riga per riga: rosso, verde, blu e alfa.
    pub pixels: Vec<[f32; 4]>,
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

    /// La tessera della brina, ridotta: la prima della riga della brina.
    #[must_use]
    pub fn frost(&self) -> Vec<[f32; 4]> {
        self.cell(0, FRAMES - 1)
    }

    /// Le celle a pieno colore sopra lo sfondo `backing`, con la brina `frost` già decisa
    /// ([`retouch`] o [`plain_frost`]) nella colonna [`SLOTS`], riga [`BUD`].
    #[must_use]
    pub fn cells(&self, frost: &[Option<Lab>], backing: &Backing) -> Cells {
        let cell = usize::from(self.cell);
        let mut cells = Cells::new(self.cell);
        let under = backing.colour;
        for slot in 0..SLOTS {
            let frames: Vec<Vec<[f32; 4]>> = (0..ROWS).map(|frame| self.cell(slot, frame)).collect();
            let shade = shade(frames.iter().flatten(), backing);
            for (frame, pixels) in (0..ROWS).zip(&frames) {
                let flower: Vec<Pixel> = pixels
                    .iter()
                    .map(|pixel| {
                        if pixel[3] >= COVERED {
                            Pixel::Flower(oklab(composite(*pixel, under)))
                        } else {
                            Pixel::Empty
                        }
                    })
                    .collect();
                cells.put(slot, frame, &with_shadow(flower, pixels, cell, shade, Some(under)));
            }
        }
        let frost_pixels = self.frost();
        let frost: Vec<Pixel> = frost.iter().map(|pixel| pixel.map_or(Pixel::Empty, Pixel::Flower)).collect();
        let dark = frost.iter().filter_map(|pixel| pixel.colour()).min_by(|a, b| a[0].total_cmp(&b[0]));
        let frost = match dark {
            Some(dark) => with_shadow(frost, &frost_pixels, cell, linear(rgb_of(dark)), None),
            None => frost,
        };
        cells.put(SLOTS, BUD, &frost);
        cells
    }
}

/// Lo sfondo che i fiori hanno sotto, nel campo: il colore medio, in luce lineare.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backing {
    /// Il colore medio, in luce lineare.
    pub colour: [f32; 3],
}

impl Backing {
    /// Uno sfondo di un colore solo: quando non si conosce il dipinto.
    #[must_use]
    pub fn plain(colour: Rgb) -> Self {
        Self { colour: linear(colour) }
    }

    /// Lo sfondo del campo dello schermo `screen`, 640 × 512 in luce lineare (il dipinto velato):
    /// la media dei pixel del campo.
    #[must_use]
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "medie di pixel")]
    pub fn field(screen: &[[f32; 3]]) -> Self {
        let width = usize::from(SCREEN_WIDTH.cast_unsigned());
        let pixels: Vec<[f32; 3]> = (FIELD.y..FIELD.bottom())
            .flat_map(|y| (FIELD.x..FIELD.right()).map(move |x| (x, y)))
            .map(|(x, y)| screen[usize::from(y.cast_unsigned()) * width + usize::from(x.cast_unsigned())])
            .collect();
        // In f64: con 138 240 pixel la somma in f32 perde la quarta cifra.
        let count = pixels.len() as f64;
        Self {
            colour: core::array::from_fn(|channel| {
                (pixels.iter().map(|pixel| f64::from(pixel[channel])).sum::<f64>() / count) as f32
            }),
        }
    }

    /// Il colore medio in Oklab.
    #[must_use]
    pub fn lab(&self) -> Lab {
        oklab(self.colour)
    }
}

/// Il pixel premoltiplicato sopra lo sfondo `under`, in luce lineare.
#[must_use]
pub fn composite([r, g, b, alpha]: [f32; 4], under: [f32; 3]) -> [f32; 3] {
    let rest = 1.0 - alpha;
    [r + under[0] * rest, g + under[1] * rest, b + under[2] * rest]
}

/// Il colore del contorno di un posto, in luce lineare: la media del [`OUTLINE_SHARE`] più scuro
/// dei suoi pixel che si vedono (quelli coperti almeno per [`SHOWN`]).
fn shade<'a>(pixels: impl Iterator<Item = &'a [f32; 4]>, backing: &Backing) -> [f32; 3] {
    let mut seen: Vec<(f32, [f32; 3])> = pixels
        .filter(|pixel| pixel[3] >= SHOWN)
        .map(|pixel| {
            let plain = [0, 1, 2].map(|channel| (pixel[channel] / pixel[3]).clamp(0.0, 1.0));
            (oklab(plain)[0], plain)
        })
        .collect();
    if seen.is_empty() {
        return backing.colour;
    }
    seen.sort_by(|a, b| a.0.total_cmp(&b.0));
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "conteggi"
    )]
    let take = ((seen.len() as f32 * OUTLINE_SHARE).ceil() as usize).clamp(1, seen.len());
    #[allow(clippy::cast_precision_loss, reason = "conteggi")]
    let count = take as f32;
    core::array::from_fn(|channel| seen[..take].iter().map(|(_, plain)| plain[channel]).sum::<f32>() / count)
}

/// Il contorno attorno al fiore `flower` di una cella di lato `cell` con le coperture `pixels`:
/// dove il fiore non c'è, la copertura spostata di [`SHADOW`] nel colore `shade`. Con lo sfondo
/// `under` si decide come il fiore, da [`COVERED`] e con le mezzetinte; senza, da [`SHOWN`] e
/// nel colore pieno.
fn with_shadow(
    mut flower: Vec<Pixel>,
    pixels: &[[f32; 4]],
    cell: usize,
    shade: [f32; 3],
    under: Option<[f32; 3]>,
) -> Vec<Pixel> {
    for (at, pixel) in flower.iter_mut().enumerate() {
        let (x, y) = (at % cell, at / cell);
        let alpha = SHADOW
            .iter()
            .filter(|(dx, dy)| x >= *dx && y >= *dy)
            .map(|(dx, dy)| pixels[at - dy * cell - dx][3])
            .fold(0.0, f32::max);
        if *pixel != Pixel::Empty {
            continue;
        }
        *pixel = match under {
            Some(under) if alpha >= COVERED => Pixel::Outline(oklab(composite(
                [shade[0] * alpha, shade[1] * alpha, shade[2] * alpha, alpha],
                under,
            ))),
            None if alpha >= SHOWN => Pixel::Outline(oklab(shade)),
            _ => Pixel::Empty,
        };
    }
    flower
}

/// Un pixel delle celle a pieno colore.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pixel {
    /// Trasparente: si vede il dipinto.
    Empty,
    /// Il fiore, in Oklab.
    Flower(Lab),
    /// Il contorno, in Oklab.
    Outline(Lab),
}

impl Pixel {
    /// Il colore, se il pixel si disegna.
    #[must_use]
    pub const fn colour(self) -> Option<Lab> {
        match self {
            Self::Empty => None,
            Self::Flower(colour) | Self::Outline(colour) => Some(colour),
        }
    }
}

/// Le celle a pieno colore di una stagione: [`COLUMNS`] × [`ROWS`] celle quadrate, il passaggio da
/// cui si scelgono i colori (i 24 fissi dello schermo, o i banchi di un fiore).
#[derive(Clone, Debug, PartialEq)]
pub struct Cells {
    /// Il lato di una cella.
    pub cell: u16,
    /// I pixel, riga per riga, larghi [`COLUMNS`] celle.
    pub pixels: Vec<Pixel>,
}

impl Cells {
    /// Celle vuote di lato `cell`.
    #[must_use]
    pub fn new(cell: u16) -> Self {
        let side = usize::from(cell);
        Self { cell, pixels: vec![Pixel::Empty; side * side * usize::from(COLUMNS) * usize::from(ROWS)] }
    }

    /// La larghezza in pixel.
    #[must_use]
    pub fn width(&self) -> usize {
        usize::from(self.cell) * usize::from(COLUMNS)
    }

    fn put(&mut self, column: u16, row: u16, pixels: &[Pixel]) {
        let (cell, width) = (usize::from(self.cell), self.width());
        for (at, pixel) in pixels.iter().enumerate() {
            let (x, y) = (usize::from(column) * cell + at % cell, usize::from(row) * cell + at / cell);
            self.pixels[y * width + x] = *pixel;
        }
    }

    /// I pixel della cella nella colonna `column` e nella riga `row`, riga per riga.
    #[must_use]
    pub fn cell(&self, column: u16, row: u16) -> Vec<Pixel> {
        let (cell, width) = (usize::from(self.cell), self.width());
        let (left, top) = (usize::from(column) * cell, usize::from(row) * cell);
        (top..top + cell).flat_map(|y| (left..left + cell).map(move |x| self.pixels[y * width + x])).collect()
    }

    /// I colori che si disegnano, posto per posto, in tutti i fotogrammi, contorno compreso: da qui
    /// si scelgono i colori dei fiori della stagione.
    #[must_use]
    pub fn samples(&self) -> Vec<Vec<Lab>> {
        (0..SLOTS)
            .map(|slot| (0..ROWS).flat_map(|row| self.cell(slot, row)).filter_map(Pixel::colour).collect())
            .collect()
    }

    /// La tavola sui colori `colours` (0–23 dello schermo): ogni pixel che si disegna prende il
    /// colore più vicino in Oklab. I pixel del fiore sull'orlo, quelli con un vicino vuoto o di
    /// contorno, lo scelgono solo tra i colori del loro posto: quelli che sono i più vicini per un pixel
    /// interno del fiore, in uno dei suoi fotogrammi. Il contorno anche tra quelli che sono i più
    /// vicini per almeno il [`COMMON`] dei pixel del contorno del posto. Così una mezzatinta dell'orlo che cade vicino
    /// al colore di un altro fiore non lo prende, e il fiore non si macchia di punti d'un altro
    /// colore; un dettaglio piccolo dentro il fiore, come gli stami, resta.
    #[must_use]
    pub fn sheet(&self, colours: &[Lab]) -> Sheet {
        let mut sheet = Sheet::new((self.cell, self.cell), (COLUMNS, ROWS));
        let (cell, width) = (usize::from(self.cell), self.width());
        let height = self.pixels.len() / width;
        let inner = |at: usize| {
            let (x, y) = (at % width, at / width);
            let flower = |other: usize| matches!(self.pixels[other], Pixel::Flower(_));
            flower(at)
                && x % cell > 0
                && x % cell + 1 < cell
                && y > 0
                && y + 1 < height
                && [at - 1, at + 1, at - width, at + width].into_iter().all(flower)
        };
        for column in 0..usize::from(COLUMNS) {
            let places: Vec<usize> =
                (0..self.pixels.len()).filter(|at| at % width / cell == column).collect();
            // Quante volte ogni colore è il più vicino, per i pixel interni e per il contorno.
            let mut inside = vec![0_usize; colours.len()];
            let mut shadow = vec![0_usize; colours.len()];
            for at in places.iter().copied() {
                match self.pixels[at] {
                    Pixel::Flower(colour) if inner(at) => inside[nearest(colours, colour)] += 1,
                    Pixel::Outline(colour) => shadow[nearest(colours, colour)] += 1,
                    _ => {}
                }
            }
            let shadows: usize = shadow.iter().sum();
            #[allow(clippy::cast_precision_loss, reason = "conteggi piccoli")]
            let common = |count: usize| count > 0 && count as f32 >= COMMON * shadows as f32;
            let flower: Vec<usize> = (0..colours.len()).filter(|index| inside[*index] > 0).collect();
            let outline: Vec<usize> =
                (0..colours.len()).filter(|index| inside[*index] > 0 || common(shadow[*index])).collect();
            for at in places {
                let allowed = match self.pixels[at] {
                    Pixel::Empty => continue,
                    Pixel::Flower(_) if inner(at) => None,
                    Pixel::Flower(_) => Some(&flower),
                    Pixel::Outline(_) => Some(&outline),
                };
                let colour = self.pixels[at].colour().unwrap_or_default();
                let index = match allowed {
                    Some(allowed) if !allowed.is_empty() => {
                        let choices: Vec<Lab> = allowed.iter().map(|index| colours[*index]).collect();
                        allowed[nearest(&choices, colour)]
                    }
                    _ => nearest(colours, colour),
                };
                sheet.pixels[at] = u8::try_from(index).unwrap_or(0);
                sheet.mask[at] = true;
            }
        }
        sheet
    }

    /// Le celle come immagine RGBA a 8 bit, il file intermedio `cells/blossoms-<stagione>.png`:
    /// il colore in sRGB, l'alfa [`FLOWER_ALPHA`] per il fiore, [`OUTLINE_ALPHA`] per il contorno,
    /// 0 dove è vuoto.
    #[must_use]
    pub fn image(&self) -> RgbaImage {
        let width = self.width();
        #[allow(clippy::cast_possible_truncation, reason = "tavole piccole")]
        let (columns, rows) = (width as u32, (self.pixels.len() / width.max(1)) as u32);
        RgbaImage::from_fn(columns, rows, |x, y| {
            let pixel = self.pixels[y as usize * width + x as usize];
            let alpha = match pixel {
                Pixel::Empty => return image::Rgba([0; 4]),
                Pixel::Flower(_) => FLOWER_ALPHA,
                Pixel::Outline(_) => OUTLINE_ALPHA,
            };
            let [r, g, b] = rgb_of(pixel.colour().unwrap_or_default());
            image::Rgba([r, g, b, alpha])
        })
    }

    /// Le celle di lato `cell` dall'immagine di [`Cells::image`].
    ///
    /// # Errors
    ///
    /// L'immagine non è di [`COLUMNS`] × [`ROWS`] celle di lato `cell`, o ha un'alfa che non è
    /// 0, [`OUTLINE_ALPHA`] o [`FLOWER_ALPHA`].
    pub fn from_image(image: &RgbaImage, cell: u16) -> Result<Self, &'static str> {
        let side = u32::from(cell);
        if image.width() != side * u32::from(COLUMNS) || image.height() != side * u32::from(ROWS) {
            return Err("le celle non sono 7 × 6 del lato dato");
        }
        let pixels = image
            .pixels()
            .map(|pixel| {
                let [r, g, b, alpha] = pixel.0;
                match alpha {
                    0 => Ok(Pixel::Empty),
                    FLOWER_ALPHA => Ok(Pixel::Flower(lab([r, g, b]))),
                    OUTLINE_ALPHA => Ok(Pixel::Outline(lab([r, g, b]))),
                    _ => Err("un'alfa che non è vuoto, contorno o fiore"),
                }
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { cell, pixels })
    }
}

/// Il colore di un pixel senza l'alfa, in Oklab.
fn colour([r, g, b, alpha]: [f32; 4]) -> Lab {
    oklab([r, g, b].map(|channel| (channel / alpha.max(f32::EPSILON)).clamp(0.0, 1.0)))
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

/// La brina semplice `frost`, una cella di lato `cell`: ogni pixel coperto almeno per [`SHOWN`]
/// prende il tono del ghiaccio più vicino ([`FROST_TONES`]), senza ritocco: i suoi toni sono già
/// quelli.
#[must_use]
pub fn plain_frost(frost: &[[f32; 4]]) -> Vec<Option<Lab>> {
    let tones = FROST_TONES.map(lab);
    frost.iter().map(|pixel| (pixel[3] >= SHOWN).then(|| tones[nearest(&tones, colour(*pixel))])).collect()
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

    /// Celle ridotte di lato `cell`: in ogni cella un quadrato pieno da `cell / 4` a `3 cell / 4`
    /// del colore lineare `colour`, con un orlo coperto per metà a destra; la brina come il fiore.
    fn shrunk(cell: u16, colour: [f32; 3]) -> Shrunk {
        let side = usize::from(cell);
        let width = side * usize::from(SLOTS);
        let pixels = (0..width * side * usize::from(FRAMES))
            .map(|at| {
                let (u, v) = (at % width % side, at / width % side);
                let rows = (side / 4..side * 3 / 4).contains(&v);
                let alpha = if rows && (side / 4..side * 3 / 4).contains(&u) {
                    1.0
                } else if rows && u == side * 3 / 4 {
                    0.4
                } else {
                    0.0
                };
                [colour[0] * alpha, colour[1] * alpha, colour[2] * alpha, alpha]
            })
            .collect();
        Shrunk { cell, pixels }
    }

    /// Tre colori: un rosso scuro, un rosso chiaro e un grigio.
    const FLOWER: Pixel = Pixel::Flower([0.0; 3]);
    const OUTLINED: Pixel = Pixel::Outline([0.0; 3]);

    /// Se due pixel sono dello stesso tipo, senza rami che i test non percorrono.
    fn same_kind(first: Pixel, second: Pixel) -> bool {
        std::mem::discriminant(&first) == std::mem::discriminant(&second)
    }

    fn colours() -> Vec<Lab> {
        vec![lab([90, 10, 10]), lab([230, 120, 120]), lab([150, 150, 150])]
    }

    const RED: [f32; 3] = [0.8, 0.2, 0.2];
    const UNDER: Rgb = [40, 80, 40];

    #[test]
    fn the_cells_have_the_flower_its_soft_edge_and_a_two_pixel_shadow() {
        let shrunk = shrunk(8, RED);
        let cells = shrunk.cells(&retouch(&shrunk.frost(), 8), &Backing::plain(UNDER));
        assert_eq!(cells.pixels.len(), 56 * 48);
        let at = |x: usize, y: usize| cells.pixels[y * 56 + x];
        assert_eq!(at(3, 3), Pixel::Flower(oklab(RED)));
        // L'orlo coperto per 0,4 si disegna, a metà strada verso lo sfondo.
        assert!(same_kind(at(6, 3), FLOWER));
        let edge = at(6, 3).colour().unwrap_or_default();
        assert!(edge[0] < oklab(RED)[0] && delta(edge, oklab(RED)) > 5.0);
        // L'ombra: a destra dell'orlo e sotto il fiore, non a sinistra, non sopra.
        assert!(same_kind(at(7, 3), OUTLINED));
        assert!(same_kind(at(3, 6), OUTLINED) & same_kind(at(3, 7), OUTLINED));
        assert_eq!((at(1, 3), at(3, 1)), (Pixel::Empty, Pixel::Empty));
        assert_eq!(at(8, 3), Pixel::Empty, "l'ombra resta nella sua cella");
        // La brina nella colonna 6, riga 3, con l'ombra nel tono più scuro, piena.
        assert!(same_kind(at(6 * 8 + 3, 3 * 8 + 3), FLOWER));
        assert!(same_kind(at(6 * 8 + 3, 3 * 8 + 6), OUTLINED));
        assert_eq!(at(6 * 8 + 3, 3), Pixel::Empty);
        // Una brina vuota non ha ombra.
        let empty = shrunk.cells(&[None; 64], &Backing::plain(UNDER));
        assert!(empty.cell(6, 3).iter().all(|pixel| *pixel == Pixel::Empty));
    }

    fn delta(first: Lab, second: Lab) -> f32 {
        crate::amiga::quality::delta_e(first, second)
    }

    #[test]
    fn the_shadow_takes_the_darkest_tones_of_its_slot() {
        let mut shrunk = shrunk(8, RED);
        // Nella prima cella un pixel scurissimo: è meno del 3 % dei pixel del posto, ma il più
        // scuro, e conta.
        shrunk.pixels[3 * 48 + 3] = [0.01, 0.0, 0.0, 1.0];
        let cells = shrunk.cells(&[], &Backing::plain(UNDER));
        assert!(same_kind(cells.pixels[3 * 56 + 7], OUTLINED));
        let shadow = cells.pixels[3 * 56 + 7].colour().unwrap_or_default();
        assert!(shadow[0] < oklab(RED)[0] - 0.03, "{shadow:?}");
        // Un posto vuoto non ha né fiore né ombra.
        let blank = Shrunk { cell: 4, pixels: vec![[0.0; 4]; 24 * 28] }.cells(&[], &Backing::plain(UNDER));
        assert!(blank.pixels.iter().all(|pixel| *pixel == Pixel::Empty));
    }

    #[test]
    fn the_sheet_takes_the_nearest_colour_and_keeps_the_mask() {
        let shrunk = shrunk(8, [0.79, 0.19, 0.19]);
        let cells = shrunk.cells(&retouch(&shrunk.frost(), 8), &Backing::plain(UNDER));
        let sheet = cells.sheet(&colours());
        assert_eq!((sheet.cell, sheet.grid), ((8, 8), (7, 6)));
        assert_eq!((sheet.mask[3 * 56 + 3], sheet.pixels[3 * 56 + 3]), (true, 1), "il rosso chiaro");
        assert!(!sheet.mask[0]);
        assert_eq!(
            sheet.mask.iter().filter(|shown| **shown).count(),
            cells.pixels.iter().filter(|pixel| pixel.colour().is_some()).count()
        );
    }

    #[test]
    fn an_edge_takes_only_the_colours_of_its_slot_and_the_inside_keeps_its_details() {
        let mut cells = Cells::new(8);
        let mut pixels = vec![Pixel::Flower(lab([225, 125, 120])); 64];
        // Un grigio sull'orlo e un rosso scuro dentro, in mezzo al rosso chiaro.
        pixels[0] = Pixel::Flower(lab([150, 150, 150]));
        pixels[3 * 8 + 3] = Pixel::Flower(lab([90, 10, 10]));
        cells.put(0, 0, &pixels);
        // Un posto fatto solo d'orlo sceglie tra tutti i colori.
        cells.put(1, 0, &[Pixel::Flower(lab([150, 150, 150]))]);
        let sheet = cells.sheet(&colours());
        assert_eq!(sheet.pixels[0], 1, "il grigio dell'orlo prende il rosso chiaro del posto");
        assert_eq!(sheet.pixels[3 * 56 + 3], 0, "il dettaglio dentro resta");
        assert_eq!(sheet.pixels[8], 2);
    }

    #[test]
    fn the_outline_takes_its_common_shade_but_not_a_stray_one() {
        let mut cells = Cells::new(8);
        let mut pixels = vec![Pixel::Flower(lab([225, 125, 120])); 64];
        pixels[48..].fill(Pixel::Outline(lab([90, 10, 10])));
        // Un solo pixel del contorno cade sul grigio: è raro, prende il colore più vicino del posto.
        pixels[63] = Pixel::Outline(lab([150, 150, 150]));
        cells.put(0, 0, &pixels);
        let sheet = cells.sheet(&colours());
        let width = cells.width();
        assert_eq!(sheet.pixels[6 * width], 0);
        assert_eq!(sheet.pixels[7 * width], 0);
        assert_ne!(sheet.pixels[7 * width + 7], 2);
    }

    #[test]
    fn the_samples_are_every_drawn_pixel_of_each_slot() {
        let cells = shrunk(8, RED).cells(&[], &Backing::plain(UNDER));
        let samples = cells.samples();
        assert_eq!(samples.len(), 6);
        let per_cell = cells.cell(0, 0).iter().filter(|pixel| pixel.colour().is_some()).count();
        assert!(samples.iter().all(|slot| slot.len() == 6 * per_cell));
    }

    #[test]
    fn the_cells_image_reads_back_and_refuses_what_it_does_not_know() {
        let shrunk = shrunk(8, RED);
        let cells = shrunk.cells(&retouch(&shrunk.frost(), 8), &Backing::plain(UNDER));
        let image = cells.image();
        assert_eq!(image.dimensions(), (56, 48));
        assert_eq!(image.get_pixel(3, 3).0[3], FLOWER_ALPHA);
        assert_eq!(image.get_pixel(3, 6).0[3], OUTLINE_ALPHA);
        assert_eq!(image.get_pixel(0, 0).0, [0; 4]);
        let again = Cells::from_image(&image, 8).unwrap();
        assert_eq!(again.sheet(&colours()), cells.sheet(&colours()));
        assert!(same_kind(again.pixels[3 * 56 + 7], OUTLINED));
        assert_eq!(Cells::from_image(&image, 4), Err("le celle non sono 7 × 6 del lato dato"));
        assert_eq!(
            Cells::from_image(&RgbaImage::new(56, 40), 8),
            Err("le celle non sono 7 × 6 del lato dato")
        );
        let mut odd = image;
        odd.put_pixel(0, 0, image::Rgba([1, 2, 3, 7]));
        assert_eq!(Cells::from_image(&odd, 8), Err("un'alfa che non è vuoto, contorno o fiore"));
    }

    #[test]
    fn the_backing_is_the_mean_of_the_field() {
        let width = usize::from(SCREEN_WIDTH.cast_unsigned());
        let mut screen = vec![[1.0, 0.0, 0.0]; width * 512];
        for y in FIELD.y..FIELD.bottom() {
            for x in FIELD.x..FIELD.right() {
                let colour = if x % 2 == 0 { [0.2, 0.4, 0.0] } else { [0.4, 0.2, 0.0] };
                screen[usize::from(y.cast_unsigned()) * width + usize::from(x.cast_unsigned())] = colour;
            }
        }
        let backing = Backing::field(&screen);
        assert!(backing.colour.iter().zip([0.3, 0.3, 0.0]).all(|(got, want)| (got - want).abs() < 1e-4));
        assert!(delta(Backing::plain([255, 255, 255]).lab(), oklab([1.0; 3])) < 1e-3);
    }

    #[test]
    fn the_simple_frost_takes_the_nearest_ice_tone() {
        let tones = plain_frost(&[[0.9, 0.9, 0.95, 1.0], [0.1, 0.12, 0.2, 1.0], [0.5, 0.5, 0.5, 0.3]]);
        assert_eq!(tones[0].map(rgb_of), Some(ICE[0]));
        assert_eq!(tones[1].map(rgb_of), Some(ICE[2]));
        assert_eq!(tones[2], None);
    }

    #[test]
    fn a_premultiplied_pixel_is_composited_over_its_background() {
        let mixed = composite([0.1, 0.2, 0.3, 0.5], [0.4, 0.4, 0.4]);
        assert!(mixed.iter().zip([0.3, 0.4, 0.5]).all(|(got, want)| (got - want).abs() < 1e-6));
        assert_eq!(over([0.0, 0.0, 0.0, 0.0], [10, 20, 30]), [10, 20, 30]);
        assert_eq!(over([1.0, 1.0, 1.0, 1.0], [10, 20, 30]), [255, 255, 255]);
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
}
