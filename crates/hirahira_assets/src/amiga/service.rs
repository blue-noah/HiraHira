//! The words and digits of the service ema, the Amiga's debug tablet: EB Garamond pre-rendered
//! here, so that the game carries neither the font nor a rasteriser.
//!
//! **The letters** are drawn by [`font`](super::font), like the fonts of the assets: the variable
//! EB Garamond (`assets/fonts/EBGaramond-wght.ttf`, OFL) at the weight of each size, 600 up to 14
//! px, 500 at 16 and 18 px, 400 from 24 px ([`font::weight`]), filled with 8 × 8 samples per pixel,
//! squeezed by 15/16 like every Amiga asset and filtered vertically with [1, 6, 1] / 8, so that no
//! detail is one line tall and flickers when interlaced. Each pixel takes the ink tone whose share
//! of ink is nearest to its coverage, and a role of one colour draws where the ink draws
//! ([`tone`]). Nothing is smaller than 14 px.
//!
//! **The file** `service.hhe`, all numbers big-endian:
//!
//! | bytes | content |
//! |-------|---------|
//! | 0     | `HHSE` |
//! | 4     | version, 1, and how many pieces, 16 bits each |
//! | 8     | the pieces, one after the other |
//!
//! A piece: the size in pixels per em and the roles (a byte each), the advance in sixteenths of a
//! pixel, the left and top of the masks from the pen on the baseline (signed), their words per row
//! and rows, the length of the text in UTF-8 and the text, a zero if that is odd; then, for each
//! role it has in the order of [`Role::ALL`], its masks of rows × words, the high bit on the left:
//! two for [`Role::Ink`] (the full ink, then the ink at 2/3), one for the others.

use super::font::{self, Font, Style};

/// The smallest size: below it the letters of a hires screen fall apart.
pub const SMALLEST: u8 = 14;

/// How a piece is written on the washi paper, with which of the tablet's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The full ink, colour 0, and the ink at 2/3, colour 1, where it is nearer.
    Ink,
    /// The ink at 2/3 alone, colour 1: the labels.
    Faded,
    /// The dark ice, colour 23: what goes past a limit.
    Warning,
}

impl Role {
    /// The roles, in the order of the file.
    pub const ALL: [Self; 3] = [Self::Ink, Self::Faded, Self::Warning];

    /// The bit of the role in a piece.
    #[must_use]
    pub const fn bit(self) -> u8 {
        match self {
            Self::Ink => 1,
            Self::Faded => 2,
            Self::Warning => 4,
        }
    }

    /// The masks of the role: two for [`Role::Ink`], the full ink and the ink at 2/3, one for the
    /// others.
    #[must_use]
    pub const fn masks(self) -> usize {
        match self {
            Self::Ink => 2,
            Self::Faded | Self::Warning => 1,
        }
    }
}

/// A piece of text: its words, its size and its roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    /// The text.
    pub text: &'static str,
    /// Pixels per em.
    pub size: u8,
    /// The roles, as [`Role::bit`].
    pub roles: u8,
}

const INK: u8 = 1;
const FADED: u8 = 2;
const WARNING: u8 = 4;

const fn piece(text: &'static str, size: u8, roles: u8) -> Piece {
    Piece { text, size, roles }
}

/// The digits and the decimal comma at `size`, with `roles`.
const fn figures(size: u8, roles: u8) -> [Piece; 11] {
    let texts = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", ","];
    let mut pieces = [piece("", size, roles); 11];
    let mut at = 0;
    while at < 11 {
        pieces[at].text = texts[at];
        at += 1;
    }
    pieces
}

/// The words of the tablet in the order the game names them (`amiga/hirahira-amiga/src/service.rs`):
/// the figures at 38, 18, 16 and 14 px, then the words.
#[must_use]
pub fn pieces() -> Vec<Piece> {
    let mut pieces = Vec::new();
    pieces.extend(figures(38, INK | WARNING));
    pieces.extend(figures(18, INK | WARNING));
    pieces.extend(figures(16, INK));
    pieces.extend(figures(14, INK | FADED | WARNING));
    pieces.push(piece(".", 14, FADED));
    pieces.push(piece("/", 14, INK | FADED));
    for word in ["fps", "calma", "fioritura", "petali", "stagione"] {
        pieces.push(piece(word, 16, INK));
    }
    let labels = [
        "su 50",
        "momento",
        "ms per campo",
        "20",
        " media",
        "peggiore ",
        "campi saltati, ultimi 10 s",
        "costo per parte, ms",
        " su 20",
        "gioco",
        "disegno",
        "sprite",
        "colori",
        "suono",
        "altro",
        " · copie ",
        " · tardi ",
        "petali in volo ",
        "/16",
        "Paula ",
        "/4",
        "Chip libera ",
        " KB",
        "pila ",
        " · ",
        "Kick ",
        "AROS",
        "640×512i",
        "68EC020",
        "68020",
        "68030",
        "68040",
        "68060",
    ];
    pieces.extend(labels.map(|label| piece(label, SMALLEST, FADED)));
    pieces
}

