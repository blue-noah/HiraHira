//! Hana-fubuki on the MSX (ADR 0036): what shows while the game's drawings go into the VRAM, the title
//! and the ensō that a storm of petals paints, on the washi from which the garden appears.
//!
//! The data has the picture whole, 256 × 212 bytes, with the colours of its own palette, then the
//! palette in [`super::FADE_STEPS`] steps to the paper, as the seasons', and the [`path`] of the petals. The
//! game shows the paper and the texts, and copies the ensō from the picture a stamp a frame.
//!
//! The **path** has [`STEP`] bytes a frame: the corner of the stamp to copy, then where the petal that
//! lands there [`FLIGHT`] frames later is going, x = 0 if there is none. After the last one it has zeros.

use std::collections::BTreeMap;
use std::f32::consts::PI;

use super::super::amiga::colour::{lab, mix, rgb_of};
use super::super::amiga::loader::{self, Colours, SLOTS, STAMP_TURNS, STAMP_WIDTHS, Shape};
use super::super::amiga::outline::{self, Face};
use super::super::amiga::raster::{Coverage, Point, Polygon};
use super::epal::{self, Rgb5};
use super::scene::{HEIGHT, PAPER, PIXEL_ASPECT, WIDTH};
use super::{PAINTING_COLOURS, sheet};

/// The middle of the ensō and of the storm.
pub const CENTRE: (usize, usize) = (120, 106);
/// An MSX line against the loader's on the Amiga.
const SCALE: f32 = 0.9;
/// The title's em, the top of its letters and that of ひらひら, whose em follows.
const TITLE_EM: u16 = 24;
const TITLE_TOP: usize = 90;
const SMALL_BASELINE: f32 = 128.0;
const SMALL_EM: f32 = 13.0;
/// The column of the inscription, its top and its em, then the side of the seal under it.
const COLUMN: f32 = 232.0;
const COLUMN_TOP: f32 = 24.0;
const COLUMN_EM: f32 = 15.0;
const SEAL: f32 = 16.0;
/// The texts' rectangles, which the game copies first: x, y, width and height.
pub const TEXTS: [[usize; 4]; 2] = [[72, 86, 96, 46], [220, 20, 24, 92]];
/// The side of the copies that paint the ensō: a stamp of a petal is in it.
pub const STAMP: usize = 9;
/// The frames a petal takes to land, and those between two that land.
pub const FLIGHT: usize = 32;
const EVERY: usize = 5;
/// The bytes of a frame of the path, and those of the path.
pub const STEP: usize = 4;
pub const PATH: usize = 1280;
/// The frames of the path, with a moment to look at the ensō.
pub const FRAMES: usize = SLOTS + FLIGHT + 24;

/// The splash's data.
#[derive(Debug)]
pub struct Splash {
    pub picture: Vec<u8>,
    pub palette: Vec<Rgb5>,
    pub path: Vec<u8>,
}

/// The place on the screen of point `(x, y)` of the Amiga's loader.
#[allow(clippy::cast_precision_loss, reason = "pixels")]
fn placed((x, y): Point) -> Point {
    (
        CENTRE.0 as f32 + (x - loader::CENTRE.0) * SCALE / PIXEL_ASPECT,
        CENTRE.1 as f32 + (y - loader::CENTRE.1) * SCALE,
    )
}

/// Lays `polygons` over the picture in `colour`.
fn lay(picture: &mut [[u8; 3]], polygons: &[Polygon], colour: [u8; 3]) {
    let mut coverage = Coverage::new(WIDTH, HEIGHT);
    coverage.fill_area(polygons);
    let ink = lab(colour);
    for (pixel, &share) in picture.iter_mut().zip(&coverage.values) {
        if share > 0.02 {
            *pixel = rgb_of(mix(lab(*pixel), ink, share.min(1.0)));
        }
    }
}

/// `text` with its middle at x `middle` and its baseline at `baseline`, for wide pixels.
fn words(face: &Face, text: &str, em: f32, (middle, baseline): Point) -> Vec<Polygon> {
    let (mut polygons, _) = outline::line(face, text, em, (0.0, baseline));
    let half = outline::width(face, text, em) / 2.0;
    for point in polygons.iter_mut().flatten() {
        point.0 = middle + (point.0 - half) / PIXEL_ASPECT;
    }
    polygons
}

