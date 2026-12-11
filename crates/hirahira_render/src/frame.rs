//! Traduce una scena in istanze pronte per la GPU: quadrilateri dell'atlante e petali dei fiori
//! vettoriali (ADR 0010), raggruppati per disegno e ritaglio nell'ordine della scena.

use core::ops::Range;

use hirahira_core::{PairKinds, Season};
use hirahira_game::{Image, Scene, Sprite};

use crate::atlas::{self, TILE_SPAN};
use crate::digits;
use crate::layout::{Layout, Rect};
use crate::rig::{self, Affine, Fill, Palette, Rgb, Shape};

/// Un quadrilatero, in coordinate normalizzate del dispositivo (da -1 a 1, y verso l'alto).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    /// Il centro.
    pub centre: [f32; 2],
    /// Metà del lato orizzontale dell'immagine, ruotato.
    pub axis_x: [f32; 2],
    /// Metà del lato verticale dell'immagine (verso l'alto), ruotato.
    pub axis_y: [f32; 2],
    /// L'angolo in alto a sinistra nella texture.
    pub uv_min: [f32; 2],
    /// L'angolo in basso a destra nella texture.
    pub uv_max: [f32; 2],
    /// Il colore per cui moltiplicare la texture, premoltiplicato.
    pub colour: [f32; 4],
    /// La luce da sommare dove la texture è opaca, già moltiplicata per l'opacità.
    pub light: [f32; 3],
}

impl Instance {
    /// La dimensione di un'istanza nel buffer della GPU.
    pub const SIZE: usize = 17 * 4;

    /// I byte da copiare nel buffer della GPU, nell'ordine dello shader.
    pub fn write(&self, out: &mut Vec<u8>) {
        let floats = [self.centre, self.axis_x, self.axis_y, self.uv_min, self.uv_max]
            .into_iter()
            .flatten()
            .chain(self.colour)
            .chain(self.light);
        for value in floats {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}

/// Le texture del gioco.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Texture {
    /// Lo sfondo di una stagione.
    Background(Season),
    /// L'atlante degli sprite.
    Atlas,
    /// Un pixel bianco, per i pannelli e le cifre.
    White,
}

/// Un petalo di un fiore vettoriale, con la sua forma già nel buffer dei vertici.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Petal {
    /// Dove va il vettore (1, 0) del petalo, in unità del fiore allineate allo schermo.
    pub x_axis: [f32; 2],
    /// Dove va il vettore (0, 1) del petalo.
    pub y_axis: [f32; 2],
    /// Dove va la base del petalo, dal centro del fiore.
    pub origin: [f32; 2],
    /// Il centro del fiore, in coordinate normalizzate del dispositivo.
    pub centre: [f32; 2],
    /// Un'unità del fiore in coordinate normalizzate, in orizzontale e in verticale.
    pub radius: [f32; 2],
    /// Il colore della base e l'opacità.
    pub base: [f32; 4],
    /// Il colore del corpo e la forza delle pennellate.
    pub middle: [f32; 4],
    /// Il colore della punta e la forza del bordo da acquerello.
    pub tip: [f32; 4],
    /// La luce da sommare dove il petalo è opaco, già moltiplicata per l'opacità.
    pub light: [f32; 3],
    /// Lo scostamento delle pennellate, perché ogni petalo abbia le sue.
    pub brush: [f32; 2],
    /// Dove passa il riflesso di luce: il centro della banda lungo la diagonale del fiore, da 0 in
    /// alto a sinistra a 1 in basso a destra. Lontano dal fiore se non c'è.
    pub shine: f32,
}

impl Petal {
    /// La dimensione di un petalo nel buffer della GPU.
    pub const SIZE: usize = 28 * 4;

