//! Il testo del gioco: lettere di EB Garamond, vettoriali come i fiori (ADR 0021).
//!
//! Il font non si legge mai nel gioco: `scripts/glyphs.py` ne ha copiato in [`crate::font`] i
//! contorni dell'ASCII stampabile, come punti TrueType, e la crenatura. All'avvio ogni contorno si
//! spezza in tratti dritti e si riempie di triangoli ([`crate::fill`]). Attorno a ogni contorno c'è
//! una frangia: i suoi vertici interni si spostano di mezzo pixel verso il pieno e quelli esterni di
//! mezzo pixel verso fuori, e la copertura sfuma dall'uno all'altro. Così l'orlo resta morbido e
//! nitido a ogni misura, senza campionamento multiplo e senza texture.

use core::ops::Range;

use crate::fill::{self, Point};
use crate::font::{GLYPHS, KERNING, UNITS_PER_EM};

/// Un punto di un contorno TrueType, in unità del font con y verso l'alto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    /// Sulla curva.
    On(i16, i16),
    /// Il controllo di una curva quadratica. Tra due controlli di fila c'è un punto sulla curva a
    /// metà strada.
    Off(i16, i16),
}

impl Node {
    fn point(self) -> Point {
        let (Self::On(x, y) | Self::Off(x, y)) = self;
        [f32::from(x) / UNITS_PER_EM, f32::from(y) / UNITS_PER_EM]
    }
}

/// Una lettera del font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    /// Il carattere.
    pub code: char,
    /// Di quanto avanza la penna dopo la lettera, in unità del font.
    pub advance: u16,
    /// I contorni chiusi.
    pub contours: &'static [&'static [Node]],
}

/// Quanto può scostarsi da una curva il tratto dritto che la sostituisce, in em: un decimo di
/// pixel con un em di 100 pixel.
const TOLERANCE: f32 = 0.001;
/// Il massimo dei tratti in cui si spezza una curva.
const MOST_STEPS: f32 = 16.0;
/// Quanto può allungarsi lo spostamento di un vertice della frangia in un angolo acuto, in pixel
/// per ogni mezzo pixel: oltre, l'angolo diventerebbe una spina.
const MITER_LIMIT: f32 = 2.5;

/// Il glifo del carattere, se il font lo conosce.
#[must_use]
pub fn glyph(code: char) -> Option<usize> {
    GLYPHS.binary_search_by_key(&code, |glyph| glyph.code).ok()
}

/// Un vertice di una lettera, come lo legge lo shader del testo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphVertex {
    /// La posizione sul contorno, in em dall'origine della lettera, y verso l'alto.
    pub position: Point,
    /// La direzione verso fuori dal pieno, lunga tanto che uno spostamento di un pixel la segua
    /// tenendo i due lati dell'angolo a un pixel di distanza.
    pub outward: Point,
    /// La copertura: 1 sul lato interno della frangia, che si sposta di mezzo pixel verso il pieno;
    /// 0 sul lato esterno, che si sposta di mezzo pixel verso fuori.
    pub coverage: f32,
}

impl GlyphVertex {
    /// La dimensione di un vertice nel buffer della GPU.
    pub const SIZE: usize = 5 * 4;

