//! The game's text: EB Garamond letters, vector like the blossoms (ADR 0021).
//!
//! The font is never read in the game: `scripts/glyphs.py` has copied into [`crate::font`] the
//! contours of printable ASCII, as TrueType points, and the kerning. At start-up every contour is
//! broken into straight segments and filled with triangles ([`crate::fill`]). Around every contour
//! there is a fringe: its inner vertices move half a pixel towards the fill and the outer ones half a
//! pixel outwards, and the coverage fades from one to the other. So the edge stays soft and sharp at
//! every size, without multisampling and without textures.

use core::ops::Range;

use crate::fill::{self, Point};
use crate::font::{GLYPHS, KERNING, UNITS_PER_EM};

/// A point of a TrueType contour, in font units with y upwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    /// On the curve.
    On(i16, i16),
    /// The control of a quadratic curve. Between two controls in a row there is a point on the curve
    /// halfway.
    Off(i16, i16),
}

impl Node {
    fn point(self) -> Point {
        let (Self::On(x, y) | Self::Off(x, y)) = self;
        [f32::from(x) / UNITS_PER_EM, f32::from(y) / UNITS_PER_EM]
    }
}

/// A letter of the font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    /// The character.
    pub code: char,
    /// How far the pen advances after the letter, in font units.
    pub advance: u16,
    /// The closed contours.
    pub contours: &'static [&'static [Node]],
}

/// How far the straight segment that replaces a curve may stray from it, in em: a tenth of a
/// pixel with an em of 100 pixels.
const TOLERANCE: f32 = 0.001;
/// The most segments a curve is broken into.
const MOST_STEPS: f32 = 16.0;
/// How far the shift of a fringe vertex may stretch in a sharp corner, in pixels for every half
/// pixel: beyond that, the corner would become a spike.
const MITER_LIMIT: f32 = 2.5;

/// The glyph of the character, if the font knows it.
#[must_use]
pub fn glyph(code: char) -> Option<usize> {
    GLYPHS.binary_search_by_key(&code, |glyph| glyph.code).ok()
}

/// A vertex of a letter, as the text shader reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphVertex {
    /// The position on the contour, in em from the letter's origin, y upwards.
    pub position: Point,
    /// The direction outwards from the fill, long enough that a one-pixel shift along it keeps
    /// both sides of the corner one pixel away.
    pub outward: Point,
    /// The coverage: 1 on the inner side of the fringe, which moves half a pixel towards the fill;
    /// 0 on the outer side, which moves half a pixel outwards.
    pub coverage: f32,
}

impl GlyphVertex {
    /// The size of a vertex in the GPU buffer.
    pub const SIZE: usize = 5 * 4;

    /// The bytes to copy into the GPU buffer, in the shader's order.
    pub fn write(&self, out: &mut Vec<u8>) {
        let ([x, y], [ox, oy]) = (self.position, self.outward);
        crate::bytes::put(out, [x, y, ox, oy, self.coverage]);
    }
}

/// The triangles of all the letters in a single buffer: the indices of every letter already count
/// the vertices of the ones before, so every letter is drawn without moving the start of the vertices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Letters {
    /// The vertices of all the letters.
    pub vertices: Vec<GlyphVertex>,
    /// The indices of all the letters.
    pub indices: Vec<u32>,
    /// The indices of every letter, in the order of the font's glyphs: empty for the space.
    pub ranges: Vec<Range<u32>>,
}

impl Letters {
    /// Tessellates all the letters of the font.
    #[must_use]
    pub fn new() -> Self {
        let mut letters = Self::default();
        for glyph in &GLYPHS {
            let (vertices, indices) = mesh(glyph);
            let offset = count(letters.vertices.len());
            let start = count(letters.indices.len());
            letters.indices.extend(indices.iter().map(|index| index + offset));
            letters.vertices.extend(vertices);
            letters.ranges.push(start..count(letters.indices.len()));
        }
        letters
    }
}

