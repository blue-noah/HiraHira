//! I fiori come dati: ogni fiore è un rig, cioè corone di petali attorno a un centro (ADR 0010).
//!
//! Un rig non contiene codice: forme, numero e disposizione dei petali, colori. Il renderer lo
//! espande nei petali da disegnare, ciascuno con la sua posa. Il catalogo dei fiori di stagione
//! (`docs/plans/fiori-di-stagione.md`) sarà un elenco di questi dati.
//!
//! Le unità sono quelle del fiore: un petalo lungo 1 arriva al bordo del fiore; y va verso l'alto.
//! Gli angoli delle corone girano in senso orario da mezzogiorno, come i petali sul quadrante.

use core::f32::consts::{PI, TAU};

use hirahira_core::Variety;
use hirahira_game::Bloom;

use crate::tessellate::{Outline, Segment};

/// Un colore in sRGB a 8 bit per canale.
pub type Rgb = [u8; 3];

/// I tre colori di una sfumatura: la base, il corpo a poco meno di metà, la punta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Il colore della base, il più scuro: scurisce anche il bordo.
    pub base: Rgb,
    /// Il colore del corpo.
    pub middle: Rgb,
    /// Il colore della punta, il più chiaro.
    pub tip: Rgb,
}

/// Come si colora una corona.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// Con i colori del fiore, le pennellate e il bordo da acquerello.
    Petal,
    /// Con colori suoi, lisci: stami, pistilli, dischi del centro.
    Plain(Palette),
}

/// Le forme dei petali e delle parti del centro.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    /// Il petalo del sakura, con la tacca in punta.
    Notched,
    /// Un petalo tondo, largo a metà.
    Round,
    /// Un petalo a nastro, lungo e largo quasi uguale fino alla punta tonda.
    Ribbon,
    /// Un petalo corto e carnoso, tondo con una punta appena accennata: le squame di una rosetta.
    Scale,
    /// Un fiorellino di un grappolo, quasi un uovo, centrato.
    Floret,
    /// Un cerchio di raggio 1, centrato.
    Dot,
    /// Un filo dalla base alla punta, largo 1.
    Filament,
}

impl Shape {
    /// Tutte le forme, nell'ordine dei loro triangoli nel buffer della GPU.
    pub const ALL: [Self; 7] =
        [Self::Notched, Self::Round, Self::Ribbon, Self::Scale, Self::Floret, Self::Dot, Self::Filament];

    /// La posizione della forma in [`Shape::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Il contorno della forma.
    #[must_use]
    pub const fn outline(self) -> &'static Outline {
        match self {
            Self::Notched => &NOTCHED,
            Self::Round => &ROUND,
            Self::Ribbon => &RIBBON,
            Self::Scale => &SCALE,
            Self::Floret => &FLORET,
            Self::Dot => &DOT,
            Self::Filament => &FILAMENT,
        }
    }
}

/// Una corona: petali uguali, alla stessa distanza dal centro, distribuiti su un giro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whorl {
    /// La forma dei petali.
    pub shape: Shape,
    /// Quanti petali.
    pub count: u8,
    /// Di quanto la corona è girata, in parti del passo tra due petali.
    pub offset: f32,
    /// Dove sta la base dei petali, dal centro del fiore.
    pub distance: f32,
    /// La lunghezza dei petali.
    pub length: f32,
    /// La larghezza dei petali, in parti della lunghezza.
    pub width: f32,
    /// Il colore.
    pub fill: Fill,
}

/// Un fiore: le corone, dalla più esterna, disegnata per prima, al centro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig {
    /// I colori dei petali.
    pub palette: Palette,
    /// Le corone, nell'ordine in cui si disegnano.
    pub whorls: &'static [Whorl],
}

