//! The score digits: seven segments, but each one is a brush stroke that starts at one end and
//! reaches the other (ADR 0016). The shape stays that of the display, which is recognised at once.

/// The lit segments for each digit: a (top), b, c (right), d (bottom), e, f (left), g (centre).
const DIGITS: [u8; 10] = [
    0b011_1111, 0b000_0110, 0b101_1011, 0b100_1111, 0b110_0110, 0b110_1101, 0b111_1101, 0b000_0111,
    0b111_1111, 0b110_1111,
];
/// Where each segment starts and ends in the digit's square, in the order a, b, c, d, e, f, g:
/// from left to right and from top to bottom, as one writes.
const SEGMENTS: [([f32; 2], [f32; 2]); 7] = [
    ([0.0, 0.0], [1.0, 0.0]),
    ([1.0, 0.0], [1.0, 0.5]),
    ([1.0, 0.5], [1.0, 1.0]),
    ([0.0, 1.0], [1.0, 1.0]),
    ([0.0, 0.5], [0.0, 1.0]),
    ([0.0, 0.0], [0.0, 0.5]),
    ([0.0, 0.5], [1.0, 0.5]),
];
/// Width of a digit relative to the height.
const WIDTH: f32 = 0.5;
/// Space between the digits relative to the height.
const GAP: f32 = 0.34;
/// How far the digit leans to the right at the top, relative to the height.
const SKEW: f32 = 0.06;
/// How much the strokes shorten at each end, relative to the height: negative, so they lengthen and
/// overlap at the corners like the strokes of a brush.
const INSET: f32 = -0.03;
/// How far the horizontal strokes rise towards the right, relative to the height.
const RISE: f32 = 0.035;

/// A lit segment: a stroke from `from` to `to`, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// Where the brush starts.
    pub from: [f32; 2],
    /// Where it ends.
    pub to: [f32; 2],
    /// Whether it is horizontal.
    pub across: bool,
}

/// The decimal digits of `value`, from the first, without the zeros in front: from one to ten.
pub fn decimal(value: u32) -> impl ExactSizeIterator<Item = u8> + Clone {
    let mut digits = [0; 10];
    let mut count = 0;
    let mut rest = value;
    for digit in digits.iter_mut().rev() {
        *digit = u8::try_from(rest % 10).unwrap_or(0);
        count += 1;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    digits.into_iter().skip(digits.len() - count)
}

/// The strokes of `value`, written centred on `centre` starting from the top `top`, `height` tall,
/// given one by one to `line`.
pub fn lines(value: u32, (centre, top): (f32, f32), height: f32, mut line: impl FnMut(Line)) {
    let digits = decimal(value);
    let count = u16::try_from(digits.len()).map_or(0.0, f32::from);
    let advance = (WIDTH + GAP) * height;
    let total = count * advance - GAP * height;
    for (position, digit) in (0_u16..).zip(digits) {
        let left = centre - total / 2.0 + f32::from(position) * advance;
        let place = |[x, y]: [f32; 2]| [left + (x * WIDTH + (1.0 - y) * SKEW) * height, top + y * height];
        let lit = DIGITS[usize::from(digit)];
        for (segment, (from, to)) in SEGMENTS.into_iter().enumerate() {
            if lit & (1 << segment) == 0 {
                continue;
            }
            let (from, to) = (place(from), place(to));
            let across = (from[1] - to[1]).abs() < f32::EPSILON;
            let length = (to[0] - from[0]).hypot(to[1] - from[1]);
            let step =
                [(to[0] - from[0]) / length * INSET * height, (to[1] - from[1]) / length * INSET * height];
            let rise = if across { RISE * height } else { 0.0 };
            line(Line {
                from: [from[0] + step[0], from[1] + step[1]],
                to: [to[0] - step[0], to[1] - step[1] - rise],
                across,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(left: f32, right: f32) -> bool {
        (left - right).abs() < 1e-4
    }

    /// The strokes of `value`, gathered.
    fn lines(value: u32, place: (f32, f32), height: f32) -> Vec<Line> {
        let mut lines = Vec::new();
        super::lines(value, place, height, |line| lines.push(line));
        lines
    }

    #[test]
    fn a_number_has_its_decimal_digits_without_zeros_in_front() {
        assert_eq!(decimal(0).collect::<Vec<_>>(), [0]);
        assert_eq!(decimal(1840).collect::<Vec<_>>(), [1, 8, 4, 0]);
        assert_eq!(decimal(u32::MAX).collect::<Vec<_>>(), [4, 2, 9, 4, 9, 6, 7, 2, 9, 5]);
    }

    #[test]
    fn eight_lights_every_segment_as_a_stroke_written_left_to_right_and_downwards() {
        let lines = lines(8, (0.0, 0.0), 10.0);
        assert_eq!(lines.len(), 7);
        for line in &lines {
            if line.across {
                assert!(line.to[0] > line.from[0], "towards the right: {line:?}");
            } else {
                assert!(line.to[1] > line.from[1], "downwards: {line:?}");
            }
        }
        assert_eq!(lines.iter().filter(|line| line.across).count(), 3);
    }

    #[test]
    fn each_digit_lights_its_own_segments() {
        let counts: Vec<_> = (0..10).map(|digit| lines(digit, (0.0, 0.0), 10.0).len()).collect();
        assert_eq!(counts, [6, 2, 5, 5, 4, 5, 6, 3, 7, 6]);
    }

    #[test]
    fn a_number_is_centred_on_its_place() {
        let lines = lines(11, (100.0, 3.0), 10.0);
        assert_eq!(lines.len(), 4);
        // Two digits 5 wide with 3.4 of space, that is 13.4 in all: the one sits on the right side.
        assert!(close(lines[2].from[0] - lines[0].from[0], 8.4));
        let first_right = 100.0 - 13.4 / 2.0 + 5.0;
        // The stroke leans slightly: the step that shortens it also shifts the x a little.
        assert!((lines[0].from[0] - (first_right + SKEW * 10.0)).abs() < 0.05);
        assert!((lines[0].from[1] - (3.0 + INSET * 10.0)).abs() < 0.01);
    }

    #[test]
    fn strokes_overlap_at_the_corners_and_lean_like_handwriting() {
        let top = lines(7, (0.0, 0.0), 10.0)[0];
        assert!(top.across);
        assert!(close(top.from[1], 0.0));
        assert!(close(top.to[1], -RISE * 10.0), "the horizontal rises towards the right");
        let total = WIDTH * 10.0;
        assert!(close(top.from[0], -total / 2.0 + SKEW * 10.0 + INSET * 10.0));
        assert!(close(top.to[0], total / 2.0 + SKEW * 10.0 - INSET * 10.0));
        let right_lower = lines(7, (0.0, 0.0), 10.0)[2];
        assert!(right_lower.to[0] < right_lower.from[0], "lower down the digit leans less");
    }
}
