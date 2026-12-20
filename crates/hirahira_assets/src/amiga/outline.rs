//! Outlines to pixels: the Japanese of the Amiga loader and the shapes of its petals (ADR 0036).
//!
//! The glyphs come from `assets/fonts/loader-glyphs.txt`, which `scripts/loader-glyphs.py` writes
//! from Shippori Mincho (under the SIL Open Font License 1.1): per face, its
//! units per em, and per character its advance and its outline as commands, `M`, `L`, `Q` and `C`,
//! in font units; then the kerning pairs. Here the text is laid out with the advances and the
//! kerning, its curves flattened into polygons, and the polygons filled with the true area of ink
//! in each pixel: 16 rows a pixel, each crossing exact along the row. A light vertical filter,
//! `[1, 6, 1] / 8`, then keeps every hairline at least a little visible on two rows, and the
//! coverage becomes one of [`TONES`] tones, the nearest: the loader's palette mixes each tone in
//! linear light, so the nearest tone is the nearest colour.

use std::collections::{BTreeMap, HashMap};

/// The tones of the text: 0 is the paper, `TONES - 1` the full ink.
pub const TONES: u8 = 8;
/// The rows of samples in a pixel.
const ROWS: usize = 16;
/// The segments of a flattened curve.
const STEPS: usize = 8;

/// A point, in pixels or in font units.
pub type Point = (f32, f32);

/// A closed polygon.
pub type Polygon = Vec<Point>;

/// A glyph: its advance and its contours, in font units, y up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Glyph {
    /// The advance.
    pub advance: f32,
    /// The contours, curves already flattened.
    pub contours: Vec<Polygon>,
}

/// A face: its units per em, its glyphs and its kerning.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Face {
    /// The font units in an em.
    pub units: f32,
    /// The glyphs by character.
    pub glyphs: HashMap<char, Glyph>,
    /// How much the advance of the first character changes before the second, in font units.
    pub kerning: HashMap<(char, char), f32>,
}

/// The faces of `text`, the file of `scripts/loader-glyphs.py`, by name.
///
/// # Errors
///
/// A line cannot be read.
pub fn faces(text: &str) -> Result<BTreeMap<String, Face>, &'static str> {
    let mut faces: BTreeMap<String, Face> = BTreeMap::new();
    let mut face: Option<String> = None;
    let mut glyph: Option<char> = None;
    let mut contour: Polygon = Vec::new();
    for line in text.lines().filter(|line| !line.starts_with('#') && !line.is_empty()) {
        let mut words = line.split_whitespace();
        let command = words.next().unwrap_or_default();
        let numbers: Vec<f32> = words.clone().filter_map(|word| word.parse().ok()).collect();
        let current = face.as_ref().and_then(|name| faces.get_mut(name));
        match (command, numbers.as_slice(), current) {
            ("face", [units, ..], _) => {
                let name = words.next().unwrap_or_default().to_owned();
                faces.insert(name.clone(), Face { units: *units, ..Face::default() });
                face = Some(name);
            }
            ("glyph", [code, advance], Some(face)) => {
                let character = char::from_u32(to_code(*code)).ok_or("invalid character")?;
                face.glyphs.insert(character, Glyph { advance: *advance, contours: Vec::new() });
                glyph = Some(character);
            }
            ("kern", [first, second, value], Some(face)) => {
                let pair = (char::from_u32(to_code(*first)), char::from_u32(to_code(*second)));
                let (Some(first), Some(second)) = pair else { return Err("invalid character") };
                face.kerning.insert((first, second), *value);
            }
            ("M", [x, y], Some(_)) => contour = vec![(*x, *y)],
            ("L", [x, y], Some(_)) => contour.push((*x, *y)),
            ("Q", [cx, cy, x, y], Some(_)) => {
                let from = contour.last().copied().ok_or("a curve without a start")?;
                contour.extend(quadratic(from, (*cx, *cy), (*x, *y)));
            }
            ("C", [ax, ay, bx, by, x, y], Some(_)) => {
                let from = contour.last().copied().ok_or("a curve without a start")?;
                contour.extend(cubic(from, (*ax, *ay), (*bx, *by), (*x, *y)));
            }
            ("Z", [], Some(face)) => {
                let glyph =
                    glyph.and_then(|glyph| face.glyphs.get_mut(&glyph)).ok_or("a contour without a glyph")?;
                glyph.contours.push(std::mem::take(&mut contour));
            }
            _ => return Err("invalid line"),
        }
    }
    Ok(faces)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "code points from the file")]
fn to_code(value: f32) -> u32 {
    value as u32
}