    /// I byte da copiare nel buffer della GPU, nell'ordine dello shader.
    pub fn write(&self, out: &mut Vec<u8>) {
        let floats = [self.x_axis, self.y_axis, self.origin, self.centre, self.radius]
            .into_iter()
            .flatten()
            .chain(self.base)
            .chain(self.middle)
            .chain(self.tip)
            .chain(self.light)
            .chain(self.brush)
            .chain([self.shine]);
        for value in floats {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}

/// Come si disegna un gruppo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// Quadrilateri con una texture, da [`Frame::instances`].
    Sprites(Texture),
    /// Petali con una forma, da [`Frame::petals`].
    Petals(Shape),
}

/// Un gruppo di istanze disegnate allo stesso modo e con lo stesso ritaglio.
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    /// Come si disegna.
    pub draw: Draw,
    /// Il ritaglio in pixel, se c'è.
    pub clip: Option<Rect>,
    /// Le istanze del gruppo.
    pub instances: Range<u32>,
}

/// Tutto ciò che la GPU deve disegnare in un frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// I quadrilateri di tutti i gruppi.
    pub instances: Vec<Instance>,
    /// I petali di tutti i gruppi.
    pub petals: Vec<Petal>,
    /// I gruppi, nell'ordine in cui disegnarli.
    pub batches: Vec<Batch>,
}

/// Come dipingere un quadrilatero: la texture, il ritaglio, la porzione di texture, il colore e la
/// luce.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Paint {
    texture: Texture,
    clip: Option<Rect>,
    uv: ([f32; 2], [f32; 2]),
    colour: [f32; 4],
    light: [f32; 3],
}

/// La luce che si somma agli sprite: un bianco caldo.
const LIGHT: [f32; 3] = [1.0, 0.94, 0.89];
/// La sagoma di atterraggio è appena accennata.
const GHOST_OPACITY: f32 = 0.3;
/// I pannelli scuriscono appena il giardino.
const PANEL_SHADE: f32 = 0.3;
/// Il rapporto larghezza / altezza degli sfondi.
const BACKGROUND_ASPECT: f32 = 16.0 / 9.0;
const PREVIEW_SCALE: [f32; 2] = [0.9, 0.7];
/// Il raggio di un fiore vettoriale, in celle: un petalo lungo 1 arriva fin qui.
const FLOWER_RADIUS: f32 = 0.47;
/// Quanto si vedono le pennellate sui petali, da 0 a 1.
const BRUSH_STRENGTH: f32 = 0.75;
/// Quanto è scuro il bordo da acquerello dei petali, da 0 a 1.
const EDGE_STRENGTH: f32 = 1.0;
/// La banda del riflesso entra prima del fiore ed esce dopo: dove sta all'inizio e alla fine.
const SHINE_PATH: (f32, f32) = (-0.2, 1.2);
/// Dove sta la banda quando non c'è riflesso: lontana da ogni petalo.
const NO_SHINE: f32 = -10.0;

impl Frame {
    /// Il frame della scena con questa disposizione.
    #[must_use]
    pub fn new(scene: &Scene, layout: &Layout) -> Self {
        let mut frame = Self::default();
        let background = scene.background;
        if background.mix < 1.0 {
            frame.background(layout, background.previous, 1.0);
        }
        frame.background(layout, background.season, background.mix);

        let shade = [0.0, 0.0, 0.0, PANEL_SHADE];
        let pad = 0.15 * layout.cell;
        for area in [layout.board, layout.panel] {
            frame.rect(layout, grow(area, pad), shade);
        }
        let digit_height = 0.7 * layout.cell;
        let score_origin = (layout.panel.x + 0.35 * layout.cell, layout.panel.y + 4.6 * layout.cell);
        for segment in digits::segments(scene.score, score_origin, digit_height) {
            frame.rect(layout, segment, [0.95, 0.95, 0.92, 0.95]);
        }

        let season = background.tint;
        let lit = |sprite: &Sprite| Sprite { tint: multiply(sprite.tint, season), ..*sprite };
        for sprite in scene.sprites.iter().filter(|sprite| !is_loose(sprite)) {
            frame.sprite(layout, &lit(sprite), Some(layout.board));
        }
        frame.preview(layout, scene.preview, season);
        for sprite in scene.sprites.iter().filter(|sprite| is_loose(sprite)) {
            frame.sprite(layout, &lit(sprite), None);
        }
        frame
    }