/// A stamp of the ensō: a petal at `(x, y)`, of stamp `stamp` ([`loader::Slot`]).
#[allow(clippy::cast_precision_loss, reason = "a few turns")]
fn stamp(stamp: u8, (x, y): Point) -> Polygon {
    let stamp = usize::from(stamp);
    let angle = (stamp % STAMP_TURNS) as f32 * PI / STAMP_TURNS as f32;
    let half = STAMP_WIDTHS[(stamp / STAMP_TURNS).min(2)] * SCALE / 2.0;
    loader::outline_of(Shape::Sakura)
        .iter()
        .map(|&(along, across)| {
            (
                x + (along * angle.cos() - across * angle.sin()) * half / PIXEL_ASPECT,
                y + (along * angle.sin() + across * angle.cos()) * half,
            )
        })
        .collect()
}

/// The picture in full colour, with the Japanese of `faces`.
fn picture(faces: &BTreeMap<String, Face>, colours: &Colours) -> Vec<[u8; 3]> {
    let mut picture = vec![PAPER; WIDTH * HEIGHT];
    for slot in loader::slots() {
        let at = placed((f32::from(slot.x), f32::from(slot.y)));
        lay(&mut picture, &[stamp(slot.stamp, at)], colours.enso[usize::from(slot.tone)]);
    }
    let title = sheet::text("HiraHira", TITLE_EM);
    let left = CENTRE.0 - title.width / 2;
    for (at, &byte) in title.bytes.iter().enumerate().filter(|&(_, &byte)| byte != 0) {
        let pixel = &mut picture[(TITLE_TOP + at / title.width) * WIDTH + left + at % title.width];
        *pixel = if byte == epal::INK_INDEX {
            colours.ink
        } else {
            rgb_of(mix(lab(*pixel), lab(colours.ink), 0.5))
        };
    }
    let empty = Face::default();
    let face = |name: &str| faces.get(name).unwrap_or(&empty);
    let variant = &loader::VARIANTS[0];
    #[allow(clippy::cast_precision_loss, reason = "pixels")]
    let middle = CENTRE.0 as f32;
    // In grey: the title stays the darkest.
    let grey = rgb_of(mix(lab(PAPER), lab(colours.ink), 0.7));
    let small = words(face("small"), variant.subtitle.unwrap_or(""), SMALL_EM, (middle, SMALL_BASELINE));
    lay(&mut picture, &small, grey);
    let mut top = COLUMN_TOP;
    for character in variant.inscription.chars() {
        let text = character.to_string();
        let (_, above, _, below) = outline::bounds(&words(face("small"), &text, COLUMN_EM, (COLUMN, 0.0)));
        lay(
            &mut picture,
            &words(face("small"), &text, COLUMN_EM, (COLUMN, (top - above).round())),
            colours.ink,
        );
        top += (below - above).ceil() + 4.0;
    }
    let (top, half) = ((top + 3.0).round(), (SEAL / PIXEL_ASPECT / 2.0).round());
    let square = vec![
        (COLUMN - half, top),
        (COLUMN + half, top),
        (COLUMN + half, top + SEAL),
        (COLUMN - half, top + SEAL),
    ];
    lay(&mut picture, &[square], loader::SEAL_RED);
    let (_, above, _, below) = outline::bounds(&words(face("seal"), variant.seal, 12.0, (COLUMN, 0.0)));
    let baseline = top + (SEAL - (below - above)) / 2.0 - above;
    lay(&mut picture, &words(face("seal"), variant.seal, 12.0, (COLUMN, baseline)), loader::SEAL_PAPER);
    picture
}

/// The corner of the copy that shows the stamp of `slot`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "inside the screen")]
fn corner(slot: loader::Slot) -> [u8; 2] {
    let (x, y) = placed((f32::from(slot.x), f32::from(slot.y)));
    #[allow(clippy::cast_precision_loss, reason = "a small side")]
    let half = STAMP as f32 / 2.0;
    [(x - half).round() as u8, (y - half).round() as u8]
}

