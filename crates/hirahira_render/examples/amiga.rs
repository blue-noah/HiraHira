//! Draws the sources from which `hirahira-assets amiga` makes the flowers, frost and fonts for the
//! Amiga:
//!
//! - `masters/`: the full-quality masters of the flowers, one tile of [`SIDE`] pixels per file,
//!   thirty-two times the 40-pixel cell of the hires screen. Each tile is drawn with the desktop's
//!   brush stroke shader, [`SUPER`] times larger, on a black painting and on a white one: the
//!   alpha comes from the difference ([`unmix`]); then it is reduced by [`SUPER`] by averaging in
//!   linear light with premultiplied alpha. The flowers are **round**: the 15/16 squeeze of the
//!   PAL pixels is done by `hirahira-assets` while reducing to the cell, in the same pass, so the
//!   turned frames are squeezed along the screen's horizontal too. They leave room for the outline
//!   as before: 36 pixels tall out of 40 once reduced. In `masters/`:
//!   - `masters.txt`, the header: the format and its version, the tile side, the supersampling,
//!     the pixel encoding and the angles of the sway frames;
//!   - `<season>/<frame>-<place>.png`, the six flowers of each season of the Japanese garden in
//!     six frames (0 open, 1 open by 2/3, 2 by 1/3, 3 bud, 4 turned by 30°, 5 by 60°) and then,
//!     from frame 6, the open flower turned by each angle of [`SWAY`], with the rigs for the
//!     Amiga: the fine shapes that get lost in small cells are simplified into rigs made on
//!     purpose ([`small`]), which the desktop does not use;
//!   - `frost.png`, the bud with frost (`Image::Frost`), the same in every season, and
//!     `frost-simple.png`, the simple frost ([`FROST_SIMPLE`]), a proposal the game does not use
//!     unless it is chosen.
//!
//!   The tiles are 16-bit RGBA PNGs in linear light with premultiplied alpha: they are not meant
//!   for an image viewer, they are read with `hirahira_assets::amiga::masters`. They are large,
//!   and stay out of the repository (`.gitignore`); `assets/art/amiga/masters.sha256` keeps their
//!   fingerprint.
//! - `font-<size>.png` and `font-<size>.txt`: the printable ASCII letters of EB Garamond, with an
//!   em `<size>` pixels tall and squeezed by 15/16, as coverage from 0 to 255 in a grid of 16 × 6
//!   cells; in the text, the pen origin in the cell and the baseline, then one line per letter,
//!   the code and the advance in pixels. The letters are filled here, without the GPU, with 8 × 8
//!   samples per pixel.
//!
//! `cargo run --release -p hirahira_render --example amiga -- assets/art/amiga`, or `make assets`
//! from the root of the repository.
//!
//! The same renderer on the same machine gives the same bytes; another GPU can change the last
//! bit of some pixels, and then the fingerprint.

use core::future::{Future, ready};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use hirahira_core::{PairKinds, Variety};
use hirahira_game::{Background, Bloom, Image, Morph, Scene, Sprite};
use hirahira_garden::{Blossom, Fill, Palette, Rgb, Rig, Season, Shape, Whorl};
use hirahira_render::{Error, Gallery, Layout, Letters, Line, Painting, Rigs};

/// The side of an Amiga cell, on the hires screen.
pub(crate) const CELL: u32 = 40;
/// The pixels of the outline that `hirahira-assets` adds, on the right and below.
const OUTLINE: u32 = 2;
/// How large a flower is in the tile: a full flower takes 15/16 of the cell, here 36 pixels out
/// of 40 instead of 37.5, so the two-pixel outline fits.
#[allow(clippy::cast_precision_loss, reason = "small numbers")]
pub(crate) const ROOM: f32 = (CELL - 2 * OUTLINE) as f32 / (CELL as f32 * 15.0 / 16.0);
/// The ratio between height and width of an interlaced PAL hires pixel on a 4:3 screen:
/// 640 × 512 pixels fill a 4:3, so a pixel is (4/3) / (640/512) = 16/15 of its height wide.
pub(crate) const PAL_SQUEEZE: f32 = 15.0 / 16.0;
/// The side of a master tile: thirty-two times the Amiga cell.
pub(crate) const SIDE: u32 = 32 * CELL;
/// How much larger it is drawn, before reducing: four samples per pixel, on top of the shader's
/// soft edge.
pub(crate) const SUPER: u32 = 2;
/// The version of the masters format, in `masters.txt`: `hirahira_assets` reads it. Version 2
/// adds the sway frames after the first six.
const MASTERS_VERSION: u32 = 2;
/// The font sizes, in pixels per em.
const FONT_SIZES: [u32; 2] = [12, 18];
/// Sides of the samples per pixel of the letters.
const SAMPLES: u32 = 8;
/// The field rows where the centres of the two tiles of each snapshot sit, from the bottom.
pub(crate) const ROWS: [f32; 2] = [3.0, 9.0];

