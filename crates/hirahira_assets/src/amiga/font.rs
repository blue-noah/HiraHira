//! The fonts of the Amiga: EB Garamond, filled here from its outlines and put on a few fixed
//! colours.
//!
//! The font is the variable EB Garamond, `assets/fonts/EBGaramond-wght.ttf` ([`GARAMOND`]), read
//! with `skrifa` at the weight that reads best at each size ([`weight`]): semibold up to 14
//! pixels, medium up to 23, regular from 24. Each letter is filled with [`SAMPLES`] × [`SAMPLES`]
//! samples per pixel, squeezed by 15/16 like the wide PAL pixels: the coverage is the true one,
//! up to the rim of the letter ([`Coverage`]). Before the tones, a light vertical filter, 1, 6, 1
//! eighths ([`Coverage::soften`]), spreads the lines one pixel tall, the bar of the H and the
//! serifs, over the two fields of the interlaced screen, so that they do not flicker. Then each
//! pixel takes, among so many tones from the ink to the paper, the one whose share of ink is
//! nearest to its coverage ([`tone`]): with the three of the screen, full ink from 3/4, the ink at
//! 2/3 from 1/4, the paper below. Every pixel the letter covers by more than a quarter stays: the
//! old fixed thresholds dropped those under 45% and "Return" read "Retum". The digits choose
//! their tones in Oklab ([`digits::tone`](super::digits::tone)): on a stroke one pixel wide that
//! choice keeps the ink at 2/3 only from 58% and loses the bar of the H.
//!
//! - [`render_text`] writes a line of text at a size, a weight and in so many tones: for the
//!   cards and panels that carry their text already written.
//! - [`glyphs`] and [`sheet`] write the printable ASCII letters in a grid, for the `.planes` and
//!   `.metrics` files of the assets, on the screen's fixed colours 0 and 1.
//! - [`ramp`] gives the colours of so many tones from the ink to the paper.
//!
//! The `.metrics` file, all numbers 16-bit big-endian:
//!
//! | byte | content |
//! |------|---------|
//! | 0    | `HHFM` |
//! | 4    | version, 1 |
//! | 6    | the first character, 32, and how many there are, 95 |
//! | 10   | width and height of a cell, columns of the grid, 16 |
//! | 16   | the x of the pen in the cell and the row of the baseline |
//! | 20   | for each character: the advance in sixteenths of a pixel and the width of the ink from the left edge of the cell |
//!
//! The letter of character `c` sits in cell `c − 32`, column `(c − 32) % 16`, row
//! `(c − 32) / 16`; it is drawn with the cell's corner at `pen − origin`. No kerning.

use skrifa::instance::{Location, LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};

use super::colour::{Rgb, lab, mix, rgb_of};
use super::planar::Sheet;

/// EB Garamond, variable on the weight from 400 to 800, under the SIL Open Font License
/// (`assets/fonts/EBGaramond-wght-OFL.txt`). Only the asset tool carries it, not the game.
pub const GARAMOND: &[u8] = include_bytes!("../../../../assets/fonts/EBGaramond-wght.ttf");
/// The first character: the space.
pub const FIRST: u8 = 0x20;
/// The characters: up to the tilde.
pub const COUNT: u8 = 95;
/// The columns of the grid.
pub const COLUMNS: u16 = 16;
/// The rows of the grid.
pub const ROWS: u16 = 6;
/// PAL pixels are wide: the letters are squeezed by 15/16.
pub const SQUEEZE: f32 = 15.0 / 16.0;
/// The samples per side of a pixel.
pub const SAMPLES: u16 = 8;
/// The tones of the screen's text: full ink, ink at 2/3 and the paper (colours 0–2).
pub const SCREEN_TONES: u8 = 3;
/// The vertical filter against the flicker of the interlaced screen: the row above, the pixel and
/// the row below.
pub const SOFTEN: [f32; 3] = [1.0 / 8.0, 6.0 / 8.0, 1.0 / 8.0];
/// The margin before the pen, in pixels: room for the letters that start left of it.
const PAD: u16 = 3;
/// The segments a curve of the outline is broken into.
const CURVE_STEPS: u16 = 8;

