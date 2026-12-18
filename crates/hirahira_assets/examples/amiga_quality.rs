//! Where the Amiga assets lose quality: rebuilds, stage by stage, the chain that takes
//! each asset from the source to the hires screen, with the same functions as `hirahira-assets amiga`,
//! and measures each step against the ideal reference and against the stage before.
//!
//! `cargo run --release -p hirahira_assets --example amiga_quality -- assets/art assets/build/amiga
//! assets/build/amiga-quality`
//!
//! Reads the full-quality masters from `<out>/masters`, which the example
//! `amiga_masters` of `hirahira_render` draws, the assets written in `<amiga assets>` (to check that
//! the rebuilt chain gives the same bytes) and writes into `<out>`:
//!
//! - `ideals/`: the ideal references at the final size, in full colour and with the alpha;
//! - `stages/<family>/`: each stage as an image, and the heat map of its difference
//!   from the reference;
//! - `boards/`: the comparison boards, enlarged to the pixel;
//! - `measures.md` and `measures.csv`: the measures of each stage and the ranking of the steps.
//!
//! The names, the stages and the measures are explained in `assets/build/amiga-quality/README.md`.
//! Everything is deterministic: the same input files give the same bytes.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines,
    reason = "measures and coordinates of small images; an example read from top to bottom"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use hirahira_assets::amiga::backdrop;
use hirahira_assets::amiga::blossoms::{self, Backing, Pixel, SHOWN, Shrunk};
use hirahira_assets::amiga::colour::{Lab, Rgb, lab, linear, nearest, oklab, rgb, rgb_of};
use hirahira_assets::amiga::copper::{self, GROUP, STRENGTH, Target, row};
use hirahira_assets::amiga::layout::{EMA, FIELD, SCREEN_HEIGHT, SCREEN_WIDTH};
use hirahira_assets::amiga::masters::{Frost, Masters, shrink_tile};
use hirahira_assets::amiga::mount::mount;
use hirahira_assets::amiga::palette::{ROUNDS, interface, screen_inks};
use hirahira_assets::amiga::quality::{
    HEAT, Linear, Summary, ZONES, Zone, ZoneLoss, blur, by_zone, deltas, game_distance, heat, merge, over,
    resize, summary, text_width, unique, write, zones,
};
use hirahira_assets::amiga::quantize::{Group, median_cut, refine_groups};
use hirahira_assets::amiga::resample::Filter;
use hirahira_assets::amiga::{
    BLOSSOM_CELL, BLOSSOM_FILTER, blossom_cells, digits, dress, painting, paintings, seasons, shifts, statics,
};
use hirahira_garden::JAPANESE_GARDEN;
use image::imageops::FilterType;
use image::{RgbImage, RgbaImage};

#[path = "../../../amiga/hirahira-amiga/src/unpack.rs"]
#[allow(dead_code, reason = "unpack is enough here: unpack_rows is for the game and is tested in pack.rs")]
mod unpack;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const WIDTH: usize = SCREEN_WIDTH as usize;
const HEIGHT: usize = SCREEN_HEIGHT as usize;
/// The side of a flower cell.
const SIDE: usize = BLOSSOM_CELL as usize;
/// The side of a tile of the full-quality masters: sixteen cells.
const MASTER: u32 = 16 * BLOSSOM_CELL as u32;
/// The rows of the flower sheet: the six frames.
const FRAMES: usize = 6;
/// The frame names, for the tables.
const FRAME_NAMES: [&str; FRAMES] = ["open", "open 2/3", "open 1/3", "bud", "turned 30°", "turned 60°"];
/// The colours of the pair in the sprite bank (`PAIR_SLOTS` in `sprites.rs`).
const PAIR_SLOTS: usize = 13;
/// The reserved bloom colours (`BLOOM_COUNT` in the game's `copper.rs`).
const BLOOM_SLOTS: usize = 8;
/// The share of pixels from which a colour counts for the tones of a flower (`tones_of` in `app.rs`).
const TONE_SHARE: u32 = 3;
/// The field row from which the flowers are put on the painting for the screen stage.
const SCREEN_ROW: usize = 3;
/// The alpha from which a pixel counts in the measures.
const COUNTED: f32 = 0.01;
/// The 4 × 4 Bayer matrix, for ordered dithering.
const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

// ---------------------------------------------------------------------------------------------
// Images

/// An image in linear light with premultiplied alpha.
#[derive(Clone, Debug, PartialEq)]
struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<Linear>,
}

impl Picture {
    fn empty(width: usize, height: usize) -> Self {
        Self { width, height, pixels: vec![[0.0; 4]; width * height] }
    }

    fn opaque(width: usize, height: usize, colours: impl IntoIterator<Item = [f32; 3]>) -> Self {
        let pixels: Vec<Linear> = colours.into_iter().map(|[r, g, b]| [r, g, b, 1.0]).collect();
        assert_eq!(pixels.len(), width * height);
        Self { width, height, pixels }
    }

    /// From 8-bit sRGB with the alpha not premultiplied.
    fn from_rgba(image: &RgbaImage) -> Self {
        let pixels = image
            .pixels()
            .map(|pixel| {
                let [r, g, b, a] = pixel.0;
                let alpha = f32::from(a) / 255.0;
                let [r, g, b] = linear([r, g, b]);
                [r * alpha, g * alpha, b * alpha, alpha]
            })
            .collect();
        Self { width: image.width() as usize, height: image.height() as usize, pixels }
    }

    fn alpha(&self) -> Vec<f32> {
        self.pixels.iter().map(|pixel| pixel[3]).collect()
    }

    fn composite(&self, under: &[[f32; 3]]) -> Vec<[f32; 3]> {
        self.pixels.iter().zip(under).map(|(pixel, under)| over(*pixel, *under)).collect()
    }

    /// 8-bit sRGB with the alpha not premultiplied, to save it.
    fn rgba(&self) -> RgbaImage {
        let pixels = self
            .pixels
            .iter()
            .flat_map(|&[r, g, b, a]| {
                if a <= 0.0 {
                    return [0; 4];
                }
                let [r, g, b] = rgb([r / a, g / a, b / a]);
                [r, g, b, hirahira_assets::amiga::colour::byte(a)]
            })
            .collect();
        RgbaImage::from_raw(self.width as u32, self.height as u32, pixels).unwrap_or_default()
    }

    fn crop(&self, x: usize, y: usize, width: usize, height: usize) -> Self {
        let mut pixels = Vec::with_capacity(width * height);
        for row in y..y + height {
            pixels.extend_from_slice(&self.pixels[row * self.width + x..row * self.width + x + width]);
        }
        Self { width, height, pixels }
    }

    fn paste(&mut self, x: usize, y: usize, other: &Self) {
        for row in 0..other.height {
            let to = (y + row) * self.width + x;
            self.pixels[to..to + other.width]
                .copy_from_slice(&other.pixels[row * other.width..(row + 1) * other.width]);
        }
    }

    /// A round tile reduced by `factor` with the exact area, narrowed by 15/16 like the cells.
    fn boxed(&self, factor: usize) -> Self {
        self.squeezed(factor, Filter::Area)
    }

    /// A round tile reduced by `factor` with the filter `filter`, narrowed by 15/16 like the
    /// cells ([`shrink_tile`]).
    fn squeezed(&self, factor: usize, filter: Filter) -> Self {
        let side = self.width / factor;
        let pixels = shrink_tile(&self.pixels, self.width as u32, side as u16, filter);
        Self { width: side, height: side, pixels }
    }

    fn lanczos(&self, factor: usize) -> Self {
        self.squeezed(factor, Filter::Lanczos3)
    }
}

fn labs(colours: &[[f32; 3]]) -> Vec<Lab> {
    colours.iter().map(|colour| oklab(*colour)).collect()
}

fn srgb(colours: &[[f32; 3]]) -> Vec<Rgb> {
    colours.iter().map(|colour| rgb(*colour)).collect()
}

fn opaque_from(colour: Rgb) -> Linear {
    let [r, g, b] = linear(colour);
    [r, g, b, 1.0]
}