/// A painting of a single colour for every season.
pub(crate) struct Plain(pub(crate) u8);

impl Gallery for Plain {
    type Error = Error;

    fn painting(&self, _season: Season) -> impl Future<Output = Result<Painting, Error>> {
        let pixels = vec![self.0, self.0, self.0, 255];
        ready(Ok(Painting::Pixels(hirahira_render::Image { width: 1, height: 1, pixels })))
    }
}

/// A frame: how open the flower is and how far it is turned.
#[derive(Clone, Copy)]
pub(crate) struct Frame {
    pub(crate) open: f32,
    pub(crate) turn: f32,
}

/// The game's frames: open, open by 2/3 and by 1/3, bud, turned by 30° and by 60°.
pub(crate) const FRAMES: [Frame; 6] = [
    Frame { open: 1.0, turn: 0.0 },
    Frame { open: 2.0 / 3.0, turn: 0.0 },
    Frame { open: 1.0 / 3.0, turn: 0.0 },
    Frame { open: 0.0, turn: 0.0 },
    Frame { open: 1.0, turn: 30.0 },
    Frame { open: 1.0, turn: 60.0 },
];

/// The sway frames, after the game's six: the open flower turned by these angles, in degrees,
/// the same way and around the same centre as frames 4 and 5 (a positive angle turns clockwise
/// on the screen). The falling pair sways like a leaf and leans towards where it moves, as on the
/// desktop: there the angle reaches about 26° either way. Steps of 3° while it only sways, a rim
/// pixel each, up to 5° where it also leans; the bud has none. The measures are in
/// `assets/build/amiga/README.md`.
pub(crate) const SWAY: [i16; 12] = [-25, -20, -15, -10, -6, -3, 3, 6, 10, 15, 20, 25];

/// The frames of the masters: the game's six, then the sway frames.
pub(crate) fn master_frames() -> impl Iterator<Item = Frame> {
    FRAMES.into_iter().chain(SWAY.map(|turn| Frame { open: 1.0, turn: f32::from(turn) }))
}

/// A tile to draw: the image, the frame and where it goes on the sheet.
#[derive(Clone, Copy)]
pub(crate) struct Tile {
    pub(crate) image: Image,
    pub(crate) frame: Frame,
    pub(crate) column: u32,
    pub(crate) row: u32,
}

/// A pixel in linear light with premultiplied alpha.
pub(crate) type Linear = [f32; 4];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("missing folder")?);
    std::fs::create_dir_all(&out)?;
    masters(&out.join("masters"))?;
    for size in FONT_SIZES {
        font(&out, size)?;
    }
    Ok(())
}

/// The masters of the flowers and of the frosts in `out`, with the `masters.txt` header.
fn masters(out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(out)?;
    let window = window(SIDE * SUPER);
    let open = [Tile { image: Image::Frost, frame: FRAMES[0], column: 0, row: 0 }];
    for season in Season::all().filter(|season| season.arena_index() == 0) {
        let name = season.set().name.to_lowercase();
        let folder = out.join(&name);
        std::fs::create_dir_all(&folder)?;
        let mut tiles = Vec::new();
        for (row, frame) in (0_u32..).zip(master_frames()) {
            for (column, variety) in (0_u32..).zip(Variety::ALL) {
                tiles.push(Tile { image: Image::Blossom(variety), frame, column, row });
            }
        }
        let drawn = draw_linear(season, small, &tiles, window, (SIDE, SUPER), 1.0)?;
        for (tile, pixels) in tiles.iter().zip(&drawn) {
            save_master(&folder.join(format!("{}-{}.png", tile.row, tile.column)), pixels, SIDE)?;
        }
    }
    let season = Season::all().next().ok_or("no season")?;
    let frost = draw_linear(season, small, &open, window, (SIDE, SUPER), 1.0)?;
    save_master(&out.join("frost.png"), &frost[0], SIDE)?;
    let simple = [Tile { image: Image::Blossom(Variety::First), ..open[0] }];
    let simple = draw_linear(season, frost_simple, &simple, window, (SIDE, SUPER), 1.0)?;
    save_master(&out.join("frost-simple.png"), &simple[0], SIDE)?;
    let sway: Vec<String> = SWAY.iter().map(ToString::to_string).collect();
    let manifest = format!(
        "# The masters of the Amiga flowers: the `amiga` example of `hirahira_render` draws them,\n\
         # `hirahira_assets::amiga::masters` reads them.\n\
         format hirahira-amiga-masters {MASTERS_VERSION}\n\
         tile {SIDE}\n\
         supersampling {SUPER}\n\
         pixels png rgba16 linear premultiplied\n\
         sway {}\n",
        sway.join(" ")
    );
    std::fs::write(out.join("masters.txt"), manifest)?;
    println!("{}", out.join("masters.txt").display());
    Ok(())
}

