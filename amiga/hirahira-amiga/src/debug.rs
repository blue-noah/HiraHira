//! The debug layer: a panel with the loop's measures, updated twice a second, and the colour bar
//! in the border. D turns them on and off in turn: off, numbers, numbers and bar, off again. Here
//! are the measures, the text and the chunky panel, without system calls, and they are tested on
//! the Mac; the game writes them on the screen and changes `COLOR00`.
//!
//! **The panel sits below the ema,** on the painting to the right of the field: far from the field
//! and from the pair's sprites, and outside the ema that the game redraws. It is rewritten in the
//! planes only when the text changes, twice a second, and costs little more than the ema; the
//! sprites would have been free for the CPU, but they are all taken and at most 64 pixels wide.

/// The raw code of D, which no longer moves the pair (`controls.rs`).
pub const KEY: u16 = 0x22;

/// The panel: width and height in hires pixels, and the corner on the screen.
pub const WIDTH: usize = 160;
/// The panel's height.
pub const HEIGHT: usize = 64;
/// The top left corner: below the ema, aligned to 16 pixels.
pub const CORNER: (usize, usize) = (400, 216);

/// The lines of text and the characters per line.
pub const LINES: usize = 7;
/// The characters of a line: 6 pixels each.
pub const COLUMNS: usize = WIDTH / ADVANCE;
/// The advance of a character and of a line.
const ADVANCE: usize = 6;
const LINE_HEIGHT: usize = 9;

/// The colour of the panel's background and that of the text: two of the fixed colours, the same
/// in every band and every season. Not colour 0, which the bar changes.
pub const PAPER: u8 = 1;
/// The colour of the text.
pub const INK: u8 = 2;

/// What is seen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Nothing: the game does nothing extra.
    #[default]
    Off,
    /// The panel.
    Panel,
    /// The panel and the colour bar.
    Bar,
}

impl Mode {
    /// The mode after a press of D.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::Panel,
            Self::Panel => Self::Bar,
            Self::Bar => Self::Off,
        }
    }
}

/// The bar's colours, 12-bit `0RGB`, per phase of the work.
pub mod bar {
    /// The game loop: the ticks.
    pub const CORE: u16 = 0x0F00;
    /// The drawing in the planes.
    pub const DRAW: u16 = 0x00F0;
    /// The colours and the buffer swap.
    pub const COLOURS: u16 = 0x000F;
    /// The sprite chains.
    pub const SPRITES: u16 = 0x0FF0;
    /// The copy of the chains to Chip RAM, after the vertical blank.
    pub const COMMIT: u16 = 0x0F0F;
    /// The wait for the frame's blits, before the buffer swap.
    pub const BLITS: u16 = 0x0FFF;
}

/// One loop, in µs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sample {
    /// The whole work, from the vertical blank.
    pub work: u32,
    /// The game's ticks.
    pub ticks: u32,
    /// The drawing, in the loops that draw.
    pub draw: Option<u32>,
    /// The colours and the buffer swap, in the loops that draw.
    pub colours: u32,
    /// The sprites.
    pub sprites: u32,
    /// The wait for the blits, in the loops that draw.
    pub blits: Option<u32>,
    /// The fields that passed without a loop.
    pub skipped: u32,
    /// The sprites that reached Chip RAM late.
    pub late: bool,
}

/// The sums of a half-second window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Window {
    fields: u32,
    updates: u32,
    work: u32,
    worst: u32,
    ticks: u32,
    draw: u32,
    colours: u32,
    sprites: u32,
    blits: u32,
    skipped: u32,
    late: u32,
}

/// What the game knows and the panel shows, besides the loops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    /// The stack used and the stack there is, in bytes.
    pub stack: (u32, u32),
    /// The moment of the game: calm, bloom, petals or change.
    pub moment: &'static [u8],
}

/// The debug layer: the mode, the measures and the panel's text.
#[derive(Clone, Copy, Debug)]
pub struct Overlay {
    /// What is seen.
    pub mode: Mode,
    window: Window,
    /// How long the window has lasted, in EClock ticks.
    elapsed: u32,
    skipped: u32,
    late: u32,
    /// The panel's text.
    pub lines: [[u8; COLUMNS]; LINES],
}

impl Default for Overlay {
    fn default() -> Self {
        Self::NEW
    }
}

impl Overlay {
    /// Off, without measures.
    pub const NEW: Self = Self {
        mode: Mode::Off,
        window: Window {
            fields: 0,
            updates: 0,
            work: 0,
            worst: 0,
            ticks: 0,
            draw: 0,
            colours: 0,
            sprites: 0,
            blits: 0,
            skipped: 0,
            late: 0,
        },
        elapsed: 0,
        skipped: 0,
        late: 0,
        lines: [[b' '; COLUMNS]; LINES],
    };

