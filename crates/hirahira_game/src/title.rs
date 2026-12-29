//! The title screen, "the pond" (ADR 0028): the game opens on a koi pond seen from above. Under
//! the surface three or four koi swim slowly; on the surface there are lily pads, a lotus bud and
//! small sakura petals that drift, and now and then one falls onto the water. The choices are large
//! floating petals: Play, Today, Settings, Scores and Quit.
//!
//! The chosen petal is brighter and sits in slow concentric ripple rings; a koi, the guide, swims
//! to it and nudges it, so the petal bobs. When the choice changes the rings glide to the new
//! petal and the guide turns towards it. The other koi wander along smooth closed paths, and no koi
//! ever swims under the title or the hint.
//!
//! Here live the choice, the motion and the transitions, and they are deterministic: the same
//! times in give the same poses out. The guide is steered in fixed steps, so that it does not
//! depend on the frame rate. [`PondView`] says what to draw, in pond units: the origin is the
//! centre of the window, y goes upwards and one unit is half the shorter side ([`Stage`]). How it
//! is drawn is up to the renderer; the app wires up the keys, the mouse and the touches.

use core::f32::consts::{PI, TAU};
use core::time::Duration;

use crate::insets::Insets;
use crate::menu::{Area, Press};
use crate::motion::{approach, between, ease_out, shortest_turn, smoothstep};

/// A choice of the title screen: a large petal floating on the pond.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Choice {
    /// The game starts: the petals sink and the water fades into the garden.
    Play,
    /// Today's garden starts, in the same way: the same blossoms for everyone, once around
    /// ([`crate::Session::today`], ADR 0040).
    Today,
    /// The settings of the menu, in front of the pond.
    Settings,
    /// The tables of the high scores, in front of the pond (ADR 0027).
    Scores,
    /// Asks whether to quit, like Q (ADR 0026).
    Quit,
}

impl Choice {
    /// The choices, in order: the first is chosen at the start.
    pub const ALL: [Self; 5] = [Self::Play, Self::Today, Self::Settings, Self::Scores, Self::Quit];

    /// The position of the choice in [`Choice::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The word written on its petal.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Play => "Play",
            Self::Today => "Today",
            Self::Settings => "Settings",
            Self::Scores => "Scores",
            Self::Quit => "Quit",
        }
    }
}

/// The window seen as a pond: its size in pixels, and the pond units. The origin is the centre of
/// the window, y goes upwards and one unit is half the shorter side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    /// The width in pixels.
    pub width: f32,
    /// The height in pixels.
    pub height: f32,
    /// The strips at the edges to keep the words and the petals of the menu away from.
    pub insets: Insets,
}

impl Stage {
    /// A wide window, 1920 × 1080: the stage before the window says its size.
    pub const WIDE: Self = Self { width: 1920.0, height: 1080.0, insets: Insets::NONE };

    /// The stage of a window of `width` × `height` pixels; at least one pixel each way.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        #[allow(clippy::cast_precision_loss, reason = "windows are much smaller than 2^24 pixels")]
        let pixels = |value: u32| value.max(1) as f32;
        Self { width: pixels(width), height: pixels(height), insets: Insets::NONE }
    }

    /// The same stage with `insets` at the edges.
    #[must_use]
    pub const fn within(self, insets: Insets) -> Self {
        Self { insets, ..self }
    }

    /// The part of the pond inside the insets.
    fn clear(self) -> Area {
        let Insets { left, top, right, bottom } = self.insets;
        let half = 2.0 * self.unit();
        Area {
            x: (left - right) / half,
            y: (bottom - top) / half,
            half_width: (self.width - left - right).max(1.0) / half,
            half_height: (self.height - top - bottom).max(1.0) / half,
        }
    }

    /// How many pixels one pond unit is.
    #[must_use]
    pub fn unit(self) -> f32 {
        self.width.min(self.height) / 2.0
    }

    /// Half the width, in pond units.
    #[must_use]
    pub fn half_width(self) -> f32 {
        self.width / 2.0 / self.unit()
    }

    /// Half the height, in pond units.
    #[must_use]
    pub fn half_height(self) -> f32 {
        self.height / 2.0 / self.unit()
    }

    /// The point of the pond at the pixel (x, y) of the window, with the origin at the top left.
    #[must_use]
    pub fn point(self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.width / 2.0) / self.unit(), (self.height / 2.0 - y) / self.unit())
    }

    /// The pixel of the window at the point (x, y) of the pond.
    #[must_use]
    pub fn pixel(self, x: f32, y: f32) -> [f32; 2] {
        [self.width / 2.0 + x * self.unit(), self.height / 2.0 - y * self.unit()]
    }
}

/// The hint at the bottom: how to choose, for who plays with the keys and for who has just used a
/// finger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Hint {
    /// With the keys, Q included.
    #[default]
    Keys,
    /// With a finger.
    Tap,
}

impl Hint {
    /// What it says.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Keys => "Arrows to choose \u{b7} Enter to play \u{b7} Q to quit",
            Self::Tap => "Tap a petal to choose",
        }
    }

    /// Its width, in its ems, as wide as the renderer writes it, or a little wider.
    #[must_use]
    pub const fn width(self) -> f32 {
        match self {
            Self::Keys => 17.3,
            Self::Tap => 8.6,
        }
    }
}

/// A line of words: the centre of its baseline and how tall an em is, in pond units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Words {
    /// The centre of the baseline, horizontally.
    pub x: f32,
    /// The baseline.
    pub y: f32,
    /// How tall an em is.
    pub size: f32,
}

/// Where a petal of the menu floats when it is still.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// The centre.
    pub x: f32,
    /// The centre, vertically.
    pub y: f32,
    /// Where the notched end points, in radians anticlockwise from the right.
    pub angle: f32,
}

/// A lily pad: round, with a narrow notch to its centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pad {
    /// The centre.
    pub x: f32,
    /// The centre, vertically.
    pub y: f32,
    /// The radius.
    pub radius: f32,
    /// Where the notch opens, in radians anticlockwise from the right.
    pub notch: f32,
    /// Its own number, for the small irregularities of the edge and the veins.
    pub seed: f32,
}

/// The lotus bud, closed, resting on a pad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lotus {
    /// The centre.
    pub x: f32,
    /// The centre, vertically.
    pub y: f32,
    /// The radius.
    pub radius: f32,
    /// How it is turned, in radians.
    pub angle: f32,
}

