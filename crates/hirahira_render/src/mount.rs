//! The field mounted as a hanging scroll (kakejiku) and the panel as a votive tablet (ema), all
//! drawn by the code (ADR 0016).
//!
//! The surfaces (silk with the season's motif, golden strips, rod, roller and knobs, field veil,
//! tablet, preview slots, haze) are quads filled by a distance-field shader, `mount.wgsl`: here
//! only their places, colours and parameters are decided. The hand-drawn marks (cords, knot,
//! divider, digits) are strokes of [`ink`]. Below the score, the "HI" of the high scores (ADR 0027)
//! is written in EB Garamond, small and faint.
//!
//! Everything is faint on purpose: the blossoms remain the most contrasted thing on the screen. The
//! sizes are in field cells.

use hirahira_game::Background;

use crate::bytes;
use crate::digits;
use crate::ink::{self, Mark, Stroke};
use crate::layout::{Layout, Rect};
use crate::text::{self, Align, Ink, Letter};
use hirahira_garden::Rgb;

/// A quad of the mounting, filled by the shader according to its [`Kind`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ornament {
    /// The centre, in normalised device coordinates.
    pub centre: [f32; 2],
    /// Half the sides, in normalised device coordinates.
    pub half: [f32; 2],
    /// Half the sides, in pixels: the shader works in pixels from the centre, y downwards.
    pub size: [f32; 2],
    /// What it draws.
    pub kind: Kind,
    /// The side of a cell, in pixels: the scale of the motifs and the shadows.
    pub cell: f32,
    /// Half the sides of the shape, in pixels, and two measures that depend on the kind.
    pub shape: [f32; 4],
    /// Other measures that depend on the kind.
    pub extra: [f32; 4],
    /// The main colour in sRGB and its opacity.
    pub colour: [f32; 4],
    /// The secondary colour and its opacity.
    pub accent: [f32; 4],
    /// How much to fade the colour towards the greys, from 0 to 1: when paused.
    pub grey: f32,
    /// How visible it is, from 0 to 1: the tablet almost vanishes while the menu is open.
    pub opacity: f32,
}

/// What an [`Ornament`] draws. The number is the one the shader reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The silk around the field, with the motif, the sky, the golden strips and hairlines.
    /// `shape.zw`: half the sides of the field; `extra`: the vertical offset of the field from the
    /// centre, the two motifs and how visible the second one is.
    Silk = 0,
    /// The veil inside the field, with the column threads. `extra.x`: the columns.
    Veil = 1,
    /// The rod at the top and the roller at the bottom, lacquered.
    Rod = 2,
    /// A knob of the roller.
    Knob = 3,
    /// The tablet: `shape.zw` the little roof and the radius of the bottom corners; `extra.xy` the
    /// hole from the top and the thickness of the little roof.
    Ema = 4,
    /// A recessed seat in the wood. `shape.z`: the radius of the corners.
    Niche = 5,
    /// The haze that fades out the hidden row, above the blossoms.
    Mist = 6,
    /// The menu paper (washi), with a wash of the season's colour on the chosen row.
    /// `extra.xy`: the centre of the wash from the centre of the paper, downwards, and half its
    /// height.
    Paper = 7,
}

impl Ornament {
    /// The size of an ornament in the GPU buffer.
    pub const SIZE: usize = 26 * 4;

    /// The bytes to copy into the GPU buffer, in the shader's order.
    pub fn write(&self, out: &mut Vec<u8>) {
        let ([cx, cy], [hx, hy], [sx, sy]) = (self.centre, self.half, self.size);
        let ([p0, p1, p2, p3], [e0, e1, e2, e3]) = (self.shape, self.extra);
        let ([c0, c1, c2, c3], [a0, a1, a2, a3]) = (self.colour, self.accent);
        let kind = f32::from(self.kind as u8);
        bytes::put(
            out,
            [
                cx,
                cy,
                hx,
                hy,
                sx,
                sy,
                kind,
                self.cell,
                p0,
                p1,
                p2,
                p3,
                e0,
                e1,
                e2,
                e3,
                c0,
                c1,
                c2,
                c3,
                a0,
                a1,
                a2,
                a3,
                self.grey,
                self.opacity,
            ],
        );
    }

