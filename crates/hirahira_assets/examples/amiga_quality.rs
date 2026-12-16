//! Dove gli asset dell'Amiga perdono qualità: ricostruisce, stadio per stadio, la catena che porta
//! ogni asset dalla sorgente allo schermo hires, con le stesse funzioni di `hirahira-assets amiga`,
//! e misura ogni passo contro il riferimento ideale e contro lo stadio di prima.
//!
//! `cargo run --release -p hirahira_assets --example amiga_quality -- assets/art assets/build/amiga
//! assets/build/amiga-quality`
//!
//! Legge i modelli in massima qualità da `<uscita>/masters`, che disegna l'esempio
//! `amiga_masters` di `hirahira_render`, gli asset scritti in `<asset amiga>` (per verificare che
//! la catena ricostruita dia gli stessi byte) e scrive in `<uscita>`:
//!
//! - `ideali/`: i riferimenti ideali alla misura finale, in colore pieno e con l'alfa;
//! - `stadi/<famiglia>/`: ogni stadio come immagine, e la mappa di calore della sua differenza
//!   dal riferimento;
//! - `tavole/`: le tavole di confronto, ingrandite al pixel;
//! - `misure.md` e `misure.csv`: le misure di ogni stadio e la classifica dei passi.
//!
//! I nomi, gli stadi e le misure sono spiegati in `assets/build/amiga-quality/README.md`. Tutto è
//! deterministico: gli stessi file in ingresso danno gli stessi byte.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines,
    reason = "misure e coordinate di immagini piccole; un esempio che si legge dall'alto in basso"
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
#[allow(dead_code, reason = "qui basta unpack: unpack_rows serve al gioco e si prova in pack.rs")]
mod unpack;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const WIDTH: usize = SCREEN_WIDTH as usize;
const HEIGHT: usize = SCREEN_HEIGHT as usize;
/// Il lato di una cella dei fiori.
const SIDE: usize = BLOSSOM_CELL as usize;
/// Il lato di una tessera dei modelli in massima qualità: sedici celle.
const MASTER: u32 = 16 * BLOSSOM_CELL as u32;
/// Le righe della tavola dei fiori: i sei fotogrammi.
const FRAMES: usize = 6;
/// I nomi dei fotogrammi, per le tabelle.
const FRAME_NAMES: [&str; FRAMES] =
    ["aperto", "aperto 2/3", "aperto 1/3", "bocciolo", "girato 30°", "girato 60°"];
/// I colori della coppia nel banco degli sprite (`PAIR_SLOTS` di `sprites.rs`).
const PAIR_SLOTS: usize = 13;
/// I colori riservati dello sboccio (`BLOOM_COUNT` di `copper.rs` del gioco).
const BLOOM_SLOTS: usize = 8;
/// La parte dei pixel da cui un colore conta per i toni di un fiore (`tones_of` di `app.rs`).
const TONE_SHARE: u32 = 3;
/// La riga del campo da cui si mettono i fiori sul dipinto per lo stadio dello schermo.
const SCREEN_ROW: usize = 3;
/// L'alfa da cui un pixel conta nelle misure.
const COUNTED: f32 = 0.01;
/// La matrice di Bayer 4 × 4, per la retinatura ordinata.
const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

// ---------------------------------------------------------------------------------------------
// Le immagini

/// Un'immagine in luce lineare con l'alfa premoltiplicata.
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

    /// Da sRGB a 8 bit con l'alfa non premoltiplicata.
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

    /// sRGB a 8 bit con l'alfa non premoltiplicata, per salvarla.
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

    /// Una tessera tonda ridotta di `factor` con l'area esatta, stretta di 15/16 come le celle.
    fn boxed(&self, factor: usize) -> Self {
        self.squeezed(factor, Filter::Area)
    }

    /// Una tessera tonda ridotta di `factor` con il filtro `filter`, stretta di 15/16 come le
    /// celle ([`shrink_tile`]).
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
// Le famiglie, gli stadi e le misure

/// Uno stadio della catena di una famiglia.
struct Stage {
    /// Il nome del file, con il numero dello stadio.
    slug: String,
    /// L'etichetta nelle tavole, corta.
    label: String,
    /// Che cosa fa questo passo, per le tabelle.
    what: String,
    picture: Picture,
    /// Lo sfondo su cui si vede lo stadio.
    under: Vec<[f32; 3]>,
    /// Lo sfondo su cui si vede il riferimento quando lo si confronta con questo stadio.
    ideal_under: Vec<[f32; 3]>,
    /// Lo stadio di prima, se c'è.
    previous: Option<usize>,
    /// Vero per i passi della catena vera, falso per le varianti che si propongono.
    chain: bool,
    /// Vero per i passi voluti: cambiano l'immagine apposta (il velo, il contorno, il ritocco).
    deliberate: bool,
}

