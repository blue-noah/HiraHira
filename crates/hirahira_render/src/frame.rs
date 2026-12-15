//! Traduce una scena in istanze pronte per la GPU: quadrilateri per gli sfondi, ornamenti per il
//! rotolo e la tavoletta (ADR 0016), petali per fiori e segni a mano (ADR 0010), lettere per il
//! testo del menu (ADR 0021), raggruppati per disegno e ritaglio nell'ordine della scena.

use core::ops::Range;

use hirahira_game::{Background, Bloom, Image, MenuView, Scene, Sprite};
use hirahira_garden::{Blossom, Fill, Palette, Rgb, Rig, Season};

use crate::backdrop::{Backdrops, Layer};
use crate::ink::{Mark, Stroke};
use crate::layout::{Layout, Rect};
use crate::menu;
use crate::mount::{self, Kind, Ornament};
use crate::rig::{self, Affine, Form, Look, Rigs};
use crate::text::Letter;

/// Un quadrilatero di sfondo, in coordinate normalizzate del dispositivo (da -1 a 1,
/// y verso l'alto).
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
    /// Quanto spegnere il colore verso i grigi, da 0 a 1.
    pub grey: f32,
}

impl Instance {
    /// La dimensione di un'istanza nel buffer della GPU.
    pub const SIZE: usize = 15 * 4;

    /// I byte da copiare nel buffer della GPU, nell'ordine dello shader.
    pub fn write(&self, out: &mut Vec<u8>) {
        let floats = [self.centre, self.axis_x, self.axis_y, self.uv_min, self.uv_max]
            .into_iter()
            .flatten()
            .chain(self.colour)
            .chain([self.grey]);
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
    /// Un pixel bianco, tinto dal colore dell'istanza: il colore medio di uno sfondo che non è
    /// ancora arrivato (ADR 0017).
    Tone,
}

/// Un petalo di un'immagine vettoriale, con la sua forma già nel buffer dei vertici.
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

/// Una lettera del testo, con la sua forma già nel buffer dei vertici.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Print {
    /// L'origine della lettera sulla linea di base, in coordinate normalizzate del dispositivo.
    pub origin: [f32; 2],
    /// Un em in coordinate normalizzate, in orizzontale e in verticale.
    pub em: [f32; 2],
    /// Un pixel in coordinate normalizzate: la frangia dell'orlo è larga un pixel.
    pub pixel: [f32; 2],
    /// Il colore dell'inchiostro e l'opacità.
    pub ink: [f32; 4],
    /// Quanto si vede la carta attraverso l'inchiostro, e lo scostamento della trama.
    pub grain: [f32; 3],
}

impl Print {
    /// La dimensione di una lettera nel buffer della GPU.
    pub const SIZE: usize = 13 * 4;

    /// I byte da copiare nel buffer della GPU, nell'ordine dello shader.
    pub fn write(&self, out: &mut Vec<u8>) {
        let floats =
            [self.origin, self.em, self.pixel].into_iter().flatten().chain(self.ink).chain(self.grain);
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
    Petals(Form),
    /// Le parti del rotolo e della tavoletta, da [`Frame::ornaments`].
    Ornaments,
    /// Tratti a mano con una forma, da [`Frame::petals`].
    Ink(Stroke),
    /// Lettere con un glifo del font, da [`Frame::prints`].
    Letter(usize),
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
    /// I petali e i tratti a mano di tutti i gruppi.
    pub petals: Vec<Petal>,
    /// Le parti del rotolo e della tavoletta di tutti i gruppi.
    pub ornaments: Vec<Ornament>,
    /// Le lettere di tutti i gruppi.
    pub prints: Vec<Print>,
    /// I gruppi, nell'ordine in cui disegnarli.
    pub batches: Vec<Batch>,
}

/// Come dipingere un quadrilatero: la texture, la porzione di texture e il colore.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Paint {
    texture: Texture,
    uv: ([f32; 2], [f32; 2]),
    colour: [f32; 4],
}

