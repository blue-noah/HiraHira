//! I segni a mano della cornice: cifre, cordini, nodo e divisore (ADR 0016).
//!
//! Sono tratti di pennello con la stessa pipeline e la stessa texture a pennellate dei petali (ADR
//! 0010): due forme tassellate all'avvio, una goccia che si assottiglia e un tratto di cordino,
//! messe sullo schermo da un punto a un altro con lo spessore voluto.

use crate::frame::Petal;
use crate::layout::Layout;
use crate::tessellate::{Outline, Polygon, Segment, polygon};

/// La forma di un tratto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stroke {
    /// Il tratto del pennello: attacco tondo e pieno, corpo un po' più sottile, uscita affilata.
    Brush,
    /// Un pezzo di cordino: largo uguale, con le estremità tonde, perché i pezzi si saldino.
    Cord,
}

impl Stroke {
    /// Tutte le forme, nell'ordine dei loro triangoli nel buffer della GPU.
    pub const ALL: [Self; 2] = [Self::Brush, Self::Cord];

    /// La posizione della forma in [`Stroke::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Il contorno della forma, pronto da tassellare: largo 1 nel punto più largo, lungo 1 dalla
    /// partenza in (0, 0) all'arrivo in (0, 1).
    #[must_use]
    pub fn polygon(self) -> Polygon {
        match self {
            Self::Brush => polygon(&BRUSH),
            Self::Cord => polygon(&CORD),
        }
    }
}

/// Un tratto sullo schermo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// La forma.
    pub stroke: Stroke,
    /// Da dove parte, in pixel.
    pub from: [f32; 2],
    /// Dove arriva, in pixel.
    pub to: [f32; 2],
    /// Lo spessore nel punto più largo, in pixel.
    pub width: f32,
    /// Il colore dell'attacco e del bordo, in sRGB da 0 a 1.
    pub dark: [f32; 3],
    /// Il colore del corpo.
    pub body: [f32; 3],
    /// L'opacità.
    pub opacity: f32,
    /// Quanto si vedono le pennellate, da 0 a 1.
    pub grain: f32,
    /// Quanto si scurisce il bordo, da 0 a 1.
    pub rim: f32,
    /// Il seme delle pennellate.
    pub seed: f32,
}

impl Mark {
    /// Il petalo da disegnare. Le unità del fiore sono pixel con l'origine nell'angolo in alto a
    /// sinistra della finestra e y verso l'alto: tutto il tratto sta in basso a destra
    /// dell'origine, dove lo shader dei petali non aggiunge né luce né riflesso.
    #[must_use]
    pub fn petal(&self, layout: &Layout) -> Petal {
        let window = layout.window;
        let along = [self.to[0] - self.from[0], self.from[1] - self.to[1]];
        let length = along[0].hypot(along[1]).max(f32::EPSILON);
        let across = [along[1] / length * self.width, -along[0] / length * self.width];
        let colour = |rgb: [f32; 3], extra: f32| [rgb[0], rgb[1], rgb[2], extra];
        Petal {
            x_axis: across,
            y_axis: along,
            origin: [self.from[0], -self.from[1]],
            centre: [-1.0, 1.0],
            radius: [2.0 / window.width, 2.0 / window.height],
            base: colour(self.dark, self.opacity),
            middle: colour(self.body, self.grain),
            tip: colour(self.body, self.rim),
            light: [0.0; 3],
            brush: [self.seed, 0.5 * self.seed],
            shine: NO_SHINE,
        }
    }
}

/// Dove sta la banda del riflesso: lontana da ogni tratto.
const NO_SHINE: f32 = -10.0;

/// La goccia del pennello: l'attacco tondo, il corpo appena più stretto, l'uscita che si affila
/// nell'ultimo terzo senza diventare un ago, un po' storta come la mano.
const BRUSH: Outline = Outline {
    start: [0.0, 0.0],
    segments: &[
        Segment::Cubic([0.3, 0.0], [0.5, 0.04], [0.5, 0.12]),
        Segment::Cubic([0.5, 0.24], [0.42, 0.34], [0.42, 0.5]),
        Segment::Cubic([0.42, 0.7], [0.3, 0.88], [0.1, 1.0]),
        Segment::Line([-0.12, 0.97]),
        Segment::Cubic([-0.3, 0.86], [-0.4, 0.7], [-0.41, 0.5]),
        Segment::Cubic([-0.42, 0.34], [-0.5, 0.24], [-0.5, 0.12]),
        Segment::Cubic([-0.5, 0.04], [-0.3, 0.0], [0.0, 0.0]),
    ],
    kernel: [0.0, 0.4],
    gradient: (0.0, 1.0),
    steps: 8,
};

/// Il pezzo di cordino: una capsula larga 1, con le estremità tonde nel primo e nell'ultimo
/// quarto.
const CORD: Outline = Outline {
    start: [-0.5, 0.25],
    segments: &[
        Segment::Cubic([-0.5, 0.11], [-0.28, 0.0], [0.0, 0.0]),
        Segment::Cubic([0.28, 0.0], [0.5, 0.11], [0.5, 0.25]),
        Segment::Line([0.5, 0.75]),
        Segment::Cubic([0.5, 0.89], [0.28, 1.0], [0.0, 1.0]),
        Segment::Cubic([-0.28, 1.0], [-0.5, 0.89], [-0.5, 0.75]),
    ],
    kernel: [0.0, 0.5],
    gradient: (0.0, 1.0),
    steps: 6,
};

/// Un cordino lungo una curva: pezzi che si sovrappongono a metà delle estremità tonde, così il
/// filo resta continuo. `curve` va da 0 a 1; `pieces` è quanti pezzi.
pub fn cord(curve: impl Fn(f32) -> [f32; 2], pieces: u16, width: f32, colour: [f32; 3]) -> Vec<Mark> {
    let pieces = pieces.max(1);
    let points: Vec<[f32; 2]> = (0..=pieces).map(|step| curve(f32::from(step) / f32::from(pieces))).collect();
    points
        .windows(2)
        .map(|pair| {
            // Le estremità tonde occupano un quarto per parte: il pezzo è lungo il doppio del passo.
            let [from, to] = [pair[0], pair[1]];
            let half = [(to[0] - from[0]) / 2.0, (to[1] - from[1]) / 2.0];
            Mark {
                stroke: Stroke::Cord,
                from: [from[0] - half[0], from[1] - half[1]],
                to: [to[0] + half[0], to[1] + half[1]],
                width,
                dark: colour,
                body: colour,
                opacity: 1.0,
                grain: CORD_GRAIN,
                rim: 0.0,
                seed: 0.0,
            }
        })
        .collect()
}

/// Quanto si vede la trama del cordino.
const CORD_GRAIN: f32 = 0.35;

/// Il punto di una curva di Bézier quadratica.
#[must_use]
pub fn quadratic(start: [f32; 2], control: [f32; 2], end: [f32; 2], t: f32) -> [f32; 2] {
    let u = 1.0 - t;
    let mix = |axis: usize| u * u * start[axis] + 2.0 * u * t * control[axis] + t * t * end[axis];
    [mix(0), mix(1)]
}

#[cfg(test)]
mod tests;