/// Una famiglia di asset: gli stadi, il primo è il riferimento ideale.
struct Family {
    name: String,
    title: String,
    stages: Vec<Stage>,
    /// I pixel che contano nelle misure; se manca, quelli che hanno alfa in qualche stadio.
    counted: Option<Vec<bool>>,
    /// Le tavole: nome, ingrandimento, stadi da mostrare, stadi di cui mostrare la mappa di
    /// calore e i ritagli (nome, x, y, larghezza, altezza).
    boards: Vec<Board>,
}

struct Board {
    name: String,
    scale: u32,
    stages: Vec<usize>,
    heats: Vec<usize>,
    crops: Vec<(String, [usize; 4])>,
}

/// Le misure di uno stadio.
#[derive(Clone)]
struct Measure {
    family: String,
    slug: String,
    label: String,
    what: String,
    ideal: Summary,
    previous: Option<Summary>,
    /// Di quanto cresce la differenza media dal riferimento rispetto allo stadio di prima.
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

/// Misura gli stadi di una famiglia, ne scrive le immagini e le tavole.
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
    let folder = out.join("stadi").join(&family.name);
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
            save_rgb(&folder.join(format!("{}-calore.png", stage.slug)), &heat_image(&to_ideal, width))?;
        }
        shown.push(srgb(&seen));
        ideal_deltas.push(to_ideal);
    }
    for board in &family.boards {
        let image = draw_board(family, board, &shown, &ideal_deltas, &counted);
        save_rgb(&out.join("tavole").join(format!("{}.png", board.name)), &image)?;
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

/// Una tavola: in alto il titolo e la scala del calore, poi per ogni ritaglio una riga con gli
/// stadi da sinistra a destra e le mappe di calore, ciascuno con la differenza media dal
/// riferimento nel ritaglio.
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
                .map(|&index| (format!("calore {}", family.stages[index].label), None, Some(index))),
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
    // La scala del calore.
    let mut x = gap;
    let y = gap + 7 * 3 + gap;
    write(&mut image, (x, y), "calore: ΔE oklab x100", label, DIM);
    x += text_width("calore: ΔE oklab x100 ", label);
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
    // Le intestazioni delle colonne.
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
                "riferimento".to_owned()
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
// Le sorgenti

/// Un dipinto riletto da un `.hhp`: i colori 0–23, gli insiemi e gli indici.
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
            return Err(format!("{}: non è un HHPN 1", path.display()).into());
        }
        let colour = |at: usize| [file[at], file[at + 1], file[at + 2]];
        let statics = (0..24).map(|index| colour(24 + 3 * index)).collect();
        let sets = (0..word(&file, 14))
            .map(|set| (0..16).map(|index| colour(96 + 3 * (16 * set + index))).collect())
            .collect();
        let mut pixels = vec![0; WIDTH * HEIGHT];
        if unpack::unpack(&file[912..912 + long(&file, 20)], &mut pixels) != Some(pixels.len()) {
            return Err(format!("{}: il flusso non si decodifica", path.display()).into());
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

/// La tessera (`column`, `row`) di un modello in massima qualità.
fn tile(master: &RgbaImage, column: u32, row: u32) -> Picture {
    let cut = image::imageops::crop_imm(master, column * MASTER, row * MASTER, MASTER, MASTER).to_image();
    Picture::from_rgba(&cut)
}

fn has_alpha(picture: &Picture) -> bool {
    picture.pixels.iter().any(|pixel| pixel[3] > 0.0)
}

/// Il dipinto di una stagione, a colori pieni: ridotto, con il velo e l'ombra, e la montatura.
struct Screen {
    name: String,
    /// Il dipinto tagliato, a piena risoluzione, in luce lineare, e le sue misure.
    cut: (Vec<[f32; 3]>, usize, usize),
    /// Il taglio nel dipinto originale: x, y, larghezza, altezza, e le misure dell'originale.
    crop: ([u32; 4], (u32, u32)),
    /// I colori unici del dipinto originale.
    original_colours: usize,
    reduced: Vec<[f32; 3]>,
    shaded: Vec<[f32; 3]>,
    targets: Vec<Target>,
    statics: Vec<Rgb>,
    hhp: Hhp,
}

impl Screen {
    /// Il colore che il riferimento vuole in ogni pixel: il dipinto con il velo, la montatura nei
    /// suoi colori, inchiostro e carta nei colori fissi.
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

    /// Il colore medio del velo sopra il campo, in luce lineare: lo sfondo dei fiori nelle misure.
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
        return Err("uso: amiga_quality <art> <asset amiga> <uscita>".into());
    };
    let (art, build, out) = (PathBuf::from(art), PathBuf::from(build), PathBuf::from(out));
    let masters_dir = out.join("masters");
    let mut measures = Vec::new();
    let mut notes = String::new();

    // Le sorgenti dei fiori: i modelli da 1280 ridotti come fa l'esportatore.
    let masters = Masters::open(&art.join("amiga").join("masters"))?;
    let models = masters.shrink(BLOSSOM_CELL, BLOSSOM_FILTER, Frost::Retouched)?;
    let frost_tones = blossoms::retouch(&models[0].1.frost(), BLOSSOM_CELL);

    // I dipinti: ridotti, velati, con la montatura, e quelli scritti.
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
    // Le celle a pieno colore sopra il campo della stagione, i loro colori fissi e le tavole,
    // verificate contro i file scritti.
    let backings: Vec<Backing> = seasons()
        .iter()
        .map(|season| {
            screens
                .iter()
                .find(|screen| screen.name == format!("garden-{season}"))
                .map_or(Backing::plain([60, 70, 50]), |screen| Backing::field(&screen.shaded))
        })
        .collect();
    let cells_all = blossom_cells(&art, &backings, Frost::Retouched)?;
    let statics = statics(&cells_all);
    let mut sheets = Vec::new();
    for ((season, cells), colours) in cells_all.iter().zip(&statics) {
        let palette: Vec<Lab> = colours.iter().map(|colour| lab(*colour)).collect();
        let sheet = cells.sheet(&palette);
        let same = std::fs::read(build.join(format!("blossoms-{season}.hhs")))? == sheet.chunky();
        writeln!(
            notes,
            "- `blossoms-{season}.hhs` ricostruito dalla catena: {}",
            if same { "uguale byte per byte" } else { "DIVERSO" }
        )?;
        sheets.push(sheet);
    }
    for screen in &mut screens {
        screen.statics.clone_from(&statics[hirahira_assets::amiga::season_of(&screen.name)]);
    }
    let screen_of = |season: &str| screens.iter().find(|screen| screen.name == format!("garden-{season}"));

    // I fiori, stagione per stagione.
    let mut ideals = Vec::new();
    let mut frame_rows: Vec<(String, [[f32; FRAMES]; 3])> = Vec::new();
    let mut slot_rows: Vec<String> = Vec::new();
    let mut bloom_rows: Vec<String> = Vec::new();
    let mut step_rows: Vec<String> = Vec::new();
    let mut variant_rows: Vec<String> = Vec::new();
    for (index, (season, cells)) in models.iter().enumerate() {
        let screen = screen_of(season).ok_or("manca il dipinto della stagione")?;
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
            ideals.push(("brina".to_owned(), tile(&catalogue, 0, 6).lanczos(16)));
        }
        let model = shrunk_picture(cells).crop(0, 0, size, size);
        // Le celle a pieno colore senza il contorno: la maschera decisa sullo sfondo, le
        // mezzetinte.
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
        // Il banco degli sprite: per ogni posto, con ogni compagno, i 13 colori della coppia.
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
            // Lo sboccio: i fiori aperti del gruppo in 8 colori, da soli e con un altro tipo.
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
        // Lo schermo: i fiori sopra il dipinto dello schermo, dalla riga SCREEN_ROW del campo.
        let (left, top) = (FIELD.x as usize, FIELD.y as usize + SCREEN_ROW * SIDE);
        let region = |colours: &[[f32; 3]]| -> Vec<[f32; 3]> {
            (0..size * size).map(|at| colours[(top + at / size) * WIDTH + left + at % size]).collect()
        };
        let amiga_screen = screen.hhp.screen();
        let full = region(&screen.shaded);
        let mut on_screen = stage(
            "08-schermo",
            "schermo",
            "sul dipinto dello schermo, con i colori del copper",
            outlined.clone(),
            &region(&amiga_screen),
            Some(6),
        );
        on_screen.ideal_under = full;
        let mut outline_stage = stage(
            "06-contorno",
            "contorno",
            "contorno di 2 pixel a destra e sotto (il file `.hhs`)",
            outlined.clone(),
            &under,
            Some(5),
        );
        outline_stage.deliberate = true;
        let mut simplified = stage(
            "01-rig-amiga",
            "rig amiga",
            "rig semplificati per l'Amiga (5 fiori), Lanczos a 40",
            simple,
            &under,
            Some(0),
        );
        simplified.deliberate = true;
        let bank_stage = stage(
            "07-banco-sprite",
            "banco sprite",
            "la coppia che cade: 13 colori del banco degli sprite, col compagno peggiore",
            banked,
            &under,
            Some(6),
        );
        let family = Family {
            name: format!("fiori-{season}"),
            title: format!("Fiori, {season}: dal rig allo schermo"),
            stages: vec![
                stage(
                    "00-ideale",
                    "ideale",
                    "rig del catalogo a 640 px con le pennellate, Lanczos a 40",
                    ideal.clone(),
                    &under,
                    None,
                ),
                simplified,
                stage("02-box-da-640", "box da 640", "filtro box invece di Lanczos", boxed, &under, Some(1)),
                stage(
                    "03-modello",
                    "modello 1280",
                    "modello a 1280 px con 4 campioni per pixel, ridotto a 40 col filtro della catena",
                    model,
                    &under,
                    Some(2),
                ),
                stage(
                    "04-alfa",
                    "alfa a 1 bit",
                    "alfa a 1 bit decisa sullo sfondo, con le mezzetinte verso lo sfondo",
                    threshold,
                    &under,
                    Some(3),
                ),
                stage(
                    "05-colori-fissi",
                    "24 colori fissi",
                    "colore più vicino in Oklab tra i 24 fissi della stagione",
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
                    name: format!("fiori-{season}-aperti"),
                    scale: 8,
                    stages: (0..9).collect(),
                    heats: vec![4, 5, 8],
                    crops: (0..6)
                        .map(|slot| (format!("{slot} {}", names[slot]), [slot * SIDE, 0, SIDE, SIDE]))
                        .collect(),
                },
                Board {
                    name: format!("fiori-{season}-fotogrammi"),
                    scale: 4,
                    stages: vec![0, 3, 6],
                    heats: vec![6],
                    crops: vec![(
                        "righe: aperto, 2/3, 1/3, bocciolo, 30°, 60°".to_owned(),
                        [0, 0, size, size],
                    )],
                },
            ],
        };
        let found = analyse(&family, &out)?;
        // Per fiore: la differenza di ogni passo dallo stadio di prima, su tutti i fotogrammi.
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
        // Per fotogramma: la differenza media dal riferimento di tre stadi.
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
        ideals.push((format!("fiori-{season}"), ideal.clone()));
        // Lo sboccio.
        let open = |picture: &Picture| picture.crop(0, 0, size, SIDE);
        let bloom_under = vec![screen.veil(); size * SIDE];
        let alone = stage(
            "02-sboccio-un-tipo",
            "sboccio 1 tipo",
            "i fiori aperti di un tipo negli 8 colori dello sboccio",
            bloom_alone,
            &bloom_under,
            Some(1),
        );
        let family = Family {
            name: format!("sboccio-{season}"),
            title: format!("Sboccio, {season}: i fiori aperti negli 8 colori riservati"),
            stages: vec![
                stage("00-ideale", "ideale", "rig del catalogo, aperto", open(&ideal), &bloom_under, None),
                stage(
                    "01-contorno",
                    "nel campo",
                    "il fiore aperto del file `.hhs`",
                    open(&outlined),
                    &bloom_under,
                    None,
                ),
                alone,
                stage(
                    "03-sboccio-due-tipi",
                    "sboccio 2 tipi",
                    "due tipi negli 8 colori, col compagno peggiore",
                    bloom_pair,
                    &bloom_under,
                    Some(1),
                ),
            ],
            counted: None,
            boards: vec![Board {
                name: format!("sboccio-{season}"),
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

    // La brina del gioco e la brina semplice proposta: stessa catena.
    let spring = &models[0];
    let catalogue =
        image::open(masters_dir.join(format!("blossoms-{}-catalogue.png", spring.0)))?.into_rgba8();
    let mut frosts = vec![(
        "brina".to_owned(),
        "Brina: dal rig FROST allo schermo".to_owned(),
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
            "brina-semplice".to_owned(),
            "Brina semplice (proposta, `--frost simple`): dal rig semplice allo schermo".to_owned(),
            "rig FROST_SIMPLE",
            Picture::from_rgba(&image::open(&simple_master)?.into_rgba8()),
            frost,
            tones,
            outlined,
        ));
    }
    for (name, title, rig_name, master, frost, tones, sheet) in frosts {
        let screen = screen_of(&spring.0).ok_or("manca il dipinto della primavera")?;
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
            "06-schermo",
            "schermo",
            "sul dipinto dello schermo",
            outlined.clone(),
            &region(&screen.hhp.screen()),
            Some(5),
        );
        on_screen.ideal_under = region(&screen.shaded);
        let mut retouch = stage(
            "04-ritocco",
            "ritocco 3 toni",
            "ritocco: luminosità smussata, 3 toni di ghiaccio, cristalli bianchi",
            retouched,
            &under,
            Some(3),
        );
        retouch.deliberate = true;
        let mut outline_stage = stage(
            "05-contorno",
            "contorno",
            "contorno nell'ombra (il file `.hhs`)",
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
                    "00-ideale",
                    "ideale",
                    &format!("{rig_name} a 640 px, Lanczos a 40"),
                    master.lanczos(16),
                    &under,
                    None,
                ),
                stage(
                    "01-box-da-640",
                    "box da 640",
                    "filtro box invece di Lanczos",
                    master.boxed(16),
                    &under,
                    Some(0),
                ),
                stage(
                    "02-modello",
                    "modello 1280",
                    "modello a 1280 px, ridotto a 40 col filtro della brina",
                    model,
                    &under,
                    Some(1),
                ),
                stage("03-alfa-soglia", "alfa a soglia", "alfa a 1 bit", threshold, &under, Some(2)),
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
                crops: vec![("bocciolo con la brina".to_owned(), [0, 0, SIDE, SIDE])],
            }],
        };
        measures.extend(analyse(&family, &out)?);
    }

    // Le sagome di atterraggio: il desktop le disegna come sagome velate, l'Amiga come quadrati
    // nel tono chiaro del fiore.
    {
        let size = 6 * SIDE;
        let mut ideal = Picture::empty(size, 4 * SIDE);
        let mut square = Picture::empty(size, 4 * SIDE);
        let mut under = vec![[0.0; 3]; size * 4 * SIDE];
        for (index, (season, _)) in models.iter().enumerate() {
            let screen = screen_of(season).ok_or("manca un dipinto")?;
            let ghosts = image::open(masters_dir.join(format!("ghosts-{season}.png")))?.into_rgba8();
            let sheet = &sheets[index];
            let sheet_width = usize::from(sheet.width());
            for slot in 0..6 {
                ideal.paste(slot * SIDE, index * SIDE, &tile(&ghosts, slot as u32, 0).lanczos(16));
                // Il tono chiaro: tra i colori di almeno il 3 % dei pixel aperti, il più luminoso.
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
            "01-quadrato",
            "quadrato amiga",
            "quadrato di 2 pixel nel tono chiaro del fiore, sullo sprite",
            square,
            &under,
            Some(0),
        );
        amiga.deliberate = true;
        let family = Family {
            name: "sagome".to_owned(),
            title: "Sagome di atterraggio: desktop e Amiga".to_owned(),
            stages: vec![
                stage(
                    "00-ideale",
                    "sagoma desktop",
                    "sagoma del desktop a 640 px, Lanczos a 40",
                    ideal,
                    &under,
                    None,
                ),
                amiga,
            ],
            counted: None,
            boards: vec![Board {
                name: "sagome".to_owned(),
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

    // Le cifre: i tratti a pennello in grande, poi i tre toni dell'inchiostro.
    {
        let height = hirahira_assets::amiga::layout::DIGIT_HEIGHT.cast_unsigned();
        let small = digits::sheet(height);
        // In grande con il margine in proporzione: la cella grande è la piccola × 16.
        let big = digits::padded(height * 16, 2 * 16);
        let written = std::fs::read(build.join("digits.hhs"))?;
        writeln!(
            notes,
            "- `digits.hhs` ricostruito dalla catena: {}",
            if written == small.chunky() { "uguale byte per byte" } else { "DIVERSO" }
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
            name: "cifre".to_owned(),
            title: "Cifre del punteggio: tratti a pennello e tre toni".to_owned(),
            stages: vec![
                stage(
                    "00-ideale",
                    "ideale",
                    "tratti campionati a 448 px, ridotti a 28 (copertura piena)",
                    ideal,
                    &under,
                    None,
                ),
                stage(
                    "01-tre-toni",
                    "tre toni",
                    "copertura in 3 livelli sui colori fissi 0–2 (il file `.hhs`)",
                    toned,
                    &under,
                    Some(0),
                ),
            ],
            counted: None,
            boards: vec![Board {
                name: "cifre".to_owned(),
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

    // Kakejiku ed ema, e i dipinti.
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
            name: format!("montatura-{}", screen.name),
            title: format!("Kakejiku ed ema, {}: colori della montatura e copper", screen.name),
            stages: vec![
                stage(
                    "00-ideale",
                    "ideale",
                    "montatura nei suoi 24 colori, a 24 bit",
                    only(&ideal_colours),
                    &under,
                    None,
                ),
                stage(
                    "01-amiga",
                    "amiga",
                    "inchiostro e carta sui fissi 0–2, il resto sul colore più vicino della riga",
                    only(&amiga_colours),
                    &under,
                    Some(0),
                ),
            ],
            counted: Some(covered.clone()),
            boards: vec![Board {
                name: format!("montatura-{}", screen.name),
                scale: 4,
                stages: vec![0, 1],
                heats: vec![1],
                crops: vec![
                    (
                        "ema".to_owned(),
                        [EMA.x as usize, EMA.y as usize, EMA.width as usize, EMA.height as usize],
                    ),
                    ("bastone e seta".to_owned(), [100, 0, 160, 64]),
                    ("rullo e pomolo".to_owned(), [96, 448, 160, 64]),
                ],
            }],
        };
        measures.extend(analyse(&family, &out)?);

        // Il dipinto: la retinatura del gioco e le varianti, con gli stessi insiemi del copper.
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
            "- `{}.hhp`: la retinatura ricostruita dà {mismatches} pixel diversi dal file",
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
            "01-ridotto",
            "ridotto",
            "640×512 a colori pieni, senza velo (Lanczos in luce lineare)",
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
                "00-ideale",
                "ideale",
                "ridotto con velo, ombre e montatura, a colori pieni",
                opaque(&ideal_colours),
                &black,
                None,
            ),
            reduced,
            stage(
                "02-amiga",
                "amiga",
                "32 colori per fascia dal copper, Floyd-Steinberg a metà forza (il file `.hhp`)",
                opaque(&amiga_colours),
                &black,
                Some(0),
            ),
            variant(
                "03-senza-retinatura",
                "senza retinatura",
                "variante: gli stessi colori, il più vicino senza retinatura",
                &none,
            ),
            variant("04-fs-piena", "fs piena", "variante: Floyd-Steinberg a forza piena", &full),
            variant(
                "05-bayer",
                "bayer 4x4",
                "variante: retinatura ordinata di Bayer 4×4 tra i due colori più vicini",
                &bayer,
            ),
            variant(
                "06-32-globali",
                "32 globali",
                "variante: 32 colori per tutto lo schermo, senza copper, FS a metà",
                &flat,
            ),
        ];
        let crops = vec![
            ("cielo e rami, in alto a destra".to_owned(), [536, 0, 104, 128]),
            ("chioma, in alto a sinistra".to_owned(), [0, 0, 120, 128]),
            ("velo, angolo del campo".to_owned(), [128, 368, 120, 128]),
            ("terra, in basso a destra".to_owned(), [400, 300, 160, 128]),
        ];
        let family = Family {
            name: format!("dipinto-{}", screen.name),
            title: format!("Dipinto {}: dal JPEG allo schermo", screen.name),
            stages,
            counted: Some(painted.clone()),
            boards: [
                Board {
                    name: format!("dipinto-{}-zone", screen.name),
                    scale: 4,
                    stages: vec![1, 0, 2],
                    heats: vec![2],
                    crops: crops.clone(),
                },
                Board {
                    name: format!("dipinto-{}-varianti", screen.name),
                    scale: 3,
                    stages: vec![0, 2, 3, 4, 5, 6],
                    heats: vec![],
                    crops,
                },
            ]
            .into_iter()
            // Lo schermo intero, una volta sola: le immagini intere degli altri sono negli stadi.
            .chain((screen.name == "garden-spring").then(|| Board {
                name: format!("dipinto-{}-intero", screen.name),
                scale: 1,
                stages: vec![0, 2],
                heats: vec![2, 3],
                crops: vec![("schermo intero, 640x512".to_owned(), [0, 0, WIDTH, HEIGHT])],
            }))
            .collect(),
        };
        let mut found = analyse(&family, &out)?;
        // Le varianti viste da vicino, pixel per pixel, e da lontano, sfocate: la retinatura si fonde.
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
        // La perdita della riduzione: il dipinto ridotto, ingrandito di nuovo, contro il taglio.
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
            "| {} | {ow}×{oh} | {w}×{h} da x = {x}, y = {y}: resta il {:.0} % | {} | {} | {:.2} / {:.1} / {:.1} |",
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
                family: format!("dipinto-{}", screen.name),
                slug: "taglio-e-riduzione".to_owned(),
                label: "riduzione a 640×512".to_owned(),
                what: format!("taglio 4:3 a {w}×{h} e riduzione a 640×512: il ridotto, ingrandito di nuovo, contro il taglio"),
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

    // I riferimenti ideali alla misura finale.
    for (name, picture) in &ideals {
        save_rgba(&out.join("ideali").join(format!("{name}.png")), &picture.rgba())?;
    }
    let report = report(&measures, &notes, &frame_rows, &slot_rows, &bloom_rows, &painting_rows)
        + &extra(&step_rows, &variant_rows);
    std::fs::write(out.join("misure.md"), report)?;
    std::fs::write(out.join("misure.csv"), csv(&measures))?;
    println!("{}", out.display());
    Ok(())
}

/// Il modello ridotto come immagine: 6 posti × 7 righe di celle.
fn shrunk_picture(cells: &Shrunk) -> Picture {
    let width = usize::from(cells.cell) * 6;
    Picture { width, height: cells.pixels.len() / width, pixels: cells.pixels.clone() }
}

/// L'alfa a soglia: pieno dove copre almeno metà, con il colore senza alfa; vuoto altrove.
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

/// Il quadrato di atterraggio del gioco (`outline` di `look.rs`): contorno di 2 pixel senza gli
/// angoli, alto 36 dalla riga 2 e largo 34 dalla colonna 3.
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

/// Come si retina un dipinto.
#[derive(Clone, Copy)]
enum Dither {
    /// Il colore più vicino.
    None,
    /// Floyd–Steinberg a serpentina in Oklab, con la forza data, come `copper::quantize`.
    Diffusion(f32),
    /// Bayer 4 × 4 tra i due colori più vicini.
    Bayer,
}

/// I colori dello schermo per i bersagli `targets`, con la tavolozza `palette` di ogni riga:
/// come `copper::quantize`, ma con la retinatura `mode`.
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

/// 32 colori per tutto lo schermo, come sceglie il copper ma senza fasce: median cut e k-means,
/// arrotondati a 24 bit.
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
        "# Misure della qualità sull'Amiga\n\nGenerato da `cargo run --release -p hirahira_assets --example amiga_quality`: non modificarlo a mano. Il README spiega stadi e misure. ΔE è la distanza in Oklab × 100 (circa 2: appena visibile); le medie sono sui pixel che contano (i fiori e il loro orlo, il dipinto senza la montatura, la montatura da sola).\n\n",
    );
    text.push_str("## Verifiche\n\n");
    text.push_str(notes);
    text.push_str("\n## La classifica per passo\n\nOgni passo della catena vera, con le stagioni e i dipinti insieme, dal più costoso per la differenza media dallo stadio di prima (media delle famiglie; il p95 e il massimo sono i più alti). Δ ideale: di quanto cresce, in media, la differenza dal riferimento ideale. Le perdite non si sommano: un passo può nascondere quella di prima.\n\n| # | passo | famiglie | ΔE dal precedente (media / p95 / max) | Δ ideale | voluto |\n|--:|---|--:|--:|--:|---|\n");
    let mut steps: Vec<(String, Vec<&Measure>)> = Vec::new();
    // La brina semplice è una proposta, non un passo del gioco: resta nella sua tabella.
    let proposal = |measure: &&Measure| measure.family.starts_with("brina-semplice");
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
            if list[0].deliberate { "sì" } else { "" }
        );
    }
    text.push_str("\n## La classifica dei passi, famiglia per famiglia\n\nOgni passo della catena vera, dal più costoso per la differenza media dallo stadio di prima; Δ ideale: di quanto cresce la differenza media dal riferimento ideale. «Voluto» segna i passi che cambiano l'immagine apposta. Le zone dicono quanta parte della differenza dal riferimento sta sui bordi, nei dettagli piccoli, nelle sfumature e nelle campiture piatte (tra parentesi la media nella zona).\n\n");
    let zone_header = ZONES.map(Zone::name).join(" | ");
    let _ = writeln!(
        text,
        "| # | famiglia | passo | Δ ideale | ΔE dal precedente (media / p95 / max) | ΔE dall'ideale | colori | {zone_header} | voluto |"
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
            if measure.deliberate { "sì" } else { "" }
        );
    }
    text.push_str("\n## Le famiglie, stadio per stadio\n");
    let mut family = String::new();
    for measure in measures {
        if measure.family != family {
            family.clone_from(&measure.family);
            let _ = write!(
                text,
                "\n### {family}\n\n| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | {zone_header} |\n|---|---|--:|--:|--:|--:|--:|--:|--:|--:|\n"
            );
        }
        let _ = writeln!(
            text,
            "| `{}`{} | {} | {:.2} / {:.1} / {:.1} | {} | {} | {} | {} |",
            measure.slug,
            if measure.chain { "" } else { " (variante)" },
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
    text.push_str("\n## I fiori per fotogramma\n\nLa differenza media dal riferimento ideale, per riga della tavola.\n\n| stagione | stadio | ");
    text.push_str(&FRAME_NAMES.join(" | "));
    text.push_str(" |\n|---|---|--:|--:|--:|--:|--:|--:|\n");
    for (season, rows) in frames {
        for (name, values) in ["alfa a soglia", "24 colori fissi", "contorno"].iter().zip(rows) {
            let cells: Vec<String> = values.iter().map(|value| format!("{value:.2}")).collect();
            let _ = writeln!(text, "| {season} | {name} | {} |", cells.join(" | "));
        }
    }
    text.push_str("\n## Il banco degli sprite, per fiore\n\nLa coppia che cade ha 13 colori: quelli dei due fiori, tutti i fotogrammi, e i meno usati si fondono nel più vicino. Per ogni fiore, con ognuno dei 6 compagni possibili (anche se stesso): quanti colori usa la coppia, la differenza media dal fiore del campo e quella con il compagno peggiore.\n\n| stagione | posto | fiore | colori della coppia | ΔE medio | ΔE peggiore (compagno) |\n|---|--:|---|--:|--:|--:|\n");
    for line in slots {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("\n## Lo sboccio, per fiore\n\nI fiori aperti del gruppo negli 8 colori riservati: da soli, e con il secondo tipo peggiore.\n\n| stagione | posto | fiore | ΔE un tipo | ΔE due tipi (compagno) |\n|---|--:|---|--:|--:|\n");
    for line in blooms {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("\n## Il taglio e la riduzione dei dipinti\n\nIl dipinto ridotto a 640×512, ingrandito di nuovo con Lanczos, contro il taglio a piena risoluzione: la differenza è il dettaglio che lo schermo non può tenere.\n\n| dipinto | originale | taglio 4:3 | colori dell'originale | colori del ridotto | ΔE media / p95 / max |\n|---|---|---|--:|--:|--:|\n");
    for line in paintings {
        text.push_str(line);
        text.push('\n');
    }
    text
}

fn extra(steps: &[String], variants: &[String]) -> String {
    let mut text = String::from(
        "\n## I passi dei fiori, fiore per fiore\n\nLa differenza media di ogni passo dallo stadio di prima, sui sei fotogrammi del fiore; l'ultima colonna è il totale, dal riferimento ideale al file `.hhs`.\n\n| stagione | posto | fiore | rig amiga | modello 1280 | alfa a 1 bit | 24 colori fissi | contorno | ideale → `.hhs` |\n|---|--:|---|--:|--:|--:|--:|--:|--:|\n",
    );
    for line in steps {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("\n## Le varianti dei dipinti, da vicino e da lontano\n\nDa vicino: la differenza pixel per pixel dal riferimento, che punisce ogni punto della retinatura. Da lontano: tutte e due le immagini sfocate con il nucleo 1 4 6 4 1, come le vede l'occhio a distanza di gioco, dove la retinatura si fonde e restano le fasce e i colori sbagliati. Media / p95, sui pixel del dipinto.\n\n| dipinto | stadio | da vicino | da lontano |\n|---|---|--:|--:|\n");
    for line in variants {
        text.push_str(line);
        text.push('\n');
    }
    text
}

fn csv(measures: &[Measure]) -> String {
    let mut text = String::from(
        "famiglia,stadio,catena,voluto,ideale_media,ideale_p95,ideale_max,precedente_media,precedente_p95,precedente_max,delta_ideale,colori",
    );
    for zone in ZONES {
        let _ = write!(text, ",{0}_pixel,{0}_errore,{0}_media", zone.name());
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