    /// I byte da copiare nel buffer della GPU, nell'ordine dello shader.
    pub fn write(&self, out: &mut Vec<u8>) {
        for value in self.position.into_iter().chain(self.outward).chain([self.coverage]) {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}

/// I triangoli di tutte le lettere in un solo buffer: gli indici di ogni lettera contano già i
/// vertici di quelle prima, così ogni lettera si disegna senza spostare l'inizio dei vertici.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Letters {
    /// I vertici di tutte le lettere.
    pub vertices: Vec<GlyphVertex>,
    /// Gli indici di tutte le lettere.
    pub indices: Vec<u32>,
    /// Gli indici di ogni lettera, nell'ordine dei glifi del font: vuoti per lo spazio.
    pub ranges: Vec<Range<u32>>,
}

impl Letters {
    /// Tassella tutte le lettere del font.
    #[must_use]
    pub fn new() -> Self {
        let mut letters = Self::default();
        for glyph in &GLYPHS {
            let (vertices, indices) = mesh(glyph);
            let offset = count(letters.vertices.len());
            let start = count(letters.indices.len());
            letters.indices.extend(indices.iter().map(|index| index + offset));
            letters.vertices.extend(vertices);
            letters.ranges.push(start..count(letters.indices.len()));
        }
        letters
    }
}

/// I vertici e i triangoli di una lettera: il pieno e la frangia attorno a ogni contorno.
#[must_use]
pub fn mesh(glyph: &Glyph) -> (Vec<GlyphVertex>, Vec<u32>) {
    let contours: Vec<Vec<Point>> = glyph.contours.iter().map(|contour| outline(contour)).collect();
    let filled = fill::fill(&contours);
    let total = count(filled.contours.iter().map(Vec::len).sum());
    let mut inner = Vec::new();
    let mut outer = Vec::new();
    let mut fringe = Vec::new();
    for contour in &filled.contours {
        let first = count(inner.len());
        let length = count(contour.len());
        for (at, point) in contour.iter().enumerate() {
            let before = contour[(at + contour.len() - 1) % contour.len()];
            let after = contour[(at + 1) % contour.len()];
            let outward = miter(before, *point, after);
            inner.push(GlyphVertex { position: *point, outward, coverage: 1.0 });
            outer.push(GlyphVertex { position: *point, outward, coverage: 0.0 });
        }
        for at in 0..length {
            let (here, next) = (first + at, first + (at + 1) % length);
            fringe.extend([here, here + total, next + total, here, next + total, next]);
        }
    }
    inner.extend(outer);
    let mut indices = filled.triangles;
    indices.extend(fringe);
    (inner, indices)
}

/// La direzione in cui spostare il vertice `point` per allontanare di uno i due lati che vi si
/// incontrano, verso destra di chi percorre il contorno, cioè fuori dal pieno.
fn miter(before: Point, point: Point, after: Point) -> Point {
    let normal = |from: Point, to: Point| {
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let length = dx.hypot(dy).max(f32::EPSILON);
        [dy / length, -dx / length]
    };
    let (first, second) = (normal(before, point), normal(point, after));
    let sum = [first[0] + second[0], first[1] + second[1]];
    // Lungo la bisettrice, quanto basta perché ognuno dei due lati si sposti di uno.
    let along = 1.0 + first[0] * second[0] + first[1] * second[1];
    let miter = if along > 1e-3 { [sum[0] / along, sum[1] / along] } else { first };
    let length = miter[0].hypot(miter[1]);
    let shorten = (MITER_LIMIT / length).min(1.0);
    [miter[0] * shorten, miter[1] * shorten]
}

/// Un contorno TrueType spezzato in tratti dritti, in em: i punti in ordine, senza ripetere il
/// primo e senza punti doppi.
#[must_use]
pub fn outline(contour: &[Node]) -> Vec<Point> {
    if contour.is_empty() {
        return Vec::new();
    }
    let nodes: Vec<(bool, Point)> =
        contour.iter().map(|node| (matches!(node, Node::On(..)), node.point())).collect();
    // Si parte da un punto sulla curva; se non ce ne sono, da metà dei primi due controlli.
    let nodes: Vec<(bool, Point)> = if let Some(start) = nodes.iter().position(|(on, _)| *on) {
        nodes[start..].iter().chain(&nodes[..start]).copied().collect()
    } else {
        let second = 1 % nodes.len();
        let middle = midpoint(nodes[0].1, nodes[second].1);
        [(true, middle)].iter().chain(&nodes[second..]).chain(&nodes[..second]).copied().collect()
    };
    let mut points = vec![nodes[0].1];
    let mut control: Option<Point> = None;
    for (on, point) in nodes.iter().skip(1).chain([&nodes[0]]).copied() {
        let pen = points[points.len() - 1];
        match (on, control) {
            (true, None) => points.push(point),
            (false, None) => control = Some(point),
            (true, Some(handle)) => {
                quadratic(&mut points, pen, handle, point);
                control = None;
            }
            (false, Some(handle)) => {
                quadratic(&mut points, pen, handle, midpoint(handle, point));
                control = Some(point);
            }
        }
    }
    // L'ultimo punto è quello di chiusura, uguale al primo; il contorno poteva anche ripeterlo.
    points.pop();
    points.dedup();
    while points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    points
}

/// Aggiunge i punti della curva quadratica da `start` (già presente) a `end`: tanti tratti quanti
/// servono a restare entro [`TOLERANCE`].
fn quadratic(points: &mut Vec<Point>, start: Point, control: Point, end: Point) {
    let bend = (start[0] - 2.0 * control[0] + end[0]).hypot(start[1] - 2.0 * control[1] + end[1]);
    let steps = (bend / (8.0 * TOLERANCE)).sqrt().ceil().clamp(1.0, MOST_STEPS);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "tra 1 e 16")]
    let steps = steps as u8;
    for step in 1..=steps {
        let t = f32::from(step) / f32::from(steps);
        let u = 1.0 - t;
        let along = |axis: usize| u * u * start[axis] + 2.0 * u * t * control[axis] + t * t * end[axis];
        points.push([along(0), along(1)]);
    }
}

