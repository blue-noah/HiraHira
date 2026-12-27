//! The cards that stop the game, `question.hhq`. The question before quitting (ADR 0026): the
//! washi paper with its rim, "Quit HiraHira?" and below it "Y Yes" on the left and "N No" on the right, the keys in
//! faded ink. It is written here with the screen's EB Garamond at 18 pixels ([`font`]), so that the
//! game carries the card already written, not the font (`amiga/hirahira-amiga/src/question.rs`). And
//! the pause: "Paused", at [`LARGE`] pixels so that it reads at a glance, and how to go back to the
//! game, with the key of `hirahira_controls`.
//!
//! And the menu that Esc opens, once with the sound on and once off: the game draws the bar of the
//! row chosen.
//!
//! The file is the cards, one after the other, each [`WIDTH`] × [`HEIGHT`], four pixels to a byte, two bits each from the
//! high ones, with no header: the game takes it whole at compile time, and its size is the check.
//! The pixels are the screen's fixed colours: 0 the full ink, 1 the ink at 2/3, 2 the washi paper.

use hirahira_controls::{Action, Platform, ways};

use super::font::{self, COLUMNS, COUNT, FIRST, Font, Glyphs, SCREEN_TONES, Style};
use super::planar::Sheet;

/// The card's width, in hires pixels: whole words.
pub const WIDTH: usize = 160;
/// The card's height: even, so that its rims are two rows, one per field.
pub const HEIGHT: usize = 72;
/// The em of the letters, in pixels.
pub const SIZE: u16 = 18;

/// The fixed colours of the card, the same in every band and season: the ink at 2/3 and the washi
/// paper. The letters bring the full ink, colour 0, too.
const FADED: u8 = 1;
const PAPER: u8 = 2;
/// The rim of the card, in ink at 2/3: two pixels, so that it does not flicker when interlaced.
const RIM: usize = 2;
/// The tops of the cells of the question and of the answers, in the card.
const TITLE_TOP: usize = 9;
const ANSWERS_TOP: usize = 40;
/// The em of "Paused", and the top of its cells.
pub const LARGE: u16 = 32;
const PAUSED_TOP: usize = 2;
/// The rows of the menu: the top of the first and the height of each, as the game has them for the
/// bar, and how far the cells of the letters start above theirs.
const ROWS_TOP: usize = 3;
const ROW_HEIGHT: usize = 22;

/// The `question.hhq` file.
#[must_use]
pub fn encode() -> Vec<u8> {
    let letters = Letters::new(SIZE);
    let menus = [menu(&letters, "Sound on"), menu(&letters, "Sound off")].concat();
    pack(&[card(&letters), pause(&letters, &Letters::new(LARGE)), menus].concat())
}

/// The letters of the screen's font at one size: the sheet the card is written from.
struct Letters {
    glyphs: Glyphs,
    sheet: Sheet,
}

impl Letters {
    /// The letters at an em of `size` pixels, in the screen's two inks.
    fn new(size: u16) -> Self {
        let glyphs = font::glyphs(&Font::garamond(Style::new(size)));
        let sheet = font::sheet(&glyphs, SCREEN_TONES);
        Self { glyphs, sheet }
    }

    /// The index of `character` among the letters, if the font has it.
    fn index(character: u8) -> Option<usize> {
        let index = character.checked_sub(FIRST)?;
        (index < COUNT).then_some(usize::from(index))
    }