/// A tile as a 16-bit RGBA PNG, in linear light with premultiplied alpha.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "between 0 and 65535")]
fn save_master(path: &Path, pixels: &[Linear], side: u32) -> Result<(), Box<dyn std::error::Error>> {
    let words: Vec<u16> = pixels
        .iter()
        .flat_map(|pixel| {
            let alpha = pixel[3].clamp(0.0, 1.0);
            pixel.map(|channel| (channel.clamp(0.0, alpha) * 65535.0).round() as u16)
        })
        .collect();
    let image = image::ImageBuffer::<image::Rgba<u16>, _>::from_raw(side, side, words)
        .ok_or("the tile does not have the right size")?;
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let encoder = image::codecs::png::PngEncoder::new_with_quality(
        file,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::Adaptive,
    );
    image.write_with_encoder(encoder)?;
    println!("{}", path.display());
    Ok(())
}

/// The smallest window in which the field is at least `drawn` pixels wide plus a margin, with the
/// cell and the field's edges on whole pixels: so the tiles start on a pixel.
#[allow(clippy::cast_precision_loss, reason = "small numbers")]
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

/// The season's tiles `tiles`, drawn with the rigs `rigs`, two per snapshot, in tiles of `side`
/// pixels drawn `factor` times larger and squeezed by `squeeze` horizontally before turning them:
/// linear light with premultiplied alpha.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "inside the window"
)]
pub(crate) fn draw_linear(
    season: Season,
    rigs: Rigs,
    tiles: &[Tile],
    (width, height): (u32, u32),
    (side, factor): (u32, u32),
    squeeze: f32,
) -> Result<Vec<Vec<Linear>>, Box<dyn std::error::Error>> {
    let drawn_side = side * factor;
    let layout = Layout::new(width, height);
    let shot = |sprites: Vec<Sprite>, shade: u8| {
        hirahira_render::snapshot_in(
            (&Plain(shade), rigs),
            &scene(season, sprites),
            (None, None, None),
            width,
            height,
        )
    };
    let (under_black, under_white) = (shot(Vec::new(), 0)?, shot(Vec::new(), 255)?);
    let scale = drawn_side as f32 / layout.cell * ROOM;
    let mut drawn = Vec::new();
    for pair in tiles.chunks(ROWS.len()) {
        let sprites: Vec<Sprite> = pair
            .iter()
            .zip(ROWS)
            .map(|(tile, row)| Sprite {
                scale_x: scale * squeeze,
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
                    let [r, g, b, a] = unmix(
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
            drawn.push(supersample(&big, side, factor));
        }
    }
    Ok(drawn)
}

/// The large tile, `side` times `factor` pixels, reduced by `factor`: the average in linear light
/// with premultiplied alpha.
#[allow(clippy::cast_precision_loss, reason = "small numbers")]
fn supersample(big: &[Linear], side: u32, factor: u32) -> Vec<Linear> {
    let samples = (factor * factor) as f32;
    let mut pixels = Vec::with_capacity((side * side) as usize);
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
            pixels.push(sum.map(|value| value / samples));
        }
    }
    pixels
}

/// An sRGB channel from 0 to 1 in linear light.
pub(crate) fn to_linear(value: f32) -> f32 {
    if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
}

