//! The frost in the three ice tones: a closed bud under ice, which must read at a glance in a cell
//! of 40 pixels and three colours.
//!
//! The lightness of the master alone is not enough: the outlines between the petals fade into the
//! brush strokes, and what comes out is blotches. So the lines and the petals come from the rig
//! itself, whose outlines are in the masters' manifest ([`Drawing`]); the light comes from the
//! master, petal by petal, without mixing one with the next, and goes from tone to tone through a
//! halftone ([`HALFTONE`]).

use super::backdrop::PIXEL_ASPECT;
use super::blossoms::{SHOWN, colour};
use super::colour::{Lab, Rgb, lab};
use super::palette::ICE;
use super::resample::Linear;

/// The frost tones, darkest first: the grey-blue shadow, the pale blue and the white, the ice of
/// the palette ([`ICE`]), the same in every season.
pub const TONES: [Rgb; 3] = [ICE[2], ICE[1], ICE[0]];
/// Where the frost passes from one tone to the next: the shares of its pixels, darkest first.
pub const STEPS: [f32; 2] = [0.10, 0.55];
/// How far around a step, as a share of the pixels, the halftone goes.
pub const HALFTONE: f32 = 0.16;
/// How much of the light is the petal's, smoothed; the rest is the pixel's own, with the strokes.
pub const SMOOTH: f32 = 0.6;
/// The weight of the pixels at the sides, in the smoothing; at the corners it is squared.
const BESIDE: f32 = 0.36;
/// The share of a pixel under a line from which it is dark.
const INKED: f32 = 0.4;
/// The width of a line, as a share of the tile: about a pixel of the cell.
const LINE: f32 = 0.0235;
/// How far from the bud's edge a line stops: the edge has the shadow already.
const RIM: f32 = 0.015;
/// The points in which each pixel is looked at, along each side.
const SAMPLES: u16 = 8;
/// The order in which the pixels of a 4 × 4 square light up.
const ORDER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// A point of the tile, from 0 to 1, y down.
pub type Point = [f32; 2];

/// The frost's rig on its tile, from `masters.txt`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    /// The outlines of the petals, from the one behind.
    pub petals: Vec<Vec<Point>>,
    /// The crystals: the centre and the length of a ray.
    pub crystals: Vec<[f32; 3]>,
}

impl Drawing {
    /// The petal in front at `point`, from 1, or 0 for none; and whether a line passes there: the
    /// edge of that petal, unless it is the bud's own edge.
    fn at(&self, point: Point) -> (usize, bool) {
        let inside: Vec<bool> = self.petals.iter().map(|petal| contains(petal, point)).collect();
        let front = inside.iter().rposition(|&inside| inside).map_or(0, |petal| petal + 1);
        // The edges of the petals not hidden here by one in front of them.
        let near = |petal: &Vec<Point>| distance(petal, point) < LINE / 2.0;
        let line = self.petals.iter().enumerate().skip(1).any(|(at, petal)| at + 1 >= front && near(petal));
        (front, line && self.deep(point))
    }

    /// Whether `point` is inside the bud and away from its edge: so are the points around it.
    fn deep(&self, [x, y]: Point) -> bool {
        [[RIM, 0.0], [-RIM, 0.0], [0.0, RIM], [0.0, -RIM]]
            .iter()
            .all(|[dx, dy]| self.petals.iter().any(|petal| contains(petal, [x + dx, y + dy])))
    }
}

/// The sides of the outline `outline`.
fn sides(outline: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    outline.iter().copied().zip(outline.iter().copied().cycle().skip(1))
}

/// Whether `point` is inside `outline`: a line to the right crosses it an odd number of times.
fn contains(outline: &[Point], [x, y]: Point) -> bool {
    sides(outline)
        .filter(|([ax, ay], [bx, by])| (*ay > y) != (*by > y) && x < ax + (y - ay) * (bx - ax) / (by - ay))
        .count()
        % 2
        == 1
}

