//! Le cifre del punteggio, disegnate a sette segmenti.

use crate::layout::Rect;

/// I segmenti accesi per ogni cifra: a (alto), b, c (destra), d (basso), e, f (sinistra), g (centro).
const DIGITS: [u8; 10] = [
    0b011_1111, 0b000_0110, 0b101_1011, 0b100_1111, 0b110_0110, 0b110_1101, 0b111_1101, 0b000_0111,
    0b111_1111, 0b110_1111,
];
/// Larghezza di una cifra rispetto all'altezza.
const WIDTH: f32 = 0.55;
/// Spessore di un segmento rispetto all'altezza.
const THICKNESS: f32 = 0.12;
/// Spazio tra le cifre rispetto all'altezza.
const GAP: f32 = 0.2;

/// I rettangoli dei segmenti di `value`, scritto da `(x, y)` (in alto a sinistra) alto `height`.
pub fn segments(value: u32, (x, y): (f32, f32), height: f32) -> Vec<Rect> {
    let mut rects = Vec::new();
    let text = value.to_string();
    let advance = (WIDTH + GAP) * height;
    for (position, digit) in (0_u16..).zip(text.bytes()) {
        let left = x + f32::from(position) * advance;
        let lit = DIGITS[usize::from(digit - b'0')];
        for (segment, rect) in shapes(left, y, height).into_iter().enumerate() {
            if lit & (1 << segment) != 0 {
                rects.push(rect);
            }
        }
    }
    rects
}

/// I sette segmenti di una cifra, nell'ordine a, b, c, d, e, f, g.
fn shapes(x: f32, y: f32, height: f32) -> [Rect; 7] {
    let width = WIDTH * height;
    let thick = THICKNESS * height;
    let half = height / 2.0;
    let across = |top| Rect { x, y: top, width, height: thick };
    let down = |left, top| Rect { x: left, y: top, width: thick, height: half };
    let right = x + width - thick;
    [
        across(y),
        down(right, y),
        down(right, y + half),
        across(y + height - thick),
        down(x, y + half),
        down(x, y),
        across(y + half - thick / 2.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(left: Rect, right: Rect) -> bool {
        [left.x - right.x, left.y - right.y, left.width - right.width, left.height - right.height]
            .iter()
            .all(|difference| difference.abs() < 1e-4)
    }

    #[test]
    fn eight_lights_every_segment() {
        let rects = segments(8, (0.0, 0.0), 10.0);
        assert_eq!(rects.len(), 7);
        let expected = [
            Rect { x: 0.0, y: 0.0, width: 5.5, height: 1.2 },
            Rect { x: 4.3, y: 0.0, width: 1.2, height: 5.0 },
            Rect { x: 4.3, y: 5.0, width: 1.2, height: 5.0 },
            Rect { x: 0.0, y: 8.8, width: 5.5, height: 1.2 },
            Rect { x: 0.0, y: 5.0, width: 1.2, height: 5.0 },
            Rect { x: 0.0, y: 0.0, width: 1.2, height: 5.0 },
            Rect { x: 0.0, y: 4.4, width: 5.5, height: 1.2 },
        ];
        for (rect, expected) in rects.into_iter().zip(expected) {
            assert!(same(rect, expected), "{rect:?} invece di {expected:?}");
        }
    }

    #[test]
    fn each_digit_lights_its_own_segments() {
        let counts: Vec<_> = (0..10).map(|digit| segments(digit, (0.0, 0.0), 10.0).len()).collect();
        assert_eq!(counts, [6, 2, 5, 5, 4, 5, 6, 3, 7, 6]);
        let one = segments(1, (0.0, 0.0), 10.0);
        assert!(one.iter().all(|rect| (rect.x - 4.3).abs() < 1e-4));
    }

    #[test]
    fn digits_follow_one_another() {
        let rects = segments(11, (2.0, 3.0), 10.0);
        assert_eq!(rects.len(), 4);
        assert!((rects[2].x - rects[0].x - 7.5).abs() < 1e-4);
        assert!((rects[0].y - 3.0).abs() < 1e-4);
    }
}