/// The weight that reads at an em of `size` pixels: semibold (600) up to 14 pixels, medium (500)
/// up to 23, regular (400) from 24. The regular's hairlines vanish in a small letter.
#[must_use]
pub const fn weight(size: u16) -> u16 {
    match size {
        0..=14 => 600,
        15..=23 => 500,
        _ => 400,
    }
}

/// The size, weight and squeeze of the letters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// The em, in pixels.
    pub size: u16,
    /// The weight, from 400 to 800.
    pub weight: u16,
    /// The horizontal squeeze: [`SQUEEZE`] on the PAL screen, 1 for square pixels.
    pub squeeze: f32,
}

impl Style {
    /// The em `size` pixels tall, at the [`weight`] of that size, squeezed for the PAL screen.
    #[must_use]
    pub const fn new(size: u16) -> Self {
        Self { size, weight: weight(size), squeeze: SQUEEZE }
    }

    /// The width and height of a cell of the grid, the pen's x and the baseline's row in it.
    #[must_use]
    pub fn cell(&self) -> ((u16, u16), (u16, u16)) {
        let em = f32::from(self.size);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "small sizes")]
        let (height, baseline) = ((em * 1.3).ceil() as u16, (em * 0.95).round() as u16);
        ((self.size + self.size / 3 + PAD, height), (PAD, baseline))
    }
}

/// The coverage of the ink, from 0 to 1, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Coverage {
    /// The width, in pixels.
    pub width: usize,
    /// The height, in pixels.
    pub height: usize,
    /// The coverage of each pixel.
    pub values: Vec<f32>,
}

impl Coverage {
    /// An empty area.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, values: vec![0.0; width * height] }
    }

    /// The light vertical filter, [`SOFTEN`]: a line one pixel tall reaches the rows above and
    /// below it, and no longer shows in only one of the two fields.
    #[must_use]
    pub fn soften(&self) -> Self {
        let at = |x: usize, y: Option<usize>| {
            y.filter(|&y| y < self.height).map_or(0.0, |y| self.values[y * self.width + x])
        };
        let mut values = Vec::with_capacity(self.values.len());
        for y in 0..self.height {
            for x in 0..self.width {
                let column = [at(x, y.checked_sub(1)), at(x, Some(y)), at(x, Some(y + 1))];
                values.push(column.iter().zip(SOFTEN).map(|(value, weight)| value * weight).sum());
            }
        }
        Self { values, ..*self }
    }

    /// The tone of each pixel among `tones` ([`tone`]).
    #[must_use]
    pub fn tones(&self, tones: u8) -> Vec<Option<u8>> {
        self.values.iter().map(|&value| tone(value, tones)).collect()
    }
}

/// The tone of a pixel covered by ink for `coverage`, among `tones` from the full ink, 0, to the
/// paper, `tones − 1`, whose shares of ink are evenly spaced from 1 to 0: the one with the share
/// nearest to the coverage. `None` where it is the paper, which is not drawn: the letters lie on
/// it; and with fewer than two tones.
#[must_use]
pub fn tone(coverage: f32, tones: u8) -> Option<u8> {
    let last = tones.checked_sub(1).filter(|&last| last > 0)?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "between 0 and last")]
    let index = ((1.0 - coverage.clamp(0.0, 1.0)) * f32::from(last)).round() as u8;
    (index < last).then_some(index)
}

/// `tones` colours from `ink` to `paper`, evenly spaced in Oklab: two give ink and paper alone.
#[must_use]
pub fn ramp(ink: Rgb, paper: Rgb, tones: u8) -> Vec<Rgb> {
    let last = f32::from(tones.saturating_sub(1).max(1));
    (0..tones).map(|step| rgb_of(mix(lab(ink), lab(paper), f32::from(step) / last))).collect()
}

