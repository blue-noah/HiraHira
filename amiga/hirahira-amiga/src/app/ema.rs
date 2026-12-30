//! The parts of the ema that change, the previews and the score, and their blits.

use crate::assets;
use crate::blitter::{Blit, Cookie, Source, Spot, Surface};
use crate::formats::Metrics;
use crate::look::{self, DIGIT_HEIGHT, EMA_CHANGING, FIELD, LABEL, Placed, SCORE};

use super::canvas::Canvas;
use super::images::cookie_index;

/// What is in the ema: the previews and the score.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Ema {
    previews: [Option<Placed>; 4],
    score: u32,
}

impl Ema {
    pub(super) fn of(sprites: &[Placed], score: u32) -> Self {
        let mut previews = [None; 4];
        let outside = sprites.iter().filter(|placed| placed.x >= FIELD.right());
        for (slot, placed) in previews.iter_mut().zip(outside) {
            *slot = Some(*placed);
        }
        Self { previews, score }
    }

    /// Only what is seen in part `part` of the ema ([`EMA_PARTS`]).
    pub(super) const fn part(self, part: usize) -> Self {
        if part == 0 { Self { score: 0, ..self } } else { Self { previews: [None; 4], ..self } }
    }
}

/// Everything the ema comes from: the score and the flowers of the next two pairs, by place. On
/// the stock A1200 redoing the ema and comparing it cost 0.8 ms per draw, and it changes only with
/// every new pair and every point.
pub(super) type EmaKey = (u32, [Option<(u8, u8)>; 2]);

/// The two parts of the ema that change, in screen rows: the niches with the previews, which
/// change with every new pair, and the paper with the score. They are redone one at a time.
pub(super) const EMA_PARTS: [(i16, i16); 2] = [(EMA_CHANGING.y, LABEL.y), (LABEL.y, EMA_CHANGING.bottom())];

/// The parts of the ema that change, in chunky.
#[allow(clippy::cast_sign_loss, reason = "positive sizes (layout tests)")]
pub(super) const EMA_WIDTH: usize = EMA_CHANGING.width as usize;
#[allow(clippy::cast_sign_loss, reason = "positive sizes (layout tests)")]
pub(super) const EMA_ROWS: usize = EMA_CHANGING.height as usize;

/// The blits of ema `ema` in the back buffer: copied from the one shown, or redone from the
/// painting below, with the previews and the score digits on top. The surfaces: back, front, the
/// painting under the ema.
pub(super) fn ema_blits(
    ema: &Ema,
    part: usize,
    source: Source,
    (back, front, under): (Surface, Surface, Surface),
    canvas: &Canvas,
    mut push: impl FnMut(Blit),
) {
    let (part_top, part_bottom) = EMA_PARTS[part];
    let x = usize::from(EMA_CHANGING.x.cast_unsigned());
    let (y, rows) =
        (usize::from(part_top.cast_unsigned()), usize::from((part_bottom - part_top).cast_unsigned()));
    let target = Spot { surface: back, word: x / 16, y };
    let all = (0xFFFF, 0xFFFF);
    if source == Source::Front {
        push(Blit::copy(Spot { surface: front, ..target }, target, EMA_WIDTH / 16, rows, all));
        return;
    }
    let below = usize::from((part_top - EMA_CHANGING.y).cast_unsigned());
    push(Blit::copy(Spot { surface: under, word: 0, y: below }, target, EMA_WIDTH / 16, rows, all));
    // An image in the ema at corner (`x`, `y`) of the screen: clipped above and below.
    let mut put = |cookie: &Cookie, (x, y): (i16, i16)| {
        let (Ok(x), top) = (usize::try_from(x), isize::from(y)) else {
            return;
        };
        let first = (isize::from(part_top) - top).max(0).cast_unsigned();
        let bottom = (isize::from(part_bottom) - top).min(isize::from(cookie.rows.cast_signed()));
        let Ok(bottom) = usize::try_from(bottom) else {
            return;
        };
        if bottom <= first || cookie.words == 0 {
            return;
        }
        let to = Spot { surface: back, word: x / 16, y: (top.cast_unsigned()) + first };
        #[allow(clippy::cast_possible_truncation, reason = "from 0 to 15")]
        push(Blit::cookie(cookie, first, bottom - first, to, (x % 16) as u16));
    };
    for placed in ema.previews.iter().flatten() {
        if let Some(index) = cookie_index(placed.sprite) {
            put(&canvas.cookies[index], (placed.x, placed.y));
        }
    }
    if part == 0 {
        return;
    }
    let Some(metrics) = Metrics::parse(assets::metrics()) else {
        return;
    };
    let mut buffer = [0; 10];
    let text = look::digits(ema.score, &mut buffer);
    let centre = u32::from(SCORE.0.cast_unsigned()) * 16;
    let mut pen = centre.saturating_sub(metrics.width(text) / 2);
    // The top of the digits is `baseline - DIGIT_HEIGHT` rows below the top of the cell.
    let raise = metrics.baseline.saturating_sub(DIGIT_HEIGHT.cast_unsigned());
    for &character in text {
        let Some((_, advance)) = metrics.glyph(character) else {
            continue;
        };
        let x = i16::try_from((pen + 8) / 16).unwrap_or(0) - metrics.origin.cast_signed();
        if let Some(cookie) =
            character.checked_sub(b'0').and_then(|digit| canvas.digit_cookies.get(usize::from(digit)))
        {
            put(cookie, (x, SCORE.1 - raise.cast_signed()));
        }
        pen += u32::from(advance);
    }
}