/// Il rig di un fiore.
#[must_use]
pub const fn rig(blossom: Variety) -> &'static Rig {
    match blossom {
        Variety::First => &SAKURA,
        Variety::Second => &CAMELLIA,
        Variety::Third => &WISTERIA,
        Variety::Fourth => &FORSYTHIA,
        Variety::Fifth => &JADE,
        Variety::Sixth => &WHITE_CAMELLIA,
    }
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

impl Rig {
    /// I petali del fiore, nell'ordine in cui disegnarli, ciascuno nella posa che `bloom` gli dà.
    pub fn petals(&'static self, bloom: Bloom) -> impl Iterator<Item = Placed> {
        let ranks = self.ranks();
        self.elements().enumerate().map(move |(seed, (whorl, angle))| {
            let seed = u16::try_from(seed).unwrap_or(u16::MAX);
            let pose = match whorl.fill {
                Fill::Petal => PetalPose::of(bloom, ranks.rank(seed), seed),
                Fill::Plain(_) => PetalPose::centre(bloom),
            };
            let transform = Affine::translation(pose.offset[0], pose.offset[1])
                .then(Affine::rotation(-(angle + pose.turn)))
                .then(Affine::translation(0.0, whorl.distance * pose.reach))
                .then(Affine::scale(
                    whorl.width * whorl.length * pose.scale[0],
                    whorl.length * pose.scale[1],
                ));
            Placed { shape: whorl.shape, transform, fill: whorl.fill, opacity: pose.opacity, seed }
        })
    }

    /// Ogni elemento del fiore con la sua corona e il suo angolo, in senso orario da mezzogiorno.
    fn elements(&'static self) -> impl Iterator<Item = (&'static Whorl, f32)> + Clone {
        self.whorls.iter().flat_map(|whorl| {
            (0..whorl.count)
                .map(move |index| (whorl, (f32::from(index) + whorl.offset) / f32::from(whorl.count) * TAU))
        })
    }

    /// In che ordine il vento stacca i petali: prima quelli più a destra.
    fn ranks(&'static self) -> Ranks {
        let mut keys = [f32::MIN; MAX_ELEMENTS];
        let mut petals = 0;
        for (key, (whorl, angle)) in keys.iter_mut().zip(self.elements()) {
            if whorl.fill == Fill::Petal {
                // Una corona attaccata al centro conta come se arrivasse al bordo.
                let reach = if whorl.distance > 0.0 { whorl.distance } else { 1.0 };
                *key = angle.sin() * reach;
                petals += 1;
            }
        }
        Ranks { keys, petals }
    }
}

/// Gli elementi più numerosi che un fiore può avere.
const MAX_ELEMENTS: usize = 32;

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

const fn whorl(shape: Shape, count: u8, offset: f32, length: f32, width: f32) -> Whorl {
    Whorl { shape, count, offset, distance: 0.0, length, width, fill: Fill::Petal }
}

const fn centre(shape: Shape, count: u8, distance: f32, length: f32, width: f32, palette: Palette) -> Whorl {
    Whorl { shape, count, offset: 0.0, distance, length, width, fill: Fill::Plain(palette) }
}

const fn plain(colour: Rgb, lighter: Rgb) -> Palette {
    Palette { base: colour, middle: colour, tip: lighter }
}

const SAKURA_STAMEN: Palette = plain([206, 92, 132], [226, 118, 156]);
const SAKURA: Rig = Rig {
    palette: Palette { base: [217, 102, 143], middle: [244, 166, 192], tip: [251, 211, 224] },
    whorls: &[
        whorl(Shape::Notched, 5, 0.0, 1.0, 0.74),
        Whorl { offset: 0.16, ..centre(Shape::Filament, 5, 0.0, 0.32, 0.11, SAKURA_STAMEN) },
        Whorl { offset: 0.66, ..centre(Shape::Filament, 4, 0.0, 0.25, 0.14, SAKURA_STAMEN) },
        Whorl { offset: 0.16, ..centre(Shape::Dot, 5, 0.32, 0.045, 1.0, SAKURA_STAMEN) },
        Whorl { offset: 0.66, ..centre(Shape::Dot, 4, 0.25, 0.045, 1.0, SAKURA_STAMEN) },
        centre(Shape::Dot, 1, 0.0, 0.08, 1.0, SAKURA_STAMEN),
    ],
};

