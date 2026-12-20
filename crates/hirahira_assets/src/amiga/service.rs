//! The words and digits of the service ema, the Amiga's debug tablet: EB Garamond pre-rendered
//! here, so that the game carries neither the font nor a rasteriser.
//!
//! **The letters** come from the variable EB Garamond (`assets/fonts/EBGaramond-wght.ttf`, OFL),
//! at a weight that grows as the size shrinks: 600 up to 14 px, 500 at 16 and 18 px, 400 from 24
//! px ([`weight`]). The outlines are filled with 8 × 8 samples per pixel, squeezed by 15/16 like
//! every Amiga asset, the coverage is filtered vertically with [1, 6, 1] / 8, so that no detail is
//! one line tall and flickers when interlaced, and each pixel takes the nearest of the tablet's
//! colours in linear light ([`Role`]). Nothing is smaller than 14 px.
//!
//! **The file** `service.hhe`, all numbers big-endian:
//!
//! | bytes | content |
//! |-------|---------|
//! | 0     | `HHSE` |
//! | 4     | version, 1, and how many pieces, 16 bits each |
//! | 8     | the pieces, one after the other |
//!
//! A piece: the size in pixels per em and the roles (a byte each), the advance in sixteenths of a
//! pixel, the left and top of the masks from the pen on the baseline (signed), their words per row
//! and rows, the length of the text in UTF-8 and the text, a zero if that is odd; then, for each
//! role it has in the order of [`Role::ALL`], its masks of rows × words, the high bit on the left:
//! two for [`Role::Ink`] (the full ink, then the ink at 2/3), one for the others.

use skrifa::instance::{Location, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider, Tag};

use super::colour::{Rgb, linear};
use super::palette::{ICE, screen_inks};

/// The variable font, with its weight axis.
pub const FONT: &[u8] = include_bytes!("../../../../assets/fonts/EBGaramond-wght.ttf");
/// The squeeze of the PAL hires pixel, 16/15 as wide as it is tall.
const SQUEEZE: f32 = 15.0 / 16.0;
/// Sides of the samples per pixel.
const SAMPLES: usize = 8;
/// Steps of a curve, flattened.
const STEPS: usize = 12;
/// The smallest size: below it the letters of a hires screen fall apart.
pub const SMALLEST: u8 = 14;

/// The weight of the letters at `size` pixels per em.
#[must_use]
pub const fn weight(size: u8) -> f32 {
    match size {
        0..=14 => 600.0,
        15..=18 => 500.0,
        _ => 400.0,
    }
}

/// How a piece is written on the washi paper, with which of the tablet's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The full ink, colour 0, and the ink at 2/3, colour 1, where it is nearer.
    Ink,
    /// The ink at 2/3 alone, colour 1: the labels.
    Faded,
    /// The dark ice, colour 23: what goes past a limit.
    Warning,
}

impl Role {
    /// The roles, in the order of the file.
    pub const ALL: [Self; 3] = [Self::Ink, Self::Faded, Self::Warning];

    /// The bit of the role in a piece.
    #[must_use]
    pub const fn bit(self) -> u8 {
        match self {
            Self::Ink => 1,
            Self::Faded => 2,
            Self::Warning => 4,
        }
    }

    /// The colours of the role, beside the paper: those its masks write.
    fn inks(self) -> Vec<Rgb> {
        let [ink, faded, _] = screen_inks();
        match self {
            Self::Ink => vec![ink, faded],
            Self::Faded => vec![faded],
            Self::Warning => vec![ICE[2]],
        }
    }
}

/// A piece of text: its words, its size and its roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    /// The text.
    pub text: &'static str,
    /// Pixels per em.
    pub size: u8,
    /// The roles, as [`Role::bit`].
    pub roles: u8,
}

const INK: u8 = 1;
const FADED: u8 = 2;
const WARNING: u8 = 4;

const fn piece(text: &'static str, size: u8, roles: u8) -> Piece {
    Piece { text, size, roles }
}

/// The digits and the decimal comma at `size`, with `roles`.
const fn figures(size: u8, roles: u8) -> [Piece; 11] {
    let texts = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", ","];
    let mut pieces = [piece("", size, roles); 11];
    let mut at = 0;
    while at < 11 {
        pieces[at].text = texts[at];
        at += 1;
    }
    pieces
}