    /// An ornament of kind `kind` for the shape `rect`, with a margin `pad` for shadows and bleeds.
    pub(crate) fn new(layout: &Layout, kind: Kind, rect: Rect, pad: f32) -> Self {
        let window = layout.window;
        let (half_width, half_height) = (rect.width / 2.0, rect.height / 2.0);
        let size = [half_width + pad, half_height + pad];
        let (x, y) = (rect.x + half_width, rect.y + half_height);
        Self {
            centre: [x * 2.0 / window.width - 1.0, 1.0 - y * 2.0 / window.height],
            half: [size[0] * 2.0 / window.width, size[1] * 2.0 / window.height],
            size,
            kind,
            cell: layout.cell,
            shape: [half_width, half_height, 0.0, 0.0],
            extra: [0.0; 4],
            colour: [0.0; 4],
            accent: [0.0; 4],
            grey: 0.0,
            opacity: 1.0,
        }
    }
}

/// The colours of the scene: those of the season, blended from the previous one during the change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Colours {
    pub(crate) silk: [f32; 3],
    pub(crate) glow: [f32; 3],
    pub(crate) cord: [f32; 3],
    pub(crate) veil: [f32; 3],
    /// The previous motif, the new one and how visible the new one is.
    pub(crate) motifs: [f32; 3],
    /// The season's light, which warms or cools the wood like the blossoms.
    pub(crate) tint: [f32; 3],
}

impl Colours {
    pub(crate) fn of(background: &Background) -> Self {
        // The colours and the motif of the scroll come from the catalogue, season by season (ADR 0022).
        let (before, after, mix) =
            (background.previous.set().dress, background.season.set().dress, background.mix);
        let blend = |from: Rgb, to: Rgb| {
            core::array::from_fn(|channel| {
                let (from, to) = (f32::from(from[channel]), f32::from(to[channel]));
                (from + (to - from) * mix) / 255.0
            })
        };
        Self {
            silk: blend(before.silk, after.silk),
            glow: blend(before.glow, after.glow),
            cord: blend(before.cord, after.cord),
            veil: blend(before.veil, after.veil),
            motifs: [f32::from(before.motif as u8), f32::from(after.motif as u8), mix],
            tint: background.tint,
        }
    }
}

/// The silk is veiled: it lets a little of the garden through.
const SILK_OPACITY: f32 = 0.62;
/// The field veil: it darkens the garden like the earlier panel, with the season's tint.
const VEIL_OPACITY: f32 = 0.38;
/// The light of the scroll's sky.
const GLOW_OPACITY: f32 = 0.3;
/// The haze on the hidden row, at its densest point.
const MIST_OPACITY: f32 = 0.42;
/// The wood of the tablet: light but not white, slightly veiled.
const WOOD: [f32; 3] = [0.7, 0.62, 0.52];
const WOOD_OPACITY: f32 = 0.95;
/// The little roof, darker.
const ROOF: [f32; 3] = [0.45, 0.32, 0.25];
/// The preview slots, recessed: the shaded wood.
const NICHE: [f32; 3] = [0.46, 0.37, 0.3];
const NICHE_OPACITY: f32 = 0.55;
/// The sumi ink of the digits and the divider: a warm black, denser at the start of the stroke.
pub(crate) const INK: [f32; 3] = [0.15, 0.11, 0.09];
pub(crate) const INK_DARK: [f32; 3] = [0.07, 0.05, 0.04];
const INK_OPACITY: f32 = 0.88;
pub(crate) const INK_GRAIN: f32 = 0.55;
pub(crate) const INK_RIM: f32 = 0.5;
/// The matt gold of the little flower's button.
const GOLD: [f32; 3] = [0.82, 0.71, 0.45];

