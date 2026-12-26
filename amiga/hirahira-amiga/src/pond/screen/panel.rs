//! The panels of Settings and Scores: a card of paper over the petals, on the front playfield, with
//! what was under it kept to be put back.

use super::super::word;
use super::{PLANE, PLANES, Pond, ROW, SECTIONS, WORDS_AT};
use crate::memory::Memory;
use crate::pond::{Petal, Word};
use crate::save::Save;
use crate::sys::exec;

/// The card: its first byte and row, its bytes a row and its rows.
const LEFT: usize = 19;
const TOP: usize = 186;
const WIDE: usize = 43;
const HIGH: usize = 240;
/// The rows of the title and of the lines, and how far apart these are.
const TITLE: usize = TOP + 12;
const LINES: usize = TOP + 66;
const STEP: usize = 34;
/// The middle of the card, the left edge of the names, the middle and the right edge of the values.
const MIDDLE: usize = 324;
const NAME: usize = 204;
const VALUE: usize = 396;
const RIGHT: usize = 440;
/// The front playfield's colours: the paper, the line chosen, the rim, and the ink's tones.
const PAPER: u8 = 1;
const CHOSEN: u8 = 3;
const RIM: u8 = 5;
const INKS: [u8; 3] = [6, 5, 4];

/// The lines of Settings.
const SOUND: usize = 0;
const PACE: usize = 1;
const BACK: usize = 2;

/// A panel open.
pub struct Panel {
    petal: Petal,
    line: usize,
    /// The front planes under the card.
    under: Memory,
}

impl Panel {
    /// Opens the panel of `petal`; none if there is no memory for what it covers.
    #[optimize(size)]
    pub fn open(pond: &Pond, petal: Petal, save: &Save) -> Option<Self> {
        let panel = Self { petal, line: 0, under: Memory::if_free(WIDE * HIGH * PLANES, exec::MEMF_PUBLIC)? };
        pond.mark(false);
        panel.keep(pond, false);
        panel.draw(pond, save);
        Some(panel)
    }

    /// Copies what is under the card into its memory, or, if `back`, onto the screen.
    #[optimize(size)]
    fn keep(&self, pond: &Pond, back: bool) {
        for (index, at) in (0..PLANES)
            .flat_map(|plane| (TOP..TOP + HIGH).map(move |y| plane * PLANE + y * ROW + LEFT))
            .enumerate()
        {
            let under: *mut [u8; WIDE] = self.under.at(index * WIDE);
            let screen: *mut [u8; WIDE] = pond.chip.at(at);
            // SAFETY: a row of the card, inside the front planes and inside the memory.
            unsafe { if back { screen.write(under.read()) } else { under.write(screen.read()) } }
        }
    }

    /// Moves by `right` and `down`, or confirms the line: false when the panel is to be closed.
    #[optimize(size)]
    pub fn step(&mut self, pond: &Pond, save: &mut Save, (right, down): (i32, i32), confirm: bool) -> bool {
        if self.petal == Petal::Scores {
            return !confirm;
        }
        if confirm && self.line == BACK {
            return false;
        }
        let line = match down {
            1 => (self.line + 1).min(BACK),
            -1 => self.line.saturating_sub(1),
            _ => self.line,
        };
        let step = if confirm { 1 } else { right };
        if line == self.line && step == 0 {
            return true;
        }
        self.line = line;
        match self.line {
            SOUND if step != 0 => save.sound = !save.sound,
            // Enter goes round, the arrows stop at the ends.
            PACE if confirm => save.pace = (save.pace + 1) % 5,
            PACE => save.pace = save.pace.saturating_add_signed(step as i8).min(4),
            _ => {}
        }
        self.draw(pond, save);
        true
    }

    /// Puts back what was under the card.
    #[optimize(size)]
    pub fn close(self, pond: &Pond) {
        self.keep(pond, true);
        pond.mark(true);
    }

    /// The card with its lines.
    #[optimize(size)]
    pub fn draw(&self, pond: &Pond, save: &Save) {
        fill(pond, (LEFT, TOP), (WIDE, HIGH), RIM);
        fill(pond, (LEFT, TOP + 2), (WIDE, HIGH - 4), PAPER);
        let word = |index: usize| {
            // SAFETY: the words' section, unpacked when the pond opened and only read.
            Word::find(
                unsafe { core::slice::from_raw_parts(pond.rest.start().add(WORDS_AT), SECTIONS[5]) },
                index,
            )
        };
        let centred = |index: usize, x: usize, y: usize| {
            let word = word(index);
            write(pond, &word, x - word.width / 2, y);
        };
        if self.petal == Petal::Scores {
            centred(word::BEST, MIDDLE, TITLE);
            if save.best[0] == 0 {
                centred(word::NONE, MIDDLE, LINES + 2 * STEP);
            }
            for (row, &score) in save.best.iter().enumerate().filter(|(_, score)| **score > 0) {
                let y = LINES + row * STEP;
                write(pond, &word(row + 1), NAME, y);
                let (mut rest, mut x) = (score, RIGHT);
                while rest > 0 {
                    let digit = word((rest % 10) as usize);
                    x -= digit.width;
                    write(pond, &digit, x, y);
                    // Room between the figures.
                    x -= 2;
                    rest /= 10;
                }
            }
            return;
        }
        centred(word::SETTINGS, MIDDLE, TITLE);
        fill(pond, (LEFT + 3, LINES + STEP * self.line - 1), (WIDE - 6, STEP - 2), CHOSEN);
        write(pond, &word(word::SOUND), NAME, LINES);
        centred(if save.sound { word::ON } else { word::OFF }, VALUE, LINES);
        write(pond, &word(word::PACE), NAME, LINES + STEP);
        centred(word::PACES + usize::from(save.pace), VALUE, LINES + STEP);
        write(pond, &word(word::BACK), NAME, LINES + 2 * STEP);
    }
}

/// Fills `wide` bytes by `high` rows of the front playfield from byte `left` of row `top`.
#[optimize(size)]
fn fill(pond: &Pond, (left, top): (usize, usize), (wide, high): (usize, usize), colour: u8) {
    for plane in 0..PLANES {
        let byte = if colour >> plane & 1 == 1 { 0xFF } else { 0 };
        for y in top..top + high {
            // SAFETY: inside the front planes: the card is.
            unsafe { pond.chip.start().add(plane * PLANE + y * ROW + left).write_bytes(byte, wide) };
        }
    }
}

/// Writes `word` with its corner at `left`, `top`.
#[optimize(size)]
fn write(pond: &Pond, word: &Word<'_>, left: usize, top: usize) {
    for y in 0..word.height {
        for x in 0..word.width {
            let tone = word.tone(x, y);
            if tone == 0 {
                continue;
            }
            let colour = INKS[usize::from(tone) - 1];
            let (at, bit) = ((top + y) * ROW + (left + x) / 8, 0x80_u8 >> ((left + x) % 8));
            for plane in 0..PLANES {
                // SAFETY: inside the front planes: the words are inside the card.
                unsafe {
                    let byte = pond.chip.start().add(plane * PLANE + at);
                    let kept = byte.read_volatile() & !bit;
                    byte.write_volatile(if colour >> plane & 1 == 1 { kept | bit } else { kept });
                }
            }
        }
    }
}