/// The words of the tablet in the order the game names them (`amiga/hirahira-amiga/src/service.rs`):
/// the figures at 38, 18, 16 and 14 px, then the words.
#[must_use]
pub fn pieces() -> Vec<Piece> {
    let mut pieces = Vec::new();
    pieces.extend(figures(38, INK | WARNING));
    pieces.extend(figures(18, INK | WARNING));
    pieces.extend(figures(16, INK));
    pieces.extend(figures(14, INK | FADED | WARNING));
    pieces.push(piece(".", 14, FADED));
    pieces.push(piece("/", 14, INK | FADED));
    for word in ["fps", "calma", "fioritura", "petali", "stagione"] {
        pieces.push(piece(word, 16, INK));
    }
    let labels = [
        "su 50",
        "momento",
        "ms per campo",
        "20",
        " media",
        "peggiore ",
        "campi saltati, ultimi 10 s",
        "costo per parte, ms",
        " su 20",
        "gioco",
        "disegno",
        "sprite",
        "colori",
        "suono",
        "altro",
        " · copie ",
        " · tardi ",
        "petali in volo ",
        "/16",
        "Paula ",
        "/4",
        "Chip libera ",
        " KB",
        "pila ",
        " · ",
        "Kick ",
        "AROS",
        "640×512i",
        "68EC020",
        "68020",
        "68030",
        "68040",
        "68060",
    ];
    pieces.extend(labels.map(|label| piece(label, SMALLEST, FADED)));
    pieces
}

/// The coverage of a line of text, from 0 to 1, in a box that holds all its ink.
#[derive(Clone, Debug, PartialEq)]
pub struct Coverage {
    /// The left of the box from the pen.
    pub left: i16,
    /// The top of the box from the baseline.
    pub top: i16,
    /// The width of the box.
    pub width: usize,
    /// The height of the box.
    pub height: usize,
    /// The coverage, row by row.
    pub values: Vec<f32>,
    /// The advance of the line, in pixels.
    pub advance: f32,
}

/// The edges of the outlines, in pixels.
#[derive(Default)]
struct Edges {
    lines: Vec<[[f32; 2]; 2]>,
    scale: f32,
    pen: f32,
    first: [f32; 2],
    last: [f32; 2],
}

impl Edges {
    fn point(&self, x: f32, y: f32) -> [f32; 2] {
        [self.pen + x * self.scale * SQUEEZE, -y * self.scale]
    }

    fn to(&mut self, point: [f32; 2]) {
        self.lines.push([self.last, point]);
        self.last = point;
    }

    /// The curve through `controls` to `end`, flattened: quadratic with one control, cubic with two.
    fn curve(&mut self, controls: &[[f32; 2]], end: [f32; 2]) {
        let start = self.last;
        for step in 1..=STEPS {
            #[allow(clippy::cast_precision_loss, reason = "a dozen steps")]
            let t = step as f32 / STEPS as f32;
            let mut points: Vec<[f32; 2]> =
                [start].into_iter().chain(controls.iter().copied()).chain([end]).collect();
            while points.len() > 1 {
                points = points
                    .windows(2)
                    .map(|pair| {
                        [
                            pair[0][0] + (pair[1][0] - pair[0][0]) * t,
                            pair[0][1] + (pair[1][1] - pair[0][1]) * t,
                        ]
                    })
                    .collect();
            }
            self.to(points[0]);
        }
    }
}

impl OutlinePen for Edges {
    fn move_to(&mut self, x: f32, y: f32) {
        self.first = self.point(x, y);
        self.last = self.first;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let point = self.point(x, y);
        self.to(point);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (control, end) = (self.point(x1, y1), self.point(x, y));
        self.curve(&[control], end);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (first, second, end) = (self.point(x1, y1), self.point(x2, y2), self.point(x, y));
        self.curve(&[first, second], end);
    }

    fn close(&mut self) {
        let first = self.first;
        self.to(first);
    }
}

/// The font at the weight of `size`: the file and its place on the weight axis.
struct Face {
    font: FontRef<'static>,
    location: Location,
}

/// The face of the font at the weight of `size`.
///
/// # Panics
///
/// If the font in the repository is not a variable font with a weight axis.
fn face(size: u8) -> Face {
    let font = FontRef::new(FONT).expect("the font of the repository");
    let axes = font.axes();
    assert!(axes.iter().any(|axis| axis.tag() == Tag::new(b"wght")), "a weight axis");
    let location = axes.location([("wght", weight(size))]);
    Face { font, location }
}