/// The layout of the pond in a stage: the words, the calm water around the title, the slots of the
/// petals, the pads and the lotus, in pond units.
///
/// The pond is designed in two boxes, one wide (16:9) and one tall, for a phone held upright: the
/// box that fits the window better is scaled until it fits, and the pads go to the edges of the
/// window. So every window has the same composition, larger or smaller.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// How much the design box is scaled: the koi are as long, and as fast, as this says.
    pub scale: f32,
    /// The title, "HiraHira".
    pub title: Words,
    /// The line below the title.
    pub subtitle: Words,
    /// The hint at the bottom.
    pub hint: Words,
    /// What the hint says.
    pub says: Hint,
    /// The band of the hint, from below its descenders to above its capitals and a little beyond
    /// its ends: no koi swims under it, no petal falls on it, and a soft shade lies behind it.
    pub hint_band: Area,
    /// The calm water around the title, the line below it and the seal: no koi swims under it, no
    /// petal falls on it.
    pub calm: Area,
    /// The slots of the petals of the menu, in the order of [`Choice::ALL`]. The layout has room
    /// for five petals, and closes up for three or four.
    pub slots: Vec<Slot>,
    /// Half the length of a petal of the menu.
    pub petal: f32,
    /// How tall an em of the words on the petals is.
    pub label: f32,
    /// The lily pads, at the edges of the window.
    pub pads: Vec<Pad>,
    /// The lotus bud.
    pub lotus: Lotus,
}

impl Plan {
    /// The text of the title.
    pub const TITLE: &'static str = "HiraHira";
    /// The text of the line below the title.
    pub const SUBTITLE: &'static str = "a falling-blossom puzzle";

    /// The layout of the pond in `stage` with `count` petals in the menu, at most five, and the hint
    /// `says`.
    #[must_use]
    pub fn new(stage: Stage, count: usize, says: Hint) -> Self {
        let half_width = stage.half_width();
        // The composition sits in the middle of what the insets leave.
        let clear = stage.clear();
        let design = Design::for_stage(stage);
        let scale = design.fit(stage).min(1.0);
        let words = |words: Words| Words {
            x: clear.x + words.x * scale,
            y: clear.y + words.y * scale,
            size: words.size * scale,
        };
        let calm = design.calm;
        let slots = design.slots(count);
        let pads: Vec<Pad> = design
            .pads
            .iter()
            .map(|pad| Pad {
                x: pad.x.signum() * (half_width - (design.half_width - pad.x.abs()) * scale),
                y: clear.y + pad.y * scale,
                radius: pad.radius * scale,
                ..*pad
            })
            .collect();
        let bed = pads[design.bed];
        // The hint stays legible when the box is scaled down: it never gets smaller than this.
        let hint_size = (design.hint.size * scale).max(HINT_SMALLEST);
        let hint =
            Words { x: clear.x, y: clear.y - clear.half_height + HINT_LIFT * hint_size, size: hint_size };
        Self {
            scale,
            title: words(design.title),
            subtitle: words(design.subtitle),
            hint,
            says,
            hint_band: Area {
                x: hint.x,
                y: hint.y + HINT_BAND.0 * hint_size,
                half_width: (says.width() / 2.0 + HINT_BAND.2) * hint_size,
                half_height: HINT_BAND.1 * hint_size,
            },
            calm: Area {
                x: clear.x + calm.x * scale,
                y: clear.y + calm.y * scale,
                half_width: calm.half_width * scale,
                half_height: calm.half_height * scale,
            },
            slots: slots
                .iter()
                .map(|slot| Slot { x: clear.x + slot.x * scale, y: clear.y + slot.y * scale, ..*slot })
                .collect(),
            petal: PETAL * scale,
            label: LABEL * scale,
            pads,
            lotus: Lotus {
                x: bed.x + LOTUS_ON_PAD.0 * bed.radius,
                y: bed.y + LOTUS_ON_PAD.1 * bed.radius,
                radius: LOTUS * scale,
                angle: 0.4,
            },
        }
    }

    /// The highest a koi whose points are at most `reach` from its middle can have its middle, at
    /// `x`: below the calm water if any of it could pass under it, up to the top of the window
    /// elsewhere, with a smooth passage between the two.
    #[must_use]
    pub fn ceiling(&self, stage: Stage, x: f32, reach: f32) -> f32 {
        let calm = self.calm;
        let low = calm.y - calm.half_height - CALM_MARGIN - reach;
        let high = stage.half_height() + reach;
        let beyond = (x - calm.x).abs() - (calm.half_width + reach + CALM_MARGIN);
        between((low, high), smoothstep(beyond / CEILING_BLEND))
    }

    /// The lowest a koi whose points are at most `reach` from its middle can have its middle, at
    /// `x`: above the band of the hint if any of it could pass over it, down to the bottom of the
    /// window elsewhere, with a smooth passage between the two.
    #[must_use]
    pub fn floor(&self, stage: Stage, x: f32, reach: f32) -> f32 {
        let band = self.hint_band;
        let high = band.y + band.half_height + CALM_MARGIN + reach;
        let low = -stage.half_height() - reach;
        let beyond = (x - band.x).abs() - (band.half_width + reach + CALM_MARGIN);
        between((high, low), smoothstep(beyond / CEILING_BLEND))
    }

    /// The choice whose petal is at the point (x, y), if any: a little wider than the petal,
    /// because a finger is thick.
    #[must_use]
    pub fn choice_at(&self, x: f32, y: f32) -> Option<Choice> {
        Choice::ALL.into_iter().zip(&self.slots).find_map(|(choice, slot)| {
            let (dx, dy) = (x - slot.x, y - slot.y);
            let (sin, cos) = slot.angle.sin_cos();
            let along = (dx * cos + dy * sin) / (self.petal * TAP_REACH);
            let across = (dy * cos - dx * sin) / (self.petal * PETAL_WIDTH * TAP_REACH);
            (along * along + across * across <= 1.0).then_some(choice)
        })
    }

    /// The water is free at (x, y): away from the calm water, the petals of the menu, the pads and
    /// the hint, with `room` to spare.
    #[must_use]
    pub fn is_free(&self, stage: Stage, x: f32, y: f32, room: f32) -> bool {
        let calm = Area {
            half_width: self.calm.half_width + room,
            half_height: self.calm.half_height + room,
            ..self.calm
        };
        let hint = Area {
            half_width: self.hint_band.half_width + room,
            half_height: self.hint_band.half_height + room,
            ..self.hint_band
        };
        let inside = x.abs() <= stage.half_width() - room && y.abs() <= stage.half_height() - room;
        let petals = self.slots.iter().all(|slot| (x - slot.x).hypot(y - slot.y) > self.petal + room);
        let pads = self.pads.iter().all(|pad| (x - pad.x).hypot(y - pad.y) > pad.radius + room);
        inside && petals && pads && !calm.contains(x, y) && !hint.contains(x, y)
    }
}

/// A design box: the pond composed for one shape of window, in pond units at scale 1.
struct Design {
    half_width: f32,
    half_height: f32,
    title: Words,
    subtitle: Words,
    hint: Words,
    calm: Area,
    /// The slots of three petals, of four and of five.
    three: [Slot; 3],
    four: [Slot; 4],
    five: [Slot; 5],
    pads: [Pad; 4],
    /// The pad the lotus rests on.
    bed: usize,
    /// The paths of the koi that wander.
    paths: [Path; 3],
}