    /// The corner of the letter of `character` in the sheet, and its advance in sixteenths of a
    /// pixel; `None` if the font does not have it.
    fn glyph(&self, character: u8) -> Option<((usize, usize), usize)> {
        let index = Self::index(character)?;
        let (width, height) = self.cell();
        let columns = usize::from(COLUMNS);
        let corner = ((index % columns) * width, (index / columns) * height);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "small advances")]
        let sixteenths =
            (self.glyphs.metrics.advances[index] * 16.0).round().clamp(0.0, f32::from(u16::MAX)) as u16;
        Some((corner, usize::from(sixteenths)))
    }

    /// How wide the ink of a letter is from the left edge of its cell, in pixels: 0 if the font
    /// does not have it.
    fn ink(&self, character: u8) -> usize {
        let Some(((left, top), _)) = self.glyph(character) else { return 0 };
        let (width, height) = self.cell();
        (0..width)
            .filter(|&x| (0..height).any(|y| self.pixel(left + x, top + y).is_some()))
            .max()
            .map_or(0, |x| x + 1)
    }

    /// The tone of pixel (x, y) of the sheet, or `None` where nothing is drawn.
    fn pixel(&self, x: usize, y: usize) -> Option<u8> {
        let at = y * usize::from(self.sheet.width()) + x;
        self.sheet.mask[at].then_some(self.sheet.pixels[at])
    }

    /// Width and height of a cell.
    fn cell(&self) -> (usize, usize) {
        (usize::from(self.sheet.cell.0), usize::from(self.sheet.cell.1))
    }

    /// The pen's x in the cell.
    fn origin(&self) -> usize {
        usize::from(self.glyphs.metrics.origin)
    }
}

/// A card in chunky, `WIDTH` × `HEIGHT`, with nothing written on it.
fn paper() -> Vec<u8> {
    let mut pixels = vec![PAPER; WIDTH * HEIGHT];
    for (index, pixel) in pixels.iter_mut().enumerate() {
        let (x, y) = (index % WIDTH, index / WIDTH);
        if x < RIM || y < RIM || x >= WIDTH - RIM || y >= HEIGHT - RIM {
            *pixel = FADED;
        }
    }
    pixels
}

/// The card of the pause, written with `letters` and, the word, with the `large` ones.
fn pause(letters: &Letters, large: &Letters) -> Vec<u8> {
    let mut pixels = paper();
    let key = ways(Platform::Amiga, Action::Pause)[0][0].label();
    write(&mut pixels, large, &[("Paused", false)], WIDTH / 2, PAUSED_TOP);
    write(&mut pixels, letters, &[(&format!("Press {key} to resume"), false)], WIDTH / 2, ANSWERS_TOP);
    pixels
}

/// The card of the menu, written with `letters`: its row of the sound says `sound`.
fn menu(letters: &Letters, sound: &str) -> Vec<u8> {
    let mut pixels = paper();
    let above = letters.cell().1.saturating_sub(ROW_HEIGHT) / 2;
    for (top, row) in (ROWS_TOP..).step_by(ROW_HEIGHT).zip(["Resume", sound, "Quit"]) {
        write(&mut pixels, letters, &[(row, false)], WIDTH / 2, top.saturating_sub(above));
    }
    pixels
}

/// The card of the question, written with `letters`.
fn card(letters: &Letters) -> Vec<u8> {
    let mut pixels = paper();
    write(&mut pixels, letters, &[("Quit HiraHira?", false)], WIDTH / 2, TITLE_TOP);
    write(&mut pixels, letters, &[("Y  ", true), ("Yes", false)], WIDTH / 4 + 4, ANSWERS_TOP);
    write(&mut pixels, letters, &[("N  ", true), ("No", false)], 3 * WIDTH / 4 - 4, ANSWERS_TOP);
    pixels
}

/// The chunky `pixels`, four to a byte, two bits each from the high ones.
fn pack(pixels: &[u8]) -> Vec<u8> {
    pixels.chunks(4).map(|four| four.iter().fold(0, |byte, &pixel| byte << 2 | pixel & 3)).collect()
}

