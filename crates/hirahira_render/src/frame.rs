//! Translates a scene into instances ready for the GPU: quads for the backdrops, ornaments for the
//! scroll and the tablet (ADR 0016), petals for flowers and hand-drawn marks (ADR 0010), letters
//! for the menu text (ADR 0021), figures for the title screen's pond (ADR 0028), grouped by drawing
//! and clip in the order of the scene.

use core::ops::Range;

use hirahira_game::{Background, Bloom, Image, MenuView, PondView, QuestionView, Scene, ScoresView, Sprite};
use hirahira_garden::{Blossom, Fill, Palette, Rgb, Rig, Season};

use crate::backdrop::{Backdrops, Layer};
use crate::blend::{between, multiply};
use crate::bytes;
use crate::ink::{Mark, Stroke};
use crate::layout::{Layout, Rect};
use crate::menu;
use crate::mount::{self, Kind, Ornament};
use crate::pond::{self, Figure};
use crate::rig::{self, Affine, Form, Look, Rigs};
use crate::scores;
use crate::text::Letter;
use crate::weather;

/// The scrolls hung in front of the game, if there are: the menu, the tables of the high scores
/// (ADR 0027), and the question before quitting in front of them (ADR 0026).
pub type Scrolls<'a> = (Option<&'a MenuView>, Option<&'a ScoresView>, Option<&'a QuestionView>);

/// A backdrop quad, in normalised device coordinates (from -1 to 1,
/// y up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    /// The centre.
    pub centre: [f32; 2],
    /// Half of the image's horizontal side, rotated.
    pub axis_x: [f32; 2],
    /// Half of the image's vertical side (upwards), rotated.
    pub axis_y: [f32; 2],
    /// The top left corner in the texture.
    pub uv_min: [f32; 2],
    /// The bottom right corner in the texture.
    pub uv_max: [f32; 2],
    /// The colour to multiply the texture by, premultiplied.
    pub colour: [f32; 4],
    /// How far to fade the colour towards grey, from 0 to 1.
    pub grey: f32,
    /// The water of the painting, which ripples: centre and radii in the texture. Zero if none.
    pub water: [f32; 4],
    /// The seconds of the wind in the painting.
    pub time: f32,
}

impl Instance {
    /// The size of an instance in the GPU buffer.
    pub const SIZE: usize = 20 * 4;

    /// The bytes to copy into the GPU buffer, in the shader's order.
    pub fn write(&self, out: &mut Vec<u8>) {
        let ([cx, cy], [xx, xy], [yx, yy]) = (self.centre, self.axis_x, self.axis_y);
        let ([u0, v0], [u1, v1], [r, g, b, a]) = (self.uv_min, self.uv_max, self.colour);
        let ([wx, wy, wu, wv], grey, time) = (self.water, self.grey, self.time);
        bytes::put(out, [cx, cy, xx, xy, yx, yy, u0, v0, u1, v1, r, g, b, a, grey, wx, wy, wu, wv, time]);
    }
}

/// The game's textures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Texture {
    /// A season's backdrop.
    Background(Season),
    /// A white pixel, tinted by the instance's colour: the average colour of a backdrop that has
    /// not arrived yet (ADR 0017).
    Tone,
}

/// A petal of a vector image, with its shape already in the vertex buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Petal {
    /// Where the petal's vector (1, 0) goes, in flower units aligned with the screen.
    pub x_axis: [f32; 2],
    /// Where the petal's vector (0, 1) goes.
    pub y_axis: [f32; 2],
    /// Where the petal's base goes, from the flower's centre.
    pub origin: [f32; 2],
    /// The flower's centre, in normalised device coordinates.
    pub centre: [f32; 2],
    /// One flower unit in normalised coordinates, horizontally and vertically.
    pub radius: [f32; 2],
    /// The colour of the base and the opacity.
    pub base: [f32; 4],
    /// The colour of the body and the strength of the brush strokes.
    pub middle: [f32; 4],
    /// The colour of the tip and the strength of the watercolour edge.
    pub tip: [f32; 4],
    /// The light to add where the petal is opaque, already multiplied by the opacity.
    pub light: [f32; 3],
    /// The offset of the brush strokes, so that each petal has its own.
    pub brush: [f32; 2],
    /// Where the light's glint passes: the centre of the band along the flower's diagonal, from 0
    /// at the top left to 1 at the bottom right. Far from the flower if there is none.
    pub shine: f32,
}

