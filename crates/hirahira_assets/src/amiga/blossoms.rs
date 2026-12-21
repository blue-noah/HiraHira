//! The Amiga flowers: from the full-quality masters ([`masters`](super::masters)) to the
//! full-colour cells with the mask ([`Cells`]), and from those to sheets on the screen colours 0–23.
//!
//! The reduced cells ([`Shrunk`]) have one column per place and one row per frame ([`FRAMES`]),
//! in linear light with premultiplied alpha. The frost row, the seventh, has only the first cell:
//! the bud with the frost, the same in every season. After it come the sway frames, if the masters
//! have them: the open flower turned by small angles, for the falling pair.
//!
//! **The full-colour cells** ([`Shrunk::cells`]) are the stable intermediate step the colours are
//! chosen from: for each pixel, empty, flower or outline, and its 24-bit colour.
//!
//! - **The mask**: a pixel is drawn if the flower covers it by at least [`COVERED`], a little
//!   more than a third. The threshold comes from the measures of the quality campaign
//!   (`docs/plans/amiga-quality.md`): with the halftones, below half the silhouette looks more
//!   like the master, and between 0.3 and 0.4 the seen difference changes by a hundredth; a rule
//!   that weighs the coverage against the flower colour and the field's deviation does no better.
//! - **The halftones of the rim**: a drawn pixel takes the colour of the flower over the
//!   background it will have underneath ([`Backing`]), the mean colour of the veiled field of the
//!   season's painting: `colour · α + background · (1 − α)`, as the shader would blend it.
//! - **The outline**, a drop shadow of [`OUTLINE`] pixels on the shaded side, right and below,
//!   sets the flower apart from the painting even where the painting has the same colour. It is
//!   the flower's coverage shifted right and down ([`SHADOW`]), decided like the flower, in the
//!   dark colour of the place: the mean of the darkest [`OUTLINE_SHARE`] of its pixels in the six
//!   frames of the sheet, with the halftones towards the background like the flower. The frost has
//!   its outline in its darkest tone, without halftones: it stays all ice, the same in every season.
//!
//! The full-colour cells have the [`ROWS`] frames of the sheet and then the sway frames, decided in
//! the same way, with the outline colour of the sheet's frames: so the sway frames change nothing
//! in the sheet's frames, in the screen colours or in the banks.
//!
//! The sheet of a season ([`Cells::sheet`]) has [`COLUMNS`] × [`ROWS`] cells: columns 0–5 are the
//! places, the rows the frames (open, open by 2/3 and by 1/3, bud, turned by 30° and by 60°); the
//! sway frames belong only to the sprites, and are not in it.
//! Column 6 has only the cell of row 3: the frost, retouched so that it reads at a glance
//! ([`retouch`]), or the simple frost ([`plain_frost`]), on the ice tones. Each pixel takes the
//! nearest colour in Oklab.

use image::RgbaImage;

use super::colour::{Lab, Rgb, from_linear, lab, linear, nearest, oklab, rgb_of, to_linear};
use super::layout::{FIELD, SCREEN_WIDTH};
use super::palette::ICE;
use super::planar::{CELL_COLOURS, Sheet};

/// The columns of a master: the six places.
pub const SLOTS: u16 = 6;
/// The rows of a master: open, open by two thirds and by one third, bud, turned by 30° and by
/// 60°, and the frost row.
pub const FRAMES: u16 = 7;
/// The columns of a sheet: the six places and the frost.
pub const COLUMNS: u16 = SLOTS + 1;
/// The rows of a sheet: the frames without the frost row.
pub const ROWS: u16 = FRAMES - 1;
/// The bud row, where the sheet keeps the frost.
pub const BUD: u16 = 3;

/// Keeps every cell of `sheet`, on the colours `colours`, within the colours a palette of the
/// `.hhc` file holds besides the transparent ([`CELL_COLOURS`]): while a cell has more, its rarest
/// colour takes the nearest of the others, in Oklab. The game keeps the cells in 4 bits; the cells
/// of the masters already fit, and come out the same.
fn fit_cells(sheet: &mut Sheet, colours: &[Lab]) {
    let side = usize::from(sheet.cell.0);
    let (width, columns) = (usize::from(sheet.width()), usize::from(sheet.grid.0));
    for cell in 0..columns * usize::from(sheet.grid.1) {
        let corner = cell / columns * side * width + cell % columns * side;
        let drawn: Vec<usize> = (0..side * side)
            .map(|at| corner + at / side * width + at % side)
            .filter(|&at| sheet.mask[at])
            .collect();
        loop {
            let mut counts = vec![0_usize; colours.len()];
            for &at in &drawn {
                counts[usize::from(sheet.pixels[at])] += 1;
            }
            let used: Vec<usize> = (0..colours.len()).filter(|&index| counts[index] > 0).collect();
            if used.len() < CELL_COLOURS {
                break;
            }
            let rarest = used.iter().copied().min_by_key(|&index| counts[index]).unwrap_or(0);
            let others: Vec<usize> = used.into_iter().filter(|&index| index != rarest).collect();
            let choices: Vec<Lab> = others.iter().map(|&index| colours[index]).collect();
            let into = u8::try_from(others[nearest(&choices, colours[rarest])]).unwrap_or(0);
            for &at in &drawn {
                if usize::from(sheet.pixels[at]) == rarest {
                    sheet.pixels[at] = into;
                }
            }
        }
    }
}