impl Design {
    /// The box that fits the window better: the one that can be scaled larger.
    fn for_stage(stage: Stage) -> &'static Self {
        if WIDE.fit(stage) >= TALL.fit(stage) { &WIDE } else { &TALL }
    }

    /// How much the box must be scaled to fit exactly in the window, inside its insets.
    fn fit(&self, stage: Stage) -> f32 {
        let clear = stage.clear();
        (clear.half_width / self.half_width).min(clear.half_height / self.half_height)
    }

    fn slots(&self, count: usize) -> Vec<Slot> {
        match count {
            0..=3 => self.three[..count].to_vec(),
            4 => self.four.to_vec(),
            _ => self.five.to_vec(),
        }
    }
}

/// The wide box, 16:9: the title at the top in the centre, the petals in a loose triangle below
/// it, which becomes a loose diamond with a fourth petal and two rows with a fifth, the pads at the left and right edges.
const WIDE: Design = Design {
    half_width: 16.0 / 9.0,
    half_height: 1.0,
    title: Words { x: 0.0, y: 0.56, size: 0.34 },
    subtitle: Words { x: 0.0, y: 0.41, size: 0.075 },
    hint: Words { x: 0.0, y: 0.0, size: 0.056 },
    calm: Area { x: 0.0, y: 0.615, half_width: 0.86, half_height: 0.245 },
    three: [
        Slot { x: -0.52, y: -0.1, angle: 0.16 },
        Slot { x: 0.54, y: -0.16, angle: -0.12 },
        Slot { x: 0.0, y: -0.6, angle: 0.08 },
    ],
    four: [
        Slot { x: -0.5, y: 0.02, angle: 0.16 },
        Slot { x: 0.52, y: -0.04, angle: -0.12 },
        Slot { x: -0.36, y: -0.6, angle: -0.06 },
        Slot { x: 0.44, y: -0.64, angle: 0.1 },
    ],
    five: [
        Slot { x: -0.42, y: 0.02, angle: 0.16 },
        Slot { x: 0.42, y: -0.03, angle: -0.12 },
        Slot { x: -0.7, y: -0.5, angle: -0.08 },
        Slot { x: 0.02, y: -0.62, angle: 0.06 },
        Slot { x: 0.74, y: -0.52, angle: 0.12 },
    ],
    pads: [
        Pad { x: -1.62, y: -0.02, radius: 0.27, notch: 0.75, seed: 1.0 },
        Pad { x: -1.36, y: -0.5, radius: 0.32, notch: 2.4, seed: 2.0 },
        Pad { x: 1.58, y: 0.44, radius: 0.3, notch: -2.3, seed: 3.0 },
        Pad { x: 1.72, y: 0.02, radius: 0.24, notch: 3.5, seed: 4.0 },
    ],
    bed: 1,
    paths: [
        Path {
            breed: Breed::Tancho,
            length: 0.64,
            depth: 0.45,
            centre: (0.8, -0.42),
            radius: (0.62, 0.36),
            period: 58.0,
            ratio: 2.0,
            phase: 0.4,
        },
        Path {
            breed: Breed::Ogon,
            length: 0.68,
            depth: 0.4,
            centre: (-0.6, -0.5),
            radius: (0.7, 0.32),
            period: 72.0,
            ratio: 1.0,
            phase: 2.6,
        },
        Path {
            breed: Breed::Showa,
            length: 0.56,
            depth: 0.7,
            centre: (0.05, -0.6),
            radius: (1.3, 0.26),
            period: 96.0,
            ratio: 2.0,
            phase: 4.4,
        },
    ],
};

/// The tall box, for a phone held upright: the title at the top, the petals in a zigzag column,
/// the pads at the edges where the petals leave room.
const TALL: Design = Design {
    half_width: 1.0,
    half_height: 2.16,
    title: Words { x: 0.0, y: 1.6, size: 0.34 },
    subtitle: Words { x: 0.0, y: 1.45, size: 0.075 },
    hint: Words { x: 0.0, y: 0.0, size: 0.062 },
    calm: Area { x: 0.0, y: 1.655, half_width: 0.86, half_height: 0.245 },
    three: [
        Slot { x: -0.27, y: 0.82, angle: 0.14 },
        Slot { x: 0.27, y: 0.1, angle: -0.12 },
        Slot { x: -0.27, y: -0.62, angle: 0.08 },
    ],
    four: [
        Slot { x: -0.27, y: 0.82, angle: 0.14 },
        Slot { x: 0.27, y: 0.1, angle: -0.12 },
        Slot { x: -0.27, y: -0.62, angle: 0.08 },
        Slot { x: 0.27, y: -1.34, angle: -0.1 },
    ],
    five: [
        Slot { x: -0.27, y: 0.98, angle: 0.14 },
        Slot { x: 0.27, y: 0.4, angle: -0.12 },
        Slot { x: -0.27, y: -0.18, angle: 0.08 },
        Slot { x: 0.27, y: -0.76, angle: -0.1 },
        Slot { x: -0.27, y: -1.34, angle: 0.12 },
    ],
    pads: [
        Pad { x: -0.9, y: -1.42, radius: 0.27, notch: 0.75, seed: 1.0 },
        Pad { x: -0.84, y: -1.74, radius: 0.25, notch: 2.4, seed: 2.0 },
        Pad { x: 0.9, y: 0.96, radius: 0.26, notch: -2.3, seed: 3.0 },
        Pad { x: 0.98, y: 0.56, radius: 0.19, notch: 3.5, seed: 4.0 },
    ],
    bed: 1,
    paths: [
        Path {
            breed: Breed::Tancho,
            length: 0.64,
            depth: 0.55,
            centre: (0.1, -0.2),
            radius: (0.62, 1.1),
            period: 64.0,
            ratio: 2.0,
            phase: 0.4,
        },
        Path {
            breed: Breed::Ogon,
            length: 0.68,
            depth: 0.45,
            centre: (-0.05, -0.6),
            radius: (0.6, 1.2),
            period: 78.0,
            ratio: 1.0,
            phase: 2.6,
        },
        Path {
            breed: Breed::Showa,
            length: 0.56,
            depth: 0.75,
            centre: (0.0, -0.1),
            radius: (0.72, 1.5),
            period: 92.0,
            ratio: 2.0,
            phase: 4.4,
        },
    ],
};

/// Half the length of a petal of the menu, and its width over its length.
const PETAL: f32 = 0.34;
/// The width of a petal over its length, for the taps.
const PETAL_WIDTH: f32 = 0.7;
/// The em of the words on the petals.
const LABEL: f32 = 0.105;
/// A tap or a pointer chooses a petal a little beyond its edge.
const TAP_REACH: f32 = 1.12;
/// The baseline of the hint above the bottom of the window, in its ems.
const HINT_LIFT: f32 = 1.7;
/// The smallest em of the hint, in pond units: 2% of the shorter side of the window, 24 pixels
/// in a window 1200 pixels tall.
const HINT_SMALLEST: f32 = 0.04;
/// The band of the hint, in its ems: how far its middle is above the baseline, half its height,
/// and how far it reaches beyond the ends of the line.
const HINT_BAND: (f32, f32, f32) = (0.25, 0.65, 0.6);
/// The lotus: its radius, and where it rests on its pad, in radii of the pad from its centre.
const LOTUS: f32 = 0.085;
const LOTUS_ON_PAD: (f32, f32) = (0.18, 0.22);
/// How far below the calm water a koi keeps, and how wide the passage to the top of the window is.
const CALM_MARGIN: f32 = 0.05;
const CEILING_BLEND: f32 = 0.3;

