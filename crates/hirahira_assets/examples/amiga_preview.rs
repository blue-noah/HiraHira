//! Le anteprime degli asset dell'Amiga, ingrandite senza sfumare (vicino più prossimo):
//!
//! - `<dipinto>-confronto.png`: sopra il dipinto originale, sotto lo schermo a 256 colori, 3×;
//! - `<dipinto>-4x3.png`: lo schermo come appare su un monitor PAL 4:3, con i pixel larghi 16/15;
//! - `retinatura-<dipinto>.png`: un dettaglio 4×, senza retinatura, Floyd–Steinberg a 0,5, 0,75 e
//!   1, Bayer a 0,5 e 1, da sinistra a destra e dall'alto;
//! - `composizione-<dipinto>.png`, 3×, e `composizione-<dipinto>-4x3.png`, corretta per il monitor:
//!   lo schermo di gioco con il campo di 96 × 192 alto quanto il dipinto, i bastoni del kakejiku
//!   nelle bande e l'ema appeso alla banda di sopra. Il mediterraneo, che non ha ancora fiori suoi,
//!   ha quelli della primavera giapponese;
//! - `fiori-<stagione>.png`: le tavole dei fiori sulla carta e sul dipinto, 4×;
//! - `fiori-<stagione>-prima-dopo.png`, se si danno gli asset di prima: a sinistra le tavole di
//!   prima, a destra quelle di adesso, sopra sulla carta e sotto sul dipinto, 4×;
//! - `font-<misura>.png` e `testo.png`: le tavole del font e qualche riga del menu, 3×.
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

use hirahira_assets::amiga::backdrop::{self, SCREEN_HEIGHT, SCREEN_WIDTH};
use hirahira_assets::amiga::colour::Rgb;
use hirahira_assets::amiga::dither::Dither;
use hirahira_assets::amiga::font;
use hirahira_assets::amiga::ilbm::{self, Picture};
use hirahira_assets::amiga::palette::{CORD, PAPER, SILK, WOOD};
use hirahira_assets::amiga::seasons;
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
    let digits = read(&assets.join("font-12.iff"))?;
    let metrics = font::metrics(&std::fs::read_to_string(art.join("amiga/font-12.txt"))?)?;
    for path in &paintings {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let season = seasons().iter().position(|season| name.ends_with(season.as_str())).unwrap_or(0);
        let screen = read(&assets.join(format!("{name}.iff")))?;
        let blossoms = read(&assets.join(format!("blossoms-{}.iff", seasons()[season])))?;
        let picture = compose(&screen, &blossoms, (&digits, &metrics), season);
        save(&nearest(&rgb(&picture), 3), &out.join(format!("composizione-{name}.png")))?;
        save(&aspect(&rgb(&picture)), &out.join(format!("composizione-{name}-4x3.png")))?;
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
    imageops::resize(&tall, 1024, 768, FilterType::Triangle)
}