/// The colour and the alpha of a pixel drawn over two different backgrounds: `f = a·c + (1 − a)·b`.
pub(crate) fn unmix(black: &[u8], white: &[u8], under_black: &[u8], under_white: &[u8]) -> [u8; 4] {
    let value = |bytes: &[u8], channel: usize| f32::from(bytes[channel]) / 255.0;
    let (mut spread, mut seen) = (0.0, 0.0);
    for channel in 0..3 {
        spread += value(white, channel) - value(black, channel);
        seen += value(under_white, channel) - value(under_black, channel);
    }
    let alpha = (1.0 - spread / seen.max(1e-3)).clamp(0.0, 1.0);
    if alpha < 1.0 / 255.0 {
        return [0; 4];
    }
    let colour =
        |channel| to_byte((value(black, channel) - (1.0 - alpha) * value(under_black, channel)) / alpha);
    [colour(0), colour(1), colour(2), to_byte(alpha)]
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "between 0 and 255")]
fn to_byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The season's scene, with white light: on the Amiga the flowers have the same colours in every
/// season.
pub(crate) fn scene(season: Season, sprites: Vec<Sprite>) -> Scene {
    Scene {
        background: Background { season, previous: season, mix: 1.0, tint: [1.0; 3] },
        sprites,
        preview: [PairKinds { pivot: Variety::First, satellite: Variety::Second }; 2],
        preview_morph: [Morph::DONE; 2],
        score: 0,
        best: None,
        chain: 0,
        grey: 0.0,
    }
}

/// The printable ASCII letters with an em of `size` pixels: the coverage and the advances.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "small numbers"
)]
fn font(out: &Path, size: u32) -> Result<(), Box<dyn std::error::Error>> {
    let letters = Letters::new();
    let em = size as f32;
    let (cell_width, cell_height) = (size + size / 3 + 3, (em * 1.3).ceil() as u32);
    let baseline = (em * 0.95).round();
    let pad = 3.0;
    let (width, height) = (16 * cell_width, 6 * cell_height);
    let mut coverage = vec![0_u8; (width * height) as usize];
    let mut metrics = format!("origin {pad} {baseline}\n");
    for code in 0x20_u8..0x7F {
        let character = char::from(code);
        let line = Line::new(&character.to_string(), 0.0);
        writeln!(metrics, "{code} {:.3}", line.width * em * PAL_SQUEEZE)?;
        let Some(&(glyph, _)) = line.letters.first() else { continue };
        let index = u32::from(code - 0x20);
        let (left, top) = ((index % 16) * cell_width, (index / 16) * cell_height);
        // The triangles of the solid part: those with every vertex on the inner side of the fringe.
        let range = letters.ranges[glyph].clone();
        let triangles: Vec<[[f32; 2]; 3]> = letters.indices[range.start as usize..range.end as usize]
            .chunks(3)
            .filter(|corners| corners.iter().all(|&corner| letters.vertices[corner as usize].coverage >= 1.0))
            .map(|corners| {
                corners
                    .iter()
                    .map(|&corner| {
                        let [x, y] = letters.vertices[corner as usize].position;
                        [pad + x * em * PAL_SQUEEZE, baseline - y * em]
                    })
                    .collect::<Vec<_>>()
                    .try_into()
                    .unwrap_or([[0.0; 2]; 3])
            })
            .collect();
        for y in 0..cell_height {
            for x in 0..cell_width {
                let mut inside = 0;
                for sample in 0..SAMPLES * SAMPLES {
                    let point = [
                        x as f32 + ((sample % SAMPLES) as f32 + 0.5) / SAMPLES as f32,
                        y as f32 + ((sample / SAMPLES) as f32 + 0.5) / SAMPLES as f32,
                    ];
                    if triangles.iter().any(|triangle| contains(triangle, point)) {
                        inside += 1;
                    }
                }
                let value = (inside * 255 + (SAMPLES * SAMPLES) / 2) / (SAMPLES * SAMPLES);
                if inside > 0 && (x == 0 || x == cell_width - 1 || y == 0 || y == cell_height - 1) {
                    return Err(format!(
                        "the letter {character} leaves the cell at {x},{y} of {cell_width}x{cell_height}"
                    )
                    .into());
                }
                coverage[((top + y) * width + left + x) as usize] = value as u8;
            }
        }
    }
    save(&out.join(format!("font-{size}.png")), &coverage, width, height, image::ExtendedColorType::L8)?;
    std::fs::write(out.join(format!("font-{size}.txt")), metrics)?;
    Ok(())
}