/// How far the silk extends around the field: at the sides, at the top (the sky) and at the bottom.
const MOUNT_SIDE: f32 = 0.28;
const MOUNT_TOP: f32 = 0.62;
const MOUNT_BOTTOM: f32 = 0.3;
/// The margin of the silk quads, for the shadow.
const SILK_PAD: f32 = 0.3;
/// The rod at the top: how far it juts out from the silk, how tall it is and where it sits above
/// the silk.
const ROD_OVERHANG: f32 = 0.06;
pub(crate) const ROD_HEIGHT: f32 = 0.11;
/// The roller at the bottom: where it sits below the field, how tall it is and how far it juts out.
pub(crate) const ROLLER_TOP: f32 = 0.25;
pub(crate) const ROLLER_HEIGHT: f32 = 0.15;
const ROLLER_OVERHANG: f32 = 0.02;
/// The knobs at the ends of the roller.
const KNOB_WIDTH: f32 = 0.19;
const KNOB_HEIGHT: f32 = 0.26;
/// The margin of the small quads, for the shadow.
pub(crate) const SMALL_PAD: f32 = 0.08;
/// The haze descends this far into the field.
const MIST_DEPTH: f32 = 0.3;

/// The tablet: how far it juts out at the sides of the panel, the little roof, the radius of the
/// bottom corners, the hole from the top and the thickness of the little roof.
const EMA_SIDE: f32 = 0.14;
const EMA_ROOF: f32 = 0.55;
const EMA_RADIUS: f32 = 0.08;
const EMA_HOLE: f32 = 0.4;
const EMA_BAND: f32 = 0.15;
const EMA_PAD: f32 = 0.25;
/// Where the slots start, from the top of the panel.
const SLOTS_TOP: f32 = 0.35;
/// The slots: the centre of the blossoms, the centre of the pivot and of the satellite, the scale,
/// and the recessed box (x, y, width, height), all from the top left of the slots.
const SLOTS: [([f32; 4], [f32; 4]); 2] =
    [([0.99, 1.95, 1.05, 0.9], [0.42, 0.42, 1.14, 2.16]), ([2.28, 2.09, 1.39, 0.7], [1.8, 0.9, 0.96, 1.68])];
const NICHE_RADIUS: f32 = 0.2;
/// The divider and the score, from the top of the panel.
const DIVIDER: f32 = 3.2;
const SCORE_TOP: f32 = 3.45;
const SCORE_HEIGHT: f32 = 0.62;
/// The "HI" below the score: its baseline from the top of the panel, how tall an em is, the space
/// between the letters and how full the ink is.
const HI_BASELINE: f32 = 4.42;
const HI_SIZE: f32 = 0.3;
const HI_TRACKING: f32 = 0.04;
const HI_OPACITY: f32 = 0.62;

/// The cords: thickness, and how far above the window they are knotted.
const CORD_WIDTH: f32 = 0.028;
const KNOT_WIDTH: f32 = 0.034;
pub(crate) const CORD_TOP: f32 = 0.2;
/// How far above the bottom of the tablet the scroll's cord is tied, when it hangs from it.
const HOOK_DEPTH: f32 = 0.05;

/// The parts of the scroll and of the tablet below the blossoms, in the order to draw them: the
/// silk, the veil, the rod, the roller and its two knobs, the tablet and its two niches.
#[must_use]
pub fn behind(layout: &Layout, background: &Background) -> [Ornament; 9] {
    let colours = Colours::of(background);
    let cell = layout.cell;
    let board = layout.board;

    let mut veil = Ornament::new(layout, Kind::Veil, board, 0.0);
    veil.extra[0] = f32::from(hirahira_core::COLUMNS);
    veil.colour = with(colours.veil, VEIL_OPACITY);
    veil.accent = with(colours.glow, 1.0);

    let roller_top = board.y + board.height + ROLLER_TOP * cell;
    let [silk, rod, roller, left, right] = scroll(layout, &colours, board, roller_top);
    let small = SMALL_PAD * cell;

    let tint = colours.tint;
    let mut ema = Ornament::new(layout, Kind::Ema, ema(layout), EMA_PAD * cell);
    ema.shape[2..].copy_from_slice(&[EMA_ROOF * cell, EMA_RADIUS * cell]);
    ema.extra = [EMA_HOLE * cell, EMA_BAND * cell, 0.0, 0.0];
    ema.colour = with(multiply(WOOD, tint), WOOD_OPACITY);
    ema.accent = with(multiply(ROOF, tint), 1.0);
    let [first, second] = SLOTS.map(|(_, [x, y, width, height])| {
        let (left, top) = slots_origin(layout);
        let rect = Rect { x: left + x * cell, y: top + y * cell, width: width * cell, height: height * cell };
        let mut niche = Ornament::new(layout, Kind::Niche, rect, small);
        niche.shape[2] = NICHE_RADIUS * cell;
        niche.colour = with(multiply(NICHE, tint), NICHE_OPACITY);
        niche
    });
    [silk, veil, rod, roller, left, right, ema, first, second]
}