    /// L'ultima istanza aggiunta entra nel gruppo in corso, se si disegna allo stesso modo, o ne
    /// apre uno nuovo.
    fn extend(&mut self, draw: Draw, clip: Option<Rect>) {
        let count = match draw {
            Draw::Sprites(_) => self.instances.len(),
            Draw::Petals(_) => self.petals.len(),
        };
        let end = u32::try_from(count).unwrap_or(u32::MAX);
        match self.batches.last_mut() {
            Some(last) if last.draw == draw && last.clip == clip => last.instances.end = end,
            _ => self.batches.push(Batch { draw, clip, instances: end - 1..end }),
        }
    }

    /// Lo sfondo copre tutta la finestra, tagliando ciò che avanza.
    fn background(&mut self, layout: &Layout, season: Season, opacity: f32) {
        let window = layout.window;
        let aspect = window.width / window.height;
        let (half_u, half_v) = if aspect > BACKGROUND_ASPECT {
            (0.5, 0.5 * BACKGROUND_ASPECT / aspect)
        } else {
            (0.5 * aspect / BACKGROUND_ASPECT, 0.5)
        };
        let centre = (window.width / 2.0, window.height / 2.0);
        let uv = ([0.5 - half_u, 0.5 - half_v], [0.5 + half_u, 0.5 + half_v]);
        let texture = Texture::Background(season);
        let paint = Paint { texture, clip: None, uv, colour: [opacity; 4], light: [0.0; 3] };
        self.quad(layout, centre, (window.width / 2.0, window.height / 2.0), 0.0, paint);
    }

    fn rect(&mut self, layout: &Layout, rect: Rect, colour: [f32; 4]) {
        let centre = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
        let uv = ([0.0, 0.0], [1.0, 1.0]);
        let paint = Paint { texture: Texture::White, clip: None, uv, colour, light: [0.0; 3] };
        self.quad(layout, centre, (rect.width / 2.0, rect.height / 2.0), 0.0, paint);
    }

    fn sprite(&mut self, layout: &Layout, sprite: &Sprite, clip: Option<Rect>) {
        let centre = layout.on_board(sprite.x, sprite.y);
        let opacity =
            if matches!(sprite.image, Image::Ghost(_)) { GHOST_OPACITY } else { 1.0 } * sprite.opacity;
        self.image(layout, centre, sprite, opacity, clip);
    }

    /// Lo sprite con il centro in pixel: la sua posizione sul campo non conta. I fiori sono
    /// vettoriali; il resto viene dall'atlante.
    fn image(
        &mut self,
        layout: &Layout,
        centre: (f32, f32),
        sprite: &Sprite,
        opacity: f32,
        clip: Option<Rect>,
    ) {
        if let Image::Blossom(blossom) = sprite.image {
            self.blossom(layout, centre, sprite, rig::rig(blossom), clip);
            return;
        }
        let half = TILE_SPAN * layout.cell / 2.0;
        let [red, green, blue] = atlas::tint(sprite.image);
        let [tint_red, tint_green, tint_blue] = sprite.tint;
        let colour =
            [red * tint_red * opacity, green * tint_green * opacity, blue * tint_blue * opacity, opacity];
        let glow = sprite.light * opacity;
        let light = LIGHT.map(|value| value * glow);
        let paint = Paint { texture: Texture::Atlas, clip, uv: atlas::uv(sprite.image), colour, light };
        self.quad(layout, centre, (half * sprite.scale_x, half * sprite.scale_y), sprite.rotation, paint);
    }

