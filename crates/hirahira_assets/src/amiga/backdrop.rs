//! I dipinti sullo schermo dell'Amiga: a tutta altezza, con il velo sotto il campo e la montatura
//! del campo e dell'ema già dipinti sopra.
//!
//! Lo schermo PAL hires interlacciato è 640 × 512 e riempie un 4:3: un pixel è largo 16/15 della
//! sua altezza. Un dipinto si taglia al 4:3 dello schermo ([`crop`]): un 16:9 perde un ottavo per
//! lato, uno già in 4:3 resta intero. Il taglio sta al centro, o spostato verso un lato per i
//! dipinti che lo chiedono. Poi si riduce a 640 × 512 in luce lineare con Lanczos: lo stiramento
//! in orizzontale tiene già conto dei pixel larghi.
//!
//! Prima di ridurre i colori, il dipinto riceve ciò che il gioco desktop gli mette sopra e che qui
//! non costa niente se è già nei pixel:
//!
//! - **il velo del campo** ([`veil`]), come `veil` di `mount.wgsl`: il colore del velo della stagione
//!   steso sopra, più denso negli angoli e lungo gli orli, che scurisce il giardino e ne spegne i
//!   colori, così i fiori si staccano;
//! - **l'ombra portata** di kakejiku ed ema ([`Mount::shadow`]).
//!
//! Poi la montatura si mette sopra ([`targets`]), e dipinto e montatura si quantizzano insieme con
//! il copper ([`copper`](super::copper)): inchiostro e carta restano i colori fissi 0–2, il resto
//! della montatura (seta, oro, legno, lacca) prende i colori del dipinto della sua riga.

use hirahira_garden::Dress;
use image::RgbImage;

use super::colour::{Rgb, from_linear, lab, oklab, to_linear};
use super::copper::{Painting, Target, quantize};
use super::layout::{CELL_HEIGHT, FIELD, SCREEN_HEIGHT as HEIGHT, SCREEN_WIDTH as WIDTH};
use super::mount::{Mount, mount};
use super::palette::{interface, on_screen};
use super::resample::{Filter, Linear, Mapping, convolve};

/// La larghezza dello schermo.
pub const SCREEN_WIDTH: u16 = WIDTH.cast_unsigned();
/// L'altezza dello schermo PAL.
pub const SCREEN_HEIGHT: u16 = HEIGHT.cast_unsigned();
/// Quanto è largo un pixel PAL hires interlacciato rispetto alla sua altezza: (4/3) / (640/512).
pub const PIXEL_ASPECT: f32 = 16.0 / 15.0;
/// L'opacità del velo, come `VEIL_OPACITY` del renderer.
pub const VEIL_OPACITY: f32 = 0.38;

/// Il rettangolo del dipinto `width` × `height` che riempie lo schermo: x, y, larghezza, altezza.
/// Si taglia ai lati se il dipinto è più largo del 4:3 dello schermo, sopra e sotto se è più alto.
/// `shift`, da −1 a 1, sposta il taglio dal centro verso sinistra o l'alto (−1) o verso destra o
/// il basso (1).
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "misure di immagini"
)]
pub fn crop(width: u32, height: u32, shift: f32) -> (u32, u32, u32, u32) {
    let aspect = f32::from(SCREEN_WIDTH) * PIXEL_ASPECT / f32::from(SCREEN_HEIGHT);
    let (width, height) = (width.max(1), height.max(1));
    let place = |room: u32| ((room as f32 / 2.0) * (1.0 + shift.clamp(-1.0, 1.0))).round() as u32;
    let wide = (height as f32 * aspect).round() as u32;
    if wide < width {
        return (place(width - wide), 0, wide, height);
    }
    let tall = ((width as f32 / aspect).round() as u32).min(height);
    (0, place(height - tall), width, tall)
}

/// Il filtro con cui i dipinti si riducono allo schermo.
pub const FILTER: Filter = Filter::Lanczos3;

/// Il dipinto tagliato e ridotto allo schermo, in luce lineare, con il filtro [`FILTER`].
#[must_use]
pub fn reduce(image: &RgbImage, shift: f32) -> Vec<[f32; 3]> {
    reduce_with(image, shift, FILTER)
}