/// The points after `from` of a quadratic curve through control `control` to `to`.
fn quadratic(from: Point, control: Point, to: Point) -> Vec<Point> {
    (1..=STEPS)
        .map(|step| {
            #[allow(clippy::cast_precision_loss, reason = "a few steps")]
            let t = step as f32 / STEPS as f32;
            let u = 1.0 - t;
            (
                u * u * from.0 + 2.0 * u * t * control.0 + t * t * to.0,
                u * u * from.1 + 2.0 * u * t * control.1 + t * t * to.1,
            )
        })
        .collect()
}

/// The points after `from` of a cubic curve through `first` and `second` to `to`.
fn cubic(from: Point, first: Point, second: Point, to: Point) -> Vec<Point> {
    (1..=STEPS)
        .map(|step| {
            #[allow(clippy::cast_precision_loss, reason = "a few steps")]
            let along = step as f32 / STEPS as f32;
            let back = 1.0 - along;
            let weights = [
                back * back * back,
                3.0 * back * back * along,
                3.0 * back * along * along,
                along * along * along,
            ];
            (
                weights[0] * from.0 + weights[1] * first.0 + weights[2] * second.0 + weights[3] * to.0,
                weights[0] * from.1 + weights[1] * first.1 + weights[2] * second.1 + weights[3] * to.1,
            )
        })
        .collect()
}

/// A grey image: the share of each pixel covered, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Coverage {
    /// The width and the height.
    pub width: usize,
    pub height: usize,
    /// The shares, from 0 to 1.
    pub values: Vec<f32>,
}

impl Coverage {
    /// An empty image.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, values: vec![0.0; width * height] }
    }

    /// The share at (x, y), 0 outside.
    #[must_use]
    pub fn at(&self, x: usize, y: usize) -> f32 {
        if x < self.width && y < self.height { self.values[y * self.width + x] } else { 0.0 }
    }

    /// Fills `polygons`, in pixels with y down, with the non-zero rule.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "pixels"
    )]
    pub fn fill(&mut self, polygons: &[Polygon]) {
        let mut crossings: Vec<(f32, i32)> = Vec::new();
        for row in 0..self.height * ROWS {
            let y = (row as f32 + 0.5) / ROWS as f32;
            crossings.clear();
            for polygon in polygons {
                for (index, &(x0, y0)) in polygon.iter().enumerate() {
                    let (x1, y1) = polygon[(index + 1) % polygon.len()];
                    if (y0 <= y) != (y1 <= y) {
                        let x = x0 + (y - y0) * (x1 - x0) / (y1 - y0);
                        crossings.push((x, if y1 > y0 { 1 } else { -1 }));
                    }
                }
            }
            crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut winding = 0;
            let line = row / ROWS * self.width;
            for pair in crossings.windows(2) {
                winding += pair[0].1;
                if winding == 0 {
                    continue;
                }
                let (left, right) = (pair[0].0.max(0.0), pair[1].0.min(self.width as f32));
                let mut x = left;
                while x < right {
                    let pixel = x.floor();
                    let end = right.min(pixel + 1.0);
                    self.values[line + pixel as usize] += (end - x) / ROWS as f32;
                    x = end;
                }
            }
        }
        for value in &mut self.values {
            *value = value.min(1.0);
        }
    }

    /// The light vertical filter, `[1, 6, 1] / 8`.
    #[must_use]
    pub fn soften(&self) -> Self {
        let mut values = vec![0.0; self.values.len()];
        for y in 0..self.height {
            for x in 0..self.width {
                let above = if y > 0 { self.at(x, y - 1) } else { 0.0 };
                values[y * self.width + x] = (above + 6.0 * self.at(x, y) + self.at(x, y + 1)) / 8.0;
            }
        }
        Self { values, ..*self }
    }

    /// The tones, nearest to each share: 0 to [`TONES`] − 1.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "tones")]
    pub fn tones(&self) -> Vec<u8> {
        let top = f32::from(TONES - 1);
        self.values.iter().map(|value| (value.clamp(0.0, 1.0) * top).round() as u8).collect()
    }
}

/// Text `text` in face `face` at `size` pixels to the em, laid out from pen (`x`, baseline `y`):
/// its polygons in pixels, y down, and the pen after it. Characters the face lacks are skipped.
#[must_use]
pub fn line(face: &Face, text: &str, size: f32, (x, y): Point) -> (Vec<Polygon>, f32) {
    let scale = size / face.units.max(1.0);
    let mut pen = x;
    let mut polygons = Vec::new();
    let characters: Vec<char> = text.chars().collect();
    for (index, character) in characters.iter().enumerate() {
        let Some(glyph) = face.glyphs.get(character) else { continue };
        for contour in &glyph.contours {
            polygons.push(contour.iter().map(|(gx, gy)| (pen + gx * scale, y - gy * scale)).collect());
        }
        let kern = characters.get(index + 1).and_then(|next| face.kerning.get(&(*character, *next)));
        pen += (glyph.advance + kern.copied().unwrap_or(0.0)) * scale;
    }
    (polygons, pen)
}