/// EB Garamond at a style.
#[derive(Clone)]
pub struct Font<'a> {
    /// The font and its instance at the style's weight.
    face: Option<(FontRef<'a>, Location)>,
    style: Style,
    /// Pixels per font unit, across and down.
    scale: [f32; 2],
}

impl core::fmt::Debug for Font<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let location = self.face.as_ref().map(|(_, location)| location);
        formatter.debug_struct("Font").field("location", &location).field("style", &self.style).finish()
    }
}

impl<'a> Font<'a> {
    /// The font of the TrueType `bytes` at `style`. A font that cannot be read has no letters:
    /// it draws nothing and does not advance.
    #[must_use]
    pub fn new(bytes: &'a [u8], style: Style) -> Self {
        let face = FontRef::new(bytes).ok().map(|font| {
            let location = font.axes().location([("wght", f32::from(style.weight))]);
            (font, location)
        });
        let units = face.as_ref().map_or(1.0, |(font, _)| {
            f32::from(font.metrics(Size::unscaled(), LocationRef::default()).units_per_em)
        });
        let em = f32::from(style.size) / units;
        Self { face, style, scale: [em * style.squeeze, em] }
    }

    /// [`GARAMOND`] at `style`.
    #[must_use]
    pub fn garamond(style: Style) -> Font<'static> {
        Font::new(GARAMOND, style)
    }

    /// The style.
    #[must_use]
    pub const fn style(&self) -> Style {
        self.style
    }

    /// How far the pen moves after `character`, in pixels: 0 if the font does not have it. The
    /// advance is in whole font units, at the weight's instance.
    #[must_use]
    pub fn advance(&self, character: char) -> f32 {
        self.face
            .as_ref()
            .and_then(|(font, location)| {
                let glyph = font.charmap().map(character)?;
                font.glyph_metrics(Size::unscaled(), location).advance_width(glyph)
            })
            .map_or(0.0, |advance| advance * self.scale[0])
    }

    /// Adds to `coverage` the letter of `character` with the pen at `pen`, on the baseline: the
    /// share of the samples of each pixel that fall inside it. Where letters overlap the coverage
    /// passes 1: [`Coverage`]s made only of this are clamped by the callers.
    pub fn fill(&self, character: char, pen: [f32; 2], coverage: &mut Coverage) {
        let mut edges = Edges { place: (pen, self.scale), ..Edges::default() };
        if let Some((font, location)) = &self.face
            && let Some(glyph) = font.charmap().map(character)
            && let Some(outline) = font.outline_glyphs().get(glyph)
        {
            let _ = outline.draw(DrawSettings::unhinted(Size::unscaled(), location), &mut edges);
        }
        edges.fill(coverage);
    }
}

/// The outline of a letter as straight edges, in pixels with y downwards.
#[derive(Clone, Debug, Default)]
struct Edges {
    /// The pen, and the pixels per font unit.
    place: ([f32; 2], [f32; 2]),
    start: [f32; 2],
    last: [f32; 2],
    segments: Vec<[[f32; 2]; 2]>,
}

impl Edges {
    fn point(&self, x: f32, y: f32) -> [f32; 2] {
        let ([pen_x, pen_y], [across, down]) = self.place;
        [pen_x + x * across, pen_y - y * down]
    }

    fn to(&mut self, point: [f32; 2]) {
        self.segments.push([self.last, point]);
        self.last = point;
    }

    /// The curve from the last point, as `curve` gives it from 0 to 1, broken into [`CURVE_STEPS`]
    /// straight segments.
    fn curve(&mut self, curve: impl Fn(f32) -> [f32; 2]) {
        for step in 1..=CURVE_STEPS {
            self.to(curve(f32::from(step) / f32::from(CURVE_STEPS)));
        }
    }

