//! I modelli dei fiori in massima qualità, per misurare dove l'Amiga perde qualità (l'esempio
//! `amiga_quality` di `hirahira_assets`, `assets/build/amiga-quality/README.md`).
//!
//! Come l'esempio `amiga`, ma con tessere di [`SIDE`] pixel, sedici volte la cella da 40 dello
//! schermo hires, invece di quattro. Ogni fiore si disegna con lo shader a pennellate del desktop
//! da solo, grande [`SUPER`] volte la tessera, su un dipinto nero e su uno bianco: dalla differenza
//! esce l'alfa ([`amiga::unmix`]); poi si riduce di [`SUPER`] facendo la media in luce lineare con
//! l'alfa premoltiplicata, cioè con 4 campioni per pixel oltre all'antialiasing dello shader. Le
//! tessere hanno la stessa geometria dei modelli dell'esempio `amiga`: strette di 15/16, con il
//! posto per il contorno. Scrive in `<uscita>`:
//!
//! - `blossoms-<stagione>-catalogue.png`: i fiori del catalogo, quelli del desktop, nella tavola
//!   dei modelli: una colonna per posto e una riga per fotogramma (aperto, aperto per 2/3 e per
//!   1/3, bocciolo, girato di 30° e di 60°); l'ultima riga ha solo la brina, e solo nella prima
//!   stagione, perché è uguale in tutte;
//! - `blossoms-<stagione>-amiga.png`: i fiori con i rig semplificati per l'Amiga
//!   ([`amiga::small`]), solo per le stagioni che ne hanno: le altre tessere sono vuote;
//! - `ghosts-<stagione>.png`: le sagome di atterraggio del desktop, una per posto, in una riga;
//! - `frost-simple-catalogue.png` e `frost-simple-160.png`: la brina semplice
//!   ([`amiga::FROST_SIMPLE`]), una proposta che il gioco non usa, in massima qualità e come i
//!   modelli da 160 pixel di `assets/art/amiga`.
//!
//! `cargo run --release -p hirahira_render --example amiga_masters -- assets/build/amiga-quality/masters`
//!
//! Tutto è deterministico: lo stesso renderer dà gli stessi byte.

#[path = "amiga.rs"]
#[allow(dead_code, reason = "di amiga.rs servono solo i rig e lo stacco dell'alfa")]
pub(crate) mod amiga;

use std::path::{Path, PathBuf};

use hirahira_core::Variety;
use hirahira_game::{Bloom, Image, Sprite};
use hirahira_garden::{Blossom, Rig, Season};
use hirahira_render::{Layout, Rigs};

/// Il lato di una tessera del modello: sedici volte la cella dell'Amiga.
const SIDE: u32 = 16 * amiga::CELL;
/// Di quanto si disegna più grande, prima di ridurre.
const SUPER: u32 = 2;
/// Il lato di una tessera come la disegna la GPU.
const DRAWN: u32 = SIDE * SUPER;
/// Le righe del campo dove stanno i centri delle due tessere di ogni istantanea, dal basso.
pub(crate) const ROWS: [f32; 2] = [3.0, 9.0];

/// Un fotogramma: come si apre il fiore e quanto è girato, come nell'esempio `amiga`.
#[derive(Clone, Copy)]
pub(crate) struct Frame {
    pub(crate) open: f32,
    pub(crate) turn: f32,
}

pub(crate) const FRAMES: [Frame; 6] = [
    Frame { open: 1.0, turn: 0.0 },
    Frame { open: 2.0 / 3.0, turn: 0.0 },
    Frame { open: 1.0 / 3.0, turn: 0.0 },
    Frame { open: 0.0, turn: 0.0 },
    Frame { open: 1.0, turn: 30.0 },
    Frame { open: 1.0, turn: 60.0 },
];

/// Una tessera da disegnare: l'immagine, il fotogramma e dove va nella tavola.
#[derive(Clone, Copy)]
pub(crate) struct Tile {
    pub(crate) image: Image,
    pub(crate) frame: Frame,
    pub(crate) column: u32,
    pub(crate) row: u32,
}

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
    // La brina semplice, una proposta che il gioco non usa: il modello in massima qualità e quello
    // da 160 pixel, disegnato come quelli di `assets/art/amiga`.
    let season = Season::all().next().ok_or("nessuna stagione")?;
    let open = [Tile { image: Image::Blossom(Variety::First), frame: FRAMES[0], column: 0, row: 0 }];
    let master = draw(season, amiga::frost_simple, &open, (width, height))?;
    let mut sheet = Sheet::new(1, 1);
    sheet.put(0, 0, &master[0]);
    sheet.save(&out.join("frost-simple-catalogue.png"))?;
    let small = 4 * amiga::CELL;
    let model = draw_at(season, amiga::frost_simple, &open, window(small), (small, 1))?;
    image::save_buffer(
        out.join("frost-simple-160.png"),
        &model[0],
        small,
        small,
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(())
}

