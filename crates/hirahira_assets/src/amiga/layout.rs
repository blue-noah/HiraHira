//! The layout of the Amiga screen: the field, the kakejiku around it and the ema beside it.
//!
//! The file is one for two crates: `hirahira_assets` draws kakejiku and ema into the painting with
//! it, and the game (`amiga/hirahira-amiga`, which includes it with `#[path]`) places flowers,
//! previews and score with it. That is why it uses only `core`, and integers in screen pixels.
//!
//! The screen is PAL hires interlaced, 640 × 512: it has the same ratio as 320 × 256, so a pixel
//! is 16/15 of its height wide and the painting fills a 4:3 monitor. The cells are 48 pixels wide
//! and 40 tall, and the flower, 40 × 40, sits in the centre, with 4 empty pixels on each side
//! ([`FLOWER_INSET`]): so between two flowers side by side there is always room for a mid-line
//! sprite bank switch, on the copper's 8-pixel grid. The field of 6 × 12 cells measures
//! 288 × 480, with 16 rows above and below for the silk and the rods of the kakejiku; the ema is
//! on the right, as in the desktop game. The field starts at x = 128, on a word, and each cell
//! sits in three whole words ([`FIELD`]).
//!
//! The measurements of the 320 × 256 lores with 20-pixel cells, of 15 December 2026, are found
//! here doubled: the hairlines are two pixels, so that in interlace a single line does not flicker.

/// A rectangle in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    /// The x on the left.
    pub x: i16,
    /// The y at the top.
    pub y: i16,
    /// Width.
    pub width: i16,
    /// Height.
    pub height: i16,
}

impl Rect {
    /// The x just past the right edge.
    #[must_use]
    pub const fn right(&self) -> i16 {
        self.x + self.width
    }

    /// The y just below the bottom edge.
    #[must_use]
    pub const fn bottom(&self) -> i16 {
        self.y + self.height
    }

