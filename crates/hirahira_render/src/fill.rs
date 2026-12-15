//! Il riempimento delle lettere: da contorni chiusi qualunque, con rientranze e buchi, ai
//! triangoli (ADR 0021).
//!
//! I contorni di un font non sono stellati come quelli dei petali (ADR 0010): la "o" ha un buco,
//! la "s" si piega due volte. Si fa così:
//!
//! 1. la profondità di ogni contorno dice se è pieno o un buco: un contorno dentro un numero
//!    dispari di altri è un buco (la regola pari-dispari, che per un font pulito dà lo stesso
//!    risultato della regola del font);
//! 2. i contorni pieni girano in senso antiorario e i buchi in senso orario: il pieno sta sempre a
//!    sinistra di chi percorre il contorno;
//! 3. ogni buco si unisce al contorno che lo contiene con un ponte, un segmento che non taglia
//!    nessun lato, percorso all'andata e al ritorno;
//! 4. dal poligono che ne viene si staccano uno alla volta le orecchie: tre vertici consecutivi
//!    che girano a sinistra senza altri vertici dentro.

/// Un punto, in em con y verso l'alto.
pub type Point = [f32; 2];

/// Sotto questa misura, in em al quadrato, tre punti sono in fila.
const FLAT: f32 = 1e-9;

/// Contorni orientati e i triangoli che li riempiono.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filled {
    /// I contorni, con il pieno a sinistra di chi li percorre: in senso antiorario i pieni, in senso
    /// orario i buchi.
    pub contours: Vec<Vec<Point>>,
    /// Tre indici per triangolo, nei punti di tutti i contorni presi uno dopo l'altro.
    pub triangles: Vec<u32>,
}

/// Riempie i contorni chiusi con la regola pari-dispari. I contorni con meno di tre punti non
/// chiudono niente e si tralasciano.
#[must_use]
pub fn fill(contours: &[Vec<Point>]) -> Filled {
    let contours: Vec<&Vec<Point>> = contours.iter().filter(|contour| contour.len() >= 3).collect();
    let depths: Vec<usize> = contours
        .iter()
        .map(|contour| {
            contours.iter().filter(|other| *other != contour && contains(other, contour[0])).count()
        })
        .collect();
    let oriented: Vec<Vec<Point>> = contours
        .iter()
        .zip(&depths)
        .map(|(contour, depth)| {
            // I pieni in senso antiorario (area positiva), i buchi in senso orario.
            let mut contour = (*contour).clone();
            if (area(&contour) > 0.0) != (depth % 2 == 0) {
                contour.reverse();
            }
            contour
        })
        .collect();
    let mut starts = Vec::with_capacity(oriented.len());
    let mut points = Vec::new();
    for contour in &oriented {
        starts.push(count(points.len()));
        points.extend_from_slice(contour);
    }
    let ring = |index: usize| -> Vec<u32> {
        (0..count(oriented[index].len())).map(|at| starts[index] + at).collect()
    };

    let mut triangles = Vec::new();
    for (outer, depth) in depths.iter().enumerate().filter(|(_, depth)| *depth % 2 == 0) {
        let mut holes: Vec<Vec<u32>> = (0..oriented.len())
            .filter(|hole| depths[*hole] == depth + 1 && contains(&oriented[outer], oriented[*hole][0]))
            .map(ring)
            .collect();
        // I buchi più a destra per primi: il loro ponte non attraversa quelli ancora da unire.
        holes.sort_by(|left, right| rightmost(&points, right).total_cmp(&rightmost(&points, left)));
        let mut polygon = ring(outer);
        while !holes.is_empty() {
            let hole = holes.remove(0);
            polygon = bridge(&points, &polygon, &hole, &holes);
        }
        clip(&points, polygon, &mut triangles);
    }
    Filled { contours: oriented, triangles }
}

/// L'area con segno del contorno: positiva se gira in senso antiorario.
#[must_use]
pub fn area(contour: &[Point]) -> f32 {
    let next = contour.iter().cycle().skip(1);
    contour.iter().zip(next).map(|(from, to)| from[0] * to[1] - to[0] * from[1]).sum::<f32>() / 2.0
}

/// Vero se il punto sta dentro il contorno, con la regola pari-dispari.
fn contains(contour: &[Point], [x, y]: Point) -> bool {
    let next = contour.iter().cycle().skip(1);
    contour
        .iter()
        .zip(next)
        .filter(|(from, to)| {
            (from[1] > y) != (to[1] > y)
                && x < from[0] + (y - from[1]) / (to[1] - from[1]) * (to[0] - from[0])
        })
        .count()
        % 2
        == 1
}

