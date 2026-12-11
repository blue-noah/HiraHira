//! Traduce una scena in quadrilateri pronti per la GPU, raggruppati per texture e ritaglio.

use core::ops::Range;

use hirahira_core::{PairKinds, Season};
use hirahira_game::{Image, Pose, Scene, Sprite};

use crate::atlas::{self, TILE_SPAN};
use crate::digits;
use crate::layout::{Layout, Rect};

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

/// Un gruppo di istanze disegnate con la stessa texture e lo stesso ritaglio.
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    /// La texture.
    pub texture: Texture,
    /// Il ritaglio in pixel, se c'è.
    pub clip: Option<Rect>,
    /// Le istanze del gruppo.
    pub instances: Range<u32>,
}

/// Tutto ciò che la GPU deve disegnare in un frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// Le istanze di tutti i gruppi.
    pub instances: Vec<Instance>,
    /// I gruppi, nell'ordine in cui disegnarli.
    pub batches: Vec<Batch>,
}

/// Come dipingere un quadrilatero: la porzione di texture, il colore e la luce.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Paint {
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

        let start = frame.start();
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
        frame.close(Texture::White, None, start);

        let season = background.tint;
        let lit = |sprite: &Sprite| Sprite { tint: multiply(sprite.tint, season), ..*sprite };
        let start = frame.start();
        for sprite in scene.sprites.iter().filter(|sprite| !is_particle(sprite.image)) {
            frame.sprite(layout, &lit(sprite));
        }
        frame.close(Texture::Atlas, Some(layout.board), start);

        let start = frame.start();
        frame.preview(layout, scene.preview, season);
        for sprite in scene.sprites.iter().filter(|sprite| is_particle(sprite.image)) {
            frame.sprite(layout, &lit(sprite));
        }
        frame.close(Texture::Atlas, None, start);
        frame
    }

    fn start(&self) -> u32 {
        u32::try_from(self.instances.len()).unwrap_or(u32::MAX)
    }

    fn close(&mut self, texture: Texture, clip: Option<Rect>, start: u32) {
        let end = self.start();
        if end > start {
            self.batches.push(Batch { texture, clip, instances: start..end });
        }
    }

    /// Lo sfondo copre tutta la finestra, tagliando ciò che avanza.
    fn background(&mut self, layout: &Layout, season: Season, opacity: f32) {
        let start = self.start();
        let window = layout.window;
        let aspect = window.width / window.height;
        let (half_u, half_v) = if aspect > BACKGROUND_ASPECT {
            (0.5, 0.5 * BACKGROUND_ASPECT / aspect)
        } else {
            (0.5 * aspect / BACKGROUND_ASPECT, 0.5)
        };
        let centre = (window.width / 2.0, window.height / 2.0);
        let uv = ([0.5 - half_u, 0.5 - half_v], [0.5 + half_u, 0.5 + half_v]);
        let paint = Paint { uv, colour: [opacity; 4], light: [0.0; 3] };
        self.quad(layout, centre, (window.width / 2.0, window.height / 2.0), 0.0, paint);
        self.close(Texture::Background(season), None, start);
    }

    fn rect(&mut self, layout: &Layout, rect: Rect, colour: [f32; 4]) {
        let centre = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
        let paint = Paint { uv: ([0.0, 0.0], [1.0, 1.0]), colour, light: [0.0; 3] };
        self.quad(layout, centre, (rect.width / 2.0, rect.height / 2.0), 0.0, paint);
    }

    fn sprite(&mut self, layout: &Layout, sprite: &Sprite) {
        let centre = layout.on_board(sprite.x, sprite.y);
        let opacity =
            if matches!(sprite.image, Image::Ghost(_)) { GHOST_OPACITY } else { 1.0 } * sprite.opacity;
        self.image(layout, centre, sprite, opacity);
    }

    /// Lo sprite con il centro in pixel: la sua posizione sul campo non conta.
    fn image(&mut self, layout: &Layout, centre: (f32, f32), sprite: &Sprite, opacity: f32) {
        let half = TILE_SPAN * layout.cell / 2.0;
        let [red, green, blue] = atlas::tint(sprite.image);
        let [tint_red, tint_green, tint_blue] = sprite.tint;
        let colour =
            [red * tint_red * opacity, green * tint_green * opacity, blue * tint_blue * opacity, opacity];
        let glow = sprite.light * opacity;
        let paint = Paint { uv: atlas::uv(sprite.image), colour, light: LIGHT.map(|value| value * glow) };
        self.quad(layout, centre, (half * sprite.scale_x, half * sprite.scale_y), sprite.rotation, paint);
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
                let sprite = Sprite {
                    tint,
                    ..Sprite::new(Image::Blossom(blossom, Pose::Idle), 0.0, 0.0).scaled(scale)
                };
                self.image(layout, (x, y), &sprite, 1.0);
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
    }
}

fn multiply(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] * right[0], left[1] * right[1], left[2] * right[2]]
}

const fn is_particle(image: Image) -> bool {
    matches!(image, Image::Petal(..) | Image::Sparkle)
}

fn grow(rect: Rect, by: f32) -> Rect {
    Rect { x: rect.x - by, y: rect.y - by, width: rect.width + 2.0 * by, height: rect.height + 2.0 * by }
}

#[cfg(test)]
mod tests;
