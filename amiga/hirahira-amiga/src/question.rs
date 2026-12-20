//! The question before quitting (ADR 0026): Q pauses the game, and below the ema a washi card asks
//! "Quit HiraHira?" in EB Garamond, with the answers beside their keys. Y, Q pressed again or
//! Return quit, as Esc does during the game; N or Esc take the game back to where it was. Esc
//! during the game still quits at once, as before: in the question it means no.
//!
//! The card is written at compile time with the font of the assets, and packed: the game unpacks
//! it when the question is asked and puts it into the planes of the two buffers with the CPU, like
//! the service ema below it (`service.rs`); when the answer is no, the painting below goes back in
//! its place. While the game plays it costs nothing: only the check of a flag. Here are the keys, the layout and the card, without system calls, tested on the Mac.

/// The raw code of Q, which no longer turns the pair (`controls.rs`).
pub const KEY: u16 = 0x10;

/// An answer to the question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Quit.
    Yes,
    /// Stay.
    No,
}

/// The answer of a raw key code, pressed: Y, Q again, Return and the keypad's Enter quit; N and Esc
/// stay. The releases and the other keys answer nothing.
#[must_use]
pub const fn answer(code: u16) -> Option<Answer> {
    match code {
        // Y, Q, Return, Enter.
        0x15 | KEY | 0x44 | 0x43 => Some(Answer::Yes),
        // N, Esc.
        0x36 | 0x45 => Some(Answer::No),
        _ => None,
    }
}

/// What a key does to the question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Nothing: the key belongs to the game.
    Pass,
    /// The question has just been asked: the game pauses and the card appears.
    Asked,
    /// The answer is no: the card goes away and the game resumes.
    Resumed,
    /// The answer is yes: the game ends, as with Esc.
    Quit,
    /// The question is open and the key does not answer it: the game does not see it.
    Ignored,
}

/// The question: asked or not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Question {
    open: bool,
}

impl Question {
    /// The question is asked: the game is paused.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// The question is not asked after all: the game had no memory to show its card.
    pub const fn cancel(&mut self) {
        self.open = false;
    }

    /// A keyboard event, the raw code with the release bit: Q asks; with the question open it
    /// answers it, or does nothing.
    pub const fn key(&mut self, code: u16) -> Step {
        if !self.open {
            if code == KEY {
                self.open = true;
                return Step::Asked;
            }
            return Step::Pass;
        }
        match answer(code) {
            Some(Answer::Yes) => {
                self.open = false;
                Step::Quit
            }
            Some(Answer::No) => {
                self.open = false;
                Step::Resumed
            }
            None => Step::Ignored,
        }
    }
}

/// The card: width and height in hires pixels, and the corner on the screen.
pub const WIDTH: usize = 160;
/// The card's height: even, so that its rims are two rows, one per field.
pub const HEIGHT: usize = 72;
/// The top left corner: below the ema and centred on it, above the service ema, on a word.
pub const CORNER: (usize, usize) = (432, 296);

/// The fixed colours of the card: ink at 2/3 and the washi paper, the same in every band and
/// season. The letters bring solid ink, colour 0, too.
const FADED: u8 = 1;
const PAPER: u8 = 2;
/// The rim of the card, in ink at 2/3: two pixels, so that it does not flicker when interlaced.
const RIM: usize = 2;
/// The tops of the cells of the question and of the answers, in the card.
const TITLE_TOP: usize = 9;
const ANSWERS_TOP: usize = 40;

/// The card, packed: four pixels per byte, two bits each, from the high ones.
pub const PACKED: usize = WIDTH * HEIGHT / 4;

/// A big-endian 16-bit number of a file, at compile time.
const fn number(file: &[u8], at: usize) -> usize {
    ((file[at] as usize) << 8) | file[at + 1] as usize
}

/// A font of the Amiga assets: its `.planes`, the letters in planes with the mask after them, and
/// its `.metrics` (the README of `assets/build/amiga`). Read at compile time: the game carries only
/// the card written with it ([`packed_card`]), not the 70 KB of the font.
#[derive(Clone, Copy, Debug)]
pub struct Font<'a> {
    planes: &'a [u8],
    metrics: &'a [u8],
}