/// A scroll hung around `hole`: the silk with the motif, the sky and the golden strips, the rod at
/// the top, the roller with its upper edge at `roller_top` and its two knobs.
pub(crate) fn scroll(layout: &Layout, colours: &Colours, hole: Rect, roller_top: f32) -> [Ornament; 5] {
    let cell = layout.cell;
    let outer = around(hole, cell);
    let mut silk = Ornament::new(layout, Kind::Silk, outer, SILK_PAD * cell);
    let hole_offset = (hole.y + hole.height / 2.0) - (outer.y + outer.height / 2.0);
    silk.shape[2..].copy_from_slice(&[hole.width / 2.0, hole.height / 2.0]);
    silk.extra = [hole_offset, colours.motifs[0], colours.motifs[1], colours.motifs[2]];
    silk.colour = with(colours.silk, SILK_OPACITY);
    silk.accent = with(colours.glow, GLOW_OPACITY);

    let rod = Rect {
        x: outer.x - ROD_OVERHANG * cell,
        y: outer.y - ROD_HEIGHT * cell,
        width: outer.width + 2.0 * ROD_OVERHANG * cell,
        height: ROD_HEIGHT * cell,
    };
    let roller = Rect {
        x: outer.x - ROLLER_OVERHANG * cell,
        y: roller_top,
        width: outer.width + 2.0 * ROLLER_OVERHANG * cell,
        height: ROLLER_HEIGHT * cell,
    };
    let knob = |x: f32| Rect {
        x,
        y: roller.y + (roller.height - KNOB_HEIGHT * cell) / 2.0,
        width: KNOB_WIDTH * cell,
        height: KNOB_HEIGHT * cell,
    };
    let small = SMALL_PAD * cell;
    [
        silk,
        Ornament::new(layout, Kind::Rod, rod, small),
        Ornament::new(layout, Kind::Rod, roller, small),
        Ornament::new(layout, Kind::Knob, knob(roller.x - KNOB_WIDTH * cell), small),
        Ornament::new(layout, Kind::Knob, knob(roller.x + roller.width), small),
    ]
}

/// The haze that fades out the hidden row: the blossoms that enter emerge from the silk instead of
/// popping out of a straight line. It goes above the blossoms of the field.
#[must_use]
pub fn mist(layout: &Layout, background: &Background) -> Ornament {
    let board = layout.board;
    let rect = Rect { x: board.x, y: board.y, width: board.width, height: MIST_DEPTH * layout.cell };
    let mut mist = Ornament::new(layout, Kind::Mist, rect, 0.0);
    mist.colour = with(Colours::of(background).glow, MIST_OPACITY);
    mist
}

/// Where one of the next pairs sits, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// The centre of the two blossoms, horizontally.
    pub x: f32,
    /// The centre of the pivot.
    pub pivot: f32,
    /// The centre of the satellite, above the pivot.
    pub satellite: f32,
    /// The scale of the blossoms: the pair after is smaller.
    pub scale: f32,
}

/// The slots of the next two pairs, each in its recess of the tablet.
#[must_use]
pub fn slots(layout: &Layout) -> [Slot; 2] {
    let (left, top) = slots_origin(layout);
    let cell = layout.cell;
    SLOTS.map(|([x, pivot, satellite, scale], _)| Slot {
        x: left + x * cell,
        pivot: top + pivot * cell,
        satellite: top + satellite * cell,
        scale,
    })
}

