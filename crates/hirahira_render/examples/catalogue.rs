//! Disegna il catalogo del giardino giapponese, una stagione alla volta, per confrontarle:
//!
//! - `campo-<stagione>.png`: il gioco con un campo pieno dei sei posti, grande come nella finestra;
//! - `fiori-<stagione>.png`: i sei fiori ingranditi, nell'ordine dei posti, e sotto gli stessi fiori
//!   grandi come nel gioco, con le loro sagome di atterraggio.
//!
//! `cargo run --release -p hirahira_render --example catalogue -- <cartella> [larghezza altezza]`

use std::path::{Path, PathBuf};

use hirahira_core::{PairKinds, Season, Variety};
use hirahira_game::{Background, Image, Morph, Scene, Sprite};
use hirahira_garden::JAPANESE_GARDEN;
use hirahira_render::Layout;

/// La finestra della tavola dei fiori ingranditi: il campo viene largo 1200 pixel.
const SHEET: (u32, u32) = (2400, 2000);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(arguments.first().ok_or("manca la cartella")?);
    let width = arguments.get(1).map_or(Ok(1200), |value| value.parse())?;
    let height = arguments.get(2).map_or(Ok(800), |value| value.parse())?;
    std::fs::create_dir_all(&out)?;
    for (season, name) in [
        (Season::Spring, "spring"),
        (Season::Summer, "summer"),
        (Season::Autumn, "autumn"),
        (Season::Winter, "winter"),
    ] {
        let field = scene(season, field());
        let pixels = hirahira_render::snapshot(&field, width, height)?;
        save(&out.join(format!("campo-{name}.png")), &pixels, width, height)?;

        let (sheet_width, sheet_height) = SHEET;
        let pixels = hirahira_render::snapshot(&scene(season, sheet()), sheet_width, sheet_height)?;
        let board = Layout::new(sheet_width, sheet_height).board;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "dentro la finestra")]
        let crop = |value: f32| value.round() as u32;
        let (left, top, crop_width) = (crop(board.x), crop(board.y), crop(board.width));
        let crop_height = crop(board.height * 7.0 / 12.0);
        let mut cropped = Vec::with_capacity((4 * crop_width * crop_height) as usize);
        for row in top..top + crop_height {
            let start = ((row * sheet_width + left) * 4) as usize;
            cropped.extend_from_slice(&pixels[start..start + (4 * crop_width) as usize]);
        }
        save(&out.join(format!("fiori-{name}.png")), &cropped, crop_width, crop_height)?;
    }
    Ok(())
}

fn save(path: &Path, pixels: &[u8], width: u32, height: u32) -> Result<(), Box<dyn std::error::Error>> {
    image::save_buffer(path, pixels, width, height, image::ExtendedColorType::Rgba8)?;
    println!("{}", path.display());
    Ok(())
}

/// La scena con la luce della stagione.
fn scene(season: Season, sprites: Vec<Sprite>) -> Scene {
    Scene {
        background: Background {
            season,
            previous: season,
            mix: 1.0,
            tint: JAPANESE_GARDEN.season(season).light,
        },
        sprites,
        preview: [
            PairKinds { pivot: Variety::First, satellite: Variety::Second },
            PairKinds { pivot: Variety::Fifth, satellite: Variety::Sixth },
        ],
        preview_morph: [Morph::DONE; 2],
        score: 0,
        chain: 0,
        grey: 0.0,
    }
}

/// Un campo pieno per due terzi, con i sei posti mescolati e qualche sagoma di atterraggio.
fn field() -> Vec<Sprite> {
    let heights = [8_u8, 6, 7, 5, 7, 8];
    let mut sprites = Vec::new();
    let mut state = 2026_u32;
    for (column, height) in (0_u8..).zip(heights) {
        for row in 0..height {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let variety = Variety::ALL[((state >> 16) % 6) as usize];
            sprites.push(Sprite::new(Image::Blossom(variety), f32::from(column) + 0.5, f32::from(row) + 0.5));
        }
    }
    for (column, variety) in [(1.5, Variety::Third), (3.5, Variety::Fourth)] {
        sprites.push(Sprite { opacity: 0.85, ..Sprite::new(Image::Ghost(variety), column, 7.5) });
    }
    sprites.push(Sprite::new(Image::Blossom(Variety::Second), 2.5, 10.5));
    sprites.push(Sprite::new(Image::Blossom(Variety::Sixth), 2.5, 11.5));
    sprites
}

/// I sei fiori ingranditi in due righe da tre, poi grandi come nel gioco, poi le sagome.
fn sheet() -> Vec<Sprite> {
    let mut sprites = Vec::new();
    for (index, variety) in (0_u8..).zip(Variety::ALL) {
        let column = f32::from(index % 3) * 2.0 + 1.0;
        let row = 11.0 - f32::from(index / 3) * 2.0;
        sprites.push(Sprite::new(Image::Blossom(variety), column, row).scaled(1.9));
        let x = f32::from(index) + 0.5;
        sprites.push(Sprite::new(Image::Blossom(variety), x, 7.5));
        sprites.push(Sprite { opacity: 0.85, ..Sprite::new(Image::Ghost(variety), x, 6.5) });
    }
    sprites
}