impl<'a> Font<'a> {
    /// The font of these two files.
    ///
    /// # Panics
    ///
    /// At compile time, if they are not a version 1 `HHPL` and `HHFM`.
    #[must_use]
    pub const fn new(planes: &'a [u8], metrics: &'a [u8]) -> Self {
        assert!(planes[0] == b'H' && planes[1] == b'H' && planes[2] == b'P' && planes[3] == b'L');
        assert!(metrics[0] == b'H' && metrics[1] == b'H' && metrics[2] == b'F' && metrics[3] == b'M');
        assert!(number(planes, 4) == 1 && number(metrics, 4) == 1);
        Self { planes, metrics }
    }

    /// The tone of pixel (x, y) of the sheet, from 0 to 2, or `None` where nothing is drawn.
    const fn pixel(&self, x: usize, y: usize) -> Option<u8> {
        if self.bit(number(self.planes, 12), x, y) == 0 {
            return None;
        }
        Some(self.bit(0, x, y) | self.bit(1, x, y) << 1)
    }

    /// The bit of pixel (x, y) in plane `plane`: the planes follow one another from bit 0, and
    /// after them the mask.
    const fn bit(&self, plane: usize, x: usize, y: usize) -> u8 {
        let (height, row) = (number(self.planes, 8), number(self.planes, 10));
        self.planes[24 + (plane * height + y) * row + x / 8] >> (7 - x % 8) & 1
    }

    /// The corner of the letter of `character` in the sheet, and its advance in sixteenths of a
    /// pixel; `None` if the font does not have it.
    const fn glyph(&self, character: u8) -> Option<((usize, usize), usize)> {
        let (first, count) = (number(self.metrics, 6), number(self.metrics, 8));
        let index = character as usize;
        if index < first || index >= first + count {
            return None;
        }
        let (index, columns) = (index - first, number(self.metrics, 14));
        let corner = ((index % columns) * self.cell().0, (index / columns) * self.cell().1);
        Some((corner, number(self.metrics, 20 + 4 * index)))
    }

    /// How wide the ink of a letter is from the left edge of its cell, in pixels.
    const fn ink(&self, character: u8) -> usize {
        match self.glyph(character) {
            Some(_) => number(self.metrics, 22 + 4 * (character as usize - number(self.metrics, 6))),
            None => 0,
        }
    }

    /// Width and height of a cell.
    const fn cell(&self) -> (usize, usize) {
        (number(self.metrics, 10), number(self.metrics, 12))
    }

    /// The pen's x in the cell.
    const fn origin(&self) -> usize {
        number(self.metrics, 16)
    }
}

/// Where [`draw`] writes nothing.
pub const NOTHING: u8 = 3;

/// Writes `text` with `font` into the chunky `pixels`, `width` pixels wide, from the pen `left`
/// with the top of the cells at `top`: the font's tones as they are, 0 for full ink and 1 for the
/// ink at 2/3; the rest is left as it is. The pen after the text, in sixteenths of a pixel. For the
/// loading card ([`crate::card`]), at compile time.
#[must_use]
pub const fn draw(
    pixels: &mut [u8],
    width: usize,
    font: &Font,
    text: &[u8],
    left: usize,
    top: usize,
) -> usize {
    let height = pixels.len() / width;
    let (cell_width, cell_height) = font.cell();
    let mut pen = left * 16;
    let mut at = 0;
    while at < text.len() {
        if let Some(((sheet_x, sheet_y), advance)) = font.glyph(text[at]) {
            let corner = ((pen + 8) / 16).wrapping_sub(font.origin());
            let mut y = 0;
            while y < cell_height {
                let mut x = 0;
                while x < cell_width {
                    let (column, row) = (corner.wrapping_add(x), top + y);
                    if let Some(tone) = font.pixel(sheet_x + x, sheet_y + y)
                        && column < width
                        && row < height
                    {
                        pixels[row * width + column] = tone;
                    }
                    x += 1;
                }
                y += 1;
            }
            pen += advance;
        }
        at += 1;
    }
    pen
}

/// How far the pen moves for `character`, in sixteenths of a pixel: 0 if the font does not have
/// it.
#[must_use]
pub const fn advance(font: &Font, character: u8) -> usize {
    match font.glyph(character) {
        Some((_, advance)) => advance,
        None => 0,
    }
}

