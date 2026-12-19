//! The shapes of the petals and of the centre parts: closed outlines of Bézier curves (ADR 0010).
//!
//! Each shape is star-shaped with respect to an inner point, the kernel: every ray leaving the
//! kernel crosses the outline only once. So the renderer tessellates it with rings towards the
//! kernel. Petal shapes have their base at (0, 0) and their tip towards (0, 1); centred ones sit in
//! a circle of radius 1 around the origin.

/// A point, in petal units: y goes up.
pub type Point = [f32; 2];

/// A stretch of the outline, from the point where the previous one ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    /// A straight segment up to the point.
    Line(Point),
    /// A cubic Bézier curve: two control points and the end.
    Cubic(Point, Point, Point),
}

impl Segment {
    /// The point where the stretch ends.
    #[must_use]
    pub const fn end(self) -> Point {
        match self {
            Self::Line(end) | Self::Cubic(_, _, end) => end,
        }
    }
}

/// The closed outline of a shape: it returns to the starting point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    /// The starting point.
    pub start: Point,
    /// The stretches, in order.
    pub segments: &'static [Segment],
    /// The kernel: an inner point from which the whole outline is visible.
    pub kernel: Point,
    /// The height of the base colour and that of the tip colour.
    pub gradient: (f32, f32),
    /// Into how many straight stretches each curve is broken.
    pub steps: u8,
}

/// The shapes of the petals and of the centre parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    /// The sakura petal, with the notch at the tip.
    Notched,
    /// A round petal, widest at the middle.
    Round,
    /// A ribbon petal, long and of almost even width up to the round tip.
    Ribbon,
    /// A short, fleshy petal, round with a barely hinted tip: the scales of a rosette.
    Scale,
    /// A floret of a cluster, almost an egg, centred.
    Floret,
    /// A circle of radius 1, centred.
    Dot,
    /// A thread from the base to the tip, 1 wide.
    Filament,
    /// A leaf: pointed at the base and at the tip, widest at the middle.
    Leaf,
    /// A small four-pointed star, centred, of radius 1.
    Star,
    /// A fan petal: narrow at the base, wide and round at the tip.
    Fan,
    /// A wide petal with a wavy edge in three lobes: peony, cabbage leaves.
    Ruffle,
    /// A wide petal with three teeth at the tip: the cosmos.
    Toothed,
    /// A bell seen from the side, attached at the base, with a flared mouth and five points.
    Bell,
    /// An urn seen from the side: a round belly and a narrow mouth with a tiny rim.
    Urn,
    /// An oval petal ending in a point: lotus, iris, daffodil.
    Pointed,
    /// A floret with four round lobes, centred: the hydrangea.
    Quatrefoil,
    /// A ruffled six-lobed floret, centred: the crape myrtle.
    Crinkle,
    /// A pea flower seen from the front: the keel between the wings at the base, the round
    /// standard, heart-shaped at its base, towards the tip. The wisteria.
    Pea,
}

impl Shape {
    /// All the shapes, in the order of their triangles in the GPU buffer.
    pub const ALL: [Self; 18] = [
        Self::Notched,
        Self::Round,
        Self::Ribbon,
        Self::Scale,
        Self::Floret,
        Self::Dot,
        Self::Filament,
        Self::Leaf,
        Self::Star,
        Self::Fan,
        Self::Ruffle,
        Self::Toothed,
        Self::Bell,
        Self::Urn,
        Self::Pointed,
        Self::Quatrefoil,
        Self::Crinkle,
        Self::Pea,
    ];

    /// The position of the shape in [`Shape::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The outline of the shape.
    #[must_use]
    pub const fn outline(self) -> &'static Outline {
        match self {
            Self::Notched => &NOTCHED,
            Self::Round => &ROUND,
            Self::Ribbon => &RIBBON,
            Self::Scale => &SCALE,
            Self::Floret => &FLORET,
            Self::Dot => &DOT,
            Self::Filament => &FILAMENT,
            Self::Leaf => &LEAF,
            Self::Star => &STAR,
            Self::Fan => &FAN,
            Self::Ruffle => &RUFFLE,
            Self::Toothed => &TOOTHED,
            Self::Bell => &BELL,
            Self::Urn => &URN,
            Self::Pointed => &POINTED,
            Self::Quatrefoil => &QUATREFOIL,
            Self::Crinkle => &CRINKLE,
            Self::Pea => &PEA,
        }
    }
}

/// A petal from the base at (0, 0) to the tip at (0, 1), with the kernel halfway.
const fn petal(segments: &'static [Segment], steps: u8) -> Outline {
    Outline { start: [0.0, 0.0], segments, kernel: [0.0, 0.5], gradient: (0.0, 1.0), steps }
}

