//! How a rig is drawn (ADR 0010): from the catalogue data to the petals, each in its own pose.
//!
//! The flowers, with their shapes and colours, live in the catalogue (`hirahira_garden`, ADR 0012).
//! Here are the rest of the scene's images, rigs as well: stems, buds with frost, little stars and
//! flying petals; and the landing ghost, which is the outline of its flower's rig.
//!
//! The units are the flower's: a petal of length 1 reaches the edge of the flower; y goes up.
//! The angles of the whorls turn clockwise from twelve o'clock, like the petals on the dial.

use core::f32::consts::{PI, TAU};

use hirahira_game::{Bloom, Image, Tint};
pub use hirahira_garden::Shape;
use hirahira_garden::{Blossom, Fill, Palette, Point, Rig, Season, Whorl};

use crate::blend::between;
use crate::tessellate::{Polygon, flatten, polygon};

/// How an image of the scene is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// The petals of a rig, with these colours in place of its own: flying petals take those of
    /// the flower they come from.
    Rig(&'static Rig, Palette),
    /// The flat silhouette of a catalogue flower.
    Silhouette(Blossom),
}

/// The rig a catalogue flower is drawn with. The game always uses [`catalogue`]; a tool can give
/// its own, like the `amiga` example for the Amiga's small flowers.
pub type Rigs = fn(Blossom) -> &'static Rig;

/// The flower's rig in the catalogue.
#[must_use]
pub const fn catalogue(blossom: Blossom) -> &'static Rig {
    &blossom.flower().rig
}

/// How the image is drawn in the season shown: a place becomes its flower of the season, with the
/// rig that `rigs` gives it.
#[must_use]
pub fn look(image: Image, season: Season, rigs: Rigs) -> Look {
    let plain = |rig: &'static Rig| Look::Rig(rig, rig.palette);
    let flower = |variety| Blossom::new(season, variety);
    match image {
        Image::Blossom(variety) => plain(rigs(flower(variety))),
        Image::Ghost(variety) => Look::Silhouette(flower(variety)),
        Image::Bridge => plain(&BRIDGE),
        Image::Frost => plain(&FROST),
        Image::Rare => plain(&RARE),
        Image::Sparkle => plain(&SPARKLE),
        Image::Petal(shape, tint) => {
            let palette = match tint {
                Tint::Blossom(variety) => rigs(flower(variety)).palette,
                Tint::Frost => FROST.palette,
                Tint::Rare => RARE.palette,
            };
            Look::Rig(petal(shape), palette)
        }
    }
}

/// The rig of a flying petal, with one of the three shapes.
pub(crate) fn petal(shape: u8) -> &'static Rig {
    &PETALS[usize::from(shape).min(PETALS.len() - 1)]
}

/// A tessellated form in the GPU buffer: a petal's shape or a flower's silhouette.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    /// The shape of a petal.
    Shape(Shape),
    /// The silhouette of a catalogue flower.
    Silhouette(Blossom),
}

impl Form {
    /// All the forms, in the order of their triangles in the buffer: first the petals, then the
    /// silhouettes.
    pub fn all() -> impl Iterator<Item = Self> {
        Shape::ALL.into_iter().map(Self::Shape).chain(Blossom::all().map(Self::Silhouette))
    }

    /// The form's position in [`Form::all`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Shape(shape) => shape.index(),
            Self::Silhouette(blossom) => Shape::ALL.len() + blossom.index(),
        }
    }

    /// The form's outline, ready to tessellate: a flower's silhouette is that of the rig that
    /// `rigs` gives it.
    #[must_use]
    pub fn polygon(self, rigs: Rigs) -> Polygon {
        match self {
            Self::Shape(shape) => polygon(shape.outline()),
            Self::Silhouette(blossom) => silhouette(rigs(blossom)),
        }
    }
}

/// In how many directions a flower's silhouette is measured.
const RAYS: u16 = 120;
/// Where no element covers a direction, the silhouette still stays around the centre.
const SILHOUETTE_CORE: f32 = 0.05;
/// The silhouette has a single colour: the gradient starts and ends below it.
const FLAT: (f32, f32) = (-3.0, -2.0);

