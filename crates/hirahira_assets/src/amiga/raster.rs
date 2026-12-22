//! The rasteriser of the letters and the loader's shapes: closed polygons to the share of each
//! pixel they cover.
//!
//! The curves are broken into [`STEPS`] straight segments ([`quadratic`], [`cubic`]), and the
//! polygons filled by rows of samples with the non-zero rule. A row is measured in one of two
//! ways, and each file of the assets keeps its own, because they differ on the rim of a letter:
//!
//! - [`Coverage::fill_samples`] counts the samples inside, [`SAMPLES`] × [`SAMPLES`] per pixel: EB
//!   Garamond ([`font`](super::font));
//! - [`Coverage::fill_area`] takes the exact length inside, [`AREA_ROWS`] rows per pixel: the
//!   Japanese and the petals of the loader ([`outline`](super::outline)).

/// The segments of a flattened curve.
pub const STEPS: u16 = 8;
/// The samples per side of a pixel of [`Coverage::fill_samples`].
pub const SAMPLES: u16 = 8;
/// The rows of samples in a pixel of [`Coverage::fill_area`].
pub const AREA_ROWS: u16 = 16;

/// A point, in pixels or in font units.
pub type Point = (f32, f32);

/// A closed polygon: the last point joins the first.
pub type Polygon = Vec<Point>;

/// The points after `from` of a quadratic curve through `control` to `to`.
pub fn quadratic(from: Point, control: Point, to: Point) -> impl Iterator<Item = Point> {
    along(move |t| {
        let u = 1.0 - t;
        let at = |from: f32, control: f32, to: f32| u * u * from + 2.0 * u * t * control + t * t * to;
        (at(from.0, control.0, to.0), at(from.1, control.1, to.1))
    })
}

/// The points after `from` of a cubic curve through `first` and `second` to `to`.
pub fn cubic(from: Point, first: Point, second: Point, to: Point) -> impl Iterator<Item = Point> {
    along(move |t| {
        let u = 1.0 - t;
        let at = |from: f32, first: f32, second: f32, to: f32| {
            u * u * u * from + 3.0 * u * u * t * first + 3.0 * u * t * t * second + t * t * t * to
        };
        (at(from.0, first.0, second.0, to.0), at(from.1, first.1, second.1, to.1))
    })
}

/// The ends of the [`STEPS`] segments of `curve`, which goes from 0 to 1.
fn along(curve: impl Fn(f32) -> Point) -> impl Iterator<Item = Point> {
    (1..=STEPS).map(move |step| curve(f32::from(step) / f32::from(STEPS)))
}

/// The share of each pixel covered by ink, from 0 to 1, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Coverage {
    /// The width, in pixels.
    pub width: usize,
    /// The height, in pixels.
    pub height: usize,
    /// The share of each pixel.
    pub values: Vec<f32>,
}

