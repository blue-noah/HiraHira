//! The choices of the Amiga chain, measured: which filter best reduces the masters to the cell,
//! how to decide the one-bit alpha, which tones for the digits, which filter for the paintings; and the
//! old chain against the current one, stage by stage and family by family.
//!
//! `cargo run --release -p hirahira_assets --example amiga_choice -- assets/art <before> assets/build/amiga
//! <out>`
//!
//! `<before>` has the old chain: `art-amiga/` with the 160-pixel masters
//! (`blossoms-<season>.png`) and `build-amiga/` with the files that came out of it. The current
//! chain is redone here from the masters in `<art>/amiga/masters` with the functions of
//! `hirahira-assets amiga`, and the files that come out of it are read from the third folder.
//!
//! **The measure** is the eye's ([`Seen`]): the flower as the viewer sees it, over the veiled field
//! of the season's painting, in four different cells of the field, blurred by a Gaussian
//! of half a screen pixel (near) and of one and a half screen pixels (far), against the full-quality
//! master reduced to 160 pixels per cell (four times the cell) and blurred the same
//! way. ΔE is in Oklab × 100, the mean over all the pixels of the cell. There is no circularity: the
//! reference goes through none of the filters being compared, and a screen pixel is a
//! solid square, as the Amiga draws it.
//!
//! Writes into `<out>` `choices.md` and the boards `before-after-<season>.png`: the reference, the
//! old chain and the current one, enlarged to the pixel, over the mean colour of the field. In
//! `<out>/sheets` it puts the sources of the comparison sheets (`fai.py`): per season
//! `blossoms-<season>.png`, the masters reduced to 160 pixels per cell with the exact area and narrowed
//! by 15/16 (6 × 7 tiles, the frost in the first of row 6), and `blossoms-<season>-40.png`, the
//! full-colour cells of the chain in the same layout, with the frost at (0, 6) and the simple
//! frost at (1, 6); and `frost-simple-160.png`.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::too_many_lines,
    reason = "measures and coordinates of small images; an example read from top to bottom"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use hirahira_assets::amiga::blossoms::{self, Backing, Cells, Pixel, composite};
use hirahira_assets::amiga::colour::{Lab, Rgb, from_oklab, lab, linear, nearest, oklab, rgb};
use hirahira_assets::amiga::copper::{GROUP, row};
use hirahira_assets::amiga::digits;
use hirahira_assets::amiga::layout::{
    CELL_HEIGHT, CELL_WIDTH, DIGIT_HEIGHT, FIELD, FLOWER_INSET, SCREEN_HEIGHT, SCREEN_WIDTH,
};
use hirahira_assets::amiga::masters::{Frost, Masters, shrink_tile};
use hirahira_assets::amiga::mount::mount;
use hirahira_assets::amiga::palette::{TEXT_INKS, screen_inks, season_flowers};
use hirahira_assets::amiga::quality::delta_e;
use hirahira_assets::amiga::resample::{Filter, Linear, gaussian};
use hirahira_assets::amiga::{
    BLOSSOM_CELL, backdrop, blossom_cells, dress, painting, paintings, seasons, shifts,
};
use image::{RgbImage, RgbaImage};

#[path = "../../../amiga/hirahira-amiga/src/unpack.rs"]
#[allow(dead_code, reason = "unpack is enough here: unpack_rows is for the game and is tested in pack.rs")]
mod unpack;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const CELL: usize = BLOSSOM_CELL as usize;
/// How many times finer the cell is in the reference.
const FINE: usize = 4;
const BIG: usize = CELL * FINE;
const WIDTH: usize = SCREEN_WIDTH as usize;
const HEIGHT: usize = SCREEN_HEIGHT as usize;
/// The eye's blurs, in reference pixels: half a screen pixel and one and a half screen pixels.
const SIGMAS: [f32; 2] = [0.5 * FINE as f32, 1.5 * FINE as f32];
/// The field cells (column, row) used as backgrounds.
const UNDER: [(usize, usize); 4] = [(0, 1), (5, 4), (2, 7), (3, 11)];
/// The filters to compare.
const FILTERS: [Filter; 7] = [
    Filter::Area,
    Filter::Lanczos3,
    Filter::Mitchell,
    Filter::Sharpened(0.25),
    Filter::Sharpened(0.5),
    Filter::Sharpened(0.75),
    Filter::Sharpened(1.0),
];

/// A rule for the one-bit mask, to compare: a pixel is drawn from this coverage, with the
/// colour without the alpha or with halftones towards the mean background.
#[derive(Clone, Copy)]
struct Rule(f32, bool);