/// A shape centred on the origin, of radius 1.
const fn centred(start: Point, segments: &'static [Segment], steps: u8) -> Outline {
    Outline { start, segments, kernel: [0.0, 0.0], gradient: (-1.0, 1.0), steps }
}

const NOTCHED: Outline = petal(
    &[
        Segment::Cubic([-0.22, 0.1], [-0.6, 0.5], [-0.52, 0.8]),
        Segment::Cubic([-0.46, 1.0], [-0.16, 1.04], [0.0, 0.86]),
        Segment::Cubic([0.16, 1.04], [0.46, 1.0], [0.52, 0.8]),
        Segment::Cubic([0.6, 0.5], [0.22, 0.1], [0.0, 0.0]),
    ],
    8,
);

const ROUND: Outline = petal(
    &[
        Segment::Cubic([-0.72, 0.2], [-0.64, 1.05], [0.0, 1.0]),
        Segment::Cubic([0.64, 1.05], [0.72, 0.2], [0.0, 0.0]),
    ],
    10,
);

const RIBBON: Outline = petal(
    &[
        Segment::Cubic([-0.36, 0.02], [-0.56, 0.3], [-0.5, 0.52]),
        Segment::Cubic([-0.44, 0.76], [-0.16, 0.92], [0.0, 1.0]),
        Segment::Cubic([0.16, 0.92], [0.44, 0.76], [0.5, 0.52]),
        Segment::Cubic([0.56, 0.3], [0.36, 0.02], [0.0, 0.0]),
    ],
    7,
);

const SCALE: Outline = Outline {
    gradient: (0.0, 1.05),
    ..petal(
        &[
            Segment::Cubic([-0.42, 0.04], [-0.6, 0.5], [-0.42, 0.78]),
            Segment::Cubic([-0.3, 0.96], [-0.1, 0.98], [0.0, 1.05]),
            Segment::Cubic([0.1, 0.98], [0.3, 0.96], [0.42, 0.78]),
            Segment::Cubic([0.6, 0.5], [0.42, 0.04], [0.0, 0.0]),
        ],
        6,
    )
};

const FLORET: Outline = Outline {
    start: [0.0, -0.45],
    segments: &[
        Segment::Cubic([-0.52, -0.45], [-0.56, 0.1], [-0.3, 0.42]),
        Segment::Cubic([-0.12, 0.62], [0.12, 0.62], [0.3, 0.42]),
        Segment::Cubic([0.56, 0.1], [0.52, -0.45], [0.0, -0.45]),
    ],
    kernel: [0.0, 0.05],
    gradient: (-0.45, 0.6),
    steps: 7,
};

/// The circle with four curves: the control point lies at 0.5523 of the radius.
const ARC: f32 = 0.552_284_8;
const DOT: Outline = centred(
    [0.0, -1.0],
    &[
        Segment::Cubic([ARC, -1.0], [1.0, -ARC], [1.0, 0.0]),
        Segment::Cubic([1.0, ARC], [ARC, 1.0], [0.0, 1.0]),
        Segment::Cubic([-ARC, 1.0], [-1.0, ARC], [-1.0, 0.0]),
        Segment::Cubic([-1.0, -ARC], [-ARC, -1.0], [0.0, -1.0]),
    ],
    4,
);

const FILAMENT: Outline = Outline {
    start: [-0.5, 0.0],
    segments: &[
        Segment::Line([0.5, 0.0]),
        Segment::Line([0.5, 1.0]),
        Segment::Line([-0.5, 1.0]),
        Segment::Line([-0.5, 0.0]),
    ],
    ..petal(&[], 1)
};

const LEAF: Outline = petal(
    &[
        Segment::Cubic([-0.3, 0.15], [-0.42, 0.55], [0.0, 1.0]),
        Segment::Cubic([0.42, 0.55], [0.3, 0.15], [0.0, 0.0]),
    ],
    7,
);

/// The small star: four points joined by curves that pass close to the centre.
const STAR: Outline = centred(
    [0.0, 1.0],
    &[
        Segment::Cubic([0.08, 0.2], [0.2, 0.08], [1.0, 0.0]),
        Segment::Cubic([0.2, -0.08], [0.08, -0.2], [0.0, -1.0]),
        Segment::Cubic([-0.08, -0.2], [-0.2, -0.08], [-1.0, 0.0]),
        Segment::Cubic([-0.2, 0.08], [-0.08, 0.2], [0.0, 1.0]),
    ],
    6,
);