/// The coverage of a line of text, from 0 to 1, in a box that holds every pixel a role draws.
#[derive(Clone, Debug, PartialEq)]
pub struct Coverage {
    /// The left of the box from the pen.
    pub left: i16,
    /// The top of the box from the baseline.
    pub top: i16,
    /// The width of the box.
    pub width: usize,
    /// The height of the box.
    pub height: usize,
    /// The coverage, row by row.
    pub values: Vec<f32>,
    /// The advance of the line, in pixels.
    pub advance: f32,
}

/// The coverage of `text` at `size` pixels per em, the pen at 0 on the baseline, without kerning,
/// filtered vertically ([`font::line`], [`font::Coverage::soften`]). Characters the font does not
/// have are skipped.
#[must_use]
pub fn coverage(text: &str, size: u8) -> Coverage {
    let font = Font::garamond(Style::new(u16::from(size)));
    let line = font::line(&font, text).soften();
    let advance = text.chars().map(|character| font.advance(character)).sum();
    let ((_, _), (origin, baseline)) = font.style().cell();
    // The pixels some role draws: the ink at 2/3 is the lightest.
    let drawn =
        |x: usize, y: usize| font::tone(line.values[y * line.width + x], font::SCREEN_TONES).is_some();
    let columns: Vec<usize> = (0..line.width).filter(|&x| (0..line.height).any(|y| drawn(x, y))).collect();
    let rows: Vec<usize> = (0..line.height).filter(|&y| (0..line.width).any(|x| drawn(x, y))).collect();
    let (Some((&x0, &x1)), Some((&y0, &y1))) =
        (columns.first().zip(columns.last()), rows.first().zip(rows.last()))
    else {
        return Coverage { left: 0, top: 0, width: 0, height: 0, values: Vec::new(), advance };
    };
    let values =
        (y0..=y1).flat_map(|y| line.values[y * line.width + x0..=y * line.width + x1].to_vec()).collect();
    let place = |at: usize, from: u16| i16::try_from(at).unwrap_or(i16::MAX) - from.cast_signed();
    Coverage {
        left: place(x0, origin),
        top: place(y0, baseline),
        width: x1 + 1 - x0,
        height: y1 + 1 - y0,
        values,
        advance,
    }
}

/// Which mask of `role` a pixel at coverage `value` goes into, or none for the paper. The ink
/// takes the tone whose share of ink is nearest ([`font::tone`]): the full ink from 3/4, the ink at
/// 2/3 from 1/4. A role of one colour draws where the ink draws, so that a faded or dark ice word
/// keeps the thin strokes, the bar of the e and the foot of the 2, that a threshold of 1/2 loses.
#[must_use]
pub fn tone(role: Role, value: f32) -> Option<usize> {
    let ink = font::tone(value, font::SCREEN_TONES).map(usize::from);
    match role {
        Role::Ink => ink,
        Role::Faded | Role::Warning => ink.map(|_| 0),
    }
}