/// A variety of koi.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Breed {
    /// White, with red-orange patches.
    Kohaku,
    /// White, with a single round red spot on the head.
    Tancho,
    /// Metallic gold.
    Ogon,
    /// Black, with red and white patches.
    Showa,
}

impl Breed {
    /// The position of the variety, for whoever draws it.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// A koi in a frame: where its head is, where it points, and how its body bends.
///
/// The spine is a curve behind the head: at a distance u behind it, in lengths of the koi, it
/// moves sideways, to the left of the heading, by
///
/// ```text
/// amplitude · u² · sin(2π · 0.85 · u − phase) + bend · u²
/// ```
///
/// The head stays steady, the wave runs towards the tail and grows along it, and the bend curves
/// the body into the turn, the tail on the side of the turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fish {
    /// The variety.
    pub breed: Breed,
    /// The tip of the head.
    pub x: f32,
    /// The tip of the head, vertically.
    pub y: f32,
    /// Where the head points, in radians anticlockwise from the right.
    pub heading: f32,
    /// From the head to the tip of the tail.
    pub length: f32,
    /// The phase of the swimming wave, in radians.
    pub phase: f32,
    /// How wide the wave is, in lengths of the koi.
    pub amplitude: f32,
    /// How much the body curves into the turn: positive turning left.
    pub bend: f32,
    /// How deep it swims, from 0, just below the surface, to 1, deep: deeper is softer, more
    /// tinted by the water and with the shadow further away.
    pub depth: f32,
    /// The opacity.
    pub opacity: f32,
}

impl Fish {
    /// How far the spine moves sideways at `u` lengths behind the head.
    #[must_use]
    pub fn spine(&self, u: f32) -> f32 {
        let wave = (TAU * WAVE_NUMBER * u - self.phase).sin();
        self.amplitude * u * u * wave + self.bend * u * u
    }
}

/// How many waves the body holds, from the head to the tail.
const WAVE_NUMBER: f32 = 0.85;

/// A small sakura petal on the water, or falling onto it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drift {
    /// The centre.
    pub x: f32,
    /// The centre, vertically.
    pub y: f32,
    /// Where the notched end points, in radians.
    pub angle: f32,
    /// Half its length.
    pub size: f32,
    /// The opacity.
    pub opacity: f32,
    /// How high above the water it still is, from 0, on the water, to 1, where it starts to fall.
    pub height: f32,
}

/// A ripple ring on the water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    /// The centre.
    pub x: f32,
    /// The centre, vertically.
    pub y: f32,
    /// The radius.
    pub radius: f32,
    /// The opacity.
    pub opacity: f32,
}

/// A petal of the menu, floating.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floater {
    /// The choice.
    pub choice: Choice,
    /// The word written on it.
    pub label: &'static str,
    /// The centre.
    pub x: f32,
    /// The centre, vertically.
    pub y: f32,
    /// Where the notched end points, in radians.
    pub angle: f32,
    /// Half its length.
    pub size: f32,
    /// How much it is the chosen one, from 0 to 1: the chosen petal is brighter.
    pub glow: f32,
    /// The opacity of the petal.
    pub opacity: f32,
    /// The opacity of its word.
    pub ink: f32,
}

/// Something that happened on the title screen, for the sounds of the pond (ADR 0029).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TitleEvent {
    /// Another petal has become the chosen one.
    Chosen(Choice),
    /// The chosen petal has been confirmed.
    Confirmed(Choice),
    /// The settings have unrolled in front of the pond.
    SettingsOpened,
    /// Back from the settings to the pond.
    SettingsClosed,
    /// The tables of the high scores have unrolled in front of the pond.
    ScoresOpened,
    /// Back from the tables to the pond.
    ScoresClosed,
    /// The game is starting: the pond fades into the garden.
    Leaving,
    /// A small petal has touched the water, at `pan` across the window: -1 at the left edge, 1 at
    /// the right one.
    Splash {
        /// Where across the window, from -1 to 1.
        pan: f32,
    },
}

/// What to draw of the pond in a frame, in pond units.
#[derive(Clone, Debug, PartialEq)]
pub struct PondView {
    /// The window.
    pub stage: Stage,
    /// The layout: words, pads and lotus.
    pub plan: Plan,
    /// The seconds since the pond appeared, for the water's light.
    pub time: f32,
    /// How much the pond covers what is under it, from 0 to 1: below 1 the garden shows through.
    pub presence: f32,
    /// How dark a veil lies over the pond, from 0 to 1: at the start the pond comes out of the
    /// dark, and behind the settings it dims.
    pub veil: f32,
    /// The opacity of the title, the line below it, the seal and the hint.
    pub words: f32,
    /// The koi, the guide first.
    pub koi: Vec<Fish>,
    /// The small petals on the water.
    pub drifts: Vec<Drift>,
    /// The ripple rings: those of the chosen petal, those of the small petals and those of the
    /// petals that have just fallen.
    pub rings: Vec<Ring>,
    /// The petals of the menu, in the order of [`Choice::ALL`].
    pub floaters: Vec<Floater>,
}

impl PondView {
    /// The pond covers the window entirely: there is no need to draw what is under it.
    #[must_use]
    pub fn covers(&self) -> bool {
        self.presence >= 1.0
    }
}

/// What the title screen is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// The pond, receiving the keys, the mouse and the touches.
    Pond,
    /// Behind the settings: it dims and does not receive anything.
    Settings,
    /// Behind the tables of the high scores, in the same way.
    Scores,
    /// The game is starting: how many seconds since.
    Leaving(f32),
    /// The game has started.
    Gone,
}

/// The koi that goes to the chosen petal, steered in fixed steps.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Guide {
    x: f32,
    y: f32,
    heading: f32,
    speed: f32,
    /// How quickly it is turning, in radians per second, smoothed.
    turn: f32,
    phase: f32,
    /// It is still going to its petal for the first nudge.
    approaching: bool,
    /// When it last nudged a petal.
    nudged: f32,
}

/// A nudge of the guide: when, and in which direction the petal was pushed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Nudge {
    time: f32,
    direction: f32,
}

/// The path of a koi that wanders: a closed Lissajous curve, below the calm water.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Path {
    breed: Breed,
    length: f32,
    depth: f32,
    centre: (f32, f32),
    radius: (f32, f32),
    /// The seconds for a whole loop.
    period: f32,
    /// How many times faster it goes up and down than across: 1 is an ellipse, 2 a figure of eight.
    ratio: f32,
    phase: f32,
}