/// La finestra più piccola in cui il campo è largo almeno `drawn` pixel più un margine, con la
/// cella e gli orli del campo su pixel interi: così le tessere cominciano su un pixel.
#[allow(clippy::cast_precision_loss, reason = "numeri piccoli")]
pub(crate) fn window(drawn: u32) -> (u32, u32) {
    let need = drawn as f32 / 5.5;
    for height in 2000..8000 {
        let width = height * 3 / 4;
        let layout = Layout::new(width, height);
        let whole = |value: f32| value.fract() == 0.0;
        if layout.cell >= need && whole(layout.cell) && whole(layout.board.x) && whole(layout.board.y) {
            return (width, height);
        }
    }
    (5000, 6200)
}

/// Le tessere `tiles` della stagione, disegnate con i rig `rigs`, due per istantanea: RGBA a 8
/// bit di [`SIDE`] pixel per lato, l'alfa non premoltiplicata.
fn draw(
    season: Season,
    rigs: Rigs,
    tiles: &[Tile],
    window: (u32, u32),
) -> Result<Vec<Vec<u8>>, Box<dyn std::error::Error>> {
    draw_at(season, rigs, tiles, window, (SIDE, SUPER))
}

/// Come [`draw`], con tessere di `side` pixel disegnate `factor` volte più grandi.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "dentro la finestra"
)]
pub(crate) fn draw_at(
    season: Season,
    rigs: Rigs,
    tiles: &[Tile],
    (width, height): (u32, u32),
    (side, factor): (u32, u32),
) -> Result<Vec<Vec<u8>>, Box<dyn std::error::Error>> {
    let drawn_side = side * factor;
    let layout = Layout::new(width, height);
    let shot = |sprites: Vec<Sprite>, shade: u8| {
        hirahira_render::snapshot_in(
            (&amiga::Plain(shade), rigs),
            &amiga::scene(season, sprites),
            None,
            width,
            height,
        )
    };
    let (under_black, under_white) = (shot(Vec::new(), 0)?, shot(Vec::new(), 255)?);
    let scale = drawn_side as f32 / layout.cell * amiga::ROOM;
    let mut drawn = Vec::new();
    for pair in tiles.chunks(ROWS.len()) {
        let sprites: Vec<Sprite> = pair
            .iter()
            .zip(ROWS)
            .map(|(tile, row)| Sprite {
                scale_x: scale * amiga::PAL_SQUEEZE,
                scale_y: scale,
                rotation: -tile.frame.turn.to_radians(),
                bloom: Bloom { open: tile.frame.open, ..Bloom::OPEN },
                ..Sprite::new(tile.image, 3.0, row)
            })
            .collect();
        let (black, white) = (shot(sprites.clone(), 0)?, shot(sprites, 255)?);
        for row in ROWS.iter().take(pair.len()) {
            let (centre_x, centre_y) = layout.on_board(3.0, *row);
            let (left, top) = (centre_x as u32 - drawn_side / 2, centre_y as u32 - drawn_side / 2);
            let mut big = vec![[0.0_f32; 4]; (drawn_side * drawn_side) as usize];
            for y in 0..drawn_side {
                for x in 0..drawn_side {
                    let at = (((top + y) * width + left + x) * 4) as usize;
                    let [r, g, b, a] = amiga::unmix(
                        &black[at..at + 4],
                        &white[at..at + 4],
                        &under_black[at..at + 4],
                        &under_white[at..at + 4],
                    );
                    let alpha = f32::from(a) / 255.0;
                    let linear = |channel: u8| to_linear(f32::from(channel) / 255.0) * alpha;
                    big[(y * drawn_side + x) as usize] = [linear(r), linear(g), linear(b), alpha];
                }
            }
            drawn.push(reduce(&big, side, factor));
        }
    }
    Ok(drawn)
}

/// La tessera grande, di `side` per `factor` pixel, ridotta di `factor`: media in luce lineare con
/// l'alfa premoltiplicata, poi sRGB a 8 bit con l'alfa non premoltiplicata.
#[allow(clippy::cast_precision_loss, reason = "numeri piccoli")]
fn reduce(big: &[[f32; 4]], side: u32, factor: u32) -> Vec<u8> {
    let samples = (factor * factor) as f32;
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let mut sum = [0.0_f32; 4];
            for dy in 0..factor {
                for dx in 0..factor {
                    let pixel = big[((y * factor + dy) * side * factor + x * factor + dx) as usize];
                    for (total, value) in sum.iter_mut().zip(pixel) {
                        *total += value;
                    }
                }
            }
            let alpha = sum[3] / samples;
            if alpha < 0.5 / 255.0 {
                pixels.extend([0; 4]);
                continue;
            }
            for channel in &sum[..3] {
                pixels.push(byte(from_linear(channel / samples / alpha)));
            }
            pixels.push(byte(alpha));
        }
    }
    pixels
}

fn to_linear(value: f32) -> f32 {
    if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
}

fn from_linear(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.003_130_8 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "tra 0 e 255")]
fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}
