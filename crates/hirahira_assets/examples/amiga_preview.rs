//! Le anteprime degli asset dell'Amiga, ingrandite senza sfumare (vicino più prossimo):
//!
//! - `<dipinto>-confronto.png`: sopra il dipinto originale, sotto lo schermo a 256 colori, 3×;
//! - `<dipinto>-4x3.png`: lo schermo come appare su un monitor PAL 4:3, con i pixel larghi 16/15;
//! - `retinatura-<dipinto>.png`: un dettaglio 4×, senza retinatura, Floyd–Steinberg a 0,5, 0,75 e
//!   1, Bayer a 0,5 e 1, da sinistra a destra e dall'alto;
//! - `composizione-a-<stagione>.png` (e `-4x3`): il kakejiku su tutta l'altezza, celle da 20,
//!   l'ema a cavallo della banda di sopra;
//! - `composizione-b-<stagione>.png` (e `-4x3`): celle da 16, il campo alto quanto il dipinto;
//! - `fiori-<lato>-<stagione>.png`: le tavole dei fiori sulla carta e sul dipinto, 4×;
//! - `font-<misura>.png` e `testo.png`: le tavole del font e qualche riga del menu, 3×.
//!
//! - `composizione-a-<stagione>-contorno.png`: la proposta per leggere meglio i fiori piccoli, un
//!   contorno di un pixel nel tono più scuro della famiglia; non è negli asset.
//!
//! `cargo run --release -p hirahira_assets --example amiga_preview -- <art> <asset amiga> <uscita>`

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
use hirahira_assets::amiga::palette::{CORD, FLOWERS_START, PAPER, SILK, TONES, WOOD};
use hirahira_assets::amiga::seasons;
use image::RgbImage;
use image::imageops::{self, FilterType};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let arguments: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let [art, assets, out] = arguments.as_slice() else {
        return Err("uso: amiga_preview <art> <asset amiga> <uscita>".into());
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
    for season in seasons() {
        let painting = paintings
            .iter()
            .find(|path| {
                path.file_stem().is_some_and(|stem| stem.to_string_lossy() == format!("garden-{season}"))
            })
            .ok_or("manca il dipinto della stagione")?;
        let name = painting.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let screen = read(&assets.join(format!("{name}.iff")))?;
        for (variant, size) in [("a", 20_u16), ("b", 16)] {
            let blossoms = read(&assets.join(format!("blossoms-{size}-{season}.iff")))?;
            let digit_size = if size == 20 { 18 } else { 12 };
            let digits = read(&assets.join(format!("font-{digit_size}.iff")))?;
            let metrics =
                font::metrics(&std::fs::read_to_string(art.join(format!("amiga/font-{digit_size}.txt")))?)?;
            let index = seasons().iter().position(|other| *other == season).unwrap_or(0);
            let picture = compose(&screen, &blossoms, &digits, &metrics, size, index);
            save(&nearest(&rgb(&picture), 3), &out.join(format!("composizione-{variant}-{season}.png")))?;
            save(&aspect(&rgb(&picture)), &out.join(format!("composizione-{variant}-{season}-4x3.png")))?;
            if size == 20 {
                let outlined = compose(&screen, &outline(&blossoms, size), &digits, &metrics, size, index);
                save(&aspect(&rgb(&outlined)), &out.join(format!("composizione-a-{season}-contorno.png")))?;
            }
        }
        for size in [20, 16] {
            let blossoms = read(&assets.join(format!("blossoms-{size}-{season}.iff")))?;
            let (width, height) = (u32::from(blossoms.width), u32::from(blossoms.height));
            let mut sheet = RgbImage::new(width * 2 + 4, height);
            let on_paper = flatten(&blossoms, blossoms.colours[usize::from(PAPER)]);
            imageops::replace(&mut sheet, &on_paper, 0, 0);
            let mut on_painting = rgb(&screen);
            on_painting = imageops::crop_imm(&on_painting, 100, 60, width, height).to_image();
            overlay(&mut on_painting, &blossoms, 0, 0);
            imageops::replace(&mut sheet, &on_painting, i64::from(width) + 4, 0);
            save(&nearest(&sheet, 4), &out.join(format!("fiori-{size}-{season}.png")))?;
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

/// Lo schermo di gioco simulato: il dipinto, il kakejiku con il campo e qualche fiore, l'ema.
/// Con celle da 20 il rotolo pende su tutta l'altezza e l'ema sta a cavallo della banda di sopra;
/// con celle da 16 il campo è alto quanto il dipinto.
fn compose(
    screen: &Picture,
    blossoms: &Picture,
    digits: &Picture,
    metrics: &font::Metrics,
    cell: u16,
    season: usize,
) -> Picture {
    let mut picture = screen.clone();
    let cell = usize::from(cell);
    let width = usize::from(SCREEN_WIDTH);
    let (board_left, board_top) = if cell == 20 { (60, 8) } else { (80, 32) };
    let (board_width, board_height) = (6 * cell, 12 * cell);
    let silk = SILK + u8::try_from(season).unwrap_or(0);
    let cord = CORD + u8::try_from(season).unwrap_or(0);
    let mut paint = |x0: usize, y0: usize, w: usize, h: usize, colour: u8| {
        for y in y0..(y0 + h).min(usize::from(SCREEN_HEIGHT)) {
            for x in x0..(x0 + w).min(width) {
                picture.pixels[y * width + x] = colour;
            }
        }
    };
    // La seta attorno al campo, i bastoni sopra e sotto.
    let margin = 6;
    let (top, bottom) = if cell == 20 { (0, 256) } else { (board_top - 8, board_top + board_height + 8) };
    paint(board_left - margin, top, board_width + 2 * margin, bottom - top, silk);
    paint(board_left - margin - 2, top, board_width + 2 * margin + 4, 3, 7);
    paint(board_left - margin - 2, bottom - 3, board_width + 2 * margin + 4, 3, 7);
    // Il campo: il dipinto si vede dentro; sopra e sotto il dipinto, la seta più chiara.
    for y in board_top..board_top + board_height {
        for x in board_left..board_left + board_width {
            let at = y * width + x;
            picture.pixels[at] = if (32..224).contains(&y) { screen.pixels[at] } else { PAPER + 1 };
        }
    }
    // L'ema: tetto, legno, due nicchie e la carta del punteggio.
    let (ema_left, ema_top) = if cell == 20 { (198, 2) } else { (190, 24) };
    let ema_width = 3 * cell + cell / 5;
    let mut paint = |x0: usize, y0: usize, w: usize, h: usize, colour: u8| {
        for y in y0..(y0 + h).min(usize::from(SCREEN_HEIGHT)) {
            for x in x0..(x0 + w).min(width) {
                picture.pixels[y * width + x] = colour;
            }
        }
    };
    paint(ema_left + ema_width / 2 - 1, 0, 2, ema_top + 2, cord);
    for row in 0..cell / 2 {
        let inset = cell / 2 - row;
        paint(ema_left + inset, ema_top + row, ema_width - 2 * inset, 1, 8);
    }
    let body_top = ema_top + cell / 2;
    let body_height = 2 * cell + cell + cell / 2;
    paint(ema_left, body_top, ema_width, body_height, WOOD);
    paint(ema_left + 4, body_top + 4, cell + 4, 2 * cell + 4, 9);
    paint(ema_left + cell + 12, body_top + 8, cell, 2 * cell, 9);
    let label_top = body_top + 2 * cell + 10;
    paint(ema_left + 4, label_top, ema_width - 8, cell, PAPER);
    let mut sprite = |slot: usize, frame: usize, x: usize, y: usize| {
        for dy in 0..cell {
            for dx in 0..cell {
                let source =
                    blossoms.pixels[(frame * cell + dy) * usize::from(blossoms.width) + slot * cell + dx];
                if source != 0 && y + dy < usize::from(SCREEN_HEIGHT) {
                    picture.pixels[(y + dy) * width + x + dx] = source;
                }
            }
        }
    };
    // Le prossime coppie nelle nicchie.
    sprite(1, 0, ema_left + 6, body_top + 6);
    sprite(0, 0, ema_left + 6, body_top + 6 + cell);
    sprite(5, 3, ema_left + cell + 12, body_top + 8);
    sprite(4, 3, ema_left + cell + 12, body_top + 8 + cell);
    // Il campo pieno per metà, una coppia che cade girando e una sagoma.
    let heights = [5, 3, 4, 2, 4, 5];
    let mut state = 2026_u32;
    for (column, height) in heights.iter().enumerate() {
        for row in 0..*height {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let slot = (state >> 16) as usize % 6;
            sprite(slot, 0, board_left + column * cell, board_top + board_height - (row + 1) * cell);
        }
    }
    sprite(4, 4, board_left + 2 * cell, board_top + 2 * cell);
    sprite(2, 5, board_left + 3 * cell, board_top + 2 * cell);
    sprite(4, 6, board_left + 3 * cell, board_top + board_height - 3 * cell);
    sprite(2, 6, board_left + 3 * cell, board_top + board_height - 4 * cell);
    // Il punteggio sulla carta dell'ema.
    let mut text = picture.pixels.clone();
    let (cell_width, cell_height) = (usize::from(digits.width) / 16, usize::from(digits.height) / 6);
    let mut pen = (ema_left + 10) as f32;
    for character in "12480".bytes() {
        let index = usize::from(character - 0x20);
        let (sx, sy) = ((index % 16) * cell_width, (index / 16) * cell_height);
        let x0 = pen.round() as usize - usize::from(metrics.origin);
        let y0 = label_top + cell / 2 + 6 - usize::from(metrics.baseline);
        for dy in 0..cell_height {
            for dx in 0..cell_width {
                let source = digits.pixels[(sy + dy) * usize::from(digits.width) + sx + dx];
                if source != 0 {
                    text[(y0 + dy) * width + x0 + dx] = source;
                }
            }
        }
        pen += metrics.advances[index];
    }
    picture.pixels = text;
    picture
}

/// La proposta per i fiori piccoli: un contorno di un pixel, nel tono più scuro della famiglia del
/// posto, attorno a ogni fiore e dentro la sua cella.
fn outline(blossoms: &Picture, cell: u16) -> Picture {
    let mut outlined = blossoms.clone();
    let (width, height) = (usize::from(blossoms.width), usize::from(blossoms.height));
    let cell = usize::from(cell);
    for y in 0..height {
        for x in 0..width {
            if blossoms.pixels[y * width + x] != 0 {
                continue;
            }
            let (left, top) = (x / cell * cell, y / cell * cell);
            let filled = |nx: usize, ny: usize| {
                (left..left + cell).contains(&nx)
                    && (top..top + cell).contains(&ny)
                    && blossoms.pixels[ny * width + nx] != 0
            };
            let near = filled(x + 1, y)
                || filled(x, y + 1)
                || (x > 0 && filled(x - 1, y))
                || (y > 0 && filled(x, y - 1));
            if near {
                let slot = x / cell;
                outlined.pixels[y * width + x] = FLOWERS_START + u8::try_from(slot * TONES).unwrap_or(0);
            }
        }
    }
    outlined
}

fn save(image: &RgbImage, path: &Path) -> Result<()> {
    image.save(path)?;
    println!("{}", path.display());
    Ok(())
}
