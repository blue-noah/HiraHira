//! Come si disegna un rig (ADR 0010): dai dati del catalogo ai petali, ciascuno con la sua posa.
//!
//! I fiori, con le loro forme e i loro colori, stanno nel catalogo (`hirahira_garden`, ADR 0012).
//! Qui ci sono il resto delle immagini della scena, anch'esse rig: steli, boccioli con la brina,
//! stelline e petali in volo; e la sagoma di atterraggio, che è il contorno del rig del suo fiore.
//!
//! Le unità sono quelle del fiore: un petalo lungo 1 arriva al bordo del fiore; y va verso l'alto.
//! Gli angoli delle corone girano in senso orario da mezzogiorno, come i petali sul quadrante.

use core::f32::consts::{PI, TAU};

use hirahira_game::{Bloom, Image, Tint};
pub use hirahira_garden::Shape;
use hirahira_garden::{Blossom, Fill, Palette, Point, Rig, Season, Whorl};

use crate::tessellate::{Polygon, flatten, polygon};

/// Come si disegna un'immagine della scena.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// I petali di un rig, con questi colori al posto dei suoi: i petali in volo prendono quelli
    /// del fiore da cui vengono.
    Rig(&'static Rig, Palette),
    /// La sagoma piatta di un fiore del catalogo.
    Silhouette(Blossom),
}

/// Il rig con cui si disegna un fiore del catalogo. Il gioco usa sempre [`catalogue`]; uno strumento
/// può darne di suoi, come l'esempio `amiga` per i fiori piccoli dell'Amiga.
pub type Rigs = fn(Blossom) -> &'static Rig;

/// Il rig del fiore nel catalogo.
#[must_use]
pub const fn catalogue(blossom: Blossom) -> &'static Rig {
    &blossom.flower().rig
}

/// Come si disegna l'immagine nella stagione mostrata: un posto diventa il suo fiore di stagione,
/// con il rig che gli danno `rigs`.
#[must_use]
pub fn look(image: Image, season: Season, rigs: Rigs) -> Look {
    let plain = |rig: &'static Rig| Look::Rig(rig, rig.palette);
    let flower = |variety| Blossom::new(season, variety);
    match image {
        Image::Blossom(variety) => plain(rigs(flower(variety))),
        Image::Ghost(variety) => Look::Silhouette(flower(variety)),
        Image::Bridge => plain(&BRIDGE),
        Image::Frost => plain(&FROST),
        Image::Sparkle => plain(&SPARKLE),
        Image::Petal(shape, tint) => {
            let palette = match tint {
                Tint::Blossom(variety) => rigs(flower(variety)).palette,
                Tint::Frost => FROST.palette,
            };
            Look::Rig(&PETALS[usize::from(shape).min(PETALS.len() - 1)], palette)
        }
    }
}

/// Una forma tassellata nel buffer della GPU: quella di un petalo o la sagoma di un fiore.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    /// La forma di un petalo.
    Shape(Shape),
    /// La sagoma di un fiore del catalogo.
    Silhouette(Blossom),
}

impl Form {
    /// Tutte le forme, nell'ordine dei loro triangoli nel buffer: prima i petali, poi le sagome.
    pub fn all() -> impl Iterator<Item = Self> {
        Shape::ALL.into_iter().map(Self::Shape).chain(Blossom::all().map(Self::Silhouette))
    }

    /// La posizione della forma in [`Form::all`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Shape(shape) => shape.index(),
            Self::Silhouette(blossom) => Shape::ALL.len() + blossom.index(),
        }
    }

    /// Il contorno della forma, pronto da tassellare: la sagoma di un fiore è quella del rig che
    /// gli danno `rigs`.
    #[must_use]
    pub fn polygon(self, rigs: Rigs) -> Polygon {
        match self {
            Self::Shape(shape) => polygon(shape.outline()),
            Self::Silhouette(blossom) => silhouette(rigs(blossom)),
        }
    }
}

/// In quante direzioni si misura la sagoma di un fiore.
const RAYS: u16 = 120;
/// Dove nessun elemento copre una direzione, la sagoma resta comunque attorno al centro.
const SILHOUETTE_CORE: f32 = 0.05;
/// La sagoma ha un colore solo: la sfumatura comincia e finisce sotto di lei.
const FLAT: (f32, f32) = (-3.0, -2.0);

/// La sagoma del fiore aperto e fermo: in ogni direzione dal centro, il punto più lontano che un
/// suo elemento copre. È stellata rispetto al centro, quindi si tassella come un petalo.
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