impl Petal {
    /// The size of a petal in the GPU buffer.
    pub const SIZE: usize = 28 * 4;

    /// The bytes to copy into the GPU buffer, in the shader's order.
    pub fn write(&self, out: &mut Vec<u8>) {
        let ([xx, xy], [yx, yy], [ox, oy]) = (self.x_axis, self.y_axis, self.origin);
        let ([cx, cy], [rx, ry]) = (self.centre, self.radius);
        let ([b0, b1, b2, b3], [m0, m1, m2, m3], [t0, t1, t2, t3]) = (self.base, self.middle, self.tip);
        let ([l0, l1, l2], [s0, s1]) = (self.light, self.brush);
        bytes::put(
            out,
            [
                xx, xy, yx, yy, ox, oy, cx, cy, rx, ry, b0, b1, b2, b3, m0, m1, m2, m3, t0, t1, t2, t3, l0,
                l1, l2, s0, s1, self.shine,
            ],
        );
    }
}

/// A letter of the text, with its shape already in the vertex buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Print {
    /// The letter's origin on the baseline, in normalised device coordinates.
    pub origin: [f32; 2],
    /// One em in normalised coordinates, horizontally and vertically.
    pub em: [f32; 2],
    /// One pixel in normalised coordinates: the fringe of the edge is one pixel wide.
    pub pixel: [f32; 2],
    /// The colour of the ink and the opacity.
    pub ink: [f32; 4],
    /// How much the paper shows through the ink, and the offset of the grain.
    pub grain: [f32; 3],
}

impl Print {
    /// The size of a letter in the GPU buffer.
    pub const SIZE: usize = 13 * 4;

    /// The bytes to copy into the GPU buffer, in the shader's order.
    pub fn write(&self, out: &mut Vec<u8>) {
        let ([ox, oy], [ex, ey], [px, py]) = (self.origin, self.em, self.pixel);
        let ([r, g, b, a], [g0, g1, g2]) = (self.ink, self.grain);
        bytes::put(out, [ox, oy, ex, ey, px, py, r, g, b, a, g0, g1, g2]);
    }
}

/// How a batch is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// Quads with a texture, from [`Frame::instances`].
    Sprites(Texture),
    /// Petals with a shape, from [`Frame::petals`].
    Petals(Form),
    /// The parts of the scroll and the tablet, from [`Frame::ornaments`].
    Ornaments,
    /// Hand-drawn strokes with a shape, from [`Frame::petals`].
    Ink(Stroke),
    /// Letters with a glyph of the font, from [`Frame::prints`].
    Letter(usize),
    /// The figures of the pond, from [`Frame::figures`].
    Figures,
}

/// A batch of instances drawn the same way and with the same clip.
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    /// How it is drawn.
    pub draw: Draw,
    /// The clip in pixels, if any.
    pub clip: Option<Rect>,
    /// The batch's instances.
    pub instances: Range<u32>,
}

/// Everything the GPU has to draw in a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// The quads of all the batches.
    pub instances: Vec<Instance>,
    /// The petals and the hand-drawn strokes of all the batches.
    pub petals: Vec<Petal>,
    /// The parts of the scroll and the tablet of all the batches.
    pub ornaments: Vec<Ornament>,
    /// The letters of all the batches.
    pub prints: Vec<Print>,
    /// The figures of the pond of all the batches.
    pub figures: Vec<Figure>,
    /// The batches, in the order to draw them.
    pub batches: Vec<Batch>,
}

/// How to paint a quad: the texture, the part of the texture and the colour.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Paint {
    texture: Texture,
    uv: ([f32; 2], [f32; 2]),
    colour: [f32; 4],
    /// The water that ripples in it, as in [`Instance::water`].
    water: [f32; 4],
    /// The seconds of its wind.
    time: f32,
}

