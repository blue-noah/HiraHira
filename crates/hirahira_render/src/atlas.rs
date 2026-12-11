//! Dove sta ogni immagine nell'atlante generato da `hirahira-assets` (ADR 0007) e di che colore
//! sono i petali.

use hirahira_core::Variety;
use hirahira_game::{FrostPose, Image, Pose, Tint};

/// Colonne di tessere dell'atlante.
pub const COLUMNS: u8 = 5;
/// Righe di tessere dell'atlante: due per ogni tavola.
pub const ROWS: u8 = 12;
/// Una tessera è larga 1,6 celle del campo: lo sprite di base ne occupa una.
pub const TILE_SPAN: f32 = 1.6;
/// La riga della tavola comune: brina, stelline, vento e petali.
const SHARED_ROW: u8 = 10;

/// La tessera (colonna, riga) dell'immagine.
#[must_use]
pub fn tile(image: Image) -> (u8, u8) {
    match image {
        Image::Blossom(blossom, pose) => {
            let row = 2 * sheet(blossom);
            match pose {
                Pose::Idle => (0, row),
                Pose::Wind(frame) => (frame.min(4), row + 1),
            }
        }
        Image::Ghost(blossom) => (0, 2 * sheet(blossom)),
        Image::Bridge => (4, 0),
        Image::Frost(FrostPose::Idle) => (0, SHARED_ROW),
        Image::Frost(FrostPose::Melting(frame)) => (1 + frame.min(2), SHARED_ROW),
        Image::Sparkle => (4, SHARED_ROW),
        Image::Petal(shape, _) => (2 + shape.min(2), SHARED_ROW + 1),
    }
}

/// Le coordinate di texture (minimo, massimo) della tessera.
#[must_use]
pub fn uv(image: Image) -> ([f32; 2], [f32; 2]) {
    let (column, row) = tile(image);
    let (columns, rows) = (f32::from(COLUMNS), f32::from(ROWS));
    let (column, row) = (f32::from(column), f32::from(row));
    ([column / columns, row / rows], [(column + 1.0) / columns, (row + 1.0) / rows])
}

/// Il colore per cui moltiplicare l'immagine: i petali bianchi prendono il colore del fiore.
#[must_use]
pub fn tint(image: Image) -> [f32; 3] {
    let [red, green, blue] = match image {
        Image::Petal(_, Tint::Blossom(blossom)) => colour(blossom),
        Image::Petal(_, Tint::Frost) => [225, 235, 245],
        _ => [255, 255, 255],
    };
    [f32::from(red) / 255.0, f32::from(green) / 255.0, f32::from(blue) / 255.0]
}

/// La tavola di ogni posto, nell'ordine delle tavole dell'atlante. Il sesto posto non ha una
/// tavola sua: fino al catalogo dei fiori di stagione è una camelia bianca e usa quella della
/// camelia.
const fn sheet(blossom: Variety) -> u8 {
    match blossom {
        Variety::Sixth => Variety::Second.index(),
        other => other.index(),
    }
}

/// Il colore dominante di ogni fiore.
const fn colour(blossom: Variety) -> [u8; 3] {
    match blossom {
        Variety::First => [248, 182, 204],
        Variety::Second => [222, 52, 72],
        Variety::Third => [168, 132, 230],
        Variety::Fourth => [255, 204, 64],
        Variety::Fifth => [110, 214, 178],
        Variety::Sixth => [240, 238, 232],
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, reason = "i valori attesi sono calcolati con le stesse operazioni")]
mod tests {
    use super::*;

    #[test]
    fn every_blossom_has_two_rows_of_poses() {
        assert_eq!(tile(Image::Blossom(Variety::First, Pose::Idle)), (0, 0));
        assert_eq!(tile(Image::Blossom(Variety::Third, Pose::Idle)), (0, 4));
        assert_eq!(tile(Image::Blossom(Variety::Fourth, Pose::Wind(0))), (0, 7));
        assert_eq!(tile(Image::Blossom(Variety::Fifth, Pose::Wind(4))), (4, 9));
        assert_eq!(tile(Image::Ghost(Variety::Fifth)), (0, 8));
        assert_eq!(tile(Image::Bridge), (4, 0));
    }

    #[test]
    fn frames_past_the_last_hold_the_last() {
        assert_eq!(tile(Image::Blossom(Variety::First, Pose::Wind(9))), (4, 1));
        assert_eq!(tile(Image::Frost(FrostPose::Melting(9))), (3, 10));
        assert_eq!(tile(Image::Petal(9, Tint::Frost)), (4, 11));
    }

    #[test]
    fn the_shared_sheet_holds_frost_sparkles_and_petals() {
        assert_eq!(tile(Image::Frost(FrostPose::Idle)), (0, 10));
        assert_eq!(tile(Image::Frost(FrostPose::Melting(0))), (1, 10));
        assert_eq!(tile(Image::Sparkle), (4, 10));
        assert_eq!(tile(Image::Petal(0, Tint::Frost)), (2, 11));
    }

    #[test]
    fn texture_coordinates_cover_one_tile() {
        let (min, max) = uv(Image::Blossom(Variety::Second, Pose::Wind(2)));
        assert_eq!(min, [0.4, 3.0 / 12.0]);
        assert_eq!(max, [0.6, 4.0 / 12.0]);
    }

    #[test]
    fn the_sixth_variety_borrows_the_camellia_sheet_and_sheds_white_petals() {
        assert_eq!(
            tile(Image::Blossom(Variety::Sixth, Pose::Wind(3))),
            tile(Image::Blossom(Variety::Second, Pose::Wind(3)))
        );
        assert_eq!(tile(Image::Ghost(Variety::Sixth)), tile(Image::Ghost(Variety::Second)));
        let [red, green, blue] = tint(Image::Petal(0, Tint::Blossom(Variety::Sixth)));
        assert!(red > 0.9 && green > 0.9 && blue > 0.9, "petali bianchi");
    }

    #[test]
    fn petals_take_the_colour_of_their_blossom() {
        assert_eq!(tint(Image::Sparkle), [1.0, 1.0, 1.0]);
        assert_eq!(tint(Image::Petal(0, Tint::Frost)), [225.0 / 255.0, 235.0 / 255.0, 245.0 / 255.0]);
        let colours: Vec<_> =
            Variety::ALL.iter().map(|blossom| tint(Image::Petal(1, Tint::Blossom(*blossom)))).collect();
        assert_eq!(colours[0], [248.0 / 255.0, 182.0 / 255.0, 204.0 / 255.0]);
        for (index, colour) in colours.iter().enumerate() {
            assert!(colours[index + 1..].iter().all(|other| other != colour));
        }
        assert_eq!(colours[4], [110.0 / 255.0, 214.0 / 255.0, 178.0 / 255.0]);
    }
}
