//! The fonts of the Amiga: EB Garamond, filled here from its outlines and put on a few fixed
//! colours.
//!
//! The font is the variable EB Garamond, `assets/fonts/EBGaramond-wght.ttf` ([`GARAMOND`]), read
//! with `skrifa` at the weight that reads best at each size ([`weight`]): semibold up to 14
//! pixels, medium up to 23, regular from 24. Each letter is filled with 8 × 8 samples per
//! pixel, squeezed by 15/16 like the wide PAL pixels: the coverage is the true one, up to the rim
//! of the letter ([`Coverage::fill_samples`]). Before the tones, a light vertical filter, 1, 6, 1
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
//! - [`glyphs`] and [`sheet`] write the printable ASCII letters in a grid, on the screen's fixed
//!   colours 0 and 1: the card of the question before quitting is written with them
//!   ([`question`](super::question)).
//!
//! The letter of character `c` sits in cell `c − 32`, column `(c − 32) % 16`, row
//! `(c − 32) / 16`; it is drawn with the cell's corner at `pen − origin`. No kerning.

use skrifa::instance::{Location, LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};

use super::planar::Sheet;
use super::raster::{Coverage, Point, Polygon, cubic, quadratic};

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
/// The tones of the screen's text: full ink, ink at 2/3 and the paper (colours 0–2).
pub const SCREEN_TONES: u8 = 3;
/// The margin before the pen, in pixels: room for the letters that start left of it.
const PAD: u16 = 3;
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
        let mut contours = Contours { place: (pen, self.scale), polygons: Vec::new() };
        if let Some((font, location)) = &self.face
            && let Some(glyph) = font.charmap().map(character)
            && let Some(outline) = font.outline_glyphs().get(glyph)
        {
            let _ = outline.draw(DrawSettings::unhinted(Size::unscaled(), location), &mut contours);
        }
        coverage.fill_samples(&contours.polygons);
    }
}

/// The outline of a letter as polygons, in pixels with y downwards.
#[derive(Clone, Debug, Default)]
struct Contours {
    /// The pen, and the pixels per font unit.
    place: ([f32; 2], [f32; 2]),
    polygons: Vec<Polygon>,
}

impl Contours {
    fn point(&self, x: f32, y: f32) -> Point {
        let ([pen_x, pen_y], [across, down]) = self.place;
        (pen_x + x * across, pen_y - y * down)
    }

    /// Adds to the contour in progress the points `next` gives from its last one.
    fn extend<Points: Iterator<Item = Point>>(&mut self, next: impl FnOnce(Point) -> Points) {
        if let Some(contour) = self.polygons.last_mut()
            && let Some(&last) = contour.last()
        {
            contour.extend(next(last));
        }
    }
}

impl OutlinePen for Contours {
    fn move_to(&mut self, x: f32, y: f32) {
        let start = self.point(x, y);
        self.polygons.push(vec![start]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let end = self.point(x, y);
        self.extend(|_| core::iter::once(end));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (control, end) = (self.point(x1, y1), self.point(x, y));
        self.extend(|last| quadratic(last, control, end));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (first, second, end) = (self.point(x1, y1), self.point(x2, y2), self.point(x, y));
        self.extend(|last| cubic(last, first, second, end));
    }

    /// Nothing to add: a [`Polygon`] is closed.
    fn close(&mut self) {}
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
/// [`weight`]`(size)` the weight is the one of the assets.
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
        pixels: coverage.soften().values.iter().map(|&value| tone(value, tones)).collect(),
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
    for (at, &value) in glyphs.coverage.soften().values.iter().enumerate() {
        if let Some(tone) = tone(value, tones) {
            sheet.pixels[at] = tone;
            sheet.mask[at] = true;
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amiga::palette::{SCREEN_INK, SCREEN_INK_LIGHT, SCREEN_PAPER};
    use crate::amiga::raster::STEPS;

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
    fn the_pen_draws_closed_polygons_upwards_from_the_baseline() {
        let mut contours = Contours { place: ([1.0, 9.0], [1.0, 2.0]), polygons: Vec::new() };
        contours.line_to(1.0, 1.0);
        assert!(contours.polygons.is_empty(), "nothing before the first point");
        contours.move_to(0.0, 0.0);
        contours.line_to(2.0, 0.0);
        contours.quad_to(2.0, 1.0, 2.0, 2.0);
        contours.curve_to(1.0, 2.0, 1.0, 2.0, 0.0, 2.0);
        contours.close();
        contours.move_to(4.0, 1.0);
        assert_eq!(contours.polygons.len(), 2);
        let (first, second) = (&contours.polygons[0], &contours.polygons[1]);
        let steps = usize::from(STEPS);
        assert_eq!(first.len(), 2 + 2 * steps);
        assert_eq!((first[0], first[1]), ((1.0, 9.0), (3.0, 9.0)));
        assert_eq!((first[1 + steps], first[1 + 2 * steps]), ((3.0, 5.0), (1.0, 5.0)));
        assert_eq!(second.as_slice(), [(5.0, 7.0)]);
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
        for size in [14, 18] {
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
}
