//! The scene: what to draw in a frame, in field coordinates.
//!
//! The unit is the cell: the field goes from (0, 0) at the bottom left to ([`COLUMNS`], [`ROWS`]) at
//! the top right; the centre of cell (c, r) is (c + 0.5, r + 0.5). Row [`ROWS`] - 1 is hidden:
//! whoever draws clips it.
//!
//! [`COLUMNS`]: hirahira_core::COLUMNS
//! [`ROWS`]: hirahira_core::ROWS

use hirahira_core::{PairKinds, Variety};
use hirahira_garden::Season;

use crate::pause::PauseView;

/// Everything needed to draw a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// The garden background.
    pub background: Background,
    /// The sprites, in the order in which to draw them.
    pub sprites: Vec<Sprite>,
    /// The seconds of the wind in the garden behind the field, which repeats every minute: `None` for
    /// a still garden, with nothing in the air.
    pub wind: Option<f32>,
    /// The plants of the garden to grow, at the foot of the field, in front of everything but the
    /// petals; `None` if the game has no garden.
    pub garden: [Option<Sprite>; PLANTS],
    /// The next two pairs.
    pub preview: [PairKinds; 2],
    /// How the next two pairs look while the season-change wave crosses the tablet: [`Morph::DONE`]
    /// outside the wave.
    pub preview_morph: [Morph; 2],
    /// The score of the season in progress: the points since the field was last swept, or since
    /// the game began (ADR 0027).
    pub score: u32,
    /// The "HI" beside the score: the best season of the table for this number of blossoms, or the
    /// season in progress once it has gone beyond it. `None` draws no "HI", as in the tools.
    pub best: Option<u32>,
    /// In today's garden, the pairs still to come: they take the place of the "HI" (ADR 0040).
    pub left: Option<u32>,
    /// The link of the chain in progress, zero if there is no chain.
    pub chain: u8,
    /// How far the colour has faded towards greys, from 0 to 1: the sign of the pause.
    pub grey: f32,
    /// The sign that says how to resume, if the game is paused with nothing else in front of it.
    pub pause: Option<PauseView>,
}

/// The background: during a season change the new season is laid over the previous one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Background {
    /// The current season, in the game's arena: the one the game started from, after as many
    /// seasons as have gone by (ADR 0022).
    pub season: Season,
    /// The previous season, still visible during the change.
    pub previous: Season,
    /// How visible the current season is, from 0 to 1.
    pub mix: f32,
    /// The light of the season, by which to multiply the colour of blossoms, petals and previews.
    pub tint: [f32; 3],
}

/// How many plants the garden at the foot of the field has: one per column.
pub const PLANTS: usize = hirahira_core::COLUMNS as usize;

/// A game image at a position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// The image.
    pub image: Image,
    /// The centre, in cells from the left.
    pub x: f32,
    /// The centre, in cells from the bottom.
    pub y: f32,
    /// The width, 1 = one cell.
    pub scale_x: f32,
    /// The height, 1 = one cell.
    pub scale_y: f32,
    /// The rotation in radians, anticlockwise.
    pub rotation: f32,
    /// The opacity, from 0 to 1.
    pub opacity: f32,
    /// The light added to the image where it is opaque, from 0 to 1.
    pub light: f32,
    /// The colour by which to multiply the image: white leaves it as it is.
    pub tint: [f32; 3],
    /// The state of the petals, if the image is a blossom or a frosted bud.
    pub bloom: Bloom,
    /// The blossom, silhouette or petal is the one of the previous season ([`Background::previous`])
    /// instead of the current one: during the season-change wave, until the wind has transformed
    /// it.
    pub previous: bool,
}

impl Sprite {
    /// The image centred at (x, y): one cell large, upright, opaque, without light or tint; if it
    /// is a blossom, open and still.
    #[must_use]
    pub const fn new(image: Image, x: f32, y: f32) -> Self {
        Self {
            image,
            x,
            y,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation: 0.0,
            opacity: 1.0,
            light: 0.0,
            tint: [1.0; 3],
            bloom: Bloom::OPEN,
            previous: false,
        }
    }

    /// The same image, scaled by `scale` in width and in height.
    #[must_use]
    pub const fn scaled(self, scale: f32) -> Self {
        Self { scale_x: scale, scale_y: scale, ..self }
    }
}

/// The state of a blossom's petals (ADR 0010): the presenter decides it, the renderer applies it
/// petal by petal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bloom {
    /// How open the petals are: from 0, a bud closed into a cup, to 1, fully open.
    pub open: f32,
    /// How far the wind has stripped the blossom: from 0, intact, to 1, all petals flown away. The
    /// petals come off one after the other, from the right, until the peel reaches
    /// [`Bloom::DETACHED`]; then they finish their flight.
    pub peel: f32,
    /// The phase of the petals' flutter, in seconds: `None` if the petals are still.
    pub flutter: Option<f32>,
    /// The glint of light that crosses the blossom: from 0, when it enters at the top left, to 1,
    /// when it leaves at the bottom right. `None` if there is none.
    pub shine: Option<f32>,
}

impl Bloom {
    /// The blossom open, intact, still and without glint.
    pub const OPEN: Self = Self { open: 1.0, peel: 0.0, flutter: None, shine: None };
    /// At this peel even the last petal has come off.
    pub const DETACHED: f32 = 0.45;
}

/// A blossom as the season-change wave passes: it closes into a bud, changes shape and reopens as the
/// blossom of the same slot in the new season. The colour of the slot does not change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Morph {
    /// The blossom of the previous season ([`Background::previous`]) is still shown.
    pub previous: bool,
    /// How open the petals are, from 0 to 1, relative to the opening the blossom would have.
    pub open: f32,
    /// The size, relative to the one the blossom would have.
    pub scale: f32,
}

impl Morph {
    /// The blossom of the current season, open and as large as always: the wave has passed.
    pub const DONE: Self = Self { previous: false, open: 1.0, scale: 1.0 };
}

/// The game images.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Image {
    /// A blossom: the petals have the state of [`Sprite::bloom`].
    Blossom(Variety),
    /// The silhouette of where a blossom of the pair will land.
    Ghost(Variety),
    /// The stem joining two matching neighbouring blossoms: horizontal, centred between the two.
    Bridge,
    /// A frosted bud: the wind strips it like a blossom, according to [`Sprite::bloom`].
    Frost,
    /// A rare blossom, of many colours: the same in every season.
    Rare,
    /// A flying petal, with one of the three shapes.
    Petal(u8, Tint),
    /// A small burst of little stars.
    Sparkle,
}

/// The colour of a petal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tint {
    /// The colour of a blossom.
    Blossom(Variety),
    /// The white of the frost.
    Frost,
    /// The gold of the pollen of a rare blossom.
    Rare,
}