/// The light added to the images: a warm white.
const LIGHT: [f32; 3] = [1.0, 0.94, 0.89];
/// How much the tablet shows behind the fully unrolled menu: almost nothing.
const TABLET_UNDER_MENU: f32 = 0.06;
/// The landing ghost is barely hinted, with light brush strokes.
const GHOST_OPACITY: f32 = 0.3;
const GHOST_BRUSH: f32 = 0.35;
/// The width / height ratio of the backdrops.
const BACKGROUND_ASPECT: f32 = 16.0 / 9.0;
/// The radius of a vector image, in cells: a petal of length 1 reaches this far.
const FLOWER_RADIUS: f32 = 0.47;
/// How much the brush strokes show on the petals, from 0 to 1.
const BRUSH_STRENGTH: f32 = 0.75;
/// How dark the petals' watercolour edge is, from 0 to 1.
const EDGE_STRENGTH: f32 = 1.0;
/// The glint band enters before the flower and leaves after it: where it is at the start and at
/// the end.
const SHINE_PATH: (f32, f32) = (-0.2, 1.2);
/// Where the band is when there is no glint: far from every petal.
const NO_SHINE: f32 = -10.0;
/// How much the paper shows through the letters' ink, from 0 to 1.
const LETTER_GRAIN: f32 = 0.25;
/// The words on the pond are cleaner: only a hint of grain.
const POND_GRAIN: f32 = 0.06;

impl Frame {
    /// Adds the scene, with the tablet showing as much as `tablet` says, from 0 to 1, and the
    /// flowers drawn with the rigs of `rigs`.
    fn scene(&mut self, scene: &Scene, layout: &Layout, backdrops: &Backdrops, tablet: f32, rigs: Rigs) {
        let frame = self;
        let background = scene.background;
        if background.mix < 1.0 {
            frame.background(
                layout,
                backdrops.layer(background.previous, 1.0),
                background.previous,
                scene.wind,
            );
        }
        let layer = backdrops.layer(background.season, background.mix);
        frame.background(layout, layer, background.season, scene.wind);
        if let Some(time) = scene.wind {
            frame.weather(layout, background.previous, time, 1.0 - background.mix);
            frame.weather(layout, background.season, time, background.mix);
        }

        for ornament in mount::behind(layout, &background) {
            let opacity = if matches!(ornament.kind, Kind::Ema | Kind::Niche) { tablet } else { 1.0 };
            frame.ornament(Ornament { opacity, ..ornament }, None);
        }
        for mark in mount::scroll_marks(layout, &background) {
            frame.mark(layout, &mark, None);
        }
        mount::tablet_marks(layout, &background, scene.score, |mark| {
            frame.mark(layout, &Mark { opacity: mark.opacity * tablet, ..mark }, None);
        });
        let note = scene.left.map(|left| ("LEFT ", left)).or(scene.best.map(|best| ("HI ", best)));
        if let Some((word, number)) = note {
            mount::tablet_letters(layout, word, number, |letter| {
                frame.letter(layout, &Letter { opacity: letter.opacity * tablet, ..letter }, None);
            });
        }

        // The flowers are those of the season shown; during the season change wave those the wind
        // has not transformed yet belong to the previous season (ADR 0018).
        let season = background.tint;
        let lit = |sprite: &Sprite| Sprite { tint: multiply(sprite.tint, season), ..*sprite };
        for sprite in scene.sprites.iter().filter(|sprite| !is_loose(sprite)) {
            frame.sprite(
                layout,
                (shown(&background, sprite.previous), rigs),
                &lit(sprite),
                Some(layout.board),
            );
        }
        frame.ornament(mount::mist(layout, &background), None);
        frame.preview(layout, scene, (season, tablet), rigs);
        for plant in scene.garden.iter().flatten() {
            frame.sprite(layout, (shown(&background, false), rigs), &lit(plant), None);
        }
        for sprite in scene.sprites.iter().filter(|sprite| is_loose(sprite)) {
            frame.sprite(layout, (shown(&background, sprite.previous), rigs), &lit(sprite), None);
        }
        frame.fade_to_grey(scene.grey);
    }