const CAMELLIA_POLLEN: Palette = plain([242, 193, 78], [250, 214, 120]);
const CAMELLIA: Rig = Rig {
    palette: Palette { base: [126, 15, 30], middle: [200, 32, 58], tip: [240, 100, 120] },
    whorls: CAMELLIA_WHORLS,
};
/// Il sesto posto, finché il catalogo dei fiori di stagione non gli dà un fiore: una camelia
/// bianca, che si distingue da tutti gli altri per colore.
const WHITE_CAMELLIA: Rig = Rig {
    palette: Palette { base: [176, 172, 186], middle: [232, 230, 236], tip: [255, 255, 255] },
    whorls: CAMELLIA_WHORLS,
};
const CAMELLIA_WHORLS: &[Whorl] = &[
    whorl(Shape::Round, 7, 0.0, 1.0, 0.95),
    whorl(Shape::Round, 5, 0.3, 0.72, 0.82),
    whorl(Shape::Round, 3, 0.5, 0.46, 0.72),
    centre(Shape::Dot, 1, 0.0, 0.2, 1.0, plain([200, 138, 26], [214, 156, 40])),
    centre(Shape::Dot, 8, 0.12, 0.055, 1.0, CAMELLIA_POLLEN),
    centre(Shape::Dot, 1, 0.0, 0.055, 1.0, CAMELLIA_POLLEN),
];

const WISTERIA: Rig = Rig {
    palette: Palette { base: [91, 58, 156], middle: [154, 114, 217], tip: [216, 200, 246] },
    whorls: &[
        Whorl { distance: 0.66, ..whorl(Shape::Floret, 10, 0.0, 0.52, 1.0) },
        Whorl { distance: 0.32, ..whorl(Shape::Floret, 6, 0.29, 0.52, 1.0) },
        whorl(Shape::Floret, 1, 0.0, 0.52, 1.0),
    ],
};

const FORSYTHIA: Rig = Rig {
    palette: Palette { base: [217, 138, 16], middle: [255, 197, 46], tip: [255, 231, 160] },
    whorls: &[
        whorl(Shape::Ribbon, 4, 0.44, 1.15, 0.6),
        centre(
            Shape::Dot,
            1,
            0.0,
            0.14,
            1.0,
            Palette { base: [240, 138, 28], middle: [248, 160, 50], tip: [255, 179, 71] },
        ),
    ],
};

const JADE: Rig = Rig {
    palette: Palette { base: [22, 118, 92], middle: [79, 207, 163], tip: [168, 242, 216] },
    whorls: &[
        // Una rosetta: giri di squame sempre più corte verso il centro, che resta chiuso.
        Whorl { distance: 0.3, ..whorl(Shape::Scale, 8, 0.0, 0.66, 1.15) },
        Whorl { distance: 0.16, ..whorl(Shape::Scale, 6, 0.5, 0.52, 1.15) },
        Whorl { distance: 0.02, ..whorl(Shape::Scale, 3, 0.25, 0.4, 1.15) },
        centre(Shape::Dot, 1, 0.0, 0.2, 1.0, JADE_BUD),
    ],
};

const JADE_BUD: Palette = Palette { base: [40, 160, 120], middle: [79, 207, 163], tip: [140, 230, 200] };

