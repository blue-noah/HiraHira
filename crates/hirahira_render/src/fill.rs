//! The filling of the letters: from arbitrary closed contours, with indentations and holes, to
//! triangles (ADR 0021).
//!
//! The contours of a font are not star-shaped like those of the petals (ADR 0010): the "o" has a
//! hole, the "s" bends twice. This is how it is done:
//!
//! 1. the depth of each contour says whether it is solid or a hole: a contour inside an odd number
//!    of others is a hole (the even-odd rule, which for a clean font gives the same result as the
//!    font's own rule);
//! 2. solid contours turn anticlockwise and holes clockwise: the solid part is always on the left
//!    of whoever travels along the contour;
//! 3. each hole is joined to the contour that contains it by a bridge, a segment that cuts no
//!    side, travelled there and back;
//! 4. from the resulting polygon the ears are clipped off one at a time: three consecutive vertices
//!    that turn left with no other vertices inside.

/// A point, in em with y pointing up.
pub type Point = [f32; 2];

/// Below this measure, in em squared, three points are in line.
const FLAT: f32 = 1e-9;

/// Oriented contours and the triangles that fill them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filled {
    /// The contours, with the solid part on the left of whoever travels along them: the solid ones
    /// anticlockwise, the holes clockwise.
    pub contours: Vec<Vec<Point>>,
    /// Three indices per triangle, into the points of all the contours taken one after the other.
    pub triangles: Vec<u32>,
}

/// Fills the closed contours with the even-odd rule. Contours with fewer than three points enclose
/// nothing and are skipped.
#[must_use]
pub fn fill(contours: &[Vec<Point>]) -> Filled {
    let contours: Vec<&Vec<Point>> = contours.iter().filter(|contour| contour.len() >= 3).collect();
    let depths: Vec<usize> = contours
        .iter()
        .map(|contour| {
            contours.iter().filter(|other| *other != contour && contains(other, contour[0])).count()
        })
        .collect();
    let oriented: Vec<Vec<Point>> = contours
        .iter()
        .zip(&depths)
        .map(|(contour, depth)| {
            // The solid ones anticlockwise (positive area), the holes clockwise.
            let mut contour = (*contour).clone();
            if (area(&contour) > 0.0) != (depth % 2 == 0) {
                contour.reverse();
            }
            contour
        })
        .collect();
    let mut starts = Vec::with_capacity(oriented.len());
    let mut points = Vec::new();
    for contour in &oriented {
        starts.push(count(points.len()));
        points.extend_from_slice(contour);
    }
    let ring = |index: usize| -> Vec<u32> {
        (0..count(oriented[index].len())).map(|at| starts[index] + at).collect()
    };

    let mut triangles = Vec::new();
    for (outer, depth) in depths.iter().enumerate().filter(|(_, depth)| *depth % 2 == 0) {
        let mut holes: Vec<Vec<u32>> = (0..oriented.len())
            .filter(|hole| depths[*hole] == depth + 1 && contains(&oriented[outer], oriented[*hole][0]))
            .map(ring)
            .collect();
        // The rightmost holes first: their bridge does not cross those still to be joined.
        holes.sort_by(|left, right| rightmost(&points, right).total_cmp(&rightmost(&points, left)));
        let mut polygon = ring(outer);
        while !holes.is_empty() {
            let hole = holes.remove(0);
            polygon = bridge(&points, &polygon, &hole, &holes);
        }
        clip(&points, polygon, &mut triangles);
    }
    Filled { contours: oriented, triangles }
}

/// The signed area of the contour: positive if it turns anticlockwise.
#[must_use]
pub fn area(contour: &[Point]) -> f32 {
    let next = contour.iter().cycle().skip(1);
    contour.iter().zip(next).map(|(from, to)| from[0] * to[1] - to[0] * from[1]).sum::<f32>() / 2.0
}

/// True if the point lies inside the contour, with the even-odd rule.
fn contains(contour: &[Point], [x, y]: Point) -> bool {
    let next = contour.iter().cycle().skip(1);
    contour
        .iter()
        .zip(next)
        .filter(|(from, to)| {
            (from[1] > y) != (to[1] > y)
                && x < from[0] + (y - from[1]) / (to[1] - from[1]) * (to[0] - from[0])
        })
        .count()
        % 2
        == 1
}

/// The rightmost x of a ring of indices.
fn rightmost(points: &[Point], ring: &[u32]) -> f32 {
    ring.iter().map(|index| points[*index as usize][0]).fold(f32::MIN, f32::max)
}