    /// Empties the frame and fills it again with the scene, the flowers drawn with the rigs of
    /// `rigs`; the title screen's pond in front of the game, if it is shown (ADR 0028); and the
    /// scrolls in front of the pond: the menu, the tables of the high scores (ADR 0027) and the
    /// question before quitting (ADR 0026), if they are shown. While the pond covers the window
    /// the game is not drawn; while it fades into the garden, the game shows through. The scrolls
    /// do not fade to grey: it is the game behind them that is paused. While a scroll unrolls the
    /// tablet fades almost completely, as much as the most unrolled scroll, so that the scroll does
    /// not cut it in half. The lists keep the room they had, so that frame after frame nothing is
    /// allocated.
    pub fn refill(
        &mut self,
        scene: &Scene,
        layout: &Layout,
        backdrops: &Backdrops,
        pond: Option<&PondView>,
        (menu, scores, question): Scrolls<'_>,
        rigs: Rigs,
    ) {
        let frame = self;
        frame.instances.clear();
        frame.petals.clear();
        frame.ornaments.clear();
        frame.prints.clear();
        frame.figures.clear();
        frame.batches.clear();
        let unrolled = menu
            .map(|view| view.unrolled)
            .into_iter()
            .chain(scores.map(|view| view.unrolled))
            .chain(question.map(|view| view.unrolled))
            .chain(scene.pause.map(|view| view.unrolled))
            .fold(0.0_f32, f32::max)
            .clamp(0.0, 1.0);
        let tablet = 1.0 - (1.0 - TABLET_UNDER_MENU) * unrolled;
        if !pond.is_some_and(PondView::covers) {
            frame.scene(scene, layout, backdrops, tablet, rigs);
        }
        if let Some(view) = pond {
            frame.pond(layout, view);
        }
        if let Some(view) = &scene.pause {
            let drawing = menu::draw_pause(layout, &scene.background, view);
            frame.hang(&menu::question_layout(layout), &scene.background, drawing, rigs);
        }
        if let Some(view) = menu {
            // The menu's flowers have its own cells, which on a phone are larger than the field's.
            let drawing = menu::draw(layout, &scene.background, view);
            frame.hang(&menu::menu_layout(layout, view.sheet), &scene.background, drawing, rigs);
        }
        if let Some(view) = scores {
            let drawing = scores::draw_scores(layout, &scene.background, view);
            frame.hang(&menu::question_layout(layout), &scene.background, drawing, rigs);
        }
        if let Some(view) = question {
            let mut drawing = menu::draw_question(layout, &scene.background, view);
            // In front of the menu, or of the scores, it rests on their paper without its cord,
            // which would cross their title.
            if menu.is_some() || scores.is_some() {
                drawing.cords.clear();
            }
            frame.hang(&menu::question_layout(layout), &scene.background, drawing, rigs);
        }
    }

    /// The pond of the title screen: the water and what is on it and under it, the words, the seal
    /// and the veil.
    fn pond(&mut self, layout: &Layout, view: &PondView) {
        let drawing = pond::draw(layout.window, view);
        for figure in drawing.under {
            self.figure(figure);
        }
        for letter in &drawing.letters {
            self.print(layout, letter, None, POND_GRAIN);
        }
        for figure in drawing.over {
            self.figure(figure);
        }
    }

    fn figure(&mut self, figure: Figure) {
        self.figures.push(figure);
        self.extend(Draw::Figures, None);
    }