/// Il dipinto tagliato e ridotto allo schermo, in luce lineare, con il filtro `filter`: in
/// orizzontale e in verticale il passo è diverso, perché i pixel sono larghi 16/15.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "misure di immagini")]
pub fn reduce_with(image: &RgbImage, shift: f32, filter: Filter) -> Vec<[f32; 3]> {
    let (left, top, width, height) = crop(image.width(), image.height(), shift);
    let cut: Vec<Linear> = (top..top + height)
        .flat_map(|row| (left..left + width).map(move |column| (column, row)))
        .map(|(column, row)| {
            let [r, g, b] =
                image.get_pixel(column, row).0.map(|channel| to_linear(f32::from(channel) / 255.0));
            [r, g, b, 1.0]
        })
        .collect();
    let (screen_width, screen_height) = (usize::from(SCREEN_WIDTH), usize::from(SCREEN_HEIGHT));
    let mapping = Mapping {
        step: [width as f32 / screen_width as f32, height as f32 / screen_height as f32],
        shift: [0.0, 0.0],
    };
    // L'alfa è piena dentro il dipinto: ai bordi il filtro esce, e si divide per l'alfa.
    convolve(&cut, width as usize, (screen_width, screen_height), mapping, filter)
        .into_iter()
        .map(|[r, g, b, alpha]| [r, g, b].map(|channel| (channel / alpha.max(f32::EPSILON)).clamp(0.0, 1.0)))
        .collect()
}

/// Quanto è denso il velo nel pixel `(x, y)` del campo: come `veil` di `mount.wgsl`, più denso
/// verso gli angoli e nella fascia lungo gli orli. Zero fuori dal campo.
#[must_use]
pub fn veil(x: i16, y: i16) -> f32 {
    if !FIELD.contains(x, y) {
        return 0.0;
    }
    let half = [f32::from(FIELD.width) / 2.0, f32::from(FIELD.height) / 2.0];
    let p = [
        f32::from(x) + 0.5 - f32::from(FIELD.x) - half[0],
        f32::from(y) + 0.5 - f32::from(FIELD.y) - half[1],
    ];
    let depth = (half[0] - p[0].abs()).min(half[1] - p[1].abs());
    let corner = smoothstep(0.4, 1.45, (p[0] / half[0]).hypot(p[1] / half[1]));
    let rim = 1.0 - smoothstep(0.0, 0.35 * f32::from(CELL_HEIGHT), depth);
    VEIL_OPACITY * (0.92 + 0.3 * corner) + 0.1 * rim
}