/// The polygon with the hole joined by a bridge: from its rightmost vertex to the nearest vertex of
/// the polygon that can be seen without cutting sides and passing through the solid part. The bridge
/// is travelled twice, there and back: `… P, M, (the hole), M, P …`.
fn bridge(points: &[Point], polygon: &[u32], hole: &[u32], others: &[Vec<u32>]) -> Vec<u32> {
    let start = (0..hole.len())
        .max_by(|left, right| points[hole[*left] as usize][0].total_cmp(&points[hole[*right] as usize][0]))
        .unwrap_or(0);
    let from = hole[start];
    let at = |index: u32| points[index as usize];
    let distance = |index: u32| {
        let ([x, y], [mx, my]) = (at(index), at(from));
        (x - mx).hypot(y - my)
    };
    // A vertex already touched by a bridge appears twice: only the others are attached to.
    let mut candidates: Vec<usize> = (0..polygon.len())
        .filter(|position| polygon.iter().filter(|index| **index == polygon[*position]).count() == 1)
        .collect();
    candidates.sort_by(|left, right| distance(polygon[*left]).total_cmp(&distance(polygon[*right])));
    let rings = || [polygon, hole].into_iter().chain(others.iter().map(Vec::as_slice));
    let visible = |position: &usize| {
        let to = polygon[*position];
        let (a, b) = (at(from), at(to));
        let crossed = rings().any(|ring| {
            let next = ring.iter().cycle().skip(1);
            ring.iter().zip(next).any(|(start, end)| crosses((a, b), (at(*start), at(*end))))
        });
        let middle = [f32::midpoint(a[0], b[0]), f32::midpoint(a[1], b[1])];
        let inside =
            |ring: &[u32]| contains(&ring.iter().map(|index| at(*index)).collect::<Vec<_>>(), middle);
        !crossed && inside(polygon) && !rings().skip(1).any(inside)
    };
    let position = candidates.iter().copied().find(visible).or(candidates.first().copied()).unwrap_or(0);
    let mut merged = Vec::with_capacity(polygon.len() + hole.len() + 2);
    merged.extend_from_slice(&polygon[..=position]);
    merged.extend(hole[start..].iter().chain(&hole[..=start]));
    merged.extend_from_slice(&polygon[position..]);
    merged
}

/// True if the two segments cross at a point inside both: two segments that touch only at an end,
/// like the bridge and the sides that start from its ends, do not cross.
fn crosses((a, b): (Point, Point), (c, d): (Point, Point)) -> bool {
    cross(a, b, c) * cross(a, b, d) < 0.0 && cross(c, d, a) * cross(c, d, b) < 0.0
}

/// How much the path from `a` to `b` to `c` turns left: twice the signed area of the
/// triangle.
fn cross(a: Point, b: Point, c: Point) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Clips the ears off the anticlockwise polygon, until a triangle is left. Three vertices in line
/// are removed without a triangle. If a broken polygon has no more ears, after a fruitless lap the
/// vertex reached is clipped anyway: it always finishes.
fn clip(points: &[Point], mut ring: Vec<u32>, triangles: &mut Vec<u32>) {
    let at = |index: u32| points[index as usize];
    let mut position = 0;
    let mut misses = 0;
    while ring.len() >= 3 {
        let length = ring.len();
        position %= length;
        let (a, b, c) =
            (ring[(position + length - 1) % length], ring[position], ring[(position + 1) % length]);
        let turn = cross(at(a), at(b), at(c));
        let flat = turn.abs() <= FLAT;
        let ear = || {
            turn > 0.0
                && ring
                    .iter()
                    .filter(|index| ![a, b, c].contains(index))
                    .all(|index| !inside_triangle(at(*index), (at(a), at(b), at(c))))
        };
        if flat || misses >= length || ear() {
            if turn > FLAT {
                triangles.extend([a, b, c]);
            }
            ring.remove(position);
            position = position.saturating_sub(1);
            misses = 0;
        } else {
            position += 1;
            misses += 1;
        }
    }
}

/// True if the point lies in the anticlockwise triangle, edge included.
fn inside_triangle(point: Point, (a, b, c): (Point, Point, Point)) -> bool {
    cross(a, b, point) >= 0.0 && cross(b, c, point) >= 0.0 && cross(c, a, point) >= 0.0
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