    /// A loop, which lasted `ticks` ticks of an EClock at `frequency` Hz since the previous one.
    /// True when the half-second window is full: then [`Self::finish`] is called.
    pub fn field(&mut self, sample: &Sample, ticks: u32, frequency: u32) -> bool {
        let window = &mut self.window;
        window.fields += 1;
        window.work += sample.work;
        window.worst = window.worst.max(sample.work);
        window.ticks += sample.ticks;
        if let Some(draw) = sample.draw {
            window.updates += 1;
            window.draw += draw;
            window.colours += sample.colours;
            window.blits += sample.blits.unwrap_or(0);
        }
        window.sprites += sample.sprites;
        window.skipped += sample.skipped;
        window.late += u32::from(sample.late);
        self.skipped += sample.skipped;
        self.late += u32::from(sample.late);
        self.elapsed = self.elapsed.saturating_add(ticks);
        self.elapsed >= frequency / 2
    }

    /// Writes the text of the full window and starts another one.
    pub fn finish(&mut self, state: &State, frequency: u32) {
        self.write(state, frequency);
        self.window = Window::default();
        self.elapsed = 0;
    }

    /// The text of the window just finished.
    fn write(&mut self, state: &State, frequency: u32) {
        let window = self.window;
        // Per second, in tenths: the loops times 10 times the frequency, divided by the time.
        let rate = |count: u32| {
            u32::try_from(u64::from(count) * 10 * u64::from(frequency) / u64::from(self.elapsed.max(1)))
                .unwrap_or(u32::MAX)
        };
        let average = |total: u32, count: u32| total / count.max(1) / 100;
        let mut lines = [[b' '; COLUMNS]; LINES];
        let mut put = |line: usize, parts: &[Part]| {
            let mut text = Text { line: &mut lines[line], at: 0 };
            for part in parts {
                match *part {
                    Part::Word(word) => text.word(word),
                    Part::Number(value) => text.number(value),
                    Part::Tenths(value) => text.tenths(value),
                }
            }
        };
        put(
            0,
            &[
                Part::Word(b"UPD "),
                Part::Tenths(rate(window.updates)),
                Part::Word(b" FIELDS "),
                Part::Tenths(rate(window.fields)),
            ],
        );
        put(
            1,
            &[
                Part::Word(b"MS "),
                Part::Tenths(average(window.work, window.fields)),
                Part::Word(b" WORST "),
                Part::Tenths(window.worst / 100),
            ],
        );
        put(
            2,
            &[
                Part::Word(b"SKIP "),
                Part::Number(window.skipped),
                Part::Word(b" "),
                Part::Number(self.skipped),
                Part::Word(b" LATE "),
                Part::Number(window.late),
                Part::Word(b" "),
                Part::Number(self.late),
            ],
        );
        put(
            3,
            &[
                Part::Word(b"STACK "),
                Part::Number(state.stack.0),
                Part::Word(b" OF "),
                Part::Number(state.stack.1),
            ],
        );
        put(4, &[Part::Word(b"NOW "), Part::Word(state.moment)]);
        put(
            5,
            &[
                Part::Word(b"CORE "),
                Part::Tenths(average(window.ticks, window.fields)),
                Part::Word(b" DRAW "),
                Part::Tenths(average(window.draw, window.updates)),
            ],
        );
        put(
            6,
            &[
                Part::Word(b"SPR "),
                Part::Tenths(average(window.sprites, window.fields)),
                Part::Word(b" COL "),
                Part::Tenths(average(window.colours, window.updates)),
                Part::Word(b" BLT "),
                Part::Tenths(average(window.blits, window.updates)),
            ],
        );
        self.lines = lines;
    }

    /// The panel in chunky, `WIDTH` × `HEIGHT`, with the fixed colours.
    pub fn render(&self, pixels: &mut [u8; WIDTH * HEIGHT]) {
        pixels.fill(PAPER);
        for (line, text) in self.lines.iter().enumerate() {
            for (column, &character) in text.iter().enumerate() {
                let rows = glyph(character);
                for (row, bits) in rows.iter().enumerate() {
                    let y = 1 + line * LINE_HEIGHT + row;
                    for dx in 0..5 {
                        if bits >> (4 - dx) & 1 == 1 {
                            pixels[y * WIDTH + 2 + column * ADVANCE + dx] = INK;
                        }
                    }
                }
            }
        }
    }
}

/// A piece of a line.
enum Part {
    Word(&'static [u8]),
    Number(u32),
    Tenths(u32),
}

/// A line written from the left; what does not fit is lost.
struct Text<'a> {
    line: &'a mut [u8; COLUMNS],
    at: usize,
}

impl Text<'_> {
    fn word(&mut self, word: &[u8]) {
        for &character in word {
            if let Some(slot) = self.line.get_mut(self.at) {
                *slot = character;
            }
            self.at += 1;
        }
    }

    fn number(&mut self, value: u32) {
        let mut digits = [0; 10];
        let mut count = 0;
        let mut rest = value;
        loop {
            digits[count] = b'0' + u8::try_from(rest % 10).unwrap_or(0);
            count += 1;
            rest /= 10;
            if rest == 0 {
                break;
            }
        }
        digits[..count].reverse();
        self.word(&digits[..count]);
    }

    fn tenths(&mut self, value: u32) {
        self.number(value / 10);
        self.word(b".");
        self.number(value % 10);
    }
}