/// Dove il raggio dal centro nella direzione `direction` attraversa il segmento: la distanza dal
/// centro, se lo attraversa.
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

/// Una trasformazione affine del piano: `[x, y]` va in `[a x + c y + e, b x + d y + f]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    /// Dove va il vettore (1, 0).
    pub x_axis: [f32; 2],
    /// Dove va il vettore (0, 1).
    pub y_axis: [f32; 2],
    /// Dove va l'origine.
    pub origin: [f32; 2],
}

impl Affine {
    /// La trasformazione che lascia tutto com'è.
    pub const IDENTITY: Self = Self { x_axis: [1.0, 0.0], y_axis: [0.0, 1.0], origin: [0.0, 0.0] };

    /// Lo spostamento di (x, y).
    #[must_use]
    pub const fn translation(x: f32, y: f32) -> Self {
        Self { origin: [x, y], ..Self::IDENTITY }
    }

    /// L'allargamento di `x` in orizzontale e di `y` in verticale.
    #[must_use]
    pub const fn scale(x: f32, y: f32) -> Self {
        Self { x_axis: [x, 0.0], y_axis: [0.0, y], origin: [0.0, 0.0] }
    }

    /// La rotazione di `angle` radianti in senso antiorario.
    #[must_use]
    pub fn rotation(angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        Self { x_axis: [cos, sin], y_axis: [-sin, cos], origin: [0.0, 0.0] }
    }

    /// Prima `inner`, poi questa trasformazione.
    #[must_use]
    pub fn then(self, inner: Self) -> Self {
        Self {
            x_axis: self.vector(inner.x_axis),
            y_axis: self.vector(inner.y_axis),
            origin: self.apply(inner.origin),
        }
    }

    /// Dove va il punto.
    #[must_use]
    pub fn apply(self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [dx, dy] = self.vector([x, y]);
        [dx + self.origin[0], dy + self.origin[1]]
    }

    fn vector(self, [x, y]: [f32; 2]) -> [f32; 2] {
        [self.x_axis[0] * x + self.y_axis[0] * y, self.x_axis[1] * x + self.y_axis[1] * y]
    }
}

/// Lo scostamento di un petalo dalla sua posizione di riposo, in unità del fiore.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PetalPose {
    /// Lo spostamento.
    pub offset: [f32; 2],
    /// La rotazione attorno al centro del fiore, in radianti in senso orario.
    pub turn: f32,
    /// In che parte della sua distanza dal centro sta la base del petalo.
    pub reach: f32,
    /// L'allargamento del petalo nelle sue unità: una larghezza negativa lo ribalta.
    pub scale: [f32; 2],
    /// L'opacità, da 0 a 1.
    pub opacity: f32,
}

impl PetalPose {
    /// Il petalo a riposo.
    pub const REST: Self =
        Self { offset: [0.0, 0.0], turn: 0.0, reach: 1.0, scale: [1.0, 1.0], opacity: 1.0 };

    /// Il petalo `seed` del fiore, che il vento stacca al turno `rank`: aperto, fremente e
    /// sfogliato come dice `bloom`.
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

    /// Una parte del centro: si stringe con i petali quando il fiore si chiude e svanisce mentre il
    /// vento lo sfoglia.
    #[must_use]
    pub fn centre(bloom: Bloom) -> Self {
        let size = between(CUP_CENTRE, bloom.open.clamp(0.0, 1.0));
        let opacity = (1.0 - bloom.peel / CENTRE_FADE).clamp(0.0, 1.0);
        Self { reach: size, scale: [size, size], opacity, ..Self::REST }
    }

    /// Il petalo che il vento porta via: si stacca quando `peel` supera il suo turno (`rank`, da 0
    /// per il più a destra a 1), poi vola a destra a spirale, si ribalta e svanisce.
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

/// Un valore tra `low` e `high`: `t` va da 0 a 1.
fn between((low, high): (f32, f32), t: f32) -> f32 {
    low + (high - low) * t
}

/// Il centro sparisce quando la sfoglia arriva a questa parte.
const CENTRE_FADE: f32 = 1.0 / 1.8;
/// Da chiuso ad aperto, come nella proposta approvata: la distanza dei petali dal centro, la loro
/// larghezza e lunghezza, la grandezza del centro.
const CUP_REACH: (f32, f32) = (0.7, 1.0);
const CUP_WIDTH: (f32, f32) = (0.75, 1.0);
const CUP_LENGTH: (f32, f32) = (0.45, 1.0);
const CUP_CENTRE: (f32, f32) = (0.6, 1.0);
/// Il fremito: quanto gira ogni petalo, in radianti, e quanto si allunga.
const QUIVER: f32 = 0.045;
const QUIVER_STRETCH: f32 = 0.03;

/// Un petalo pronto da disegnare.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// La forma.
    pub shape: Shape,
    /// Dalle unità del petalo a quelle del fiore.
    pub transform: Affine,
    /// Il colore.
    pub fill: Fill,
    /// L'opacità, da 0 a 1.
    pub opacity: f32,
    /// Un numero diverso per ogni petalo del fiore, per variare le pennellate.
    pub seed: u16,
}

