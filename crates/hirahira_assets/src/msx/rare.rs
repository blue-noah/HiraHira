//! The rare blossom (ADR 0042) on 16 × 16 dots, the same in every season. It is drawn here, dot by
//! dot, and not reduced from the desktop's: its eight petals of four colours would become a grey
//! blur. The colours are the desktop's (`hirahira_render`, `RARE`).

use super::super::amiga::colour::to_linear;
use super::scene::CELL;
use super::sheet::Cell;

/// The colours of a petal from its base to its tip: rose, sky, sun and lilac, each on two petals
/// opposite each other.
const PETALS: [[[u8; 3]; 3]; 4] = [
    [[200, 40, 104], [246, 108, 158], [255, 214, 228]],
    [[28, 112, 190], [84, 182, 240], [212, 242, 255]],
    [[214, 120, 14], [252, 196, 58], [255, 244, 184]],
    [[102, 58, 180], [164, 122, 236], [232, 218, 255]],
];
/// The gold of the heart and its light in the middle.
const HEART: [[u8; 3]; 2] = [[250, 196, 52], [255, 250, 226]];
/// The colours of its petals in the sprites, one each: the middle ones.
pub const SHADES: [[u8; 3]; 4] = [PETALS[0][1], PETALS[1][1], PETALS[2][1], PETALS[3][1]];
/// Half its width and half its height, in dots, which are wider than tall.
const RADII: (f32, f32) = (6.8, 7.6);
/// The samples of a dot along each side.
const SAMPLES: u16 = 8;

/// The colour at `(x, y)` from the centre, one at the tips, if the blossom is there.
fn at(x: f32, y: f32) -> Option<[u8; 3]> {
    let far = x.hypot(y);
    if far < 0.3 {
        return Some(HEART[usize::from(far < 0.13)]);
    }
    // The petal whose axis is the nearest, from the top.
    let turn = x.atan2(-y) / core::f32::consts::TAU * 8.0;
    let nearest = turn.round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "from 0 to 7")]
    let petal = nearest.rem_euclid(8.0) as usize % PETALS.len();
    let (sin, cos) = ((turn - nearest) / 8.0 * core::f32::consts::TAU).sin_cos();
    let (along, across) = (far * cos, (far * sin).abs());
    // It widens to two thirds of its length, then closes in a point.
    let width = 0.36 * (along * 1.5).min((1.0 - along) * 3.0 + 0.12).min(1.0);
    if along > 1.0 || across > width {
        return None;
    }
    let tone = if along < 0.45 { 0 } else { 1 + usize::from(along > 0.86) };
    Some(PETALS[petal][tone])
}

/// The blossom, as the cells of the season's blossoms are.
#[must_use]
pub fn cell() -> Cell {
    let centre = |dot: usize, sample: u16| {
        let dot = f32::from(u8::try_from(dot).unwrap_or(0));
        dot + (f32::from(sample) + 0.5) / f32::from(SAMPLES) - 8.0
    };
    let share = 1.0 / f32::from(SAMPLES * SAMPLES);
    (0..CELL * CELL)
        .map(|dot| {
            let mut sum = [0.0; 4];
            for sample in 0..SAMPLES * SAMPLES {
                let x = centre(dot % CELL, sample % SAMPLES) / RADII.0;
                let y = centre(dot / CELL, sample / SAMPLES) / RADII.1;
                if let Some(colour) = at(x, y) {
                    for (sum, value) in sum.iter_mut().zip(colour) {
                        *sum += to_linear(f32::from(value) / 255.0) * share;
                    }
                    sum[3] += share;
                }
            }
            sum
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::sheet::COVERED;
    use super::*;

    #[test]
    fn it_has_petals_of_four_colours_around_a_golden_heart() {
        assert_eq!(at(0.0, 0.0), Some(HEART[1]));
        assert_eq!(at(0.2, 0.0), Some(HEART[0]));
        // From the top, clockwise: each colour twice.
        let step = core::f32::consts::TAU / 8.0;
        for (petal, turn) in (0_u8..8).map(|petal| (usize::from(petal), f32::from(petal) * step)) {
            let on = |far: f32| at(far * turn.sin(), -far * turn.cos());
            assert_eq!([on(0.4), on(0.7), on(0.95)], PETALS[petal % 4].map(Some), "petal {petal}");
        }
        assert_eq!(at(0.9 * (step / 2.0).sin(), -0.9 * (step / 2.0).cos()), None, "between two tips");
        assert_eq!(at(1.2, 0.0), None);
    }

    #[test]
    fn it_fills_its_cell_but_for_the_corners() {
        let cell = cell();
        let covered = cell.iter().filter(|dot| dot[3] >= COVERED).count();
        assert!((110..200).contains(&covered), "{covered}");
        assert!([0, CELL - 1, CELL * (CELL - 1)].iter().all(|&corner| cell[corner][3] < COVERED));
    }
}