const RULES: [Rule; 7] = [
    Rule(0.5, false),
    Rule(0.5, true),
    Rule(0.45, true),
    Rule(0.4, true),
    Rule(0.35, true),
    Rule(0.3, true),
    Rule(0.25, true),
];

impl Rule {
    fn name(self) -> String {
        let Self(share, mixed) = self;
        format!(
            "threshold at {share:.2}, {}",
            if mixed { "halftones towards the background" } else { "colour without the alpha" }
        )
    }

    fn apply(self, cell: &[Linear], backing: &Backing) -> Vec<Linear> {
        let Self(share, mixed) = self;
        cell.iter()
            .map(|pixel| {
                if pixel[3] < share {
                    [0.0; 4]
                } else if mixed {
                    opaque(composite(*pixel, backing.colour))
                } else {
                    opaque([0, 1, 2].map(|c| (pixel[c] / pixel[3].max(f32::EPSILON)).clamp(0.0, 1.0)))
                }
            })
            .collect()
    }
}

/// The reference of a cell over its backgrounds, already blurred: for each background and each blur,
/// the Oklab colours of the fine pixels.
struct Seen {
    ideal: Vec<[Vec<Lab>; 2]>,
    under: Vec<Vec<[f32; 3]>>,
}

impl Seen {
    fn new(fine: &[Linear], under: &[Vec<[f32; 3]>]) -> Self {
        let ideal = under
            .iter()
            .map(|patch| {
                let big: Vec<[f32; 3]> =
                    (0..BIG * BIG).map(|at| composite(fine[at], patch[up(at)])).collect();
                SIGMAS.map(|sigma| gaussian(&big, BIG, sigma).into_iter().map(oklab).collect())
            })
            .collect();
        Self { ideal, under: under.to_vec() }
    }

    /// The near and far difference of a screen cell, premultiplied.
    fn loss(&self, cell: &[Linear]) -> [f32; 2] {
        let mut total = [0.0; 2];
        for (ideal, patch) in self.ideal.iter().zip(&self.under) {
            let big: Vec<[f32; 3]> =
                (0..BIG * BIG).map(|at| composite(cell[up(at)], patch[up(at)])).collect();
            for (index, sigma) in SIGMAS.into_iter().enumerate() {
                let seen = gaussian(&big, BIG, sigma);
                let sum: f32 =
                    seen.iter().zip(&ideal[index]).map(|(pixel, want)| delta_e(oklab(*pixel), *want)).sum();
                total[index] += sum / (BIG * BIG) as f32;
            }
        }
        total.map(|value| value / self.ideal.len() as f32)
    }
}

/// The cell pixel the fine pixel `at` comes from.
const fn up(at: usize) -> usize {
    (at / BIG / FINE) * CELL + (at % BIG) / FINE
}

/// A mean of near/far pairs.
#[derive(Clone, Copy, Default)]
struct Mean {
    sum: [f32; 2],
    count: usize,
}

impl Mean {
    fn add(&mut self, value: [f32; 2]) {
        self.sum[0] += value[0];
        self.sum[1] += value[1];
        self.count += 1;
    }

    fn get(self) -> [f32; 2] {
        self.sum.map(|value| value / self.count.max(1) as f32)
    }

    fn cell(self) -> String {
        let [near, far] = self.get();
        format!("{near:.2} / {far:.2}")
    }
}

/// A single measure as text.
fn one(value: [f32; 2]) -> String {
    let mut mean = Mean::default();
    mean.add(value);
    mean.cell()
}

fn opaque(colour: [f32; 3]) -> Linear {
    [colour[0], colour[1], colour[2], 1.0]
}

/// A full-colour cell as premultiplied pixels.
fn decided(pixels: &[Pixel]) -> Vec<Linear> {
    pixels.iter().map(|pixel| pixel.colour().map_or([0.0; 4], |colour| opaque(from_oklab(colour)))).collect()
}

/// The cell (`slot`, `frame`) of the full-colour cells on the colours `colours`, as in the sheet
/// ([`Cells::sheet`]), without the outline.
fn on(cells: &Cells, colours: &[Lab], slot: usize, frame: usize) -> Vec<Linear> {
    let sheet = cells.sheet(colours);
    let width = cells.width();
    (0..CELL * CELL)
        .map(|at| {
            let place = (frame * CELL + at / CELL) * width + slot * CELL + at % CELL;
            match cells.pixels[place] {
                Pixel::Flower(_) => opaque(from_oklab(colours[usize::from(sheet.pixels[place])])),
                _ => [0.0; 4],
            }
        })
        .collect()
}

