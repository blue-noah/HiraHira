//! Le anteprime degli asset dell'Amiga, ingrandite senza sfumare (vicino più prossimo):
//!
//! - `<dipinto>-confronto.png`: sopra il dipinto originale, sotto lo schermo a 256 colori, 3×;
//! - `<dipinto>-4x3.png`: lo schermo come appare su un monitor PAL 4:3, con i pixel larghi 16/15;
//! - `retinatura-<dipinto>.png`: un dettaglio 4×, senza retinatura, Floyd–Steinberg a 0,5, 0,75 e
//!   1, Bayer a 0,5 e 1, da sinistra a destra e dall'alto;
//! - `composizione-<dipinto>.png`, 3×, e `composizione-<dipinto>-4x3.png`, corretta per il monitor:
//!   lo schermo di gioco con il campo pieno per metà, le anteprime nelle nicchie dell'ema e il
//!   punteggio. Il mediterraneo, che non ha ancora fiori suoi, ha quelli della primavera
//!   giapponese;
//! - `contorni-<dipinto>.png` e `-4x3.png`: la stessa composizione con il contorno pieno, solo sul
//!   lato in ombra e senza, da sinistra; `contorni-<dipinto>-dettaglio.png`: il campo, 4×;
//! - `contorno-<tipo>/blossoms-<stagione>.planes` e `.iff`: le tavole con ogni contorno, da mettere
//!   al posto di quelle di `assets/build/amiga` per provarle nel gioco;
//! - `fiori-<stagione>.png`: le tavole dei fiori sulla carta e sul dipinto, 4×;
//! - `fiori-<stagione>-prima-dopo.png`, se si danno gli asset di prima: a sinistra le tavole di
//!   prima, a destra quelle di adesso, sopra sulla carta e sotto sul dipinto, 4×;
//! - `font-<misura>.png`, `cifre.png` e `testo.png`: le tavole del font e delle cifre e qualche
//!   riga del menu, 3×.
//!
//! `cargo run --release -p hirahira_assets --example amiga_preview -- <art> <asset amiga> <uscita>
//! [asset di prima]`

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    reason = "coordinate di anteprime piccole"
)]

use std::path::{Path, PathBuf};