    /// A scroll in front of the game, the menu or the question, with the cells of its `layout`: the
    /// silk, the paper and what is painted on it, cut where the roller reaches; then rod, roller and
    /// cord.
    fn hang(&mut self, layout: &Layout, background: &Background, drawing: menu::Drawing, rigs: Rigs) {
        let reveal = Some(drawing.reveal);
        for ornament in drawing.behind {
            self.ornament(ornament, reveal);
        }
        for mark in &drawing.painted {
            self.mark(layout, mark, reveal);
        }
        for letter in &drawing.letters {
            self.letter(layout, letter, reveal);
        }
        let season = background.season;
        for ([x, y], sprite, clip) in drawing.sprites {
            let sprite = Sprite { tint: multiply(sprite.tint, background.tint), ..sprite };
            self.image(layout, (season, rigs), (x, y), &sprite, Some(clip));
        }
        for ornament in drawing.front {
            self.ornament(ornament, None);
        }
        for mark in &drawing.cords {
            self.mark(layout, mark, None);
        }
    }

    /// Fades the colour of everything towards grey: the backdrop and the scroll in the shaders,
    /// the petals and the hand-drawn strokes here.
    fn fade_to_grey(&mut self, amount: f32) {
        if amount <= 0.0 {
            return;
        }
        for instance in &mut self.instances {
            instance.grey = amount;
            instance.colour = greyed(instance.colour, amount);
        }
        for ornament in &mut self.ornaments {
            ornament.grey = amount;
        }
        for petal in &mut self.petals {
            petal.base = greyed(petal.base, amount);
            petal.middle = greyed(petal.middle, amount);
            petal.tip = greyed(petal.tip, amount);
            let [red, green, blue, _] = greyed([petal.light[0], petal.light[1], petal.light[2], 0.0], amount);
            petal.light = [red, green, blue];
        }
    }

    /// The last instance added joins the current batch, if it is drawn the same way, or opens a
    /// new one.
    fn extend(&mut self, draw: Draw, clip: Option<Rect>) {
        let count = match draw {
            Draw::Sprites(_) => self.instances.len(),
            Draw::Petals(_) | Draw::Ink(_) => self.petals.len(),
            Draw::Ornaments => self.ornaments.len(),
            Draw::Letter(_) => self.prints.len(),
            Draw::Figures => self.figures.len(),
        };
        let end = u32::try_from(count).unwrap_or(u32::MAX);
        match self.batches.last_mut() {
            Some(last) if last.draw == draw && last.clip == clip => last.instances.end = end,
            _ => self.batches.push(Batch { draw, clip, instances: end - 1..end }),
        }
    }

    /// The backdrop covers the whole window, cutting off what is left over: the season's average
    /// colour until the painting is there, then the painting.
    fn background(&mut self, layout: &Layout, layer: Layer, season: Season, wind: Option<f32>) {
        let window = layout.window;
        let centre = (window.width / 2.0, window.height / 2.0);
        if let Some(colour) = layer.tone {
            let uv = ([0.0, 0.0], [1.0, 1.0]);
            self.quad(
                layout,
                centre,
                centre,
                Paint { texture: Texture::Tone, uv, colour, water: [0.0; 4], time: 0.0 },
            );
        }
        let Some(opacity) = layer.painting else { return };
        let aspect = window.width / window.height;
        let (half_u, half_v) = if aspect > BACKGROUND_ASPECT {
            (0.5, 0.5 * BACKGROUND_ASPECT / aspect)
        } else {
            (0.5 * aspect / BACKGROUND_ASPECT, 0.5)
        };
        let uv = ([0.5 - half_u, 0.5 - half_v], [0.5 + half_u, 0.5 + half_v]);
        let texture = Texture::Background(season);
        let water = wind.map_or([0.0; 4], |_| weather::water(season));
        self.quad(
            layout,
            centre,
            (window.width / 2.0, window.height / 2.0),
            Paint { texture, uv, colour: [opacity; 4], water, time: wind.unwrap_or(0.0) },
        );
    }

    /// What falls or floats in the air of `season`, between the painting and the scroll.
    fn weather(&mut self, layout: &Layout, season: Season, time: f32, opacity: f32) {
        if opacity <= 0.0 {
            return;
        }
        for (centre, sprite, (shape, palette)) in weather::air(season, time, layout) {
            let sprite = Sprite { opacity: sprite.opacity * opacity, ..sprite };
            self.rig(&Place::of(layout, centre, &sprite, None), &sprite, rig::petal(shape), palette);
        }
    }

