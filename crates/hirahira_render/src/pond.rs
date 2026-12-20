//! The title screen drawn: the pond (ADR 0028).
//!
//! The pond says what is where ([`PondView`], in pond units); here every element becomes a
//! [`Figure`], a quad in which `pond.wgsl` draws one analytic shape in the figure's own units: the
//! water with its caustics, the koi and their shadows, the ripple rings, the lily pads, the lotus
//! bud, the petals and their shadows, the seal. There are no images: everything is vector, sharp at
//! every size. The words are EB Garamond letters, like the menu's (ADR 0021).
//!
//! The order is the order of the layers: the water, the shadows of the koi on the deeper water,
//! the koi, the ripples on the surface, the pads and the lotus, the small petals and the large ones
//! of the menu, then the words and, last, the seal and the veil that dims the pond.

use hirahira_game::{Drift, Fish, Floater, Lotus, Pad, Plan, PondView, Ring, Stage};

use crate::bytes;
use crate::font::CAP_HEIGHT;
use crate::font::UNITS_PER_EM;
use crate::layout::Rect;
use crate::text::{self, Align, Ink, Letter};

/// What the shader draws in a figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Motif {
    /// The water: local units from -1 to 1 across the window.
    Water,
    /// The shadow of a koi on the deeper water.
    Shadow,
    /// A koi: local units are its length, the head at the origin, pointing to +x.
    Koi,
    /// A ripple ring: local units are its radius.
    Ring,
    /// A lily pad: local units are its radius, the notch towards +x.
    Pad,
    /// The lotus bud: local units are its radius.
    Lotus,
    /// A sakura petal: local units are half its length, the notch towards +x.
    Petal,
    /// A soft shadow under a pad or a petal: local units are its radius.
    Shade,
    /// The seal with 花: local units are half its side.
    Seal,
    /// The veil that dims the whole pond.
    Veil,
}

impl Motif {
    /// The number the shader knows the motif by.
    #[must_use]
    pub const fn code(self) -> u32 {
        self as u32
    }
}

/// A figure of the pond: a quad, and the parameters of the shape the shader draws in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    /// Where the local origin is, in normalised device coordinates.
    pub centre: [f32; 2],
    /// Where the local vector (1, 0) goes, in normalised device coordinates.
    pub axis_x: [f32; 2],
    /// Where the local vector (0, 1) goes.
    pub axis_y: [f32; 2],
    /// The corner of the quad with the smallest local coordinates.
    pub low: [f32; 2],
    /// The corner with the largest.
    pub high: [f32; 2],
    /// What is drawn.
    pub motif: Motif,
    /// The first parameters of the shape.
    pub a: [f32; 4],
    /// More parameters of the shape.
    pub b: [f32; 4],
    /// The offset of the grain, two free values and the opacity.
    pub c: [f32; 4],
}

impl Figure {
    /// The size of a figure in the GPU buffer.
    pub const SIZE: usize = 23 * 4;

    /// The bytes to copy into the GPU buffer, in the shader's order.
    pub fn write(&self, out: &mut Vec<u8>) {
        let ([cx, cy], [xx, xy], [yx, yy]) = (self.centre, self.axis_x, self.axis_y);
        let ([lx, ly], [hx, hy]) = (self.low, self.high);
        let ([a0, a1, a2, a3], [b0, b1, b2, b3], [c0, c1, c2, c3]) = (self.a, self.b, self.c);
        // The motif is a whole number: its bits go as they are, in the place of a float.
        let motif = f32::from_bits(self.motif.code());
        bytes::put(
            out,
            [cx, cy, xx, xy, yx, yy, lx, ly, hx, hy, a0, a1, a2, a3, b0, b1, b2, b3, c0, c1, c2, c3, motif],
        );
    }
}

/// Everything the pond draws in a frame, in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    /// The water and everything on it and under it.
    pub under: Vec<Figure>,
    /// The words of the petals, the title, the line below it and the hint.
    pub letters: Vec<Letter>,
    /// The seal, and the veil over everything.
    pub over: Vec<Figure>,
}