const FAN: Outline = petal(
    &[
        Segment::Cubic([-0.18, 0.1], [-0.62, 0.55], [-0.5, 0.85]),
        Segment::Cubic([-0.4, 1.02], [0.4, 1.02], [0.5, 0.85]),
        Segment::Cubic([0.62, 0.55], [0.18, 0.1], [0.0, 0.0]),
    ],
    8,
);

const RUFFLE: Outline = petal(
    &[
        Segment::Cubic([-0.3, 0.08], [-0.62, 0.45], [-0.52, 0.78]),
        Segment::Cubic([-0.5, 0.98], [-0.26, 1.04], [-0.18, 0.9]),
        Segment::Cubic([-0.12, 1.06], [0.12, 1.06], [0.18, 0.9]),
        Segment::Cubic([0.26, 1.04], [0.5, 0.98], [0.52, 0.78]),
        Segment::Cubic([0.62, 0.45], [0.3, 0.08], [0.0, 0.0]),
    ],
    6,
);

const TOOTHED: Outline = Outline {
    kernel: [0.0, 0.45],
    ..petal(
        &[
            Segment::Cubic([-0.15, 0.1], [-0.55, 0.55], [-0.46, 0.88]),
            Segment::Line([-0.3, 0.98]),
            Segment::Line([-0.16, 0.9]),
            Segment::Line([0.0, 1.0]),
            Segment::Line([0.16, 0.9]),
            Segment::Line([0.3, 0.98]),
            Segment::Line([0.46, 0.88]),
            Segment::Cubic([0.55, 0.55], [0.15, 0.1], [0.0, 0.0]),
        ],
        7,
    )
};

const BELL: Outline = petal(
    &[
        Segment::Cubic([-0.2, 0.0], [-0.5, 0.2], [-0.48, 0.55]),
        Segment::Cubic([-0.47, 0.75], [-0.54, 0.88], [-0.62, 0.98]),
        Segment::Line([-0.4, 0.92]),
        Segment::Line([-0.2, 1.02]),
        Segment::Line([0.0, 0.94]),
        Segment::Line([0.2, 1.02]),
        Segment::Line([0.4, 0.92]),
        Segment::Line([0.62, 0.98]),
        Segment::Cubic([0.54, 0.88], [0.47, 0.75], [0.48, 0.55]),
        Segment::Cubic([0.5, 0.2], [0.2, 0.0], [0.0, 0.0]),
    ],
    6,
);

const URN: Outline = Outline {
    kernel: [0.0, 0.55],
    ..petal(
        &[
            Segment::Cubic([-0.25, 0.0], [-0.56, 0.25], [-0.5, 0.6]),
            Segment::Cubic([-0.46, 0.8], [-0.3, 0.88], [-0.22, 0.92]),
            Segment::Line([-0.25, 1.0]),
            Segment::Line([-0.1, 0.96]),
            Segment::Line([0.0, 1.02]),
            Segment::Line([0.1, 0.96]),
            Segment::Line([0.25, 1.0]),
            Segment::Line([0.22, 0.92]),
            Segment::Cubic([0.3, 0.88], [0.46, 0.8], [0.5, 0.6]),
            Segment::Cubic([0.56, 0.25], [0.25, 0.0], [0.0, 0.0]),
        ],
        6,
    )
};

const POINTED: Outline = petal(
    &[
        Segment::Cubic([-0.36, 0.06], [-0.62, 0.48], [-0.42, 0.76]),
        Segment::Cubic([-0.3, 0.9], [-0.1, 0.97], [0.0, 1.0]),
        Segment::Cubic([0.1, 0.97], [0.3, 0.9], [0.42, 0.76]),
        Segment::Cubic([0.62, 0.48], [0.36, 0.06], [0.0, 0.0]),
    ],
    7,
);

const QUATREFOIL: Outline = centred(
    [0.36, 0.36],
    &[
        Segment::Cubic([1.2, 1.0], [1.2, -1.0], [0.36, -0.36]),
        Segment::Cubic([1.0, -1.2], [-1.0, -1.2], [-0.36, -0.36]),
        Segment::Cubic([-1.2, -1.0], [-1.2, 1.0], [-0.36, 0.36]),
        Segment::Cubic([-1.0, 1.2], [1.0, 1.2], [0.36, 0.36]),
    ],
    7,
);