/// The cell without the outline.
fn flower_only(pixels: &[Pixel]) -> Vec<Pixel> {
    pixels
        .iter()
        .map(|pixel| if matches!(pixel, Pixel::Outline(_)) { Pixel::Empty } else { *pixel })
        .collect()
}

/// A `.hhs` sheet read back: cell, columns and indices (0xFF transparent).
fn read_hhs(path: &Path) -> Result<(usize, usize, Vec<u8>)> {
    let file = std::fs::read(path)?;
    let word = |at: usize| usize::from(u16::from_be_bytes([file[at], file[at + 1]]));
    let (cell, columns, rows) = (word(6), word(10), word(12));
    let mut pixels = vec![0; cell * columns * cell * rows];
    let length = u32::from_be_bytes([file[16], file[17], file[18], file[19]]) as usize;
    unpack::unpack(&file[20..20 + length], &mut pixels).ok_or("the sheet does not decode")?;
    Ok((cell, columns, pixels))
}

/// A `.hhp` painting read back: the 24 fixed colours and the screen in linear light.
fn read_hhp(path: &Path) -> Result<(Vec<Rgb>, Vec<[f32; 3]>)> {
    let file = std::fs::read(path)?;
    let word = |at: usize| usize::from(u16::from_be_bytes([file[at], file[at + 1]]));
    let colour = |at: usize| [file[at], file[at + 1], file[at + 2]];
    let statics: Vec<Rgb> = (0..24).map(|index| colour(24 + 3 * index)).collect();
    let sets: Vec<Vec<Rgb>> =
        (0..word(14)).map(|set| (0..16).map(|index| colour(96 + 3 * (16 * set + index))).collect()).collect();
    let length = u32::from_be_bytes([file[20], file[21], file[22], file[23]]) as usize;
    let mut pixels = vec![0; WIDTH * HEIGHT];
    unpack::unpack(&file[912..912 + length], &mut pixels).ok_or("the painting does not decode")?;
    let screen = (0..WIDTH * HEIGHT)
        .map(|at| {
            let index = usize::from(pixels[at]);
            let rgb = if index < 32 {
                statics.get(index).copied().unwrap_or([0; 3])
            } else {
                sets[row(at / WIDTH).0[(index - 32) / GROUP]][(index - 32) % GROUP]
            };
            linear(rgb)
        })
        .collect();
    Ok((statics, screen))
}

/// The cell (`column`, `row`) of a `.hhs` sheet on the colours `statics`.
fn hhs_cell(sheet: &(usize, usize, Vec<u8>), statics: &[Rgb], column: usize, row: usize) -> Vec<Linear> {
    let (cell, columns, pixels) = sheet;
    let width = cell * columns;
    (0..cell * cell)
        .map(|at| {
            let index = pixels[(row * cell + at / cell) * width + column * cell + at % cell];
            if index == 0xFF { [0.0; 4] } else { opaque(linear(statics[usize::from(index)])) }
        })
        .collect()
}

/// The tile (`column`, `row`) of an old 160-pixel master, reduced to 40 with the mean
/// as `shrink` did.
fn old_shrink(model: &RgbaImage, column: u32, row: u32) -> Vec<Linear> {
    let mut pixels = Vec::with_capacity(CELL * CELL);
    for y in 0..CELL as u32 {
        for x in 0..CELL as u32 {
            let mut sum = [0.0_f32; 4];
            for dy in 0..4 {
                for dx in 0..4 {
                    let [r, g, b, a] = model.get_pixel(column * 160 + x * 4 + dx, row * 160 + y * 4 + dy).0;
                    let alpha = f32::from(a) / 255.0;
                    let [r, g, b] = linear([r, g, b]);
                    sum[0] += r * alpha;
                    sum[1] += g * alpha;
                    sum[2] += b * alpha;
                    sum[3] += alpha;
                }
            }
            pixels.push(sum.map(|value| value / 16.0));
        }
    }
    pixels
}

/// The old threshold at one half, with the colour without the alpha.
fn threshold(pixels: &[Linear]) -> Vec<Linear> {
    pixels
        .iter()
        .map(|pixel| {
            if pixel[3] < 0.5 {
                return [0.0; 4];
            }
            opaque([0, 1, 2].map(|channel| (pixel[channel] / pixel[3]).clamp(0.0, 1.0)))
        })
        .collect()
}

/// The premultiplied pixels on the colours `colours`, the nearest in Oklab.
fn quantized(pixels: &[Linear], colours: &[Lab]) -> Vec<Linear> {
    pixels
        .iter()
        .map(|pixel| {
            if pixel[3] <= 0.0 {
                return [0.0; 4];
            }
            opaque(from_oklab(colours[nearest(colours, oklab([pixel[0], pixel[1], pixel[2]]))]))
        })
        .collect()
}

