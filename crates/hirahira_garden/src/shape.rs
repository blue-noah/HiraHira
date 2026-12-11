//! Le forme dei petali e delle parti del centro: contorni chiusi di curve di Bézier (ADR 0010).
//!
//! Ogni forma è stellata rispetto a un punto interno, il nucleo: ogni raggio che parte dal nucleo
//! esce dal contorno una volta sola. Così il renderer la tassella con anelli verso il nucleo. Le
//! forme dei petali hanno la base in (0, 0) e la punta verso (0, 1); quelle centrate stanno in un
//! cerchio di raggio 1 attorno all'origine.

/// Un punto, in unità del petalo: y verso l'alto.
pub type Point = [f32; 2];

/// Un tratto del contorno, dal punto in cui finisce il precedente.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    /// Un segmento dritto fino al punto.
    Line(Point),
    /// Una curva di Bézier cubica: due punti di controllo e la fine.
    Cubic(Point, Point, Point),
}

impl Segment {
    /// Il punto in cui finisce il tratto.
    #[must_use]
    pub const fn end(self) -> Point {
        match self {
            Self::Line(end) | Self::Cubic(_, _, end) => end,
        }
    }
}

/// Il contorno chiuso di una forma: torna al punto di partenza.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    /// Il punto di partenza.
    pub start: Point,
    /// I tratti, nell'ordine.
    pub segments: &'static [Segment],
    /// Il nucleo: un punto interno da cui si vede tutto il contorno.
    pub kernel: Point,
    /// L'altezza del colore della base e quella del colore della punta.
    pub gradient: (f32, f32),
    /// In quanti tratti dritti si spezza ogni curva.
    pub steps: u8,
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
    /// Una foglia: appuntita alla base e in punta, larga a metà.
    Leaf,
    /// Una stellina a quattro punte, centrata, di raggio 1.
    Star,
    /// Un petalo a ventaglio: stretto alla base, largo e tondo in punta.
    Fan,
    /// Un petalo largo con l'orlo ondulato in tre lobi: peonia, foglie del cavolo.
    Ruffle,
    /// Un petalo largo con tre denti in punta: il cosmo.
    Toothed,
    /// Una campana vista di fianco, attaccata alla base, con la bocca svasata e cinque punte.
    Bell,
    /// Un'urna vista di fianco: pancia tonda e bocca stretta con un orlo minuto.
    Urn,
    /// Un petalo ovale che finisce a punta: loto, iris, narciso.
    Pointed,
    /// Un fiorellino a quattro lobi tondi, centrato: l'ortensia.
    Quatrefoil,
    /// Un fiorellino increspato a sei lobi, centrato: la lagerstroemia.
    Crinkle,
}

impl Shape {
    /// Tutte le forme, nell'ordine dei loro triangoli nel buffer della GPU.
    pub const ALL: [Self; 17] = [
        Self::Notched,
        Self::Round,
        Self::Ribbon,
        Self::Scale,
        Self::Floret,
        Self::Dot,
        Self::Filament,
        Self::Leaf,
        Self::Star,
        Self::Fan,
        Self::Ruffle,
        Self::Toothed,
        Self::Bell,
        Self::Urn,
        Self::Pointed,
        Self::Quatrefoil,
        Self::Crinkle,
    ];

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
            Self::Leaf => &LEAF,
            Self::Star => &STAR,
            Self::Fan => &FAN,
            Self::Ruffle => &RUFFLE,
            Self::Toothed => &TOOTHED,
            Self::Bell => &BELL,
            Self::Urn => &URN,
            Self::Pointed => &POINTED,
            Self::Quatrefoil => &QUATREFOIL,
            Self::Crinkle => &CRINKLE,
        }
    }
}

/// Un petalo dalla base in (0, 0) alla punta in (0, 1), con il nucleo a metà.
const fn petal(segments: &'static [Segment], steps: u8) -> Outline {
    Outline { start: [0.0, 0.0], segments, kernel: [0.0, 0.5], gradient: (0.0, 1.0), steps }
}