/// The paper colour of the title, warm: #F1E8DA.
const PAPER: [f32; 3] = [0.945, 0.91, 0.855];
/// The ink of the words on the petals: a deep plum.
const PLUM: [f32; 3] = [0.34, 0.16, 0.22];
/// How visible the line below the title and the hint are, compared with the title.
const SUBTITLE_OPACITY: f32 = 0.78;
/// The hint is nearly as clear as the title: it must be read, on the darkest water of the pond.
const HINT_OPACITY: f32 = 0.9;
/// The extra space between the letters, in em: the title, the line below it, the hint, the
/// petals.
const TITLE_TRACKING: f32 = 0.04;
const SUBTITLE_TRACKING: f32 = 0.08;
const HINT_TRACKING: f32 = 0.02;
const LABEL_TRACKING: f32 = 0.02;
/// The ink of a petal's word, resting and chosen.
const LABEL_INK: (f32, f32) = (0.74, 0.92);
/// The seal: its side in ems of the title, how far from the end of the title, and how high its top
/// is, in cap heights.
pub const SEAL_SIDE: f32 = 0.36;
/// How far the seal is from the end of the title, in ems of the title.
pub const SEAL_GAP: f32 = 0.16;
/// The soft shade behind the hint, which keeps the caustics from lighting the water under it: how
/// far it reaches beyond the band, how soft it is and how dark.
const HINT_SHADE: (f32, f32) = (1.15, 2.6);
const HINT_SHADE_SOFT: f32 = 0.9;
const HINT_SHADE_OPACITY: f32 = 0.55;
/// The caustics' strength.
const CAUSTICS: f32 = 1.0;
/// The quad of a koi, in its lengths: from the tip of the tail to just beyond the head, and how
/// far to the sides beyond the swing of the spine.
const KOI_BACK: f32 = 1.2;
const KOI_FRONT: f32 = 0.08;
const KOI_SIDE: f32 = 0.32;
/// The spine reaches this far behind the head, in lengths: the tip of the tail.
const KOI_TAIL: f32 = 1.15;
/// How far the shadow of a koi falls, towards the bottom right, in lengths: just below the surface
/// and deep.
const SHADOW_DROP: (f32, f32) = (0.05, 0.16);
/// How soft the shadow of a koi is, in lengths, just below the surface and deep.
const SHADOW_BLUR: (f32, f32) = (0.025, 0.06);
/// The shadows of the pads and of the petals: how far, how soft and how dark.
const SHADE_DROP: f32 = 0.06;
const SHADE_SOFT: f32 = 0.22;
const PAD_SHADE: f32 = 0.42;
const PETAL_SHADE: f32 = 0.4;
/// A petal's shadow is as wide as the petal, relatively.
const PETAL_SHADE_WIDTH: f32 = 0.62;
/// How far above the water a falling petal starts, for its shadow, in its lengths.
const FALL_HEIGHT: f32 = 1.6;
/// The quad around a ring, in radii: room for the crest and the trough.
const RING_ROOM: f32 = 1.12;
/// The width of a ring's line, in pond units.
const RING_WIDTH: f32 = 0.0032;
/// The quad around a petal, in half lengths.
const PETAL_ROOM: [f32; 2] = [1.08, 0.8];