/// The card in chunky, `WIDTH` × `HEIGHT`: the washi paper with its rim, "Quit HiraHira?" in the
/// font, and below "Y Yes" on the left and "N No" on the right, the keys
/// in faded ink.
#[must_use]
pub const fn card(font: &Font) -> [u8; WIDTH * HEIGHT] {
    let mut pixels = [PAPER; WIDTH * HEIGHT];
    let mut index = 0;
    while index < WIDTH * HEIGHT {
        let (x, y) = (index % WIDTH, index / WIDTH);
        if x < RIM || y < RIM || x >= WIDTH - RIM || y >= HEIGHT - RIM {
            pixels[index] = FADED;
        }
        index += 1;
    }
    write(&mut pixels, font, &[(b"Quit HiraHira?", false)], WIDTH / 2, TITLE_TOP);
    write(&mut pixels, font, &[(b"Y  ", true), (b"Yes", false)], WIDTH / 4 + 4, ANSWERS_TOP);
    write(&mut pixels, font, &[(b"N  ", true), (b"No", false)], 3 * WIDTH / 4 - 4, ANSWERS_TOP);
    pixels
}

/// The card packed, four pixels per byte ([`PACKED`]): 2.9 KB in the executable instead of 11.
#[must_use]
pub const fn packed_card(font: &Font) -> [u8; PACKED] {
    let pixels = card(font);
    let mut packed = [0; PACKED];
    let mut index = 0;
    while index < WIDTH * HEIGHT {
        packed[index / 4] |= (pixels[index] & 3) << (6 - 2 * (index % 4));
        index += 1;
    }
    packed
}

/// Row `row` of the card from its packed bytes, in chunky: as it is written to the screen, a row
/// at a time, so that the whole card is never unpacked in memory.
pub fn unpack_row(packed: &[u8; PACKED], row: usize, pixels: &mut [u8; WIDTH]) {
    let line = &packed[(row % HEIGHT) * WIDTH / 4..][..WIDTH / 4];
    for (index, pixel) in pixels.iter_mut().enumerate() {
        *pixel = line[index / 4] >> (6 - 2 * (index % 4)) & 3;
    }
}