fn save_rgba(path: &Path, image: &RgbaImage) -> Result<()> {
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let encoder = image::codecs::png::PngEncoder::new_with_quality(
        file,
        image::codecs::png::CompressionType::Best,
        image::codecs::png::FilterType::Adaptive,
    );
    image::ImageEncoder::write_image(
        encoder,
        image.as_raw(),
        image.width(),
        image.height(),
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(())
}

fn save_rgb(path: &Path, image: &RgbImage) -> Result<()> {
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let encoder = image::codecs::png::PngEncoder::new_with_quality(
        file,
        image::codecs::png::CompressionType::Best,
        image::codecs::png::FilterType::Adaptive,
    );
    image::ImageEncoder::write_image(
        encoder,
        image.as_raw(),
        image.width(),
        image.height(),
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Families, stages and measures

/// A stage of a family's chain.
struct Stage {
    /// The file name, with the stage number.
    slug: String,
    /// The label on the boards, short.
    label: String,
    /// What this step does, for the tables.
    what: String,
    picture: Picture,
    /// The background the stage is seen on.
    under: Vec<[f32; 3]>,
    /// The background the reference is seen on when it is compared with this stage.
    ideal_under: Vec<[f32; 3]>,
    /// The stage before, if any.
    previous: Option<usize>,
    /// True for the steps of the real chain, false for the proposed variants.
    chain: bool,
    /// True for the intended steps: they change the image on purpose (the veil, the outline, the retouch).
    deliberate: bool,
}

/// A family of assets: the stages, the first is the ideal reference.
struct Family {
    name: String,
    title: String,
    stages: Vec<Stage>,
    /// The pixels that count in the measures; if missing, those that have alpha in some stage.
    counted: Option<Vec<bool>>,
    /// The boards: name, enlargement, stages to show, stages whose heat map to show
    /// and the crops (name, x, y, width, height).
    boards: Vec<Board>,
}

struct Board {
    name: String,
    scale: u32,
    stages: Vec<usize>,
    heats: Vec<usize>,
    crops: Vec<(String, [usize; 4])>,
}

/// The measures of a stage.
#[derive(Clone)]
struct Measure {
    family: String,
    slug: String,
    label: String,
    what: String,
    ideal: Summary,
    previous: Option<Summary>,
    /// How much the mean difference from the reference grows compared with the stage before.
    marginal: Option<f32>,
    colours: usize,
    zones: [ZoneLoss; 4],
    chain: bool,
    deliberate: bool,
}

fn stage(
    slug: &str,
    label: &str,
    what: &str,
    picture: Picture,
    under: &[[f32; 3]],
    previous: Option<usize>,
) -> Stage {
    Stage {
        slug: slug.to_owned(),
        label: label.to_owned(),
        what: what.to_owned(),
        picture,
        under: under.to_vec(),
        ideal_under: under.to_vec(),
        previous,
        chain: true,
        deliberate: false,
    }
}

/// Measures the stages of a family, writes their images and boards.
fn analyse(family: &Family, out: &Path) -> Result<Vec<Measure>> {
    let ideal = &family.stages[0];
    let width = ideal.picture.width;
    let ideal_lab = labs(&ideal.picture.composite(&ideal.under));
    let zones = zones(&ideal_lab, &ideal.picture.alpha(), width);
    let counted = family.counted.clone().unwrap_or_else(|| {
        (0..ideal.picture.pixels.len())
            .map(|at| family.stages.iter().any(|stage| stage.picture.pixels[at][3] > COUNTED))
            .collect()
    });
    let folder = out.join("stages").join(&family.name);
    let mut measures: Vec<Measure> = Vec::new();
    let mut shown = Vec::new();
    let mut ideal_deltas = Vec::new();
    for (index, stage) in family.stages.iter().enumerate() {
        let seen = stage.picture.composite(&stage.under);
        let seen_lab = labs(&seen);
        let reference = if stage.ideal_under == ideal.under {
            ideal_lab.clone()
        } else {
            labs(&ideal.picture.composite(&stage.ideal_under))
        };
        let to_ideal = deltas(&reference, &seen_lab);
        let pick =
            |values: &[f32]| summary(values.iter().zip(&counted).filter(|(_, c)| **c).map(|(v, _)| *v));
        let previous = stage.previous.map(|index| {
            let before = labs(&family.stages[index].picture.composite(&stage.ideal_under));
            pick(&deltas(&before, &seen_lab))
        });
        let colours = unique(
            stage
                .picture
                .rgba()
                .pixels()
                .zip(&counted)
                .filter(|(pixel, counted)| **counted && pixel.0[3] > 0)
                .map(|(pixel, _)| pixel.0),
        );
        let ideal_summary = pick(&to_ideal);
        let marginal = stage.previous.map(|index| ideal_summary.mean - measures[index].ideal.mean);
        measures.push(Measure {
            family: family.name.clone(),
            slug: stage.slug.clone(),
            label: stage.label.clone(),
            what: stage.what.clone(),
            ideal: ideal_summary,
            previous,
            marginal,
            colours,
            zones: by_zone(&to_ideal, &zones, &counted),
            chain: stage.chain,
            deliberate: stage.deliberate,
        });
        save_rgba(&folder.join(format!("{}.png", stage.slug)), &stage.picture.rgba())?;
        if index > 0 {
            save_rgb(&folder.join(format!("{}-heat.png", stage.slug)), &heat_image(&to_ideal, width))?;
        }
        shown.push(srgb(&seen));
        ideal_deltas.push(to_ideal);
    }
    for board in &family.boards {
        let image = draw_board(family, board, &shown, &ideal_deltas, &counted);
        save_rgb(&out.join("boards").join(format!("{}.png", board.name)), &image)?;
    }
    Ok(measures)
}

fn heat_image(deltas: &[f32], width: usize) -> RgbImage {
    let height = deltas.len() / width;
    RgbImage::from_fn(width as u32, height as u32, |x, y| {
        image::Rgb(heat(deltas[y as usize * width + x as usize]))
    })
}

const INK: Rgb = [232, 228, 218];
const DIM: Rgb = [150, 146, 140];
const BACK: Rgb = [28, 27, 26];

/// A board: at the top the title and the heat scale, then for each crop a row with the
/// stages from left to right and the heat maps, each with the mean difference from the
/// reference in the crop.
fn draw_board(
    family: &Family,
    board: &Board,
    shown: &[Vec<Rgb>],
    deltas: &[Vec<f32>],
    counted: &[bool],
) -> RgbImage {
    let width = family.stages[0].picture.width;
    let scale = board.scale;
    let gap = 12_u32;
    let label = 2_u32;
    let columns: Vec<(String, Option<usize>, Option<usize>)> = board
        .stages
        .iter()
        .map(|&index| (family.stages[index].label.clone(), Some(index), None))
        .chain(
            board
                .heats
                .iter()
                .map(|&index| (format!("heat {}", family.stages[index].label), None, Some(index))),
        )
        .collect();
    let tile_width = board.crops.iter().map(|(_, [_, _, w, _])| *w as u32 * scale).max().unwrap_or(0);
    let column_width =
        tile_width.max(columns.iter().map(|(name, _, _)| text_width(name, label)).max().unwrap_or(0));
    let title_height = 7 * 3 + 2 * gap + 7 * label + gap;
    let row_heights: Vec<u32> = board
        .crops
        .iter()
        .map(|(_, [_, _, _, h])| 7 * label + 6 + *h as u32 * scale + 6 + 7 * label + gap)
        .collect();
    let image_width = gap + columns.len() as u32 * (column_width + gap);
    let image_height = title_height + 7 * label + gap + row_heights.iter().sum::<u32>();
    let mut image = RgbImage::from_pixel(image_width.max(600), image_height, image::Rgb(BACK));
    write(&mut image, (gap, gap), &family.title, 3, INK);
    // The heat scale.
    let mut x = gap;
    let y = gap + 7 * 3 + gap;
    write(&mut image, (x, y), "heat: ΔE oklab x100", label, DIM);
    x += text_width("heat: ΔE oklab x100 ", label);
    for (value, colour) in HEAT {
        for dy in 0..7 * label {
            for dx in 0..7 * label {
                image.put_pixel(x + dx, y + dy, image::Rgb(colour));
            }
        }
        x += 7 * label + 4;
        let text = format!("{value}");
        write(&mut image, (x, y), &text, label, DIM);
        x += text_width(&text, label) + 10;
    }
    // The column headers.
    let mut y = title_height;
    for (index, (name, _, _)) in columns.iter().enumerate() {
        write(&mut image, (gap + index as u32 * (column_width + gap), y), name, label, INK);
    }
    y += 7 * label + gap;
    for ((crop_name, [cx, cy, cw, ch]), height) in board.crops.iter().zip(&row_heights) {
        write(&mut image, (gap, y), crop_name, label, DIM);
        let top = y + 7 * label + 6;
        for (index, (_, stage, heat_of)) in columns.iter().enumerate() {
            let left = gap + index as u32 * (column_width + gap);
            let source = stage.or(*heat_of).unwrap_or(0);
            let mut total = (0.0_f32, 0_usize);
            for dy in 0..*ch {
                for dx in 0..*cw {
                    let at = (cy + dy) * width + cx + dx;
                    if counted[at] {
                        total = (total.0 + deltas[source][at], total.1 + 1);
                    }
                    let colour = if stage.is_some() { shown[source][at] } else { heat(deltas[source][at]) };
                    for sy in 0..scale {
                        for sx in 0..scale {
                            image.put_pixel(
                                left + dx as u32 * scale + sx,
                                top + dy as u32 * scale + sy,
                                image::Rgb(colour),
                            );
                        }
                    }
                }
            }
            let caption = if source == 0 && stage.is_some() {
                "reference".to_owned()
            } else {
                format!("ΔE {:.1}", total.0 / total.1.max(1) as f32)
            };
            write(&mut image, (left, top + *ch as u32 * scale + 6), &caption, label, DIM);
        }
        y += height;
    }
    image
}

// ---------------------------------------------------------------------------------------------
// Sources

/// A painting read back from a `.hhp`: colours 0–23, the sets and the indices.
struct Hhp {
    statics: Vec<Rgb>,
    sets: Vec<Vec<Rgb>>,
    pixels: Vec<u8>,
}

fn word(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_be_bytes([bytes[at], bytes[at + 1]]))
}

fn long(bytes: &[u8], at: usize) -> usize {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize
}

impl Hhp {
    fn read(path: &Path) -> Result<Self> {
        let file = std::fs::read(path)?;
        if &file[..4] != b"HHPN" || word(&file, 4) != 1 {
            return Err(format!("{}: not an HHPN 1", path.display()).into());
        }
        let colour = |at: usize| [file[at], file[at + 1], file[at + 2]];
        let statics = (0..24).map(|index| colour(24 + 3 * index)).collect();
        let sets = (0..word(&file, 14))
            .map(|set| (0..16).map(|index| colour(96 + 3 * (16 * set + index))).collect())
            .collect();
        let mut pixels = vec![0; WIDTH * HEIGHT];
        if unpack::unpack(&file[912..912 + long(&file, 20)], &mut pixels) != Some(pixels.len()) {
            return Err(format!("{}: the stream does not decode", path.display()).into());
        }
        Ok(Self { statics, sets, pixels })
    }

    fn colour(&self, x: usize, y: usize) -> Rgb {
        let index = usize::from(self.pixels[y * WIDTH + x]);
        if index < 32 {
            return self.statics.get(index).copied().unwrap_or([0; 3]);
        }
        let place = (index - 32) / GROUP;
        self.sets[row(y).0[place]][(index - 32) % GROUP]
    }

    fn screen(&self) -> Vec<[f32; 3]> {
        (0..WIDTH * HEIGHT).map(|at| linear(self.colour(at % WIDTH, at / WIDTH))).collect()
    }
}

/// The tile (`column`, `row`) of a full-quality master.
fn tile(master: &RgbaImage, column: u32, row: u32) -> Picture {
    let cut = image::imageops::crop_imm(master, column * MASTER, row * MASTER, MASTER, MASTER).to_image();
    Picture::from_rgba(&cut)
}

fn has_alpha(picture: &Picture) -> bool {
    picture.pixels.iter().any(|pixel| pixel[3] > 0.0)
}

/// A season's painting, in full colour: reduced, with the veil and the shadow, and the mount.
struct Screen {
    name: String,
    /// The cropped painting, at full resolution, in linear light, and its size.
    cut: (Vec<[f32; 3]>, usize, usize),
    /// The crop in the original painting: x, y, width, height, and the size of the original.
    crop: ([u32; 4], (u32, u32)),
    /// The unique colours of the original painting.
    original_colours: usize,
    reduced: Vec<[f32; 3]>,
    shaded: Vec<[f32; 3]>,
    targets: Vec<Target>,
    statics: Vec<Rgb>,
    hhp: Hhp,
}

impl Screen {
    /// The colour the reference wants in each pixel: the painting with the veil, the mount in its
    /// own colours, ink and paper in the fixed colours.
    fn ideal(&self) -> Vec<[f32; 3]> {
        self.targets
            .iter()
            .zip(&self.shaded)
            .map(|(target, shaded)| match target {
                Target::Painted(_) => *shaded,
                Target::Mount(colour) => linear(rgb_of(*colour)),
                Target::Fixed(index) => linear(self.statics[usize::from(*index)]),
            })
            .collect()
    }

    /// The mean colour of the veil over the field, in linear light: the flowers' background in the measures.
    fn veil(&self) -> [f32; 3] {
        let mut sum = [0.0_f64; 3];
        let mut count = 0.0;
        for y in FIELD.y..FIELD.bottom() {
            for x in FIELD.x..FIELD.right() {
                let pixel = self.shaded[y as usize * WIDTH + x as usize];
                for axis in 0..3 {
                    sum[axis] += f64::from(pixel[axis]);
                }
                count += 1.0;
            }
        }
        sum.map(|value| (value / count) as f32)
    }
}

// ---------------------------------------------------------------------------------------------

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [art, build, out] = arguments.as_slice() else {
        return Err("usage: amiga_quality <art> <amiga assets> <out>".into());
    };
    let (art, build, out) = (PathBuf::from(art), PathBuf::from(build), PathBuf::from(out));
    let masters_dir = out.join("masters");
    let mut measures = Vec::new();
    let mut notes = String::new();

    // The flower sources: the 1280 masters reduced as the exporter does.
    let masters = Masters::open(&art.join("amiga").join("masters"))?;
    let models = masters.shrink(BLOSSOM_CELL, BLOSSOM_FILTER, Frost::Retouched)?;
    let frost_tones = blossoms::retouch(&models[0].1.frost(), BLOSSOM_CELL);

    // The paintings: reduced, veiled, with the mount, and the written ones.
    let shifts = shifts(&art)?;
    let mount = mount();
    let mut screens = Vec::new();
    for path in paintings(&art)? {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let source = painting(&art, &name, &path)?;
        let shift = shifts.iter().find(|(painting, _)| *painting == name).map_or(0.0, |(_, shift)| *shift);
        let dress = dress(&name);
        let reduced = backdrop::reduce(&source, shift);
        let shaded = backdrop::shade(&reduced, &mount, dress.veil);
        let interface = interface(&dress);
        let targets = backdrop::targets(&shaded, &mount, &interface);
        let hhp = Hhp::read(&build.join(format!("{name}.hhp")))?;
        let [x, y, w, h] = {
            let (x, y, w, h) = backdrop::crop(source.width(), source.height(), shift);
            [x, y, w, h]
        };
        let cut: Vec<[f32; 3]> = (0..h)
            .flat_map(|row| (0..w).map(move |column| (column, row)))
            .map(|(column, row)| linear(source.get_pixel(x + column, y + row).0))
            .collect();
        let original_colours = unique(source.pixels().map(|pixel| pixel.0));
        screens.push(Screen {
            name,
            cut: (cut, w as usize, h as usize),
            crop: ([x, y, w, h], (source.width(), source.height())),
            original_colours,
            reduced,
            shaded,
            targets,
            statics: Vec::new(),
            hhp,
        });
    }
    // The full-colour cells over the season's field, their fixed colours and the sheets,
    // checked against the written files.
    let backings: Vec<Backing> = seasons()
        .iter()
        .map(|season| {
            screens
                .iter()
                .find(|screen| screen.name == format!("garden-{season}"))
                .map_or(Backing::plain([60, 70, 50]), |screen| Backing::field(&screen.shaded))
        })
        .collect();
    let cells_all = blossom_cells(&masters, &backings, Frost::Retouched)?;
    let statics = statics(&cells_all);
    let mut sheets = Vec::new();
    for ((season, cells), colours) in cells_all.iter().zip(&statics) {
        let palette: Vec<Lab> = colours.iter().map(|colour| lab(*colour)).collect();
        let sheet = cells.sheet(&palette);
        let same = std::fs::read(build.join(format!("blossoms-{season}.hhs")))? == sheet.chunky();
        writeln!(
            notes,
            "- `blossoms-{season}.hhs` rebuilt by the chain: {}",
            if same { "identical byte for byte" } else { "DIFFERENT" }
        )?;
        sheets.push(sheet);
    }
    for screen in &mut screens {
        screen.statics.clone_from(&statics[hirahira_assets::amiga::season_of(&screen.name)]);
    }
    let screen_of = |season: &str| screens.iter().find(|screen| screen.name == format!("garden-{season}"));

    // The flowers, season by season.
    let mut ideals = Vec::new();
    let mut frame_rows: Vec<(String, [[f32; FRAMES]; 3])> = Vec::new();
    let mut slot_rows: Vec<String> = Vec::new();
    let mut bloom_rows: Vec<String> = Vec::new();
    let mut step_rows: Vec<String> = Vec::new();
    let mut variant_rows: Vec<String> = Vec::new();
    for (index, (season, cells)) in models.iter().enumerate() {
        let screen = screen_of(season).ok_or("the season's painting is missing")?;
        let catalogue =
            image::open(masters_dir.join(format!("blossoms-{season}-catalogue.png")))?.into_rgba8();
        let amiga = image::open(masters_dir.join(format!("blossoms-{season}-amiga.png")))
            .ok()
            .map(image::DynamicImage::into_rgba8);
        let size = 6 * SIDE;
        let (mut ideal, mut simple, mut boxed) =
            (Picture::empty(size, size), Picture::empty(size, size), Picture::empty(size, size));
        for frame in 0..FRAMES as u32 {
            for slot in 0..6_u32 {
                let wanted = tile(&catalogue, slot, frame);
                let own = amiga
                    .as_ref()
                    .map(|amiga| tile(amiga, slot, frame))
                    .filter(has_alpha)
                    .unwrap_or_else(|| wanted.clone());
                let (x, y) = (slot as usize * SIDE, frame as usize * SIDE);
                ideal.paste(x, y, &wanted.lanczos(16));
                simple.paste(x, y, &own.lanczos(16));
                boxed.paste(x, y, &own.boxed(16));
            }
        }
        if index == 0 {
            ideals.push(("frost".to_owned(), tile(&catalogue, 0, 6).lanczos(16)));
        }
        let model = shrunk_picture(cells).crop(0, 0, size, size);
        // The full-colour cells without the outline: the mask decided on the background, the
        // halftones.
        let full = &cells_all[index].1;
        let flower_at = |at: usize| match full.pixels[(at / size) * full.width() + at % size] {
            Pixel::Flower(colour) => Some(colour),
            _ => None,
        };
        let threshold = Picture {
            width: size,
            height: size,
            pixels: (0..size * size)
                .map(|at| flower_at(at).map_or([0.0; 4], |colour| opaque_from(rgb_of(colour))))
                .collect(),
        };
        let palette: Vec<Lab> = statics[index].iter().map(|colour| lab(*colour)).collect();
        let fixed = Picture {
            width: size,
            height: size,
            pixels: (0..size * size)
                .map(|at| {
                    flower_at(at)
                        .map_or([0.0; 4], |colour| opaque_from(statics[index][nearest(&palette, colour)]))
                })
                .collect(),
        };
        let sheet = &sheets[index];
        let sheet_width = usize::from(sheet.width());
        let index_at =
            |x: usize, y: usize| sheet.mask[y * sheet_width + x].then(|| sheet.pixels[y * sheet_width + x]);
        let outlined = Picture {
            width: size,
            height: size,
            pixels: (0..size * size)
                .map(|at| {
                    index_at(at % size, at / size)
                        .map_or([0.0; 4], |colour| opaque_from(statics[index][usize::from(colour)]))
                })
                .collect(),
        };
        // The sprite bank: for each place, with each partner, the 13 colours of the pair.
        let shifted: Vec<Rgb> = std::iter::once([0; 3])
            .chain(statics[index].iter().copied())
            .chain(std::iter::repeat_n([0; 3], 64 - 25))
            .collect();
        let distance = |a: usize, b: usize| game_distance(shifted[a], shifted[b]);
        let usage = |slot: usize, frames: core::ops::Range<usize>| {
            let mut counts = vec![0_u32; 64];
            for frame in frames {
                for y in 0..SIDE {
                    for x in 0..SIDE {
                        if let Some(colour) = index_at(slot * SIDE + x, frame * SIDE + y) {
                            counts[usize::from(colour) + 1] += 1;
                        }
                    }
                }
            }
            counts
        };
        let under = vec![screen.veil(); size * size];
        let remap =
            |slot: usize, frames: core::ops::Range<usize>, target: &[usize]| -> Vec<(usize, Linear)> {
                let mut pixels = Vec::new();
                for frame in frames {
                    for y in 0..SIDE {
                        for x in 0..SIDE {
                            let (px, py) = (slot * SIDE + x, frame * SIDE + y);
                            if let Some(colour) = index_at(px, py) {
                                let goes = target[usize::from(colour) + 1] - 1;
                                pixels.push((py * size + px, opaque_from(statics[index][goes])));
                            }
                        }
                    }
                }
                pixels
            };
        let loss = |pixels: &[(usize, Linear)]| -> f32 {
            let total: f32 = pixels
                .iter()
                .map(|(at, pixel)| {
                    let before = outlined.pixels[*at];
                    hirahira_assets::amiga::quality::delta_e(
                        oklab(over(before, screen.veil())),
                        oklab(over(*pixel, screen.veil())),
                    )
                })
                .sum();
            total / pixels.len().max(1) as f32
        };
        let mut banked = outlined.clone();
        let mut bloom_alone = Picture::empty(size, SIDE);
        let mut bloom_pair = Picture::empty(size, SIDE);
        let names: Vec<&str> =
            JAPANESE_GARDEN.seasons[index].flowers.iter().map(|flower| flower.name).collect();
        for slot in 0..6 {
            let mut worst = (0.0_f32, 0, Vec::new());
            let mut sum = 0.0;
            let mut colours_used = Vec::new();
            for partner in 0..6 {
                let mut counts = usage(slot, 0..FRAMES);
                for (count, more) in counts.iter_mut().zip(usage(partner, 0..FRAMES)) {
                    *count += more;
                }
                colours_used.push(counts.iter().skip(1).filter(|count| **count > 0).count());
                let target = merge(&counts, PAIR_SLOTS, distance);
                let pixels = remap(slot, 0..FRAMES, &target);
                let value = loss(&pixels);
                sum += value;
                if value >= worst.0 {
                    worst = (value, partner, pixels);
                }
            }
            for (at, pixel) in &worst.2 {
                banked.pixels[*at] = *pixel;
            }
            slot_rows.push(format!(
                "| {season} | {} | {} | {}–{} | {:.2} | {:.2} ({}) |",
                slot,
                names[slot],
                colours_used.iter().min().unwrap_or(&0),
                colours_used.iter().max().unwrap_or(&0),
                sum / 6.0,
                worst.0,
                names[worst.1]
            ));
            // The bloom: the group's open flowers in 8 colours, alone and with another kind.
            let alone = merge(&usage(slot, 0..1), BLOOM_SLOTS, distance);
            let alone_pixels = remap(slot, 0..1, &alone);
            let mut worst_pair = (0.0_f32, 0, Vec::new());
            for partner in (0..6).filter(|partner| *partner != slot) {
                let mut counts = usage(slot, 0..1);
                for (count, more) in counts.iter_mut().zip(usage(partner, 0..1)) {
                    *count += more;
                }
                let pixels = remap(slot, 0..1, &merge(&counts, BLOOM_SLOTS, distance));
                let value = loss(&pixels);
                if value >= worst_pair.0 {
                    worst_pair = (value, partner, pixels);
                }
            }
            for (at, pixel) in &alone_pixels {
                bloom_alone.pixels[*at] = *pixel;
            }
            for (at, pixel) in &worst_pair.2 {
                bloom_pair.pixels[*at] = *pixel;
            }
            bloom_rows.push(format!(
                "| {season} | {} | {} | {:.2} | {:.2} ({}) |",
                slot,
                names[slot],
                loss(&alone_pixels),
                worst_pair.0,
                names[worst_pair.1]
            ));
        }
        // The screen: the flowers over the screen painting, from field row SCREEN_ROW.
        let (left, top) = (FIELD.x as usize, FIELD.y as usize + SCREEN_ROW * SIDE);
        let region = |colours: &[[f32; 3]]| -> Vec<[f32; 3]> {
            (0..size * size).map(|at| colours[(top + at / size) * WIDTH + left + at % size]).collect()
        };
        let amiga_screen = screen.hhp.screen();
        let full = region(&screen.shaded);
        let mut on_screen = stage(
            "08-screen",
            "screen",
            "on the screen painting, with the copper colours",
            outlined.clone(),
            &region(&amiga_screen),
            Some(6),
        );
        on_screen.ideal_under = full;
        let mut outline_stage = stage(
            "06-outline",
            "outline",
            "2-pixel outline on the right and below (the `.hhs` file)",
            outlined.clone(),
            &under,
            Some(5),
        );
        outline_stage.deliberate = true;
        let mut simplified = stage(
            "01-amiga-rig",
            "amiga rig",
            "rigs simplified for the Amiga (5 flowers), Lanczos to 40",
            simple,
            &under,
            Some(0),
        );
        simplified.deliberate = true;
        let bank_stage = stage(
            "07-sprite-bank",
            "sprite bank",
            "the falling pair: 13 colours of the sprite bank, with the worst partner",
            banked,
            &under,
            Some(6),
        );
        let family = Family {
            name: format!("blossoms-{season}"),
            title: format!("Flowers, {season}: from the rig to the screen"),
            stages: vec![
                stage(
                    "00-ideal",
                    "ideal",
                    "catalogue rig at 640 px with the brush strokes, Lanczos to 40",
                    ideal.clone(),
                    &under,
                    None,
                ),
                simplified,
                stage(
                    "02-box-from-640",
                    "box from 640",
                    "box filter instead of Lanczos",
                    boxed,
                    &under,
                    Some(1),
                ),
                stage(
                    "03-master",
                    "master 1280",
                    "master at 1280 px with 4 samples per pixel, reduced to 40 with the chain's filter",
                    model,
                    &under,
                    Some(2),
                ),
                stage(
                    "04-alpha",
                    "1-bit alpha",
                    "1-bit alpha decided on the background, with halftones towards the background",
                    threshold,
                    &under,
                    Some(3),
                ),
                stage(
                    "05-fixed-colours",
                    "24 fixed colours",
                    "nearest colour in Oklab among the season's 24 fixed ones",
                    fixed,
                    &under,
                    Some(4),
                ),
                outline_stage,
                bank_stage,
                on_screen,
            ],
            counted: None,
            boards: vec![
                Board {
                    name: format!("blossoms-{season}-open"),
                    scale: 8,
                    stages: (0..9).collect(),
                    heats: vec![4, 5, 8],
                    crops: (0..6)
                        .map(|slot| (format!("{slot} {}", names[slot]), [slot * SIDE, 0, SIDE, SIDE]))
                        .collect(),
                },
                Board {
                    name: format!("blossoms-{season}-frames"),
                    scale: 4,
                    stages: vec![0, 3, 6],
                    heats: vec![6],
                    crops: vec![("rows: open, 2/3, 1/3, bud, 30°, 60°".to_owned(), [0, 0, size, size])],
                },
            ],
        };
        let found = analyse(&family, &out)?;
        // Per flower: the difference of each step from the stage before, over all the frames.
        let seen: Vec<Vec<Lab>> =
            family.stages.iter().map(|stage| labs(&stage.picture.composite(&under))).collect();
        for (slot, name) in names.iter().enumerate().take(6) {
            let inside = |at: usize| (at % size) / SIDE == slot;
            let step = |before: usize, after: usize| {
                let values = (0..size * size)
                    .filter(|&at| inside(at))
                    .filter(|&at| {
                        family.stages[before].picture.pixels[at][3] > COUNTED
                            || family.stages[after].picture.pixels[at][3] > COUNTED
                    })
                    .map(|at| hirahira_assets::amiga::quality::delta_e(seen[before][at], seen[after][at]));
                summary(values).mean
            };
            step_rows.push(format!(
                "| {season} | {slot} | {} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} |",
                name,
                step(0, 1),
                step(2, 3),
                step(3, 4),
                step(4, 5),
                step(5, 6),
                step(0, 6),
            ));
        }
        // Per frame: the mean difference from the reference of three stages.
        let ideal_lab = labs(&ideal.composite(&under));
        let mut rows = [[0.0_f32; FRAMES]; 3];
        for (which, picture) in
            [&family.stages[4].picture, &family.stages[5].picture, &family.stages[6].picture]
                .into_iter()
                .enumerate()
        {
            let seen = labs(&picture.composite(&under));
            let all = deltas(&ideal_lab, &seen);
            for (frame, row) in rows[which].iter_mut().enumerate() {
                let values = (frame * SIDE * size..(frame + 1) * SIDE * size)
                    .filter(|at| ideal.pixels[*at][3] > COUNTED || picture.pixels[*at][3] > COUNTED)
                    .map(|at| all[at]);
                *row = summary(values).mean;
            }
        }
        frame_rows.push((season.clone(), rows));
        measures.extend(found);
        ideals.push((format!("blossoms-{season}"), ideal.clone()));
        // The bloom.
        let open = |picture: &Picture| picture.crop(0, 0, size, SIDE);
        let bloom_under = vec![screen.veil(); size * SIDE];
        let alone = stage(
            "02-bloom-one-kind",
            "bloom 1 kind",
            "the open flowers of one kind in the 8 bloom colours",
            bloom_alone,
            &bloom_under,
            Some(1),
        );
        let family = Family {
            name: format!("bloom-{season}"),
            title: format!("Bloom, {season}: the open flowers in the 8 reserved colours"),
            stages: vec![
                stage("00-ideal", "ideal", "catalogue rig, open", open(&ideal), &bloom_under, None),
                stage(
                    "01-outline",
                    "in the field",
                    "the open flower of the `.hhs` file",
                    open(&outlined),
                    &bloom_under,
                    None,
                ),
                alone,
                stage(
                    "03-bloom-two-kinds",
                    "bloom 2 kinds",
                    "two kinds in the 8 colours, with the worst partner",
                    bloom_pair,
                    &bloom_under,
                    Some(1),
                ),
            ],
            counted: None,
            boards: vec![Board {
                name: format!("bloom-{season}"),
                scale: 8,
                stages: vec![0, 1, 2, 3],
                heats: vec![3],
                crops: (0..6)
                    .map(|slot| (format!("{slot} {}", names[slot]), [slot * SIDE, 0, SIDE, SIDE]))
                    .collect(),
            }],
        };
        measures.extend(analyse(&family, &out)?);
    }

    // The game's frost and the proposed simple frost: same chain.
    let spring = &models[0];
    let catalogue =
        image::open(masters_dir.join(format!("blossoms-{}-catalogue.png", spring.0)))?.into_rgba8();
    let mut frosts = vec![(
        "frost".to_owned(),
        "Frost: from the FROST rig to the screen".to_owned(),
        "rig FROST",
        tile(&catalogue, 0, 6),
        spring.1.frost(),
        frost_tones.clone(),
        sheets[0].clone(),
    )];
    let simple_master = masters_dir.join("frost-simple-catalogue.png");
    if simple_master.exists() {
        let simple = masters.shrink(BLOSSOM_CELL, BLOSSOM_FILTER, Frost::Simple)?;
        let frost = simple[0].1.frost();
        let tones = blossoms::plain_frost(&frost);
        let palette: Vec<Lab> = statics[0].iter().map(|colour| lab(*colour)).collect();
        let outlined = simple[0].1.cells(&tones, &backings[0]).sheet(&palette);
        frosts.push((
            "frost-simple".to_owned(),
            "Simple frost (proposal, `--frost simple`): from the simple rig to the screen".to_owned(),
            "rig FROST_SIMPLE",
            Picture::from_rgba(&image::open(&simple_master)?.into_rgba8()),
            frost,
            tones,
            outlined,
        ));
    }
    for (name, title, rig_name, master, frost, tones, sheet) in frosts {
        let screen = screen_of(&spring.0).ok_or("the spring painting is missing")?;
        let under = vec![screen.veil(); SIDE * SIDE];
        let model = Picture { width: SIDE, height: SIDE, pixels: frost };
        let threshold = threshold_picture(&model);
        let retouched = Picture {
            width: SIDE,
            height: SIDE,
            pixels: tones
                .iter()
                .map(|tone| tone.map_or([0.0; 4], |colour| opaque_from(rgb_of(colour))))
                .collect(),
        };
        let sheet_width = usize::from(sheet.width());
        let (left, top) = (6 * SIDE, usize::from(blossoms::BUD) * SIDE);
        let outlined = Picture {
            width: SIDE,
            height: SIDE,
            pixels: (0..SIDE * SIDE)
                .map(|at| {
                    let target = (top + at / SIDE) * sheet_width + left + at % SIDE;
                    if sheet.mask[target] {
                        opaque_from(statics[0][usize::from(sheet.pixels[target])])
                    } else {
                        [0.0; 4]
                    }
                })
                .collect(),
        };
        let (x, y) = (FIELD.x as usize + 2 * SIDE, FIELD.y as usize + SCREEN_ROW * SIDE);
        let region = |colours: &[[f32; 3]]| -> Vec<[f32; 3]> {
            (0..SIDE * SIDE).map(|at| colours[(y + at / SIDE) * WIDTH + x + at % SIDE]).collect()
        };
        let mut on_screen = stage(
            "06-screen",
            "screen",
            "on the screen painting",
            outlined.clone(),
            &region(&screen.hhp.screen()),
            Some(5),
        );
        on_screen.ideal_under = region(&screen.shaded);
        let mut retouch = stage(
            "04-retouch",
            "3-tone retouch",
            "retouch: smoothed lightness, 3 ice tones, white crystals",
            retouched,
            &under,
            Some(3),
        );
        retouch.deliberate = true;
        let mut outline_stage = stage(
            "05-outline",
            "outline",
            "outline in the shadow (the `.hhs` file)",
            outlined,
            &under,
            Some(4),
        );
        outline_stage.deliberate = true;
        let family = Family {
            name: name.clone(),
            title,
            stages: vec![
                stage(
                    "00-ideal",
                    "ideal",
                    &format!("{rig_name} at 640 px, Lanczos to 40"),
                    master.lanczos(16),
                    &under,
                    None,
                ),
                stage(
                    "01-box-from-640",
                    "box from 640",
                    "box filter instead of Lanczos",
                    master.boxed(16),
                    &under,
                    Some(0),
                ),
                stage(
                    "02-master",
                    "master 1280",
                    "master at 1280 px, reduced to 40 with the frost filter",
                    model,
                    &under,
                    Some(1),
                ),
                stage("03-alpha-threshold", "threshold alpha", "1-bit alpha", threshold, &under, Some(2)),
                retouch,
                outline_stage,
                on_screen,
            ],
            counted: None,
            boards: vec![Board {
                name,
                scale: 8,
                stages: (0..7).collect(),
                heats: vec![3, 4, 6],
                crops: vec![("bud with the frost".to_owned(), [0, 0, SIDE, SIDE])],
            }],
        };
        measures.extend(analyse(&family, &out)?);
    }

    // The landing ghosts: the desktop draws them as veiled ghosts, the Amiga as squares
    // in the flower's light tone.
    {
        let size = 6 * SIDE;
        let mut ideal = Picture::empty(size, 4 * SIDE);
        let mut square = Picture::empty(size, 4 * SIDE);
        let mut under = vec![[0.0; 3]; size * 4 * SIDE];
        for (index, (season, _)) in models.iter().enumerate() {
            let screen = screen_of(season).ok_or("a painting is missing")?;
            let ghosts = image::open(masters_dir.join(format!("ghosts-{season}.png")))?.into_rgba8();
            let sheet = &sheets[index];
            let sheet_width = usize::from(sheet.width());
            for slot in 0..6 {
                ideal.paste(slot * SIDE, index * SIDE, &tile(&ghosts, slot as u32, 0).lanczos(16));
                // The light tone: among the colours of at least 3 % of the open pixels, the lightest.
                let mut counts = [0_u32; 24];
                for y in 0..SIDE {
                    for x in slot * SIDE..(slot + 1) * SIDE {
                        if sheet.mask[y * sheet_width + x] {
                            counts[usize::from(sheet.pixels[y * sheet_width + x])] += 1;
                        }
                    }
                }
                let total: u32 = counts.iter().sum();
                let luma =
                    |colour: Rgb| 2 * u32::from(colour[0]) + 5 * u32::from(colour[1]) + u32::from(colour[2]);
                let light = (0..24)
                    .filter(|&colour| counts[colour] > 0 && counts[colour] * 100 >= total * TONE_SHARE)
                    .max_by_key(|&colour| luma(statics[index][colour]))
                    .unwrap_or(0);
                for y in 0..SIDE {
                    for x in 0..SIDE {
                        if landing(x, y) {
                            square.pixels[(index * SIDE + y) * size + slot * SIDE + x] =
                                opaque_from(statics[index][light]);
                        }
                    }
                }
            }
            under[index * SIDE * size..(index + 1) * SIDE * size].fill(screen.veil());
        }
        let mut amiga = stage(
            "01-square",
            "amiga square",
            "2-pixel square in the flower's light tone, on the sprite",
            square,
            &under,
            Some(0),
        );
        amiga.deliberate = true;
        let family = Family {
            name: "ghosts".to_owned(),
            title: "Landing ghosts: desktop and Amiga".to_owned(),
            stages: vec![
                stage(
                    "00-ideal",
                    "desktop ghost",
                    "desktop ghost at 640 px, Lanczos to 40",
                    ideal,
                    &under,
                    None,
                ),
                amiga,
            ],
            counted: None,
            boards: vec![Board {
                name: "ghosts".to_owned(),
                scale: 4,
                stages: vec![0, 1],
                heats: vec![1],
                crops: seasons()
                    .iter()
                    .enumerate()
                    .map(|(index, season)| (season.clone(), [0, index * SIDE, size, SIDE]))
                    .collect(),
            }],
        };
        measures.extend(analyse(&family, &out)?);
    }

    // The digits: the brush strokes in large, then the three ink tones.
    {
        let height = hirahira_assets::amiga::layout::DIGIT_HEIGHT.cast_unsigned();
        let small = digits::sheet(height);
        // In large with the margin in proportion: the large cell is the small one × 16.
        let big = digits::padded(height * 16, 2 * 16);
        let written = std::fs::read(build.join("digits.hhs"))?;
        writeln!(
            notes,
            "- `digits.hhs` rebuilt by the chain: {}",
            if written == small.chunky() { "identical byte for byte" } else { "DIFFERENT" }
        )?;
        let inks = screen_inks();
        let (cell, big_cell) = (usize::from(small.cell.0), usize::from(big.cell.0));
        let (width, rows) = (usize::from(small.width()), usize::from(small.height()));
        let big_width = usize::from(big.width());
        let mut ideal = Picture::empty(width, rows);
        let mut toned = Picture::empty(width, rows);
        for digit in 0..10 {
            for y in 0..rows {
                for x in 0..cell {
                    let at = y * width + digit * cell + x;
                    if small.mask[at] {
                        toned.pixels[at] = opaque_from(inks[usize::from(small.pixels[at])]);
                    }
                    let mut sum = [0.0_f32; 4];
                    for dy in 0..16 {
                        for dx in 0..16 {
                            let (bx, by) = (x * 16 + dx, y * 16 + dy);
                            if bx >= big_cell || by >= usize::from(big.height()) {
                                continue;
                            }
                            let source = by * big_width + digit * big_cell + bx;
                            if big.mask[source] {
                                let colour = opaque_from(inks[usize::from(big.pixels[source])]);
                                for (total, value) in sum.iter_mut().zip(colour) {
                                    *total += value;
                                }
                            }
                        }
                    }
                    ideal.pixels[at] = sum.map(|value| value / 256.0);
                }
            }
        }
        let under = vec![linear(inks[2]); width * rows];
        let family = Family {
            name: "digits".to_owned(),
            title: "Score digits: brush strokes and three tones".to_owned(),
            stages: vec![
                stage(
                    "00-ideal",
                    "ideal",
                    "strokes sampled at 448 px, reduced to 28 (full coverage)",
                    ideal,
                    &under,
                    None,
                ),
                stage(
                    "01-three-tones",
                    "three tones",
                    "coverage in 3 levels on the fixed colours 0–2 (the `.hhs` file)",
                    toned,
                    &under,
                    Some(0),
                ),
            ],
            counted: None,
            boards: vec![Board {
                name: "digits".to_owned(),
                scale: 8,
                stages: vec![0, 1],
                heats: vec![1],
                crops: vec![
                    ("0-4".to_owned(), [0, 0, 5 * cell, rows]),
                    ("5-9".to_owned(), [5 * cell, 0, 5 * cell, rows]),
                ],
            }],
        };
        measures.extend(analyse(&family, &out)?);
    }

    // Kakejiku and ema, and the paintings.
    let mut painting_rows = Vec::new();
    for screen in &screens {
        let ideal_colours = screen.ideal();
        let amiga_colours = screen.hhp.screen();
        let covered: Vec<bool> = mount.pixels.iter().map(Option::is_some).collect();
        let only = |colours: &[[f32; 3]]| Picture {
            width: WIDTH,
            height: HEIGHT,
            pixels: colours
                .iter()
                .zip(&covered)
                .map(|(&[r, g, b], covered)| if *covered { [r, g, b, 1.0] } else { [0.0; 4] })
                .collect(),
        };
        let under = screen.shaded.clone();
        let family = Family {
            name: format!("mount-{}", screen.name),
            title: format!("Kakejiku and ema, {}: mount colours and copper", screen.name),
            stages: vec![
                stage(
                    "00-ideal",
                    "ideal",
                    "mount in its 24 colours, at 24 bits",
                    only(&ideal_colours),
                    &under,
                    None,
                ),
                stage(
                    "01-amiga",
                    "amiga",
                    "ink and paper on the fixed 0–2, the rest on the nearest colour of the line",
                    only(&amiga_colours),
                    &under,
                    Some(0),
                ),
            ],
            counted: Some(covered.clone()),
            boards: vec![Board {
                name: format!("mount-{}", screen.name),
                scale: 4,
                stages: vec![0, 1],
                heats: vec![1],
                crops: vec![
                    (
                        "ema".to_owned(),
                        [EMA.x as usize, EMA.y as usize, EMA.width as usize, EMA.height as usize],
                    ),
                    ("rod and silk".to_owned(), [100, 0, 160, 64]),
                    ("roller and knob".to_owned(), [96, 448, 160, 64]),
                ],
            }],
        };
        measures.extend(analyse(&family, &out)?);

        // The painting: the game's dithering and the variants, with the same copper sets.
        let painted: Vec<bool> =
            screen.targets.iter().map(|target| matches!(target, Target::Painted(_))).collect();
        let sets = copper::sets(&screen.targets);
        let banded = |y: usize| -> Vec<Lab> {
            let (row_sets, loading) = row(y);
            row_sets
                .into_iter()
                .enumerate()
                .filter(|(place, _)| Some(*place) != loading)
                .flat_map(|(_, set)| sets[set].clone())
                .collect()
        };
        let game = dither(&screen.targets, &screen.statics, &banded, Dither::Diffusion(STRENGTH));
        let mismatches = game.iter().zip(&amiga_colours).filter(|(a, b)| rgb(**a) != rgb(**b)).count();
        writeln!(
            notes,
            "- `{}.hhp`: the rebuilt dithering gives {mismatches} pixels different from the file",
            screen.name
        )?;
        let none = dither(&screen.targets, &screen.statics, &banded, Dither::None);
        let full = dither(&screen.targets, &screen.statics, &banded, Dither::Diffusion(1.0));
        let bayer = dither(&screen.targets, &screen.statics, &banded, Dither::Bayer);
        let global = global_palette(&screen.targets);
        let flat =
            dither(&screen.targets, &screen.statics, &|_: usize| global.clone(), Dither::Diffusion(STRENGTH));
        let opaque = |colours: &[[f32; 3]]| Picture::opaque(WIDTH, HEIGHT, colours.iter().copied());
        let black = vec![[0.0; 3]; WIDTH * HEIGHT];
        let mut reduced = stage(
            "01-reduced",
            "reduced",
            "640×512 in full colour, without the veil (Lanczos in linear light)",
            opaque(&screen.reduced),
            &black,
            None,
        );
        reduced.deliberate = true;
        let variant = |slug: &str, label: &str, what: &str, colours: &[[f32; 3]]| {
            let mut stage = stage(slug, label, what, opaque(colours), &black, Some(0));
            stage.chain = false;
            stage
        };
        let stages = vec![
            stage(
                "00-ideal",
                "ideal",
                "reduced with veil, shadows and mount, in full colour",
                opaque(&ideal_colours),
                &black,
                None,
            ),
            reduced,
            stage(
                "02-amiga",
                "amiga",
                "32 colours per band from the copper, Floyd-Steinberg at half strength (the `.hhp` file)",
                opaque(&amiga_colours),
                &black,
                Some(0),
            ),
            variant(
                "03-no-dither",
                "no dither",
                "variant: the same colours, the nearest without dithering",
                &none,
            ),
            variant("04-full-fs", "full fs", "variant: Floyd-Steinberg at full strength", &full),
            variant(
                "05-bayer",
                "bayer 4x4",
                "variant: 4×4 Bayer ordered dithering between the two nearest colours",
                &bayer,
            ),
            variant(
                "06-32-global",
                "32 global",
                "variant: 32 colours for the whole screen, without copper, FS at half",
                &flat,
            ),
        ];
        let crops = vec![
            ("sky and branches, top right".to_owned(), [536, 0, 104, 128]),
            ("crown, top left".to_owned(), [0, 0, 120, 128]),
            ("veil, corner of the field".to_owned(), [128, 368, 120, 128]),
            ("ground, bottom right".to_owned(), [400, 300, 160, 128]),
        ];
        let family = Family {
            name: format!("painting-{}", screen.name),
            title: format!("Painting {}: from the JPEG to the screen", screen.name),
            stages,
            counted: Some(painted.clone()),
            boards: [
                Board {
                    name: format!("painting-{}-zones", screen.name),
                    scale: 4,
                    stages: vec![1, 0, 2],
                    heats: vec![2],
                    crops: crops.clone(),
                },
                Board {
                    name: format!("painting-{}-variants", screen.name),
                    scale: 3,
                    stages: vec![0, 2, 3, 4, 5, 6],
                    heats: vec![],
                    crops,
                },
            ]
            .into_iter()
            // The whole screen, only once: the whole images of the others are in the stages.
            .chain((screen.name == "garden-spring").then(|| Board {
                name: format!("painting-{}-whole", screen.name),
                scale: 1,
                stages: vec![0, 2],
                heats: vec![2, 3],
                crops: vec![("whole screen, 640x512".to_owned(), [0, 0, WIDTH, HEIGHT])],
            }))
            .collect(),
        };
        let mut found = analyse(&family, &out)?;
        // The variants seen from near, pixel by pixel, and from far, blurred: the dithering blends.
        let far_ideal = labs(&blur(&ideal_colours, WIDTH));
        for index in 2..family.stages.len() {
            let colours = family.stages[index].picture.composite(&black);
            let near = summary(
                deltas(&labs(&ideal_colours), &labs(&colours))
                    .into_iter()
                    .zip(&painted)
                    .filter(|(_, p)| **p)
                    .map(|(v, _)| v),
            );
            let far = summary(
                deltas(&far_ideal, &labs(&blur(&colours, WIDTH)))
                    .into_iter()
                    .zip(&painted)
                    .filter(|(_, p)| **p)
                    .map(|(v, _)| v),
            );
            variant_rows.push(format!(
                "| {} | {} | {:.2} / {:.1} | {:.2} / {:.1} |",
                screen.name, family.stages[index].label, near.mean, near.p95, far.mean, far.p95
            ));
        }
        // The loss of the reduction: the reduced painting, enlarged again, against the crop.
        let (cut, cut_width, cut_height) = &screen.cut;
        let enlarged = resize(
            &screen.reduced,
            (WIDTH as u32, HEIGHT as u32),
            (*cut_width as u32, *cut_height as u32),
            FilterType::Lanczos3,
        );
        let cut_lab = labs(cut);
        let enlarged_lab = labs(&enlarged);
        let cut_zones = zones(&cut_lab, &vec![1.0; cut.len()], *cut_width);
        let all = vec![true; cut.len()];
        let lost = deltas(&cut_lab, &enlarged_lab);
        let [x, y, w, h] = screen.crop.0;
        let (ow, oh) = screen.crop.1;
        painting_rows.push(format!(
            "| {} | {ow}×{oh} | {w}×{h} from x = {x}, y = {y}: {:.0} % kept | {} | {} | {:.2} / {:.1} / {:.1} |",
            screen.name,
            100.0 * f64::from(w * h) / f64::from(ow * oh),
            screen.original_colours,
            unique(srgb(&screen.reduced)),
            summary(lost.iter().copied()).mean,
            summary(lost.iter().copied()).p95,
            summary(lost.iter().copied()).max,
        ));
        found.insert(
            0,
            Measure {
                family: format!("painting-{}", screen.name),
                slug: "crop-and-reduce".to_owned(),
                label: "reduction to 640×512".to_owned(),
                what: format!("4:3 crop to {w}×{h} and reduction to 640×512: the reduced one, enlarged again, against the crop"),
                ideal: summary(lost.iter().copied()),
                previous: Some(summary(lost.iter().copied())),
                marginal: None,
                colours: unique(srgb(&screen.reduced)),
                zones: by_zone(&lost, &cut_zones, &all),
                chain: true,
                deliberate: false,
            },
        );
        measures.extend(found);
    }

    // The ideal references at the final size.
    for (name, picture) in &ideals {
        save_rgba(&out.join("ideals").join(format!("{name}.png")), &picture.rgba())?;
    }
    let report = report(&measures, &notes, &frame_rows, &slot_rows, &bloom_rows, &painting_rows)
        + &extra(&step_rows, &variant_rows);
    std::fs::write(out.join("measures.md"), report)?;
    std::fs::write(out.join("measures.csv"), csv(&measures))?;
    println!("{}", out.display());
    Ok(())
}

/// The reduced master as an image: 6 places × 7 rows of cells.
fn shrunk_picture(cells: &Shrunk) -> Picture {
    let width = usize::from(cells.cell) * 6;
    Picture { width, height: cells.pixels.len() / width, pixels: cells.pixels.clone() }
}

/// The threshold alpha: solid where it covers at least half, with the colour without alpha; empty elsewhere.
fn threshold_picture(picture: &Picture) -> Picture {
    Picture {
        width: picture.width,
        height: picture.height,
        pixels: picture
            .pixels
            .iter()
            .map(|&[r, g, b, a]| {
                if a < SHOWN {
                    return [0.0; 4];
                }
                let [r, g, b] = [r, g, b].map(|value| (value / a.max(f32::EPSILON)).clamp(0.0, 1.0));
                [r, g, b, 1.0]
            })
            .collect(),
    }
}

/// The game's landing square (`outline` in `look.rs`): a 2-pixel outline without the
/// corners, 36 high from row 2 and 34 wide from column 3.
fn landing(x: usize, y: usize) -> bool {
    const HEIGHT: usize = SIDE * 9 / 10;
    const WIDTH: usize = (HEIGHT * 15 + 8) / 16;
    const TOP: usize = (SIDE - HEIGHT) / 2;
    const BOTTOM: usize = TOP + HEIGHT - 1;
    const LEFT: usize = (SIDE - WIDTH).div_ceil(2);
    const RIGHT: usize = LEFT + WIDTH - 1;
    const THICK: usize = 2;
    if !(LEFT..=RIGHT).contains(&x) || !(TOP..=BOTTOM).contains(&y) {
        return false;
    }
    let side = x < LEFT + THICK || x + THICK > RIGHT;
    let end = y < TOP + THICK || y + THICK > BOTTOM;
    (side || end) && !(side && end)
}

/// How a painting is dithered.
#[derive(Clone, Copy)]
enum Dither {
    /// The nearest colour.
    None,
    /// Serpentine Floyd–Steinberg in Oklab, with the given strength, like `copper::quantize`.
    Diffusion(f32),
    /// 4 × 4 Bayer between the two nearest colours.
    Bayer,
}

/// The screen colours for the targets `targets`, with the palette `palette` of each line:
/// like `copper::quantize`, but with the dithering `mode`.
fn dither(
    targets: &[Target],
    statics: &[Rgb],
    palette: &dyn Fn(usize) -> Vec<Lab>,
    mode: Dither,
) -> Vec<[f32; 3]> {
    let mut work: Vec<Lab> = targets
        .iter()
        .map(|target| match target {
            Target::Painted(colour) | Target::Mount(colour) => *colour,
            Target::Fixed(_) => [0.0; 3],
        })
        .collect();
    let mut out = vec![[0.0; 3]; WIDTH * HEIGHT];
    for y in 0..HEIGHT {
        let colours = palette(y);
        let forward = y % 2 == 0;
        for step in 0..WIDTH {
            let x = if forward { step } else { WIDTH - 1 - step };
            let at = y * WIDTH + x;
            match targets[at] {
                Target::Fixed(index) => out[at] = linear(statics[usize::from(index)]),
                Target::Mount(colour) => out[at] = linear(rgb_of(colours[nearest(&colours, colour)])),
                Target::Painted(_) => {
                    let colour = work[at];
                    let chosen = match mode {
                        Dither::Bayer => {
                            let first = nearest(&colours, colour);
                            let others: Vec<Lab> = colours
                                .iter()
                                .enumerate()
                                .map(
                                    |(index, other)| if index == first { [f32::INFINITY; 3] } else { *other },
                                )
                                .collect();
                            let second = nearest(&others, colour);
                            let (a, b) = (colours[first], colours[second]);
                            let along = [0, 1, 2].map(|axis| b[axis] - a[axis]);
                            let length: f32 = along.iter().map(|value| value * value).sum();
                            let t = if length > 0.0 {
                                ([0, 1, 2]
                                    .map(|axis| (colour[axis] - a[axis]) * along[axis])
                                    .iter()
                                    .sum::<f32>()
                                    / length)
                                    .clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let threshold = (f32::from(BAYER[y % 4][x % 4]) + 0.5) / 16.0;
                            if t > threshold { second } else { first }
                        }
                        _ => nearest(&colours, colour),
                    };
                    out[at] = linear(rgb_of(colours[chosen]));
                    if let Dither::Diffusion(strength) = mode {
                        let error = [0, 1, 2].map(|axis| (colour[axis] - colours[chosen][axis]) * strength);
                        let ahead = if forward { x + 1 } else { x.wrapping_sub(1) };
                        let behind = if forward { x.wrapping_sub(1) } else { x + 1 };
                        for (column, line, share) in [
                            (ahead, y, 7.0 / 16.0),
                            (behind, y + 1, 3.0 / 16.0),
                            (x, y + 1, 5.0 / 16.0),
                            (ahead, y + 1, 1.0 / 16.0),
                        ] {
                            if column < WIDTH
                                && line < HEIGHT
                                && matches!(targets[line * WIDTH + column], Target::Painted(_))
                            {
                                let cell = &mut work[line * WIDTH + column];
                                for axis in 0..3 {
                                    cell[axis] += error[axis] * share;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// 32 colours for the whole screen, as the copper chooses but without bands: median cut and k-means,
/// rounded to 24 bits.
fn global_palette(targets: &[Target]) -> Vec<Lab> {
    let samples: Vec<Lab> = targets
        .iter()
        .filter_map(|target| match target {
            Target::Painted(colour) | Target::Mount(colour) => Some(*colour),
            Target::Fixed(_) => None,
        })
        .collect();
    let round =
        |colours: Vec<Lab>| -> Vec<Lab> { colours.into_iter().map(|colour| lab(rgb_of(colour))).collect() };
    let start = round(median_cut(&samples, 2 * GROUP));
    let allowed = vec![true; start.len()];
    let group = Group { colours: &samples, weight: 1.0, allowed: &allowed };
    round(refine_groups(&[group], start, &allowed, ROUNDS))
}

fn zone_cells(zones: &[ZoneLoss; 4]) -> String {
    zones
        .iter()
        .map(|zone| format!("{:.0} % ({:.1})", 100.0 * zone.error + 0.0, zone.mean + 0.0))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn report(
    measures: &[Measure],
    notes: &str,
    frames: &[(String, [[f32; FRAMES]; 3])],
    slots: &[String],
    blooms: &[String],
    paintings: &[String],
) -> String {
    let mut text = String::from(
        "# Quality measures on the Amiga\n\nGenerated by `cargo run --release -p hirahira_assets --example amiga_quality`: do not edit it by hand. The README explains stages and measures. ΔE is the distance in Oklab × 100 (about 2: just visible); the means are over the pixels that count (the flowers and their rim, the painting without the mount, the mount alone).\n\n",
    );
    text.push_str("## Checks\n\n");
    text.push_str(notes);
    text.push_str("\n## The ranking by step\n\nEach step of the real chain, with the seasons and the paintings together, from the most costly by the mean difference from the stage before (mean of the families; the p95 and the maximum are the highest). Δ ideal: how much, on average, the difference from the ideal reference grows. The losses do not add up: a step can hide the one before.\n\n| # | step | families | ΔE from the previous (mean / p95 / max) | Δ ideal | intended |\n|--:|---|--:|--:|--:|---|\n");
    let mut steps: Vec<(String, Vec<&Measure>)> = Vec::new();
    // The simple frost is a proposal, not a step of the game: it stays in its own table.
    let proposal = |measure: &&Measure| measure.family.starts_with("frost-simple");
    for measure in
        measures.iter().filter(|measure| measure.chain && measure.previous.is_some()).filter(|m| !proposal(m))
    {
        let kind = measure.family.split('-').next().unwrap_or_default();
        let key = format!("{kind}: {}", measure.label);
        match steps.iter_mut().find(|(name, _)| *name == key) {
            Some((_, list)) => list.push(measure),
            None => steps.push((key, vec![measure])),
        }
    }
    let mean_of = |list: &[&Measure]| {
        list.iter().map(|measure| measure.previous.unwrap_or_default().mean).sum::<f32>() / list.len() as f32
    };
    steps.sort_by(|a, b| mean_of(&b.1).total_cmp(&mean_of(&a.1)));
    for (rank, (name, list)) in steps.iter().enumerate() {
        let p95 = list.iter().map(|measure| measure.previous.unwrap_or_default().p95).fold(0.0, f32::max);
        let max = list.iter().map(|measure| measure.previous.unwrap_or_default().max).fold(0.0, f32::max);
        let marginal: Vec<f32> = list.iter().filter_map(|measure| measure.marginal).collect();
        let _ = writeln!(
            text,
            "| {} | {name} | {} | {:.2} / {:.1} / {:.1} | {} | {} |",
            rank + 1,
            list.len(),
            mean_of(list),
            p95,
            max,
            if marginal.is_empty() {
                "—".to_owned()
            } else {
                format!("{:+.2}", marginal.iter().sum::<f32>() / marginal.len() as f32)
            },
            if list[0].deliberate { "yes" } else { "" }
        );
    }
    text.push_str("\n## The ranking of the steps, family by family\n\nEach step of the real chain, from the most costly by the mean difference from the stage before; Δ ideal: how much the mean difference from the ideal reference grows. \"Intended\" marks the steps that change the image on purpose. The zones say how much of the difference from the reference lies on the edges, in the small details, in the gradients and in the flat areas (in brackets the mean in the zone).\n\n");
    let zone_header = ZONES.map(Zone::name).join(" | ");
    let _ = writeln!(
        text,
        "| # | family | step | Δ ideal | ΔE from the previous (mean / p95 / max) | ΔE from the ideal | colours | {zone_header} | intended |"
    );
    text.push_str("|--:|---|---|--:|--:|--:|--:|--:|--:|--:|--:|---|\n");
    let mut ranked: Vec<&Measure> =
        measures.iter().filter(|measure| measure.chain && measure.previous.is_some()).collect();
    ranked.sort_by(|a, b| {
        let key = |measure: &Measure| measure.previous.unwrap_or_default().mean;
        key(b).total_cmp(&key(a))
    });
    for (rank, measure) in ranked.iter().enumerate() {
        let previous = measure.previous.unwrap_or_default();
        let _ = writeln!(
            text,
            "| {} | {} | {} | {} | {:.2} / {:.1} / {:.1} | {:.2} | {} | {} | {} |",
            rank + 1,
            measure.family,
            measure.label,
            measure.marginal.map_or("—".to_owned(), |value| format!("{value:+.2}")),
            previous.mean,
            previous.p95,
            previous.max,
            measure.ideal.mean,
            measure.colours,
            zone_cells(&measure.zones),
            if measure.deliberate { "yes" } else { "" }
        );
    }
    text.push_str("\n## The families, stage by stage\n");
    let mut family = String::new();
    for measure in measures {
        if measure.family != family {
            family.clone_from(&measure.family);
            let _ = write!(
                text,
                "\n### {family}\n\n| stage | what | ΔE from the ideal (mean / p95 / max) | ΔE from the previous | Δ ideal | colours | {zone_header} |\n|---|---|--:|--:|--:|--:|--:|--:|--:|--:|\n"
            );
        }
        let _ = writeln!(
            text,
            "| `{}`{} | {} | {:.2} / {:.1} / {:.1} | {} | {} | {} | {} |",
            measure.slug,
            if measure.chain { "" } else { " (variant)" },
            measure.what,
            measure.ideal.mean,
            measure.ideal.p95,
            measure.ideal.max,
            measure.previous.map_or("—".to_owned(), |previous| format!("{:.2}", previous.mean)),
            measure.marginal.map_or("—".to_owned(), |value| format!("{value:+.2}")),
            measure.colours,
            zone_cells(&measure.zones),
        );
    }
    text.push_str("\n## The flowers by frame\n\nThe mean difference from the ideal reference, by row of the sheet.\n\n| season | stage | ");
    text.push_str(&FRAME_NAMES.join(" | "));
    text.push_str(" |\n|---|---|--:|--:|--:|--:|--:|--:|\n");
    for (season, rows) in frames {
        for (name, values) in ["threshold alpha", "24 fixed colours", "outline"].iter().zip(rows) {
            let cells: Vec<String> = values.iter().map(|value| format!("{value:.2}")).collect();
            let _ = writeln!(text, "| {season} | {name} | {} |", cells.join(" | "));
        }
    }
    text.push_str("\n## The sprite bank, by flower\n\nThe falling pair has 13 colours: those of the two flowers, all the frames, and the least used merge into the nearest. For each flower, with each of the 6 possible partners (itself included): how many colours the pair uses, the mean difference from the field flower and the one with the worst partner.\n\n| season | place | flower | pair colours | mean ΔE | worst ΔE (partner) |\n|---|--:|---|--:|--:|--:|\n");
    for line in slots {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("\n## The bloom, by flower\n\nThe group's open flowers in the 8 reserved colours: alone, and with the worst second kind.\n\n| season | place | flower | ΔE one kind | ΔE two kinds (partner) |\n|---|--:|---|--:|--:|\n");
    for line in blooms {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("\n## The crop and the reduction of the paintings\n\nThe painting reduced to 640×512, enlarged again with Lanczos, against the crop at full resolution: the difference is the detail the screen cannot hold.\n\n| painting | original | 4:3 crop | colours of the original | colours of the reduced | ΔE mean / p95 / max |\n|---|---|---|--:|--:|--:|\n");
    for line in paintings {
        text.push_str(line);
        text.push('\n');
    }
    text
}

fn extra(steps: &[String], variants: &[String]) -> String {
    let mut text = String::from(
        "\n## The flower steps, flower by flower\n\nThe mean difference of each step from the stage before, over the six frames of the flower; the last column is the total, from the ideal reference to the `.hhs` file.\n\n| season | place | flower | amiga rig | master 1280 | 1-bit alpha | 24 fixed colours | outline | ideal → `.hhs` |\n|---|--:|---|--:|--:|--:|--:|--:|--:|\n",
    );
    for line in steps {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("\n## The painting variants, from near and from far\n\nFrom near: the pixel-by-pixel difference from the reference, which punishes every dot of the dithering. From far: both images blurred with the kernel 1 4 6 4 1, as the eye sees them at playing distance, where the dithering blends and the bands and the wrong colours remain. Mean / p95, over the painting's pixels.\n\n| painting | stage | from near | from far |\n|---|---|--:|--:|\n");
    for line in variants {
        text.push_str(line);
        text.push('\n');
    }
    text
}

fn csv(measures: &[Measure]) -> String {
    let mut text = String::from(
        "family,stage,chain,intended,ideal_mean,ideal_p95,ideal_max,previous_mean,previous_p95,previous_max,delta_ideal,colours",
    );
    for zone in ZONES {
        let _ = write!(text, ",{0}_pixels,{0}_error,{0}_mean", zone.name());
    }
    text.push('\n');
    for measure in measures {
        let previous = measure.previous.unwrap_or_default();
        let _ = write!(
            text,
            "{},{},{},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{}",
            measure.family,
            measure.slug,
            measure.chain,
            measure.deliberate,
            measure.ideal.mean,
            measure.ideal.p95,
            measure.ideal.max,
            previous.mean,
            previous.p95,
            previous.max,
            measure.marginal.map_or(String::new(), |value| format!("{value:.3}")),
            measure.colours
        );
        for zone in measure.zones {
            let _ = write!(text, ",{:.4},{:.4},{:.3}", zone.pixels, zone.error, zone.mean);
        }
        text.push('\n');
    }
    text
}