/// The title screen: the choice, the koi, the petals and the transitions.
#[derive(Clone, Debug, PartialEq)]
pub struct Title {
    stage: Stage,
    plan: Plan,
    /// How many petals the menu has: the first of [`Choice::ALL`].
    choices: usize,
    choice: Choice,
    phase: Phase,
    /// The seconds since the pond appeared.
    time: f32,
    /// The real time not yet spent in fixed steps.
    pending: f32,
    guide: Guide,
    /// How much each petal is the chosen one.
    glow: [f32; CHOICES],
    /// Where the rings of the chosen petal are centred: they glide from one petal to the next.
    rings: (f32, f32),
    /// The last nudge of every petal.
    nudges: [Option<Nudge>; CHOICES],
    /// How dimmed the pond is behind the settings.
    veil: f32,
    /// What has happened since the app last took the events.
    events: Vec<TitleEvent>,
    /// The last cycle in which each small petal touched the water.
    splashed: [u32; DRIFTS as usize],
}

/// The most time the pond makes up for after a pause of the frames.
const MAX_LAG: Duration = Duration::from_secs(1);

/// How many petals the menu has.
const CHOICES: usize = Choice::ALL.len();
/// The guide is steered in steps of this many seconds.
const STEP: f32 = 1.0 / 120.0;
/// The pond comes out of the dark in this many seconds.
const DAWN_SECONDS: f32 = 1.4;
/// The transition into the game lasts this many seconds.
const LEAVE_SECONDS: f32 = 1.9;
/// How much the pond dims behind the settings, and how quickly.
const SETTINGS_VEIL: f32 = 0.45;
const VEIL_RATE: f32 = 5.0;
/// How quickly the chosen petal brightens and the others dim, and how quickly the rings glide.
const GLOW_RATE: f32 = 7.0;
const RING_RATE: f32 = 4.5;
/// The rings of the chosen petal: how many at a time, how long one takes to grow, from and to
/// how far in half lengths of the petal, and how visible they are.
const RINGS: u8 = 3;
const RING_PERIOD: f32 = 4.5;
const RING_SPAN: (f32, f32) = (0.9, 2.2);
const RING_OPACITY: f32 = 0.55;
/// The guide: how long, how fast when close and when far, how quickly it turns at most, how far it
/// circles around the chosen petal and how far ahead on the circle it aims.
const GUIDE_LENGTH: f32 = 0.74;
const GUIDE_DEPTH: f32 = 0.25;
const CRUISE: f32 = 0.15;
const FAST: f32 = 0.3;
const SPEED_RATE: f32 = 1.5;
const MAX_TURN: f32 = 1.4;
const TURN_RATE: f32 = 6.0;
const ORBIT: f32 = 0.36;
const LEAD: f32 = 0.85;
/// The guide comes back to nudge the chosen petal every this many seconds, for this long.
const NUDGE_PERIOD: f32 = 7.0;
const NUDGE_WINDOW: f32 = 2.2;
/// How close to the centre of the petal it aims to nudge, and how close its head must come.
const NEAR: f32 = 0.08;
const BUMP: f32 = 0.2;
/// A petal is not nudged again before this many seconds.
const COOLDOWN: f32 = 2.5;
/// The bob of a nudged petal: how far, how often, how quickly it calms down; and the slow sway of
/// every petal.
const BOB: f32 = 0.035;
const BOB_HZ: f32 = 1.2;
const BOB_DECAY: f32 = 1.2;
const BOB_TURN: f32 = 0.09;
const SWAY: f32 = 0.025;
const SWAY_HZ: f32 = 0.11;
/// The beat of the tail, in hertz: slow when gliding, a little faster per pond unit per second.
const BEAT: f32 = 0.55;
const BEAT_PER_SPEED: f32 = 2.2;
/// How wide the swimming wave is, in lengths of the koi, gliding and per pond unit per second.
const WAVE: f32 = 0.05;
const WAVE_PER_SPEED: f32 = 0.12;
/// How much the body curves per radian per second of turn, at most.
const BEND_PER_TURN: f32 = 0.22;
const MOST_BEND: f32 = 0.3;
/// A koi reaches this far from its middle, in lengths, with the fins and the bend.
const REACH: f32 = 0.65;
/// How smoothly a wandering koi slips below the calm water.
const SOFTNESS: f32 = 0.08;
/// The small petals: how many, the seconds of their cycle, how long they take to fall, how long
/// their splash lasts, how long they take to sink at the end, how fast they drift.
const DRIFTS: u8 = 6;
const DRIFT_PERIOD: (f32, f32) = (26.0, 5.3);
const DRIFT_OFFSET: (f32, f32) = (2.0, 4.1);
const FALL_SECONDS: f32 = 1.3;
const SPLASH_SECONDS: f32 = 2.8;
const SPLASH_RINGS: u8 = 3;
const SPLASH_GAP: f32 = 0.4;
const SPLASH_REACH: f32 = 0.28;
const SPLASH_OPACITY: f32 = 0.45;
const SINK_SECONDS: f32 = 2.5;
const DRIFT_SPEED: f32 = 0.009;
const DRIFT_SIZE: (f32, f32) = (0.042, 0.018);
const DRIFT_RING: f32 = 2.1;
const DRIFT_RING_OPACITY: f32 = 0.2;
/// How many places to try for a falling petal: if none is free, it does not fall.
const TRIES: u32 = 24;

impl Title {
    /// The pond as the game opens, in `stage`, with Play chosen: it comes out of the dark.
    #[must_use]
    pub fn new(stage: Stage) -> Self {
        let plan = Plan::new(stage, CHOICES, Hint::Keys);
        let first = plan.slots[0];
        let scale = plan.scale;
        let guide = Guide {
            x: first.x - 0.55 * scale,
            y: first.y - 0.45 * scale,
            heading: 0.6,
            speed: CRUISE * scale,
            turn: 0.0,
            phase: 0.0,
            approaching: true,
            nudged: -COOLDOWN,
        };
        Self {
            stage,
            plan,
            choices: CHOICES,
            choice: Choice::Play,
            phase: Phase::Pond,
            time: 0.0,
            pending: 0.0,
            guide,
            glow: core::array::from_fn(|index| if index == 0 { 1.0 } else { 0.0 }),
            rings: (first.x, first.y),
            nudges: [None; CHOICES],
            veil: 0.0,
            events: Vec::new(),
            splashed: [0; DRIFTS as usize],
        }
        .with_landed_petals()
    }

    /// The small petals already on the water when the pond opens have touched it before: they make
    /// no splash.
    fn with_landed_petals(mut self) -> Self {
        for index in 0..DRIFTS {
            self.splashed[usize::from(index)] = self.cycle(index).2;
        }
        self
    }

    /// The same pond without the petal of Quit, where an app does not close itself.
    #[must_use]
    pub fn without_quit(mut self) -> Self {
        self.choices = Choice::Quit.index();
        self.plan = Plan::new(self.stage, self.choices, self.plan.says);
        self
    }