/// The silhouette of the open, still flower: in every direction from the centre, the farthest
/// point one of its elements covers. It is star-shaped around the centre, so it tessellates like a
/// petal.
#[must_use]
pub fn silhouette(rig: &'static Rig) -> Polygon {
    let outlines: Vec<Vec<Point>> = petals(rig, Bloom::OPEN)
        .map(|placed| {
            let points = flatten(placed.shape.outline());
            points.into_iter().map(|point| placed.transform.apply(point)).collect()
        })
        .collect();
    let points = (0..RAYS)
        .map(|ray| {
            let angle = f32::from(ray) / f32::from(RAYS) * TAU;
            let direction = [angle.sin(), angle.cos()];
            let reach = outlines
                .iter()
                .flat_map(|outline| outline.iter().zip(outline.iter().cycle().skip(1)))
                .filter_map(|(from, to)| crossing(direction, *from, *to))
                .fold(SILHOUETTE_CORE, f32::max);
            [direction[0] * reach, direction[1] * reach]
        })
        .collect();
    Polygon { points, kernel: [0.0, 0.0], gradient: FLAT }
}

/// Where the ray from the centre in the direction `direction` crosses the segment: the distance
/// from the centre, if it crosses it.
fn crossing(direction: Point, from: Point, to: Point) -> Option<f32> {
    let cross = |a: Point, b: Point| a[0] * b[1] - a[1] * b[0];
    let side = [to[0] - from[0], to[1] - from[1]];
    let turn = cross(direction, side);
    if turn.abs() < f32::EPSILON {
        return None;
    }
    let distance = cross(from, side) / turn;
    let along = cross(from, direction) / turn;
    (distance >= 0.0 && (0.0..=1.0).contains(&along)).then_some(distance)
}

/// An affine transformation of the plane: `[x, y]` goes to `[a x + c y + e, b x + d y + f]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    /// Where the vector (1, 0) goes.
    pub x_axis: [f32; 2],
    /// Where the vector (0, 1) goes.
    pub y_axis: [f32; 2],
    /// Where the origin goes.
    pub origin: [f32; 2],
}

impl Affine {
    /// The transformation that leaves everything as it is.
    pub const IDENTITY: Self = Self { x_axis: [1.0, 0.0], y_axis: [0.0, 1.0], origin: [0.0, 0.0] };

    /// The translation by (x, y).
    #[must_use]
    pub const fn translation(x: f32, y: f32) -> Self {
        Self { origin: [x, y], ..Self::IDENTITY }
    }

    /// The scaling by `x` horizontally and by `y` vertically.
    #[must_use]
    pub const fn scale(x: f32, y: f32) -> Self {
        Self { x_axis: [x, 0.0], y_axis: [0.0, y], origin: [0.0, 0.0] }
    }

    /// The rotation by `angle` radians anticlockwise.
    #[must_use]
    pub fn rotation(angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        Self { x_axis: [cos, sin], y_axis: [-sin, cos], origin: [0.0, 0.0] }
    }

    /// First `inner`, then this transformation.
    #[must_use]
    pub fn then(self, inner: Self) -> Self {
        Self {
            x_axis: self.vector(inner.x_axis),
            y_axis: self.vector(inner.y_axis),
            origin: self.apply(inner.origin),
        }
    }

    /// Where the point goes.
    #[must_use]
    pub fn apply(self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [dx, dy] = self.vector([x, y]);
        [dx + self.origin[0], dy + self.origin[1]]
    }

    fn vector(self, [x, y]: [f32; 2]) -> [f32; 2] {
        [self.x_axis[0] * x + self.y_axis[0] * y, self.x_axis[1] * x + self.y_axis[1] * y]
    }
}

/// A petal's departure from its rest position, in flower units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PetalPose {
    /// The offset.
    pub offset: [f32; 2],
    /// The rotation around the flower's centre, in radians clockwise.
    pub turn: f32,
    /// At what part of its distance from the centre the petal's base lies.
    pub reach: f32,
    /// The petal's scaling in its own units: a negative width flips it.
    pub scale: [f32; 2],
    /// The opacity, from 0 to 1.
    pub opacity: f32,
}

impl PetalPose {
    /// The petal at rest.
    pub const REST: Self =
        Self { offset: [0.0, 0.0], turn: 0.0, reach: 1.0, scale: [1.0, 1.0], opacity: 1.0 };

