//! Il livello di debug: un pannello con le misure del ciclo, aggiornato due volte al secondo, e
//! la barra a colori del bordo. D li accende e li spegne a turno: spento, numeri, numeri e
//! barra, di nuovo spento. Qui ci sono le misure, il testo e il pannello in chunky, senza chiamate, e si
//! provano sul Mac; il gioco li scrive sullo schermo e cambia `COLOR00`.
//!
//! **Il pannello sta sotto l'ema,** sul dipinto a destra del campo: lontano dal campo e dagli
//! sprite della coppia, e fuori dall'ema che il gioco ridisegna. Si riscrive nei piani solo
//! quando cambia il testo, due volte al secondo, e costa poco più dell'ema; gli sprite sarebbero
//! stati gratis per la CPU, ma sono tutti occupati e larghi al più 64 pixel.

/// Il codice raw di D, che non sposta più la coppia (`controls.rs`).
pub const KEY: u16 = 0x22;

/// Il pannello: larghezza e altezza in pixel hires, e l'angolo sullo schermo.
pub const WIDTH: usize = 160;
/// L'altezza del pannello.
pub const HEIGHT: usize = 64;
/// L'angolo in alto a sinistra: sotto l'ema, allineato a 16 pixel.
pub const CORNER: (usize, usize) = (400, 216);

/// Le righe di testo e i caratteri per riga.
pub const LINES: usize = 7;
/// I caratteri di una riga: 6 pixel l'uno.
pub const COLUMNS: usize = WIDTH / ADVANCE;
/// Il passo di un carattere e di una riga.
const ADVANCE: usize = 6;
const LINE_HEIGHT: usize = 9;

/// Il colore dello sfondo del pannello e quello del testo: due dei colori fissi, uguali in ogni
/// fascia e in ogni stagione. Non il colore 0, che la barra cambia.
pub const PAPER: u8 = 1;
/// Il colore del testo.
pub const INK: u8 = 2;

/// Che cosa si vede.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Niente: il gioco non fa nulla in più.
    #[default]
    Off,
    /// Il pannello.
    Panel,
    /// Il pannello e la barra a colori.
    Bar,
}

impl Mode {
    /// Il modo dopo una pressione di D.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::Panel,
            Self::Panel => Self::Bar,
            Self::Bar => Self::Off,
        }
    }
}

/// I colori della barra, `0RGB` a 12 bit, per fase del lavoro.
pub mod bar {
    /// Il ciclo del gioco: i tick.
    pub const CORE: u16 = 0x0F00;
    /// Il disegno nei piani.
    pub const DRAW: u16 = 0x00F0;
    /// I colori e il cambio di buffer.
    pub const COLOURS: u16 = 0x000F;
    /// Le catene degli sprite.
    pub const SPRITES: u16 = 0x0FF0;
    /// La copia delle catene in Chip RAM, dopo il vertical blank.
    pub const COMMIT: u16 = 0x0F0F;
    /// L'attesa dei blit del fotogramma, prima del cambio di buffer.
    pub const BLITS: u16 = 0x0FFF;
}

/// Un giro del ciclo, in µs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sample {
    /// Il lavoro intero, dal vertical blank.
    pub work: u32,
    /// I tick del gioco.
    pub ticks: u32,
    /// Il disegno, nei giri che disegnano.
    pub draw: Option<u32>,
    /// I colori e il cambio di buffer, nei giri che disegnano.
    pub colours: u32,
    /// Gli sprite.
    pub sprites: u32,
    /// L'attesa dei blit, nei giri che disegnano.
    pub blits: Option<u32>,
    /// I semiquadri passati senza un giro.
    pub skipped: u32,
    /// Gli sprite arrivati tardi in Chip RAM.
    pub late: bool,
}

/// Le somme di una finestra di mezzo secondo.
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

/// Quello che il gioco sa e il pannello mostra, oltre ai giri.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    /// La pila usata e quella che c'è, in byte.
    pub stack: (u32, u32),
    /// Il momento della partita: calma, sboccio, petali o cambio.
    pub moment: &'static [u8],
}

/// Il livello di debug: il modo, le misure e il testo del pannello.
#[derive(Clone, Copy, Debug)]
pub struct Overlay {
    /// Che cosa si vede.
    pub mode: Mode,
    window: Window,
    /// Da quanto dura la finestra, in tick dell'EClock.
    elapsed: u32,
    skipped: u32,
    late: u32,
    /// Il testo del pannello.
    pub lines: [[u8; COLUMNS]; LINES],
}

impl Default for Overlay {
    fn default() -> Self {
        Self::NEW
    }
}

impl Overlay {
    /// Spento, senza misure.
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

    /// Un giro, durato `ticks` tick di un EClock a `frequency` Hz dal precedente. Vero quando la
    /// finestra di mezzo secondo è piena: allora si chiama [`Self::finish`].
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

    /// Scrive il testo della finestra piena e ne comincia un'altra.
    pub fn finish(&mut self, state: &State, frequency: u32) {
        self.write(state, frequency);
        self.window = Window::default();
        self.elapsed = 0;
    }

    /// Il testo della finestra appena finita.
    fn write(&mut self, state: &State, frequency: u32) {
        let window = self.window;
        // Per secondo, in decimi: i giri per 10 per la frequenza, diviso il tempo.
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

    /// Il pannello in chunky, `WIDTH` × `HEIGHT`, con i colori fissi.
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

/// Un pezzo di una riga.
enum Part {
    Word(&'static [u8]),
    Number(u32),
    Tenths(u32),
}

/// Una riga che si scrive da sinistra; quello che non ci sta si perde.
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

/// Le righe di un carattere 5 × 7, cinque bit l'una dall'alto. Solo maiuscole, cifre, punto e
/// spazio; gli altri sono un quadratino.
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
        // Un EClock tondo: mezzo secondo sono 25 semiquadri esatti.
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
            assert!(!done, "la finestra finisce solo dopo mezzo secondo");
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
        // La finestra dopo ricomincia, i totali no.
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
        // Il primo pixel del trattino in alto dell'uno, alla riga 1.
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