    /// The window has a new size: the layout follows it, and the koi stay where they are in the
    /// pond.
    pub fn set_stage(&mut self, stage: Stage) {
        if stage != self.stage {
            self.stage = stage;
            self.plan = Plan::new(stage, self.choices, self.plan.says);
        }
    }

    /// The hint speaks of what the player uses: the keys or a finger.
    pub fn say(&mut self, hint: Hint) {
        if hint != self.plan.says {
            self.plan = Plan::new(self.stage, self.choices, hint);
        }
    }

    /// The stage the pond is laid out for.
    #[must_use]
    pub const fn stage(&self) -> Stage {
        self.stage
    }

    /// The layout of the pond.
    #[must_use]
    pub const fn plan(&self) -> &Plan {
        &self.plan
    }

    /// The chosen petal.
    #[must_use]
    pub const fn choice(&self) -> Choice {
        self.choice
    }

    /// The pond is on the screen, also behind the settings or while the game starts.
    #[must_use]
    pub fn is_shown(&self) -> bool {
        self.phase != Phase::Gone
    }

    /// The pond receives the keys, the mouse and the touches: not behind the settings, nor while
    /// the game starts.
    #[must_use]
    pub fn is_listening(&self) -> bool {
        self.phase == Phase::Pond
    }

    /// The game is starting: the petals sink and the water fades into the garden.
    #[must_use]
    pub const fn is_leaving(&self) -> bool {
        matches!(self.phase, Phase::Leaving(_))
    }

    /// A key: the arrows choose the previous or the next petal, stopping at the ends; Enter
    /// confirms the chosen one, and says which. Play starts the transition into the game and
    /// Settings puts the pond behind the menu; what Quit means is up to the app.
    pub fn press(&mut self, press: Press) -> Option<Choice> {
        if !self.is_listening() {
            return None;
        }
        let index = self.choice.index();
        match press {
            Press::Up | Press::Left => self.choose(Choice::ALL[index.saturating_sub(1)]),
            Press::Down | Press::Right => self.choose(Choice::ALL[(index + 1).min(self.choices - 1)]),
            Press::Confirm => return Some(self.confirm()),
            Press::Back => {}
        }
        None
    }

    /// A touch or a click at the point (x, y) of the pond: on a petal it chooses it and confirms
    /// it, like Enter.
    pub fn tap(&mut self, x: f32, y: f32) -> Option<Choice> {
        self.go(self.plan.choice_at(x, y)?)
    }

    /// The app was opened on a choice, as from a shortcut: the pond goes there by itself, as if its
    /// petal had been tapped.
    pub fn go(&mut self, choice: Choice) -> Option<Choice> {
        if !self.is_listening() {
            return None;
        }
        self.choose(choice);
        Some(self.confirm())
    }

    /// The pointer passes over the pond: the petal under it becomes the chosen one.
    pub fn hover(&mut self, x: f32, y: f32) {
        if let Some(choice) = self.plan.choice_at(x, y).filter(|_| self.is_listening()) {
            self.choose(choice);
        }
    }

    /// The tables of the high scores open by themselves, after today's garden: the pond dims behind them
    /// as when they are chosen.
    pub fn show_scores(&mut self) {
        self.phase = Phase::Scores;
        self.events.push(TitleEvent::ScoresOpened);
    }

    /// Back from the settings, or from the tables of the high scores: the pond listens again.
    pub fn back(&mut self) {
        let event = match self.phase {
            Phase::Settings => TitleEvent::SettingsClosed,
            Phase::Scores => TitleEvent::ScoresClosed,
            Phase::Pond | Phase::Leaving(_) | Phase::Gone => return,
        };
        self.phase = Phase::Pond;
        self.events.push(event);
    }

    /// The game starts, from the pond or from the settings in front of it.
    pub fn leave(&mut self) {
        if matches!(self.phase, Phase::Pond | Phase::Settings) {
            self.phase = Phase::Leaving(0.0);
            self.events.push(TitleEvent::Leaving);
        }
    }

    /// What has happened since the last call, in order: the choices, the confirmations, the
    /// settings, the start of the game and the petals that touched the water.
    pub fn take_events(&mut self) -> Vec<TitleEvent> {
        core::mem::take(&mut self.events)
    }

    /// Lets `elapsed` of real time pass. True at the moment the transition into the game ends.
    pub fn advance(&mut self, elapsed: Duration) -> bool {
        if self.phase == Phase::Gone {
            return false;
        }
        // The pond does not live again the hours a hidden page or a closed laptop was away.
        let seconds = elapsed.min(MAX_LAG).as_secs_f32();
        for (glow, choice) in self.glow.iter_mut().zip(Choice::ALL) {
            approach(glow, if choice == self.choice { 1.0 } else { 0.0 }, GLOW_RATE, seconds);
        }
        let slot = self.plan.slots[self.choice.index()];
        approach(&mut self.rings.0, slot.x, RING_RATE, seconds);
        approach(&mut self.rings.1, slot.y, RING_RATE, seconds);
        let aside = matches!(self.phase, Phase::Settings | Phase::Scores);
        approach(&mut self.veil, if aside { 1.0 } else { 0.0 }, VEIL_RATE, seconds);
        self.pending += seconds;
        while self.pending >= STEP {
            self.pending -= STEP;
            self.time += STEP;
            self.steer();
            self.splashes();
        }
        if let Phase::Leaving(since) = self.phase {
            let since = since + seconds;
            if since >= LEAVE_SECONDS {
                self.phase = Phase::Gone;
                return true;
            }
            self.phase = Phase::Leaving(since);
        }
        false
    }

    /// What to draw: nothing once the game has started.
    #[must_use]
    pub fn view(&self) -> Option<PondView> {
        let leaving = match self.phase {
            Phase::Gone => return None,
            Phase::Leaving(since) => since / LEAVE_SECONDS,
            Phase::Pond | Phase::Settings | Phase::Scores => 0.0,
        };
        let dawn = smoothstep(self.time / DAWN_SECONDS);
        let mut koi = vec![self.guide_fish()];
        koi.extend(Design::for_stage(self.stage).paths.iter().map(|path| self.wanderer(path)));
        let dive = smoothstep(leaving / 0.75);
        for fish in &mut koi {
            fish.depth = between((fish.depth, 1.0), dive);
            fish.opacity = 1.0 - dive;
        }
        let mut rings = self.chosen_rings(leaving);
        let (drifts, splashes): (Vec<Drift>, Vec<Vec<Ring>>) =
            (0..DRIFTS).map(|index| self.drift(index)).unzip();
        rings.extend(splashes.into_iter().flatten());
        Some(PondView {
            stage: self.stage,
            plan: self.plan.clone(),
            time: self.time,
            presence: 1.0 - smoothstep((leaving - 0.3) / 0.7),
            veil: (1.0 - dawn).max(SETTINGS_VEIL * self.veil),
            words: (1.0 - self.veil) * (1.0 - smoothstep(leaving / 0.3)),
            koi,
            drifts,
            rings,
            floaters: Choice::ALL[..self.choices]
                .iter()
                .map(|choice| self.floater(*choice, leaving))
                .collect(),
        })
    }