/// The width of `text` in face `face` at `size` pixels to the em.
#[must_use]
pub fn width(face: &Face, text: &str, size: f32) -> f32 {
    line(face, text, size, (0.0, 0.0)).1
}

/// The bounds of `polygons`: left, top, right, bottom.
#[must_use]
pub fn bounds(polygons: &[Polygon]) -> (f32, f32, f32, f32) {
    polygons.iter().flatten().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |(l, t, r, b), (x, y)| {
        (l.min(*x), t.min(*y), r.max(*x), b.max(*y))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# a comment\n\
        face test 100 80 -20\n\
        glyph 65 50\n\
        M 0 0\nL 40 0\nL 40 40\nL 0 40\nZ\n\
        glyph 66 60\n\
        M 0 0\nQ 20 40 40 0\nC 40 -10 0 -10 0 0\nZ\n\
        kern 65 66 -10\n";

    #[test]
    fn the_file_gives_glyphs_curves_and_kerning() {
        let faces = faces(FILE).unwrap();
        let face = &faces["test"];
        assert!((face.units - 100.0).abs() < f32::EPSILON);
        assert_eq!(
            face.glyphs[&'A'].contours,
            vec![vec![(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)]]
        );
        let curve = &face.glyphs[&'B'].contours[0];
        assert_eq!(curve.len(), 1 + 2 * STEPS);
        assert_eq!(curve[STEPS], (40.0, 0.0));
        assert!((curve[STEPS / 2].1 - 20.0).abs() < 1e-3);
        assert!((curve[STEPS + STEPS / 2].1 + 7.5).abs() < 1e-3);
        assert!((face.kerning[&('A', 'B')] + 10.0).abs() < f32::EPSILON);
    }

    #[test]
    fn broken_files_say_why() {
        assert_eq!(faces("nonsense 1"), Err("invalid line"));
        assert_eq!(faces("M 0 0"), Err("invalid line"));
        assert_eq!(faces("face f 10 0 0\nglyph 1114112 3"), Err("invalid character"));
        assert_eq!(faces("face f 10 0 0\nkern 1114112 65 3"), Err("invalid character"));
        assert_eq!(faces("face f 10 0 0\nQ 1 1 2 2"), Err("a curve without a start"));
        assert_eq!(faces("face f 10 0 0\nC 1 1 2 2 3 3"), Err("a curve without a start"));
        assert_eq!(faces("face f 10 0 0\nM 0 0\nZ"), Err("a contour without a glyph"));
    }

    #[test]
    fn a_square_covers_its_pixels_and_half_the_edge() {
        let mut coverage = Coverage::new(4, 3);
        coverage.fill(&[vec![(0.5, 0.0), (2.0, 0.0), (2.0, 2.0), (0.5, 2.0)]]);
        assert!((coverage.at(0, 0) - 0.5).abs() < 1e-4);
        assert!((coverage.at(1, 1) - 1.0).abs() < 1e-4);
        assert!(coverage.at(2, 0).abs() < 1e-4 && coverage.at(9, 9).abs() < f32::EPSILON);
        let soft = coverage.soften();
        assert!((soft.at(1, 0) - 7.0 / 8.0).abs() < 1e-4);
        assert!((soft.at(1, 2) - 1.0 / 8.0).abs() < 1e-4);
        assert_eq!(&soft.tones()[..4], &[3, 6, 0, 0]);
        // A hole, wound the other way, stays empty; an overlap counts once.
        let mut ring = Coverage::new(4, 4);
        ring.fill(&[
            vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)],
            vec![(1.0, 1.0), (1.0, 3.0), (3.0, 3.0), (3.0, 1.0)],
            vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
        ]);
        assert!(ring.at(1, 1).abs() < 1e-4 && (ring.at(0, 0) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_line_follows_advances_and_kerning() {
        let faces = faces(FILE).unwrap();
        let face = &faces["test"];
        let (polygons, pen) = line(face, "AB?", 10.0, (1.0, 8.0));
        assert!((pen - (1.0 + 4.0 + 6.0)).abs() < 1e-4);
        assert!((width(face, "BA", 10.0) - 11.0).abs() < 1e-4);
        let (left, top, right, bottom) = bounds(&polygons);
        assert!((left - 1.0).abs() < 1e-4 && (top - 4.0).abs() < 1e-4);
        assert!((right - 9.0).abs() < 1e-4 && (bottom - 8.75).abs() < 1e-3);
    }
}