/// The season's field background in the cells [`UNDER`].
fn patches(screen: &[[f32; 3]]) -> Vec<Vec<[f32; 3]>> {
    UNDER
        .iter()
        .map(|&(column, row)| {
            let left = (FIELD.x + FLOWER_INSET) as usize + column * CELL_WIDTH as usize;
            let top = FIELD.y as usize + row * CELL_HEIGHT as usize;
            (0..CELL * CELL).map(|at| screen[(top + at / CELL) * WIDTH + left + at % CELL]).collect()
        })
        .collect()
}

/// A comparison board: rows of cells enlarged by [`FINE`], over the colour `under`.
fn board(rows: &[Vec<Vec<Linear>>], under: [f32; 3]) -> RgbImage {
    let gap = 8;
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut image = RgbImage::from_pixel(
        (columns * (BIG + gap) + gap) as u32,
        (rows.len() * (BIG + gap) + gap) as u32,
        image::Rgb([28, 27, 26]),
    );
    for (r, cells) in rows.iter().enumerate() {
        for (c, cell) in cells.iter().enumerate() {
            let side = (cell.len() as f32).sqrt() as usize;
            let scale = BIG / side;
            for at in 0..BIG * BIG {
                let (x, y) = (at % BIG, at / BIG);
                let pixel = cell[(y / scale) * side + x / scale];
                let colour = rgb(composite(pixel, under));
                image.put_pixel(
                    (gap + c * (BIG + gap) + x) as u32,
                    (gap + r * (BIG + gap) + y) as u32,
                    image::Rgb(colour),
                );
            }
        }
    }
    image
}