use hirahira_assets::amiga::blossoms::Outline;
use hirahira_assets::amiga::colour::Rgb;
use hirahira_assets::amiga::dither::Dither;
use hirahira_assets::amiga::ilbm::{self, Picture};
use hirahira_assets::amiga::layout::{CELL, FIELD, PREVIEWS, SCORE};
use hirahira_assets::amiga::palette::{self, PAPER};
use hirahira_assets::amiga::{backdrop, font, seasons};
use image::RgbImage;
use image::imageops::{self, FilterType};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let arguments: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let (art, assets, out, before) = match arguments.as_slice() {
        [art, assets, out] => (art, assets, out, None),
        [art, assets, out, before] => (art, assets, out, Some(before)),
        _ => return Err("uso: amiga_preview <art> <asset amiga> <uscita> [asset di prima]".into()),
    };
    std::fs::create_dir_all(out)?;
    let paintings = hirahira_assets::amiga::paintings(art)?;
    for path in &paintings {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let original = image::open(path)?.into_rgb8();
        let screen = read(&assets.join(format!("{name}.iff")))?;
        let small = imageops::resize(&original, 960, 540, FilterType::Lanczos3);
        let shown = nearest(&rgb(&screen), 3);
        let mut both = RgbImage::from_pixel(960, 540 + 768 + 8, image::Rgb([255, 255, 255]));
        imageops::replace(&mut both, &small, 0, 0);
        imageops::replace(&mut both, &shown, 0, 548);
        save(&both, &out.join(format!("{name}-confronto.png")))?;
        save(&aspect(&rgb(&screen)), &out.join(format!("{name}-4x3.png")))?;
        dithering(&original, &name, out)?;
    }
    let digits = read(&assets.join("digits.iff"))?;
    let masters = hirahira_assets::amiga::blossom_masters(art)?;
    let fixed = palette::fixed(&hirahira_assets::amiga::flower_colours(&masters), &palette::first_dress());
    for outline in Outline::ALL {
        let folder = out.join(format!("contorno-{}", outline.name()));
        std::fs::create_dir_all(&folder)?;
        for (season, cells) in &masters {
            let sheet = cells.sheet(&fixed, outline);
            std::fs::write(folder.join(format!("blossoms-{season}.planes")), sheet.encode())?;
            std::fs::write(
                folder.join(format!("blossoms-{season}.iff")),
                ilbm::encode(&sheet.picture(&fixed)),
            )?;
        }
    }
    for path in &paintings {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let season = seasons().iter().position(|season| name.ends_with(season.as_str())).unwrap_or(0);
        let screen = read(&assets.join(format!("{name}.iff")))?;
        let blossoms = read(&assets.join(format!("blossoms-{}.iff", seasons()[season])))?;
        let picture = compose(&screen, &blossoms, &digits);
        save(&nearest(&rgb(&picture), 3), &out.join(format!("composizione-{name}.png")))?;
        save(&aspect(&rgb(&picture)), &out.join(format!("composizione-{name}-4x3.png")))?;
        let variants: Vec<RgbImage> = Outline::ALL
            .iter()
            .map(|outline| {
                let folder = out.join(format!("contorno-{}", outline.name()));
                let blossoms = read(&folder.join(format!("blossoms-{}.iff", seasons()[season])))?;
                Ok(rgb(&compose(&screen, &blossoms, &digits)))
            })
            .collect::<Result<_>>()?;
        save(&nearest(&side_by_side(&variants, 8), 2), &out.join(format!("contorni-{name}.png")))?;
        let tall: Vec<RgbImage> = variants.iter().map(aspect).collect();
        save(&side_by_side(&tall, 16), &out.join(format!("contorni-{name}-4x3.png")))?;
        let fields: Vec<RgbImage> = variants
            .iter()
            .map(|variant| {
                let (x, y) = (FIELD.x as u32 - 8, FIELD.y as u32 + 100);
                imageops::crop_imm(variant, x, y, FIELD.width as u32 + 16, 140).to_image()
            })
            .collect();
        save(&nearest(&side_by_side(&fields, 4), 4), &out.join(format!("contorni-{name}-dettaglio.png")))?;
    }
    for season in seasons() {
        let screen = read(&assets.join(format!("garden-{season}.iff")))?;
        let after = read(&assets.join(format!("blossoms-{season}.iff")))?;
        save(&nearest(&sheets(&[&after], &screen), 4), &out.join(format!("fiori-{season}.png")))?;
        if let Some(before) = before {
            let earlier = read(&before.join(format!("blossoms-{season}.iff")))?;
            let both = sheets(&[&earlier, &after], &screen);
            save(&nearest(&both, 4), &out.join(format!("fiori-{season}-prima-dopo.png")))?;
        }
    }
    save(&nearest(&flatten(&digits, digits.colours[usize::from(PAPER)]), 4), &out.join("cifre.png"))?;
    let mut lines = RgbImage::from_pixel(320, 120, image::Rgb([0, 0, 0]));
    for size in hirahira_assets::amiga::FONT_SIZES {
        let sheet = read(&assets.join(format!("font-{size}.iff")))?;
        let paper = sheet.colours[usize::from(PAPER)];
        save(&nearest(&flatten(&sheet, paper), 3), &out.join(format!("font-{size}.png")))?;
        let metrics = font::metrics(&std::fs::read_to_string(art.join(format!("amiga/font-{size}.txt")))?)?;
        let top = if size == 12 { 4 } else { 50 };
        for (row, text) in
            ["Play  Blossoms  Pace  Ambience", "Spring 2026 - Japan: 12,480"].iter().enumerate()
        {
            let row = i64::try_from(row)?;
            fill(&mut lines, (0, top + row * i64::from(size + 4)), (320, i64::from(size + 4)), paper);
            write(&mut lines, &sheet, &metrics, text, (4, top + row * i64::from(size + 4)));
        }
    }
    save(&nearest(&lines, 3), &out.join("testo.png"))?;
    Ok(())
}

fn read(path: &Path) -> Result<Picture> {
    Ok(ilbm::decode(&std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?)?)
}

/// I colori dei pixel di un'immagine indicizzata.
fn rgb(picture: &Picture) -> RgbImage {
    let (width, height) = (u32::from(picture.width), u32::from(picture.height));
    RgbImage::from_fn(width, height, |x, y| {
        image::Rgb(picture.colours[usize::from(picture.pixels[(y * width + x) as usize])])
    })
}

/// Una tavola sopra un colore pieno.
fn flatten(picture: &Picture, under: Rgb) -> RgbImage {
    let mut image =
        RgbImage::from_pixel(u32::from(picture.width), u32::from(picture.height), image::Rgb(under));
    overlay(&mut image, picture, 0, 0);
    image
}