/// Una forma centrata nell'origine, di raggio 1.
const fn centred(start: Point, segments: &'static [Segment], steps: u8) -> Outline {
    Outline { start, segments, kernel: [0.0, 0.0], gradient: (-1.0, 1.0), steps }
}

const NOTCHED: Outline = petal(
    &[
        Segment::Cubic([-0.22, 0.1], [-0.6, 0.5], [-0.52, 0.8]),
        Segment::Cubic([-0.46, 1.0], [-0.16, 1.04], [0.0, 0.86]),
        Segment::Cubic([0.16, 1.04], [0.46, 1.0], [0.52, 0.8]),
        Segment::Cubic([0.6, 0.5], [0.22, 0.1], [0.0, 0.0]),
    ],
    8,
);

const ROUND: Outline = petal(
    &[
        Segment::Cubic([-0.72, 0.2], [-0.64, 1.05], [0.0, 1.0]),
        Segment::Cubic([0.64, 1.05], [0.72, 0.2], [0.0, 0.0]),
    ],
    10,
);

const RIBBON: Outline = petal(
    &[
        Segment::Cubic([-0.36, 0.02], [-0.56, 0.3], [-0.5, 0.52]),
        Segment::Cubic([-0.44, 0.76], [-0.16, 0.92], [0.0, 1.0]),
        Segment::Cubic([0.16, 0.92], [0.44, 0.76], [0.5, 0.52]),
        Segment::Cubic([0.56, 0.3], [0.36, 0.02], [0.0, 0.0]),
    ],
    7,
);