    /// Chooses a petal: the rings and the guide go to it.
    fn choose(&mut self, choice: Choice) {
        if choice != self.choice {
            self.choice = choice;
            self.guide.approaching = true;
            self.events.push(TitleEvent::Chosen(choice));
        }
    }

    /// Confirms the chosen petal.
    fn confirm(&mut self) -> Choice {
        self.events.push(TitleEvent::Confirmed(self.choice));
        match self.choice {
            Choice::Play | Choice::Today => self.leave(),
            Choice::Settings => {
                self.phase = Phase::Settings;
                self.events.push(TitleEvent::SettingsOpened);
            }
            Choice::Scores => self.show_scores(),
            Choice::Quit => {}
        }
        self.choice
    }

    /// The small petals that have touched the water since the last fixed step, as events: the
    /// moment their splash of rings begins. Each cycle of a petal touches the water once at most.
    fn splashes(&mut self) {
        for index in 0..DRIFTS {
            let (period, age, cycle) = self.cycle(index);
            let slot = usize::from(index);
            if age < FALL_SECONDS || self.splashed[slot] == cycle {
                continue;
            }
            self.splashed[slot] = cycle;
            let seed = drift_seed(index, cycle);
            let direction = TAU * hash(seed + 2);
            if let Some((x, _)) = self.landing(seed, direction, DRIFT_SPEED * self.plan.scale * period) {
                let pan = (x / self.stage.half_width()).clamp(-1.0, 1.0);
                self.events.push(TitleEvent::Splash { pan });
            }
        }
    }

    /// Where the small petal `index` is in its cycles: the seconds of a cycle, its age in the
    /// current one and which one it is.
    fn cycle(&self, index: u8) -> (f32, f32, u32) {
        let number = f32::from(index);
        let period = DRIFT_PERIOD.0 + DRIFT_PERIOD.1 * number;
        let clock = self.time + DRIFT_OFFSET.0 + DRIFT_OFFSET.1 * number;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a small count of cycles")]
        let cycle = (clock / period).floor() as u32;
        (period, clock.rem_euclid(period), cycle)
    }

    /// One fixed step of the guide: it aims at a point on a circle around the chosen petal, a
    /// little ahead of where it is, or at the petal itself when it comes to nudge it; it turns
    /// towards it as fast as it can, and keeps below the calm water.
    fn steer(&mut self) {
        let slot = self.plan.slots[self.choice.index()];
        let scale = self.plan.scale;
        let guide = &mut self.guide;
        let since = self.time - guide.nudged;
        let nudging = guide.approaching || since.rem_euclid(NUDGE_PERIOD) > NUDGE_PERIOD - NUDGE_WINDOW;
        let radius = if nudging { NEAR } else { ORBIT } * scale;
        let around = (guide.y - slot.y).atan2(guide.x - slot.x) + LEAD;
        let (target_x, target_y) = (slot.x + radius * around.cos(), slot.y + radius * around.sin());
        let distance = (target_x - guide.x).hypot(target_y - guide.y);
        let wanted = (target_y - guide.y).atan2(target_x - guide.x);
        let turn = shortest_turn(guide.heading, wanted).clamp(-MAX_TURN * STEP, MAX_TURN * STEP);
        guide.heading = (guide.heading + turn).rem_euclid(TAU);
        guide.turn += (turn / STEP - guide.turn) * (1.0 - (-TURN_RATE * STEP).exp());
        let speed = between((CRUISE, FAST), smoothstep((distance / scale - 0.4) / 0.6)) * scale;
        guide.speed += (speed - guide.speed) * (1.0 - (-SPEED_RATE * STEP).exp());
        guide.x += guide.heading.cos() * guide.speed * STEP;
        guide.y += guide.heading.sin() * guide.speed * STEP;
        guide.phase =
            (guide.phase + TAU * (BEAT + BEAT_PER_SPEED * guide.speed / scale) * STEP).rem_euclid(TAU);
        // Never under the calm water: the middle of the koi stays below the ceiling.
        let length = GUIDE_LENGTH * scale;
        let middle_x = guide.x - 0.5 * length * guide.heading.cos();
        let middle_y = guide.y - 0.5 * length * guide.heading.sin();
        let ceiling = self.plan.ceiling(self.stage, middle_x, REACH * length);
        guide.y -= (middle_y - ceiling).max(0.0);
        // Nor over the hint: the middle stays above the floor.
        let middle_y = guide.y - 0.5 * length * guide.heading.sin();
        let floor = self.plan.floor(self.stage, middle_x, REACH * length);
        guide.y += (floor - middle_y).max(0.0);
        // Close enough to the petal: it nudges it, and the petal bobs.
        let touch = (guide.x - slot.x).hypot(guide.y - slot.y);
        if touch <= BUMP * scale && self.time - guide.nudged >= COOLDOWN {
            guide.nudged = self.time;
            guide.approaching = false;
            self.nudges[self.choice.index()] = Some(Nudge { time: self.time, direction: guide.heading });
        }
    }

    fn guide_fish(&self) -> Fish {
        let guide = self.guide;
        let scale = self.plan.scale;
        Fish {
            breed: Breed::Kohaku,
            x: guide.x,
            y: guide.y,
            heading: guide.heading,
            length: GUIDE_LENGTH * scale,
            phase: guide.phase,
            amplitude: WAVE + WAVE_PER_SPEED * guide.speed / scale,
            bend: (guide.turn * BEND_PER_TURN).clamp(-MOST_BEND, MOST_BEND),
            depth: GUIDE_DEPTH,
            opacity: 1.0,
        }
    }

    /// A koi that wanders along its path, slipping smoothly below the calm water and above the
    /// hint.
    fn wanderer(&self, path: &Path) -> Fish {
        let scale = self.plan.scale;
        let length = path.length * scale;
        let at = |time: f32| {
            let angle = TAU * time / path.period + path.phase;
            let x = (path.centre.0 + path.radius.0 * angle.sin()) * scale;
            let y = (path.centre.1 + path.radius.1 * (path.ratio * angle + 0.9).sin()) * scale;
            let (reach, softness) = (REACH * length, SOFTNESS * scale);
            let below = soft_min(y, self.plan.ceiling(self.stage, x, reach), softness);
            (x, -soft_min(-below, -self.plan.floor(self.stage, x, reach), softness))
        };
        let lag = 0.05;
        let (before, here, after) = (at(self.time - lag), at(self.time), at(self.time + lag));
        let heading = (after.1 - before.1).atan2(after.0 - before.0);
        let turn = shortest_turn(
            (here.1 - before.1).atan2(here.0 - before.0),
            (after.1 - here.1).atan2(after.0 - here.0),
        ) / lag;
        let speed = (after.0 - before.0).hypot(after.1 - before.1) / (2.0 * lag) / scale;
        Fish {
            breed: path.breed,
            x: here.0 + 0.5 * length * heading.cos(),
            y: here.1 + 0.5 * length * heading.sin(),
            heading,
            length,
            phase: (TAU * (BEAT + BEAT_PER_SPEED * speed) * self.time + path.phase).rem_euclid(TAU),
            amplitude: WAVE + WAVE_PER_SPEED * speed,
            bend: (turn * BEND_PER_TURN).clamp(-MOST_BEND, MOST_BEND),
            depth: path.depth,
            opacity: 1.0,
        }
    }