/// La luce che si somma alle immagini: un bianco caldo.
const LIGHT: [f32; 3] = [1.0, 0.94, 0.89];
/// Quanto si vede la tavoletta dietro il menu srotolato del tutto: quasi niente.
const TABLET_UNDER_MENU: f32 = 0.06;
/// La sagoma di atterraggio è appena accennata, con pennellate leggere.
const GHOST_OPACITY: f32 = 0.3;
const GHOST_BRUSH: f32 = 0.35;
/// Il rapporto larghezza / altezza degli sfondi.
const BACKGROUND_ASPECT: f32 = 16.0 / 9.0;
/// Il raggio di un'immagine vettoriale, in celle: un petalo lungo 1 arriva fin qui.
const FLOWER_RADIUS: f32 = 0.47;
/// Quanto si vedono le pennellate sui petali, da 0 a 1.
const BRUSH_STRENGTH: f32 = 0.75;
/// Quanto è scuro il bordo da acquerello dei petali, da 0 a 1.
const EDGE_STRENGTH: f32 = 1.0;
/// La banda del riflesso entra prima del fiore ed esce dopo: dove sta all'inizio e alla fine.
const SHINE_PATH: (f32, f32) = (-0.2, 1.2);
/// Dove sta la banda quando non c'è riflesso: lontana da ogni petalo.
const NO_SHINE: f32 = -10.0;
/// Quanto si vede la carta attraverso l'inchiostro delle lettere, da 0 a 1.
const LETTER_GRAIN: f32 = 0.25;

impl Frame {
    /// Il frame della scena con questa disposizione, con tutti i dipinti degli sfondi appesi.
    #[must_use]
    pub fn new(scene: &Scene, layout: &Layout) -> Self {
        Self::with_backdrops(scene, layout, &Backdrops::HUNG)
    }

    /// Il frame della scena con questa disposizione, mentre i dipinti degli sfondi arrivano
    /// (ADR 0017).
    #[must_use]
    pub fn with_backdrops(scene: &Scene, layout: &Layout, backdrops: &Backdrops) -> Self {
        Self::scene(scene, layout, backdrops, 1.0, rig::catalogue)
    }

    /// Il frame della scena, con la tavoletta che si vede quanto dice `tablet`, da 0 a 1, e i
    /// fiori disegnati con i rig di `rigs`.
    fn scene(scene: &Scene, layout: &Layout, backdrops: &Backdrops, tablet: f32, rigs: Rigs) -> Self {
        let mut frame = Self::default();
        let background = scene.background;
        if background.mix < 1.0 {
            frame.background(layout, backdrops.layer(background.previous, 1.0), background.previous);
        }
        frame.background(layout, backdrops.layer(background.season, background.mix), background.season);

        for ornament in mount::behind(layout, &background) {
            let opacity = if matches!(ornament.kind, Kind::Ema | Kind::Niche) { tablet } else { 1.0 };
            frame.ornament(Ornament { opacity, ..ornament }, None);
        }
        for mark in mount::scroll_marks(layout, &background) {
            frame.mark(layout, &mark, None);
        }
        for mark in mount::tablet_marks(layout, &background, scene.score) {
            frame.mark(layout, &Mark { opacity: mark.opacity * tablet, ..mark }, None);
        }

        // I fiori sono quelli della stagione mostrata; durante l'onda del cambio di stagione quelli
        // che il vento non ha ancora trasformato sono della stagione precedente (ADR 0018).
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
        for sprite in scene.sprites.iter().filter(|sprite| is_loose(sprite)) {
            frame.sprite(layout, (shown(&background, sprite.previous), rigs), &lit(sprite), None);
        }
        frame.fade_to_grey(scene.grey);
        frame
    }

    /// Il frame della scena con il menu appeso davanti, se c'è. Il menu non si spegne in grigio:
    /// è la partita dietro di lui a essere in pausa. Mentre il menu si srotola la tavoletta svanisce
    /// quasi del tutto, perché il rotolo non la tagli a metà; torna mentre si arrotola.
    #[must_use]
    pub fn with_menu(scene: &Scene, layout: &Layout, backdrops: &Backdrops, menu: Option<&MenuView>) -> Self {
        Self::with_rigs(scene, layout, backdrops, menu, rig::catalogue)
    }