/// The cells of the sheet in the `.hhc` file, in its order: the frames of each place, column by
/// column, and then the frost, the only cell of its column ([`Sheet::cells`]).
#[must_use]
pub fn drawn_cells() -> Vec<(u16, u16)> {
    (0..SLOTS).flat_map(|column| (0..ROWS).map(move |row| (column, row))).chain([(SLOTS, BUD)]).collect()
}
/// The frost tones, darkest first: the grey-blue shadow, the pale blue and the white, the ice of
/// the palette ([`ICE`]), the same in every season.
pub const FROST_TONES: [Rgb; 3] = [ICE[2], ICE[1], ICE[0]];
/// Where the frost passes from one tone to the next, on the lightness stretched from 0 to 1
/// between the darkest 2 % and the lightest 2 % of its pixels.
pub const FROST_STEPS: [f32; 2] = [0.3, 0.72];
/// How much lighter than its neighbours a frost pixel must be to be a crystal.
pub const CRYSTAL: f32 = 0.05;
/// How much darker than its neighbours a frost pixel must be to be a groove between the petals,
/// one tone darker.
pub const GROOVE: f32 = 0.025;
/// The coverage from which a frost pixel is drawn.
pub const SHOWN: f32 = 0.5;
/// The coverage from which a pixel of the flower or of the outline is drawn, with the halftones.
pub const COVERED: f32 = 0.35;
/// The pixels of the outline, right and below.
pub const OUTLINE: usize = 2;
/// The shifts of the coverage that make the outline: up to [`OUTLINE`] pixels right and down,
/// like two passes of one pixel.
pub const SHADOW: [(usize, usize); 5] = [(1, 0), (0, 1), (2, 0), (1, 1), (0, 2)];
/// The darkest share of a place's pixels the outline colour comes from.
pub const OUTLINE_SHARE: f32 = 0.03;
/// The share of a place's outline pixels from which a colour belongs to the outline, in the sheet.
pub const COMMON: f32 = 0.1;
/// The alpha of a flower pixel in the cells image ([`Cells::image`]).
pub const FLOWER_ALPHA: u8 = 255;
/// The alpha of an outline pixel in the cells image.
pub const OUTLINE_ALPHA: u8 = 128;
/// The masters reduced to the cell: linear light with premultiplied alpha, [`SLOTS`] cells per row
/// and [`FRAMES`] rows, the frost in the first cell of the last one, then a row per sway frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Shrunk {
    /// The side of a cell.
    pub cell: u16,
    /// The pixels, row by row: red, green, blue and alpha.
    pub pixels: Vec<[f32; 4]>,
}

impl Shrunk {
    fn width(&self) -> usize {
        usize::from(self.cell * SLOTS)
    }

    /// The pixels of a cell, row by row.
    #[must_use]
    pub fn cell(&self, slot: u16, frame: u16) -> Vec<[f32; 4]> {
        let (cell, width) = (usize::from(self.cell), self.width());
        let (left, top) = (usize::from(slot) * cell, usize::from(frame) * cell);
        (top..top + cell).flat_map(|y| (left..left + cell).map(move |x| self.pixels[y * width + x])).collect()
    }

    /// The frost tile, reduced: the first of the frost row.
    #[must_use]
    pub fn frost(&self) -> Vec<[f32; 4]> {
        self.cell(0, FRAMES - 1)
    }

    /// How many sway frames there are, after the frost row.
    #[must_use]
    pub fn sway(&self) -> u16 {
        let row = self.width() * usize::from(self.cell);
        u16::try_from(self.pixels.len() / row.max(1)).unwrap_or(FRAMES).saturating_sub(FRAMES)
    }

    /// The full-colour cells over the background `backing`, with the frost `frost` already decided
    /// ([`retouch`] or [`plain_frost`]) in column [`SLOTS`], row [`BUD`].
    #[must_use]
    pub fn cells(&self, frost: &[Option<Lab>], backing: &Backing) -> Cells {
        let cell = usize::from(self.cell);
        let sway = self.sway();
        let mut cells = Cells::with_rows(self.cell, ROWS + sway);
        let under = backing.colour;
        for slot in 0..SLOTS {
            let frames: Vec<Vec<[f32; 4]>> = (0..ROWS).map(|frame| self.cell(slot, frame)).collect();
            let shade = shade(frames.iter().flatten(), backing);
            let swaying: Vec<Vec<[f32; 4]>> = (0..sway).map(|turn| self.cell(slot, FRAMES + turn)).collect();
            for (frame, pixels) in (0..ROWS + sway).zip(frames.iter().chain(&swaying)) {
                let flower: Vec<Pixel> = pixels
                    .iter()
                    .map(|pixel| {
                        if pixel[3] >= COVERED {
                            Pixel::Flower(oklab(composite(*pixel, under)))
                        } else {
                            Pixel::Empty
                        }
                    })
                    .collect();
                cells.put(slot, frame, &with_shadow(flower, pixels, cell, shade, Some(under)));
            }
        }
        let frost_pixels = self.frost();
        let frost: Vec<Pixel> = frost.iter().map(|pixel| pixel.map_or(Pixel::Empty, Pixel::Flower)).collect();
        let dark = frost.iter().filter_map(|pixel| pixel.colour()).min_by(|a, b| a[0].total_cmp(&b[0]));
        let frost = match dark {
            Some(dark) => with_shadow(frost, &frost_pixels, cell, linear(rgb_of(dark)), None),
            None => frost,
        };
        cells.put(SLOTS, BUD, &frost);
        cells
    }
}

/// The background the flowers have underneath, in the field: the mean colour, in linear light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backing {
    /// The mean colour, in linear light.
    pub colour: [f32; 3],
}

