//! Dal contorno di un petalo, fatto di curve di Bézier, ai triangoli che la GPU disegna (ADR 0010).
//!
//! Ogni forma è stellata rispetto a un punto interno, il nucleo: ogni raggio che parte dal nucleo
//! esce dal contorno una volta sola. Il contorno si spezza in tratti dritti; i vertici stanno su
//! anelli che lo rimpiccioliscono verso il nucleo, più fitti vicino al bordo, dove lo shader scurisce
//! il colore e sfuma l'orlo. Ogni vertice porta la distanza dal bordo e l'altezza nella sfumatura.

use core::ops::Range;

/// Un punto, in unità del petalo: la base in (0, 0), la punta verso (0, 1), y verso l'alto.
pub type Point = [f32; 2];

/// Un tratto del contorno, dal punto in cui finisce il precedente.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    /// Un segmento dritto fino al punto.
    Line(Point),
    /// Una curva di Bézier cubica: due punti di controllo e la fine.
    Cubic(Point, Point, Point),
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

/// Un vertice di una forma, come lo legge lo shader dei petali.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    /// La posizione, in unità del petalo.
    pub position: Point,
    /// La distanza dal bordo, in unità del petalo.
    pub edge: f32,
    /// L'altezza nella sfumatura: 0 alla base, 1 alla punta.
    pub along: f32,
}

impl Vertex {
    /// La dimensione di un vertice nel buffer della GPU.
    pub const SIZE: usize = 4 * 4;

    /// I byte da copiare nel buffer della GPU, nell'ordine dello shader.
    pub fn write(&self, out: &mut Vec<u8>) {
        for value in self.position.into_iter().chain([self.edge, self.along]) {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}

/// I triangoli di una forma.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// I vertici.
    pub vertices: Vec<Vertex>,
    /// Tre indici per triangolo.
    pub indices: Vec<u16>,
}

/// Dove stanno gli anelli di vertici, in parti della distanza dal nucleo al contorno.
const RINGS: [f32; 4] = [1.0, 0.9, 0.75, 0.5];
/// In quanti tratti si spezza un segmento dritto.
const LINE_STEPS: u8 = 2;

impl Outline {
    /// Il contorno spezzato in tratti dritti: i punti in ordine, senza ripetere il primo.
    #[must_use]
    pub fn flatten(&self) -> Vec<Point> {
        let mut points = vec![self.start];
        let mut pen = self.start;
        for segment in self.segments {
            let (steps, end) = match *segment {
                Segment::Line(end) => (LINE_STEPS, end),
                Segment::Cubic(_, _, end) => (self.steps, end),
            };
            for step in 1..=steps {
                let t = f32::from(step) / f32::from(steps);
                points.push(match *segment {
                    Segment::Line(end) => lerp(pen, end, t),
                    Segment::Cubic(first, second, end) => cubic(pen, first, second, end, t),
                });
            }
            pen = end;
        }
        points.pop();
        points
    }

    /// Il contorno come poligono, pronto da tassellare.
    #[must_use]
    pub fn polygon(&self) -> Polygon {
        Polygon { points: self.flatten(), kernel: self.kernel, gradient: self.gradient }
    }

    /// I triangoli della forma.
    #[must_use]
    pub fn tessellate(&self) -> Mesh {
        self.polygon().tessellate()
    }
}

/// Un contorno già spezzato in tratti dritti: quello di una forma, o una sagoma calcolata.
#[derive(Clone, Debug, PartialEq)]
pub struct Polygon {
    /// I punti in ordine, senza ripetere il primo.
    pub points: Vec<Point>,
    /// Il nucleo: un punto interno da cui si vede tutto il contorno.
    pub kernel: Point,
    /// L'altezza del colore della base e quella del colore della punta.
    pub gradient: (f32, f32),
}

impl Polygon {
    /// I triangoli del poligono: anelli di vertici dal contorno verso il nucleo, poi un ventaglio.
    #[must_use]
    pub fn tessellate(&self) -> Mesh {
        let outline = &self.points;
        let count = outline.len();
        let mut vertices = Vec::with_capacity(RINGS.len() * count + 1);
        for share in RINGS {
            vertices.extend(outline.iter().map(|point| lerp(self.kernel, *point, share)));
        }
        vertices.push(self.kernel);
        let (base, tip) = self.gradient;
        let vertices = vertices
            .into_iter()
            .map(|position| Vertex {
                position,
                edge: distance_to(outline, position),
                along: ((position[1] - base) / (tip - base)).clamp(0.0, 1.0),
            })
            .collect();
        let index = |ring: usize, point: usize| index(ring * count + point % count);
        let centre = index(RINGS.len(), 0);
        let mut indices = Vec::with_capacity(3 * count * (2 * RINGS.len() - 1));
        for point in 0..count {
            for ring in 0..RINGS.len() - 1 {
                let (outer, next) = (index(ring, point), index(ring, point + 1));
                let (inner, inner_next) = (index(ring + 1, point), index(ring + 1, point + 1));
                indices.extend([outer, next, inner, inner, next, inner_next]);
            }
            indices.extend([index(RINGS.len() - 1, point), index(RINGS.len() - 1, point + 1), centre]);
        }
        Mesh { vertices, indices }
    }
}

/// Le forme di tutti i fiori e di tutte le sagome in un solo buffer: gli indici di ogni forma contano già i vertici
/// delle forme prima, perché WebGL 2 non sa spostare l'inizio dei vertici.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    /// I vertici di tutte le forme.
    pub vertices: Vec<Vertex>,
    /// Gli indici di tutte le forme.
    pub indices: Vec<u16>,
    /// Gli indici di ogni forma, nell'ordine in cui sono arrivate.
    pub ranges: Vec<Range<u32>>,
}

impl Library {
    /// Mette le forme già tassellate una dopo l'altra.
    #[must_use]
    pub fn new(meshes: impl IntoIterator<Item = Mesh>) -> Self {
        let mut library = Self::default();
        for mesh in meshes {
            let offset = index(library.vertices.len());
            let start = count(library.indices.len());
            library.indices.extend(mesh.indices.iter().map(|index| index + offset));
            library.vertices.extend(mesh.vertices);
            library.ranges.push(start..count(library.indices.len()));
        }
        library
    }
}

fn index(value: usize) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn lerp(from: Point, to: Point, t: f32) -> Point {
    [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]
}

fn cubic(start: Point, first: Point, second: Point, end: Point, t: f32) -> Point {
    let (a, b, c) = (lerp(start, first, t), lerp(first, second, t), lerp(second, end, t));
    lerp(lerp(a, b, t), lerp(b, c, t), t)
}

/// La distanza del punto dal contorno chiuso.
fn distance_to(outline: &[Point], point: Point) -> f32 {
    let next = outline.iter().cycle().skip(1);
    outline.iter().zip(next).map(|(from, to)| segment_distance(*from, *to, point)).fold(f32::MAX, f32::min)
}

fn segment_distance(from: Point, to: Point, point: Point) -> f32 {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        (((point[0] - from[0]) * dx + (point[1] - from[1]) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = lerp(from, to, t);
    (point[0] - closest[0]).hypot(point[1] - closest[1])
}

#[cfg(test)]
mod tests;
