//! I dipinti sullo schermo dell'Amiga: a tutta altezza, con il velo sotto il campo e la montatura
//! del campo e dell'ema già dipinti sopra.
//!
//! Lo schermo PAL lowres è 320 × 256 e riempie un 4:3: un pixel è largo 16/15 della sua altezza.
//! Un dipinto si taglia al 4:3 dello schermo ([`crop`]): un 16:9 perde un ottavo per lato, uno già
//! in 4:3 resta intero. Il taglio sta al centro, o spostato verso un lato per i dipinti che lo
//! chiedono. Poi si riduce a 320 × 256 in luce lineare con Lanczos: lo stiramento in orizzontale
//! tiene già conto dei pixel larghi.
//!
//! Prima di ridurre i colori, il dipinto riceve ciò che il gioco desktop gli mette sopra e che qui
//! non costa niente se è già nei pixel:
//!
//! - **il velo del campo** ([`veil`]), come `veil` di `mount.wgsl`: il colore del velo della stagione
//!   steso sopra, più denso negli angoli e lungo gli orli, che scurisce il giardino e ne spegne i
//!   colori, così i fiori si staccano;
//! - **l'ombra portata** di kakejiku ed ema ([`Mount::shadow`]).
//!
//! I 160 colori del dipinto si scelgono solo sui pixel che si vedono, fuori dalla montatura, e
//! comprendono quelli velati. Infine la montatura si dipinge sopra con i colori fissi.

use image::imageops::{self, FilterType};
use image::{Rgb32FImage, RgbImage};

use super::colour::{Lab, Rgb, from_linear, oklab, rgb_of, to_linear};
use super::dither::{Dither, remap};
use super::ilbm::{PAL_LORES, Picture};
use super::layout::{CELL, FIELD, SCREEN_HEIGHT as HEIGHT, SCREEN_WIDTH as WIDTH};
use super::mount::{Mount, mount};
use super::palette::{PAINTING, PAINTING_START};
use super::quantize::palette;

/// La larghezza dello schermo.
pub const SCREEN_WIDTH: u16 = WIDTH.cast_unsigned();
/// L'altezza dello schermo PAL.
pub const SCREEN_HEIGHT: u16 = HEIGHT.cast_unsigned();
/// Quanto è largo un pixel PAL lowres rispetto alla sua altezza: (4/3) / (320/256).
pub const PIXEL_ASPECT: f32 = 16.0 / 15.0;
/// I giri di k-means dopo il median cut.
pub const ROUNDS: usize = 12;
/// La retinatura dei dipinti: Floyd–Steinberg a metà forza.
pub const DITHER: Dither = Dither::Diffusion(0.5);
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

/// Il dipinto tagliato e ridotto allo schermo, in luce lineare, con Lanczos.
#[must_use]
pub fn reduce(image: &RgbImage, shift: f32) -> Vec<[f32; 3]> {
    let (x, y, width, height) = crop(image.width(), image.height(), shift);
    let cut = imageops::crop_imm(image, x, y, width, height).to_image();
    let linear = Rgb32FImage::from_fn(width, height, |x, y| {
        image::Rgb(cut.get_pixel(x, y).0.map(|channel| to_linear(f32::from(channel) / 255.0)))
    });
    let reduced =
        imageops::resize(&linear, u32::from(SCREEN_WIDTH), u32::from(SCREEN_HEIGHT), FilterType::Lanczos3);
    reduced.pixels().map(|pixel| pixel.0.map(|channel| channel.clamp(0.0, 1.0))).collect()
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
    let rim = 1.0 - smoothstep(0.0, 0.35 * f32::from(CELL), depth);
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

/// Un dipinto ridotto a colori indicizzati: i colori in ordine di luminosità e gli indici dei
/// pixel, da 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Indexed {
    /// I colori, al più [`PAINTING`].
    pub colours: Vec<Rgb>,
    /// L'indice di ogni pixel nei colori.
    pub pixels: Vec<u8>,
}

/// Il dipinto `linear`, largo `width`, in al più `count` colori scelti sui pixel `shown`, con la
/// retinatura `dither`.
#[must_use]
pub fn index(linear: &[[f32; 3]], width: usize, shown: &[bool], count: usize, dither: Dither) -> Indexed {
    let colours: Vec<Lab> = linear.iter().map(|pixel| oklab(*pixel)).collect();
    let seen: Vec<Lab> = colours
        .iter()
        .zip(shown.iter().chain(core::iter::repeat(&true)))
        .filter(|(_, shown)| **shown)
        .map(|(colour, _)| *colour)
        .collect();
    let chosen = palette(&seen, count, ROUNDS);
    let pixels = remap(&colours, width, &chosen, dither);
    Indexed { colours: chosen.iter().map(|colour| rgb_of(*colour)).collect(), pixels }
}

/// Lo schermo del dipinto: i colori `fixed` e quelli del dipinto da [`PAINTING_START`], il
/// dipinto e sopra la montatura.
#[must_use]
pub fn screen(fixed: &[Rgb], painting: &Indexed, mount: &Mount) -> Picture {
    let mut colours = fixed.to_vec();
    colours.resize(usize::from(PAINTING_START), [0; 3]);
    colours.extend(&painting.colours);
    colours.resize(usize::from(PAINTING_START) + PAINTING, [0; 3]);
    // I colori del gioco e il banco degli sprite restano neri: li riempie il gioco.
    colours.resize(256, [0; 3]);
    let pixels = painting
        .pixels
        .iter()
        .zip(&mount.pixels)
        .map(|(&pixel, &covered)| covered.unwrap_or(PAINTING_START + pixel))
        .collect();
    Picture {
        width: SCREEN_WIDTH,
        height: SCREEN_HEIGHT,
        depth: 8,
        colours,
        pixels,
        transparent: None,
        mode: PAL_LORES,
    }
}