    /// The flower's petal `seed`, which the wind detaches at turn `rank`: open, quivering and
    /// stripped as `bloom` says.
    #[must_use]
    pub fn of(bloom: Bloom, rank: f32, seed: u16) -> Self {
        let open = bloom.open.clamp(0.0, 1.0);
        let index = f32::from(seed);
        let (quiver, stretch) = bloom.flutter.map_or((0.0, 1.0), |phase| {
            (
                QUIVER * (phase * 3.1 + index * 1.93).sin(),
                1.0 + QUIVER_STRETCH * (phase * 2.3 + index * 2.7).sin(),
            )
        });
        let flight = Self::peeled(bloom.peel, rank, seed);
        Self {
            turn: flight.turn + quiver,
            reach: between(CUP_REACH, open),
            scale: [flight.scale[0] * between(CUP_WIDTH, open), between(CUP_LENGTH, open) * stretch],
            ..flight
        }
    }

    /// A part of the centre: it shrinks with the petals when the flower closes and fades while the
    /// wind strips it.
    #[must_use]
    pub fn centre(bloom: Bloom) -> Self {
        let size = between(CUP_CENTRE, bloom.open.clamp(0.0, 1.0));
        let opacity = (1.0 - bloom.peel / CENTRE_FADE).clamp(0.0, 1.0);
        Self { reach: size, scale: [size, size], opacity, ..Self::REST }
    }

    /// The petal the wind carries away: it detaches when `peel` passes its turn (`rank`, from 0 for
    /// the rightmost to 1), then flies to the right in a spiral, flips over and fades.
    #[must_use]
    pub fn peeled(peel: f32, rank: f32, seed: u16) -> Self {
        let flight = ((peel - Bloom::DETACHED * rank) / (1.0 - Bloom::DETACHED)).clamp(0.0, 1.0);
        if flight <= 0.0 {
            return Self::REST;
        }
        let random = hash(seed);
        Self {
            offset: [
                flight * (2.4 + 1.2 * random),
                (flight * PI).sin() * (0.3 + 0.6 * random) - 0.5 * flight * flight,
            ],
            turn: flight * (160.0 + 260.0 * random).to_radians(),
            reach: 1.0,
            scale: [(flight * (5.0 + 5.0 * random)).cos(), 1.0],
            opacity: 1.0 - flight * flight,
        }
    }
}

/// The centre disappears when the stripping reaches this part.
const CENTRE_FADE: f32 = 1.0 / 1.8;
/// From closed to open, as in the approved proposal: the petals' distance from the centre, their
/// width and length, the size of the centre.
const CUP_REACH: (f32, f32) = (0.7, 1.0);
const CUP_WIDTH: (f32, f32) = (0.75, 1.0);
const CUP_LENGTH: (f32, f32) = (0.45, 1.0);
const CUP_CENTRE: (f32, f32) = (0.6, 1.0);
/// The quiver: how much each petal turns, in radians, and how much it stretches.
const QUIVER: f32 = 0.045;
const QUIVER_STRETCH: f32 = 0.03;

/// A petal ready to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// The shape.
    pub shape: Shape,
    /// From the petal's units to the flower's.
    pub transform: Affine,
    /// The colour.
    pub fill: Fill,
    /// The opacity, from 0 to 1.
    pub opacity: f32,
    /// A different number for each petal of the flower, to vary the brush strokes.
    pub seed: u16,
}

/// The flower's petals, in the order to draw them, each in the pose `bloom` gives it.
pub fn petals(rig: &'static Rig, bloom: Bloom) -> impl Iterator<Item = Placed> {
    // Until the wind peels the flower every petal is at rest whatever its turn: the turns, which
    // cost a sine for every element and a count for every petal, are worked out only then.
    let ranks = (bloom.peel > 0.0).then(|| ranks(rig));
    elements(rig).enumerate().map(move |(seed, (whorl, angle))| {
        let seed = u16::try_from(seed).unwrap_or(u16::MAX);
        let pose = if whorl.fill.is_petal() {
            PetalPose::of(bloom, ranks.map_or(0.0, |ranks| ranks.rank(seed)), seed)
        } else {
            PetalPose::centre(bloom)
        };
        let transform = Affine::translation(pose.offset[0], pose.offset[1])
            .then(Affine::translation(whorl.at[0] * pose.reach, whorl.at[1] * pose.reach))
            .then(Affine::rotation(-(angle + pose.turn)))
            .then(Affine::translation(0.0, whorl.distance * pose.reach))
            .then(Affine::scale(whorl.width * whorl.length * pose.scale[0], whorl.length * pose.scale[1]));
        Placed { shape: whorl.shape, transform, fill: whorl.fill, opacity: pose.opacity, seed }
    })
}