/// The scroll's cord: to a nail above the window. When the tablet sits above the field, the scroll
/// hangs from the bottom of the tablet.
pub fn scroll_marks(layout: &Layout, background: &Background) -> impl Iterator<Item = Mark> {
    let cell = layout.cell;
    let tablet = ema(layout);
    let hook =
        if layout.is_stacked() { tablet.y + tablet.height - HOOK_DEPTH * cell } else { -CORD_TOP * cell };
    hanging_cord(layout, around(layout.board, cell), hook, Colours::of(background).cord)
}

/// The hand-drawn marks of the tablet, given one by one to `mark`: the cord and the knot, the
/// divider with the season's little flower and the score. First the cords, then the brush strokes.
pub fn tablet_marks(layout: &Layout, background: &Background, score: u32, mut mark: impl FnMut(Mark)) {
    let colours = Colours::of(background);
    let cell = layout.cell;
    let tablet = ema(layout);

    // The tablet's cord, from the hole in the same way.
    let hole = [tablet.x + tablet.width / 2.0, tablet.y + EMA_HOLE * cell];
    for side in [-1.0, 1.0] {
        let start = [hole[0] + side * 0.03 * cell, hole[1]];
        let control = [hole[0] + side * 0.1 * cell, tablet.y - 0.2 * cell];
        let end = [hole[0] + side * 0.04 * cell, -CORD_TOP * cell];
        ink::cord(|t| ink::quadratic(start, control, end, t), 16, CORD_WIDTH * cell, colours.cord)
            .for_each(&mut mark);
    }

    // The knot: two loops, two tails and the tight knot in the middle.
    let width = KNOT_WIDTH * cell;
    for side in [-1.0_f32, 1.0] {
        let centre = [hole[0] + side * 0.2 * cell, hole[1] + 0.02 * cell];
        let (sin, cos) = (side * 0.25).sin_cos();
        let loop_at = |t: f32| {
            let (y, x) = (t * core::f32::consts::TAU).sin_cos();
            let (x, y) = (x * 0.17 * cell, y * 0.08 * cell);
            [centre[0] + x * cos - y * sin, centre[1] + x * sin + y * cos]
        };
        ink::cord(loop_at, 20, width, colours.cord).for_each(&mut mark);
        let start = [hole[0] + side * 0.04 * cell, hole[1] + 0.06 * cell];
        let control = [hole[0] + side * 0.1 * cell, hole[1] + 0.18 * cell];
        let end = [hole[0] + side * 0.16 * cell, hole[1] + 0.28 * cell];
        ink::cord(|t| ink::quadratic(start, control, end, t), 8, width, colours.cord).for_each(&mut mark);
    }
    let knot = [hole[0], hole[1] - 0.05 * cell];
    ink::cord(|t| [knot[0], knot[1] + t * 0.11 * cell], 1, 0.1 * cell, colours.cord).for_each(&mut mark);

    // The divider: two brush strokes that move away from a little flower of the season.
    let panel = layout.panel;
    let (x, y) = (panel.x + panel.width / 2.0, panel.y + DIVIDER * cell);
    let mut brush = Brush::default();
    mark(brush.stroke([x - 0.95 * cell, y + 0.02 * cell], [x - 0.27 * cell, y], 0.05 * cell, INK, 0.7));
    mark(brush.stroke([x + 0.27 * cell, y], [x + 0.95 * cell, y - 0.02 * cell], 0.05 * cell, INK, 0.7));
    little_flower(&mut brush, [x, y], cell, colours.cord).into_iter().for_each(&mut mark);

    // The score, by brush.
    let height = SCORE_HEIGHT * cell;
    digits::lines(score, (x, panel.y + SCORE_TOP * cell), height, |line| {
        let width = if line.across { 0.15 } else { 0.2 } * height;
        mark(brush.stroke(line.from, line.to, width, INK, INK_OPACITY));
    });
}

/// The "HI" below the score, given letter by letter to `letter`: the best season of the table for
/// the blossoms in play (ADR 0027).
pub fn tablet_letters(layout: &Layout, best: u32, letter: impl FnMut(Letter)) {
    let (cell, panel) = (layout.cell, layout.panel);
    let ink = Ink { size: HI_SIZE * cell, tracking: HI_TRACKING, colour: INK, opacity: HI_OPACITY };
    let place = [panel.x + panel.width / 2.0, panel.y + HI_BASELINE * cell];
    let text = "HI ".chars().chain(digits::decimal(best).map(|digit| char::from(b'0' + digit)));
    text::write_each(text, place, Align::Centre, ink, letter);
}