/// The fixed thresholds the font and the digits had before, full ink, ink at 2/3 and at 1/3, in
/// 255ths of coverage: the digits' report compares them with the nearest tone.
const OLD_LEVELS: [u8; 3] = [191, 115, 51];

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [art, before, built, out] = arguments.as_slice() else {
        return Err("usage: amiga_choice <art> <before> <amiga assets> <out>".into());
    };
    let (art, before, built, out) =
        (PathBuf::from(art), PathBuf::from(before), PathBuf::from(built), PathBuf::from(out));
    std::fs::create_dir_all(&out)?;
    let mut report = String::from("# The choices of the Amiga chain, measured\n\n");
    writeln!(
        report,
        "Measures by `amiga_choice`: ΔE (Oklab × 100) seen from near / from far (blur of 0.5 and 1.5 screen \
         pixels), against the full-quality master, over the veiled field of the season's painting.\n"
    )?;

    // The paintings, before the flowers: the veiled field is the background.
    let shifts = shifts(&art)?;
    let mut screens = Vec::new();
    for path in paintings(&art)? {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let image = painting(&art, &name, &path)?;
        let shift = shifts.iter().find(|(painting, _)| *painting == name).map_or(0.0, |(_, shift)| *shift);
        screens.push((name.clone(), image, shift));
    }
    let masters = Masters::open(&art.join("amiga").join("masters"))?;
    let tile = masters.manifest.tile;

    // The flower filters, reduction stage (true alpha) and final stage (mask and 24 colours).
    let mut filter_rows = vec![(Mean::default(), Mean::default()); FILTERS.len()];
    let mut stage_rows: Vec<String> = Vec::new();
    let mut mask_rows: Vec<String> = Vec::new();
    let mut frost_report = String::new();
    for (season_index, season) in seasons().iter().enumerate() {
        let (_, image, shift) = screens
            .iter()
            .find(|(name, ..)| *name == format!("garden-{season}"))
            .ok_or("the season's painting is missing")?;
        let screen = backdrop::screen(image, *shift, &dress(&format!("garden-{season}")));
        let backing = Backing::field(&screen);
        let under = patches(&screen);
        let old_model =
            image::open(before.join("art-amiga").join(format!("blossoms-{season}.png")))?.into_rgba8();
        let old_sheet = read_hhs(&before.join("build-amiga").join(format!("blossoms-{season}.hhs")))?;
        let (old_statics, _) = read_hhp(&before.join("build-amiga").join(format!("garden-{season}.hhp")))?;
        let old_colours: Vec<Lab> = old_statics.iter().map(|colour| lab(*colour)).collect();

        // The references and the reductions with each filter.
        let mut seen = Vec::new();
        let mut reduced: Vec<Vec<Vec<Linear>>> = vec![Vec::new(); FILTERS.len()];
        for frame in 0..6_u16 {
            for slot in 0..6_u16 {
                let master = masters.tile(&masters.blossom_path(season, frame, slot))?;
                let fine = shrink_tile(&master, tile, BIG as u16, Filter::Area);
                seen.push(Seen::new(&fine, &under));
                for (index, filter) in FILTERS.iter().enumerate() {
                    reduced[index].push(shrink_tile(&master, tile, BLOSSOM_CELL, *filter));
                }
            }
        }
        // The full-colour cells with each filter: mask, halftones and outline.
        let full_cells = |cells: &[Vec<Linear>]| -> Cells {
            let side = CELL * 6;
            let mut pixels = vec![[0.0; 4]; side * CELL * 7];
            for (index, cell) in cells.iter().enumerate() {
                let (slot, frame) = (index % 6, index / 6);
                for (at, pixel) in cell.iter().enumerate() {
                    pixels[(frame * CELL + at / CELL) * side + slot * CELL + at % CELL] = *pixel;
                }
            }
            blossoms::Shrunk { cell: BLOSSOM_CELL, pixels }.cells(&[], &backing)
        };
        let mut best = (f32::MAX, 0);
        for (index, cells) in reduced.iter().enumerate() {
            let full = full_cells(cells);
            let colours = season_flowers(&full.samples());
            let mut stage = Mean::default();
            let mut fin = Mean::default();
            for (at, cell) in cells.iter().enumerate() {
                stage.add(seen[at].loss(cell));
                fin.add(seen[at].loss(&on(&full, &colours, at % 6, at / 6)));
            }
            filter_rows[index].0.add(stage.get());
            filter_rows[index].1.add(fin.get());
            if fin.get()[0] < best.0 {
                best = (fin.get()[0], index);
            }
            eprintln!("{season} {} {} {}", FILTERS[index].name(), stage.cell(), fin.cell());
        }

        // Before and after, stage by stage, with the chain's filter.
        let chosen =
            FILTERS.iter().position(|filter| *filter == hirahira_assets::amiga::BLOSSOM_FILTER).unwrap_or(0);
        let full = full_cells(&reduced[chosen]);
        let colours = season_flowers(&full.samples());
        let new_sheet = read_hhs(&built.join(format!("blossoms-{season}.hhs"))).ok();
        let new_statics =
            read_hhp(&built.join(format!("garden-{season}.hhp"))).ok().map(|(statics, _)| statics);
        let mut stages = vec![Mean::default(); 8];
        let mut masks = vec![Mean::default(); RULES.len()];
        let mut rows_board = vec![Vec::new(); 3];
        for (at, view) in seen.iter().enumerate() {
            let (slot, frame) = (at % 6, at / 6);
            let old = old_shrink(&old_model, slot as u32, frame as u32);
            let old_threshold = threshold(&old);
            let old_final = hhs_cell(&old_sheet, &old_statics, slot, frame);
            stages[0].add(view.loss(&old));
            stages[1].add(view.loss(&old_threshold));
            stages[2].add(view.loss(&quantized(&old_threshold, &old_colours)));
            stages[3].add(view.loss(&old_final));
            let new = &reduced[chosen][at];
            let cell = full.cell(slot as u16, frame as u16);
            stages[4].add(view.loss(new));
            stages[5].add(view.loss(&decided(&flower_only(&cell))));
            stages[6].add(view.loss(&on(&full, &colours, slot, frame)));
            let new_final = match (&new_sheet, &new_statics) {
                (Some(sheet), Some(statics)) => hhs_cell(sheet, statics, slot, frame),
                _ => on(&full, &colours, slot, frame),
            };
            stages[7].add(view.loss(&new_final));
            // The mask rules, on the same reduction.
            for (index, rule) in RULES.iter().enumerate() {
                masks[index].add(view.loss(&rule.apply(new, &backing)));
            }
            if frame == 0 || frame == 4 {
                rows_board[0].push(shrink_tile(
                    &masters.tile(&masters.blossom_path(season, frame as u16, slot as u16))?,
                    tile,
                    BIG as u16,
                    Filter::Area,
                ));
                rows_board[1].push(old_final);
                rows_board[2].push(new_final);
            }
        }
        let names = [
            "before: 160 master, box to 40",
            "before: threshold at 0.5",
            "before: 24 fixed colours",
            "before: `.hhs` with the outline",
            "now: 1280 master, chain filter",
            "now: mask from 0.35, halftones towards the background",
            "now: 24 fixed colours",
            "now: `.hhs` with the outline",
        ];
        for (name, mean) in names.iter().zip(&stages) {
            stage_rows.push(format!("| {season} | {name} | {} |", mean.cell()));
        }
        for (rule, mean) in RULES.iter().zip(&masks) {
            mask_rows.push(format!("| {season} | {} | {} |", rule.name(), mean.cell()));
        }
        writeln!(report, "- {season}: the best filter for the final stage is {}", FILTERS[best.1].name())?;
        board(&rows_board, backing.colour).save(out.join(format!("before-after-{season}.png")))?;
        let _ = season_index;

        // The frost, only once.
        if season_index == 0 {
            let master = masters.tile(&masters.frost_path(Frost::Retouched))?;
            let view = Seen::new(&shrink_tile(&master, tile, BIG as u16, Filter::Area), &under);
            let simple_master = masters.tile(&masters.frost_path(Frost::Simple))?;
            let simple_view = Seen::new(&shrink_tile(&simple_master, tile, BIG as u16, Filter::Area), &under);
            let ice: Vec<Lab> = blossoms::FROST_TONES.iter().map(|tone| lab(*tone)).collect();
            let old = old_shrink(&old_model, 0, 6);
            let old_tones = blossoms::retouch(&old, BLOSSOM_CELL);
            let tones = |tones: &[Option<Lab>]| -> Vec<Linear> {
                tones.iter().map(|tone| tone.map_or([0.0; 4], |colour| opaque(from_oklab(colour)))).collect()
            };
            writeln!(frost_report, "| stage | against `FROST` | against `FROST_SIMPLE` |\n|---|---|---|")?;
            writeln!(frost_report, "| before: 160 master, box to 40 | {} | |", {
                let mut m = Mean::default();
                m.add(view.loss(&old));
                m.cell()
            })?;
            writeln!(frost_report, "| before: retouch | {} | |", {
                let mut m = Mean::default();
                m.add(view.loss(&tones(&old_tones)));
                m.cell()
            })?;
            for filter in FILTERS {
                let new = shrink_tile(&master, tile, BLOSSOM_CELL, filter);
                let retouched = tones(&blossoms::retouch(&new, BLOSSOM_CELL));
                let simple = shrink_tile(&simple_master, tile, BLOSSOM_CELL, filter);
                let plain = tones(&blossoms::plain_frost(&simple));
                let reduced_cell = one(view.loss(&new));
                let retouched_cell = one(view.loss(&retouched));
                let simple_cell = one(simple_view.loss(&simple));
                let plain_cell = one(simple_view.loss(&plain));
                let plain_frost_cell = one(view.loss(&plain));
                writeln!(
                    frost_report,
                    "| now, {}: reduction / retouch | {} / {} | |",
                    filter.name(),
                    reduced_cell,
                    retouched_cell
                )?;
                writeln!(
                    frost_report,
                    "| now, {}: simple frost, reduction / ice tones | {} | {} / {} |",
                    filter.name(),
                    plain_frost_cell,
                    simple_cell,
                    plain_cell
                )?;
            }
            let _ = ice;
        }
    }
    writeln!(
        report,
        "\n## Flowers: the reduction filters\n\nMean of the four seasons. Reduction: the cell with the true alpha; final: the chain's mask, the halftones and the 24 fixed colours chosen for that filter, without the outline.\n\n| filter | reduction | final |\n|---|---|---|"
    )?;
    for (filter, (stage, fin)) in FILTERS.iter().zip(&filter_rows) {
        writeln!(report, "| {} | {} | {} |", filter.name(), stage.cell(), fin.cell())?;
    }
    writeln!(
        report,
        "\n## Flowers: the one-bit mask\n\nWith the chain's filter, without the 24 colours.\n\n| season | rule | near / far |\n|---|---|---|"
    )?;
    for row in &mask_rows {
        writeln!(report, "{row}")?;
    }
    writeln!(
        report,
        "\n## Flowers: before and after, stage by stage\n\nThe outline is intended: it adds a shadow the master does not have, and the stage with the outline moves away from the master on purpose.\n\n| season | stage | near / far |\n|---|---|---|"
    )?;
    for row in &stage_rows {
        writeln!(report, "{row}")?;
    }
    writeln!(report, "\n## Frost\n\nOne cell, over the spring field.\n\n{frost_report}")?;

    // The digits: the old fixed thresholds against the nearest tone, on the paper.
    let height = DIGIT_HEIGHT as u16;
    let coverage = digits::coverage(height, 2);
    let inks = screen_inks();
    let paper = linear(inks[2]);
    let ink = linear(inks[0]);
    let (cell_width, cell_height) = digits::cell(height);
    let row_width = usize::from(cell_width) * 10;
    let ideal: Vec<[f32; 3]> = coverage
        .iter()
        .map(|share| core::array::from_fn(|c| paper[c] + (ink[c] - paper[c]) * share))
        .collect();
    let old: Vec<[f32; 3]> = coverage
        .iter()
        .map(|share| {
            let value = (share * 255.0).round() as u16;
            OLD_LEVELS
                .iter()
                .position(|level| value >= u16::from(*level))
                .map_or(paper, |level| linear(inks[usize::from(TEXT_INKS[level + 1])]))
        })
        .collect();
    let new: Vec<[f32; 3]> = coverage
        .iter()
        .map(|share| digits::tone(*share).map_or(paper, |index| linear(inks[usize::from(index)])))
        .collect();
    let digit_loss = |candidate: &[[f32; 3]]| -> [f32; 2] {
        [0.5, 1.5].map(|sigma| {
            let (a, b) = (gaussian(&ideal, row_width, sigma), gaussian(candidate, row_width, sigma));
            a.iter().zip(&b).map(|(x, y)| delta_e(oklab(*x), oklab(*y))).sum::<f32>() / a.len() as f32
        })
    };
    let _ = cell_height;
    let (o, n) = (digit_loss(&old), digit_loss(&new));
    writeln!(
        report,
        "## Digits\n\nThe sheet of the ten digits on the ema's paper, against the true coverage at 8 × 8 samples, blurred by 0.5 and 1.5 pixels.\n\n| tones | near / far |\n|---|---|\n| before: fixed thresholds at 3/4, 9/20 and 1/5 | {:.2} / {:.2} |\n| now: the tone nearest to the ink on the paper | {:.2} / {:.2} |\n",
        o[0], o[1], n[0], n[1]
    )?;

    // The paintings: the filters from the source, against the blurred source.
    writeln!(
        report,
        "## Paintings: the reduction filters\n\nThe crop of the source in linear light against the reduced screen, enlarged to the pixel at the size of the source; both blurred by 1 and 3 screen pixels. Before the veil and the colours.\n\n| painting | filter | near / far |\n|---|---|---|"
    )?;
    let painting_filters =
        [Filter::Area, Filter::Lanczos3, Filter::Mitchell, Filter::Sharpened(0.25), Filter::Sharpened(0.5)];
    for (name, image, shift) in &screens {
        let (x, y, width, height) = backdrop::crop(image.width(), image.height(), *shift);
        let (width, height) = (width as usize, height as usize);
        let source: Vec<[f32; 3]> = (0..width * height)
            .map(|at| linear(image.get_pixel(x + (at % width) as u32, y + (at / width) as u32).0))
            .collect();
        let step = [width as f32 / WIDTH as f32, height as f32 / HEIGHT as f32];
        let sigmas = [1.0, 3.0].map(|pixels: f32| pixels * step[1]);
        let blurred: Vec<Vec<Lab>> = sigmas
            .iter()
            .map(|sigma| gaussian(&source, width, *sigma).into_iter().map(oklab).collect())
            .collect();
        for filter in painting_filters {
            let reduced = backdrop::reduce_with(image, *shift, filter);
            let big: Vec<[f32; 3]> = (0..width * height)
                .map(|at| {
                    let (sx, sy) =
                        (((at % width) as f32 / step[0]) as usize, ((at / width) as f32 / step[1]) as usize);
                    reduced[sy.min(HEIGHT - 1) * WIDTH + sx.min(WIDTH - 1)]
                })
                .collect();
            let losses: Vec<f32> = sigmas
                .iter()
                .zip(&blurred)
                .map(|(sigma, want)| {
                    let seen = gaussian(&big, width, *sigma);
                    seen.iter().zip(want).map(|(pixel, want)| delta_e(oklab(*pixel), *want)).sum::<f32>()
                        / seen.len() as f32
                })
                .collect();
            writeln!(report, "| {name} | {} | {:.2} / {:.2} |", filter.name(), losses[0], losses[1])?;
            eprintln!("{name} {} {losses:?}", filter.name());
        }
    }
    // The written paintings, before and after: the decoded screen against the veiled painting, outside
    // the mount.
    writeln!(
        report,
        "\n## Paintings: the `.hhp` file, before and after\n\nThe decoded screen against the reduced and veiled painting (before the colours), outside the mount, blurred by 0.5 and 1.5 pixels.\n\n| painting | before | now |\n|---|---|---|"
    )?;
    let mount = mount();
    for (name, image, shift) in &screens {
        let want = backdrop::screen(image, *shift, &dress(name));
        let measure = |path: &Path| -> Result<[f32; 2]> {
            let (_, screen) = read_hhp(path)?;
            Ok([0.5, 1.5].map(|sigma| {
                let (a, b) = (gaussian(&want, WIDTH, sigma), gaussian(&screen, WIDTH, sigma));
                let (sum, count) = a
                    .iter()
                    .zip(&b)
                    .zip(&mount.pixels)
                    .filter(|(_, covered)| covered.is_none())
                    .fold((0.0, 0), |(sum, count), ((x, y), _)| {
                        (sum + delta_e(oklab(*x), oklab(*y)), count + 1)
                    });
                sum / count.max(1) as f32
            }))
        };
        let old = measure(&before.join("build-amiga").join(format!("{name}.hhp")))?;
        let new = measure(&built.join(format!("{name}.hhp"))).unwrap_or([f32::NAN; 2]);
        writeln!(report, "| {name} | {:.2} / {:.2} | {:.2} / {:.2} |", old[0], old[1], new[0], new[1])?;
    }
    std::fs::write(out.join("choices.md"), report)?;
    sheets(&masters, &screens, &out.join("sheets"))?;
    println!("{}", out.join("choices.md").display());
    Ok(())
}