impl Backing {
    /// A background of a single colour: when the painting is not known.
    #[must_use]
    pub fn plain(colour: Rgb) -> Self {
        Self { colour: linear(colour) }
    }

    /// The background of the field of the screen `screen`, 640 × 512 in linear light (the veiled
    /// painting): the mean of the field's pixels.
    #[must_use]
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "pixel means")]
    pub fn field(screen: &[[f32; 3]]) -> Self {
        let width = usize::from(SCREEN_WIDTH.cast_unsigned());
        let pixels: Vec<[f32; 3]> = (FIELD.y..FIELD.bottom())
            .flat_map(|y| (FIELD.x..FIELD.right()).map(move |x| (x, y)))
            .map(|(x, y)| screen[usize::from(y.cast_unsigned()) * width + usize::from(x.cast_unsigned())])
            .collect();
        // In f64: with 138 240 pixels the sum in f32 loses the fourth digit.
        let count = pixels.len() as f64;
        Self {
            colour: core::array::from_fn(|channel| {
                (pixels.iter().map(|pixel| f64::from(pixel[channel])).sum::<f64>() / count) as f32
            }),
        }
    }

    /// The mean colour in Oklab.
    #[must_use]
    pub fn lab(&self) -> Lab {
        oklab(self.colour)
    }
}

/// The premultiplied pixel over the background `under`, in linear light.
#[must_use]
pub fn composite([r, g, b, alpha]: [f32; 4], under: [f32; 3]) -> [f32; 3] {
    let rest = 1.0 - alpha;
    [r + under[0] * rest, g + under[1] * rest, b + under[2] * rest]
}

/// The outline colour of a place, in linear light: the mean of the darkest [`OUTLINE_SHARE`] of
/// its visible pixels (those covered by at least [`SHOWN`]).
fn shade<'a>(pixels: impl Iterator<Item = &'a [f32; 4]>, backing: &Backing) -> [f32; 3] {
    let mut seen: Vec<(f32, [f32; 3])> = pixels
        .filter(|pixel| pixel[3] >= SHOWN)
        .map(|pixel| {
            let plain = [0, 1, 2].map(|channel| (pixel[channel] / pixel[3]).clamp(0.0, 1.0));
            (oklab(plain)[0], plain)
        })
        .collect();
    if seen.is_empty() {
        return backing.colour;
    }
    seen.sort_by(|a, b| a.0.total_cmp(&b.0));
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "counts"
    )]
    let take = ((seen.len() as f32 * OUTLINE_SHARE).ceil() as usize).clamp(1, seen.len());
    #[allow(clippy::cast_precision_loss, reason = "counts")]
    let count = take as f32;
    core::array::from_fn(|channel| seen[..take].iter().map(|(_, plain)| plain[channel]).sum::<f32>() / count)
}

/// The outline around the flower `flower` of a cell of side `cell` with the coverages `pixels`:
/// where the flower is not, the coverage shifted by [`SHADOW`] in the colour `shade`. With the
/// background `under` it is decided like the flower, from [`COVERED`] and with the halftones;
/// without, from [`SHOWN`] and in the full colour.
fn with_shadow(
    mut flower: Vec<Pixel>,
    pixels: &[[f32; 4]],
    cell: usize,
    shade: [f32; 3],
    under: Option<[f32; 3]>,
) -> Vec<Pixel> {
    for (at, pixel) in flower.iter_mut().enumerate() {
        let (x, y) = (at % cell, at / cell);
        let alpha = SHADOW
            .iter()
            .filter(|(dx, dy)| x >= *dx && y >= *dy)
            .map(|(dx, dy)| pixels[at - dy * cell - dx][3])
            .fold(0.0, f32::max);
        if *pixel != Pixel::Empty {
            continue;
        }
        *pixel = match under {
            Some(under) if alpha >= COVERED => Pixel::Outline(oklab(composite(
                [shade[0] * alpha, shade[1] * alpha, shade[2] * alpha, alpha],
                under,
            ))),
            None if alpha >= SHOWN => Pixel::Outline(oklab(shade)),
            _ => Pixel::Empty,
        };
    }
    flower
}

/// A pixel of the full-colour cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pixel {
    /// Transparent: the painting shows.
    Empty,
    /// The flower, in Oklab.
    Flower(Lab),
    /// The outline, in Oklab.
    Outline(Lab),
}

impl Pixel {
    /// The colour, if the pixel is drawn.
    #[must_use]
    pub const fn colour(self) -> Option<Lab> {
        match self {
            Self::Empty => None,
            Self::Flower(colour) | Self::Outline(colour) => Some(colour),
        }
    }
}

/// The full-colour cells of a season: [`COLUMNS`] × [`ROWS`] square cells, and then a row of
/// cells per sway frame; the step the colours are chosen from (the 24 fixed ones of the screen,
/// or the banks of a flower).
#[derive(Clone, Debug, PartialEq)]
pub struct Cells {
    /// The side of a cell.
    pub cell: u16,
    /// The pixels, row by row, [`COLUMNS`] cells wide.
    pub pixels: Vec<Pixel>,
}

impl Cells {
    /// Empty cells of side `cell`, without sway frames.
    #[must_use]
    pub fn new(cell: u16) -> Self {
        Self::with_rows(cell, ROWS)
    }

    /// Empty cells of side `cell`, `rows` rows of cells.
    #[must_use]
    pub fn with_rows(cell: u16, rows: u16) -> Self {
        let side = usize::from(cell);
        Self { cell, pixels: vec![Pixel::Empty; side * side * usize::from(COLUMNS) * usize::from(rows)] }
    }