    fn ornament(&mut self, ornament: Ornament, clip: Option<Rect>) {
        self.ornaments.push(ornament);
        self.extend(Draw::Ornaments, clip);
    }

    fn mark(&mut self, layout: &Layout, mark: &Mark, clip: Option<Rect>) {
        self.petals.push(mark.petal(layout));
        self.extend(Draw::Ink(mark.stroke), clip);
    }

    /// A letter, with the paper grain changing from one letter to the next.
    fn letter(&mut self, layout: &Layout, letter: &Letter, clip: Option<Rect>) {
        self.print(layout, letter, clip, LETTER_GRAIN);
    }

    /// A letter with `grain` of the paper showing through its ink.
    fn print(&mut self, layout: &Layout, letter: &Letter, clip: Option<Rect>, grain: f32) {
        let window = layout.window;
        let (scale_x, scale_y) = (2.0 / window.width, 2.0 / window.height);
        let [x, y] = letter.origin;
        let [red, green, blue] = letter.colour;
        self.prints.push(Print {
            origin: [x * scale_x - 1.0, 1.0 - y * scale_y],
            em: [letter.size * scale_x, letter.size * scale_y],
            pixel: [scale_x, scale_y],
            ink: [red, green, blue, letter.opacity],
            grain: [grain, (x / letter.size.max(1.0)).fract(), (y / letter.size.max(1.0)).fract()],
        });
        self.extend(Draw::Letter(letter.glyph), clip);
    }

    fn sprite(&mut self, layout: &Layout, drawn: (Season, Rigs), sprite: &Sprite, clip: Option<Rect>) {
        self.image(layout, drawn, layout.on_board(sprite.x, sprite.y), sprite, clip);
    }

    /// The sprite with its centre in pixels: its position on the field does not matter. Every
    /// image is a vector image: the petals of its rig or a flower's silhouette, in the given season
    /// and with the given rigs.
    fn image(
        &mut self,
        layout: &Layout,
        (season, rigs): (Season, Rigs),
        (x, y): (f32, f32),
        sprite: &Sprite,
        clip: Option<Rect>,
    ) {
        let place = Place::of(layout, (x, y), sprite, clip);
        match rig::look(sprite.image, season, rigs) {
            Look::Rig(rig, palette) => self.rig(&place, sprite, rig, palette),
            Look::Silhouette(blossom) => self.silhouette(&place, sprite, rigs(blossom).palette, blossom),
        }
    }

    /// The petals of a rig in the poses of the petals' state, with the sprite's scale, rotation,
    /// opacity, light and tint.
    fn rig(&mut self, place: &Place, sprite: &Sprite, rig: &'static Rig, petals: Palette) {
        let shine = sprite.bloom.shine.map_or(NO_SHINE, |shine| between(SHINE_PATH, shine));
        for placed in rig::petals(rig, sprite.bloom) {
            let opacity = sprite.opacity * placed.opacity;
            if opacity <= 0.0 {
                continue;
            }
            let (palette, brush, edge, shine) = match placed.fill {
                Fill::Petal => (petals, BRUSH_STRENGTH, EDGE_STRENGTH, shine),
                Fill::Painted(palette) => (palette, BRUSH_STRENGTH, EDGE_STRENGTH, shine),
                Fill::Plain(palette) => (palette, 0.0, 0.0, NO_SHINE),
            };
            let colour = |rgb: Rgb, extra: f32| tinted(rgb, sprite.tint, extra);
            let Palette { base, middle, tip } = palette;
            let transform = place.flower.then(placed.transform);
            let seed = 2 * placed.seed;
            self.petals.push(Petal {
                x_axis: transform.x_axis,
                y_axis: transform.y_axis,
                origin: transform.origin,
                centre: place.centre,
                radius: place.radius,
                base: colour(base, opacity),
                middle: colour(middle, brush),
                tip: colour(tip, edge),
                light: place.light.map(|value| value * placed.opacity),
                brush: [rig::hash(seed), rig::hash(seed + 1)],
                shine,
            });
            self.extend(Draw::Petals(Form::Shape(placed.shape)), place.clip);
        }
    }