/// La x più a destra di un anello di indici.
fn rightmost(points: &[Point], ring: &[u32]) -> f32 {
    ring.iter().map(|index| points[*index as usize][0]).fold(f32::MIN, f32::max)
}

/// Il poligono con il buco unito da un ponte: dal suo vertice più a destra al vertice più vicino
/// del poligono che si vede senza tagliare lati e passando nel pieno. Il ponte si percorre due
/// volte, all'andata e al ritorno: `… P, M, (il buco), M, P …`.
fn bridge(points: &[Point], polygon: &[u32], hole: &[u32], others: &[Vec<u32>]) -> Vec<u32> {
    let start = (0..hole.len())
        .max_by(|left, right| points[hole[*left] as usize][0].total_cmp(&points[hole[*right] as usize][0]))
        .unwrap_or(0);
    let from = hole[start];
    let at = |index: u32| points[index as usize];
    let distance = |index: u32| {
        let ([x, y], [mx, my]) = (at(index), at(from));
        (x - mx).hypot(y - my)
    };
    // Un vertice già toccato da un ponte compare due volte: ci si attacca solo agli altri.
    let mut candidates: Vec<usize> = (0..polygon.len())
        .filter(|position| polygon.iter().filter(|index| **index == polygon[*position]).count() == 1)
        .collect();
    candidates.sort_by(|left, right| distance(polygon[*left]).total_cmp(&distance(polygon[*right])));
    let rings = || [polygon, hole].into_iter().chain(others.iter().map(Vec::as_slice));
    let visible = |position: &usize| {
        let to = polygon[*position];
        let (a, b) = (at(from), at(to));
        let crossed = rings().any(|ring| {
            let next = ring.iter().cycle().skip(1);
            ring.iter().zip(next).any(|(start, end)| crosses((a, b), (at(*start), at(*end))))
        });
        let middle = [f32::midpoint(a[0], b[0]), f32::midpoint(a[1], b[1])];
        let inside =
            |ring: &[u32]| contains(&ring.iter().map(|index| at(*index)).collect::<Vec<_>>(), middle);
        !crossed && inside(polygon) && !rings().skip(1).any(inside)
    };
    let position = candidates.iter().copied().find(visible).or(candidates.first().copied()).unwrap_or(0);
    let mut merged = Vec::with_capacity(polygon.len() + hole.len() + 2);
    merged.extend_from_slice(&polygon[..=position]);
    merged.extend(hole[start..].iter().chain(&hole[..=start]));
    merged.extend_from_slice(&polygon[position..]);
    merged
}

/// Vero se i due segmenti si tagliano in un punto interno a entrambi: due segmenti che si toccano
/// solo in un capo, come il ponte e i lati che partono dai suoi capi, non si tagliano.
fn crosses((a, b): (Point, Point), (c, d): (Point, Point)) -> bool {
    cross(a, b, c) * cross(a, b, d) < 0.0 && cross(c, d, a) * cross(c, d, b) < 0.0
}

/// Quanto gira a sinistra il cammino da `a` a `b` a `c`: il doppio dell'area con segno del
/// triangolo.
fn cross(a: Point, b: Point, c: Point) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Stacca le orecchie dal poligono in senso antiorario, finché resta un triangolo. Tre vertici in
/// fila si tolgono senza triangolo. Se un poligono rovinato non ha più orecchie, dopo un giro a
/// vuoto si stacca comunque il vertice a cui si è arrivati: si finisce sempre.
fn clip(points: &[Point], mut ring: Vec<u32>, triangles: &mut Vec<u32>) {
    let at = |index: u32| points[index as usize];
    let mut position = 0;
    let mut misses = 0;
    while ring.len() >= 3 {
        let length = ring.len();
        position %= length;
        let (a, b, c) =
            (ring[(position + length - 1) % length], ring[position], ring[(position + 1) % length]);
        let turn = cross(at(a), at(b), at(c));
        let flat = turn.abs() <= FLAT;
        let ear = || {
            turn > 0.0
                && ring
                    .iter()
                    .filter(|index| ![a, b, c].contains(index))
                    .all(|index| !inside_triangle(at(*index), (at(a), at(b), at(c))))
        };
        if flat || misses >= length || ear() {
            if turn > FLAT {
                triangles.extend([a, b, c]);
            }
            ring.remove(position);
            position = position.saturating_sub(1);
            misses = 0;
        } else {
            position += 1;
            misses += 1;
        }
    }
}

/// Vero se il punto sta nel triangolo in senso antiorario, bordo compreso.
fn inside_triangle(point: Point, (a, b, c): (Point, Point, Point)) -> bool {
    cross(a, b, point) >= 0.0 && cross(b, c, point) >= 0.0 && cross(c, a, point) >= 0.0
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