/// The pond of `view` in the window `window`.
#[must_use]
pub fn draw(window: Rect, view: &PondView) -> Drawing {
    let stage = Stage { width: window.width, height: window.height };
    let place = Place { stage };
    let presence = view.presence.clamp(0.0, 1.0);
    let mut drawing = Drawing::default();
    let under = &mut drawing.under;
    under.push(water(stage, view.time, presence));
    for (index, fish) in view.koi.iter().enumerate() {
        under.push(koi(&place, fish, index, presence, true));
    }
    for (index, fish) in view.koi.iter().enumerate() {
        under.push(koi(&place, fish, index, presence, false));
    }
    under.extend(view.rings.iter().map(|ring| ripple(&place, ring, presence)));
    under.push(hint_shade(&place, &view.plan, view.words * presence));
    for pad in &view.plan.pads {
        under.push(place.shade((pad.x, pad.y), (pad.radius, pad.radius), 0.0, PAD_SHADE * presence));
        under.push(lily(&place, pad, presence));
    }
    under.push(lotus(&place, &view.plan.lotus, presence));
    for (index, drift) in view.drifts.iter().enumerate() {
        under.extend(small_petal(&place, drift, index, presence));
    }
    for (index, floater) in view.floaters.iter().enumerate() {
        under.extend(menu_petal(&place, floater, index, presence));
    }
    drawing.letters = words(stage, view, presence);
    let words_opacity = view.words * presence;
    if words_opacity > 0.0 {
        drawing.over.push(seal(&place, &view.plan, words_opacity));
    }
    if view.veil > 0.0 {
        drawing.over.push(Figure {
            motif: Motif::Veil,
            c: [0.0, 0.0, 0.0, view.veil.min(1.0) * presence],
            ..screen()
        });
    }
    drawing
}

/// Where the seal is, in pond units: its centre and half its side. It sits to the right of the
/// title, with its top level with the top of the capitals.
#[must_use]
pub fn seal_place(plan: &Plan) -> ([f32; 2], f32) {
    let title = plan.title;
    let width = text::Line::new(Plan::TITLE, TITLE_TRACKING).width * title.size;
    let half = SEAL_SIDE * title.size / 2.0;
    let x = title.x + width / 2.0 + SEAL_GAP * title.size + half;
    let top = title.y + CAP_HEIGHT / UNITS_PER_EM * title.size;
    ([x, top - half], half)
}

/// The whole window, with local units from -1 to 1.
const fn screen() -> Figure {
    Figure {
        centre: [0.0, 0.0],
        axis_x: [1.0, 0.0],
        axis_y: [0.0, 1.0],
        low: [-1.0, -1.0],
        high: [1.0, 1.0],
        motif: Motif::Water,
        a: [0.0; 4],
        b: [0.0; 4],
        c: [0.0; 4],
    }
}

fn water(stage: Stage, time: f32, presence: f32) -> Figure {
    Figure {
        a: [stage.half_width(), stage.half_height(), time, CAUSTICS],
        c: [0.0, 0.0, 0.0, presence],
        ..screen()
    }
}

/// From pond units to the quads of the figures.
struct Place {
    stage: Stage,
}

impl Place {
    /// A figure with its local origin at the point `at` of the pond, turned by `angle` and with
    /// `scale` pond units per local unit across and along; the quad from `low` to `high`.
    fn figure(
        &self,
        (at, angle, scale): ((f32, f32), f32, (f32, f32)),
        (low, high): ([f32; 2], [f32; 2]),
        motif: Motif,
    ) -> Figure {
        let stage = self.stage;
        let unit = stage.unit();
        let (to_x, to_y) = (2.0 * unit / stage.width, 2.0 * unit / stage.height);
        let (sin, cos) = angle.sin_cos();
        Figure {
            centre: [at.0 * to_x, at.1 * to_y],
            axis_x: [cos * scale.0 * to_x, sin * scale.0 * to_y],
            axis_y: [-sin * scale.1 * to_x, cos * scale.1 * to_y],
            low,
            high,
            motif,
            a: [0.0; 4],
            b: [0.0; 4],
            c: [0.0; 4],
        }
    }

    /// A soft shadow under something of half sizes `size` at `at`, turned by `angle`, a little
    /// towards the bottom right.
    fn shade(&self, at: (f32, f32), size: (f32, f32), angle: f32, opacity: f32) -> Figure {
        let drop = SHADE_DROP * size.0.max(size.1);
        let room = 1.0 + 2.0 * SHADE_SOFT;
        Figure {
            a: [SHADE_SOFT, 0.0, 0.0, 0.0],
            c: [0.0, 0.0, 0.0, opacity],
            ..self.figure(
                ((at.0 + drop, at.1 - drop), angle, size),
                ([-room, -room], [room, room]),
                Motif::Shade,
            )
        }
    }
}