    /// Adds the share of the samples inside the outline, by the non-zero rule, to `coverage`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "inside the area")]
    fn fill(&self, coverage: &mut Coverage) {
        let samples = f32::from(SAMPLES);
        let share = 1.0 / (samples * samples);
        let columns = coverage.width * usize::from(SAMPLES);
        let mut crossings: Vec<(f32, i32)> = Vec::new();
        for row in 0..coverage.height * usize::from(SAMPLES) {
            #[allow(clippy::cast_precision_loss, reason = "small areas")]
            let y = (row as f32 + 0.5) / samples;
            crossings.clear();
            for &[[x0, y0], [x1, y1]] in &self.segments {
                if (y0 <= y && y < y1) || (y1 <= y && y < y0) {
                    crossings.push((x0 + (y - y0) * (x1 - x0) / (y1 - y0), if y1 > y0 { 1 } else { -1 }));
                }
            }
            crossings.sort_by(|first, second| first.0.total_cmp(&second.0));
            let mut winding = 0;
            for pair in crossings.windows(2) {
                winding += pair[0].1;
                if winding == 0 {
                    continue;
                }
                // The sample columns whose centres fall between the two crossings.
                let column = |x: f32| ((x * samples - 0.5).ceil().max(0.0) as usize).min(columns);
                for sample in column(pair[0].0)..column(pair[1].0) {
                    let pixel = (row / usize::from(SAMPLES)) * coverage.width + sample / usize::from(SAMPLES);
                    coverage.values[pixel] += share;
                }
            }
        }
    }
}

impl OutlinePen for Edges {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = self.point(x, y);
        self.last = self.start;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let point = self.point(x, y);
        self.to(point);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (from, control, end) = (self.last, self.point(x1, y1), self.point(x, y));
        self.curve(|t| {
            let u = 1.0 - t;
            core::array::from_fn(|axis| u * u * from[axis] + 2.0 * u * t * control[axis] + t * t * end[axis])
        });
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (from, first, second, end) =
            (self.last, self.point(x1, y1), self.point(x2, y2), self.point(x, y));
        self.curve(|t| {
            let u = 1.0 - t;
            core::array::from_fn(|axis| {
                u * u * u * from[axis]
                    + 3.0 * u * u * t * first[axis]
                    + 3.0 * u * t * t * second[axis]
                    + t * t * t * end[axis]
            })
        });
    }

    fn close(&mut self) {
        let start = self.start;
        self.to(start);
    }
}

/// A line of text in so many tones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    /// The width and height, in pixels.
    pub width: usize,
    pub height: usize,
    /// The pen's x where the text starts, and the baseline's row.
    pub origin: usize,
    pub baseline: usize,
    /// The tone of each pixel, row by row, 0 for the full ink; `None` where nothing is drawn.
    pub pixels: Vec<Option<u8>>,
}

/// The coverage of `text` written with `font` on one line, the pen at its true position between
/// the pixels, in a box as tall as a cell of the grid ([`Style::cell`]) and as wide as the text
/// with the margins; the pen's x and the baseline, as in the grid.
#[must_use]
pub fn line(font: &Font, text: &str) -> Coverage {
    let ((_, height), (origin, baseline)) = font.style().cell();
    let advance: f32 = text.chars().map(|character| font.advance(character)).sum();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "short lines")]
    let width = advance.ceil() as usize + 2 * usize::from(origin) + usize::from(font.style().size) / 3;
    let mut coverage = Coverage::new(width, usize::from(height));
    let mut pen = f32::from(origin);
    for character in text.chars() {
        font.fill(character, [pen, f32::from(baseline)], &mut coverage);
        pen += font.advance(character);
    }
    for value in &mut coverage.values {
        *value = value.min(1.0);
    }
    coverage
}

