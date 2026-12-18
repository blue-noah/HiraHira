#![allow(clippy::float_cmp, reason = "the expected values are exact")]

use super::*;

#[test]
fn the_texture_comes_with_every_smaller_version_down_to_one_pixel() {
    let levels = texture();
    let sides: Vec<usize> = levels.iter().map(Vec::len).collect();
    assert_eq!(sides, [65_536, 16_384, 4096, 1024, 256, 64, 16, 4, 1]);
}

#[test]
fn the_texture_is_always_the_same_grey_with_light_and_dark_strokes() {
    let levels = texture();
    assert_eq!(levels, texture(), "fixed seed");
    let base = &levels[0];
    let mean = base.iter().map(|value| u32::from(*value)).sum::<u32>() / 65_536;
    assert!((115..=141).contains(&mean), "on average it stays neutral grey: {mean}");
    assert!(base.iter().any(|value| *value < 80) && base.iter().any(|value| *value > 176));
    assert!(levels[8][0].abs_diff(128) < 16);
}

#[test]
fn a_stroke_that_leaves_one_side_comes_back_from_the_other() {
    let side = 16;
    let mut canvas = vec![NEUTRAL; side * side];
    let stroke =
        Stroke { start: [15.5, 10.0], bend: 0.0, length: 10.0, width: 3.0, target: 255.0, strength: 1.0 };
    stroke.paint(&mut canvas, side);
    assert_eq!(canvas[12 * side + 15], 255.0, "inside the brush stroke");
    assert_eq!(canvas[12 * side], 255.0, "comes back in from the left");
    assert_eq!(canvas[2 * side + 15], 255.0, "comes back in from the top");
    assert_eq!(canvas[5 * side + 8], NEUTRAL, "far away it does not touch");
}

#[test]
fn a_smaller_version_averages_four_pixels() {
    let levels = mipmaps(vec![0, 4, 8, 13], 2);
    assert_eq!(levels, [vec![0, 4, 8, 13], vec![6]]);
}

#[test]
fn greys_stay_between_black_and_white() {
    assert_eq!(grey(-3.0), 0);
    assert_eq!(grey(300.0), 255);
    assert_eq!(grey(127.6), 128);
}

#[test]
fn a_point_measures_from_the_nearest_piece_even_of_a_still_stroke() {
    assert_eq!(polyline_distance(&[[0.0, 0.0], [0.0, 0.0]], [3.0, 4.0]), 5.0);
    assert_eq!(polyline_distance(&[[0.0, 0.0], [0.0, 10.0], [10.0, 10.0]], [5.0, 12.0]), 2.0);
}

#[test]
fn the_generator_is_the_one_of_park_and_miller() {
    let mut random = Random(7);
    assert_eq!(random.next(), 117_649.0 / 2_147_483_647.0);
    assert_eq!(random.0, 117_649);
}