fn smoothstep(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Stende sopra il dipinto `linear` il velo del colore `tint` e l'ombra portata della montatura,
/// in sRGB come le fusioni del renderer.
#[must_use]
pub fn shade(linear: &[[f32; 3]], mount: &Mount, tint: Rgb) -> Vec<[f32; 3]> {
    const SHADOW: [f32; 3] = [0.08, 0.06, 0.05];
    let tint = tint.map(|channel| f32::from(channel) / 255.0);
    let width = usize::from(SCREEN_WIDTH);
    linear
        .iter()
        .enumerate()
        .map(|(at, pixel)| {
            let (x, y) = (i16::try_from(at % width).unwrap_or(0), i16::try_from(at / width).unwrap_or(0));
            let veil = veil(x, y);
            let shadow = mount.shadow.get(at).copied().unwrap_or(0.0);
            core::array::from_fn(|channel| {
                let mut value = from_linear(pixel[channel]);
                value += (tint[channel] - value) * veil;
                value += (SHADOW[channel] - value) * shadow;
                to_linear(value)
            })
        })
        .collect()
}

/// Che cosa vuole ogni pixel dello schermo: il dipinto `linear` dove si vede, la montatura dove
/// copre, con i suoi colori `colours` ([`interface`]); inchiostro e carta sui colori fissi.
#[must_use]
pub fn targets(linear: &[[f32; 3]], mount: &Mount, colours: &[Rgb]) -> Vec<Target> {
    linear
        .iter()
        .zip(&mount.pixels)
        .map(|(pixel, covered)| match covered {
            None => Target::Painted(oklab(*pixel)),
            Some(index) => on_screen(*index)
                .map_or_else(|| Target::Mount(lab(colours[usize::from(*index)])), Target::Fixed),
        })
        .collect()
}

/// Il dipinto sullo schermo prima dei colori: tagliato con lo spostamento `shift`, ridotto e
/// velato con il colore del vestito `dress`, in luce lineare.
#[must_use]
pub fn screen(image: &RgbImage, shift: f32, dress: &Dress) -> Vec<[f32; 3]> {
    shade(&reduce(image, shift), &mount(), dress.veil)
}

/// Il dipinto `screen` ([`screen`]) pronto per lo schermo: con la montatura nei colori della
/// stagione del vestito `dress`, quantizzato con il copper ([`quantize`]) accanto ai colori fissi
/// `statics`.
#[must_use]
pub fn quantized(screen: &[[f32; 3]], dress: &Dress, statics: Vec<Rgb>) -> Painting {
    quantize(&targets(screen, &mount(), &interface(dress)), statics)
}

/// Il dipinto pronto per lo schermo: [`screen`] e poi [`quantized`].
#[must_use]
pub fn backdrop(image: &RgbImage, shift: f32, dress: &Dress, statics: Vec<Rgb>) -> Painting {
    quantized(&screen(image, shift, dress), dress, statics)
}

/// Gli spostamenti del taglio, da un testo con una riga `<dipinto> <spostamento>` per dipinto; le
/// righe vuote e quelle che cominciano con `#` non contano.
///
/// # Errors
///
/// Una riga non si legge, o lo spostamento non sta tra −1 e 1.
pub fn shifts(text: &str) -> Result<Vec<(String, f32)>, &'static str> {
    let mut shifts = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [name, shift] = fields.as_slice() else { return Err("riga non valida: <dipinto> <spostamento>") };
        let shift: f32 = shift.parse().map_err(|_| "spostamento non valido")?;
        if !(-1.0..=1.0).contains(&shift) {
            return Err("lo spostamento va da -1 a 1");
        }
        shifts.push(((*name).to_owned(), shift));
    }
    Ok(shifts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amiga::colour::{Lab, rgb};
    use crate::amiga::layout::{EMA, LABEL, SILK};
    use crate::amiga::palette::{PAINTING_START, STATIC, first_dress, screen_inks};

    #[test]
    fn a_wide_painting_loses_its_sides_and_a_tall_one_its_top_and_bottom() {
        assert_eq!(crop(1920, 1080, 0.0), (240, 0, 1440, 1080), "un ottavo per lato");
        assert_eq!(crop(1920, 1080, -1.0), (0, 0, 1440, 1080));
        assert_eq!(crop(1920, 1080, 1.0), (480, 0, 1440, 1080));
        assert_eq!(crop(1920, 1080, 7.0), (480, 0, 1440, 1080), "mai oltre il bordo");
        assert_eq!(crop(1024, 768, 0.5), (0, 0, 1024, 768), "un 4:3 resta intero");
        assert_eq!(crop(300, 600, 0.0), (0, 188, 300, 225));
        assert_eq!(crop(300, 600, -1.0), (0, 0, 300, 225));
        assert_eq!(crop(0, 0, 0.0), (0, 0, 1, 1));
    }

    #[test]
    fn the_reduction_fills_the_screen_and_keeps_a_flat_colour() {
        let image = RgbImage::from_pixel(64, 36, image::Rgb([200, 120, 40]));
        let reduced = reduce(&image, 0.0);
        assert_eq!(reduced.len(), 640 * 512);
        assert!(reduced.iter().all(|pixel| rgb(*pixel) == [200, 120, 40]));
    }

    #[test]
    fn the_veil_is_denser_at_the_corners_and_along_the_rim_and_absent_outside() {
        let centre = veil(FIELD.x + FIELD.width / 2, FIELD.y + FIELD.height / 2);
        assert!((centre - VEIL_OPACITY * 0.92).abs() < 0.01, "{centre}");
        let side = veil(FIELD.x + 2, FIELD.y + FIELD.height / 2);
        let corner = veil(FIELD.x, FIELD.y);
        assert!(side > centre + 0.05 && corner > side, "{side} {corner}");
        assert!(veil(FIELD.x - 1, FIELD.y).abs() < f32::EPSILON);
        assert!(veil(FIELD.x, FIELD.bottom()).abs() < f32::EPSILON);
    }

    #[test]
    fn the_veil_darkens_and_dulls_the_field_and_the_shadow_darkens_beside_the_mount() {
        let red = [0.6, 0.05, 0.05];
        let mount = mount();
        let shaded = shade(&vec![red; 640 * 512], &mount, [38, 25, 25]);
        let at =
            |x: i16, y: i16| oklab(shaded[usize::try_from(y).unwrap() * 640 + usize::try_from(x).unwrap()]);
        let (open, veiled) = (oklab(red), at(FIELD.x + 60, FIELD.y + 120));
        assert!(veiled[0] < open[0] - 0.08, "più scuro: {veiled:?}");
        let chroma = |colour: Lab| colour[1].hypot(colour[2]);
        assert!(chroma(veiled) < chroma(open) * 0.8, "più spento");
        assert!(at(SILK.right(), 100)[0] < open[0] - 0.05, "l'ombra della seta");
        let far = at(20, 100);
        assert!((0..3).all(|axis| (far[axis] - open[axis]).abs() < 1e-4), "lontano, niente");
    }

    #[test]
    fn a_painting_fills_the_screen_under_its_mount_with_the_copper_colours() {
        let image = RgbImage::from_fn(160, 90, |x, _| {
            if x < 80 { image::Rgb([30, 60, 90]) } else { image::Rgb([220, 200, 160]) }
        });
        let statics: Vec<Rgb> = screen_inks().into_iter().chain([[1, 2, 3]; STATIC - 3]).collect();
        let painting = backdrop(&image, 0.0, &first_dress(), statics);
        assert_eq!(painting.pixels.len(), 640 * 512);
        let pixel =
            |x: i16, y: i16| painting.pixels[usize::try_from(y).unwrap() * 640 + usize::try_from(x).unwrap()];
        let colour = |x: i16, y: i16| painting.colours(usize::try_from(y).unwrap())[usize::from(pixel(x, y))];
        assert!(pixel(0, 0) >= PAINTING_START && pixel(639, 511) >= PAINTING_START, "niente bande");
        assert!(pixel(FIELD.x - 1, 100) >= PAINTING_START, "l'oro è un colore del dipinto");
        assert!(pixel(EMA.x + 30, EMA.y + 60) >= PAINTING_START, "anche il legno");
        let paper = (LABEL.y + 4..LABEL.bottom() - 4)
            .flat_map(|y| (LABEL.x + 4..LABEL.right() - 4).map(move |x| (x, y)))
            .filter(|&(x, y)| pixel(x, y) == 2)
            .count();
        assert!(paper > 1000, "la carta è il colore 2: {paper}");
        let dark = colour(20, 240);
        let light = colour(620, 240);
        assert!(dark[2] < 130 && light[0] > 180, "{dark:?} {light:?}");
        let veiled = colour(FIELD.x + 120, 240);
        assert!(lab(veiled)[0] < lab([220, 200, 160])[0] - 0.05, "il velo scurisce: {veiled:?}");
    }

    #[test]
    fn the_shifts_are_read_line_by_line() {
        let text = "# commento\n\ngarden-spring -0.25\n  garden-winter 1  \n";
        assert_eq!(
            shifts(text),
            Ok(vec![("garden-spring".to_owned(), -0.25), ("garden-winter".to_owned(), 1.0)])
        );
        assert_eq!(shifts("garden"), Err("riga non valida: <dipinto> <spostamento>"));
        assert_eq!(shifts("garden x"), Err("spostamento non valido"));
        assert_eq!(shifts("garden 1.5"), Err("lo spostamento va da -1 a 1"));
    }
}
