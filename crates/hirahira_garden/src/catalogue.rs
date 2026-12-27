//! The catalogue: arenas, seasons and blossoms, with the readability rules of the plan
//! `seasonal-blossoms.md` checked in the tests (ADR 0012).

use hirahira_core::Variety;

use crate::japan;
use crate::rig::{Rgb, Rig};

/// The silhouettes of the fixed taxonomy: in each season the six blossoms have six different ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Silhouette {
    /// Round star: five broad petals, flat. Cherry, plum.
    RoundStar,
    /// Full rosette: layered petals. Camellia, peony.
    Rosette,
    /// Cluster or spike. Wisteria, lavender.
    Cluster,
    /// Pointed star: narrow petals. Forsythia.
    PointedStar,
    /// Bell, hanging or facing up. Lily of the valley, gentian.
    Bell,
    /// Trumpet: a corona in the centre of a star. Daffodil.
    Trumpet,
    /// Cup: gathered petals. Lotus, tulip.
    Cup,
    /// Rayed disc: a large heart and rays. Sunflower, cosmos.
    Rayed,
    /// Pompon: a sphere of florets or of petals. Hydrangea, pompon chrysanthemum.
    Pompon,
    /// Unique shape: at most one per season. Higanbana, iris.
    Unique,
    /// Season piece: leaves or berries. Maple, nanten.
    SeasonPiece,
}

/// The colour family of a slot: the same in all seasons and in all arenas. The colour says which
/// blossoms join; the shape tells the season.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    /// Yellow: light and warm.
    Yellow,
    /// Blue: opposite to yellow in hue and lightness.
    Blue,
    /// Crimson: dark and warm.
    Crimson,
    /// White: the lightest, neutral.
    White,
    /// Pink: between white and crimson.
    Pink,
    /// Violet: the closest to the others, it comes in last.
    Violet,
}

impl Family {
    /// The colour family of the slot, in order of entry: yellow, blue, crimson, white, pink,
    /// violet.
    #[must_use]
    pub const fn of(variety: Variety) -> Self {
        match variety {
            Variety::First => Self::Yellow,
            Variety::Second => Self::Blue,
            Variety::Third => Self::Crimson,
            Variety::Fourth => Self::White,
            Variety::Fifth => Self::Pink,
            Variety::Sixth => Self::Violet,
        }
    }
}

/// A flower, or a season piece, of the catalogue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flower {
    /// The Japanese name, transliterated.
    pub name: &'static str,
    /// The English common name.
    pub common: &'static str,
    /// The accepted botanical name (POWO, WFO), with the cultivar in quotes or the cultivar group in
    /// brackets when the blossom is one of them.
    pub species: &'static str,
    /// The silhouette in the taxonomy.
    pub silhouette: Silhouette,
    /// The shape and the colours: the colour of the slot is the body of the petals, `rig.palette.middle`.
    pub rig: Rig,
    /// Where the flowering season and the colour can be checked.
    pub source: &'static str,
}

/// The painted background of a season (ADR 0017, ADR 0022): the file name, without extension,
/// and the average colour of the painting, which shows while the painting arrives. On macOS the
/// file is a WebP in `assets/build`, included in the program; in the browser a smaller one in
/// `assets/build/web`, downloaded separately.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    /// The file name, without extension: for example `garden-spring`.
    pub file: &'static str,
    /// The average colour of the painting, in sRGB from 0 to 1. A test checks that it stays that of
    /// the pixels.
    pub tone: [f32; 3],
}

/// The pattern woven into the silk of the scroll (ADR 0016). The number is the one the shader reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Motif {
    /// Hemp leaves: triangles divided by rays towards the centre.
    Asanoha = 0,
    /// Waves of the blue sea: concentric arcs like scales.
    Seigaiha = 1,
    /// The seven treasures: interlocking circles.
    Shippo = 2,
    /// The tortoise shell: hexagons with a hexagon inside.
    Kikko = 3,
}

/// The colours and the pattern of the scroll in a season (ADR 0016).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dress {
    /// The silk of the mounting.
    pub silk: Rgb,
    /// The light of the scroll's sky and of the haze.
    pub glow: Rgb,
    /// The cord, the knot and the small flower of the divider.
    pub cord: Rgb,
    /// The veil inside the field: a faintly tinted shadow.
    pub veil: Rgb,
    /// The pattern of the silk.
    pub motif: Motif,
}

/// How a season sounds (ADR 0008, ADR 0014): key, timbres and ambient sounds. For now the sounds
/// are the four of the temperate seasons; an arena with different seasons, like the monsoon one,
/// will add its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    /// Koto and little birds, in major.
    Spring,
    /// Flute, fūrin and cicadas, in major.
    Summer,
    /// Woodwinds and crickets, in minor.
    Autumn,
    /// Celesta, bells and snow, in minor.
    Winter,
}

/// A season of an arena: the month in which it begins, the six blossoms in slot order, the light,
/// the background, the scroll and the sound. The petals that fly are those of its blossoms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeasonSet {
    /// The name of the season, in English.
    pub name: &'static str,
    /// The month in which it begins in the place of the arena, from 1, January, to 12, December: it
    /// ends when the next season begins (ADR 0022).
    pub begins: u8,
    /// The blossoms, one per slot, in the order of [`Variety::ALL`].
    pub flowers: [Flower; 6],
    /// The light of the season, to multiply the colour of blossoms, petals and previews by.
    pub light: [f32; 3],
    /// The painted background.
    pub backdrop: Backdrop,
    /// The colours and the pattern of the scroll.
    pub dress: Dress,
    /// The music and the ambient sounds.
    pub sound: Sound,
}

impl SeasonSet {
    /// The blossom that fills the slot.
    #[must_use]
    pub const fn flower(&self, variety: Variety) -> &Flower {
        &self.flowers[variety.index() as usize]
    }
}

/// A point on the atlas, in degrees: roughly where the arena is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The longitude, from -180 in the west to 180 in the east.
    pub longitude: f32,
    /// The latitude, from -90 at the South Pole to 90 at the North Pole: below zero is the southern
    /// hemisphere.
    pub latitude: f32,
}

/// A place in the world with its seasons and its blossoms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arena {
    /// The name it is saved under in the settings: it never changes.
    pub key: &'static str,
    /// The name written in the menu, in English and short.
    pub name: &'static str,
    /// Where it is on the menu's atlas.
    pub place: Place,
    /// The seasons, from 2 to 6, in the order in which they follow one another in the year.
    pub seasons: &'static [SeasonSet],
}

/// The first arena: the Japanese garden, with the climate of Kyoto and Tokyo. The seasons are the
/// meteorological ones of the northern hemisphere: spring begins in March, winter in December.
pub const JAPANESE_GARDEN: Arena = Arena {
    key: "japanese-garden",
    name: "Japan",
    place: Place { longitude: 135.8, latitude: 35.0 },
    seasons: &[japan::SPRING, japan::SUMMER, japan::AUTUMN, japan::WINTER],
};

/// All the arenas of the catalogue; the first is the default one.
pub const ARENAS: &[Arena] = &[JAPANESE_GARDEN];

#[cfg(test)]
mod tests;
