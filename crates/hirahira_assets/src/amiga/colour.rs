//! Colours: 8-bit sRGB, linear light and Oklab, the space where distances resemble those the eye
//! sees. Reductions are done in linear light, colour choices in Oklab.

/// A colour in sRGB with 8 bits per channel.
pub type Rgb = [u8; 3];

/// A colour in Oklab: lightness and two hue axes.
pub type Lab = [f32; 3];

/// The linear value of an sRGB channel from 0 to 1.
#[must_use]
pub fn to_linear(value: f32) -> f32 {
    if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
}

/// The sRGB channel from 0 to 1 of a linear value.
#[must_use]
pub fn from_linear(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.003_130_8 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 }
}

/// The 8-bit colour in linear light.
#[must_use]
pub fn linear(rgb: Rgb) -> [f32; 3] {
    rgb.map(|channel| to_linear(f32::from(channel) / 255.0))
}

/// The colour in linear light as 8 bits, rounded.
#[must_use]
pub fn rgb(linear: [f32; 3]) -> Rgb {
    linear.map(|channel| byte(from_linear(channel)))
}

/// A value from 0 to 1 in a byte, rounded.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "between 0 and 255")]
pub fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A colour in linear light as Oklab.
#[must_use]
#[allow(clippy::many_single_char_names, reason = "the names of the Oklab formulas")]
pub fn oklab([r, g, b]: [f32; 3]) -> Lab {
    let l = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// An Oklab colour in linear light.
#[must_use]
#[allow(clippy::many_single_char_names, reason = "the names of the Oklab formulas")]
pub fn from_oklab([lightness, a, b]: Lab) -> [f32; 3] {
    let l = lightness + 0.396_337_78 * a + 0.215_803_76 * b;
    let m = lightness - 0.105_561_346 * a - 0.063_854_17 * b;
    let s = lightness - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l, m, s) = (l * l * l, m * m * m, s * s * s);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

/// An 8-bit colour as Oklab.
#[must_use]
pub fn lab(rgb: Rgb) -> Lab {
    oklab(linear(rgb))
}

/// An Oklab colour as 8 bits.
#[must_use]
pub fn rgb_of(lab: Lab) -> Rgb {
    rgb(from_oklab(lab))
}

/// The square of the distance between two Oklab colours.
#[must_use]
pub fn distance(first: Lab, second: Lab) -> f32 {
    let [a, b, c] = [first[0] - second[0], first[1] - second[1], first[2] - second[2]];
    a * a + b * b + c * c
}

/// The index of the colour in `palette` nearest to `colour`; the first one, on a tie. Zero if the
/// palette is empty.
#[must_use]
pub fn nearest(palette: &[Lab], colour: Lab) -> usize {
    let mut best = (0, f32::INFINITY);
    for (index, candidate) in palette.iter().enumerate() {
        let gap = distance(*candidate, colour);
        if gap < best.1 {
            best = (index, gap);
        }
    }
    best.0
}

/// The colour between `from` and `to`: `t` goes from 0 to 1.
#[must_use]
pub fn mix(from: Lab, to: Lab, t: f32) -> Lab {
    [0, 1, 2].map(|axis| from[axis] + (to[axis] - from[axis]) * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_goes_through_oklab_and_back_unchanged() {
        for colour in [[0, 0, 0], [255, 255, 255], [173, 5, 73], [87, 158, 223], [12, 200, 3]] {
            assert_eq!(rgb_of(lab(colour)), colour);
        }
    }

    #[test]
    fn white_is_bright_and_neutral_in_oklab() {
        let [lightness, a, b] = lab([255, 255, 255]);
        assert!((lightness - 1.0).abs() < 1e-3);
        assert!(a.abs() < 1e-3 && b.abs() < 1e-3);
    }

    #[test]
    fn dark_values_stay_on_the_straight_part_of_the_srgb_curve() {
        assert!((to_linear(0.02) - 0.02 / 12.92).abs() < 1e-7);
        assert!((from_linear(0.001) - 0.012_92).abs() < 1e-6);
        assert!((from_linear(2.0) - 1.0).abs() < 1e-6, "light beyond white stays white");
    }

    #[test]
    fn the_nearest_colour_is_the_closest_and_the_first_on_a_tie() {
        let palette = [lab([0, 0, 0]), lab([255, 255, 255]), lab([255, 255, 255])];
        assert_eq!(nearest(&palette, lab([250, 250, 250])), 1);
        assert_eq!(nearest(&palette, lab([10, 10, 10])), 0);
        assert_eq!(nearest(&[], lab([10, 10, 10])), 0);
    }

    #[test]
    fn a_mix_goes_from_one_colour_to_the_other() {
        let (black, white) = (lab([0, 0, 0]), lab([255, 255, 255]));
        assert!(distance(mix(black, white, 0.0), black) < 1e-12);
        assert!(distance(mix(black, white, 1.0), white) < 1e-12);
        assert!((mix(black, white, 0.5)[0] - 0.5 * white[0]).abs() < 1e-6);
    }
}