/// The vertices and the triangles of a letter: the fill and the fringe around every contour.
#[must_use]
pub fn mesh(glyph: &Glyph) -> (Vec<GlyphVertex>, Vec<u32>) {
    let contours: Vec<Vec<Point>> = glyph.contours.iter().map(|contour| outline(contour)).collect();
    let filled = fill::fill(&contours);
    let total = count(filled.contours.iter().map(Vec::len).sum());
    let mut inner = Vec::new();
    let mut outer = Vec::new();
    let mut fringe = Vec::new();
    for contour in &filled.contours {
        let first = count(inner.len());
        let length = count(contour.len());
        for (at, point) in contour.iter().enumerate() {
            let before = contour[(at + contour.len() - 1) % contour.len()];
            let after = contour[(at + 1) % contour.len()];
            let outward = miter(before, *point, after);
            inner.push(GlyphVertex { position: *point, outward, coverage: 1.0 });
            outer.push(GlyphVertex { position: *point, outward, coverage: 0.0 });
        }
        for at in 0..length {
            let (here, next) = (first + at, first + (at + 1) % length);
            fringe.extend([here, here + total, next + total, here, next + total, next]);
        }
    }
    inner.extend(outer);
    let mut indices = filled.triangles;
    indices.extend(fringe);
    (inner, indices)
}

/// The direction in which to move the vertex `point` to push the two sides that meet there one
/// away, to the right of whoever travels along the contour, that is out of the fill.
fn miter(before: Point, point: Point, after: Point) -> Point {
    let normal = |from: Point, to: Point| {
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let length = dx.hypot(dy).max(f32::EPSILON);
        [dy / length, -dx / length]
    };
    let (first, second) = (normal(before, point), normal(point, after));
    let sum = [first[0] + second[0], first[1] + second[1]];
    // Along the bisector, as far as needed for each of the two sides to move by one.
    let along = 1.0 + first[0] * second[0] + first[1] * second[1];
    let miter = if along > 1e-3 { [sum[0] / along, sum[1] / along] } else { first };
    let length = miter[0].hypot(miter[1]);
    let shorten = (MITER_LIMIT / length).min(1.0);
    [miter[0] * shorten, miter[1] * shorten]
}

/// A TrueType contour broken into straight segments, in em: the points in order, without repeating
/// the first and without duplicate points.
#[must_use]
pub fn outline(contour: &[Node]) -> Vec<Point> {
    if contour.is_empty() {
        return Vec::new();
    }
    let nodes: Vec<(bool, Point)> =
        contour.iter().map(|node| (matches!(node, Node::On(..)), node.point())).collect();
    // Start from a point on the curve; if there are none, from halfway between the first two controls.
    let nodes: Vec<(bool, Point)> = if let Some(start) = nodes.iter().position(|(on, _)| *on) {
        nodes[start..].iter().chain(&nodes[..start]).copied().collect()
    } else {
        let second = 1 % nodes.len();
        let middle = midpoint(nodes[0].1, nodes[second].1);
        [(true, middle)].iter().chain(&nodes[second..]).chain(&nodes[..second]).copied().collect()
    };
    let mut points = vec![nodes[0].1];
    let mut control: Option<Point> = None;
    for (on, point) in nodes.iter().skip(1).chain([&nodes[0]]).copied() {
        let pen = points[points.len() - 1];
        match (on, control) {
            (true, None) => points.push(point),
            (false, None) => control = Some(point),
            (true, Some(handle)) => {
                quadratic(&mut points, pen, handle, point);
                control = None;
            }
            (false, Some(handle)) => {
                quadratic(&mut points, pen, handle, midpoint(handle, point));
                control = Some(point);
            }
        }
    }
    // The last point is the closing one, equal to the first; the contour could also have repeated it.
    points.pop();
    points.dedup();
    while points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    points
}

/// Adds the points of the quadratic curve from `start` (already present) to `end`: as many segments
/// as needed to stay within [`TOLERANCE`].
fn quadratic(points: &mut Vec<Point>, start: Point, control: Point, end: Point) {
    let bend = (start[0] - 2.0 * control[0] + end[0]).hypot(start[1] - 2.0 * control[1] + end[1]);
    let steps = (bend / (8.0 * TOLERANCE)).sqrt().ceil().clamp(1.0, MOST_STEPS);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "between 1 and 16")]
    let steps = steps as u8;
    for step in 1..=steps {
        let t = f32::from(step) / f32::from(steps);
        let u = 1.0 - t;
        let along = |axis: usize| u * u * start[axis] + 2.0 * u * t * control[axis] + t * t * end[axis];
        points.push([along(0), along(1)]);
    }
}

