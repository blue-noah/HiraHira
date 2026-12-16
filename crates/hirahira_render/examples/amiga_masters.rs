//! I fiori del catalogo in massima qualità, per misurare dove l'Amiga perde qualità (l'esempio
//! `amiga_quality` di `hirahira_assets`, `assets/build/amiga-quality/README.md`).
//!
//! Come i modelli dell'esempio `amiga`, ma in tessere di [`SIDE`] pixel, sedici volte la cella da
//! 40 dello schermo hires, e con i rig del desktop: è il riferimento ideale. Ogni fiore si disegna
//! con lo shader a pennellate da solo, grande [`SUPER`] volte la tessera, su un dipinto nero e su
//! uno bianco: dalla differenza esce l'alfa ([`amiga::unmix`]); poi si riduce di [`SUPER`] facendo
//! la media in luce lineare con l'alfa premoltiplicata. Le tessere sono **tonde**, come i modelli
//! dell'esempio `amiga`: la stretta di 15/16 dei pixel PAL si fa riducendo alla cella. sRGB a 8
//! bit, alfa non premoltiplicata. Scrive in `<uscita>`:
//!
//! - `blossoms-<stagione>-catalogue.png`: i fiori del catalogo, quelli del desktop, nella tavola
//!   dei modelli: una colonna per posto e una riga per fotogramma (aperto, aperto per 2/3 e per
//!   1/3, bocciolo, girato di 30° e di 60°); l'ultima riga ha solo la brina, e solo nella prima
//!   stagione, perché è uguale in tutte;
//! - `blossoms-<stagione>-amiga.png`: i fiori con i rig semplificati per l'Amiga
//!   ([`amiga::small`]), solo per le stagioni che ne hanno: le altre tessere sono vuote;
//! - `ghosts-<stagione>.png`: le sagome di atterraggio del desktop, una per posto, in una riga;
//! - `frost-simple-catalogue.png`: la brina semplice ([`amiga::FROST_SIMPLE`]).
//!
//! `cargo run --release -p hirahira_render --example amiga_masters -- assets/build/amiga-quality/masters`
//!
//! Tutto è deterministico: lo stesso renderer dà gli stessi byte.

#[path = "amiga.rs"]
#[allow(dead_code, reason = "di amiga.rs servono i rig, il disegno e lo stacco dell'alfa")]
pub(crate) mod amiga;

use std::path::{Path, PathBuf};

use hirahira_core::Variety;
use hirahira_game::Image;
use hirahira_garden::{Blossom, Rig, Season};
use hirahira_render::Rigs;

#[allow(unused_imports, reason = "`Frame` serve ad `amiga_vector`, che include questo file")]
pub(crate) use amiga::{FRAMES, Frame, Tile, window};

/// Il lato di una tessera del riferimento: sedici volte la cella dell'Amiga.
const SIDE: u32 = 16 * amiga::CELL;
/// Di quanto si disegna più grande, prima di ridurre.
const SUPER: u32 = 2;
/// Il lato di una tessera come la disegna la GPU.
const DRAWN: u32 = SIDE * SUPER;

/// Una tavola in costruzione: RGBA a 8 bit, l'alfa non premoltiplicata.
struct Sheet {
    columns: u32,
    pixels: Vec<u8>,
}

impl Sheet {
    fn new(columns: u32, rows: u32) -> Self {
        Self { columns, pixels: vec![0; (4 * SIDE * columns * SIDE * rows) as usize] }
    }

    fn put(&mut self, column: u32, row: u32, tile: &[u8]) {
        let width = SIDE * self.columns;
        for y in 0..SIDE {
            let from = (y * SIDE * 4) as usize;
            let to = (((row * SIDE + y) * width + column * SIDE) * 4) as usize;
            self.pixels[to..to + (SIDE * 4) as usize]
                .copy_from_slice(&tile[from..from + (SIDE * 4) as usize]);
        }
    }