/// A koi, or its shadow: further and softer the deeper it swims.
fn koi(place: &Place, fish: &Fish, index: usize, presence: f32, shadow: bool) -> Figure {
    let swing = KOI_TAIL * KOI_TAIL * (fish.amplitude.abs() + fish.bend.abs());
    let blur = between(SHADOW_BLUR, fish.depth);
    let room = if shadow { blur * 2.0 } else { 0.02 };
    let side = KOI_SIDE + swing + room;
    let quad = ([-KOI_BACK - room, -side], [KOI_FRONT + room, side]);
    let drop = if shadow { between(SHADOW_DROP, fish.depth) * fish.length } else { 0.0 };
    let at = (fish.x + drop, fish.y - drop);
    let motif = if shadow { Motif::Shadow } else { Motif::Koi };
    #[allow(clippy::cast_precision_loss, reason = "a handful of koi")]
    let seed = index as f32;
    Figure {
        a: [breed(fish), fish.phase, fish.amplitude, fish.bend],
        b: [fish.depth, fish.heading, blur, 0.0],
        c: [seed * 1.7, 0.0, 0.0, fish.opacity * presence],
        ..place.figure((at, fish.heading, (fish.length, fish.length)), quad, motif)
    }
}

#[allow(clippy::cast_precision_loss, reason = "four varieties")]
fn breed(fish: &Fish) -> f32 {
    fish.breed.index() as f32
}

/// A soft pool of shade behind the hint, as wide as the line: no bar, no edge.
fn hint_shade(place: &Place, plan: &Plan, opacity: f32) -> Figure {
    let band = plan.hint_band;
    let size = (band.half_width * HINT_SHADE.0, band.half_height * HINT_SHADE.1);
    let room = 1.0 + 2.0 * HINT_SHADE_SOFT;
    Figure {
        a: [HINT_SHADE_SOFT, 0.0, 0.0, 0.0],
        c: [0.0, 0.0, 0.0, HINT_SHADE_OPACITY * opacity],
        ..place.figure(((band.x, band.y), 0.0, size), ([-room, -room], [room, room]), Motif::Shade)
    }
}

fn ripple(place: &Place, ring: &Ring, presence: f32) -> Figure {
    let radius = ring.radius.max(1e-3);
    Figure {
        a: [RING_WIDTH / radius, 0.0, 0.0, 0.0],
        c: [0.0, 0.0, 0.0, ring.opacity * presence],
        ..place.figure(
            ((ring.x, ring.y), 0.0, (radius, radius)),
            ([-RING_ROOM; 2], [RING_ROOM; 2]),
            Motif::Ring,
        )
    }
}

fn lily(place: &Place, pad: &Pad, presence: f32) -> Figure {
    let room = 1.08;
    Figure {
        a: [pad.seed, pad.notch, 0.0, 0.0],
        c: [pad.seed * 0.7, 0.0, 0.0, presence],
        ..place.figure(
            ((pad.x, pad.y), pad.notch, (pad.radius, pad.radius)),
            ([-room; 2], [room; 2]),
            Motif::Pad,
        )
    }
}

fn lotus(place: &Place, lotus: &Lotus, presence: f32) -> Figure {
    let room = 1.05;
    Figure {
        a: [0.0, lotus.angle, 0.0, 0.0],
        c: [0.3, 0.0, 0.0, presence],
        ..place.figure(
            ((lotus.x, lotus.y), lotus.angle, (lotus.radius, lotus.radius)),
            ([-room; 2], [room; 2]),
            Motif::Lotus,
        )
    }
}