const CRINKLE: Outline = centred(
    [-0.36, 0.624],
    &[
        Segment::Cubic([-0.325, 1.134], [0.325, 1.134], [0.36, 0.624]),
        Segment::Cubic([0.82, 0.849], [1.145, 0.285], [0.72, 0.0]),
        Segment::Cubic([1.145, -0.285], [0.82, -0.849], [0.36, -0.624]),
        Segment::Cubic([0.325, -1.134], [-0.325, -1.134], [-0.36, -0.624]),
        Segment::Cubic([-0.82, -0.849], [-1.145, -0.285], [-0.72, 0.0]),
        Segment::Cubic([-1.145, 0.285], [-0.82, 0.849], [-0.36, 0.624]),
    ],
    5,
);

/// The keel and the wings narrow to the base; the waist marks the heart-shaped base of the
/// standard, which ends in a slight point. The kernel sits just above the waist, so that it sees
/// both lobes.
const PEA: Outline = Outline {
    kernel: [0.0, 0.52],
    ..petal(
        &[
            Segment::Cubic([-0.12, 0.0], [-0.3, 0.14], [-0.3, 0.34]),
            Segment::Cubic([-0.3, 0.43], [-0.25, 0.48], [-0.18, 0.5]),
            Segment::Cubic([-0.44, 0.5], [-0.58, 0.94], [-0.26, 0.99]),
            Segment::Cubic([-0.13, 1.01], [-0.05, 1.0], [0.0, 1.04]),
            Segment::Cubic([0.05, 1.0], [0.13, 1.01], [0.26, 0.99]),
            Segment::Cubic([0.58, 0.94], [0.44, 0.5], [0.18, 0.5]),
            Segment::Cubic([0.25, 0.48], [0.3, 0.43], [0.3, 0.34]),
            Segment::Cubic([0.3, 0.14], [0.12, 0.0], [0.0, 0.0]),
        ],
        7,
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The outline roughly broken up: the ends of the stretches and the points along the curves.
    fn samples(outline: &Outline) -> Vec<Point> {
        let mut points = Vec::new();
        let mut pen = outline.start;
        for segment in outline.segments {
            if let Segment::Cubic(first, second, end) = *segment {
                for step in 1..8_u8 {
                    let t = f32::from(step) / 8.0;
                    let u = 1.0 - t;
                    let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    let point = |axis: usize| {
                        weights[0] * pen[axis]
                            + weights[1] * first[axis]
                            + weights[2] * second[axis]
                            + weights[3] * end[axis]
                    };
                    points.push([point(0), point(1)]);
                }
            }
            points.push(segment.end());
            pen = segment.end();
        }
        points
    }

    #[test]
    fn every_outline_closes_where_it_starts_and_is_seen_whole_from_its_kernel() {
        for (index, shape) in Shape::ALL.iter().enumerate() {
            assert_eq!(shape.index(), index);
            let outline = shape.outline();
            assert_eq!(
                outline.segments.last().map(|segment| segment.end()),
                Some(outline.start),
                "{shape:?}"
            );
            let points = samples(outline);
            let kernel = outline.kernel;
            let turns: Vec<f32> = points
                .iter()
                .zip(points.iter().cycle().skip(1))
                .map(|(a, b)| {
                    (a[0] - kernel[0]) * (b[1] - kernel[1]) - (a[1] - kernel[1]) * (b[0] - kernel[0])
                })
                .collect();
            let positive = turns.iter().filter(|turn| **turn > 0.0).count();
            let negative = turns.iter().filter(|turn| **turn < 0.0).count();
            assert!(positive == 0 || negative == 0, "{shape:?}: the outline always turns the same way");
            assert_eq!(positive + negative, turns.len(), "{shape:?}: no stretch points at the kernel");
        }
    }

    #[test]
    fn petal_outlines_start_at_the_base_and_centred_ones_around_the_origin() {
        let petal = petal(&[], 3);
        assert_eq!(
            (petal.start, petal.kernel, petal.gradient, petal.steps),
            ([0.0, 0.0], [0.0, 0.5], (0.0, 1.0), 3)
        );
        let centred = centred([1.0, 0.0], &[], 2);
        assert_eq!((centred.start, centred.kernel, centred.gradient), ([1.0, 0.0], [0.0, 0.0], (-1.0, 1.0)));
    }

    #[test]
    fn petals_grow_from_their_base_and_centred_shapes_sit_on_the_origin() {
        for shape in Shape::ALL {
            let outline = shape.outline();
            let centred = outline.kernel == [0.0, 0.0];
            let reach = samples(outline).iter().map(|point| point[0].hypot(point[1])).fold(0.0, f32::max);
            assert!(reach <= 1.2, "{shape:?} fits in its circle: {reach}");
            if !centred && shape != Shape::Floret {
                assert!(outline.start[1] <= 0.0 && outline.gradient.0 <= 0.0, "{shape:?} starts at the base");
            }
        }
    }
}
