//! I fiori dell'Amiga: dai modelli disegnati dal renderer (l'esempio `amiga` di
//! `hirahira_render`) a tavole di celle piccole sulla tavolozza fissa, con la maschera.
//!
//! Un modello ha una colonna per posto e una riga per fotogramma ([`FRAMES`]), in tessere
//! quadrate. Ogni tessera si riduce alla cella facendo la media dei pixel in luce lineare con
//! l'alfa premoltiplicata; un pixel si disegna se è coperto almeno a metà. La sagoma di
//! atterraggio è velata: si disegna a scacchi, un pixel sì e uno no, dove si vede appena.
//!
//! Attorno a ogni fiore, dentro la sua cella, può esserci un contorno di un pixel nel tono più
//! scuro della sua famiglia di colore ([`Outline`]): stacca il fiore dal dipinto anche dove il
//! dipinto ha lo stesso colore, come il sakura sui ciliegi. Con il velo sotto il campo basta il
//! contorno sul lato in ombra, a destra e sotto, come un'ombra portata. La sagoma non ha contorno.

use image::RgbaImage;

use super::colour::{Lab, Rgb, from_linear, lab, nearest, oklab, to_linear};
use super::palette::{drawable, outline};
use super::planar::Sheet;

/// Le colonne di un modello: i sei posti.
pub const SLOTS: u16 = 6;
/// I fotogrammi, uno per riga: aperto, aperto per due terzi e per un terzo, bocciolo, girato di
/// 30° e di 60°, sagoma di atterraggio.
pub const FRAMES: u16 = 7;
/// La riga della sagoma di atterraggio.
pub const GHOST: u16 = 6;
/// La copertura da cui un pixel di un fiore si disegna.
pub const SHOWN: f32 = 0.5;
/// La copertura da cui un pixel della sagoma si disegna, a scacchi.
pub const GHOST_SHOWN: f32 = 0.1;

/// Il contorno dei fiori.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outline {
    /// Tutto attorno.
    Full,
    /// Solo sul lato in ombra: a destra e sotto, con la luce dall'alto a sinistra.
    Shaded,
    /// Nessuno.
    None,
}

impl Outline {
    /// Il contorno degli asset del gioco.
    pub const CHOSEN: Self = Self::Shaded;
    /// Tutti, per i confronti.
    pub const ALL: [Self; 3] = [Self::Full, Self::Shaded, Self::None];