/// A small petal on the water, or falling onto it: while it falls it is larger, softer and its
/// shadow further away.
fn small_petal(place: &Place, drift: &Drift, index: usize, presence: f32) -> [Figure; 2] {
    let height = drift.height.clamp(0.0, 1.0);
    let size = drift.size * (1.0 + 0.7 * height);
    let opacity = drift.opacity * presence;
    let drop = FALL_HEIGHT * drift.size * height;
    let shadow = place.shade(
        (drift.x + drop, drift.y - drop),
        (size, size * PETAL_SHADE_WIDTH),
        drift.angle,
        PETAL_SHADE * opacity * (1.0 - 0.6 * height),
    );
    #[allow(clippy::cast_precision_loss, reason = "a handful of petals")]
    let seed = index as f32;
    let petal = Figure {
        a: [0.0, 0.0, seed * 2.3, height],
        b: [drift.angle, 0.5, 0.0, 0.0],
        c: [seed * 0.9, 0.0, 0.0, opacity],
        ..place.figure(((drift.x, drift.y), drift.angle, (size, size)), petal_room(), Motif::Petal)
    };
    [shadow, petal]
}

/// A large petal of the menu, with its shadow.
fn menu_petal(place: &Place, floater: &Floater, index: usize, presence: f32) -> [Figure; 2] {
    let opacity = floater.opacity * presence;
    let size = floater.size;
    let shadow = place.shade(
        (floater.x, floater.y),
        (size, size * PETAL_SHADE_WIDTH),
        floater.angle,
        PETAL_SHADE * opacity,
    );
    #[allow(clippy::cast_precision_loss, reason = "a handful of petals")]
    let seed = index as f32;
    let petal = Figure {
        a: [floater.glow.clamp(0.0, 1.0), 1.0, 5.0 + seed * 3.1, 0.0],
        b: [floater.angle, 1.0, 0.0, 0.0],
        c: [seed * 1.3 + 0.5, 0.0, 0.0, opacity],
        ..place.figure(((floater.x, floater.y), floater.angle, (size, size)), petal_room(), Motif::Petal)
    };
    [shadow, petal]
}

const fn petal_room() -> ([f32; 2], [f32; 2]) {
    ([-PETAL_ROOM[0], -PETAL_ROOM[1]], PETAL_ROOM)
}

fn seal(place: &Place, plan: &Plan, opacity: f32) -> Figure {
    let ([x, y], half) = seal_place(plan);
    let room = 1.05;
    Figure {
        c: [0.8, 0.0, 0.0, opacity],
        ..place.figure(((x, y), 0.0, (half, half)), ([-room; 2], [room; 2]), Motif::Seal)
    }
}

/// The words: the word of every petal, on it; the title, the line below it and the hint.
fn words(stage: Stage, view: &PondView, presence: f32) -> Vec<Letter> {
    let unit = stage.unit();
    let plan = &view.plan;
    let mut letters = Vec::new();
    for floater in &view.floaters {
        let size = plan.label * floater.size / plan.petal.max(1e-3) * unit;
        // The word is centred on the petal: its baseline half an x-height below the centre.
        let [x, y] = stage.pixel(floater.x, floater.y);
        let ink = Ink {
            size,
            tracking: LABEL_TRACKING,
            colour: PLUM,
            opacity: between(LABEL_INK, floater.glow.clamp(0.0, 1.0)) * floater.ink * presence,
        };
        letters.extend(text::write(floater.label, [x, y + 0.23 * size], Align::Centre, ink));
    }
    let opacity = view.words * presence;
    let lines = [
        (Plan::TITLE, plan.title, TITLE_TRACKING, 1.0),
        (Plan::SUBTITLE, plan.subtitle, SUBTITLE_TRACKING, SUBTITLE_OPACITY),
        (Plan::HINT, plan.hint, HINT_TRACKING, HINT_OPACITY),
    ];
    for (line, words, tracking, share) in lines {
        let ink = Ink { size: words.size * unit, tracking, colour: PAPER, opacity: opacity * share };
        letters.extend(text::write(line, stage.pixel(words.x, words.y), Align::Centre, ink));
    }
    letters.retain(|letter| letter.opacity > 0.0);
    letters
}

/// A value between `low` and `high`: `t` goes from 0 to 1.
fn between((low, high): (f32, f32), t: f32) -> f32 {
    low + (high - low) * t
}

#[cfg(test)]
mod tests;
