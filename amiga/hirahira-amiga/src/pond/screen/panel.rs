//! The panels of Play, Settings and Scores: a card of paper over the petals, on the front playfield, with
//! what was under it kept to be put back.

use hirahira_garden::Date;

use super::super::word;
use super::{PLANE, PLANES, Pond, ROW, SECTIONS, WORDS_AT};
use crate::memory::Memory;
use crate::pond::{Petal, Word};
use crate::save::Save;
use crate::sys::exec;
use crate::today::{self, Card, Play};

/// The card: its first byte and row, its bytes a row and its rows.
const LEFT: usize = 19;
const TOP: usize = 186;
const WIDE: usize = 43;
const HIGH: usize = 240;
/// The rows of the title and of the lines, and how far apart these are.
const TITLE: usize = TOP + 12;
const LINES: usize = TOP + 66;
const STEP: usize = 34;
/// The first of the lines of Play, which has no title.
const PLAY: usize = TOP + 20;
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

/// What becomes of a panel after a key.
pub enum After {
    Open,
    Closed,
    Play(Play),
}

/// A panel open.
pub struct Panel {
    petal: Petal,
    line: usize,
    /// What Play asks.
    card: Card,
    /// Scores shows the table of the day.
    of_day: bool,
    /// That day: of the garden just ended, or the last with a score.
    day: Option<Date>,
    /// The front planes under the card.
    under: Memory,
}

impl Panel {
    /// Opens the panel of `petal`; none if there is no memory for what it covers.
    #[optimize(size)]
    pub fn open(pond: &Pond, petal: Petal, save: &Save, ended: Option<Date>) -> Option<Self> {
        let under = Memory::if_free(WIDE * HIGH * PLANES, exec::MEMF_PUBLIC)?;
        let card = Card::new(today::clock(), save.garden.day);
        let panel =
            Self { petal, line: 0, card, of_day: ended.is_some(), day: ended.or(save.garden.day), under };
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

    /// Moves by `right` and `down`, or confirms the line.
    #[optimize(size)]
    pub fn step(&mut self, pond: &Pond, save: &mut Save, (right, down): (i32, i32), confirm: bool) -> After {
        match self.petal {
            Petal::Play => match self.card.step((right, down), confirm) {
                today::Step::Still => return After::Open,
                today::Step::Changed => {}
                today::Step::Close => return After::Closed,
                today::Step::Play(play) => return After::Play(play),
            },
            Petal::Scores => {
                if confirm {
                    return After::Closed;
                }
                if right == 0 {
                    return After::Open;
                }
                self.of_day = !self.of_day;
            }
            _ => {
                if confirm && self.line == BACK {
                    return After::Closed;
                }
                if !confirm && (right, down) == (0, 0) {
                    return After::Open;
                }
                self.set(save, (right, down), confirm);
            }
        }
        self.draw(pond, save);
        After::Open
    }

    /// A key on Settings, which changes `save`.
    #[optimize(size)]
    fn set(&mut self, save: &mut Save, (right, down): (i32, i32), confirm: bool) {
        let line = match down {
            1 => (self.line + 1).min(BACK),
            -1 => self.line.saturating_sub(1),
            _ => self.line,
        };
        let step = if confirm { 1 } else { right };
        self.line = line;
        match self.line {
            SOUND if step != 0 => save.sound = !save.sound,
            // Enter goes round, the arrows stop at the ends.
            PACE if confirm => save.pace = (save.pace + 1) % 5,
            PACE => save.pace = save.pace.saturating_add_signed(step as i8).min(4),
            _ => {}
        }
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
        // A number that ends at `right`: where it begins.
        let number = |mut rest: u32, right: usize, y: usize| {
            let mut x = right;
            loop {
                let digit = word((rest % 10) as usize);
                x -= digit.width;
                write(pond, &digit, x, y);
                // Room between the figures.
                x -= 2;
                rest /= 10;
                if rest == 0 {
                    return x;
                }
            }
        };
        let chosen = |top: usize| fill(pond, (LEFT + 3, top - 1), (WIDE - 6, STEP - 2), CHOSEN);
        let parts = |date: Date| [u32::from(date.day), u32::from(date.month), date.year.unsigned_abs()];
        if self.petal == Petal::Play {
            chosen(PLAY + STEP * self.card.line as usize);
            let [day, month, year] = parts(self.card.date);
            let lines = [
                (word::ENDLESS, 0),
                (word::TODAY, save.garden.of(self.card.date)[0]),
                (word::DAY, day),
                (word::MONTH, month),
                (word::YEAR, year),
                (word::BACK, 0),
            ];
            for (row, (name, value)) in lines.into_iter().enumerate() {
                write(pond, &word(name), NAME, PLAY + row * STEP);
                if value > 0 {
                    number(value, RIGHT, PLAY + row * STEP);
                }
            }
            return;
        }
        if self.petal == Petal::Scores {
            let day = self.day.filter(|_| self.of_day);
            let table = if self.of_day { day.map_or([0; _], |day| save.garden.of(day)) } else { save.best };
            match day {
                // The day of the table, written beside its name.
                Some(day) => {
                    write(pond, &word(word::TODAY), NAME, TITLE);
                    parts(day).into_iter().rev().fold(RIGHT, |right, part| number(part, right, TITLE) - 8);
                }
                None => centred(if self.of_day { word::TODAY } else { word::BEST }, MIDDLE, TITLE),
            }
            if table[0] == 0 && !self.of_day {
                centred(word::NONE, MIDDLE, LINES + 2 * STEP);
            }
            for (row, &score) in table.iter().enumerate().filter(|(_, score)| **score > 0) {
                let y = LINES + row * STEP;
                write(pond, &word(row + 1), NAME, y);
                number(score, RIGHT, y);
            }
            return;
        }
        centred(word::SETTINGS, MIDDLE, TITLE);
        chosen(LINES + STEP * self.line);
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