/// How far `point` is from `outline`.
fn distance(outline: &[Point], [x, y]: Point) -> f32 {
    sides(outline)
        .map(|([ax, ay], [bx, by])| {
            let (dx, dy) = (bx - ax, by - ay);
            let along = ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(f32::EPSILON);
            let along = along.clamp(0.0, 1.0);
            (x - ax - along * dx).hypot(y - ay - along * dy)
        })
        .fold(f32::INFINITY, f32::min)
}

/// What a pixel of the cell shows of the drawing: the petal that takes most of it, from 1, and
/// whether it is under a line.
fn look(drawing: &Drawing, cell: u16, (column, row): (u16, u16)) -> (usize, bool) {
    let samples = f32::from(SAMPLES);
    let side = f32::from(cell);
    let mut counts = vec![0_u16; drawing.petals.len() + 1];
    let mut inked = 0_u16;
    for sample in 0..SAMPLES * SAMPLES {
        let x = f32::from(column) + (f32::from(sample % SAMPLES) + 0.5) / samples;
        let y = f32::from(row) + (f32::from(sample / SAMPLES) + 0.5) / samples;
        let (petal, line) = drawing.at([0.5 + (x - side / 2.0) * PIXEL_ASPECT / side, y / side]);
        counts[petal] += 1;
        inked += u16::from(line);
    }
    let petal = (0..counts.len()).max_by_key(|&petal| counts[petal]).unwrap_or(0);
    (petal, f32::from(inked) > INKED * samples * samples)
}

/// The frost `frost`, a reduced cell of side `cell`, in the [`TONES`]: the light of each petal
/// goes from the darkest pixel to the lightest, by rank, and passes from one tone to the next at
/// the [`STEPS`]; the lines between the petals of `drawing` are dark and its crystals white.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "places in a small cell"
)]
pub fn retouch(frost: &[Linear], cell: u16, drawing: &Drawing) -> Vec<Option<Lab>> {
    let width = usize::from(cell);
    let light: Vec<Option<f32>> =
        frost.iter().map(|pixel| (pixel[3] >= SHOWN).then(|| colour(*pixel)[0])).collect();
    let looks: Vec<(usize, bool)> =
        (0..cell * cell).map(|at| look(drawing, cell, (at % cell, at / cell))).collect();
    // The light of a pixel, smoothed over those of the same petal around it that no line covers.
    let smooth = |at: usize, own: f32| {
        let (mut sum, mut weights) = (own, 1.0);
        for near in 0..9 {
            let (x, y) = ((at % width + near % 3).wrapping_sub(1), (at / width + near / 3).wrapping_sub(1));
            let there = y.wrapping_mul(width).wrapping_add(x);
            if x < width && y < width && there != at && looks[there] == (looks[at].0, false) {
                let weight = if near % 2 == 1 { BESIDE } else { BESIDE * BESIDE };
                if let Some(value) = light[there] {
                    sum += weight * value;
                    weights += weight;
                }
            }
        }
        SMOOTH * sum / weights + (1.0 - SMOOTH) * own
    };
    let mut ranked: Vec<(usize, f32)> =
        (0..light.len()).filter_map(|at| light[at].map(|own| (at, smooth(at, own)))).collect();
    ranked.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut tones: Vec<Option<usize>> = vec![None; light.len()];
    for (rank, &(at, _)) in ranked.iter().enumerate() {
        let order = ORDER[at / width % 4 * 4 + at % width % 4];
        let level = rank as f32 / ranked.len() as f32 + HALFTONE * ((f32::from(order) + 0.5) / 16.0 - 0.5);
        let tone = STEPS.iter().filter(|&&step| level > step).count();
        tones[at] = Some(if looks[at].1 { 0 } else { tone });
    }
    for [x, y, ray] in &drawing.crystals {
        let side = f32::from(cell);
        let centre = ((side * (0.5 + (x - 0.5) / PIXEL_ASPECT)) as usize, (side * y) as usize);
        let reach = ((side * ray) as usize).min(2);
        for (at, tone) in tones.iter_mut().enumerate() {
            let (dx, dy) = ((at % width).abs_diff(centre.0), (at / width).abs_diff(centre.1));
            if tone.is_some() && dx.min(dy) == 0 && dx.max(dy) <= reach {
                *tone = Some(2);
            }
        }
    }
    let colours = TONES.map(lab);
    tones.into_iter().map(|tone| tone.map(|tone| colours[tone])).collect()
}