fn midpoint(from: Point, to: Point) -> Point {
    [f32::midpoint(from[0], to[0]), f32::midpoint(from[1], to[1])]
}

/// A line of text: for every character that is drawn, the glyph and where it starts, in em
/// from the start of the line; and the width.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// The glyph of every letter with a contour, and its x in em.
    pub letters: Vec<(usize, f32)>,
    /// From the start of the first letter to the end of the last, in em.
    pub width: f32,
}

impl Line {
    /// Lines up the letters of `text`, with the font's kerning and `tracking` extra em between
    /// two letters. Characters the font does not know are skipped.
    #[must_use]
    pub fn new(text: &str, tracking: f32) -> Self {
        let mut letters = Vec::new();
        let width = line_up(text.chars(), tracking, |glyph, at| letters.push((glyph, at)));
        Self { letters, width }
    }
}

/// Lines up the letters of `codes` as [`Line::new`] does, giving `letter` the glyph and the x in em
/// of every letter with a contour, without gathering them; returns the width of the line.
fn line_up(codes: impl Iterator<Item = char>, tracking: f32, mut letter: impl FnMut(usize, f32)) -> f32 {
    let mut codes = codes.filter(|code| glyph(*code).is_some()).peekable();
    let (mut pen, mut width) = (0.0, 0.0);
    while let Some(code) = codes.next() {
        let index = glyph(code).unwrap_or(0);
        let shape = &GLYPHS[index];
        if !shape.contours.is_empty() {
            letter(index, pen);
        }
        pen += f32::from(shape.advance) / UNITS_PER_EM;
        width = pen;
        if let Some(next) = codes.peek() {
            pen += kerning(code, *next) + tracking;
        }
    }
    width
}

/// How much the advance of `first` shortens before `second`, in em.
fn kerning(first: char, second: char) -> f32 {
    KERNING
        .binary_search_by(|(left, right, _)| (*left, *right).cmp(&(first, second)))
        .map_or(0.0, |at| f32::from(KERNING[at].2) / UNITS_PER_EM)
}

/// A letter on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letter {
    /// The glyph, in the font's order.
    pub glyph: usize,
    /// The letter's origin on the baseline, in pixels.
    pub origin: [f32; 2],
    /// How many pixels tall an em is.
    pub size: f32,
    /// The ink colour, in sRGB from 0 to 1.
    pub colour: [f32; 3],
    /// The opacity.
    pub opacity: f32,
}

/// Where the line sits relative to the given point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// It starts there.
    Start,
    /// It is centred there.
    Centre,
    /// It ends there.
    End,
}

/// How a line is written: how many pixels tall an em is, how much extra space between the letters
/// in em, the colour and the opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    /// How many pixels tall an em is.
    pub size: f32,
    /// The extra space between two letters, in em.
    pub tracking: f32,
    /// The colour, in sRGB from 0 to 1.
    pub colour: [f32; 3],
    /// The opacity.
    pub opacity: f32,
}

/// The letters of `text` with the baseline at height `y` pixels, aligned to `x` as `align`
/// says.
#[must_use]
pub fn write(text: &str, place: [f32; 2], align: Align, ink: Ink) -> Vec<Letter> {
    let mut letters = Vec::new();
    write_each(text.chars(), place, align, ink, |letter| letters.push(letter));
    letters
}

/// Like [`write`], with the text's characters in `codes`, giving the letters one by one to
/// `letter`: nothing is gathered on the way.
pub fn write_each(
    codes: impl Iterator<Item = char> + Clone,
    [x, y]: [f32; 2],
    align: Align,
    ink: Ink,
    mut letter: impl FnMut(Letter),
) {
    // The width only matters if the line does not start at x.
    let width = || line_up(codes.clone(), ink.tracking, |_, _| ()) * ink.size;
    let left = match align {
        Align::Start => x,
        Align::Centre => x - width() / 2.0,
        Align::End => x - width(),
    };
    line_up(codes, ink.tracking, |glyph, at| {
        letter(Letter {
            glyph,
            origin: [left + at * ink.size, y],
            size: ink.size,
            colour: ink.colour,
            opacity: ink.opacity,
        });
    });
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