/// The file of `pieces`.
#[must_use]
pub fn encode(pieces: &[Piece]) -> Vec<u8> {
    let mut file = b"HHSE".to_vec();
    file.extend_from_slice(&1_u16.to_be_bytes());
    file.extend_from_slice(&u16::try_from(pieces.len()).unwrap_or(u16::MAX).to_be_bytes());
    for piece in pieces {
        let coverage = coverage(piece.text, piece.size);
        let words = coverage.width.div_ceil(16);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "small advances")]
        let advance = (coverage.advance * 16.0).round() as u16;
        file.extend_from_slice(&[piece.size, piece.roles]);
        for value in [advance, coverage.left.cast_unsigned(), coverage.top.cast_unsigned()] {
            file.extend_from_slice(&value.to_be_bytes());
        }
        for value in [words, coverage.height] {
            file.extend_from_slice(&u16::try_from(value).unwrap_or(u16::MAX).to_be_bytes());
        }
        file.push(u8::try_from(piece.text.len()).unwrap_or(u8::MAX));
        file.extend_from_slice(piece.text.as_bytes());
        if file.len() % 2 == 1 {
            file.push(0);
        }
        for role in Role::ALL.into_iter().filter(|role| piece.roles & role.bit() != 0) {
            for ink in 0..role.masks() {
                for y in 0..coverage.height {
                    for word in 0..words {
                        let mut bits = 0_u16;
                        for bit in 0..16 {
                            let x = word * 16 + bit;
                            let value = if x < coverage.width {
                                coverage.values[y * coverage.width + x]
                            } else {
                                0.0
                            };
                            if tone(role, value) == Some(ink) {
                                bits |= 0x8000 >> bit;
                            }
                        }
                        file.extend_from_slice(&bits.to_be_bytes());
                    }
                }
            }
        }
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_smaller_than_fourteen_pixels_and_drawn_at_the_weight_of_its_size() {
        assert!(pieces().iter().all(|piece| piece.size >= SMALLEST));
        let semibold = coverage("H", 14);
        let regular = font::line(&Font::garamond(Style { weight: 400, ..Style::new(14) }), "H").soften();
        let ink = |values: &[f32]| values.iter().sum::<f32>();
        assert!(ink(&semibold.values) > ink(&regular.values) + 1.0, "600 at 14 px, heavier than 400");
    }

    #[test]
    fn the_figures_are_tabular_and_the_box_holds_every_pixel_drawn() {
        let widths: Vec<f32> = (0..10).map(|digit| coverage(&digit.to_string(), 38).advance).collect();
        assert!(widths.iter().all(|width| (width - widths[0]).abs() < 0.01), "{widths:?}");
        let one = coverage("1", 18);
        assert!(one.top < -10 && one.left >= 0, "above the baseline: {one:?}");
        assert_eq!(one.values.len(), one.width * one.height);
        let drawn = |row: &[f32]| row.iter().any(|&value| tone(Role::Ink, value).is_some());
        let rows: Vec<&[f32]> = one.values.chunks(one.width).collect();
        assert!(drawn(rows[0]) && drawn(rows[one.height - 1]), "no empty row at the top or the bottom");
        assert!(one.values.iter().all(|value| (0.0..=1.0).contains(value)));
        let empty = coverage(" ", 14);
        assert_eq!((empty.width, empty.height), (0, 0));
        assert!(empty.advance > 2.0);
        assert!(
            (coverage("\u{E000}a", 14).advance - coverage("a", 14).advance).abs() < 0.01,
            "unknown skipped"
        );
    }

    #[test]
    fn the_foot_of_the_two_and_the_bar_of_the_e_are_drawn_in_every_role() {
        // The foot of the 2 is its lowest row; the bar of the e a row inside it.
        for (text, rows) in [("2", 8..9), ("e", 1..6)] {
            let piece = coverage(text, SMALLEST);
            assert_eq!(piece.height, rows.end.max(7), "{text}: {piece:?}");
            for role in Role::ALL {
                let widest = (rows.clone())
                    .map(|row| {
                        let values = &piece.values[row * piece.width..(row + 1) * piece.width];
                        values.iter().filter(|&&value| tone(role, value).is_some()).count()
                    })
                    .max();
                assert!(widest >= Some(piece.width - 1), "{text} in {role:?}: {widest:?} of {}", piece.width);
            }
        }
    }

    #[test]
    fn the_file_in_the_build_is_the_one_drawn_here() {
        let built: &[u8] = include_bytes!("../../../../assets/build/amiga/service.hhe");
        assert!(encode(&super::pieces()) == built, "make amiga-assets writes it again");
    }

    #[test]
    fn each_role_takes_its_tone_and_one_colour_draws_where_the_ink_draws() {
        assert_eq!(tone(Role::Ink, 0.0), None);
        assert_eq!(tone(Role::Ink, 1.0), Some(0));
        assert_eq!(tone(Role::Ink, 0.6), Some(1));
        assert_eq!(tone(Role::Ink, 0.2), None);
        assert_eq!(tone(Role::Faded, 1.0), Some(0));
        assert_eq!(tone(Role::Faded, 0.3), Some(0));
        assert_eq!(tone(Role::Faded, 0.1), None);
        assert_eq!(tone(Role::Warning, 0.9), Some(0));
        assert_eq!(Role::ALL.map(Role::masks), [2, 1, 1]);
        assert_eq!((Role::Ink.bit(), Role::Faded.bit(), Role::Warning.bit()), (INK, FADED, WARNING));
    }

    #[test]
    fn the_file_has_every_piece_with_its_masks() {
        let pieces = [piece("20", 14, FADED | INK), piece(" ", 14, WARNING)];
        let file = encode(&pieces);
        assert_eq!(&file[..8], b"HHSE\0\x01\0\x02");
        let (size, roles) = (file[8], file[9]);
        assert_eq!((size, roles), (14, FADED | INK));
        let number = |at: usize| u16::from_be_bytes([file[at], file[at + 1]]);
        let (words, rows) = (usize::from(number(16)), usize::from(number(18)));
        assert_eq!(file[20], 2);
        assert_eq!(&file[21..23], b"20");
        let masks = 24;
        let second = masks + 3 * words * rows * 2;
        assert_eq!(&file[second..second + 2], &[14, WARNING], "three masks: the ink's two and the faded one");
        assert_eq!(file.len(), second + 14, "a space has no rows: header and text");
        assert!(file[masks..second].iter().any(|&byte| byte != 0));
        assert_eq!(super::pieces().len(), 4 * 11 + 2 + 5 + 33);
    }
}