    /// Il nome nei file dei confronti.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Shaded => "shaded",
            Self::None => "none",
        }
    }
}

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

    /// Il colore di un pixel senza l'alfa, in Oklab.
    fn colour([r, g, b, alpha]: [f32; 4]) -> Lab {
        oklab([r, g, b].map(|channel| (channel / alpha.max(f32::EPSILON)).clamp(0.0, 1.0)))
    }

    /// Vero se il pixel `at` si disegna.
    fn shown(&self, at: usize) -> bool {
        let (x, y) = (at % self.width(), at / self.width());
        let alpha = self.pixels[at][3];
        if y / usize::from(self.cell) == usize::from(GHOST) {
            alpha >= GHOST_SHOWN && (x + y) % 2 == 0
        } else {
            alpha >= SHOWN
        }
    }

    /// I colori dei pixel che si disegnano, sagome escluse: da qui si rifiniscono i colori dei
    /// fiori della tavolozza fissa.
    #[must_use]
    pub fn samples(&self) -> Vec<Lab> {
        let ghosts = usize::from(GHOST * self.cell) * self.width();
        (0..ghosts).filter(|&at| self.shown(at)).map(|at| Self::colour(self.pixels[at])).collect()
    }

    /// La tavola sulla tavolozza `fixed`: ogni pixel che si disegna prende il colore più vicino
    /// tra quelli che l'arte può usare; poi i fiori, sagome escluse, prendono il contorno `outline`.
    #[must_use]
    pub fn sheet(&self, fixed: &[Rgb], outline: Outline) -> Sheet {
        let usable: Vec<(u8, Lab)> = (0_u8..=255)
            .zip(fixed)
            .filter(|(index, _)| drawable(*index))
            .map(|(index, colour)| (index, lab(*colour)))
            .collect();
        let colours: Vec<Lab> = usable.iter().map(|(_, colour)| *colour).collect();
        let mut sheet = Sheet::new((self.cell, self.cell), (SLOTS, FRAMES));
        for (at, pixel) in self.pixels.iter().enumerate() {
            if self.shown(at) {
                sheet.pixels[at] = usable[nearest(&colours, Self::colour(*pixel))].0;
                sheet.mask[at] = true;
            }
        }
        self.outline(&mut sheet, fixed, outline);
        sheet
    }

    /// Il contorno: ogni pixel vuoto accanto a un pixel del fiore, in orizzontale o in verticale e
    /// nella stessa cella, prende il tono più scuro della famiglia del posto. Sul lato in ombra,
    /// solo se il fiore gli sta a sinistra o sopra.
    fn outline(&self, sheet: &mut Sheet, fixed: &[Rgb], kind: Outline) {
        let sides: &[(isize, isize)] = match kind {
            Outline::Full => &[(1, 0), (-1, 0), (0, 1), (0, -1)],
            Outline::Shaded => &[(-1, 0), (0, -1)],
            Outline::None => &[],
        };
        let (width, cell) = (self.width(), usize::from(self.cell));
        let colours: Vec<u8> = (0..usize::from(SLOTS)).map(|slot| outline(fixed, slot)).collect();
        let filled = sheet.mask.clone();
        let flowers = usize::from(GHOST) * cell * width;
        for at in (0..flowers).filter(|&at| !filled[at]) {
            let (x, y) = (at % width, at / width);
            let (left, top) = (x / cell * cell, y / cell * cell);
            let inside = |(nx, ny): (usize, usize)| {
                (left..left + cell).contains(&nx) && (top..top + cell).contains(&ny)
            };
            let near = sides
                .iter()
                .map(|&(dx, dy)| (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy)))
                .any(|(nx, ny)| inside((nx, ny)) && filled[ny * width + nx]);
            if near {
                sheet.pixels[at] = colours[x / cell];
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
    use crate::amiga::palette::{BLACK, PAPER, first_dress, flower_seeds};

    fn fixed(flowers: &[Lab]) -> Vec<Rgb> {
        crate::amiga::palette::fixed(flowers, &first_dress())
    }

    /// Un modello con tessere di `tile` pixel: in ogni tessera, un quadrato pieno al centro di
    /// metà lato, del colore dato, e il resto trasparente.
    fn master(tile: u32, colour: [u8; 3]) -> RgbaImage {
        RgbaImage::from_fn(tile * 6, tile * 7, |x, y| {
            let (u, v) = (x % tile, y % tile);
            let inside = (tile / 4..tile * 3 / 4).contains(&u) && (tile / 4..tile * 3 / 4).contains(&v);
            if inside { image::Rgba([colour[0], colour[1], colour[2], 255]) } else { image::Rgba([0; 4]) }
        })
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
    fn covered_pixels_take_the_nearest_fixed_colour_and_the_rest_stay_transparent() {
        let fixed = fixed(&flower_seeds());
        let shrunk = shrink(&master(8, [242, 235, 217]), 4).unwrap();
        let sheet = shrunk.sheet(&fixed, Outline::Full);
        assert_eq!((sheet.cell, sheet.grid), ((4, 4), (6, 7)));
        let width = 24;
        // La prima cella: pieno al centro, vuoto ai bordi.
        assert!(sheet.mask[width + 1] && sheet.mask[2 * width + 2]);
        assert!(!sheet.mask[0] && !sheet.mask[3]);
        assert_eq!(sheet.pixels[width + 1], PAPER);
        assert_eq!(sheet.pixels[0], BLACK);
    }

    #[test]
    fn every_flower_but_the_silhouette_is_outlined_inside_its_cell_in_the_darkest_tone_of_its_family() {
        let fixed = fixed(&flower_seeds());
        // Un quadrato pieno che arriva al bordo destro e a quello di sotto della cella.
        let master = RgbaImage::from_fn(48, 56, |x, y| {
            if x % 8 >= 4 && y % 8 >= 4 { image::Rgba([242, 235, 217, 255]) } else { image::Rgba([0; 4]) }
        });
        let sheet = shrink(&master, 4).unwrap().sheet(&fixed, Outline::Full);
        let width = 24;
        let blue = outline(&fixed, 1);
        // La seconda cella della prima riga: il fiore è il quadrato in basso a destra.
        assert_eq!((sheet.pixels[width + 6], sheet.mask[width + 6]), (blue, true), "sopra il fiore");
        assert_eq!((sheet.pixels[2 * width + 5], sheet.mask[2 * width + 5]), (blue, true), "a sinistra");
        assert!(!sheet.mask[width + 5], "in diagonale no");
        assert_eq!(sheet.pixels[2 * width + 6], PAPER, "il fiore resta com'è");
        assert!(!sheet.mask[3 * width + 8], "il fiore della cella accanto non dà contorno a questa");
        let ghost = 6 * 4 * width;
        assert!(!sheet.mask[ghost + width + 6] && !sheet.mask[ghost + 2 * width + 5], "la sagoma no");
    }

    #[test]
    fn the_shaded_outline_falls_right_and_below_and_none_leaves_the_flower_bare() {
        let fixed = fixed(&flower_seeds());
        // Un quadrato pieno di 2 × 2 al centro di ogni cella da 4.
        let shrunk = shrink(&master(8, [242, 235, 217]), 4).unwrap();
        let width = 24;
        let shaded = shrunk.sheet(&fixed, Outline::Shaded);
        assert!(shaded.mask[width + 3] && shaded.mask[3 * width + 1], "a destra e sotto");
        assert!(!shaded.mask[width] && !shaded.mask[1], "non a sinistra né sopra");
        let bare = shrunk.sheet(&fixed, Outline::None);
        assert!(!bare.mask[width + 3] && !bare.mask[width]);
        assert!(bare.mask[width + 1]);
        assert_eq!(Outline::ALL.map(Outline::name), ["full", "shaded", "none"]);
        assert_eq!(Outline::CHOSEN, Outline::Shaded);
    }

    #[test]
    fn the_landing_silhouette_is_drawn_as_a_checkerboard() {
        let fixed = fixed(&flower_seeds());
        let shrunk = shrink(&master(8, [242, 235, 217]), 4).unwrap();
        let sheet = shrunk.sheet(&fixed, Outline::Full);
        let width = 24;
        let ghost = 6 * 4 * width;
        assert!(sheet.mask[ghost + width + 1], "(1, 25): la somma è pari");
        assert!(!sheet.mask[ghost + width + 2], "(2, 25): la somma è dispari");
    }

    #[test]
    fn the_samples_leave_out_silhouettes_and_uncovered_pixels() {
        let shrunk = shrink(&master(8, [200, 30, 30]), 4).unwrap();
        let samples = shrunk.samples();
        assert_eq!(samples.len(), 6 * 6 * 4, "quattro pixel per cella, sei posti, sei fotogrammi");
        assert!(samples.iter().all(|colour| (colour[0] - lab([200, 30, 30])[0]).abs() < 1e-3));
    }

    #[test]
    fn a_premultiplied_pixel_is_painted_over_its_background() {
        assert_eq!(over([0.0, 0.0, 0.0, 0.0], [10, 20, 30]), [10, 20, 30]);
        assert_eq!(over([1.0, 1.0, 1.0, 1.0], [10, 20, 30]), [255, 255, 255]);
    }
}