const SCALE: Outline = Outline {
    gradient: (0.0, 1.05),
    ..petal(
        &[
            Segment::Cubic([-0.42, 0.04], [-0.6, 0.5], [-0.42, 0.78]),
            Segment::Cubic([-0.3, 0.96], [-0.1, 0.98], [0.0, 1.05]),
            Segment::Cubic([0.1, 0.98], [0.3, 0.96], [0.42, 0.78]),
            Segment::Cubic([0.6, 0.5], [0.42, 0.04], [0.0, 0.0]),
        ],
        6,
    )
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
const DOT: Outline = centred(
    [0.0, -1.0],
    &[
        Segment::Cubic([ARC, -1.0], [1.0, -ARC], [1.0, 0.0]),
        Segment::Cubic([1.0, ARC], [ARC, 1.0], [0.0, 1.0]),
        Segment::Cubic([-ARC, 1.0], [-1.0, ARC], [-1.0, 0.0]),
        Segment::Cubic([-1.0, -ARC], [-ARC, -1.0], [0.0, -1.0]),
    ],
    4,
);

const FILAMENT: Outline = Outline {
    start: [-0.5, 0.0],
    segments: &[
        Segment::Line([0.5, 0.0]),
        Segment::Line([0.5, 1.0]),
        Segment::Line([-0.5, 1.0]),
        Segment::Line([-0.5, 0.0]),
    ],
    ..petal(&[], 1)
};

const LEAF: Outline = petal(
    &[
        Segment::Cubic([-0.3, 0.15], [-0.42, 0.55], [0.0, 1.0]),
        Segment::Cubic([0.42, 0.55], [0.3, 0.15], [0.0, 0.0]),
    ],
    7,
);

/// La stellina: quattro punte unite da curve che passano vicino al centro.
const STAR: Outline = centred(
    [0.0, 1.0],
    &[
        Segment::Cubic([0.08, 0.2], [0.2, 0.08], [1.0, 0.0]),
        Segment::Cubic([0.2, -0.08], [0.08, -0.2], [0.0, -1.0]),
        Segment::Cubic([-0.08, -0.2], [-0.2, -0.08], [-1.0, 0.0]),
        Segment::Cubic([-0.2, 0.08], [-0.08, 0.2], [0.0, 1.0]),
    ],
    6,
);

const FAN: Outline = petal(
    &[
        Segment::Cubic([-0.18, 0.1], [-0.62, 0.55], [-0.5, 0.85]),
        Segment::Cubic([-0.4, 1.02], [0.4, 1.02], [0.5, 0.85]),
        Segment::Cubic([0.62, 0.55], [0.18, 0.1], [0.0, 0.0]),
    ],
    8,
);

const RUFFLE: Outline = petal(
    &[
        Segment::Cubic([-0.3, 0.08], [-0.62, 0.45], [-0.52, 0.78]),
        Segment::Cubic([-0.5, 0.98], [-0.26, 1.04], [-0.18, 0.9]),
        Segment::Cubic([-0.12, 1.06], [0.12, 1.06], [0.18, 0.9]),
        Segment::Cubic([0.26, 1.04], [0.5, 0.98], [0.52, 0.78]),
        Segment::Cubic([0.62, 0.45], [0.3, 0.08], [0.0, 0.0]),
    ],
    6,
);

const TOOTHED: Outline = Outline {
    kernel: [0.0, 0.45],
    ..petal(
        &[
            Segment::Cubic([-0.15, 0.1], [-0.55, 0.55], [-0.46, 0.88]),
            Segment::Line([-0.3, 0.98]),
            Segment::Line([-0.16, 0.9]),
            Segment::Line([0.0, 1.0]),
            Segment::Line([0.16, 0.9]),
            Segment::Line([0.3, 0.98]),
            Segment::Line([0.46, 0.88]),
            Segment::Cubic([0.55, 0.55], [0.15, 0.1], [0.0, 0.0]),
        ],
        7,
    )
};

const BELL: Outline = petal(
    &[
        Segment::Cubic([-0.2, 0.0], [-0.5, 0.2], [-0.48, 0.55]),
        Segment::Cubic([-0.47, 0.75], [-0.54, 0.88], [-0.62, 0.98]),
        Segment::Line([-0.4, 0.92]),
        Segment::Line([-0.2, 1.02]),
        Segment::Line([0.0, 0.94]),
        Segment::Line([0.2, 1.02]),
        Segment::Line([0.4, 0.92]),
        Segment::Line([0.62, 0.98]),
        Segment::Cubic([0.54, 0.88], [0.47, 0.75], [0.48, 0.55]),
        Segment::Cubic([0.5, 0.2], [0.2, 0.0], [0.0, 0.0]),
    ],
    6,
);

const URN: Outline = Outline {
    kernel: [0.0, 0.55],
    ..petal(
        &[
            Segment::Cubic([-0.25, 0.0], [-0.56, 0.25], [-0.5, 0.6]),
            Segment::Cubic([-0.46, 0.8], [-0.3, 0.88], [-0.22, 0.92]),
            Segment::Line([-0.25, 1.0]),
            Segment::Line([-0.1, 0.96]),
            Segment::Line([0.0, 1.02]),
            Segment::Line([0.1, 0.96]),
            Segment::Line([0.25, 1.0]),
            Segment::Line([0.22, 0.92]),
            Segment::Cubic([0.3, 0.88], [0.46, 0.8], [0.5, 0.6]),
            Segment::Cubic([0.56, 0.25], [0.25, 0.0], [0.0, 0.0]),
        ],
        6,
    )
};

const POINTED: Outline = petal(
    &[
        Segment::Cubic([-0.36, 0.06], [-0.62, 0.48], [-0.42, 0.76]),
        Segment::Cubic([-0.3, 0.9], [-0.1, 0.97], [0.0, 1.0]),
        Segment::Cubic([0.1, 0.97], [0.3, 0.9], [0.42, 0.76]),
        Segment::Cubic([0.62, 0.48], [0.36, 0.06], [0.0, 0.0]),
    ],
    7,
);

const QUATREFOIL: Outline = centred(
    [0.36, 0.36],
    &[
        Segment::Cubic([1.2, 1.0], [1.2, -1.0], [0.36, -0.36]),
        Segment::Cubic([1.0, -1.2], [-1.0, -1.2], [-0.36, -0.36]),
        Segment::Cubic([-1.2, -1.0], [-1.2, 1.0], [-0.36, 0.36]),
        Segment::Cubic([-1.0, 1.2], [1.0, 1.2], [0.36, 0.36]),
    ],
    7,
);

const CRINKLE: Outline = centred(
    [-0.36, 0.624],
    &[
        Segment::Cubic([-0.325, 1.134], [0.325, 1.134], [0.36, 0.624]),
        Segment::Cubic([0.82, 0.849], [1.145, 0.285], [0.72, 0.0]),
        Segment::Cubic([1.145, -0.285], [0.82, -0.849], [0.36, -0.624]),
        Segment::Cubic([0.325, -1.134], [-0.325, -1.134], [-0.36, -0.624]),
        Segment::Cubic([-0.82, -0.849], [-1.145, -0.285], [-0.72, 0.0]),
        Segment::Cubic([-1.145, 0.285], [-0.82, 0.849], [-0.36, 0.624]),
    ],
    5,
);

#[cfg(test)]
mod tests {
    use super::*;

    /// Il contorno spezzato grossolanamente: le fini dei tratti e i punti a metà delle curve.
    fn samples(outline: &Outline) -> Vec<Point> {
        let mut points = Vec::new();
        let mut pen = outline.start;
        for segment in outline.segments {
            if let Segment::Cubic(first, second, end) = *segment {
                for step in 1..8_u8 {
                    let t = f32::from(step) / 8.0;
                    let u = 1.0 - t;
                    let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    let point = |axis: usize| {
                        weights[0] * pen[axis]
                            + weights[1] * first[axis]
                            + weights[2] * second[axis]
                            + weights[3] * end[axis]
                    };
                    points.push([point(0), point(1)]);
                }
            }
            points.push(segment.end());
            pen = segment.end();
        }
        points
    }

    #[test]
    fn every_outline_closes_where_it_starts_and_is_seen_whole_from_its_kernel() {
        for (index, shape) in Shape::ALL.iter().enumerate() {
            assert_eq!(shape.index(), index);
            let outline = shape.outline();
            assert_eq!(
                outline.segments.last().map(|segment| segment.end()),
                Some(outline.start),
                "{shape:?}"
            );
            let points = samples(outline);
            let kernel = outline.kernel;
            let turns: Vec<f32> = points
                .iter()
                .zip(points.iter().cycle().skip(1))
                .map(|(a, b)| {
                    (a[0] - kernel[0]) * (b[1] - kernel[1]) - (a[1] - kernel[1]) * (b[0] - kernel[0])
                })
                .collect();
            let positive = turns.iter().filter(|turn| **turn > 0.0).count();
            let negative = turns.iter().filter(|turn| **turn < 0.0).count();
            assert!(positive == 0 || negative == 0, "{shape:?}: il contorno gira sempre nello stesso verso");
            assert_eq!(positive + negative, turns.len(), "{shape:?}: nessun tratto punta al nucleo");
        }
    }

    #[test]
    fn petal_outlines_start_at_the_base_and_centred_ones_around_the_origin() {
        let petal = petal(&[], 3);
        assert_eq!(
            (petal.start, petal.kernel, petal.gradient, petal.steps),
            ([0.0, 0.0], [0.0, 0.5], (0.0, 1.0), 3)
        );
        let centred = centred([1.0, 0.0], &[], 2);
        assert_eq!((centred.start, centred.kernel, centred.gradient), ([1.0, 0.0], [0.0, 0.0], (-1.0, 1.0)));
    }

    #[test]
    fn petals_grow_from_their_base_and_centred_shapes_sit_on_the_origin() {
        for shape in Shape::ALL {
            let outline = shape.outline();
            let centred = outline.kernel == [0.0, 0.0];
            let reach = samples(outline).iter().map(|point| point[0].hypot(point[1])).fold(0.0, f32::max);
            assert!(reach <= 1.2, "{shape:?} sta nel suo cerchio: {reach}");
            if !centred && shape != Shape::Floret {
                assert!(outline.start[1] <= 0.0 && outline.gradient.0 <= 0.0, "{shape:?} parte dalla base");
            }
        }
    }
}