    fn save(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let width = SIDE * self.columns;
        let height = u32::try_from(self.pixels.len())? / 4 / width;
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        let encoder = image::codecs::png::PngEncoder::new_with_quality(
            file,
            image::codecs::png::CompressionType::Best,
            image::codecs::png::FilterType::Adaptive,
        );
        image::ImageEncoder::write_image(
            encoder,
            &self.pixels,
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )?;
        println!("{}", path.display());
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("manca la cartella")?);
    std::fs::create_dir_all(&out)?;
    let (width, height) = window(DRAWN);
    for (index, season) in Season::all().filter(|season| season.arena_index() == 0).enumerate() {
        let name = season.set().name.to_lowercase();
        let mut tiles = Vec::new();
        for (row, frame) in (0_u32..).zip(FRAMES) {
            for (column, variety) in (0_u32..).zip(Variety::ALL) {
                tiles.push(Tile { image: Image::Blossom(variety), frame, column, row });
            }
        }
        if index == 0 {
            tiles.push(Tile { image: Image::Frost, frame: FRAMES[0], column: 0, row: 6 });
        }
        let catalogue = draw(season, hirahira_render::catalogue, &tiles, (width, height))?;
        let mut sheet = Sheet::new(6, 7);
        for (tile, pixels) in tiles.iter().zip(&catalogue) {
            sheet.put(tile.column, tile.row, pixels);
        }
        sheet.save(&out.join(format!("blossoms-{name}-catalogue.png")))?;
        // I fiori semplificati per l'Amiga: solo quelli che cambiano.
        let simplified: Vec<Tile> = tiles
            .iter()
            .copied()
            .filter(|tile| match tile.image {
                Image::Blossom(variety) => {
                    let blossom = Blossom::new(season, variety);
                    !core::ptr::eq::<Rig>(amiga::small(blossom), hirahira_render::catalogue(blossom))
                }
                _ => false,
            })
            .collect();
        if !simplified.is_empty() {
            let drawn = draw(season, amiga::small, &simplified, (width, height))?;
            let mut sheet = Sheet::new(6, 7);
            for (tile, pixels) in simplified.iter().zip(&drawn) {
                sheet.put(tile.column, tile.row, pixels);
            }
            sheet.save(&out.join(format!("blossoms-{name}-amiga.png")))?;
        }
        let ghosts: Vec<Tile> = (0_u32..)
            .zip(Variety::ALL)
            .map(|(column, variety)| Tile { image: Image::Ghost(variety), frame: FRAMES[0], column, row: 0 })
            .collect();
        let drawn = draw(season, hirahira_render::catalogue, &ghosts, (width, height))?;
        let mut sheet = Sheet::new(6, 1);
        for (tile, pixels) in ghosts.iter().zip(&drawn) {
            sheet.put(tile.column, tile.row, pixels);
        }
        sheet.save(&out.join(format!("ghosts-{name}.png")))?;
    }
    // La brina semplice, una proposta che il gioco usa solo se la si sceglie.
    let season = Season::all().next().ok_or("nessuna stagione")?;
    let open = [Tile { image: Image::Blossom(Variety::First), frame: FRAMES[0], column: 0, row: 0 }];
    let master = draw(season, amiga::frost_simple, &open, (width, height))?;
    let mut sheet = Sheet::new(1, 1);
    sheet.put(0, 0, &master[0]);
    sheet.save(&out.join("frost-simple-catalogue.png"))?;
    Ok(())
}

/// Le tessere `tiles` della stagione, disegnate con i rig `rigs`, due per istantanea: RGBA a 8
/// bit di [`SIDE`] pixel per lato, tonde, l'alfa non premoltiplicata.
fn draw(
    season: Season,
    rigs: Rigs,
    tiles: &[Tile],
    window: (u32, u32),
) -> Result<Vec<Vec<u8>>, Box<dyn std::error::Error>> {
    let drawn = amiga::draw_linear(season, rigs, tiles, window, (SIDE, SUPER), 1.0)?;
    Ok(drawn.iter().map(|tile| straight(tile)).collect())
}

/// Come [`draw`], con tessere di `side` pixel disegnate `factor` volte più grandi e strette di
/// 15/16 prima di girarle, come i vecchi modelli da 160 pixel (per `amiga_vector`).
#[allow(dead_code, reason = "lo usa `amiga_vector`, che include questo file")]
pub(crate) fn draw_at(
    season: Season,
    rigs: Rigs,
    tiles: &[Tile],
    window: (u32, u32),
    (side, factor): (u32, u32),
) -> Result<Vec<Vec<u8>>, Box<dyn std::error::Error>> {
    let drawn = amiga::draw_linear(season, rigs, tiles, window, (side, factor), amiga::PAL_SQUEEZE)?;
    Ok(drawn.iter().map(|tile| straight(tile)).collect())
}

/// Una tessera in luce lineare con l'alfa premoltiplicata in sRGB a 8 bit con l'alfa non
/// premoltiplicata.
fn straight(tile: &[amiga::Linear]) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(tile.len() * 4);
    for pixel in tile {
        let alpha = pixel[3];
        if alpha < 0.5 / 255.0 {
            pixels.extend([0; 4]);
            continue;
        }
        for channel in &pixel[..3] {
            pixels.push(byte(from_linear(channel / alpha)));
        }
        pixels.push(byte(alpha));
    }
    pixels
}

fn from_linear(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.003_130_8 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "tra 0 e 255")]
fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}