fn midpoint(from: Point, to: Point) -> Point {
    [f32::midpoint(from[0], to[0]), f32::midpoint(from[1], to[1])]
}

/// Una riga di testo: per ogni carattere che si disegna, il glifo e dove comincia, in em
/// dall'inizio della riga; e la larghezza.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// Il glifo di ogni lettera con un contorno, e la sua x in em.
    pub letters: Vec<(usize, f32)>,
    /// Dall'inizio della prima lettera alla fine dell'ultima, in em.
    pub width: f32,
}

impl Line {
    /// Mette in fila le lettere di `text`, con la crenatura del font e `tracking` em in più tra
    /// due lettere. I caratteri che il font non conosce si saltano.
    #[must_use]
    pub fn new(text: &str, tracking: f32) -> Self {
        let codes: Vec<char> = text.chars().filter(|code| glyph(*code).is_some()).collect();
        let mut line = Self::default();
        let mut pen = 0.0;
        for (at, code) in codes.iter().enumerate() {
            let index = glyph(*code).unwrap_or(0);
            let shape = &GLYPHS[index];
            if !shape.contours.is_empty() {
                line.letters.push((index, pen));
            }
            pen += f32::from(shape.advance) / UNITS_PER_EM;
            line.width = pen;
            if let Some(next) = codes.get(at + 1) {
                pen += kerning(*code, *next) + tracking;
            }
        }
        line
    }
}

/// Di quanto si accorcia l'avanzamento di `first` davanti a `second`, in em.
fn kerning(first: char, second: char) -> f32 {
    KERNING
        .binary_search_by(|(left, right, _)| (*left, *right).cmp(&(first, second)))
        .map_or(0.0, |at| f32::from(KERNING[at].2) / UNITS_PER_EM)
}

/// Una lettera sullo schermo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letter {
    /// Il glifo, nell'ordine del font.
    pub glyph: usize,
    /// L'origine della lettera sulla linea di base, in pixel.
    pub origin: [f32; 2],
    /// Quanti pixel è alto un em.
    pub size: f32,
    /// Il colore dell'inchiostro, in sRGB da 0 a 1.
    pub colour: [f32; 3],
    /// L'opacità.
    pub opacity: f32,
}

/// Dove sta la riga rispetto al punto dato.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// Comincia lì.
    Start,
    /// È centrata lì.
    Centre,
}

/// Come si scrive una riga: quanti pixel è alto un em, quanto spazio in più tra le lettere in em,
/// il colore e l'opacità.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    /// Quanti pixel è alto un em.
    pub size: f32,
    /// Lo spazio in più tra due lettere, in em.
    pub tracking: f32,
    /// Il colore, in sRGB da 0 a 1.
    pub colour: [f32; 3],
    /// L'opacità.
    pub opacity: f32,
}

/// Le lettere di `text` con la linea di base all'altezza `y` pixel, allineate a `x` come dice
/// `align`.
#[must_use]
pub fn write(text: &str, [x, y]: [f32; 2], align: Align, ink: Ink) -> Vec<Letter> {
    let line = Line::new(text, ink.tracking);
    let left = match align {
        Align::Start => x,
        Align::Centre => x - line.width * ink.size / 2.0,
    };
    line.letters
        .iter()
        .map(|(glyph, at)| Letter {
            glyph: *glyph,
            origin: [left + at * ink.size, y],
            size: ink.size,
            colour: ink.colour,
            opacity: ink.opacity,
        })
        .collect()
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