    /// The rows of cells: the [`ROWS`] of the sheet and the sway frames.
    #[must_use]
    pub fn rows(&self) -> u16 {
        let row = self.width() * usize::from(self.cell);
        u16::try_from(self.pixels.len() / row.max(1)).unwrap_or(0)
    }

    /// The width in pixels.
    #[must_use]
    pub fn width(&self) -> usize {
        usize::from(self.cell) * usize::from(COLUMNS)
    }

    fn put(&mut self, column: u16, row: u16, pixels: &[Pixel]) {
        let (cell, width) = (usize::from(self.cell), self.width());
        for (at, pixel) in pixels.iter().enumerate() {
            let (x, y) = (usize::from(column) * cell + at % cell, usize::from(row) * cell + at / cell);
            self.pixels[y * width + x] = *pixel;
        }
    }

    /// The pixels of the cell in column `column` and row `row`, row by row.
    #[must_use]
    pub fn cell(&self, column: u16, row: u16) -> Vec<Pixel> {
        let (cell, width) = (usize::from(self.cell), self.width());
        let (left, top) = (usize::from(column) * cell, usize::from(row) * cell);
        (top..top + cell).flat_map(|y| (left..left + cell).map(move |x| self.pixels[y * width + x])).collect()
    }

    /// The colours that are drawn, place by place, in the sheet's frames, outline included: the
    /// colours of the season's flowers are chosen from here.
    #[must_use]
    pub fn samples(&self) -> Vec<Vec<Lab>> {
        (0..SLOTS)
            .map(|slot| (0..ROWS).flat_map(|row| self.cell(slot, row)).filter_map(Pixel::colour).collect())
            .collect()
    }

    /// The sheet on the colours `colours` (0–23 of the screen): each drawn pixel takes the nearest
    /// colour in Oklab. The flower pixels on the rim, those with an empty or outline neighbour,
    /// choose it only among the colours of their place: those that are the nearest for an inner
    /// pixel of the flower, in one of its frames. The outline also among those that are the
    /// nearest for at least [`COMMON`] of the place's outline pixels. So a halftone of the rim that
    /// falls near the colour of another flower does not take it, and the flower is not stained with
    /// dots of another colour; a small detail inside the flower, like the stamens, stays.
    ///
    /// The sway frames are not in the sheet.
    #[must_use]
    pub fn sheet(&self, colours: &[Lab]) -> Sheet {
        let mut sheet = Sheet::new((self.cell, self.cell), (COLUMNS, ROWS));
        let (cell, width) = (usize::from(self.cell), self.width());
        let height = cell * usize::from(ROWS);
        let pixels = &self.pixels[..width * height];
        let inner = |at: usize| {
            let (x, y) = (at % width, at / width);
            let flower = |other: usize| matches!(pixels[other], Pixel::Flower(_));
            flower(at)
                && x % cell > 0
                && x % cell + 1 < cell
                && y > 0
                && y + 1 < height
                && [at - 1, at + 1, at - width, at + width].into_iter().all(flower)
        };
        for column in 0..usize::from(COLUMNS) {
            let places: Vec<usize> = (0..pixels.len()).filter(|at| at % width / cell == column).collect();
            // How many times each colour is the nearest, for the inner pixels and for the outline.
            let mut inside = vec![0_usize; colours.len()];
            let mut shadow = vec![0_usize; colours.len()];
            for at in places.iter().copied() {
                match pixels[at] {
                    Pixel::Flower(colour) if inner(at) => inside[nearest(colours, colour)] += 1,
                    Pixel::Outline(colour) => shadow[nearest(colours, colour)] += 1,
                    _ => {}
                }
            }
            let shadows: usize = shadow.iter().sum();
            #[allow(clippy::cast_precision_loss, reason = "small counts")]
            let common = |count: usize| count > 0 && count as f32 >= COMMON * shadows as f32;
            let flower: Vec<usize> = (0..colours.len()).filter(|index| inside[*index] > 0).collect();
            let outline: Vec<usize> =
                (0..colours.len()).filter(|index| inside[*index] > 0 || common(shadow[*index])).collect();
            for at in places {
                let allowed = match pixels[at] {
                    Pixel::Empty => continue,
                    Pixel::Flower(_) if inner(at) => None,
                    Pixel::Flower(_) => Some(&flower),
                    Pixel::Outline(_) => Some(&outline),
                };
                let colour = pixels[at].colour().unwrap_or_default();
                let index = match allowed {
                    Some(allowed) if !allowed.is_empty() => {
                        let choices: Vec<Lab> = allowed.iter().map(|index| colours[*index]).collect();
                        allowed[nearest(&choices, colour)]
                    }
                    _ => nearest(colours, colour),
                };
                sheet.pixels[at] = u8::try_from(index).unwrap_or(0);
                sheet.mask[at] = true;
            }
        }
        fit_cells(&mut sheet, colours);
        sheet
    }

    /// The cells as an 8-bit RGBA image, the intermediate file `cells/blossoms-<season>.png`:
    /// the colour in sRGB, the alpha [`FLOWER_ALPHA`] for the flower, [`OUTLINE_ALPHA`] for the
    /// outline, 0 where it is empty.
    #[must_use]
    pub fn image(&self) -> RgbaImage {
        let width = self.width();
        #[allow(clippy::cast_possible_truncation, reason = "small sheets")]
        let (columns, rows) = (width as u32, (self.pixels.len() / width.max(1)) as u32);
        RgbaImage::from_fn(columns, rows, |x, y| {
            let pixel = self.pixels[y as usize * width + x as usize];
            let alpha = match pixel {
                Pixel::Empty => return image::Rgba([0; 4]),
                Pixel::Flower(_) => FLOWER_ALPHA,
                Pixel::Outline(_) => OUTLINE_ALPHA,
            };
            let [r, g, b] = rgb_of(pixel.colour().unwrap_or_default());
            image::Rgba([r, g, b, alpha])
        })
    }