/// I petali del fiore, nell'ordine in cui disegnarli, ciascuno nella posa che `bloom` gli dà.
pub fn petals(rig: &'static Rig, bloom: Bloom) -> impl Iterator<Item = Placed> {
    let ranks = ranks(rig);
    elements(rig).enumerate().map(move |(seed, (whorl, angle))| {
        let seed = u16::try_from(seed).unwrap_or(u16::MAX);
        let pose = if whorl.fill.is_petal() {
            PetalPose::of(bloom, ranks.rank(seed), seed)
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

/// Ogni elemento del fiore con la sua corona e il suo angolo, in senso orario da mezzogiorno.
fn elements(rig: &'static Rig) -> impl Iterator<Item = (&'static Whorl, f32)> + Clone {
    rig.whorls.iter().flat_map(|whorl| {
        (0..whorl.count)
            .map(move |index| (whorl, (f32::from(index) + whorl.offset) / f32::from(whorl.count) * TAU))
    })
}

/// In che ordine il vento stacca i petali: prima quelli più a destra.
fn ranks(rig: &'static Rig) -> Ranks {
    let mut keys = [f32::MIN; MAX_ELEMENTS];
    let mut petals = 0;
    for (key, (whorl, angle)) in keys.iter_mut().zip(elements(rig)) {
        if whorl.fill.is_petal() {
            // Una corona attaccata al centro conta come se arrivasse al bordo.
            let reach = if whorl.distance > 0.0 { whorl.distance } else { 1.0 };
            *key = whorl.at[0] + angle.sin() * reach;
            petals += 1;
        }
    }
    Ranks { keys, petals }
}

/// Gli elementi più numerosi che un fiore può avere.
const MAX_ELEMENTS: usize = Rig::MAX_ELEMENTS;

/// I turni dei petali nella sfoglia.
#[derive(Clone, Copy, Debug)]
struct Ranks {
    keys: [f32; MAX_ELEMENTS],
    petals: u16,
}

impl Ranks {
    /// Il turno del petalo, da 0 per il più a destra a 1 per il più a sinistra.
    fn rank(&self, seed: u16) -> f32 {
        let index = usize::from(seed).min(MAX_ELEMENTS - 1);
        let key = self.keys[index];
        let before = self
            .keys
            .iter()
            .enumerate()
            .filter(|(other, value)| value.total_cmp(&key).then_with(|| index.cmp(other)).is_gt())
            .count();
        let before = u16::try_from(before).unwrap_or(u16::MAX);
        f32::from(before) / f32::from(self.petals.saturating_sub(1).max(1))
    }
}

/// Un numero tra 0 e 1 che sembra a caso, sempre lo stesso per lo stesso seme.
#[must_use]
pub fn hash(seed: u16) -> f32 {
    let mut value = u32::from(seed).wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    value ^= value >> 15;
    value = value.wrapping_mul(0x2C1B_3C6D);
    value ^= value >> 12;
    f32::from(u16::try_from(value >> 16).unwrap_or(u16::MAX)) / 65536.0
}

/// Lo stelo tra due fiori uguali vicini: un filo verde da un centro all'altro, sotto i fiori, con
/// due foglie che spuntano nel mezzo, una verso l'alto e una verso il basso.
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

/// Un bocciolo chiuso coperto di brina, visto di fianco: una palla di ghiaccio grigia alla base e
/// bianca di brina in cima, con i petali chiusi davanti e qualche cristallo. Il vento lo sfoglia
/// come un fiore.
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

/// Uno scoppio di stelline di grandezze diverse e qualche puntino.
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

/// I petali che volano: un petalo solo, centrato, con la tacca, a punta o tondo. I colori arrivano
/// dal fiore da cui viene.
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