/// Copia i pixel non trasparenti di una tavola.
fn overlay(image: &mut RgbImage, picture: &Picture, left: i64, top: i64) {
    blit(image, picture, (0, 0), (picture.width.into(), picture.height.into()), (left, top));
}

/// Copia un rettangolo di una tavola, saltando i pixel trasparenti.
fn blit(
    image: &mut RgbImage,
    picture: &Picture,
    (sx, sy): (u32, u32),
    (width, height): (u32, u32),
    (left, top): (i64, i64),
) {
    for y in 0..height {
        for x in 0..width {
            let pixel = picture.pixels[((sy + y) * u32::from(picture.width) + sx + x) as usize];
            let (tx, ty) = (left + i64::from(x), top + i64::from(y));
            if pixel != 0
                && tx >= 0
                && ty >= 0
                && tx < i64::from(image.width())
                && ty < i64::from(image.height())
            {
                image.put_pixel(tx as u32, ty as u32, image::Rgb(picture.colours[usize::from(pixel)]));
            }
        }
    }
}

fn fill(image: &mut RgbImage, (left, top): (i64, i64), (width, height): (i64, i64), colour: Rgb) {
    for y in top.max(0)..(top + height).min(i64::from(image.height())) {
        for x in left.max(0)..(left + width).min(i64::from(image.width())) {
            image.put_pixel(x as u32, y as u32, image::Rgb(colour));
        }
    }
}

/// Scrive una riga con la tavola del font: `at` è la penna in alto a sinistra della riga.
fn write(
    image: &mut RgbImage,
    sheet: &Picture,
    metrics: &font::Metrics,
    text: &str,
    (left, top): (i64, i64),
) {
    let (cell_width, cell_height) = (u32::from(sheet.width) / 16, u32::from(sheet.height) / 6);
    let mut pen = left as f32;
    for character in text.bytes() {
        let index = u32::from(character - 0x20);
        let corner = ((index % 16) * cell_width, (index / 16) * cell_height);
        let x = pen.round() as i64 - i64::from(metrics.origin);
        blit(image, sheet, corner, (cell_width, cell_height), (x, top));
        pen += metrics.advances[index as usize];
    }
}

/// Ingrandisce di `factor` volte, ogni pixel un quadrato.
fn nearest(image: &RgbImage, factor: u32) -> RgbImage {
    imageops::resize(image, image.width() * factor, image.height() * factor, FilterType::Nearest)
}

/// Lo schermo come lo mostra un monitor PAL 4:3: 3× in altezza, 3,2× in larghezza.
fn aspect(image: &RgbImage) -> RgbImage {
    let tall = nearest(image, 3);
    imageops::resize(&tall, image.width() * 16 / 5, image.height() * 3, FilterType::Triangle)
}

/// Le immagini una accanto all'altra, separate da `gap` pixel bianchi.
fn side_by_side(images: &[RgbImage], gap: u32) -> RgbImage {
    let width = images.iter().map(RgbImage::width).sum::<u32>() + gap * (images.len() as u32 - 1);
    let height = images.iter().map(RgbImage::height).max().unwrap_or(1);
    let mut all = RgbImage::from_pixel(width, height, image::Rgb([255, 255, 255]));
    let mut left = 0;
    for image in images {
        imageops::replace(&mut all, image, i64::from(left), 0);
        left += image.width() + gap;
    }
    all
}

/// Un dettaglio del dipinto con ogni retinatura, 4×.
fn dithering(original: &RgbImage, name: &str, out: &Path) -> Result<()> {
    let linear = backdrop::reduce(original, 0.0);
    let variants = [
        Dither::None,
        Dither::Diffusion(0.5),
        Dither::Diffusion(0.75),
        Dither::Diffusion(1.0),
        Dither::Ordered(0.5),
        Dither::Ordered(1.0),
    ];
    let (detail_width, detail_height) = (120, 80);
    let mut grid =
        RgbImage::from_pixel(detail_width * 3 + 8, detail_height * 4 + 12, image::Rgb([255, 255, 255]));
    for (at, dither) in (0_u32..).zip(variants) {
        let indexed = backdrop::index(&linear, 320, &[], palette::PAINTING, dither);
        let image = RgbImage::from_fn(320, 256, |x, y| {
            image::Rgb(indexed.colours[usize::from(indexed.pixels[(y * 320 + x) as usize])])
        });
        for (part, (left, top)) in [(20, 80), (130, 20)].into_iter().enumerate() {
            let detail = imageops::crop_imm(&image, left, top, detail_width, detail_height).to_image();
            let row = at / 3 + 2 * u32::try_from(part)?;
            imageops::replace(
                &mut grid,
                &detail,
                i64::from((at % 3) * (detail_width + 4)),
                i64::from(row * (detail_height + 4)),
            );
        }
    }
    save(&nearest(&grid, 4), &out.join(format!("retinatura-{name}.png")))
}

