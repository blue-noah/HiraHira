//! A flower as data: a rig, that is whorls of petals around a centre (ADR 0010).
//!
//! A rig contains no code: shapes, number and arrangement of the petals, colours. The renderer
//! expands it into the petals to draw, each with its pose, and tessellates and colours them itself.
//!
//! The units are the flower's: a petal of length 1 reaches the edge of the flower; y goes up.
//! The angles of the whorls turn clockwise from twelve o'clock, like petals on a clock face.

use crate::shape::{Point, Shape};

/// A colour in sRGB with 8 bits per channel.
pub type Rgb = [u8; 3];

/// The three colours of a gradient: the base, the body at a little under halfway, the tip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// The colour of the base, the darkest: it also darkens the edge.
    pub base: Rgb,
    /// The colour of the body: the colour seen from afar.
    pub middle: Rgb,
    /// The colour of the tip, the lightest.
    pub tip: Rgb,
}

impl Palette {
    /// An almost uniform colour that lightens slightly towards the tip.
    #[must_use]
    pub const fn plain(colour: Rgb, lighter: Rgb) -> Self {
        Self { base: colour, middle: colour, tip: lighter }
    }
}

/// How a whorl is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// With the flower's colours, the brush strokes and the watercolour edge: these are the petals
    /// the wind carries away.
    Petal,
    /// Like a petal, but with its own colours: leaves, sepals, berries.
    Painted(Palette),
    /// With its own smooth colours: stamens, pistils, centre discs. They stay in the centre and fade
    /// while the wind peels the flower.
    Plain(Palette),
}

impl Fill {
    /// The wind carries it away like a petal.
    #[must_use]
    pub const fn is_petal(self) -> bool {
        !matches!(self, Self::Plain(_))
    }
}

/// A whorl: equal petals, at the same distance from its centre, spread around a circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whorl {
    /// The shape of the petals.
    pub shape: Shape,
    /// The centre of the whorl, from the centre of the flower: almost always the centre itself;
    /// elsewhere for the little bells of a branch, the berries of a cluster, the leaves of a stem.
    pub at: Point,
    /// How many petals.
    pub count: u8,
    /// How far the whorl is turned, in fractions of the step between two petals.
    pub offset: f32,
    /// Where the base of the petals is, from the centre of the whorl.
    pub distance: f32,
    /// The length of the petals.
    pub length: f32,
    /// The width of the petals, as a fraction of the length.
    pub width: f32,
    /// The colour.
    pub fill: Fill,
}

impl Whorl {
    /// Petals with the flower's colours, attached to the centre: they move with `distance` and `at`.
    #[must_use]
    pub const fn petals(shape: Shape, count: u8, offset: f32, length: f32, width: f32) -> Self {
        Self { shape, at: [0.0, 0.0], count, offset, distance: 0.0, length, width, fill: Fill::Petal }
    }

    /// A part of the centre with its own smooth colours.
    #[must_use]
    pub const fn centre(
        shape: Shape,
        count: u8,
        distance: f32,
        length: f32,
        width: f32,
        palette: Palette,
    ) -> Self {
        Self {
            shape,
            at: [0.0, 0.0],
            count,
            offset: 0.0,
            distance,
            length,
            width,
            fill: Fill::Plain(palette),
        }
    }

    /// A single element, with its base at `at`, turned by `turn` turns clockwise from twelve
    /// o'clock.
    #[must_use]
    pub const fn single(shape: Shape, at: Point, turn: f32, length: f32, width: f32, fill: Fill) -> Self {
        Self { shape, at, count: 1, offset: turn, distance: 0.0, length, width, fill }
    }
}

/// A flower: the whorls, from the furthest, drawn first, to the nearest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig {
    /// The colours of the petals.
    pub palette: Palette,
    /// The whorls, in the order they are drawn.
    pub whorls: &'static [Whorl],
}

impl Rig {
    /// The most elements a rig can have.
    pub const MAX_ELEMENTS: usize = 48;

    /// How many elements the rig has, across all whorls.
    #[must_use]
    pub fn elements(&self) -> usize {
        self.whorls.iter().map(|whorl| usize::from(whorl.count)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shorthands_build_whorls_and_palettes() {
        let petals = Whorl::petals(Shape::Round, 7, 0.3, 0.72, 0.82);
        assert_eq!((petals.at, petals.distance, petals.fill), ([0.0, 0.0], 0.0, Fill::Petal));
        let pollen = Palette::plain([1, 2, 3], [4, 5, 6]);
        assert_eq!(pollen, Palette { base: [1, 2, 3], middle: [1, 2, 3], tip: [4, 5, 6] });
        let dots = Whorl::centre(Shape::Dot, 8, 0.12, 0.055, 1.0, pollen);
        assert_eq!((dots.offset, dots.distance, dots.fill), (0.0, 0.12, Fill::Plain(pollen)));
        let leaf = Whorl::single(Shape::Leaf, [0.3, -0.1], 0.25, 0.5, 0.6, Fill::Painted(pollen));
        assert_eq!((leaf.at, leaf.count, leaf.offset, leaf.distance), ([0.3, -0.1], 1, 0.25, 0.0));
        let rig = Rig { palette: pollen, whorls: &[] };
        assert_eq!(rig.elements(), 0);
    }
}