/// True if the point is inside the triangle, whichever way it winds.
fn contains([a, b, c]: &[[f32; 2]; 3], point: [f32; 2]) -> bool {
    let side = |from: [f32; 2], to: [f32; 2]| {
        (to[0] - from[0]) * (point[1] - from[1]) - (to[1] - from[1]) * (point[0] - from[0])
    };
    let (first, second, third) = (side(*a, *b), side(*b, *c), side(*c, *a));
    (first >= 0.0 && second >= 0.0 && third >= 0.0) || (first <= 0.0 && second <= 0.0 && third <= 0.0)
}

fn save(
    path: &Path,
    pixels: &[u8],
    width: u32,
    height: u32,
    colour: image::ExtendedColorType,
) -> Result<(), Box<dyn std::error::Error>> {
    image::save_buffer(path, pixels, width, height, colour)?;
    println!("{}", path.display());
    Ok(())
}

/// The flowers' rigs for the Amiga's small cells: the catalogue's, except the flowers with fine
/// shapes that get lost at that size, simplified with the same colours.
pub(crate) fn small(blossom: Blossom) -> &'static Rig {
    match blossom.flower().name {
        "asebi" => &ASEBI,
        "fuji" => &FUJI,
        "higanbana" => &HIGANBANA,
        "hagi" => &HAGI,
        "ryū no tama" => &RYU_NO_TAMA,
        _ => &blossom.flower().rig,
    }
}

/// The catalogue flower in the given season and place.
const fn flower(season: usize, slot: usize) -> &'static Rig {
    &hirahira_garden::JAPANESE_GARDEN.seasons[season].flowers[slot].rig
}

/// The colours of element `index` of a catalogue rig, if they are not the petals'.
const fn colours(rig: &Rig, index: usize) -> Palette {
    match rig.whorls[index].fill {
        Fill::Painted(palette) | Fill::Plain(palette) => palette,
        Fill::Petal => panic!("the element has the petals' colours"),
    }
}

const fn one(shape: Shape, at: [f32; 2], turn: f32, length: f32, width: f32) -> Whorl {
    Whorl::single(shape, at, turn, length, width, Fill::Petal)
}

const fn painted(shape: Shape, at: [f32; 2], turn: f32, length: f32, width: f32, palette: Palette) -> Whorl {
    Whorl::single(shape, at, turn, length, width, Fill::Painted(palette))
}

const fn plain(shape: Shape, at: [f32; 2], turn: f32, length: f32, width: f32, palette: Palette) -> Whorl {
    Whorl::single(shape, at, turn, length, width, Fill::Plain(palette))
}

const fn dot(at: [f32; 2], radius: f32, palette: Palette) -> Whorl {
    plain(Shape::Dot, at, 0.0, radius, 1.0, palette)
}

const ASEBI_CATALOGUE: &Rig = flower(0, 3);
const ASEBI_LEAF: Palette = colours(ASEBI_CATALOGUE, 0);
const ASEBI_STEM: Palette = colours(ASEBI_CATALOGUE, 3);

/// The asebi: three large bells in a row instead of seven, hanging from a thick branch under two
/// leaves.
static ASEBI: Rig = Rig {
    palette: ASEBI_CATALOGUE.palette,
    whorls: &[
        painted(Shape::Leaf, [0.0, 0.46], -0.18, 0.56, 0.7, ASEBI_LEAF),
        painted(Shape::Leaf, [0.0, 0.46], 0.18, 0.56, 0.7, ASEBI_LEAF),
        plain(Shape::Filament, [-0.88, 0.4], 0.25, 1.76, 0.1, ASEBI_STEM),
        one(Shape::Urn, [-0.64, 0.4], 0.5, 1.04, 0.48),
        one(Shape::Urn, [0.64, 0.4], 0.5, 1.04, 0.48),
        one(Shape::Urn, [0.0, 0.3], 0.5, 1.1, 0.48),
        dot([-0.64, 0.4], 0.13, ASEBI_STEM),
        dot([0.64, 0.4], 0.13, ASEBI_STEM),
        dot([0.0, 0.3], 0.13, ASEBI_STEM),
    ],
};

