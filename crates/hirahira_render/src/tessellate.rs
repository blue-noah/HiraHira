//! From the outline of a petal, made of Bézier curves, to the triangles the GPU draws (ADR 0010).
//!
//! Every shape is star-shaped with respect to an inner point, the kernel: every ray that starts from
//! the kernel leaves the outline only once. The outline is broken into straight segments; the vertices
//! lie on rings that shrink it towards the kernel, denser near the edge, where the shader darkens the
//! colour and softens the rim. Every vertex carries its distance from the edge and its height in the
//! gradient.

use core::ops::Range;

pub use hirahira_garden::{Outline, Point, Segment};

/// A vertex of a shape, as the petal shader reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    /// The position, in petal units.
    pub position: Point,
    /// The distance from the edge, in petal units.
    pub edge: f32,
    /// The height in the gradient: 0 at the base, 1 at the tip.
    pub along: f32,
}

impl Vertex {
    /// The size of a vertex in the GPU buffer.
    pub const SIZE: usize = 4 * 4;

    /// The bytes to copy into the GPU buffer, in the shader's order.
    pub fn write(&self, out: &mut Vec<u8>) {
        for value in self.position.into_iter().chain([self.edge, self.along]) {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}

/// The triangles of a shape.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// The vertices.
    pub vertices: Vec<Vertex>,
    /// Three indices per triangle.
    pub indices: Vec<u16>,
}

/// Where the rings of vertices lie, as fractions of the distance from the kernel to the outline.
const RINGS: [f32; 4] = [1.0, 0.9, 0.75, 0.5];
/// How many pieces a straight segment is broken into.
const LINE_STEPS: u8 = 2;

/// The outline broken into straight segments: the points in order, without repeating the first.
#[must_use]
pub fn flatten(outline: &Outline) -> Vec<Point> {
    let mut points = vec![outline.start];
    let mut pen = outline.start;
    for segment in outline.segments {
        let steps = match *segment {
            Segment::Line(_) => LINE_STEPS,
            Segment::Cubic(..) => outline.steps,
        };
        for step in 1..=steps {
            let t = f32::from(step) / f32::from(steps);
            points.push(match *segment {
                Segment::Line(end) => lerp(pen, end, t),
                Segment::Cubic(first, second, end) => cubic(pen, first, second, end, t),
            });
        }
        pen = segment.end();
    }
    points.pop();
    points
}

/// The outline as a polygon, ready to tessellate.
#[must_use]
pub fn polygon(outline: &Outline) -> Polygon {
    Polygon { points: flatten(outline), kernel: outline.kernel, gradient: outline.gradient }
}

/// An outline already broken into straight segments: that of a shape, or a computed silhouette.
#[derive(Clone, Debug, PartialEq)]
pub struct Polygon {
    /// The points in order, without repeating the first.
    pub points: Vec<Point>,
    /// The kernel: an inner point from which the whole outline can be seen.
    pub kernel: Point,
    /// The height of the base colour and that of the tip colour.
    pub gradient: (f32, f32),
}

impl Polygon {
    /// The polygon's triangles: rings of vertices from the outline towards the kernel, then a fan.
    #[must_use]
    pub fn tessellate(&self) -> Mesh {
        let outline = &self.points;
        let count = outline.len();
        let mut vertices = Vec::with_capacity(RINGS.len() * count + 1);
        for share in RINGS {
            vertices.extend(outline.iter().map(|point| lerp(self.kernel, *point, share)));
        }
        vertices.push(self.kernel);
        let (base, tip) = self.gradient;
        let vertices = vertices
            .into_iter()
            .map(|position| Vertex {
                position,
                edge: distance_to(outline, position),
                along: ((position[1] - base) / (tip - base)).clamp(0.0, 1.0),
            })
            .collect();
        let index = |ring: usize, point: usize| index(ring * count + point % count);
        let centre = index(RINGS.len(), 0);
        let mut indices = Vec::with_capacity(3 * count * (2 * RINGS.len() - 1));
        for point in 0..count {
            for ring in 0..RINGS.len() - 1 {
                let (outer, next) = (index(ring, point), index(ring, point + 1));
                let (inner, inner_next) = (index(ring + 1, point), index(ring + 1, point + 1));
                indices.extend([outer, next, inner, inner, next, inner_next]);
            }
            indices.extend([index(RINGS.len() - 1, point), index(RINGS.len() - 1, point + 1), centre]);
        }
        Mesh { vertices, indices }
    }
}

/// The shapes of all the blossoms and of all the silhouettes in a single buffer: the indices of each shape
/// already count the vertices of the shapes before it, so every shape is drawn from the same buffer
/// without moving the start of the vertices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    /// The vertices of all the shapes.
    pub vertices: Vec<Vertex>,
    /// The indices of all the shapes.
    pub indices: Vec<u16>,
    /// The indices of each shape, in the order in which they arrived.
    pub ranges: Vec<Range<u32>>,
}

impl Library {
    /// Puts the already tessellated shapes one after the other.
    #[must_use]
    pub fn new(meshes: impl IntoIterator<Item = Mesh>) -> Self {
        let mut library = Self::default();
        for mesh in meshes {
            let offset = index(library.vertices.len());
            let start = count(library.indices.len());
            library.indices.extend(mesh.indices.iter().map(|index| index + offset));
            library.vertices.extend(mesh.vertices);
            library.ranges.push(start..count(library.indices.len()));
        }
        library
    }
}

fn index(value: usize) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn lerp(from: Point, to: Point, t: f32) -> Point {
    [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]
}

fn cubic(start: Point, first: Point, second: Point, end: Point, t: f32) -> Point {
    let (a, b, c) = (lerp(start, first, t), lerp(first, second, t), lerp(second, end, t));
    lerp(lerp(a, b, t), lerp(b, c, t), t)
}

/// The distance of the point from the closed outline.
fn distance_to(outline: &[Point], point: Point) -> f32 {
    let next = outline.iter().cycle().skip(1);
    outline.iter().zip(next).map(|(from, to)| segment_distance(*from, *to, point)).fold(f32::MAX, f32::min)
}

fn segment_distance(from: Point, to: Point, point: Point) -> f32 {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        (((point[0] - from[0]) * dx + (point[1] - from[1]) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = lerp(from, to, t);
    (point[0] - closest[0]).hypot(point[1] - closest[1])
}

#[cfg(test)]
mod tests;
