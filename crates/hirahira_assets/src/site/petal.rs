//! The outline a blossom uses most, taken apart for its page of the atlas (ADR 0051): the closed
//! Bézier curve, the points it passes through and the handles that pull at it.

use std::fmt::Write as _;

use hirahira_garden::{Fill, Outline, Point, Rig, Segment, Shape, Whorl};

/// How many units of the drawing a petal is long.
const LENGTH: f32 = 100.0;

/// An outline with its points, in the units of an SVG: y goes down.
#[derive(Clone, Debug, PartialEq)]
pub struct Petal {
    /// How many elements of the rig have this outline.
    pub used: usize,
    /// The closed outline, as SVG path data.
    pub path: String,
    /// The handles, as SVG path data: a line from each end of a curve to its control point.
    pub arms: String,
    /// The points the outline passes through.
    pub knots: Vec<[i32; 2]>,
    /// The control points.
    pub handles: Vec<[i32; 2]>,
    /// Where the drawing begins and its size: left, top, width, height.
    pub frame: [i32; 4],
}

/// The different shapes of a rig, in drawing order.
#[must_use]
pub fn shapes(rig: &Rig) -> Vec<Shape> {
    let mut shapes = Vec::new();
    for whorl in rig.whorls {
        if !shapes.contains(&whorl.shape) {
            shapes.push(whorl.shape);
        }
    }
    shapes
}

/// How many Bézier curves an outline has: its straight stretches do not count.
#[must_use]
pub fn curves(outline: &Outline) -> usize {
    outline.segments.iter().filter(|segment| matches!(segment, Segment::Cubic(..))).count()
}

/// The outline that most of the blossom's petals have, as wide as in their first whorl. A rig without
/// petals of the flower's own colours gives the outline most used of all.
#[must_use]
pub fn most_used(rig: &Rig) -> Option<Petal> {
    let used = |shape: Shape, petals: bool| -> usize {
        let same = |whorl: &&Whorl| whorl.shape == shape && (!petals || whorl.fill == Fill::Petal);
        rig.whorls.iter().filter(same).map(|whorl| usize::from(whorl.count)).sum()
    };
    // The first of the shapes with the most elements: `max_by_key` would give the last.
    let shape =
        shapes(rig).into_iter().rev().max_by_key(|shape| (used(*shape, true), used(*shape, false)))?;
    let whorl = rig.whorls.iter().find(|whorl| whorl.shape == shape)?;
    Some(taken_apart(shape.outline(), whorl.width, used(shape, false)))
}

/// Rounds to a whole unit: the outlines stay within a few hundred.
#[allow(clippy::cast_possible_truncation)]
fn whole(value: f32) -> i32 {
    (value * LENGTH).round() as i32
}

fn taken_apart(outline: &Outline, width: f32, used: usize) -> Petal {
    let place = |[x, y]: Point| [whole(x * width), whole(-y)];
    let (mut knots, mut handles) = (vec![place(outline.start)], Vec::new());
    let ([x, y], mut arms) = (knots[0], String::new());
    let mut path = format!("M{x} {y}");
    let mut pen = [x, y];
    for segment in outline.segments {
        let end = place(segment.end());
        if let Segment::Cubic(first, second, _) = *segment {
            let (first, second) = (place(first), place(second));
            let _ = write!(path, "C{} {} {} {}", first[0], first[1], second[0], second[1]);
            let _ = write!(path, " {} {}", end[0], end[1]);
            for (from, to) in [(pen, first), (end, second)] {
                let _ = write!(arms, "M{} {}L{} {}", from[0], from[1], to[0], to[1]);
            }
            handles.extend([first, second]);
        } else {
            let _ = write!(path, "L{} {}", end[0], end[1]);
        }
        if !knots.contains(&end) {
            knots.push(end);
        }
        pen = end;
    }
    path.push('Z');
    let all = || knots.iter().chain(&handles);
    let least = |axis: usize| all().map(|point| point[axis]).min().unwrap_or_default() - 8;
    let most = |axis: usize| all().map(|point| point[axis]).max().unwrap_or_default() + 8;
    let frame = [least(0), least(1), most(0) - least(0), most(1) - least(1)];
    Petal { used, path, arms, knots, handles, frame }
}

#[cfg(test)]
mod tests {
    use hirahira_garden::JAPANESE_GARDEN;

    use super::*;

    #[test]
    fn a_petal_is_taken_apart_into_points_and_handles() {
        let petal = taken_apart(Shape::Round.outline(), 0.5, 3);
        assert_eq!(petal.path, "M0 0C-36 -20 -32 -105 0 -100C32 -105 36 -20 0 0Z");
        assert_eq!(petal.arms, "M0 0L-36 -20M0 -100L-32 -105M0 -100L32 -105M0 0L36 -20");
        assert_eq!((petal.used, petal.knots), (3, vec![[0, 0], [0, -100]]));
        assert_eq!(petal.handles, [[-36, -20], [-32, -105], [32, -105], [36, -20]]);
        assert_eq!(petal.frame, [-44, -113, 88, 121]);
    }

    #[test]
    fn straight_stretches_have_no_handles() {
        let petal = taken_apart(Shape::Filament.outline(), 1.0, 1);
        assert_eq!((petal.path.as_str(), petal.arms.as_str()), ("M-50 0L50 0L50 -100L-50 -100L-50 0Z", ""));
        assert_eq!((curves(Shape::Filament.outline()), curves(Shape::Notched.outline())), (0, 4));
    }

    #[test]
    fn the_cherry_is_known_by_its_five_notched_petals() {
        let sakura = JAPANESE_GARDEN.seasons[0].flowers[4].rig;
        let petal = most_used(&sakura).unwrap();
        assert_eq!((petal.used, petal.knots.len()), (5, 4));
        assert!(shapes(&sakura).len() > 1);
    }

    #[test]
    fn every_blossom_has_an_outline() {
        for flower in JAPANESE_GARDEN.seasons.iter().flat_map(|season| season.flowers.iter()) {
            assert!(most_used(&flower.rig).is_some_and(|petal| petal.used > 0), "{}", flower.name);
        }
    }
}