/// Writes the pieces of a line centred on `centre`, with the top of the cells at `top`: each piece
/// in full ink, or faded if its flag says so. The font has only the two inks: every pixel the
/// letter covers by more than a quarter (`hirahira_assets::amiga::font`), so the bar of the "e"
/// and the foot of the "r" stay, and "Yes" does not read "Ycs". The pen moves in sixteenths of a pixel, as with the score; the line
/// is as wide as its advances, but of the last letter only the ink. What falls outside the card is
/// lost.
const fn write(
    pixels: &mut [u8; WIDTH * HEIGHT],
    font: &Font,
    pieces: &[(&[u8], bool)],
    centre: usize,
    top: usize,
) {
    let mut width = 0;
    let mut last = None;
    let mut piece = 0;
    while piece < pieces.len() {
        let text = pieces[piece].0;
        let mut at = 0;
        while at < text.len() {
            if let Some((_, advance)) = font.glyph(text[at]) {
                width += advance;
                last = Some((text[at], advance));
            }
            at += 1;
        }
        piece += 1;
    }
    if let Some((character, advance)) = last {
        width = width - advance + font.ink(character).saturating_sub(font.origin()) * 16;
    }
    let mut pen = (centre * 16).saturating_sub(width / 2);
    let (cell_width, cell_height) = font.cell();
    let mut piece = 0;
    while piece < pieces.len() {
        let (text, faded) = pieces[piece];
        let mut at = 0;
        while at < text.len() {
            if let Some(((sheet_x, sheet_y), advance)) = font.glyph(text[at]) {
                let left = ((pen + 8) / 16).wrapping_sub(font.origin());
                let mut y = 0;
                while y < cell_height {
                    let mut x = 0;
                    while x < cell_width {
                        let (column, row) = (left.wrapping_add(x), top + y);
                        if let Some(tone) = font.pixel(sheet_x + x, sheet_y + y)
                            && column < WIDTH
                            && row < HEIGHT
                        {
                            pixels[row * WIDTH + column] = if faded { FADED } else { tone };
                        }
                        x += 1;
                    }
                    y += 1;
                }
                pen += advance;
            }
            at += 1;
        }
        piece += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::layout::{EMA, SCREEN_HEIGHT, SCREEN_WIDTH, SILK};

    /// Solid ink, and the release bit in the raw codes.
    const INK: u8 = 0;
    const RELEASE: u16 = 0x80;

    const TITLE_PLANES: &[u8] = include_bytes!("../../../assets/build/amiga/font-18.planes");
    const TITLE_METRICS: &[u8] = include_bytes!("../../../assets/build/amiga/font-18.metrics");
    const SMALL_PLANES: &[u8] = include_bytes!("../../../assets/build/amiga/font-14.planes");
    const SMALL_METRICS: &[u8] = include_bytes!("../../../assets/build/amiga/font-14.metrics");

    const TITLE: Font = Font::new(TITLE_PLANES, TITLE_METRICS);
    const SMALL: Font = Font::new(SMALL_PLANES, SMALL_METRICS);
    /// The card as the game carries it, made at compile time.
    const PACKED_CARD: [u8; PACKED] = packed_card(&TITLE);

    fn card() -> [u8; WIDTH * HEIGHT] {
        let mut pixels = [9; WIDTH * HEIGHT];
        for (row, line) in pixels.as_chunks_mut::<WIDTH>().0.iter_mut().enumerate() {
            unpack_row(&PACKED_CARD, row, line);
        }
        assert_eq!(pixels, super::card(&TITLE), "packed and unpacked unchanged");
        pixels
    }

    /// The columns with ink between rows `rows`, from the first to the last.
    fn inked(
        pixels: &[u8; WIDTH * HEIGHT],
        rows: core::ops::Range<usize>,
        tone: u8,
    ) -> Option<(usize, usize)> {
        let columns: Vec<usize> =
            (RIM..WIDTH - RIM).filter(|&x| rows.clone().any(|y| pixels[y * WIDTH + x] == tone)).collect();
        Some((*columns.first()?, *columns.last()?))
    }

    #[test]
    fn q_asks_and_during_the_game_the_other_keys_belong_to_the_game() {
        let mut question = Question::default();
        assert!(!question.is_open());
        for code in [0x4F, 0x31, 0x45, 0x15, 0x36, KEY | RELEASE] {
            assert_eq!(question.key(code), Step::Pass, "{code:#x}");
        }
        assert_eq!(question.key(KEY), Step::Asked);
        assert!(question.is_open());
        question.cancel();
        assert!(!question.is_open());
        assert_eq!(question.key(KEY), Step::Asked);
    }

    #[test]
    fn y_q_again_and_return_quit() {
        for code in [0x15, KEY, 0x44, 0x43] {
            let mut question = Question::default();
            question.key(KEY);
            assert_eq!(question.key(code), Step::Quit, "{code:#x}");
            assert!(!question.is_open());
        }
    }

    #[test]
    fn n_and_escape_resume_the_game_where_it_was() {
        for code in [0x36, 0x45] {
            let mut question = Question::default();
            question.key(KEY);
            assert_eq!(question.key(code), Step::Resumed, "{code:#x}");
            assert!(!question.is_open());
            assert_eq!(question.key(0x45), Step::Pass, "afterwards Esc quits at once again, as before");
        }
    }

    #[test]
    fn while_asking_the_other_keys_and_the_releases_do_nothing() {
        let mut question = Question::default();
        question.key(KEY);
        for code in [0x4F, 0x31, 0x40, KEY | RELEASE, 0x15 | RELEASE, 0x36 | RELEASE] {
            assert_eq!(question.key(code), Step::Ignored, "{code:#x}");
        }
        assert!(question.is_open());
        assert_eq!(answer(0x22), None, "D is left to the debug layer");
    }

    #[test]
    fn the_card_sits_below_the_ema_beside_the_kakejiku_on_a_word() {
        const { assert!(CORNER.0 % 16 == 0 && WIDTH % 16 == 0 && HEIGHT % 2 == 0 && CORNER.1 % 2 == 0) };
        let (x, y) = (i16::try_from(CORNER.0).unwrap(), i16::try_from(CORNER.1).unwrap());
        let (width, height) = (i16::try_from(WIDTH).unwrap(), i16::try_from(HEIGHT).unwrap());
        assert!(x >= SILK.right(), "right of the kakejiku: the pair's sprites never pass over it");
        assert!(y >= EMA.bottom() && x + width <= SCREEN_WIDTH && y + height <= SCREEN_HEIGHT);
        assert_eq!(x + width / 2, EMA.x + EMA.width / 2, "centred under the ema");
        let (tablet_x, tablet_y) = crate::service::CORNER;
        assert!(
            y + height <= i16::try_from(tablet_y).unwrap() && x == i16::try_from(tablet_x).unwrap(),
            "above the service ema, aligned with it"
        );
    }

    #[test]
    fn the_card_is_washi_paper_with_a_faded_rim_and_ink_only_in_the_fixed_colours() {
        let pixels = card();
        assert!(pixels.iter().all(|&pixel| pixel <= PAPER));
        for (x, y) in [(0, 0), (1, 1), (WIDTH - 1, 30), (40, HEIGHT - 2)] {
            assert_eq!(pixels[y * WIDTH + x], FADED, "the rim at ({x}, {y})");
        }
        assert_eq!(pixels[4 * WIDTH + 4], PAPER);
        assert_eq!(pixels[(HEIGHT - 4) * WIDTH + WIDTH / 2], PAPER, "nothing is written low on the card");
    }

    #[test]
    fn the_question_is_written_in_ink_centred_above_the_answers() {
        let pixels = card();
        let (left, right) = inked(&pixels, TITLE_TOP..ANSWERS_TOP, INK).unwrap();
        assert!(right - left > 90, "a whole line, in the large font: {left}..{right}");
        assert!((left + right).abs_diff(WIDTH) <= 4, "centred: {left}..{right}");
        let below = |tone| inked(&pixels, ANSWERS_TOP..HEIGHT - RIM, tone);
        let (yes, no) = (below(INK).unwrap(), below(FADED).unwrap());
        assert!(yes.0 < WIDTH / 2 && yes.1 > WIDTH / 2, "the words of both answers, left and right");
        assert!(no.0 < WIDTH / 4 && no.1 > WIDTH / 2, "the keys of both answers, faded");
    }

    #[test]
    fn the_font_read_at_compile_time_agrees_with_the_metrics_of_the_score() {
        for (font, file) in [(TITLE, TITLE_METRICS), (SMALL, SMALL_METRICS)] {
            let metrics = crate::formats::Metrics::parse(file).unwrap();
            assert_eq!(font.cell(), (usize::from(metrics.cell.0), usize::from(metrics.cell.1)));
            assert_eq!(font.origin(), usize::from(metrics.origin));
            for character in 0..=255 {
                let expected = metrics
                    .glyph(character)
                    .map(|((x, y), advance)| ((usize::from(x), usize::from(y)), usize::from(advance)));
                assert_eq!(font.glyph(character), expected, "{character}");
                assert_eq!(font.ink(character), usize::from(metrics.ink(character).unwrap_or(0)));
            }
        }
    }

    #[test]
    fn the_letters_are_in_the_two_inks_and_the_bar_of_the_e_is_drawn() {
        for font in [TITLE, SMALL] {
            let ((sheet_x, sheet_y), _) = font.glyph(b'e').unwrap();
            let (cell_width, cell_height) = font.cell();
            let mut tones = [0; 3];
            for y in 0..cell_height {
                for x in 0..cell_width {
                    if let Some(tone) = font.pixel(sheet_x + x, sheet_y + y) {
                        tones[usize::from(tone)] += 1;
                    }
                }
            }
            assert!(tones[usize::from(INK)] > 0 && tones[usize::from(FADED)] > 0, "{tones:?}");
            assert_eq!(tones[usize::from(PAPER)], 0, "the paper is not in the font");
            // The bar of the e: a row in the middle of the letter with ink right across it.
            let rows: Vec<usize> = (0..cell_height)
                .filter(|&y| {
                    (0..cell_width).filter(|&x| font.pixel(sheet_x + x, sheet_y + y).is_some()).count() >= 4
                })
                .collect();
            assert!(rows.len() >= 4, "Yes, not Ycs: {rows:?}");
        }
        let mut pixels = [PAPER; WIDTH * HEIGHT];
        write(&mut pixels, &TITLE, &[(b"e", false)], WIDTH / 2, 0);
        assert!(pixels.contains(&INK) && pixels.contains(&FADED));
    }

    #[test]
    fn a_key_letter_is_faded_and_a_word_is_full_ink() {
        let small = SMALL;
        let mut faded = [PAPER; WIDTH * HEIGHT];
        write(&mut faded, &small, &[(b"Y", true)], WIDTH / 2, 0);
        assert!(faded.contains(&FADED) && !faded.contains(&INK));
        let mut full = [PAPER; WIDTH * HEIGHT];
        write(&mut full, &small, &[(b"Y", false)], WIDTH / 2, 0);
        assert!(full.contains(&INK));
        let mut outside = [PAPER; WIDTH * HEIGHT];
        write(&mut outside, &small, &[(b"\x01Yes", false)], 0, HEIGHT - 4);
        assert!(outside.iter().filter(|&&pixel| pixel != PAPER).count() < 3 * 4 * 12, "cut at the edges");
    }
}