/// A premultiplied pixel in 8-bit sRGB with the alpha not premultiplied.
fn straight(pixel: Linear) -> [u8; 4] {
    if pixel[3] < 0.5 / 255.0 {
        return [0; 4];
    }
    let [r, g, b] = rgb([0, 1, 2].map(|channel| pixel[channel] / pixel[3]));
    [r, g, b, (pixel[3] * 255.0).round() as u8]
}

/// The sources of the comparison sheets in `out` (see the header).
fn sheets(masters: &Masters, screens: &[(String, RgbImage, f32)], out: &Path) -> Result<()> {
    std::fs::create_dir_all(out)?;
    let tile = masters.manifest.tile;
    let side = BIG as u32;
    let put = |image: &mut RgbaImage, column: u32, row: u32, pixels: &[Linear]| {
        for (at, pixel) in pixels.iter().enumerate() {
            let (x, y) = (at as u32 % side, at as u32 / side);
            image.put_pixel(column * side + x, row * side + y, image::Rgba(straight(*pixel)));
        }
    };
    let backings: Vec<Backing> = seasons()
        .iter()
        .map(|season| {
            screens
                .iter()
                .find(|(name, ..)| *name == format!("garden-{season}"))
                .map_or(Backing::plain([60, 70, 50]), |(name, image, shift)| {
                    Backing::field(&backdrop::screen(image, *shift, &dress(name)))
                })
        })
        .collect();
    let retouched = blossom_cells(masters, &backings, Frost::Retouched)?;
    let simple = blossom_cells(masters, &backings, Frost::Simple)?;
    let frost =
        shrink_tile(&masters.tile(&masters.frost_path(Frost::Retouched))?, tile, BIG as u16, Filter::Area);
    let frost_simple =
        shrink_tile(&masters.tile(&masters.frost_path(Frost::Simple))?, tile, BIG as u16, Filter::Area);
    let mut alone = RgbaImage::new(side, side);
    put(&mut alone, 0, 0, &frost_simple);
    alone.save(out.join("frost-simple-160.png"))?;
    for (index, season) in seasons().iter().enumerate() {
        let mut big = RgbaImage::new(6 * side, 7 * side);
        for frame in 0..6_u16 {
            for slot in 0..6_u16 {
                let master = masters.tile(&masters.blossom_path(season, frame, slot))?;
                put(
                    &mut big,
                    u32::from(slot),
                    u32::from(frame),
                    &shrink_tile(&master, tile, BIG as u16, Filter::Area),
                );
            }
        }
        put(&mut big, 0, 6, &frost);
        big.save(out.join(format!("blossoms-{season}.png")))?;
        let mut small = RgbaImage::new(6 * CELL as u32, 7 * CELL as u32);
        let mut place = |cells: &Cells, from: (u16, u16), to: (u32, u32)| {
            for (at, pixel) in cells.cell(from.0, from.1).iter().enumerate() {
                let colour = pixel.colour().map_or([0; 4], |colour| {
                    let [r, g, b] = rgb(from_oklab(colour));
                    [r, g, b, 255]
                });
                small.put_pixel(
                    to.0 * CELL as u32 + at as u32 % CELL as u32,
                    to.1 * CELL as u32 + at as u32 / CELL as u32,
                    image::Rgba(colour),
                );
            }
        };
        for frame in 0..6_u16 {
            for slot in 0..6_u16 {
                place(&retouched[index].1, (slot, frame), (u32::from(slot), u32::from(frame)));
            }
        }
        place(&retouched[index].1, (6, 3), (0, 6));
        place(&simple[index].1, (6, 3), (1, 6));
        small.save(out.join(format!("blossoms-{season}-40.png")))?;
    }
    Ok(())
}