/// Un dettaglio del dipinto con ogni retinatura, 4×.
fn dithering(original: &RgbImage, name: &str, out: &Path) -> Result<()> {
    let height = backdrop::rows(original.width(), original.height());
    let linear = backdrop::reduce(original, 320, u32::from(height));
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
        let indexed = backdrop::index(&linear, 320, 192, dither);
        let image = RgbImage::from_fn(320, u32::from(height), |x, y| {
            image::Rgb(indexed.colours[usize::from(indexed.pixels[(y * 320 + x) as usize])])
        });
        for (part, (left, top)) in [(20, 60), (130, 0)].into_iter().enumerate() {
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
    let painting = imageops::crop_imm(&rgb(screen), 100, 60, width, height).to_image();
    for (column, table) in (0_u32..).zip(tables) {
        let left = i64::from(column * (width + gap));
        imageops::replace(&mut image, &flatten(table, table.colours[usize::from(PAPER)]), left, 0);
        let mut on_painting = painting.clone();
        overlay(&mut on_painting, table, 0, 0);
        imageops::replace(&mut image, &on_painting, left, i64::from(height + gap));
    }
    image
}

/// Il lato di una cella del campo.
const CELL: usize = 16;
/// Il campo: 6 × 12 celle da 16, alto quanto il dipinto tra le bande, dalla riga 32 alla 223. È
/// centrato con il pannello come nel gioco: 10 celle in tutto, con 0,8 di spazio.
const BOARD: (usize, usize, usize, usize) = (80, 32, 6 * CELL, 12 * CELL);

/// Lo schermo di gioco simulato: il dipinto, il kakejiku con il campo e qualche fiore, l'ema.
fn compose(
    screen: &Picture,
    blossoms: &Picture,
    (digits, metrics): (&Picture, &font::Metrics),
    season: usize,
) -> Picture {
    let mut picture = screen.clone();
    let width = usize::from(SCREEN_WIDTH);
    let (left, top, board_width, board_height) = BOARD;
    let silk = SILK + u8::try_from(season).unwrap_or(0);
    let cord = CORD + u8::try_from(season).unwrap_or(0);
    let mut paint = |x0: usize, y0: usize, w: usize, h: usize, colour: u8| {
        for y in y0..(y0 + h).min(usize::from(SCREEN_HEIGHT)) {
            for x in x0..(x0 + w).min(width) {
                picture.pixels[y * width + x] = colour;
            }
        }
    };
    // Il kakejiku: la seta attorno al campo, che sopra e sotto entra nelle bande, dove stanno i
    // bastoni con le loro punte; il cordino lo appende in cima allo schermo.
    let margin = 6;
    let (silk_left, silk_width) = (left - margin, board_width + 2 * margin);
    paint(silk_left, top - 5, silk_width, 5, silk);
    paint(silk_left, top + board_height, silk_width, 5, silk);
    paint(silk_left, top, margin, board_height, silk);
    paint(left + board_width, top, margin, board_height, silk);
    let centre = left + board_width / 2;
    let reach = silk_width / 2 - 8;
    for step in 0..=reach {
        let (dx, y) = (step, 4 + step * 15 / reach);
        paint(centre - dx - 1, y, 1, 1, cord);
        paint(centre + dx, y, 1, 1, cord);
    }
    paint(centre - 1, 2, 2, 2, 11);
    paint(silk_left - 1, top - 9, silk_width + 2, 4, 7);
    paint(silk_left - 4, top - 9, 3, 4, 8);
    paint(silk_left + silk_width + 1, top - 9, 3, 4, 8);
    paint(silk_left - 1, top + board_height + 5, silk_width + 2, 5, 7);
    paint(silk_left - 5, top + board_height + 5, 4, 5, 8);
    paint(silk_left + silk_width + 1, top + board_height + 5, 4, 5, 8);
    // L'ema: appeso con il cordino alla banda di sopra; tetto, legno, due nicchie, la carta del
    // punteggio.
    let (ema_left, ema_top) = (left + board_width + 13, 12);
    let ema_width = 3 * CELL + CELL / 5;
    paint(ema_left + ema_width / 2 - 1, 0, 2, ema_top + 2, cord);
    for row in 0..CELL / 2 {
        let inset = CELL / 2 - row;
        paint(ema_left + inset, ema_top + row, ema_width - 2 * inset, 1, 8);
    }
    let body_top = ema_top + CELL / 2;
    paint(ema_left, body_top, ema_width, 3 * CELL + CELL / 2, WOOD);
    paint(ema_left + 4, body_top + 4, CELL + 4, 2 * CELL + 4, 9);
    paint(ema_left + CELL + 12, body_top + 8, CELL, 2 * CELL, 9);
    let label_top = body_top + 2 * CELL + 10;
    paint(ema_left + 4, label_top, ema_width - 8, CELL, PAPER);
    let mut sprite = |slot: usize, frame: usize, x: usize, y: usize| {
        for dy in 0..CELL {
            for dx in 0..CELL {
                let source =
                    blossoms.pixels[(frame * CELL + dy) * usize::from(blossoms.width) + slot * CELL + dx];
                if source != 0 {
                    picture.pixels[(y + dy) * width + x + dx] = source;
                }
            }
        }
    };
    // Le prossime coppie nelle nicchie: una aperta, una in bocciolo.
    sprite(1, 0, ema_left + 6, body_top + 6);
    sprite(0, 0, ema_left + 6, body_top + 6 + CELL);
    sprite(5, 3, ema_left + CELL + 12, body_top + 8);
    sprite(4, 3, ema_left + CELL + 12, body_top + 8 + CELL);
    // Il campo pieno per metà, con tutti i posti, una coppia che cade girando e due sagome.
    let heights = [5, 3, 4, 2, 4, 5];
    let mut state = 2026_u32;
    for (column, height) in heights.iter().enumerate() {
        for row in 0..*height {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let slot = (state >> 16) as usize % 6;
            sprite(slot, 0, left + column * CELL, top + board_height - (row + 1) * CELL);
        }
    }
    sprite(4, 4, left + 2 * CELL, top + 2 * CELL);
    sprite(2, 5, left + 3 * CELL, top + 2 * CELL);
    sprite(3, 6, left + 3 * CELL, top + board_height - 3 * CELL);
    sprite(5, 6, left + 3 * CELL, top + board_height - 4 * CELL);
    // Il punteggio sulla carta dell'ema.
    let (cell_width, cell_height) = (usize::from(digits.width) / 16, usize::from(digits.height) / 6);
    let mut pen = (ema_left + 8) as f32;
    for character in "12480".bytes() {
        let index = usize::from(character - 0x20);
        let (sx, sy) = ((index % 16) * cell_width, (index / 16) * cell_height);
        let x0 = pen.round() as usize - usize::from(metrics.origin);
        let y0 = label_top + CELL / 2 + 5 - usize::from(metrics.baseline);
        for dy in 0..cell_height {
            for dx in 0..cell_width {
                let source = digits.pixels[(sy + dy) * usize::from(digits.width) + sx + dx];
                if source != 0 {
                    picture.pixels[(y0 + dy) * width + x0 + dx] = source;
                }
            }
        }
        pen += metrics.advances[index];
    }
    picture
}

fn save(image: &RgbImage, path: &Path) -> Result<()> {
    image.save(path)?;
    println!("{}", path.display());
    Ok(())
}