    /// Un fiore vettoriale: i petali del suo rig nelle pose dello stato dei petali, con la scala, la
    /// rotazione, l'opacità, la luce e la tinta dello sprite.
    fn blossom(
        &mut self,
        layout: &Layout,
        (x, y): (f32, f32),
        sprite: &Sprite,
        rig: &'static rig::Rig,
        clip: Option<Rect>,
    ) {
        let window = layout.window;
        let radius = FLOWER_RADIUS * layout.cell;
        let flower = Affine::rotation(sprite.rotation).then(Affine::scale(sprite.scale_x, sprite.scale_y));
        let centre = [x * 2.0 / window.width - 1.0, 1.0 - y * 2.0 / window.height];
        let radius = [radius * 2.0 / window.width, radius * 2.0 / window.height];
        let light = LIGHT.map(|value| value * sprite.light * sprite.opacity);
        let shine = sprite.bloom.shine.map_or(NO_SHINE, |shine| between(SHINE_PATH, shine));
        for placed in rig.petals(sprite.bloom) {
            let opacity = sprite.opacity * placed.opacity;
            if opacity <= 0.0 {
                continue;
            }
            let (palette, brush, edge, shine) = match placed.fill {
                Fill::Petal => (rig.palette, BRUSH_STRENGTH, EDGE_STRENGTH, shine),
                Fill::Plain(palette) => (palette, 0.0, 0.0, NO_SHINE),
            };
            let colour = |rgb: Rgb, extra: f32| {
                let [red, green, blue] = multiply(rgb.map(|value| f32::from(value) / 255.0), sprite.tint);
                [red, green, blue, extra]
            };
            let Palette { base, middle, tip } = palette;
            let transform = flower.then(placed.transform);
            let seed = 2 * placed.seed;
            self.petals.push(Petal {
                x_axis: transform.x_axis,
                y_axis: transform.y_axis,
                origin: transform.origin,
                centre,
                radius,
                base: colour(base, opacity),
                middle: colour(middle, brush),
                tip: colour(tip, edge),
                light: light.map(|value| value * placed.opacity),
                brush: [rig::hash(seed), rig::hash(seed + 1)],
                shine,
            });
            self.extend(Draw::Petals(placed.shape), clip);
        }
    }

    /// Le prossime due coppie nel pannello, in verticale come entreranno.
    fn preview(&mut self, layout: &Layout, pairs: [PairKinds; 2], tint: [f32; 3]) {
        let panel = layout.panel;
        let cell = layout.cell;
        for ((pair, scale), column) in pairs.into_iter().zip(PREVIEW_SCALE).zip([1.0, 2.3]) {
            let x = panel.x + column * cell;
            let bottom = panel.y + 3.4 * cell - (1.0 - scale) * cell;
            let step = cell * scale;
            for (blossom, y) in [(pair.pivot, bottom - step / 2.0), (pair.satellite, bottom - 1.5 * step)] {
                let sprite = Sprite { tint, ..Sprite::new(Image::Blossom(blossom), 0.0, 0.0).scaled(scale) };
                self.image(layout, (x, y), &sprite, 1.0, None);
            }
        }
    }

    /// Un quadrilatero dato in pixel, ruotato di `rotation` radianti in senso antiorario.
    fn quad(
        &mut self,
        layout: &Layout,
        (x, y): (f32, f32),
        (half_width, half_height): (f32, f32),
        rotation: f32,
        paint: Paint,
    ) {
        let (uv_min, uv_max) = paint.uv;
        let (sin, cos) = rotation.sin_cos();
        let window = layout.window;
        let (scale_x, scale_y) = (2.0 / window.width, 2.0 / window.height);
        self.instances.push(Instance {
            centre: [x * scale_x - 1.0, 1.0 - y * scale_y],
            axis_x: [cos * half_width * scale_x, sin * half_width * scale_y],
            axis_y: [-sin * half_height * scale_x, cos * half_height * scale_y],
            uv_min,
            uv_max,
            colour: paint.colour,
            light: paint.light,
        });
        self.extend(Draw::Sprites(paint.texture), paint.clip);
    }
}

fn multiply(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] * right[0], left[1] * right[1], left[2] * right[2]]
}

/// Le decorazioni e i fiori che il vento sfoglia volano sopra tutto, anche fuori dal campo.
fn is_loose(sprite: &Sprite) -> bool {
    matches!(sprite.image, Image::Petal(..) | Image::Sparkle) || sprite.bloom.peel > 0.0
}

/// Un valore tra `low` e `high`: `t` va da 0 a 1.
fn between((low, high): (f32, f32), t: f32) -> f32 {
    low + (high - low) * t
}

fn grow(rect: Rect, by: f32) -> Rect {
    Rect { x: rect.x - by, y: rect.y - by, width: rect.width + 2.0 * by, height: rect.height + 2.0 * by }
}

#[cfg(test)]
mod tests;