    /// A flower's silhouette: a single shape, in the body colour of its petals, with the edge of
    /// the base, barely hinted.
    fn silhouette(&mut self, place: &Place, sprite: &Sprite, palette: Palette, blossom: Blossom) {
        let Palette { base, middle, .. } = palette;
        let opacity = GHOST_OPACITY * sprite.opacity;
        self.petals.push(Petal {
            x_axis: place.flower.x_axis,
            y_axis: place.flower.y_axis,
            origin: place.flower.origin,
            centre: place.centre,
            radius: place.radius,
            base: tinted(base, sprite.tint, opacity),
            middle: tinted(middle, sprite.tint, GHOST_BRUSH),
            tip: tinted(middle, sprite.tint, EDGE_STRENGTH),
            light: place.light,
            brush: [0.0, 0.0],
            shine: NO_SHINE,
        });
        self.extend(Draw::Petals(Form::Silhouette(blossom)), place.clip);
    }

    /// The next two pairs in their slots on the tablet, vertical as they will enter, in the phase
    /// of the season change wave that the scene gives for each slot.
    fn preview(&mut self, layout: &Layout, scene: &Scene, (tint, opacity): ([f32; 3], f32), rigs: Rigs) {
        let slots = scene.preview.into_iter().zip(scene.preview_morph).zip(mount::slots(layout));
        for ((pair, morph), slot) in slots {
            let season = shown(&scene.background, morph.previous);
            for (blossom, y) in [(pair.pivot, slot.pivot), (pair.satellite, slot.satellite)] {
                let sprite = Sprite::new(Image::Blossom(blossom), 0.0, 0.0).scaled(slot.scale * morph.scale);
                let bloom = Bloom { open: morph.open, ..sprite.bloom };
                let sprite = Sprite { tint, bloom, opacity, ..sprite };
                self.image(layout, (season, rigs), (slot.x, y), &sprite, None);
            }
        }
    }

    /// An upright quad, given in pixels by its centre and half its sides.
    fn quad(
        &mut self,
        layout: &Layout,
        (x, y): (f32, f32),
        (half_width, half_height): (f32, f32),
        paint: Paint,
    ) {
        let (uv_min, uv_max) = paint.uv;
        let window = layout.window;
        let (scale_x, scale_y) = (2.0 / window.width, 2.0 / window.height);
        self.instances.push(Instance {
            centre: [x * scale_x - 1.0, 1.0 - y * scale_y],
            axis_x: [half_width * scale_x, 0.0],
            axis_y: [0.0, half_height * scale_y],
            uv_min,
            uv_max,
            colour: paint.colour,
            grey: 0.0,
            water: paint.water,
            time: paint.time,
        });
        self.extend(Draw::Sprites(paint.texture), None);
    }
}

/// Where and how an image is drawn: the flower's transformation aligned with the screen, the
/// centre and the radius in normalised coordinates, the light already multiplied by the opacity,
/// the clip.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    flower: Affine,
    centre: [f32; 2],
    radius: [f32; 2],
    light: [f32; 3],
    clip: Option<Rect>,
}

impl Place {
    /// Where `sprite` is drawn with its centre at (x, y), in pixels.
    fn of(layout: &Layout, (x, y): (f32, f32), sprite: &Sprite, clip: Option<Rect>) -> Self {
        let window = layout.window;
        let radius = FLOWER_RADIUS * layout.cell;
        Self {
            flower: Affine::rotation(sprite.rotation).then(Affine::scale(sprite.scale_x, sprite.scale_y)),
            centre: [x * 2.0 / window.width - 1.0, 1.0 - y * 2.0 / window.height],
            radius: [radius * 2.0 / window.width, radius * 2.0 / window.height],
            light: LIGHT.map(|value| value * sprite.light * sprite.opacity),
            clip,
        }
    }
}