impl Coverage {
    /// An empty area.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, values: vec![0.0; width * height] }
    }

    /// The share at (x, y), 0 outside.
    #[must_use]
    pub fn at(&self, x: usize, y: usize) -> f32 {
        if x < self.width && y < self.height { self.values[y * self.width + x] } else { 0.0 }
    }

    /// Adds `polygons`, in pixels with y down: the share of the samples of each pixel that fall
    /// inside. Where two fills overlap the share passes 1: the callers clamp it.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "inside the area")]
    pub fn fill_samples(&mut self, polygons: &[Polygon]) {
        let samples = f32::from(SAMPLES);
        let share = 1.0 / (samples * samples);
        let columns = self.width * usize::from(SAMPLES);
        // The first sample column whose centre is not left of `x`.
        let column = |x: f32| ((x * samples - 0.5).ceil().max(0.0) as usize).min(columns);
        self.spans(polygons, SAMPLES, |row, left, right| {
            for sample in column(left)..column(right) {
                row[sample / usize::from(SAMPLES)] += share;
            }
        });
    }

    /// Fills `polygons`, in pixels with y down, with the exact area along each row, at most 1.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "pixels"
    )]
    pub fn fill_area(&mut self, polygons: &[Polygon]) {
        let width = self.width as f32;
        self.spans(polygons, AREA_ROWS, |row, left, right| {
            let (mut x, right) = (left.max(0.0), right.min(width));
            while x < right {
                let pixel = x.floor();
                let end = right.min(pixel + 1.0);
                row[pixel as usize] += (end - x) / f32::from(AREA_ROWS);
                x = end;
            }
        });
        for value in &mut self.values {
            *value = value.min(1.0);
        }
    }

    /// Gives `add` every stretch inside `polygons`, by the non-zero rule, on the middle of each of
    /// the `rows` rows of samples in a pixel: the pixels of its row, its left and its right.
    fn spans(&mut self, polygons: &[Polygon], rows: u16, add: impl Fn(&mut [f32], f32, f32)) {
        let mut crossings: Vec<(f32, i32)> = Vec::new();
        for row in 0..self.height * usize::from(rows) {
            #[allow(clippy::cast_precision_loss, reason = "small areas")]
            let y = (row as f32 + 0.5) / f32::from(rows);
            crossings.clear();
            for polygon in polygons {
                for (&(x0, y0), &(x1, y1)) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
                    if (y0 <= y) != (y1 <= y) {
                        let x = x0 + (y - y0) * (x1 - x0) / (y1 - y0);
                        crossings.push((x, if y1 > y0 { 1 } else { -1 }));
                    }
                }
            }
            crossings.sort_by(|first, second| first.0.total_cmp(&second.0));
            let line = row / usize::from(rows) * self.width;
            let pixels = &mut self.values[line..line + self.width];
            let mut winding = 0;
            for pair in crossings.windows(2) {
                winding += pair[0].1;
                if winding != 0 {
                    add(pixels, pair[0].0, pair[1].0);
                }
            }
        }
    }

    /// The light vertical filter against the flicker of the interlaced screen, `[1, 6, 1] / 8`: a
    /// line one pixel tall reaches the rows above and below it, and no longer shows in only one of
    /// the two fields.
    #[must_use]
    pub fn soften(&self) -> Self {
        let mut values = Vec::with_capacity(self.values.len());
        for y in 0..self.height {
            for x in 0..self.width {
                let above = y.checked_sub(1).map_or(0.0, |above| self.at(x, above));
                values.push((above + 6.0 * self.at(x, y) + self.at(x, y + 1)) / 8.0);
            }
        }
        Self { values, ..*self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rectangle from (left, top) to (right, bottom).
    fn rectangle(left: f32, top: f32, right: f32, bottom: f32) -> Polygon {
        vec![(left, top), (right, top), (right, bottom), (left, bottom)]
    }

    #[test]
    fn curves_are_broken_into_segments_on_the_curve() {
        let near = |(x, y): Point, (u, v): Point| (x - u).abs() < 1e-6 && (y - v).abs() < 1e-6;
        let arch: Vec<Point> = quadratic((0.0, 0.0), (1.0, 2.0), (2.0, 0.0)).collect();
        assert_eq!(arch.len(), usize::from(STEPS));
        assert!(near(arch[3], (1.0, 1.0)), "the top of the arch");
        assert!(near(arch[7], (2.0, 0.0)));
        let wave: Vec<Point> = cubic((0.0, 0.0), (1.0, 4.0), (2.0, 4.0), (3.0, 0.0)).collect();
        assert_eq!(wave.len(), usize::from(STEPS));
        assert!(near(wave[3], (1.5, 3.0)) && near(wave[7], (3.0, 0.0)));
    }

    #[test]
    fn a_square_is_covered_exactly_and_a_half_pixel_by_half() {
        let square = [rectangle(1.0, 1.0, 3.0, 2.5)];
        let covered = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.5, 0.5, 0.0];
        let mut samples = Coverage::new(4, 3);
        samples.fill_samples(&square);
        assert_eq!(samples.values, covered);
        let mut area = Coverage::new(4, 3);
        area.fill_area(&square);
        assert_eq!(area.values, covered);
        assert!(area.at(4, 1).abs() < f32::EPSILON && area.at(1, 3).abs() < f32::EPSILON, "outside");
    }

    #[test]
    fn the_samples_count_centres_and_the_area_is_exact_along_the_row() {
        let sliver = [rectangle(0.0, 0.0, 0.05, 1.0)];
        let mut samples = Coverage::new(1, 1);
        samples.fill_samples(&sliver);
        assert!(samples.at(0, 0).abs() < f32::EPSILON, "no centre inside");
        let mut area = Coverage::new(1, 1);
        area.fill_area(&sliver);
        assert!((area.at(0, 0) - 0.05).abs() < 1e-6);
    }

    #[test]
    fn what_leaves_the_area_is_cut() {
        let large = [rectangle(-2.0, -2.0, 5.0, 5.0)];
        let (mut samples, mut area) = (Coverage::new(2, 2), Coverage::new(2, 2));
        samples.fill_samples(&large);
        area.fill_area(&large);
        assert_eq!((samples.values, area.values), (vec![1.0; 4], vec![1.0; 4]));
    }

    #[test]
    fn a_hole_stays_empty_and_an_overlap_counts_once() {
        let mut hole = rectangle(1.0, 1.0, 3.0, 3.0);
        hole.reverse();
        let shape = [rectangle(0.0, 0.0, 4.0, 4.0), hole, rectangle(0.0, 0.0, 1.0, 1.0)];
        let (mut samples, mut area) = (Coverage::new(4, 4), Coverage::new(4, 4));
        samples.fill_samples(&shape);
        area.fill_area(&shape);
        for coverage in [samples, area] {
            assert!(coverage.at(1, 1).abs() < f32::EPSILON);
            assert!((coverage.at(0, 0) - 1.0).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn a_second_fill_passes_one_with_the_samples_and_stops_there_with_the_area() {
        let square = [rectangle(0.0, 0.0, 1.0, 1.0)];
        let (mut samples, mut area) = (Coverage::new(1, 1), Coverage::new(1, 1));
        for _ in 0..2 {
            samples.fill_samples(&square);
            area.fill_area(&square);
        }
        assert_eq!((samples.values, area.values), (vec![2.0], vec![1.0]));
    }

    #[test]
    fn the_filter_spreads_a_line_one_pixel_tall_over_both_fields() {
        let mut bar = Coverage::new(2, 4);
        bar.values[2] = 1.0;
        bar.values[3] = 1.0;
        assert_eq!(bar.soften().values, [0.125, 0.125, 0.75, 0.75, 0.125, 0.125, 0.0, 0.0]);
        let mut edge = Coverage::new(1, 1);
        edge.values[0] = 1.0;
        assert_eq!(edge.soften().values, [0.75]);
    }
}