    /// True if the point is inside.
    #[must_use]
    pub const fn contains(&self, x: i16, y: i16) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

/// The width of the screen.
pub const SCREEN_WIDTH: i16 = 640;
/// The height of the PAL interlaced screen.
pub const SCREEN_HEIGHT: i16 = 512;

/// The thickness of the hairlines and the rims: two pixels, two frame rows, one per field.
pub const LINE: i16 = 2;
/// The width of a field cell: three words.
pub const CELL_WIDTH: i16 = 48;
/// The height of a field cell.
pub const CELL_HEIGHT: i16 = 40;
/// The side of a flower, in the cells, in the sprites and in the previews.
pub const FLOWER: i16 = 40;
/// How many pixels the flower sits to the right of the left rim of its cell: in the centre.
pub const FLOWER_INSET: i16 = (CELL_WIDTH - FLOWER) / 2;
/// The field: 6 × 12 cells, with 16 rows above and below.
pub const FIELD: Rect = Rect { x: 128, y: 16, width: 6 * CELL_WIDTH, height: 12 * CELL_HEIGHT };

/// The gold hairline around the field, two pixels wide: the outer edge.
pub const HAIRLINE: Rect = grow(FIELD, LINE, LINE);
/// The silk of the kakejiku: the outer edge. Between the hairline and the edge, 10 pixels on the
/// sides and 6 above and below.
pub const SILK: Rect = grow(HAIRLINE, 10, 6);
/// The rod at the top, lacquered: it sticks out two pixels from the silk and reaches the top of the screen.
pub const ROD: Rect = Rect { x: SILK.x - LINE, y: 0, width: SILK.width + 2 * LINE, height: SILK.y };
/// The roller at the bottom, lacquered like the rod, down to the bottom of the screen.
pub const ROLLER: Rect = Rect {
    x: SILK.x - LINE,
    y: SILK.bottom(),
    width: SILK.width + 2 * LINE,
    height: SCREEN_HEIGHT - SILK.bottom(),
};
/// The knobs at the ends of the roller.
pub const KNOBS: [Rect; 2] = [
    Rect { x: ROLLER.x - 8, y: ROLLER.y, width: 8, height: ROLLER.height },
    Rect { x: ROLLER.right(), y: ROLLER.y, width: 8, height: ROLLER.height },
];

/// The plants of the garden at the foot of the field (ADR 0041): one per column.
pub const PLANTS: usize = 6;
/// The side of a plant.
pub const PLANT: i16 = 16;

/// The corner of plant `slot`: under the middle of its column, on the silk and the roller below the
/// field, down to the bottom of the screen. Its x is on a word of the planes.
#[must_use]
pub const fn plant(slot: i16) -> (i16, i16) {
    (FIELD.x + slot * CELL_WIDTH + (CELL_WIDTH - PLANT) / 2, SCREEN_HEIGHT - PLANT)
}

/// The ema, from the tip of the roof to the bottom, as on the desktop.
pub const EMA: Rect = Rect { x: FIELD.right() + 26, y: FIELD.y, width: 140, height: 188 };
/// The height of the gabled roof, from the tip to the eaves.
pub const EMA_ROOF: i16 = 22;
/// The hole for the cord: the centre.
pub const EMA_HOLE: (i16, i16) = (EMA.x + EMA.width / 2, EMA.y + 14);
/// The carved niches for the next two pairs: the first higher, the second lower, like the
/// desktop's seats. Each has two cells and four pixels of rim on each side, two of shadow and two
/// of light. The previews start 8 and 0 bits from a word: a flower row sits in three words, as in
/// the field.
pub const NICHES: [Rect; 2] = [
    Rect { x: EMA.x + 10, y: EMA.y + EMA_ROOF + 8, width: FLOWER + 4 * LINE, height: 2 * FLOWER + 4 * LINE },
    Rect { x: EMA.x + 82, y: EMA.y + EMA_ROOF + 16, width: FLOWER + 4 * LINE, height: 2 * FLOWER + 4 * LINE },
];
/// Where the cell of the upper flower of each preview sits; the lower one is one cell further down.
pub const PREVIEWS: [(i16, i16); 2] =
    [(NICHES[0].x + 2 * LINE, NICHES[0].y + 2 * LINE), (NICHES[1].x + 2 * LINE, NICHES[1].y + 2 * LINE)];
/// The washi paper of the score.
pub const LABEL: Rect = Rect { x: EMA.x + 8, y: NICHES[1].bottom() + 8, width: EMA.width - 16, height: 36 };
/// The height of the brushed score digits.
pub const DIGIT_HEIGHT: i16 = 28;
/// The score: the centre of the line and the top of the digits.
pub const SCORE: (i16, i16) = (LABEL.x + LABEL.width / 2, LABEL.y + (LABEL.height - DIGIT_HEIGHT) / 2);
/// The parts of the ema that change, the niches and the paper, to recompose when the previews or
/// the score change: widened to words, from x = 448 to 576, eight words that are four long
/// words.
pub const EMA_CHANGING: Rect = Rect {
    x: LABEL.x / 16 * 16,
    y: NICHES[0].y,
    width: (LABEL.right() + 15) / 16 * 16 - LABEL.x / 16 * 16,
    height: LABEL.bottom() - NICHES[0].y,
};

/// The rectangle widened by `side` pixels on the left and right and by `end` above and below.
#[must_use]
pub const fn grow(rect: Rect, side: i16, end: i16) -> Rect {
    Rect { x: rect.x - side, y: rect.y - end, width: rect.width + 2 * side, height: rect.height + 2 * end }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn inside(inner: Rect, outer: Rect) -> bool {
        inner.x >= outer.x
            && inner.y >= outer.y
            && inner.right() <= outer.right()
            && inner.bottom() <= outer.bottom()
    }

    #[test]
    fn the_field_has_sixteen_rows_above_and_below_and_starts_on_a_word() {
        assert_eq!((FIELD.x, FIELD.y, FIELD.width, FIELD.height), (128, 16, 288, 480));
        assert_eq!(SCREEN_HEIGHT - FIELD.bottom(), 16);
        assert_eq!(FIELD.x % 16, 0);
        // Each column starts on a word, and the flower 4 pixels further on.
        assert!((0..6).all(|column| (FIELD.x + column * CELL_WIDTH) % 16 == 0));
        assert_eq!((FLOWER, FLOWER_INSET, CELL_HEIGHT), (40, 4, 40));
    }

    #[test]
    fn the_scroll_fills_the_rows_above_and_below_the_field() {
        assert_eq!((ROD.y, ROD.bottom()), (0, SILK.y));
        assert_eq!((ROLLER.y, ROLLER.bottom()), (SILK.bottom(), SCREEN_HEIGHT));
        assert_eq!(HAIRLINE.bottom(), FIELD.bottom() + LINE);
        assert_eq!((FIELD.x - SILK.x, SILK.right() - FIELD.right()), (12, 12));
        assert_eq!((SILK.x, SILK.y, SILK.width, SILK.height), (116, 8, 312, 496));
        assert!(KNOBS[0].x >= 0 && KNOBS[1].right() < EMA.x);
    }

    #[test]
    fn the_plants_stand_below_the_field_each_on_a_word() {
        for slot in 0..6 {
            let (x, y) = plant(slot);
            assert_eq!((x % 16, y), (0, FIELD.bottom()));
            assert_eq!(x + PLANT / 2, FIELD.x + slot * CELL_WIDTH + CELL_WIDTH / 2);
        }
    }

    #[test]
    fn the_ema_holds_its_niches_the_paper_and_the_score() {
        assert_eq!((EMA.x, EMA.y, EMA.width, EMA.height), (442, 16, 140, 188));
        assert!(EMA.x > SILK.right() && EMA.right() <= SCREEN_WIDTH);
        assert_eq!(PREVIEWS, [(456, 50), (528, 58)]);
        assert_eq!((LABEL.x, LABEL.y, LABEL.width, LABEL.height), (450, 150, 124, 36));
        assert_eq!(SCORE, (512, 154));
        for niche in NICHES {
            assert!(inside(niche, EMA));
            assert!(niche.y >= EMA.y + EMA_ROOF);
            assert!(inside(niche, EMA_CHANGING));
        }
        for (x, y) in PREVIEWS {
            let pair = Rect { x, y, width: FLOWER, height: 2 * FLOWER };
            assert!(NICHES.iter().any(|niche| inside(pair, *niche)));
            assert!((x - EMA_CHANGING.x) % 16 + FLOWER <= 48, "the row fits in three words");
        }
        assert_eq!((EMA_CHANGING.x, EMA_CHANGING.right()), (448, 576));
        assert_eq!(EMA_CHANGING.width % 32, 0, "whole long words");
        assert!(inside(LABEL, EMA) && inside(LABEL, EMA_CHANGING));
        assert!(SCORE.1 >= LABEL.y && SCORE.1 + DIGIT_HEIGHT <= LABEL.bottom());
        assert!(LABEL.contains(SCORE.0, SCORE.1));
        assert!(!LABEL.contains(LABEL.right(), LABEL.y) && !LABEL.contains(LABEL.x, LABEL.y - 1));
        assert!(EMA.contains(EMA_HOLE.0, EMA_HOLE.1));
    }
}