/// Every element of the flower with its whorl and its angle, clockwise from twelve o'clock.
fn elements(rig: &'static Rig) -> impl Iterator<Item = (&'static Whorl, f32)> + Clone {
    rig.whorls.iter().flat_map(|whorl| {
        (0..whorl.count)
            .map(move |index| (whorl, (f32::from(index) + whorl.offset) / f32::from(whorl.count) * TAU))
    })
}

/// In what order the wind detaches the petals: the rightmost first.
fn ranks(rig: &'static Rig) -> Ranks {
    let mut keys = [f32::MIN; MAX_ELEMENTS];
    let (mut petals, mut elements_count) = (0, 0);
    for (key, (whorl, angle)) in keys.iter_mut().zip(elements(rig)) {
        elements_count += 1;
        if whorl.fill.is_petal() {
            // A whorl attached to the centre counts as if it reached the edge.
            let reach = if whorl.distance > 0.0 { whorl.distance } else { 1.0 };
            *key = whorl.at[0] + angle.sin() * reach;
            petals += 1;
        }
    }
    Ranks { keys, petals, elements: elements_count }
}

/// The most elements a flower can have.
const MAX_ELEMENTS: usize = Rig::MAX_ELEMENTS;

/// The petals' turns in the stripping.
#[derive(Clone, Copy, Debug)]
struct Ranks {
    keys: [f32; MAX_ELEMENTS],
    petals: u16,
    /// How many of the keys belong to an element: the others stay at the bottom and never come
    /// before a petal.
    elements: usize,
}

impl Ranks {
    /// The petal's turn, from 0 for the rightmost to 1 for the leftmost.
    fn rank(&self, seed: u16) -> f32 {
        let index = usize::from(seed).min(MAX_ELEMENTS - 1);
        let key = self.keys[index];
        let before = self.keys[..self.elements]
            .iter()
            .enumerate()
            .filter(|(other, value)| value.total_cmp(&key).then_with(|| index.cmp(other)).is_gt())
            .count();
        let before = u16::try_from(before).unwrap_or(u16::MAX);
        f32::from(before) / f32::from(self.petals.saturating_sub(1).max(1))
    }
}

/// A number between 0 and 1 that looks random, always the same for the same seed.
#[must_use]
pub fn hash(seed: u16) -> f32 {
    let mut value = u32::from(seed).wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    value ^= value >> 15;
    value = value.wrapping_mul(0x2C1B_3C6D);
    value ^= value >> 12;
    f32::from(u16::try_from(value >> 16).unwrap_or(u16::MAX)) / 65536.0
}

/// The stem between two equal neighbouring flowers: a green thread from one centre to the other,
/// under the flowers, with two leaves sprouting in the middle, one up and one down.
const BRIDGE: Rig = Rig {
    palette: Palette { base: [46, 106, 40], middle: [92, 164, 68], tip: [164, 212, 116] },
    whorls: &[
        Whorl {
            offset: 0.5,
            ..Whorl::centre(Shape::Filament, 2, 0.0, 1.15, 0.17, Palette::plain([70, 128, 52], [88, 148, 62]))
        },
        Whorl::single(Shape::Leaf, [-0.12, 0.06], 0.1, 0.78, 0.9, Fill::Petal),
        Whorl::single(Shape::Leaf, [0.12, -0.06], 0.4, 0.72, 0.9, Fill::Petal),
    ],
};

/// A closed bud covered in frost, seen from the side: a ball of ice, grey at the base and white
/// with frost at the top, with the closed petals in front and a few crystals. The wind strips it
/// like a flower.
const FROST: Rig = Rig {
    palette: Palette { base: [78, 98, 114], middle: [140, 162, 178], tip: [232, 240, 247] },
    whorls: &[
        Whorl::single(Shape::Dot, [0.0, 0.0], 0.0, 0.86, 1.0, Fill::Petal),
        Whorl::single(Shape::Scale, [-0.2, -0.78], -0.09, 1.2, 0.72, Fill::Petal),
        Whorl::single(Shape::Scale, [0.2, -0.78], 0.09, 1.2, 0.72, Fill::Petal),
        Whorl::single(Shape::Scale, [0.0, -0.84], 0.0, 1.36, 0.7, Fill::Petal),
        Whorl::single(Shape::Star, [-0.4, 0.4], 0.0, 0.17, 1.0, Fill::Plain(CRYSTAL)),
        Whorl::single(Shape::Star, [0.36, 0.12], 0.0, 0.12, 1.0, Fill::Plain(CRYSTAL)),
        Whorl::single(Shape::Star, [0.06, 0.62], 0.0, 0.1, 1.0, Fill::Plain(CRYSTAL)),
        Whorl::single(Shape::Star, [-0.14, -0.28], 0.0, 0.08, 1.0, Fill::Plain(CRYSTAL)),
    ],
};

