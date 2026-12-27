//! Draws a sheet of all the vector images, large, to look at them up close: blossoms and
//! silhouettes, stems, frost that the wind peels away, sparkles and petals in flight.
//!
//! `cargo run --release -p hirahira_render --example gallery -- <file.png> [season]`
//!
//! The season (`spring`, `summer`, `autumn`, `winter`) picks the background and its light.

use hirahira_core::{PairKinds, Variety};
use hirahira_game::{Background, Bloom, Image, Morph, Scene, Sprite, Tint};
use hirahira_garden::{JAPANESE_GARDEN, Season};
use hirahira_render::Layout;

const WIDTH: u32 = 1200;
const HEIGHT: u32 = 1700;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let out = arguments.first().ok_or("missing file")?;
    // A season of the Japanese garden, by name; spring if none is given.
    let index = arguments
        .get(1)
        .and_then(|name| JAPANESE_GARDEN.seasons.iter().position(|set| set.name.eq_ignore_ascii_case(name)));
    let season = Season::new(0, index.unwrap_or(0)).ok_or("missing Japanese garden")?;
    let scene = Scene {
        background: Background { season, previous: season, mix: 1.0, tint: [1.0; 3] },
        sprites: sprites(),
        preview: [PairKinds { pivot: Variety::First, satellite: Variety::Second }; 2],
        wind: None,
        garden: [None; hirahira_game::PLANTS],
        preview_morph: [Morph::DONE; 2],
        score: 0,
        best: None,
        left: None,
        chain: 0,
        grey: 0.0,
        pause: None,
    };
    let pixels = hirahira_render::snapshot(&scene, WIDTH, HEIGHT)?;
    // Only the field, where the sheet is.
    let board = Layout::new(WIDTH, HEIGHT).board;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "inside the window")]
    let crop = |value: f32| value.round() as u32;
    let (left, top, width, height) = (crop(board.x), crop(board.y), crop(board.width), crop(board.height));
    let mut cropped = Vec::with_capacity((4 * width * height) as usize);
    for row in top..top + height {
        let start = ((row * WIDTH + left) * 4) as usize;
        cropped.extend_from_slice(&pixels[start..start + (4 * width) as usize]);
    }
    image::save_buffer(out, &cropped, width, height, image::ExtendedColorType::Rgba8)?;
    println!("{out}");
    Ok(())
}

/// The sheet, one row per theme, from the top.
fn sprites() -> Vec<Sprite> {
    let at = |image, column: f32, row: f32| Sprite::new(image, column + 0.5, row + 0.5);
    let mut sprites = Vec::new();
    // The six blossoms and, below, their landing silhouettes, of the same size.
    for (column, variety) in (0_u8..).zip(Variety::ALL) {
        let column = f32::from(column);
        sprites.push(at(Image::Blossom(variety), column, 11.0));
        sprites.push(Sprite { opacity: 0.85, ..at(Image::Ghost(variety), column, 10.0) });
    }
    // Stems: horizontal between two blossoms, vertical, and one that is growing.
    for (column, row, upward, growth) in
        [(0.0, 8.0, false, 1.0), (2.0, 8.0, false, 0.6), (5.0, 7.0, true, 1.0)]
    {
        let (x, y, rotation) = if upward {
            (column + 0.5, row + 1.0, core::f32::consts::FRAC_PI_2)
        } else {
            (column + 1.0, row + 0.5, 0.0)
        };
        sprites.push(Sprite { rotation, scale_x: growth, ..Sprite::new(Image::Bridge, x, y) });
    }
    for (column, row) in [(0.0, 8.0), (1.0, 8.0), (2.0, 8.0), (3.0, 8.0), (5.0, 7.0), (5.0, 8.0)] {
        let variety = if column < 2.0 {
            Variety::First
        } else if column < 4.0 {
            Variety::Fourth
        } else {
            Variety::Third
        };
        sprites.push(at(Image::Blossom(variety), column, row));
    }
    // The frost: still, charged with light, then peeled away by the wind more and more.
    for (column, peel, light) in [
        (0.0, 0.0, 0.0),
        (1.0, 0.0, 0.4),
        (2.0, 0.12, 0.2),
        (3.0, 0.3, 0.0),
        (4.0, 0.45, 0.0),
        (5.0, 0.7, 0.0),
    ] {
        let bloom = Bloom { peel, ..Bloom::OPEN };
        sprites.push(Sprite { bloom, light, ..at(Image::Frost, column, 6.0) });
    }
    // Sparkles that grow and spin.
    for (column, scale) in [(0.0, 0.6), (2.0, 0.9), (4.0, 1.2)] {
        sprites.push(Sprite { rotation: scale * 0.4, ..at(Image::Sparkle, column + 0.5, 4.5).scaled(scale) });
    }
    // Petals in flight: three shapes for each slot and for the frost.
    let tints = Variety::ALL.map(Tint::Blossom);
    for (index, tint) in (0_u8..).zip(tints.into_iter().chain([Tint::Frost])) {
        for shape in 0..3_u8 {
            let x = f32::from(index % 4) * 1.5 + f32::from(shape) * 0.45 + 0.3;
            let y = 2.5 - f32::from(index / 4) * 1.2;
            let rotation = f32::from(shape) * 0.7 - 0.4;
            sprites.push(Sprite { rotation, ..Sprite::new(Image::Petal(shape, tint), x, y).scaled(0.5) });
        }
    }
    sprites
}