const FUJI_CATALOGUE: &Rig = flower(0, 5);
const FUJI_STEM: Palette = colours(FUJI_CATALOGUE, 0);

/// The wisteria: a short, wide raceme, with five knots of large pea-shaped florets instead of
/// eight.
static FUJI: Rig = Rig {
    palette: FUJI_CATALOGUE.palette,
    whorls: &[
        plain(Shape::Filament, [0.0, 1.0], 0.5, 0.3, 0.2, FUJI_STEM),
        one(Shape::Pea, [0.0, -0.88], 0.0, 0.3, 1.05),
        one(Shape::Pea, [-0.23, -0.655], 0.06, 0.36, 1.05),
        one(Shape::Pea, [0.23, -0.655], -0.06, 0.36, 1.05),
        one(Shape::Pea, [0.0, -0.72], 0.0, 0.36, 1.05),
        one(Shape::Pea, [-0.33, -0.391], 0.06, 0.42, 1.05),
        one(Shape::Pea, [0.33, -0.391], -0.06, 0.42, 1.05),
        one(Shape::Pea, [0.0, -0.46], 0.0, 0.42, 1.05),
        one(Shape::Pea, [-0.41, -0.126], 0.06, 0.48, 1.05),
        one(Shape::Pea, [0.41, -0.126], -0.06, 0.48, 1.05),
        one(Shape::Pea, [0.0, -0.2], 0.0, 0.48, 1.05),
        one(Shape::Pea, [-0.47, 0.177], 0.06, 0.52, 1.05),
        one(Shape::Pea, [0.47, 0.177], -0.06, 0.52, 1.05),
        one(Shape::Pea, [0.0, 0.14], 0.0, 0.56, 1.05),
    ],
};

const HIGANBANA_CATALOGUE: &Rig = flower(2, 2);
const HIGANBANA_STAMEN: Palette = colours(HIGANBANA_CATALOGUE, 2);
const HIGANBANA_ANTHER: Palette = colours(HIGANBANA_CATALOGUE, 4);

/// The higanbana: shorter petals and six thick stamens that reach well beyond the whorl.
static HIGANBANA: Rig = Rig {
    palette: HIGANBANA_CATALOGUE.palette,
    whorls: &[
        Whorl::petals(Shape::Ribbon, 6, 0.5, 0.6, 0.3),
        Whorl::petals(Shape::Ribbon, 6, 0.0, 0.68, 0.3),
        Whorl { offset: 0.25, ..Whorl::centre(Shape::Filament, 6, 0.0, 1.0, 0.14, HIGANBANA_STAMEN) },
        Whorl { offset: 0.25, ..Whorl::centre(Shape::Dot, 6, 1.0, 0.1, 1.0, HIGANBANA_ANTHER) },
    ],
};

const HAGI_CATALOGUE: &Rig = flower(2, 5);
const HAGI_STEM: Palette = colours(HAGI_CATALOGUE, 0);
const HAGI_LEAF: Palette = colours(HAGI_CATALOGUE, 5);

/// The hagi: a short branch with a trifoliate leaf and, at the top, a dense cluster of large
/// florets.
static HAGI: Rig = Rig {
    palette: HAGI_CATALOGUE.palette,
    whorls: &[
        plain(Shape::Filament, [-0.7, -0.9], 0.08, 0.8, 0.12, HAGI_STEM),
        plain(Shape::Filament, [-0.58, -0.12], 0.16, 0.5, 0.18, HAGI_STEM),
        painted(Shape::Round, [-0.62, -0.5], 0.08, 0.46, 0.58, HAGI_LEAF),
        painted(Shape::Round, [-0.62, -0.5], 0.56, 0.46, 0.58, HAGI_LEAF),
        painted(Shape::Round, [-0.62, -0.5], 0.32, 0.62, 0.58, HAGI_LEAF),
        one(Shape::Pointed, [-0.44, 0.24], -0.05, 0.5, 0.7),
        one(Shape::Pointed, [-0.44, 0.24], 0.25, 0.5, 0.7),
        one(Shape::Pointed, [-0.2, 0.36], 0.0, 0.52, 0.7),
        one(Shape::Pointed, [-0.2, 0.36], 0.3, 0.52, 0.7),
        one(Shape::Pointed, [0.06, 0.4], 0.08, 0.5, 0.7),
        one(Shape::Pointed, [0.06, 0.4], 0.38, 0.5, 0.7),
        one(Shape::Pointed, [0.32, 0.36], 0.18, 0.46, 0.7),
        one(Shape::Pointed, [0.32, 0.36], 0.46, 0.46, 0.7),
        one(Shape::Pointed, [0.56, 0.26], 0.26, 0.42, 0.7),
        one(Shape::Pointed, [0.56, 0.26], 0.52, 0.42, 0.7),
        one(Shape::Pointed, [-0.2, 0.2], 0.62, 0.42, 0.7),
        one(Shape::Pointed, [0.1, 0.22], 0.58, 0.4, 0.7),
    ],
};