/// `text` in EB Garamond with an em of `size` pixels at `weight`, squeezed for the PAL screen,
/// softened against the flicker and put on `tones` tones from the ink to the paper ([`tone`]):
/// the whole line at once, so the letters keep their true places between the pixels. With
/// [`weight`]`(size)` the weight is the one of the assets; [`ramp`] gives the colours of the tones.
#[must_use]
pub fn render_text(text: &str, size: u16, weight: u16, tones: u8) -> Text {
    let font = Font::garamond(Style { weight, ..Style::new(size) });
    let coverage = line(&font, text);
    let ((_, _), (origin, baseline)) = font.style().cell();
    Text {
        width: coverage.width,
        height: coverage.height,
        origin: usize::from(origin),
        baseline: usize::from(baseline),
        pixels: coverage.soften().tones(tones),
    }
}

/// The pen origin in the cell and the advance of each character, in pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Metrics {
    /// The x of the pen in the cell.
    pub origin: u16,
    /// The row of the baseline in the cell.
    pub baseline: u16,
    /// The advance of each character from the space to the tilde.
    pub advances: Vec<f32>,
}

/// The printable ASCII letters in a grid of 16 × 6 cells, before the tones.
#[derive(Clone, Debug, PartialEq)]
pub struct Glyphs {
    /// The width and height of a cell.
    pub cell: (u16, u16),
    /// The coverage of the whole grid.
    pub coverage: Coverage,
    /// The pen and the advances.
    pub metrics: Metrics,
}

/// The printable ASCII letters of `font` in a grid of [`COLUMNS`] × [`ROWS`] cells
/// ([`Style::cell`]): each with the pen on a whole pixel, as the game draws them.
#[must_use]
pub fn glyphs(font: &Font) -> Glyphs {
    let ((width, height), (origin, baseline)) = font.style().cell();
    let mut coverage = Coverage::new(usize::from(width * COLUMNS), usize::from(height * ROWS));
    let mut advances = Vec::new();
    for code in FIRST..FIRST + COUNT {
        let index = u16::from(code - FIRST);
        let corner = ((index % COLUMNS) * width, (index / COLUMNS) * height);
        let pen = [f32::from(corner.0 + origin), f32::from(corner.1 + baseline)];
        font.fill(char::from(code), pen, &mut coverage);
        advances.push(font.advance(char::from(code)));
    }
    Glyphs { cell: (width, height), coverage, metrics: Metrics { origin, baseline, advances } }
}

/// The sheet of the letters, softened and in `tones` tones ([`Coverage::soften`], [`tone`]): with
/// [`SCREEN_TONES`] the indices are the screen colours 0 and 1, the full ink and the ink at 2/3.
/// The cells keep their top and bottom rows empty, so the filter does not carry ink from one row
/// of cells to the next.
#[must_use]
pub fn sheet(glyphs: &Glyphs, tones: u8) -> Sheet {
    let mut sheet = Sheet::new(glyphs.cell, (COLUMNS, ROWS));
    for (at, tone) in glyphs.coverage.soften().tones(tones).into_iter().enumerate() {
        if let Some(tone) = tone {
            sheet.pixels[at] = tone;
            sheet.mask[at] = true;
        }
    }
    sheet
}