#[cfg(test)]
mod tests {
    use super::super::colour::rgb_of;
    use super::*;

    /// A petal with straight sides.
    fn block(left: f32, top: f32, right: f32, bottom: f32) -> Vec<Point> {
        vec![[left, top], [right, top], [right, bottom], [left, bottom]]
    }

    /// The bud over the whole tile and more, and a petal in front of its lower half.
    fn drawing() -> Drawing {
        Drawing {
            petals: vec![block(-0.5, -0.5, 1.5, 1.5), block(-0.4, 0.52, 1.4, 1.4)],
            crystals: vec![[0.5, 0.26, 0.05]],
        }
    }

    /// The tones of a cell of 20 pixels lighter from the top to the bottom, with an empty corner.
    fn tones(drawing: &Drawing) -> Vec<Option<usize>> {
        let mut frost: Vec<Linear> = (0..400_u16)
            .map(|at| {
                let linear = (0.3 + 0.03 * f32::from(at / 20)).powi(3);
                [linear, linear, linear, 1.0]
            })
            .collect();
        frost[399] = [0.0; 4];
        retouch(&frost, 20, drawing)
            .into_iter()
            .map(|pixel| pixel.and_then(|pixel| TONES.iter().position(|tone| *tone == rgb_of(pixel))))
            .collect()
    }

    #[test]
    fn the_light_goes_through_the_three_tones_with_a_halftone_between() {
        let tones = tones(&Drawing::default());
        let row = |row: usize| &tones[row * 20..(row + 1) * 20];
        assert!(row(0).iter().all(|&tone| tone == Some(0)));
        assert!(row(6).iter().all(|&tone| tone == Some(1)));
        assert!(row(17).iter().all(|&tone| tone == Some(2)));
        assert!(row(11).contains(&Some(1)) && row(11).contains(&Some(2)));
        assert_eq!(tones[399], None, "nothing where the frost does not cover");
    }

    #[test]
    fn the_line_of_a_petal_is_dark_and_the_crystal_white() {
        let tones = tones(&drawing());
        assert!(tones[10 * 20..11 * 20].iter().all(|&tone| tone == Some(0)), "the petal's edge");
        assert!(tones[12 * 20..13 * 20].iter().all(|&tone| tone != Some(0)));
        let crystal = [5 * 20 + 9, 5 * 20 + 10, 5 * 20 + 11, 4 * 20 + 10, 6 * 20 + 10];
        assert!(crystal.iter().all(|&at| tones[at] == Some(2)));
        assert_eq!(tones[4 * 20 + 9], Some(1), "not at its corners");
    }

    #[test]
    fn a_line_stops_at_the_buds_edge_and_behind_the_petal_in_front() {
        let mut drawing = Drawing {
            petals: vec![block(0.1, 0.1, 0.9, 0.9), block(0.1, 0.5, 0.6, 0.9), block(0.4, 0.3, 0.8, 0.9)],
            crystals: Vec::new(),
        };
        assert_eq!(drawing.at([0.3, 0.5]), (2, true));
        assert!(!drawing.at([0.1, 0.7]).1, "the bud's edge");
        assert_eq!(drawing.at([0.6, 0.7]), (3, false), "hidden");
        assert_eq!(drawing.at([0.05, 0.05]), (0, false));
        drawing.petals.pop();
        assert_eq!(drawing.at([0.595, 0.7]), (2, true));
    }
}