    /// The cells of side `cell` from the image of [`Cells::image`].
    ///
    /// # Errors
    ///
    /// The image is not [`COLUMNS`] cells wide and at least [`ROWS`] tall, whole cells of side
    /// `cell`, or it has an alpha that is not 0, [`OUTLINE_ALPHA`] or [`FLOWER_ALPHA`].
    pub fn from_image(image: &RgbaImage, cell: u16) -> Result<Self, &'static str> {
        let side = u32::from(cell);
        if image.width() != side * u32::from(COLUMNS)
            || image.height() < side * u32::from(ROWS)
            || !image.height().is_multiple_of(side)
        {
            return Err("the cells are not 7 × 6 or more of the given side");
        }
        let pixels = image
            .pixels()
            .map(|pixel| {
                let [r, g, b, alpha] = pixel.0;
                match alpha {
                    0 => Ok(Pixel::Empty),
                    FLOWER_ALPHA => Ok(Pixel::Flower(lab([r, g, b]))),
                    OUTLINE_ALPHA => Ok(Pixel::Outline(lab([r, g, b]))),
                    _ => Err("an alpha that is not empty, outline or flower"),
                }
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { cell, pixels })
    }
}

/// The colour of a pixel without the alpha, in Oklab.
fn colour([r, g, b, alpha]: [f32; 4]) -> Lab {
    oklab([r, g, b].map(|channel| (channel / alpha.max(f32::EPSILON)).clamp(0.0, 1.0)))
}

/// The frost `frost`, a cell of side `cell`, retouched so that it reads at a glance: the
/// lightness is smoothed over the neighbours, so the fine veins of the master do not become
/// noise, it is stretched from 0 to 1 between the darkest 2 % and the lightest 2 %, and it takes
/// the [`FROST_TONES`] at the steps [`FROST_STEPS`]. A pixel lighter than its neighbours by
/// [`CRYSTAL`] is a crystal, white; one darker by [`GROOVE`] is a groove between the closed
/// petals, one tone darker.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "indices and means of a few pixels"
)]
pub fn retouch(frost: &[[f32; 4]], cell: u16) -> Vec<Option<Lab>> {
    let width = usize::from(cell);
    let lightness: Vec<Option<f32>> =
        frost.iter().map(|pixel| (pixel[3] >= SHOWN).then(|| colour(*pixel)[0])).collect();
    // The mean of the neighbours that are drawn, with or without the pixel itself.
    let around = |at: usize, with_centre: bool| -> f32 {
        let (x, y) = (at % width, at / width);
        let mut values = Vec::new();
        for ny in y.saturating_sub(1)..=(y + 1).min(lightness.len() / width - 1) {
            for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                if with_centre || (nx, ny) != (x, y) {
                    values.extend(lightness[ny * width + nx]);
                }
            }
        }
        values.iter().sum::<f32>() / values.len().max(1) as f32
    };
    let smooth: Vec<Option<f32>> =
        (0..lightness.len()).map(|at| lightness[at].map(|_| around(at, true))).collect();
    let mut sorted: Vec<f32> = smooth.iter().flatten().copied().collect();
    sorted.sort_by(f32::total_cmp);
    let pick = |share: f32| {
        sorted.get((sorted.len().saturating_sub(1) as f32 * share) as usize).copied().unwrap_or(0.0)
    };
    let (low, high) = (pick(0.02), pick(0.98));
    let tones = FROST_TONES.map(lab);
    (0..lightness.len())
        .map(|at| {
            let value = lightness[at]?;
            let near = around(at, false);
            let level = (smooth[at].unwrap_or(value) - low) / (high - low).max(f32::EPSILON);
            let tone = FROST_STEPS.iter().position(|&step| level < step).unwrap_or(2);
            let tone = if value > near + CRYSTAL {
                2
            } else if value < near - GROOVE {
                tone.saturating_sub(1)
            } else {
                tone
            };
            Some(tones[tone])
        })
        .collect()
}

/// The simple frost `frost`, a cell of side `cell`: each pixel covered by at least [`SHOWN`]
/// takes the nearest ice tone ([`FROST_TONES`]), without retouching: its tones are already
/// those.
#[must_use]
pub fn plain_frost(frost: &[[f32; 4]]) -> Vec<Option<Lab>> {
    let tones = FROST_TONES.map(lab);
    frost.iter().map(|pixel| (pixel[3] >= SHOWN).then(|| tones[nearest(&tones, colour(*pixel))])).collect()
}