/// The rows of a 5 × 7 character, five bits each from the top. Only capitals, digits, full stop
/// and space; the others are a small box.
#[must_use]
pub const fn glyph(character: u8) -> [u8; 7] {
    match character {
        b' ' => [0; 7],
        b'.' => [0, 0, 0, 0, 0, 0x0C, 0x0C],
        b'0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        b'1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        b'3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        b'4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        b'5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        b'6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        b'7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        b'8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        b'9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        b'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        b'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        b'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        b'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        b'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        b'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        b'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        b'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        b'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        b'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        b'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        b'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        b'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        b'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        b'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        b'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        b'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        b'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        b'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        b'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        b'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        b'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A],
        b'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        b'Y' => [0x11, 0x11, 0x11, 0x0A, 0x04, 0x04, 0x04],
        b'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        _ => [0x1F, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1F],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATE: State = State { stack: (8252, 16384), moment: b"CALM" };

    fn text(line: &[u8; COLUMNS]) -> String {
        String::from_utf8_lossy(line).trim_end().to_string()
    }

    #[test]
    fn d_turns_on_the_numbers_then_the_bar_then_nothing() {
        assert_eq!(Mode::default(), Mode::Off);
        assert_eq!(Mode::Off.next(), Mode::Panel);
        assert_eq!(Mode::Panel.next(), Mode::Bar);
        assert_eq!(Mode::Bar.next(), Mode::Off);
        assert_eq!(Overlay::default().mode, Mode::Off);
    }

    #[test]
    fn half_a_second_of_fields_writes_the_rates_and_the_times() {
        let mut overlay = Overlay::NEW;
        // A round EClock: half a second is exactly 25 fields.
        let frequency = 700_000;
        let field = frequency / 50;
        let drawn = Sample {
            work: 12_000,
            ticks: 900,
            draw: Some(8_000),
            colours: 1_000,
            sprites: 2_000,
            blits: Some(3_000),
            skipped: 0,
            late: false,
        };
        let plain = Sample {
            work: 4_000,
            ticks: 900,
            draw: None,
            colours: 0,
            sprites: 3_000,
            blits: None,
            skipped: 1,
            late: true,
        };
        let mut done = false;
        for index in 0..25 {
            assert!(!done, "the window ends only after half a second");
            done = overlay.field(if index % 2 == 0 { &drawn } else { &plain }, field, frequency);
        }
        assert!(done);
        overlay.finish(&STATE, frequency);
        let lines: Vec<String> = overlay.lines.iter().map(text).collect();
        assert_eq!(lines[0], "UPD 26.0 FIELDS 50.0");
        assert_eq!(lines[1], "MS 8.1 WORST 12.0");
        assert_eq!(lines[2], "SKIP 12 12 LATE 12 12");
        assert_eq!(lines[3], "STACK 8252 OF 16384");
        assert_eq!(lines[4], "NOW CALM");
        assert_eq!(lines[5], "CORE 0.9 DRAW 8.0");
        assert_eq!(lines[6], "SPR 2.4 COL 1.0 BLT 3.0");
        // The next window starts again, the totals do not.
        for _ in 0..25 {
            overlay.field(&plain, field, frequency);
        }
        overlay.finish(&STATE, frequency);
        assert_eq!(text(&overlay.lines[0]), "UPD 0.0 FIELDS 50.0");
        assert_eq!(text(&overlay.lines[2]), "SKIP 25 37 LATE 25 37");
    }

    #[test]
    fn a_line_too_long_loses_its_end() {
        let mut line = [b' '; COLUMNS];
        let mut text = Text { line: &mut line, at: 0 };
        text.word(&[b'A'; COLUMNS + 3]);
        text.number(u32::MAX);
        assert_eq!(line, [b'A'; COLUMNS]);
    }

    #[test]
    fn the_panel_is_ink_on_paper_inside_its_area() {
        let mut overlay = Overlay::NEW;
        overlay.lines[0][0] = b'1';
        overlay.lines[6][COLUMNS - 1] = b'?';
        let mut pixels = [0; WIDTH * HEIGHT];
        overlay.render(&mut pixels);
        assert!(pixels.iter().all(|pixel| *pixel == PAPER || *pixel == INK));
        // The first pixel of the one's top stroke, on row 1.
        assert_eq!(pixels[WIDTH + 2 + 2], INK);
        assert_eq!(pixels[0], PAPER);
        let ink = pixels.iter().map(|pixel| usize::from(*pixel == INK)).sum::<usize>();
        assert_eq!(ink, glyph(b'1').iter().chain(&glyph(b'?')).map(|row| row.count_ones() as usize).sum());
        const { assert!(CORNER.0 % 16 == 0 && WIDTH % 16 == 0) };
        const { assert!(LINES * LINE_HEIGHT < HEIGHT && COLUMNS * ADVANCE <= WIDTH) };
    }

    #[test]
    fn every_glyph_fits_five_columns_and_the_unknown_ones_are_a_box() {
        for character in 0..=255_u8 {
            assert!(glyph(character).iter().all(|row| *row < 32));
        }
        assert_eq!(glyph(b'a'), glyph(b'?'));
        assert_ne!(glyph(b'O'), glyph(b'0'));
    }
}