/// Il dipinto pronto per lo schermo: tagliato con lo spostamento `shift`, ridotto, velato con il
/// colore `tint`, a [`PAINTING`] colori, con la montatura.
#[must_use]
pub fn backdrop(image: &RgbImage, shift: f32, fixed: &[Rgb], tint: Rgb, dither: Dither) -> Picture {
    let mount = mount();
    let linear = shade(&reduce(image, shift), &mount, tint);
    let shown: Vec<bool> = mount.pixels.iter().map(Option::is_none).collect();
    screen(fixed, &index(&linear, usize::from(SCREEN_WIDTH), &shown, PAINTING, dither), &mount)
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
    use crate::amiga::colour::{lab, rgb};
    use crate::amiga::ilbm::{decode, encode};
    use crate::amiga::layout::{EMA, SILK};
    use crate::amiga::palette::{GOLD, SPARE_BANK};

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
        assert_eq!(reduced.len(), 320 * 256);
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
        let shaded = shade(&vec![red; 320 * 256], &mount, [38, 25, 25]);
        let at =
            |x: i16, y: i16| oklab(shaded[usize::try_from(y).unwrap() * 320 + usize::try_from(x).unwrap()]);
        let (open, veiled) = (oklab(red), at(FIELD.x + 60, FIELD.y + 120));
        assert!(veiled[0] < open[0] - 0.08, "più scuro: {veiled:?}");
        let chroma = |colour: Lab| colour[1].hypot(colour[2]);
        assert!(chroma(veiled) < chroma(open) * 0.8, "più spento");
        assert!(at(SILK.right(), 100)[0] < open[0] - 0.05, "l'ombra della seta");
        let far = at(10, 100);
        assert!((0..3).all(|axis| (far[axis] - open[axis]).abs() < 1e-4), "lontano, niente");
    }

    #[test]
    fn a_painting_fills_the_screen_under_its_mount_with_its_colours_after_the_fixed_ones() {
        let image = RgbImage::from_fn(160, 90, |x, _| {
            if x < 80 { image::Rgb([30, 60, 90]) } else { image::Rgb([220, 200, 160]) }
        });
        let fixed = vec![[1, 2, 3]; 64];
        let picture = backdrop(&image, 0.0, &fixed, [40, 30, 30], DITHER);
        assert_eq!((picture.width, picture.height, picture.depth), (320, 256, 8));
        assert_eq!(picture.colours.len(), 256);
        assert_eq!(picture.colours[0], [1, 2, 3]);
        assert!(picture.colours[usize::from(SPARE_BANK)..].iter().all(|colour| *colour == [0; 3]));
        assert!(
            picture.pixels.iter().all(|&pixel| pixel < SPARE_BANK),
            "gli ultimi 32 colori sono del gioco"
        );
        let pixel = |x: usize, y: usize| picture.pixels[y * 320 + x];
        assert!(pixel(0, 0) >= PAINTING_START && pixel(319, 255) >= PAINTING_START, "niente bande");
        assert_eq!(pixel(usize::try_from(FIELD.x - 1).unwrap(), 100), GOLD);
        let ema = pixel(usize::try_from(EMA.x + 30).unwrap(), usize::try_from(EMA.y + 60).unwrap());
        assert!(ema < PAINTING_START, "l'ema è dei colori fissi");
        let dark = usize::from(pixel(10, 120));
        let light = usize::from(pixel(300, 120));
        assert_eq!(picture.colours[dark], [30, 60, 90]);
        assert_eq!(picture.colours[light], [220, 200, 160]);
        assert!(dark < light, "i colori del dipinto vanno dal più scuro");
        let veiled = usize::from(pixel(usize::try_from(FIELD.x + 60).unwrap(), 120));
        assert!(lab(picture.colours[veiled])[0] < lab([220, 200, 160])[0], "il velo ha i suoi colori");
        assert_eq!(decode(&encode(&picture)), Ok(picture));
    }

    #[test]
    fn the_colours_are_chosen_only_where_the_painting_shows() {
        let linear = vec![[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.2, 0.2, 0.2]];
        let indexed = index(&linear, 3, &[true, false, true], 4, Dither::None);
        assert_eq!(indexed.colours.len(), 2, "il bianco coperto non conta");
        assert_eq!(indexed.pixels, [0, 1, 1]);
        let short = index(&linear, 3, &[], 4, Dither::None);
        assert_eq!(short.colours.len(), 3, "senza maschera si vedono tutti");
    }

    #[test]
    fn fewer_fixed_or_painting_colours_are_padded_with_black() {
        let painting = Indexed { colours: vec![[9, 9, 9]], pixels: vec![0; 320 * 256] };
        let picture = screen(&[[1, 1, 1]], &painting, &mount());
        assert_eq!(picture.colours.len(), 256);
        assert_eq!(picture.colours[1], [0, 0, 0]);
        assert_eq!(picture.colours[64], [9, 9, 9]);
        assert_eq!(picture.colours[255], [0, 0, 0]);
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