/// The colour with its first three values faded by `amount` towards their grey, the fourth as it
/// is.
fn greyed([red, green, blue, extra]: [f32; 4], amount: f32) -> [f32; 4] {
    let grey = LUMA[0] * red + LUMA[1] * green + LUMA[2] * blue;
    let towards = |value: f32| value + (grey - value) * amount;
    [towards(red), towards(green), towards(blue), extra]
}

/// The weight of red, green and blue in the luminance (Rec. 709), the same as in `shader.wgsl`.
const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// The sRGB colour multiplied by the tint, with `extra` as the fourth value.
fn tinted(rgb: Rgb, tint: [f32; 3], extra: f32) -> [f32; 4] {
    let [red, green, blue] = multiply(rgb.map(|value| f32::from(value) / 255.0), tint);
    [red, green, blue, extra]
}

/// The season to draw an image of: the previous one if the season change wave has not
/// transformed it yet.
const fn shown(background: &Background, previous: bool) -> Season {
    if previous { background.previous } else { background.season }
}

/// The decorations and the flowers the wind strips fly above everything, even outside the field.
fn is_loose(sprite: &Sprite) -> bool {
    matches!(sprite.image, Image::Petal(..) | Image::Sparkle) || sprite.bloom.peel > 0.0
}

/// The frames the tests check, each built in one go.
#[cfg(test)]
impl Frame {
    /// The frame of the scene with this layout, with all the backdrop paintings hung.
    #[must_use]
    pub fn new(scene: &Scene, layout: &Layout) -> Self {
        Self::with_backdrops(scene, layout, &Backdrops::HUNG)
    }

    /// The frame of the scene with this layout, while the backdrop paintings arrive
    /// (ADR 0017).
    #[must_use]
    pub fn with_backdrops(scene: &Scene, layout: &Layout, backdrops: &Backdrops) -> Self {
        let mut frame = Self::default();
        frame.scene(scene, layout, backdrops, 1.0, rig::catalogue);
        frame
    }

    /// The frame of the scene with the menu hung in front, if there is one. The menu does not fade
    /// to grey: it is the game behind it that is paused. While the menu unrolls the tablet fades
    /// almost completely, so that the scroll does not cut it in half; it comes back while the menu
    /// rolls up.
    #[must_use]
    pub fn with_menu(scene: &Scene, layout: &Layout, backdrops: &Backdrops, menu: Option<&MenuView>) -> Self {
        Self::with_rigs(scene, layout, backdrops, (menu, None, None), rig::catalogue)
    }

    /// Like [`Frame::with_menu`], with the tables of the high scores (ADR 0027) and the question
    /// before quitting hung in front of everything, if they are shown (ADR 0026).
    #[must_use]
    pub fn with_question(
        scene: &Scene,
        layout: &Layout,
        backdrops: &Backdrops,
        scrolls: Scrolls<'_>,
    ) -> Self {
        Self::with_rigs(scene, layout, backdrops, scrolls, rig::catalogue)
    }

    /// Like [`Frame::with_question`], with the flowers drawn with the rigs of `rigs` instead of the
    /// catalogue's: the game does not use it, the tools do. While a scroll unrolls, the menu or the
    /// question, the tablet fades as much as the more unrolled of the two.
    #[must_use]
    pub fn with_rigs(
        scene: &Scene,
        layout: &Layout,
        backdrops: &Backdrops,
        scrolls: Scrolls<'_>,
        rigs: Rigs,
    ) -> Self {
        Self::with_pond(scene, layout, backdrops, None, scrolls, rigs)
    }

    /// Like [`Frame::with_rigs`], with the title screen's pond in front of the game, if it is shown
    /// (ADR 0028), and the scrolls in front of the pond. While the pond covers the window the game
    /// is not drawn; while it fades into the garden, the game shows through.
    #[must_use]
    pub fn with_pond(
        scene: &Scene,
        layout: &Layout,
        backdrops: &Backdrops,
        pond: Option<&PondView>,
        scrolls: Scrolls<'_>,
        rigs: Rigs,
    ) -> Self {
        let mut frame = Self::default();
        frame.refill(scene, layout, backdrops, pond, scrolls, rigs);
        frame
    }
}

#[cfg(test)]
mod tests;