/// Le tavole dei fiori una accanto all'altra, sopra sulla carta e sotto su un pezzo del dipinto.
fn sheets(tables: &[&Picture], screen: &Picture) -> RgbImage {
    let (width, height) = (u32::from(tables[0].width), u32::from(tables[0].height));
    let count = u32::try_from(tables.len()).unwrap_or(1);
    let gap = 4;
    let mut image =
        RgbImage::from_pixel(count * (width + gap) - gap, 2 * height + gap, image::Rgb([0, 0, 0]));
    let painting = imageops::crop_imm(&rgb(screen), FIELD.x as u32, 60, width, height).to_image();
    for (column, table) in (0_u32..).zip(tables) {
        let left = i64::from(column * (width + gap));
        imageops::replace(&mut image, &flatten(table, table.colours[usize::from(PAPER)]), left, 0);
        let mut on_painting = painting.clone();
        overlay(&mut on_painting, table, 0, 0);
        imageops::replace(&mut image, &on_painting, left, i64::from(height + gap));
    }
    image
}

/// Lo schermo di gioco simulato: il dipinto con kakejiku ed ema, qualche fiore nel campo, le
/// anteprime nelle nicchie e il punteggio sulla carta.
fn compose(screen: &Picture, blossoms: &Picture, digits: &Picture) -> Picture {
    let mut picture = screen.clone();
    let width = usize::from(picture.width);
    let cell = usize::try_from(CELL).unwrap_or(20);
    let mut sprite = |slot: usize, frame: usize, x: usize, y: usize| {
        for dy in 0..cell {
            for dx in 0..cell {
                let source =
                    blossoms.pixels[(frame * cell + dy) * usize::from(blossoms.width) + slot * cell + dx];
                if source != 0 {
                    picture.pixels[(y + dy) * width + x + dx] = source;
                }
            }
        }
    };
    // Le prossime coppie nelle nicchie: una aperta, una in bocciolo.
    let [(first_x, first_y), (second_x, second_y)] = PREVIEWS.map(|(x, y)| (x as usize, y as usize));
    sprite(1, 0, first_x, first_y);
    sprite(0, 0, first_x, first_y + cell);
    sprite(5, 3, second_x, second_y);
    sprite(4, 3, second_x, second_y + cell);
    // Il campo pieno per metà, con tutti i posti, una coppia che cade girando e due sagome.
    let (left, top) = (FIELD.x as usize, FIELD.y as usize);
    let bottom = FIELD.bottom() as usize;
    let heights = [5, 3, 4, 2, 4, 5];
    let mut state = 2026_u32;
    for (column, height) in heights.iter().enumerate() {
        for row in 0..*height {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let slot = (state >> 16) as usize % 6;
            sprite(slot, 0, left + column * cell, bottom - (row + 1) * cell);
        }
    }
    sprite(4, 4, left + 2 * cell, top + 2 * cell);
    sprite(2, 5, left + 3 * cell, top + 2 * cell);
    sprite(3, 6, left + 3 * cell, bottom - 3 * cell);
    sprite(5, 6, left + 3 * cell, bottom - 4 * cell);
    // Il punteggio a pennello, centrato sulla carta.
    let digit = usize::from(digits.width) / 10;
    let advance =
        hirahira_assets::amiga::digits::advance(hirahira_assets::amiga::layout::DIGIT_HEIGHT as u16);
    let text = b"12480";
    let total = advance * (text.len() - 1) as f32 + 8.5;
    let mut pen = f32::from(SCORE.0) - total / 2.0;
    for character in text {
        let index = usize::from(character - b'0');
        let x0 = pen.round() as usize - 2;
        let y0 = SCORE.1 as usize - 2;
        for dy in 0..usize::from(digits.height) {
            for dx in 0..digit {
                let source = digits.pixels[dy * usize::from(digits.width) + index * digit + dx];
                if source != 0 {
                    picture.pixels[(y0 + dy) * width + x0 + dx] = source;
                }
            }
        }
        pen += advance;
    }
    picture
}

fn save(image: &RgbImage, path: &Path) -> Result<()> {
    image.save(path)?;
    println!("{}", path.display());
    Ok(())
}