const RYU_CATALOGUE: &Rig = flower(3, 1);
const RYU_LEAF: Palette = colours(RYU_CATALOGUE, 0);
const RYU_GLINT: Palette = colours(RYU_CATALOGUE, 10);

/// The ophiopogon berries: three wide blades of grass and three large berries instead of five.
static RYU_NO_TAMA: Rig = Rig {
    palette: RYU_CATALOGUE.palette,
    whorls: &[
        painted(Shape::Leaf, [0.0, -0.95], -0.12, 1.6, 0.24, RYU_LEAF),
        painted(Shape::Leaf, [0.0, -0.95], 0.0, 1.85, 0.24, RYU_LEAF),
        painted(Shape::Leaf, [0.0, -0.95], 0.12, 1.6, 0.24, RYU_LEAF),
        one(Shape::Dot, [-0.3, 0.26], 0.0, 0.36, 1.0),
        one(Shape::Dot, [0.32, 0.1], 0.0, 0.38, 1.0),
        one(Shape::Dot, [-0.02, -0.32], 0.0, 0.38, 1.0),
        dot([-0.42, 0.38], 0.1, RYU_GLINT),
        dot([0.2, 0.22], 0.1, RYU_GLINT),
        dot([-0.14, -0.2], 0.1, RYU_GLINT),
    ],
};

/// The Amiga's ice tones (`hirahira_assets::amiga::palette::ICE`), lightest first.
const ICE: [Rgb; 3] = [[236, 244, 250], [176, 204, 228], [88, 112, 140]];
/// The white of the crystals.
const SNOW: Rgb = [255, 255, 255];
const fn flat(colour: Rgb) -> Palette {
    Palette { base: colour, middle: colour, tip: colour }
}

/// A simpler frost, which reduces well to a 40-pixel cell: a closed bud pointing up between two
/// petals, the left one in the light and white with frost, the right one in shadow with the ball
/// of ice, and one large crystal. Four flat tones, the three of the Amiga's ice and white, without
/// brush strokes or edge: every part is smooth (`Fill::Plain`). Apart from the tips of the
/// crystal, no part is narrower than 0.22 flower units, that is 4 pixels in the cell. The game
/// uses it only if it is chosen (`hirahira-assets amiga --frost simple`): it is a proposal to
/// compare with `FROST`.
pub(crate) const FROST_SIMPLE: Rig = Rig {
    palette: Palette { base: ICE[2], middle: ICE[1], tip: ICE[0] },
    whorls: &[
        // The ball of ice at the base, in shadow.
        Whorl::single(Shape::Dot, [0.0, -0.5], 0.0, 0.6, 1.0, Fill::Plain(flat(ICE[2]))),
        // The closed bud, in the middle tone: its tip shows between the two petals.
        Whorl::single(Shape::Pointed, [0.0, -0.5], 0.0, 1.46, 0.66, Fill::Plain(flat(ICE[1]))),
        // The right petal, in shadow.
        Whorl::single(Shape::Scale, [0.12, -0.86], 0.06, 1.3, 0.66, Fill::Plain(flat(ICE[2]))),
        // The left petal, in the light, white with frost.
        Whorl::single(Shape::Scale, [-0.12, -0.86], -0.06, 1.3, 0.66, Fill::Plain(flat(ICE[0]))),
        // A single crystal, large, on the petal in shadow.
        Whorl::single(Shape::Star, [0.4, -0.32], 0.0, 0.4, 1.0, Fill::Plain(flat(SNOW))),
    ],
};

/// The simple frost's rig in place of every flower: so the renderer draws it like a flower.
pub(crate) const fn frost_simple(_: Blossom) -> &'static Rig {
    &FROST_SIMPLE
}