const CRYSTAL: Palette = Palette::plain([246, 250, 255], [255, 255, 255]);

/// A rare blossom: its petals have the colours of the kinds that mixed, one after the other, as no
/// flower of the seasons has, around a golden heart with grains of pollen.
const RARE: Rig = Rig {
    palette: POLLEN,
    whorls: &[
        Whorl { fill: Fill::Painted(ROSE), ..Whorl::petals(Shape::Pointed, 2, 0.0, 1.0, 0.72) },
        Whorl { fill: Fill::Painted(SKY), ..Whorl::petals(Shape::Pointed, 2, 0.25, 1.0, 0.72) },
        Whorl { fill: Fill::Painted(SUN), ..Whorl::petals(Shape::Pointed, 2, 0.5, 1.0, 0.72) },
        Whorl { fill: Fill::Painted(LILAC), ..Whorl::petals(Shape::Pointed, 2, 0.75, 1.0, 0.72) },
        Whorl::centre(Shape::Star, 8, 0.36, 0.13, 1.0, CRYSTAL),
        Whorl::single(Shape::Dot, [0.0, 0.0], 0.0, 0.27, 1.0, Fill::Plain(POLLEN)),
        Whorl::single(Shape::Star, [0.0, 0.0], 0.0, 0.2, 1.0, Fill::Plain(CRYSTAL)),
    ],
};

/// The gold of the pollen, and the colours of the petals of a rare blossom.
const POLLEN: Palette = Palette { base: [214, 138, 20], middle: [250, 196, 52], tip: [255, 238, 150] };
const ROSE: Palette = Palette { base: [200, 40, 104], middle: [246, 108, 158], tip: [255, 214, 228] };
const SKY: Palette = Palette { base: [28, 112, 190], middle: [84, 182, 240], tip: [212, 242, 255] };
const SUN: Palette = Palette { base: [214, 120, 14], middle: [252, 196, 58], tip: [255, 244, 184] };
const LILAC: Palette = Palette { base: [102, 58, 180], middle: [164, 122, 236], tip: [232, 218, 255] };

/// A burst of little stars of different sizes and a few dots.
const SPARKLE: Rig = Rig {
    palette: CRYSTAL,
    whorls: &[
        Whorl::single(Shape::Star, [-0.55, 0.6], 0.0, 0.42, 1.0, Fill::Plain(CRYSTAL)),
        Whorl::single(Shape::Star, [0.6, 0.75], 0.0, 0.3, 1.0, Fill::Plain(CRYSTAL)),
        Whorl::single(Shape::Star, [0.7, -0.3], 0.0, 0.5, 1.0, Fill::Plain(CRYSTAL)),
        Whorl::single(Shape::Star, [-0.65, -0.45], 0.0, 0.3, 1.0, Fill::Plain(CRYSTAL)),
        Whorl::single(Shape::Star, [0.05, -0.85], 0.0, 0.26, 1.0, Fill::Plain(CRYSTAL)),
        Whorl::single(Shape::Star, [1.0, 0.3], 0.0, 0.2, 1.0, Fill::Plain(CRYSTAL)),
        Whorl::single(Shape::Star, [-0.1, 0.1], 0.0, 0.22, 1.0, Fill::Plain(CRYSTAL)),
        Whorl { offset: 0.08, ..Whorl::centre(Shape::Dot, 6, 0.9, 0.035, 1.0, CRYSTAL) },
    ],
};

/// The flying petals: a single petal, centred, notched, pointed or round. The colours come from
/// the flower it comes from.
const PETALS: [Rig; 3] = [
    Rig {
        palette: FROST.palette,
        whorls: &[Whorl::single(Shape::Notched, [0.0, -0.9], 0.0, 1.8, 0.74, Fill::Petal)],
    },
    Rig {
        palette: FROST.palette,
        whorls: &[Whorl::single(Shape::Leaf, [0.0, -1.0], 0.0, 2.0, 0.62, Fill::Petal)],
    },
    Rig {
        palette: FROST.palette,
        whorls: &[Whorl::single(Shape::Round, [0.0, -0.85], 0.0, 1.7, 0.72, Fill::Petal)],
    },
];

#[cfg(test)]
mod tests;