    /// The rings of the chosen petal: they grow and fade one after the other, centred where the
    /// rings are gliding. While the game starts they fade.
    fn chosen_rings(&self, leaving: f32) -> Vec<Ring> {
        let petal = self.plan.petal;
        (0..RINGS)
            .map(|index| {
                let age = (self.time / RING_PERIOD + f32::from(index) / f32::from(RINGS)).fract();
                Ring {
                    x: self.rings.0,
                    y: self.rings.1,
                    radius: between(RING_SPAN, age) * petal,
                    opacity: RING_OPACITY * (PI * age).sin() * (1.0 - age) * (1.0 - leaving),
                }
            })
            .collect()
    }

    /// The small petal `index` in its cycle: it falls onto free water with a splash of rings,
    /// drifts slowly, turning, and sinks at the end; in the next cycle it falls somewhere else.
    fn drift(&self, index: u8) -> (Drift, Vec<Ring>) {
        let number = f32::from(index);
        let (period, age, cycle) = self.cycle(index);
        let seed = drift_seed(index, cycle);
        let scale = self.plan.scale;
        let size = (DRIFT_SIZE.0 + DRIFT_SIZE.1 * hash(seed + 1)) * scale;
        let direction = TAU * hash(seed + 2);
        let pace = DRIFT_SPEED * scale;
        // Where there is no free water, it does not fall this time.
        let (x, y, falls) =
            self.landing(seed, direction, pace * period).map_or((0.0, 0.0, 0.0), |(x, y)| (x, y, 1.0));
        let drifted = pace * (age - FALL_SECONDS).max(0.0);
        let height = 1.0 - ease_out(age / FALL_SECONDS);
        let opacity = falls * smoothstep(age / 0.5) * smoothstep((period - age) / SINK_SECONDS);
        let drift = Drift {
            x: x + direction.cos() * drifted,
            y: y + direction.sin() * drifted,
            angle: TAU * hash(seed + 3) + (hash(seed + 4) - 0.5) * 0.12 * age,
            size,
            opacity,
            height,
        };
        let mut rings = vec![Ring {
            x: drift.x,
            y: drift.y,
            radius: size * DRIFT_RING * (1.0 + 0.06 * (0.8 * self.time + number).sin()),
            opacity: DRIFT_RING_OPACITY * opacity * (1.0 - height),
        }];
        rings.extend((0..SPLASH_RINGS).filter_map(|ring| {
            let since = age - FALL_SECONDS - SPLASH_GAP * f32::from(ring);
            let life = since / SPLASH_SECONDS;
            (0.0..1.0).contains(&life).then(|| Ring {
                x,
                y,
                radius: size * 1.2 + SPLASH_REACH * scale * ease_out(life),
                opacity: SPLASH_OPACITY * (1.0 - life) * falls,
            })
        }));
        (drift, rings)
    }

    /// Where the small petal with this seed lands: a free place, which stays free while it drifts
    /// `reach` in `direction`; none if no place tried is free.
    fn landing(&self, seed: u32, direction: f32, reach: f32) -> Option<(f32, f32)> {
        let (half_width, half_height) = (self.stage.half_width(), self.stage.half_height());
        let place = |attempt: u32| {
            let x = (2.0 * hash(seed + 10 + 2 * attempt) - 1.0) * half_width;
            let y = (2.0 * hash(seed + 11 + 2 * attempt) - 1.0) * half_height;
            (x, y)
        };
        let room = 0.1 * self.plan.scale;
        (0..TRIES).map(place).find(|(x, y)| {
            self.plan.is_free(self.stage, *x, *y, room)
                && self.plan.is_free(
                    self.stage,
                    x + direction.cos() * reach,
                    y + direction.sin() * reach,
                    room,
                )
        })
    }

    /// A petal of the menu: it sways slowly, bobs when nudged, and brightens when chosen. While
    /// the game starts it sinks and drifts away from the centre.
    fn floater(&self, choice: Choice, leaving: f32) -> Floater {
        let index = choice.index();
        let slot = self.plan.slots[index];
        let number = f32::from(u8::try_from(index).unwrap_or(0));
        let (mut x, mut y) = (slot.x, slot.y);
        let mut angle = slot.angle + SWAY * (TAU * SWAY_HZ * self.time + 1.7 * number).sin();
        let mut size = self.plan.petal;
        if let Some(nudge) = self.nudges[index] {
            let since = self.time - nudge.time;
            let wave = (-since / BOB_DECAY).exp() * (TAU * BOB_HZ * since).sin();
            x += BOB * self.plan.scale * wave * nudge.direction.cos();
            y += BOB * self.plan.scale * wave * nudge.direction.sin();
            angle += BOB_TURN * wave;
            size *= 1.0 + 0.03 * wave;
        }
        let glow = self.glow[index];
        let sink = smoothstep(leaving / 0.6);
        let away = ease_out(leaving / 0.8) * 0.35 * self.plan.scale;
        let (out_x, out_y) = (slot.x, slot.y + 0.3 * self.plan.scale);
        let out = out_x.hypot(out_y).max(f32::EPSILON);
        Floater {
            choice,
            label: choice.label(),
            x: x + out_x / out * away,
            y: y + out_y / out * away,
            angle: angle + 0.5 * sink * if number % 2.0 < 1.0 { 1.0 } else { -1.0 },
            size: size * (1.0 + 0.05 * glow) * (1.0 - 0.25 * sink),
            glow,
            opacity: (1.0 - sink) * (1.0 - 0.5 * self.veil),
            ink: (1.0 - smoothstep(leaving / 0.25)) * (1.0 - 0.5 * self.veil),
        }
    }
}

/// The seed of cycle `cycle` of the small petal `index`: it says where the petal falls.
fn drift_seed(index: u8, cycle: u32) -> u32 {
    u32::from(index) * 7919 + cycle * 104_729
}

/// The smaller of `a` and `b`, with a soft passage `softness` wide: never larger than either.
fn soft_min(a: f32, b: f32, softness: f32) -> f32 {
    a.min(b) - softness * (-(a - b).abs() / softness).exp().ln_1p()
}

/// A number from 0 to 1 that looks random, the same for the same `seed`.
fn hash(seed: u32) -> f32 {
    let mut value = seed.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    value ^= value >> 16;
    value = value.wrapping_mul(0x7FEB_352D);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846C_A68B);
    value ^= value >> 16;
    f32::from(u16::try_from(value >> 16).unwrap_or(0)) / 65536.0
}

#[cfg(test)]
mod tests;