    /// Come [`Frame::with_menu`], con i fiori disegnati con i rig di `rigs` invece di quelli del
    /// catalogo: il gioco non lo usa, gli strumenti sì.
    #[must_use]
    pub fn with_rigs(
        scene: &Scene,
        layout: &Layout,
        backdrops: &Backdrops,
        menu: Option<&MenuView>,
        rigs: Rigs,
    ) -> Self {
        let tablet = menu.map_or(1.0, |view| 1.0 - (1.0 - TABLET_UNDER_MENU) * view.unrolled.clamp(0.0, 1.0));
        let mut frame = Self::scene(scene, layout, backdrops, tablet, rigs);
        if let Some(view) = menu {
            frame.menu(layout, &scene.background, view, rigs);
        }
        frame
    }

    /// Il rotolo del menu: la seta, la carta e ciò che vi è dipinto, tagliati dove arriva il rullo;
    /// poi bastone, rullo e cordino.
    fn menu(&mut self, layout: &Layout, background: &Background, view: &MenuView, rigs: Rigs) {
        let drawing = menu::draw(layout, background, view);
        // I fiori del menu hanno le sue celle, che su un telefono sono più grandi di quelle del campo.
        let layout = &menu::menu_layout(layout, view.sheet);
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

    /// Spegne il colore di tutto verso i grigi: lo sfondo e il rotolo negli shader, i petali e i
    /// tratti a mano qui.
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

    /// L'ultima istanza aggiunta entra nel gruppo in corso, se si disegna allo stesso modo, o ne
    /// apre uno nuovo.
    fn extend(&mut self, draw: Draw, clip: Option<Rect>) {
        let count = match draw {
            Draw::Sprites(_) => self.instances.len(),
            Draw::Petals(_) | Draw::Ink(_) => self.petals.len(),
            Draw::Ornaments => self.ornaments.len(),
            Draw::Letter(_) => self.prints.len(),
        };
        let end = u32::try_from(count).unwrap_or(u32::MAX);
        match self.batches.last_mut() {
            Some(last) if last.draw == draw && last.clip == clip => last.instances.end = end,
            _ => self.batches.push(Batch { draw, clip, instances: end - 1..end }),
        }
    }

    /// Lo sfondo copre tutta la finestra, tagliando ciò che avanza: il colore medio della stagione
    /// finché il dipinto non c'è, poi il dipinto.
    fn background(&mut self, layout: &Layout, layer: Layer, season: Season) {
        let window = layout.window;
        let centre = (window.width / 2.0, window.height / 2.0);
        if let Some(colour) = layer.tone {
            let uv = ([0.0, 0.0], [1.0, 1.0]);
            self.quad(layout, centre, centre, Paint { texture: Texture::Tone, uv, colour });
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
        self.quad(
            layout,
            centre,
            (window.width / 2.0, window.height / 2.0),
            Paint { texture, uv, colour: [opacity; 4] },
        );
    }

    fn ornament(&mut self, ornament: Ornament, clip: Option<Rect>) {
        self.ornaments.push(ornament);
        self.extend(Draw::Ornaments, clip);
    }

    fn mark(&mut self, layout: &Layout, mark: &Mark, clip: Option<Rect>) {
        self.petals.push(mark.petal(layout));
        self.extend(Draw::Ink(mark.stroke), clip);
    }

    /// Una lettera, con la trama della carta che cambia da una lettera all'altra.
    fn letter(&mut self, layout: &Layout, letter: &Letter, clip: Option<Rect>) {
        let window = layout.window;
        let (scale_x, scale_y) = (2.0 / window.width, 2.0 / window.height);
        let [x, y] = letter.origin;
        let [red, green, blue] = letter.colour;
        self.prints.push(Print {
            origin: [x * scale_x - 1.0, 1.0 - y * scale_y],
            em: [letter.size * scale_x, letter.size * scale_y],
            pixel: [scale_x, scale_y],
            ink: [red, green, blue, letter.opacity],
            grain: [LETTER_GRAIN, (x / letter.size.max(1.0)).fract(), (y / letter.size.max(1.0)).fract()],
        });
        self.extend(Draw::Letter(letter.glyph), clip);
    }

    fn sprite(&mut self, layout: &Layout, drawn: (Season, Rigs), sprite: &Sprite, clip: Option<Rect>) {
        self.image(layout, drawn, layout.on_board(sprite.x, sprite.y), sprite, clip);
    }

    /// Lo sprite con il centro in pixel: la sua posizione sul campo non conta. Ogni immagine è
    /// vettoriale: i petali del suo rig o la sagoma di un fiore, nella stagione e con i rig dati.
    fn image(
        &mut self,
        layout: &Layout,
        (season, rigs): (Season, Rigs),
        (x, y): (f32, f32),
        sprite: &Sprite,
        clip: Option<Rect>,
    ) {
        let window = layout.window;
        let radius = FLOWER_RADIUS * layout.cell;
        let place = Place {
            flower: Affine::rotation(sprite.rotation).then(Affine::scale(sprite.scale_x, sprite.scale_y)),
            centre: [x * 2.0 / window.width - 1.0, 1.0 - y * 2.0 / window.height],
            radius: [radius * 2.0 / window.width, radius * 2.0 / window.height],
            light: LIGHT.map(|value| value * sprite.light * sprite.opacity),
            clip,
        };
        match rig::look(sprite.image, season, rigs) {
            Look::Rig(rig, palette) => self.rig(&place, sprite, rig, palette),
            Look::Silhouette(blossom) => self.silhouette(&place, sprite, rigs(blossom).palette, blossom),
        }
    }

    /// I petali di un rig nelle pose dello stato dei petali, con la scala, la rotazione,
    /// l'opacità, la luce e la tinta dello sprite.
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

    /// La sagoma di un fiore: una forma sola, del colore del corpo dei suoi petali, con il bordo
    /// della base, appena accennata.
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

    /// Le prossime due coppie nelle loro sedi della tavoletta, in verticale come entreranno, nella
    /// fase dell'onda del cambio di stagione che la scena dice per ogni sede.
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

    /// Un quadrilatero dritto, dato in pixel con il centro e metà dei lati.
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
        });
        self.extend(Draw::Sprites(paint.texture), None);
    }
}