/// Le forme, ricalcate dalla proposta approvata: base in (0, 0), punta in (0, 1).
const NOTCHED: Outline = Outline {
    start: [0.0, 0.0],
    segments: &[
        Segment::Cubic([-0.22, 0.1], [-0.6, 0.5], [-0.52, 0.8]),
        Segment::Cubic([-0.46, 1.0], [-0.16, 1.04], [0.0, 0.86]),
        Segment::Cubic([0.16, 1.04], [0.46, 1.0], [0.52, 0.8]),
        Segment::Cubic([0.6, 0.5], [0.22, 0.1], [0.0, 0.0]),
    ],
    kernel: [0.0, 0.5],
    gradient: (0.0, 1.0),
    steps: 8,
};
const ROUND: Outline = Outline {
    start: [0.0, 0.0],
    segments: &[
        Segment::Cubic([-0.72, 0.2], [-0.64, 1.05], [0.0, 1.0]),
        Segment::Cubic([0.64, 1.05], [0.72, 0.2], [0.0, 0.0]),
    ],
    kernel: [0.0, 0.5],
    gradient: (0.0, 1.0),
    steps: 10,
};

const RIBBON: Outline = Outline {
    start: [0.0, 0.0],
    segments: &[
        Segment::Cubic([-0.36, 0.02], [-0.56, 0.3], [-0.5, 0.52]),
        Segment::Cubic([-0.44, 0.76], [-0.16, 0.92], [0.0, 1.0]),
        Segment::Cubic([0.16, 0.92], [0.44, 0.76], [0.5, 0.52]),
        Segment::Cubic([0.56, 0.3], [0.36, 0.02], [0.0, 0.0]),
    ],
    kernel: [0.0, 0.5],
    gradient: (0.0, 1.0),
    steps: 7,
};

const SCALE: Outline = Outline {
    start: [0.0, 0.0],
    segments: &[
        Segment::Cubic([-0.42, 0.04], [-0.6, 0.5], [-0.42, 0.78]),
        Segment::Cubic([-0.3, 0.96], [-0.1, 0.98], [0.0, 1.05]),
        Segment::Cubic([0.1, 0.98], [0.3, 0.96], [0.42, 0.78]),
        Segment::Cubic([0.6, 0.5], [0.42, 0.04], [0.0, 0.0]),
    ],
    kernel: [0.0, 0.5],
    gradient: (0.0, 1.05),
    steps: 6,
};
const FLORET: Outline = Outline {
    start: [0.0, -0.45],
    segments: &[
        Segment::Cubic([-0.52, -0.45], [-0.56, 0.1], [-0.3, 0.42]),
        Segment::Cubic([-0.12, 0.62], [0.12, 0.62], [0.3, 0.42]),
        Segment::Cubic([0.56, 0.1], [0.52, -0.45], [0.0, -0.45]),
    ],
    kernel: [0.0, 0.05],
    gradient: (-0.45, 0.6),
    steps: 7,
};

/// Il cerchio con quattro curve: il punto di controllo sta a 0,5523 del raggio.
const ARC: f32 = 0.552_284_8;
const DOT: Outline = Outline {
    start: [0.0, -1.0],
    segments: &[
        Segment::Cubic([ARC, -1.0], [1.0, -ARC], [1.0, 0.0]),
        Segment::Cubic([1.0, ARC], [ARC, 1.0], [0.0, 1.0]),
        Segment::Cubic([-ARC, 1.0], [-1.0, ARC], [-1.0, 0.0]),
        Segment::Cubic([-1.0, -ARC], [-ARC, -1.0], [0.0, -1.0]),
    ],
    kernel: [0.0, 0.0],
    gradient: (-1.0, 1.0),
    steps: 4,
};

const FILAMENT: Outline = Outline {
    start: [-0.5, 0.0],
    segments: &[
        Segment::Line([0.5, 0.0]),
        Segment::Line([0.5, 1.0]),
        Segment::Line([-0.5, 1.0]),
        Segment::Line([-0.5, 0.0]),
    ],
    kernel: [0.0, 0.5],
    gradient: (0.0, 1.0),
    steps: 1,
};

#[cfg(test)]
mod tests;
