//! The brush-stroke texture: long strokes and grain on a neutral grey, generated at start-up from a
//! fixed seed, with no file (ADR 0010). The petal shader blends it with the colour in overlay mode:
//! where it is lighter than the grey it lightens the petal, where it is darker it darkens it.
//!
//! The strokes run vertically, like the petals from base to tip, and the texture repeats without
//! seams: a stroke that leaves one side comes back in from the other.

/// The side of the texture, in pixels.
pub const SIZE: usize = 256;
/// The neutral grey: in overlay mode it leaves the colour as it is.
const NEUTRAL: f32 = 128.0;
const SEED: u32 = 7;
const STROKES: usize = 190;
/// How strong the grain is, in grey levels from one extreme to the other.
const GRAIN: f32 = 22.0;
/// How many straight segments a brush stroke is broken into.
const STROKE_STEPS: u8 = 16;

/// The grey levels of the texture, row by row, followed by its scaled-down versions down to one
/// pixel, so that from afar the strokes blend instead of flickering.
#[must_use]
pub fn texture() -> Vec<Vec<u8>> {
    let mut random = Random(SEED);
    let mut canvas = vec![NEUTRAL; SIZE * SIZE];
    for _ in 0..STROKES {
        let x = random.next() * size();
        let y = random.next() * size();
        let length = 40.0 + 110.0 * random.next();
        let width = 2.0 + 8.0 * random.next();
        let target = if random.next() < 0.5 { 255.0 } else { 0.0 };
        let strength = 0.07 + 0.16 * random.next();
        let bend = (random.next() - 0.5) * 22.0;
        let stroke = Stroke { start: [x, y], bend, length, width, target, strength };
        stroke.paint(&mut canvas, SIZE);
    }
    let pixels =
        canvas.into_iter().map(|value| grey(value + (random.next() - 0.5) * GRAIN)).collect::<Vec<_>>();
    mipmaps(pixels, SIZE)
}

/// A brush stroke: a quadratic curve that descends by `length`, bending by `bend` halfway.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stroke {
    start: [f32; 2],
    bend: f32,
    length: f32,
    width: f32,
    /// The grey it pushes towards: white or black.
    target: f32,
    /// How hard it pushes, from 0 to 1.
    strength: f32,
}

impl Stroke {
    /// Lays the brush stroke on the square canvas of side `side`, coming back in from the opposite sides.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "pixels of a small canvas"
    )]
    fn paint(&self, canvas: &mut [f32], side: usize) {
        let [x, y] = self.start;
        let points: Vec<[f32; 2]> = (0..=STROKE_STEPS)
            .map(|step| {
                let t = f32::from(step) / f32::from(STROKE_STEPS);
                // The control point sits at half height, shifted by `bend`.
                [x + 2.0 * t * (1.0 - t) * self.bend, y + t * self.length]
            })
            .collect();
        let reach = self.width / 2.0 + 1.0;
        let (left, right) = ((x - self.bend.abs() - reach).floor(), (x + self.bend.abs() + reach).ceil());
        let (top, bottom) = ((y - reach).floor(), (y + self.length + reach).ceil());
        let side_signed = side as i64;
        for row in top as i64..=bottom as i64 {
            for column in left as i64..=right as i64 {
                let centre = [column as f32 + 0.5, row as f32 + 0.5];
                let distance = polyline_distance(&points, centre);
                let coverage = (self.width / 2.0 + 0.5 - distance).clamp(0.0, 1.0);
                let pixel =
                    (row.rem_euclid(side_signed) * side_signed + column.rem_euclid(side_signed)) as usize;
                let value = &mut canvas[pixel];
                *value += (self.target - *value) * self.strength * coverage;
            }
        }
    }
}

fn polyline_distance(points: &[[f32; 2]], point: [f32; 2]) -> f32 {
    points
        .windows(2)
        .map(|pair| {
            let ([ax, ay], [bx, by]) = (pair[0], pair[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let t = (((point[0] - ax) * dx + (point[1] - ay) * dy) / (dx * dx + dy * dy).max(f32::EPSILON))
                .clamp(0.0, 1.0);
            (point[0] - ax - t * dx).hypot(point[1] - ay - t * dy)
        })
        .fold(f32::MAX, f32::min)
}

/// The texture and its versions at half the side, down to one pixel: each pixel is the average of
/// the four below it.
fn mipmaps(base: Vec<u8>, side: usize) -> Vec<Vec<u8>> {
    let mut levels = vec![base];
    let mut side = side;
    while side > 1 {
        let half = side / 2;
        let above = &levels[levels.len() - 1];
        let level = (0..half * half)
            .map(|index| {
                let (row, column) = (2 * (index / half), 2 * (index % half));
                let corners = [(row, column), (row, column + 1), (row + 1, column), (row + 1, column + 1)];
                let sum: u32 =
                    corners.iter().map(|&(row, column)| u32::from(above[row * side + column])).sum();
                u8::try_from((sum + 2) / 4).unwrap_or(u8::MAX)
            })
            .collect();
        levels.push(level);
        side = half;
    }
    levels
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped between 0 and 255")]
fn grey(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

#[allow(clippy::cast_precision_loss, reason = "the side is small")]
const fn size() -> f32 {
    SIZE as f32
}

/// The Park and Miller generator, the same as in the approved proposal.
#[derive(Clone, Copy, Debug)]
struct Random(u32);

impl Random {
    /// A number between 0 and 1.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "below 2³¹")]
    fn next(&mut self) -> f32 {
        self.0 = (u64::from(self.0) * 16_807 % 2_147_483_647) as u32;
        self.0 as f32 / 2_147_483_647.0
    }
}

#[cfg(test)]
mod tests;