/// The coverage of `text` at `size` pixels per em, the pen at 0 on the baseline, without kerning,
/// filtered vertically. Characters the font does not have are skipped.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "small pixels, never negative past the box's corner"
)]
pub fn coverage(text: &str, size: u8) -> Coverage {
    let Face { font, location } = face(size);
    let units = font.metrics(Size::unscaled(), &location).units_per_em;
    let mut edges = Edges { scale: f32::from(size) / f32::from(units), ..Edges::default() };
    let (charmap, outlines) = (font.charmap(), font.outline_glyphs());
    let advances = font.glyph_metrics(Size::unscaled(), &location);
    for character in text.chars() {
        let Some(glyph) = charmap.map(character) else { continue };
        // Every glyph the map gives has an outline, an empty one for the space.
        let outline = outlines.get(glyph);
        let _ = outline
            .map(|outline| outline.draw(DrawSettings::unhinted(Size::unscaled(), &location), &mut edges));
        edges.pen += advances.advance_width(glyph).unwrap_or(0.0) * edges.scale * SQUEEZE;
    }
    let ink = edges.lines.iter().flatten();
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for point in ink {
        for axis in 0..2 {
            low[axis] = low[axis].min(point[axis]);
            high[axis] = high[axis].max(point[axis]);
        }
    }
    if edges.lines.is_empty() {
        return Coverage { left: 0, top: 0, width: 0, height: 0, values: Vec::new(), advance: edges.pen };
    }
    // One row more above and below for the filter.
    let (left, top) = (low[0].floor() as i16, low[1].floor() as i16 - 1);
    let width = (high[0].ceil() - f32::from(left)) as usize + 1;
    let height = (high[1].ceil() - f32::from(top)) as usize + 2;
    let mut hits = vec![0_u32; width * height];
    for row in 0..height * SAMPLES {
        let y = f32::from(top) + (row as f32 + 0.5) / SAMPLES as f32;
        let mut crossings: Vec<(f32, i32)> = edges
            .lines
            .iter()
            .filter(|[a, b]| (a[1] <= y) != (b[1] <= y))
            .map(|[a, b]| {
                (a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]), if b[1] > a[1] { 1 } else { -1 })
            })
            .collect();
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut winding = 0;
        for pair in crossings.windows(2) {
            winding += pair[0].1;
            if winding == 0 {
                continue;
            }
            // The samples at (s + 0.5) / 8 from the box's left, inside the span.
            let from = ((pair[0].0 - f32::from(left)) * SAMPLES as f32 - 0.5).ceil().max(0.0) as usize;
            let to = ((pair[1].0 - f32::from(left)) * SAMPLES as f32 - 0.5).ceil().max(0.0) as usize;
            for sample in from..to.min(width * SAMPLES) {
                hits[row / SAMPLES * width + sample / SAMPLES] += 1;
            }
        }
    }
    let raw: Vec<f32> = hits.iter().map(|&hit| hit as f32 / (SAMPLES * SAMPLES) as f32).collect();
    let at = |x: usize, y: Option<usize>| y.filter(|&y| y < height).map_or(0.0, |y| raw[y * width + x]);
    let values = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| (at(x, y.checked_sub(1)) + 6.0 * at(x, Some(y)) + at(x, Some(y + 1))) / 8.0)
        .collect();
    Coverage { left, top, width, height, values, advance: edges.pen }
}

/// Which colour of `role` a pixel takes at coverage `value`: none for the paper, or the index in
/// [`Role::inks`]; the nearest in linear light to the ink mixed with the paper.
#[must_use]
pub fn tone(role: Role, value: f32) -> Option<usize> {
    let paper = linear(screen_inks()[2]);
    let inks: Vec<[f32; 3]> = role.inks().into_iter().map(linear).collect();
    let full = *inks.first().unwrap_or(&paper);
    let mixed: Vec<f32> =
        (0..3).map(|channel| paper[channel] + (full[channel] - paper[channel]) * value).collect();
    let distance = |colour: &[f32; 3]| colour.iter().zip(&mixed).map(|(a, b)| (a - b) * (a - b)).sum::<f32>();
    // The paper first, then each ink: the nearest wins, the paper on a tie.
    let nearest = (0..inks.len()).fold((None, distance(&paper)), |(best, least), index| {
        let far = distance(&inks[index]);
        if far < least { (Some(index), far) } else { (best, least) }
    });
    nearest.0
}

