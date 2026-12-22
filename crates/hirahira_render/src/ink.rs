//! The hand-drawn marks of the frame: digits, cords, knot and divider (ADR 0016).
//!
//! They are brush strokes with the same pipeline and the same brush-stroke texture as the petals (ADR
//! 0010): two shapes tessellated at start-up, a drop that tapers and a piece of cord, placed on the
//! screen from one point to another with the desired thickness.

use crate::frame::Petal;
use crate::layout::Layout;
use crate::tessellate::{Outline, Polygon, Segment, polygon};

/// The shape of a stroke.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stroke {
    /// The brush stroke: a round, full start, a slightly thinner body, a sharp exit.
    Brush,
    /// A piece of cord: of even width, with round ends, so that the pieces join up.
    Cord,
}

impl Stroke {
    /// All the shapes, in the order of their triangles in the GPU buffer.
    pub const ALL: [Self; 2] = [Self::Brush, Self::Cord];

    /// The position of the shape in [`Stroke::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The outline of the shape, ready to tessellate: 1 wide at its widest point, 1 long from the
    /// start at (0, 0) to the end at (0, 1).
    #[must_use]
    pub fn polygon(self) -> Polygon {
        match self {
            Self::Brush => polygon(&BRUSH),
            Self::Cord => polygon(&CORD),
        }
    }
}

/// A stroke on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// The shape.
    pub stroke: Stroke,
    /// Where it starts, in pixels.
    pub from: [f32; 2],
    /// Where it ends, in pixels.
    pub to: [f32; 2],
    /// The thickness at the widest point, in pixels.
    pub width: f32,
    /// The colour of the start and of the rim, in sRGB from 0 to 1.
    pub dark: [f32; 3],
    /// The colour of the body.
    pub body: [f32; 3],
    /// The opacity.
    pub opacity: f32,
    /// How much the brush strokes show, from 0 to 1.
    pub grain: f32,
    /// How much the rim darkens, from 0 to 1.
    pub rim: f32,
    /// The seed of the brush strokes.
    pub seed: f32,
}

impl Mark {
    /// The petal to draw. The blossom's units are pixels with the origin in the top-left corner of
    /// the window and y pointing up: the whole stroke lies below and to the right of the origin,
    /// where the petal shader adds neither light nor shine.
    #[must_use]
    pub fn petal(&self, layout: &Layout) -> Petal {
        let window = layout.window;
        let along = [self.to[0] - self.from[0], self.from[1] - self.to[1]];
        let length = along[0].hypot(along[1]).max(f32::EPSILON);
        let across = [along[1] / length * self.width, -along[0] / length * self.width];
        let colour = |rgb: [f32; 3], extra: f32| [rgb[0], rgb[1], rgb[2], extra];
        Petal {
            x_axis: across,
            y_axis: along,
            origin: [self.from[0], -self.from[1]],
            centre: [-1.0, 1.0],
            radius: [2.0 / window.width, 2.0 / window.height],
            base: colour(self.dark, self.opacity),
            middle: colour(self.body, self.grain),
            tip: colour(self.body, self.rim),
            light: [0.0; 3],
            brush: [self.seed, 0.5 * self.seed],
            shine: NO_SHINE,
        }
    }
}

/// Where the shine band sits: far from every stroke.
const NO_SHINE: f32 = -10.0;

/// The brush drop: the round start, the body just a little narrower, the exit that sharpens in the
/// last third without becoming a needle, slightly crooked like the hand.
const BRUSH: Outline = Outline {
    start: [0.0, 0.0],
    segments: &[
        Segment::Cubic([0.3, 0.0], [0.5, 0.04], [0.5, 0.12]),
        Segment::Cubic([0.5, 0.24], [0.42, 0.34], [0.42, 0.5]),
        Segment::Cubic([0.42, 0.7], [0.3, 0.88], [0.1, 1.0]),
        Segment::Line([-0.12, 0.97]),
        Segment::Cubic([-0.3, 0.86], [-0.4, 0.7], [-0.41, 0.5]),
        Segment::Cubic([-0.42, 0.34], [-0.5, 0.24], [-0.5, 0.12]),
        Segment::Cubic([-0.5, 0.04], [-0.3, 0.0], [0.0, 0.0]),
    ],
    kernel: [0.0, 0.4],
    gradient: (0.0, 1.0),
    steps: 8,
};

/// The piece of cord: a capsule 1 wide, with round ends in the first and in the last
/// quarter.
const CORD: Outline = Outline {
    start: [-0.5, 0.25],
    segments: &[
        Segment::Cubic([-0.5, 0.11], [-0.28, 0.0], [0.0, 0.0]),
        Segment::Cubic([0.28, 0.0], [0.5, 0.11], [0.5, 0.25]),
        Segment::Line([0.5, 0.75]),
        Segment::Cubic([0.5, 0.89], [0.28, 1.0], [0.0, 1.0]),
        Segment::Cubic([-0.28, 1.0], [-0.5, 0.89], [-0.5, 0.75]),
    ],
    kernel: [0.0, 0.5],
    gradient: (0.0, 1.0),
    steps: 6,
};

/// A cord along a curve: pieces that overlap halfway through their round ends, so the thread
/// stays continuous. `curve` goes from 0 to 1; `pieces` is how many pieces. Every point of the
/// curve is reached once, as the pieces come, without gathering them first.
pub fn cord(
    curve: impl Fn(f32) -> [f32; 2],
    pieces: u16,
    width: f32,
    colour: [f32; 3],
) -> impl Iterator<Item = Mark> {
    let pieces = pieces.max(1);
    let point = move |step: u16| curve(f32::from(step) / f32::from(pieces));
    (1..=pieces).scan(point(0), move |from, step| {
        let to = point(step);
        let from = core::mem::replace(from, to);
        // The round ends take up a quarter on each side: the piece is twice as long as the step.
        let half = [(to[0] - from[0]) / 2.0, (to[1] - from[1]) / 2.0];
        Some(Mark {
            stroke: Stroke::Cord,
            from: [from[0] - half[0], from[1] - half[1]],
            to: [to[0] + half[0], to[1] + half[1]],
            width,
            dark: colour,
            body: colour,
            opacity: 1.0,
            grain: CORD_GRAIN,
            rim: 0.0,
            seed: 0.0,
        })
    })
}

/// How much the weave of the cord shows.
const CORD_GRAIN: f32 = 0.35;

/// The point of a quadratic Bézier curve.
#[must_use]
pub fn quadratic(start: [f32; 2], control: [f32; 2], end: [f32; 2], t: f32) -> [f32; 2] {
    let u = 1.0 - t;
    let mix = |axis: usize| u * u * start[axis] + 2.0 * u * t * control[axis] + t * t * end[axis];
    [mix(0), mix(1)]
}

#[cfg(test)]
mod tests;