/// The path of the petals that land, [`PATH`] bytes.
#[must_use]
pub fn path() -> Vec<u8> {
    let corners: Vec<[u8; 2]> = loader::slots().into_iter().map(corner).collect();
    let mut bytes = Vec::with_capacity(PATH);
    for frame in 0..SLOTS + FLIGHT {
        let stamp = frame.checked_sub(FLIGHT).map_or([0; 2], |at| corners[at]);
        let lands = corners.get(frame).filter(|_| frame.is_multiple_of(EVERY)).copied().unwrap_or([0; 2]);
        bytes.extend(stamp.into_iter().chain(lands));
    }
    bytes.resize(PATH, 0);
    bytes
}

/// The splash, in the colours of spring's petals.
///
/// # Panics
///
/// Never: the glyphs are in the repository, and the tests read them.
#[must_use]
pub fn splash() -> Splash {
    let colours = &loader::COLOURS[0];
    let faces = outline::faces(loader::GLYPHS).expect("the glyphs of the repository");
    let full = picture(&faces, colours);
    let labs: Vec<_> = full.iter().map(|&pixel| lab(pixel)).collect();
    let mut palette = epal::palette(&labs, PAINTING_COLOURS);
    // The paper is the season's, to the level.
    let paper = epal::five(PAPER);
    let nearest = epal::nearest_index(&epal::labs(&palette), lab(PAPER));
    palette[usize::from(nearest)] = paper;
    let picture = epal::encode(&full, WIDTH, &palette, 0.0);
    // The petals of all the blossoms are cherry's: each set goes from the rim to the light.
    let sets = (256 - PAINTING_COLOURS) / 16;
    for set in 0..sets {
        let [light, shade, rim] = colours.sprites[usize::from(set % 3 == 2)];
        for entry in 0..16 {
            #[allow(clippy::cast_precision_loss, reason = "sixteen shades")]
            let along = entry as f32 / 15.0;
            let colour = if along < 0.5 {
                mix(lab(rim), lab(shade), along * 2.0)
            } else {
                mix(lab(shade), lab(light), along * 2.0 - 1.0)
            };
            palette.push(epal::five(rgb_of(colour)));
        }
    }
    Splash { picture, palette, path: path() }
}

#[cfg(test)]
mod tests {
    use super::super::scene::CELL;
    use super::*;

    #[test]
    fn the_ensō_is_painted_inside_the_screen_around_the_title() {
        let path = path();
        let [x, y, width, height] = TEXTS[0];
        let mut stamps = 0;
        for step in path.chunks(STEP).filter(|step| step[0] != 0) {
            let (left, top) = (usize::from(step[0]), usize::from(step[1]));
            assert!(left + STAMP <= TEXTS[1][0] && top + STAMP <= HEIGHT, "{left}, {top}");
            // A petal comes to it from 20 lines above (msx/hirahira-msx/src/splash.rs).
            assert!(top >= 20, "{left}, {top} is too high for its petal");
            assert!(
                left + STAMP <= x || left >= x + width || top + STAMP <= y || top >= y + height,
                "{left}, {top} is over the title"
            );
            stamps += 1;
        }
        assert_eq!(stamps, SLOTS);
        assert_eq!(path[2..4], path[FLIGHT * STEP..][..2], "it lands where it paints");
        assert_eq!(path[(SLOTS + FLIGHT) * STEP..], [0; PATH - (SLOTS + FLIGHT) * STEP]);
    }

    #[test]
    fn all_that_is_not_paper_is_copied() {
        let splash = splash();
        assert_eq!((splash.picture.len(), splash.palette.len()), (WIDTH * HEIGHT, 256));
        let paper = splash.picture[0];
        assert_eq!(splash.palette[usize::from(paper)], epal::five(PAPER));
        assert!(splash.picture[..WIDTH * CELL].iter().all(|&byte| byte == paper), "the first rows are clean");
        let mut rects: Vec<[usize; 4]> = TEXTS.to_vec();
        rects.extend(
            splash
                .path
                .chunks(STEP)
                .filter(|step| step[0] != 0)
                .map(|step| [usize::from(step[0]), usize::from(step[1]), STAMP, STAMP]),
        );
        let mut left = splash.picture;
        for [x, y, width, height] in rects {
            for row in y..y + height {
                left[row * WIDTH + x..][..width].fill(paper);
            }
        }
        assert!(left.iter().all(|&byte| byte == paper));
    }
}