/// The colour of a premultiplied pixel over the background `under`, in sRGB: for the previews.
#[must_use]
pub fn over([r, g, b, alpha]: [f32; 4], under: Rgb) -> Rgb {
    let under = under.map(|channel| to_linear(f32::from(channel) / 255.0));
    let mixed = [r + under[0] * (1.0 - alpha), g + under[1] * (1.0 - alpha), b + under[2] * (1.0 - alpha)];
    mixed.map(|channel| super::colour::byte(from_linear(channel)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amiga::colour::{lab, rgb_of};

    #[test]
    fn a_cell_with_too_many_colours_gives_its_rarest_to_the_nearest() {
        // Two cells of 4 × 4: the first with 16 colours, a pixel each; the second with two of 0.
        let colours: Vec<Lab> = (0..16_u8).map(|index| [f32::from(index), 0.0, 0.0]).collect();
        let mut sheet = Sheet::new((4, 4), (2, 1));
        for index in 0..16_u8 {
            let at = usize::from(index / 4) * 8 + usize::from(index % 4);
            sheet.pixels[at] = index;
            sheet.mask[at] = true;
        }
        sheet.mask[4..6].fill(true);
        let before = sheet.clone();
        fit_cells(&mut sheet, &colours);
        // All are as rare: the first, 0, takes the nearest, 1; the second cell keeps its 0.
        assert_eq!(sheet.pixels[0], 1);
        assert_eq!(sheet.pixels[1..], before.pixels[1..]);
        let mut used: Vec<u8> = (0..16).map(|at| sheet.pixels[at / 4 * 8 + at % 4]).collect();
        used.sort_unstable();
        used.dedup();
        assert_eq!(used.len(), CELL_COLOURS - 1);
    }

    #[test]
    fn the_cells_file_has_the_places_column_by_column_and_then_the_frost() {
        let cells = drawn_cells();
        assert_eq!(cells.len(), usize::from(SLOTS * ROWS) + 1);
        assert_eq!(cells[..2], [(0, 0), (0, 1)]);
        assert_eq!(cells[usize::from(ROWS)], (1, 0));
        assert_eq!(cells.last(), Some(&(SLOTS, BUD)));
    }

    /// Reduced cells of side `cell`: in each cell a full square from `cell / 4` to `3 cell / 4` of
    /// the linear colour `colour`, with a rim half covered on the right; the frost like the flower.
    fn shrunk(cell: u16, colour: [f32; 3]) -> Shrunk {
        let side = usize::from(cell);
        let width = side * usize::from(SLOTS);
        let pixels = (0..width * side * usize::from(FRAMES))
            .map(|at| {
                let (u, v) = (at % width % side, at / width % side);
                let rows = (side / 4..side * 3 / 4).contains(&v);
                let alpha = if rows && (side / 4..side * 3 / 4).contains(&u) {
                    1.0
                } else if rows && u == side * 3 / 4 {
                    0.4
                } else {
                    0.0
                };
                [colour[0] * alpha, colour[1] * alpha, colour[2] * alpha, alpha]
            })
            .collect();
        Shrunk { cell, pixels }
    }

    /// Like [`shrunk`], with `sway` sway frames after the frost row: in each a single pixel of the
    /// flower, at the top left of the square.
    fn swaying(cell: u16, colour: [f32; 3], sway: u16) -> Shrunk {
        let mut shrunk = shrunk(cell, colour);
        let (side, width) = (usize::from(cell), usize::from(cell * SLOTS));
        let start = shrunk.pixels.len();
        shrunk.pixels.resize(start + width * side * usize::from(sway), [0.0; 4]);
        for row in 0..usize::from(sway) {
            for slot in 0..usize::from(SLOTS) {
                let at = start + (row * side + side / 4) * width + slot * side + side / 4;
                shrunk.pixels[at] = [colour[0], colour[1], colour[2], 1.0];
            }
        }
        shrunk
    }

    #[test]
    fn the_sway_frames_come_after_the_sheets_with_the_same_outline_and_stay_out_of_the_sheet() {
        let (plain, swaying) = (shrunk(8, RED), swaying(8, RED, 2));
        assert_eq!((plain.sway(), swaying.sway()), (0, 2));
        assert_eq!(swaying.frost(), plain.frost());
        let frost = retouch(&plain.frost(), 8);
        let (before, after) =
            (plain.cells(&frost, &Backing::plain(UNDER)), swaying.cells(&frost, &Backing::plain(UNDER)));
        assert_eq!((before.rows(), after.rows()), (ROWS, ROWS + 2));
        assert_eq!(after.pixels[..before.pixels.len()], before.pixels[..], "the sheet's frames are the same");
        let turned = after.cell(1, ROWS + 1);
        assert_eq!(turned[2 * 8 + 2], Pixel::Flower(oklab(RED)));
        let outline = before.cell(1, 0)[6 * 8 + 3];
        assert_eq!((turned[3 * 8 + 3], turned[2 * 8 + 4]), (outline, outline), "the outline of the place");
        assert!(after.cell(SLOTS, ROWS).iter().all(|pixel| *pixel == Pixel::Empty), "no frost");
        assert_eq!(after.samples(), before.samples(), "the colours come from the sheet's frames");
        assert_eq!(after.sheet(&colours()), before.sheet(&colours()));
        assert_eq!(Cells::new(8).rows(), ROWS);
    }

    /// Three colours: a dark red, a light red and a grey.
    const FLOWER: Pixel = Pixel::Flower([0.0; 3]);
    const OUTLINED: Pixel = Pixel::Outline([0.0; 3]);

    /// Whether two pixels are of the same kind, without branches the tests do not walk.
    fn same_kind(first: Pixel, second: Pixel) -> bool {
        std::mem::discriminant(&first) == std::mem::discriminant(&second)
    }

    fn colours() -> Vec<Lab> {
        vec![lab([90, 10, 10]), lab([230, 120, 120]), lab([150, 150, 150])]
    }

    const RED: [f32; 3] = [0.8, 0.2, 0.2];
    const UNDER: Rgb = [40, 80, 40];

    #[test]
    fn the_cells_have_the_flower_its_soft_edge_and_a_two_pixel_shadow() {
        let shrunk = shrunk(8, RED);
        let cells = shrunk.cells(&retouch(&shrunk.frost(), 8), &Backing::plain(UNDER));
        assert_eq!(cells.pixels.len(), 56 * 48);
        let at = |x: usize, y: usize| cells.pixels[y * 56 + x];
        assert_eq!(at(3, 3), Pixel::Flower(oklab(RED)));
        // The rim covered by 0.4 is drawn, halfway towards the background.
        assert!(same_kind(at(6, 3), FLOWER));
        let edge = at(6, 3).colour().unwrap_or_default();
        assert!(edge[0] < oklab(RED)[0] && delta(edge, oklab(RED)) > 5.0);
        // The shadow: right of the rim and below the flower, not on the left, not above.
        assert!(same_kind(at(7, 3), OUTLINED));
        assert!(same_kind(at(3, 6), OUTLINED) & same_kind(at(3, 7), OUTLINED));
        assert_eq!((at(1, 3), at(3, 1)), (Pixel::Empty, Pixel::Empty));
        assert_eq!(at(8, 3), Pixel::Empty, "the shadow stays in its cell");
        // The frost in column 6, row 3, with the shadow in the darkest tone, full.
        assert!(same_kind(at(6 * 8 + 3, 3 * 8 + 3), FLOWER));
        assert!(same_kind(at(6 * 8 + 3, 3 * 8 + 6), OUTLINED));
        assert_eq!(at(6 * 8 + 3, 3), Pixel::Empty);
        // An empty frost has no shadow.
        let empty = shrunk.cells(&[None; 64], &Backing::plain(UNDER));
        assert!(empty.cell(6, 3).iter().all(|pixel| *pixel == Pixel::Empty));
    }

    /// The distance between two Oklab colours × 100, the ΔE of the measures: about 2 is just
    /// visible.
    fn delta(first: Lab, second: Lab) -> f32 {
        crate::amiga::colour::distance(first, second).sqrt() * 100.0
    }

    #[test]
    fn the_shadow_takes_the_darkest_tones_of_its_slot() {
        let mut shrunk = shrunk(8, RED);
        // In the first cell a very dark pixel: it is less than 3 % of the place's pixels, but the
        // darkest, and it counts.
        shrunk.pixels[3 * 48 + 3] = [0.01, 0.0, 0.0, 1.0];
        let cells = shrunk.cells(&[], &Backing::plain(UNDER));
        assert!(same_kind(cells.pixels[3 * 56 + 7], OUTLINED));
        let shadow = cells.pixels[3 * 56 + 7].colour().unwrap_or_default();
        assert!(shadow[0] < oklab(RED)[0] - 0.03, "{shadow:?}");
        // An empty place has neither flower nor shadow.
        let blank = Shrunk { cell: 4, pixels: vec![[0.0; 4]; 24 * 28] }.cells(&[], &Backing::plain(UNDER));
        assert!(blank.pixels.iter().all(|pixel| *pixel == Pixel::Empty));
    }

    #[test]
    fn the_sheet_takes_the_nearest_colour_and_keeps_the_mask() {
        let shrunk = shrunk(8, [0.79, 0.19, 0.19]);
        let cells = shrunk.cells(&retouch(&shrunk.frost(), 8), &Backing::plain(UNDER));
        let sheet = cells.sheet(&colours());
        assert_eq!((sheet.cell, sheet.grid), ((8, 8), (7, 6)));
        assert_eq!((sheet.mask[3 * 56 + 3], sheet.pixels[3 * 56 + 3]), (true, 1), "the light red");
        assert!(!sheet.mask[0]);
        assert_eq!(
            sheet.mask.iter().filter(|shown| **shown).count(),
            cells.pixels.iter().filter(|pixel| pixel.colour().is_some()).count()
        );
    }

    #[test]
    fn an_edge_takes_only_the_colours_of_its_slot_and_the_inside_keeps_its_details() {
        let mut cells = Cells::new(8);
        let mut pixels = vec![Pixel::Flower(lab([225, 125, 120])); 64];
        // A grey on the rim and a dark red inside, in the middle of the light red.
        pixels[0] = Pixel::Flower(lab([150, 150, 150]));
        pixels[3 * 8 + 3] = Pixel::Flower(lab([90, 10, 10]));
        cells.put(0, 0, &pixels);
        // A place made only of rim chooses among all the colours.
        cells.put(1, 0, &[Pixel::Flower(lab([150, 150, 150]))]);
        let sheet = cells.sheet(&colours());
        assert_eq!(sheet.pixels[0], 1, "the grey of the rim takes the light red of the place");
        assert_eq!(sheet.pixels[3 * 56 + 3], 0, "the detail inside stays");
        assert_eq!(sheet.pixels[8], 2);
    }

    #[test]
    fn the_outline_takes_its_common_shade_but_not_a_stray_one() {
        let mut cells = Cells::new(8);
        let mut pixels = vec![Pixel::Flower(lab([225, 125, 120])); 64];
        pixels[48..].fill(Pixel::Outline(lab([90, 10, 10])));
        // A single outline pixel falls on the grey: it is rare, it takes the nearest colour of the place.
        pixels[63] = Pixel::Outline(lab([150, 150, 150]));
        cells.put(0, 0, &pixels);
        let sheet = cells.sheet(&colours());
        let width = cells.width();
        assert_eq!(sheet.pixels[6 * width], 0);
        assert_eq!(sheet.pixels[7 * width], 0);
        assert_ne!(sheet.pixels[7 * width + 7], 2);
    }

    #[test]
    fn the_samples_are_every_drawn_pixel_of_each_slot() {
        let cells = shrunk(8, RED).cells(&[], &Backing::plain(UNDER));
        let samples = cells.samples();
        assert_eq!(samples.len(), 6);
        let per_cell = cells.cell(0, 0).iter().filter(|pixel| pixel.colour().is_some()).count();
        assert!(samples.iter().all(|slot| slot.len() == 6 * per_cell));
    }

    #[test]
    fn the_cells_image_reads_back_and_refuses_what_it_does_not_know() {
        let shrunk = shrunk(8, RED);
        let cells = shrunk.cells(&retouch(&shrunk.frost(), 8), &Backing::plain(UNDER));
        let image = cells.image();
        assert_eq!(image.dimensions(), (56, 48));
        assert_eq!(image.get_pixel(3, 3).0[3], FLOWER_ALPHA);
        assert_eq!(image.get_pixel(3, 6).0[3], OUTLINE_ALPHA);
        assert_eq!(image.get_pixel(0, 0).0, [0; 4]);
        let again = Cells::from_image(&image, 8).unwrap();
        assert_eq!(again.sheet(&colours()), cells.sheet(&colours()));
        assert!(same_kind(again.pixels[3 * 56 + 7], OUTLINED));
        let wrong = Err("the cells are not 7 × 6 or more of the given side");
        assert_eq!(Cells::from_image(&image, 4), wrong);
        assert_eq!(Cells::from_image(&RgbaImage::new(56, 40), 8), wrong);
        assert_eq!(Cells::from_image(&RgbaImage::new(56, 52), 8), wrong);
        assert_eq!(Cells::from_image(&RgbaImage::new(56, 64), 8).map(|cells| cells.rows()), Ok(8));
        let mut odd = image;
        odd.put_pixel(0, 0, image::Rgba([1, 2, 3, 7]));
        assert_eq!(Cells::from_image(&odd, 8), Err("an alpha that is not empty, outline or flower"));
    }

    #[test]
    fn the_backing_is_the_mean_of_the_field() {
        let width = usize::from(SCREEN_WIDTH.cast_unsigned());
        let mut screen = vec![[1.0, 0.0, 0.0]; width * 512];
        for y in FIELD.y..FIELD.bottom() {
            for x in FIELD.x..FIELD.right() {
                let colour = if x % 2 == 0 { [0.2, 0.4, 0.0] } else { [0.4, 0.2, 0.0] };
                screen[usize::from(y.cast_unsigned()) * width + usize::from(x.cast_unsigned())] = colour;
            }
        }
        let backing = Backing::field(&screen);
        assert!(backing.colour.iter().zip([0.3, 0.3, 0.0]).all(|(got, want)| (got - want).abs() < 1e-4));
        assert!(delta(Backing::plain([255, 255, 255]).lab(), oklab([1.0; 3])) < 1e-3);
    }

    #[test]
    fn the_simple_frost_takes_the_nearest_ice_tone() {
        let tones = plain_frost(&[[0.9, 0.9, 0.95, 1.0], [0.1, 0.12, 0.2, 1.0], [0.5, 0.5, 0.5, 0.3]]);
        assert_eq!(tones[0].map(rgb_of), Some(ICE[0]));
        assert_eq!(tones[1].map(rgb_of), Some(ICE[2]));
        assert_eq!(tones[2], None);
    }

    #[test]
    fn a_premultiplied_pixel_is_composited_over_its_background() {
        let mixed = composite([0.1, 0.2, 0.3, 0.5], [0.4, 0.4, 0.4]);
        assert!(mixed.iter().zip([0.3, 0.4, 0.5]).all(|(got, want)| (got - want).abs() < 1e-6));
        assert_eq!(over([0.0, 0.0, 0.0, 0.0], [10, 20, 30]), [10, 20, 30]);
        assert_eq!(over([1.0, 1.0, 1.0, 1.0], [10, 20, 30]), [255, 255, 255]);
    }

    #[test]
    fn the_frost_is_retouched_into_the_ice_tones_with_crystals() {
        // A 10 × 10 cell: a gradient from dark at the top to light at the bottom, in greys, a
        // light dot halfway and an empty pixel.
        let grey = |lightness: f32| {
            let linear = lightness.powi(3);
            [linear, linear, linear, 1.0]
        };
        #[allow(clippy::cast_precision_loss, reason = "few values")]
        let mut frost: Vec<[f32; 4]> = (0..100).map(|at| grey(0.3 + 0.07 * (at / 10) as f32)).collect();
        frost[54] = grey(0.85);
        frost[99][3] = 0.0;
        let tones = retouch(&frost, 10);
        let tone =
            |at: usize| tones[at].map(|colour| FROST_TONES.iter().position(|tone| *tone == rgb_of(colour)));
        assert_eq!(tone(5), Some(Some(0)), "the darkest is the shadow, even in the groove at the top");
        assert_eq!(tone(25), Some(Some(0)));
        assert_eq!(tone(57), Some(Some(1)), "next to the crystal the tone stays");
        assert_eq!(tone(95), Some(Some(2)));
        assert_eq!(tone(54), Some(Some(2)), "the crystal");
        assert_eq!(tones[99], None);
        assert_eq!(FROST_TONES, [ICE[2], ICE[1], ICE[0]]);
        assert!(retouch(&[[0.0; 4]], 1)[0].is_none());
    }
}