/// Writes the pieces of a line centred on `centre`, with the top of the cells at `top`: each piece
/// in the font's two inks, or all faded if its flag says so. The font has only the two inks: every
/// pixel the letter covers by more than a quarter ([`font::tone`]), so the bar of the "e" and the
/// foot of the "r" stay, and "Yes" does not read "Ycs". The pen moves in sixteenths of a pixel, as
/// with the score; the line is as wide as its advances, but of the last letter only the ink. What
/// falls outside the card is lost.
fn write(pixels: &mut [u8], letters: &Letters, pieces: &[(&str, bool)], centre: usize, top: usize) {
    let advances: Vec<(u8, usize)> = pieces
        .iter()
        .flat_map(|&(text, _)| text.bytes())
        .filter_map(|character| Some((character, letters.glyph(character)?.1)))
        .collect();
    let mut width: usize = advances.iter().map(|&(_, advance)| advance).sum();
    if let Some(&(last, advance)) = advances.last() {
        width = width - advance + letters.ink(last).saturating_sub(letters.origin()) * 16;
    }
    let mut pen = (centre * 16).saturating_sub(width / 2);
    let (cell_width, cell_height) = letters.cell();
    for &(text, faded) in pieces {
        for character in text.bytes() {
            let Some(((sheet_x, sheet_y), advance)) = letters.glyph(character) else { continue };
            let left = ((pen + 8) / 16).wrapping_sub(letters.origin());
            for y in 0..cell_height {
                for x in 0..cell_width {
                    let (column, row) = (left.wrapping_add(x), top + y);
                    if let Some(tone) = letters.pixel(sheet_x + x, sheet_y + y)
                        && column < WIDTH
                        && row < HEIGHT
                    {
                        pixels[row * WIDTH + column] = if faded { FADED } else { tone };
                    }
                }
            }
            pen += advance;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The full ink.
    const INK: u8 = 0;

    /// The first and the last column with ink of `tone` between rows `rows`; there is some.
    fn inked(pixels: &[u8], rows: core::ops::Range<usize>, tone: u8) -> (usize, usize) {
        let columns: Vec<usize> =
            (RIM..WIDTH - RIM).filter(|&x| rows.clone().any(|y| pixels[y * WIDTH + x] == tone)).collect();
        (columns[0], columns[columns.len() - 1])
    }

    #[test]
    fn the_file_is_the_card_four_pixels_to_a_byte() {
        let letters = Letters::new(SIZE);
        let menus = [menu(&letters, "Sound on"), menu(&letters, "Sound off")].concat();
        let pixels = [card(&letters), pause(&letters, &Letters::new(LARGE)), menus].concat();
        let file = encode();
        assert_eq!(file.len(), 4 * WIDTH * HEIGHT / 4);
        for (index, &pixel) in pixels.iter().enumerate() {
            assert_eq!(file[index / 4] >> (6 - 2 * (index % 4)) & 3, pixel, "pixel {index}");
        }
    }

    #[test]
    fn the_card_is_washi_paper_with_a_faded_rim_and_ink_only_in_the_fixed_colours() {
        let pixels = card(&Letters::new(SIZE));
        assert!(pixels.iter().all(|&pixel| pixel <= PAPER));
        for (x, y) in [(0, 0), (1, 1), (WIDTH - 1, 30), (40, HEIGHT - 2)] {
            assert_eq!(pixels[y * WIDTH + x], FADED, "the rim at ({x}, {y})");
        }
        assert_eq!(pixels[4 * WIDTH + 4], PAPER);
        assert_eq!(pixels[(HEIGHT - 4) * WIDTH + WIDTH / 2], PAPER, "nothing is written low on the card");
    }

    #[test]
    fn the_question_is_written_in_ink_centred_above_the_answers() {
        let pixels = card(&Letters::new(SIZE));
        let (left, right) = inked(&pixels, TITLE_TOP..ANSWERS_TOP, INK);
        assert!(right - left > 90, "a whole line, in the large font: {left}..{right}");
        assert!((left + right).abs_diff(WIDTH) <= 4, "centred: {left}..{right}");
        let below = |tone| inked(&pixels, ANSWERS_TOP..HEIGHT - RIM, tone);
        let (yes, no) = (below(INK), below(FADED));
        assert!(yes.0 < WIDTH / 2 && yes.1 > WIDTH / 2, "the words of both answers, left and right");
        assert!(no.0 < WIDTH / 4 && no.1 > WIDTH / 2, "the keys of both answers, faded");
    }

    #[test]
    fn the_pause_is_a_large_word_above_a_whole_line_that_says_how_to_resume() {
        let pixels = pause(&Letters::new(SIZE), &Letters::new(LARGE));
        let rows = |rows: core::ops::Range<usize>| {
            let mut inked = rows.filter(|&y| (RIM..WIDTH - RIM).any(|x| pixels[y * WIDTH + x] == INK));
            let first = inked.next().unwrap();
            (first, inked.next_back().unwrap())
        };
        let (word, line) = (rows(RIM..ANSWERS_TOP), rows(ANSWERS_TOP..HEIGHT - RIM));
        assert!(word.1 - word.0 >= 20, "the word is large: {word:?}");
        assert!(word.1 + 4 < line.0 && line.1 < HEIGHT - 8, "apart, and off the rim: {word:?}, {line:?}");
        for (rows, least) in [(RIM..ANSWERS_TOP, 70), (ANSWERS_TOP..HEIGHT - RIM, 110)] {
            let (left, right) = inked(&pixels, rows, INK);
            assert!(right - left > least && (left + right).abs_diff(WIDTH) <= 6, "{left}..{right}");
            assert!(left > 6 && right < WIDTH - 6, "inside the card: {left}..{right}");
        }
    }

    #[test]
    fn each_row_of_the_menu_is_inside_its_bar() {
        let pixels = menu(&Letters::new(SIZE), "Sound off");
        for row in 0..3 {
            let top = ROWS_TOP + ROW_HEIGHT * row;
            let (left, right) = inked(&pixels, top..top + ROW_HEIGHT, INK);
            assert!(right - left > 25 && (left + right).abs_diff(WIDTH) <= 6, "row {row}: {left}..{right}");
            for edge in [top, top + ROW_HEIGHT - 1] {
                let line = &pixels[edge * WIDTH + RIM..(edge + 1) * WIDTH - RIM];
                assert!(!line.contains(&INK), "row {row} touches line {edge}");
            }
        }
    }

    #[test]
    fn the_letters_are_in_the_two_inks_and_the_bar_of_the_e_is_drawn() {
        let letters = Letters::new(SIZE);
        let ((sheet_x, sheet_y), _) = letters.glyph(b'e').unwrap();
        let (cell_width, cell_height) = letters.cell();
        let mut tones = [0; 3];
        for y in 0..cell_height {
            for x in 0..cell_width {
                if let Some(tone) = letters.pixel(sheet_x + x, sheet_y + y) {
                    tones[usize::from(tone)] += 1;
                }
            }
        }
        assert!(tones[usize::from(INK)] > 0 && tones[usize::from(FADED)] > 0, "{tones:?}");
        assert_eq!(tones[usize::from(PAPER)], 0, "the paper is not in the font");
        // The bar of the e: a row in the middle of the letter with ink right across it.
        let rows: Vec<usize> = (0..cell_height)
            .filter(|&y| {
                (0..cell_width).filter(|&x| letters.pixel(sheet_x + x, sheet_y + y).is_some()).count() >= 4
            })
            .collect();
        assert!(rows.len() >= 4, "Yes, not Ycs: {rows:?}");
    }

    #[test]
    fn a_key_letter_is_faded_a_word_is_in_the_inks_and_the_edges_cut() {
        let letters = Letters::new(SIZE);
        assert_eq!((letters.glyph(0x1F), letters.glyph(0x7F), letters.ink(0x7F)), (None, None, 0));
        let mut faded = vec![PAPER; WIDTH * HEIGHT];
        write(&mut faded, &letters, &[("Y", true)], WIDTH / 2, 0);
        assert!(faded.contains(&FADED) && !faded.contains(&INK));
        let mut full = vec![PAPER; WIDTH * HEIGHT];
        write(&mut full, &letters, &[("e", false)], WIDTH / 2, 0);
        assert!(full.contains(&INK) && full.contains(&FADED));
        let mut outside = vec![PAPER; WIDTH * HEIGHT];
        write(&mut outside, &letters, &[("\x01Yes", false)], 0, HEIGHT - 4);
        assert!(outside.iter().filter(|&&pixel| pixel != PAPER).count() < 3 * 4 * 12, "cut at the edges");
        let mut unknown = vec![PAPER; WIDTH * HEIGHT];
        write(&mut unknown, &letters, &[("\x01", false)], WIDTH / 2, 0);
        assert!(unknown.iter().all(|&pixel| pixel == PAPER), "a character the font does not have is skipped");
    }
}