/// The `.metrics` file of the font.
#[must_use]
pub fn encode(metrics: &Metrics, sheet: &Sheet) -> Vec<u8> {
    let mut file = b"HHFM".to_vec();
    let header = [
        1,
        u16::from(FIRST),
        u16::from(COUNT),
        sheet.cell.0,
        sheet.cell.1,
        COLUMNS,
        metrics.origin,
        metrics.baseline,
    ];
    for value in header {
        file.extend_from_slice(&value.to_be_bytes());
    }
    let width = usize::from(sheet.width());
    let (cell_width, cell_height) = (usize::from(sheet.cell.0), usize::from(sheet.cell.1));
    for (index, advance) in metrics.advances.iter().enumerate() {
        let (left, top) = ((index % 16) * cell_width, (index / 16) * cell_height);
        let ink = (0..cell_width)
            .filter(|x| (0..cell_height).any(|y| sheet.mask[(top + y) * width + left + x]))
            .max()
            .map_or(0, |x| x + 1);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "small advances")]
        let sixteenths = (advance * 16.0).round().clamp(0.0, f32::from(u16::MAX)) as u16;
        file.extend_from_slice(&sixteenths.to_be_bytes());
        file.extend_from_slice(&u16::try_from(ink).unwrap_or(u16::MAX).to_be_bytes());
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amiga::FONT_SIZES;
    use crate::amiga::palette::{SCREEN_INK, SCREEN_INK_LIGHT, SCREEN_PAPER};

    /// The pixels of `text` drawn in `tone`, or in any tone.
    fn count(text: &Text, tone: Option<u8>) -> usize {
        text.pixels.iter().filter(|&&pixel| pixel.is_some() && (tone.is_none() || pixel == tone)).count()
    }

    #[test]
    fn the_weight_grows_as_the_letters_shrink() {
        assert_eq!([12, 14, 15, 18, 23, 24, 40].map(weight), [600, 600, 500, 500, 500, 400, 400]);
        assert_eq!(Style::new(14), Style { size: 14, weight: 600, squeeze: SQUEEZE });
        assert_eq!(Style::new(14).cell(), ((21, 19), (3, 13)));
        assert_eq!(Style::new(18).cell(), ((27, 24), (3, 17)));
    }

    #[test]
    fn the_tone_is_the_one_whose_share_of_ink_is_nearest_to_the_coverage() {
        assert_eq!(
            [1.0, 0.8, 0.75, 0.5, 0.26, 0.25, 0.0].map(|share| tone(share, SCREEN_TONES)),
            [
                Some(SCREEN_INK),
                Some(SCREEN_INK),
                Some(SCREEN_INK_LIGHT),
                Some(SCREEN_INK_LIGHT),
                Some(SCREEN_INK_LIGHT),
                None,
                None
            ]
        );
        assert_eq!([0.9, 0.5, 0.05].map(|share| tone(share, 8)), [Some(1), Some(4), None]);
        assert_eq!([2.0, -1.0].map(|share| tone(share, 3)), [Some(0), None]);
        assert_eq!((tone(1.0, 2), tone(0.4, 2)), (Some(0), None), "ink alone, from half");
        assert_eq!((tone(1.0, 1), tone(1.0, 0)), (None, None));
    }

    #[test]
    fn a_ramp_goes_from_the_ink_to_the_paper() {
        let (ink, paper) = ([20, 10, 0], [240, 230, 210]);
        assert_eq!(ramp(ink, paper, 2), [ink, paper]);
        let four = ramp(ink, paper, 4);
        assert_eq!((four.len(), four[0], four[3]), (4, ink, paper));
        assert!(four.windows(2).all(|pair| lab(pair[0])[0] < lab(pair[1])[0]), "{four:?}");
        assert_eq!(ramp(ink, paper, 1), [ink]);
        assert!(ramp(ink, paper, 0).is_empty());
    }

    #[test]
    fn the_filter_spreads_a_line_one_pixel_tall_over_both_fields() {
        let mut bar = Coverage::new(2, 4);
        bar.values[2] = 1.0;
        bar.values[3] = 1.0;
        let soft = bar.soften();
        assert_eq!(soft.values, [0.125, 0.125, 0.75, 0.75, 0.125, 0.125, 0.0, 0.0]);
        assert_eq!(
            soft.tones(SCREEN_TONES)[..4],
            [None, None, Some(SCREEN_INK_LIGHT), Some(SCREEN_INK_LIGHT)]
        );
        let mut edge = Coverage::new(1, 1);
        edge.values[0] = 1.0;
        assert_eq!(edge.soften().values, [0.75]);
    }

    #[test]
    fn a_square_is_covered_exactly_and_a_half_pixel_by_half() {
        let mut edges = Edges::default();
        edges.move_to(1.0, 1.0);
        for (x, y) in [(3.0, 1.0), (3.0, 2.5), (1.0, 2.5)] {
            edges.line_to(x, y);
        }
        edges.close();
        let mut coverage = Coverage::new(4, 3);
        edges.fill(&mut coverage);
        // In pixels y goes down from the pen: the square covers rows -2.5..-1, outside but for
        // nothing; turn it around the baseline instead.
        assert!(coverage.values.iter().all(|&value| value == 0.0));
        let mut edges = Edges { place: ([0.0, 3.0], [1.0, 1.0]), ..Edges::default() };
        edges.move_to(1.0, 0.5);
        for (x, y) in [(3.0, 0.5), (3.0, 2.0), (1.0, 2.0)] {
            edges.line_to(x, y);
        }
        edges.close();
        edges.fill(&mut coverage);
        assert_eq!(coverage.values, [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.5, 0.5, 0.0]);
    }

    #[test]
    fn curves_are_broken_into_segments_on_the_curve() {
        let mut edges = Edges { place: ([0.0, 0.0], [1.0, 1.0]), ..Edges::default() };
        edges.move_to(0.0, 0.0);
        edges.quad_to(1.0, 2.0, 2.0, 0.0);
        edges.curve_to(3.0, 3.0, 4.0, -3.0, 5.0, 0.0);
        assert_eq!(edges.segments.len(), 2 * usize::from(CURVE_STEPS));
        let near = |[x, y]: [f32; 2], [u, v]: [f32; 2]| (x - u).abs() < 1e-6 && (y - v).abs() < 1e-6;
        assert!(
            near(edges.segments[usize::from(CURVE_STEPS) / 2 - 1][1], [1.0, -1.0]),
            "the top of the arch"
        );
        assert!(near(edges.last, [5.0, 0.0]));
    }

    #[test]
    fn a_font_that_cannot_be_read_draws_nothing() {
        let font = Font::new(b"not a font", Style::new(14));
        let mut coverage = Coverage::new(10, 10);
        font.fill('H', [2.0, 8.0], &mut coverage);
        assert!(coverage.values.iter().all(|&value| value == 0.0));
        assert!(font.advance('H').abs() < f32::EPSILON);
        let garamond = Font::garamond(Style::new(14));
        assert!(garamond.advance('\u{1F338}').abs() < f32::EPSILON, "a character the font lacks");
        garamond.fill('\u{1F338}', [2.0, 8.0], &mut coverage);
        assert!(coverage.values.iter().all(|&value| value == 0.0));
        assert!(format!("{font:?}").contains("location: None"));
        assert!(format!("{garamond:?}").contains("location: Some"));
    }

    #[test]
    fn a_heavier_weight_is_wider_and_darker() {
        let [regular, semibold] = [400, 600].map(|weight| Font::garamond(Style { weight, ..Style::new(14) }));
        assert!(semibold.advance('o') > regular.advance('o'));
        let ink = |font: &Font| line(font, "Return").values.iter().sum::<f32>();
        let (heavy, light) = (ink(&semibold), ink(&regular));
        assert!(heavy > 1.2 * light, "{heavy} {light}");
        assert!(Font::garamond(Style::new(14)).advance('m') > 10.0);
        assert!((semibold.advance(' ') - Font::garamond(Style::new(14)).advance(' ')).abs() < f32::EPSILON);
        let square = Font::garamond(Style { squeeze: 1.0, ..Style::new(14) });
        assert!((square.advance('m') * SQUEEZE - semibold.advance('m')).abs() < 1e-3);
    }

    #[test]
    fn a_line_is_written_in_so_many_tones() {
        let text = render_text("Return to play", 14, weight(14), SCREEN_TONES);
        assert_eq!((text.height, text.origin, text.baseline), (19, 3, 13));
        assert_eq!(text.pixels.len(), text.width * text.height);
        assert!(text.width > 80 && text.width < 120, "{}", text.width);
        for tone in [SCREEN_INK, SCREEN_INK_LIGHT] {
            assert!(count(&text, Some(tone)) > 10, "{tone}");
        }
        assert_eq!(count(&text, Some(SCREEN_PAPER)), 0, "the paper is not drawn");
        // The top and bottom rows of the box stay empty.
        let last = text.pixels.len() - text.width;
        assert!(text.pixels[..text.width].iter().chain(&text.pixels[last..]).all(Option::is_none));
        // Eight tones keep fainter pixels than three.
        let eight = render_text("Return to play", 14, weight(14), 8);
        assert!(count(&eight, None) > count(&text, None));
        // Letters that overlap do not pass full ink.
        let font = Font::garamond(Style::new(14));
        let mut twice = Coverage::new(30, 19);
        font.fill('l', [4.0, 13.0], &mut twice);
        font.fill('l', [4.0, 13.0], &mut twice);
        assert!(twice.values.iter().any(|&value| value > 1.0));
        assert!(line(&font, "ll").values.iter().all(|&value| value <= 1.0));
    }

    #[test]
    fn every_letter_of_the_assets_stays_inside_its_cell_with_room_for_the_filter() {
        for size in FONT_SIZES {
            let glyphs = glyphs(&Font::garamond(Style::new(size)));
            let (width, height) = (usize::from(glyphs.cell.0), usize::from(glyphs.cell.1));
            let row = glyphs.coverage.width;
            for index in 0..usize::from(COUNT) {
                let (left, top) = ((index % 16) * width, (index / 16) * height);
                for y in 0..height {
                    for x in 0..width {
                        let value = glyphs.coverage.values[(top + y) * row + left + x];
                        let edge = x == 0 || x == width - 1 || y == 0 || y == height - 1;
                        assert!(!edge || value == 0.0, "{size}: letter {index} at {x},{y}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_sheet_puts_each_letter_in_its_cell_in_the_screen_inks() {
        let glyphs = glyphs(&Font::garamond(Style::new(14)));
        assert_eq!(glyphs.cell, (21, 19));
        assert_eq!((glyphs.metrics.origin, glyphs.metrics.baseline), (3, 13));
        assert_eq!(glyphs.metrics.advances.len(), usize::from(COUNT));
        let sheet = sheet(&glyphs, SCREEN_TONES);
        assert_eq!((sheet.width(), sheet.height()), (21 * 16, 19 * 6));
        let tones = |character: u8| {
            let index = usize::from(character - FIRST);
            let (left, top) = ((index % 16) * 21, (index / 16) * 19);
            let mut tones = [0; 3];
            for y in 0..19 {
                for x in 0..21 {
                    let at = (top + y) * usize::from(sheet.width()) + left + x;
                    if sheet.mask[at] {
                        tones[usize::from(sheet.pixels[at])] += 1;
                    }
                }
            }
            tones
        };
        assert_eq!(tones(b' '), [0; 3]);
        let [ink, light, _] = tones(b'H');
        assert!(ink > 10 && light > 5, "{ink} {light}");
        assert!(tones(b'.')[0] < tones(b'H')[0]);
    }

    #[test]
    fn the_metrics_file_has_the_header_and_advance_and_ink_width_of_each_letter() {
        let mut sheet = Sheet::new((4, 4), (COLUMNS, ROWS));
        for y in 0..4 {
            sheet.mask[y * 64 + 1] = true;
        }
        let advances = (FIRST..FIRST + COUNT).map(|code| f32::from(code % 7) + 0.5).collect();
        let file = encode(&Metrics { origin: 2, baseline: 17, advances }, &sheet);
        let words: Vec<u16> =
            file[4..].chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
        assert_eq!(&file[0..4], b"HHFM");
        assert_eq!(&words[0..8], &[1, 32, 95, 4, 4, 16, 2, 17]);
        assert_eq!(words.len(), 8 + 2 * 95);
        assert_eq!(&words[8..10], &[72, 2], "the space advances 4.5 pixels; the ink reaches column 1");
        assert_eq!(words[11], 0, "the second cell is empty");
    }
}