/// Dove e come si disegna un'immagine: la trasformazione del fiore allineata allo schermo, il
/// centro e il raggio in coordinate normalizzate, la luce già moltiplicata per l'opacità, il
/// ritaglio.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    flower: Affine,
    centre: [f32; 2],
    radius: [f32; 2],
    light: [f32; 3],
    clip: Option<Rect>,
}

/// Il colore con i primi tre valori spenti di `amount` verso il loro grigio, il quarto com'è.
fn greyed([red, green, blue, extra]: [f32; 4], amount: f32) -> [f32; 4] {
    let grey = LUMA[0] * red + LUMA[1] * green + LUMA[2] * blue;
    let towards = |value: f32| value + (grey - value) * amount;
    [towards(red), towards(green), towards(blue), extra]
}

/// Il peso di rosso, verde e blu nella luminosità (Rec. 709), lo stesso di `shader.wgsl`.
const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// Il colore sRGB moltiplicato per la tinta, con il quarto valore `extra`.
fn tinted(rgb: Rgb, tint: [f32; 3], extra: f32) -> [f32; 4] {
    let [red, green, blue] = multiply(rgb.map(|value| f32::from(value) / 255.0), tint);
    [red, green, blue, extra]
}

fn multiply(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] * right[0], left[1] * right[1], left[2] * right[2]]
}

/// La stagione di cui disegnare un'immagine: quella precedente se l'onda del cambio di stagione
/// non l'ha ancora trasformata.
const fn shown(background: &Background, previous: bool) -> Season {
    if previous { background.previous } else { background.season }
}

/// Le decorazioni e i fiori che il vento sfoglia volano sopra tutto, anche fuori dal campo.
fn is_loose(sprite: &Sprite) -> bool {
    matches!(sprite.image, Image::Petal(..) | Image::Sparkle) || sprite.bloom.peel > 0.0
}

/// Un valore tra `low` e `high`: `t` va da 0 a 1.
fn between((low, high): (f32, f32), t: f32) -> f32 {
    low + (high - low) * t
}

#[cfg(test)]
mod tests;