/// The file of `pieces`.
#[must_use]
pub fn encode(pieces: &[Piece]) -> Vec<u8> {
    let mut file = b"HHSE".to_vec();
    file.extend_from_slice(&1_u16.to_be_bytes());
    file.extend_from_slice(&u16::try_from(pieces.len()).unwrap_or(u16::MAX).to_be_bytes());
    for piece in pieces {
        let coverage = coverage(piece.text, piece.size);
        let words = coverage.width.div_ceil(16);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "small advances")]
        let advance = (coverage.advance * 16.0).round() as u16;
        file.extend_from_slice(&[piece.size, piece.roles]);
        for value in [advance, coverage.left.cast_unsigned(), coverage.top.cast_unsigned()] {
            file.extend_from_slice(&value.to_be_bytes());
        }
        for value in [words, coverage.height] {
            file.extend_from_slice(&u16::try_from(value).unwrap_or(u16::MAX).to_be_bytes());
        }
        file.push(u8::try_from(piece.text.len()).unwrap_or(u8::MAX));
        file.extend_from_slice(piece.text.as_bytes());
        if file.len() % 2 == 1 {
            file.push(0);
        }
        for role in Role::ALL.into_iter().filter(|role| piece.roles & role.bit() != 0) {
            for ink in 0..role.inks().len() {
                for y in 0..coverage.height {
                    for word in 0..words {
                        let mut bits = 0_u16;
                        for bit in 0..16 {
                            let x = word * 16 + bit;
                            let value = if x < coverage.width {
                                coverage.values[y * coverage.width + x]
                            } else {
                                0.0
                            };
                            if tone(role, value) == Some(ink) {
                                bits |= 0x8000 >> bit;
                            }
                        }
                        file.extend_from_slice(&bits.to_be_bytes());
                    }
                }
            }
        }
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_weight_grows_as_the_size_shrinks() {
        assert!((weight(14) - 600.0).abs() < f32::EPSILON);
        assert!((weight(16) - 500.0).abs() < f32::EPSILON);
        assert!((weight(18) - 500.0).abs() < f32::EPSILON);
        assert!((weight(38) - 400.0).abs() < f32::EPSILON);
        assert!(pieces().iter().all(|piece| piece.size >= SMALLEST));
    }

    #[test]
    fn the_figures_are_tabular_and_ink_lies_inside_the_box() {
        let widths: Vec<f32> = (0..10).map(|digit| coverage(&digit.to_string(), 38).advance).collect();
        assert!(widths.iter().all(|width| (width - widths[0]).abs() < 0.01), "{widths:?}");
        let one = coverage("1", 18);
        assert!(one.top < -10 && one.left >= 0, "above the baseline: {one:?}");
        let rows: Vec<f32> =
            (0..one.height).map(|y| one.values[y * one.width..(y + 1) * one.width].iter().sum()).collect();
        assert!(rows[0] > 0.0 && rows[0] < 1.0, "the filter spreads ink to the row above");
        assert!(one.values.iter().all(|value| (0.0..=1.0).contains(value)));
        let empty = coverage(" ", 14);
        assert_eq!((empty.width, empty.height), (0, 0));
        assert!(empty.advance > 2.0);
        assert!(
            (coverage("\u{E000}a", 14).advance - coverage("a", 14).advance).abs() < 0.01,
            "unknown skipped"
        );
    }

    #[test]
    fn the_file_in_the_build_is_the_one_drawn_here() {
        let built: &[u8] = include_bytes!("../../../../assets/build/amiga/service.hhe");
        assert!(encode(&super::pieces()) == built, "make amiga-assets writes it again");
    }

    #[test]
    fn the_curves_of_every_kind_close_their_contours() {
        let mut edges = Edges { scale: 1.0, ..Edges::default() };
        edges.move_to(0.0, 0.0);
        edges.curve_to(0.0, 10.0, 10.0, 10.0, 10.0, 0.0);
        edges.quad_to(5.0, -5.0, 0.0, 0.0);
        edges.close();
        assert_eq!(edges.lines.len(), 2 * STEPS + 1);
        assert!(edges.lines.iter().all(|[a, b]| a[0].is_finite() && b[1].is_finite()));
        assert!(edges.last.iter().zip(edges.first).all(|(last, first)| (last - first).abs() < f32::EPSILON));
    }

    #[test]
    fn each_role_takes_its_nearest_colour() {
        assert_eq!(tone(Role::Ink, 0.0), None);
        assert_eq!(tone(Role::Ink, 1.0), Some(0));
        assert_eq!(tone(Role::Ink, 0.6), Some(1));
        assert_eq!(tone(Role::Faded, 1.0), Some(0));
        assert_eq!(tone(Role::Faded, 0.1), None);
        assert_eq!(tone(Role::Warning, 0.9), Some(0));
        assert_eq!((Role::Ink.bit(), Role::Faded.bit(), Role::Warning.bit()), (INK, FADED, WARNING));
    }

    #[test]
    fn the_file_has_every_piece_with_its_masks() {
        let pieces = [piece("20", 14, FADED | INK), piece(" ", 14, WARNING)];
        let file = encode(&pieces);
        assert_eq!(&file[..8], b"HHSE\0\x01\0\x02");
        let (size, roles) = (file[8], file[9]);
        assert_eq!((size, roles), (14, FADED | INK));
        let number = |at: usize| u16::from_be_bytes([file[at], file[at + 1]]);
        let (words, rows) = (usize::from(number(16)), usize::from(number(18)));
        assert_eq!(file[20], 2);
        assert_eq!(&file[21..23], b"20");
        let masks = 24;
        let second = masks + 3 * words * rows * 2;
        assert_eq!(&file[second..second + 2], &[14, WARNING], "three masks: the ink's two and the faded one");
        assert_eq!(file.len(), second + 14, "a space has no rows: header and text");
        assert!(file[masks..second].iter().any(|&byte| byte != 0));
        assert_eq!(super::pieces().len(), 4 * 11 + 2 + 5 + 33);
    }
}
