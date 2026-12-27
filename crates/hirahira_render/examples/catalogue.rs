//! Draws the Japanese garden catalogue, one season at a time, to compare them:
//!
//! - `field-<season>.png`: the game with a field full of the six slots, as large as in the window;
//! - `blossoms-<season>.png`: the six blossoms enlarged, in slot order, and below them the same blossoms
//!   as large as in the game, with their landing silhouettes.
//!
//! `cargo run --release -p hirahira_render --example catalogue -- <folder> [width height]`

use std::path::{Path, PathBuf};

use hirahira_core::{PairKinds, Variety};
use hirahira_game::{Background, Image, Morph, Scene, Sprite};
use hirahira_garden::Season;
use hirahira_render::Layout;

/// The window of the sheet of enlarged blossoms: the field comes out 1200 pixels wide.
const SHEET: (u32, u32) = (2400, 2000);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(arguments.first().ok_or("missing folder")?);
    let width = arguments.get(1).map_or(Ok(1200), |value| value.parse())?;
    let height = arguments.get(2).map_or(Ok(800), |value| value.parse())?;
    std::fs::create_dir_all(&out)?;
    for season in Season::all().filter(|season| season.arena_index() == 0) {
        let name = season.set().name.to_lowercase();
        let field = scene(season, field());
        let pixels = hirahira_render::snapshot(&field, width, height)?;
        save(&out.join(format!("field-{name}.png")), &pixels, width, height)?;

        let (sheet_width, sheet_height) = SHEET;
        let pixels = hirahira_render::snapshot(&scene(season, sheet()), sheet_width, sheet_height)?;
        let board = Layout::new(sheet_width, sheet_height).board;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "inside the window")]
        let crop = |value: f32| value.round() as u32;
        let (left, top, crop_width) = (crop(board.x), crop(board.y), crop(board.width));
        let crop_height = crop(board.height * 7.0 / 12.0);
        let mut cropped = Vec::with_capacity((4 * crop_width * crop_height) as usize);
        for row in top..top + crop_height {
            let start = ((row * sheet_width + left) * 4) as usize;
            cropped.extend_from_slice(&pixels[start..start + (4 * crop_width) as usize]);
        }
        save(&out.join(format!("blossoms-{name}.png")), &cropped, crop_width, crop_height)?;
    }
    Ok(())
}

fn save(path: &Path, pixels: &[u8], width: u32, height: u32) -> Result<(), Box<dyn std::error::Error>> {
    image::save_buffer(path, pixels, width, height, image::ExtendedColorType::Rgba8)?;
    println!("{}", path.display());
    Ok(())
}

/// The scene with the season's light.
fn scene(season: Season, sprites: Vec<Sprite>) -> Scene {
    Scene {
        background: Background { season, previous: season, mix: 1.0, tint: season.set().light },
        sprites,
        preview: [
            PairKinds { pivot: Variety::First, satellite: Variety::Second },
            PairKinds { pivot: Variety::Fifth, satellite: Variety::Sixth },
        ],
        wind: None,
        garden: [None; hirahira_game::PLANTS],
        preview_morph: [Morph::DONE; 2],
        score: 0,
        best: None,
        left: None,
        chain: 0,
        grey: 0.0,
        pause: None,
    }
}

/// A field two-thirds full, with the six slots mixed and a few landing silhouettes.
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

/// The six blossoms enlarged in two rows of three, then as large as in the game, then the silhouettes.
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