/// The brush of the ink marks: every stroke has its own brush strokes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Brush {
    seed: f32,
}

impl Brush {
    /// A stroke from `from` to `to`, `width` pixels wide, with a dark ink start.
    pub(crate) fn stroke(
        &mut self,
        from: [f32; 2],
        to: [f32; 2],
        width: f32,
        colour: [f32; 3],
        opacity: f32,
    ) -> Mark {
        self.seed = (self.seed + 0.618_034).fract();
        Mark {
            stroke: Stroke::Brush,
            from,
            to,
            width,
            dark: INK_DARK,
            body: colour,
            opacity,
            grain: INK_GRAIN,
            rim: INK_RIM,
            seed: self.seed,
        }
    }
}

/// A little five-petalled flower of colour `colour`, with the golden button, centred on `centre`:
/// every petal is a stroke that starts from the tip.
pub(crate) fn little_flower(brush: &mut Brush, [x, y]: [f32; 2], cell: f32, colour: [f32; 3]) -> [Mark; 6] {
    let [first, second, third, fourth, fifth] = [0_u8, 1, 2, 3, 4].map(|petal| {
        let angle = f32::from(petal) * core::f32::consts::TAU / 5.0;
        let (dx, dy) = (angle.sin(), -angle.cos());
        let tip = [x + dx * 0.14 * cell, y + dy * 0.14 * cell];
        let heart = [x + dx * 0.035 * cell, y + dy * 0.035 * cell];
        Mark { dark: colour, ..brush.stroke(tip, heart, 0.11 * cell, colour, 0.85) }
    });
    let button = brush.stroke([x, y - 0.02 * cell], [x, y + 0.02 * cell], 0.04 * cell, GOLD, 0.95);
    [first, second, third, fourth, fifth, Mark { dark: GOLD, ..button }]
}

/// The cord of a scroll whose silk is in `outer`: two ends from the rod to a nail at height
/// `hook`, in pixels.
pub(crate) fn hanging_cord(
    layout: &Layout,
    outer: Rect,
    hook: f32,
    colour: [f32; 3],
) -> impl Iterator<Item = Mark> {
    let cell = layout.cell;
    let rod_top = outer.y - ROD_HEIGHT * cell;
    let nail = [outer.x + outer.width / 2.0, hook];
    [0.22, 0.78].into_iter().flat_map(move |share| {
        let start = [outer.x + outer.width * share, rod_top];
        let control = [start[0] + (nail[0] - start[0]) * 0.55, rod_top + (nail[1] - rod_top) * 0.35];
        ink::cord(move |t| ink::quadratic(start, control, nail, t), 24, CORD_WIDTH * cell, colour)
    })
}

/// The silk around `hole`, without the shadow: taller above, where it acts as the sky.
pub(crate) fn around(hole: Rect, cell: f32) -> Rect {
    Rect {
        x: hole.x - MOUNT_SIDE * cell,
        y: hole.y - MOUNT_TOP * cell,
        width: hole.width + 2.0 * MOUNT_SIDE * cell,
        height: hole.height + (MOUNT_TOP + MOUNT_BOTTOM) * cell,
    }
}

/// The tablet: it juts out slightly at the sides of the panel, from the tip of the little roof to
/// the bottom.
fn ema(layout: &Layout) -> Rect {
    let panel = layout.panel;
    let side = EMA_SIDE * layout.cell;
    Rect { x: panel.x - side, y: panel.y, width: panel.width + 2.0 * side, height: panel.height }
}

/// The top-left corner of the slots.
fn slots_origin(layout: &Layout) -> (f32, f32) {
    (layout.panel.x, layout.panel.y + SLOTS_TOP * layout.cell)
}

pub(crate) fn with([red, green, blue]: [f32; 3], alpha: f32) -> [f32; 4] {
    [red, green, blue, alpha]
}

pub(crate) fn multiply(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] * right[0], left[1] * right[1], left[2] * right[2]]
}

#[cfg(test)]
mod tests;
