//! The question before quitting (ADR 0026): Q pauses the game, and below the ema a washi card asks
//! "Quit HiraHira?" in EB Garamond, with the answers beside their keys. Y, Q pressed again or
//! Return quit, as Esc does during the game; N or Esc take the game back to where it was. Esc
//! during the game still quits at once, as before: in the question it means no.
//!
//! The card comes already written and packed from the assets, `question.hhq`
//! (`crates/hirahira_assets/src/amiga/question.rs`): the game unpacks it when the question is asked
//! and puts it into the planes of the two buffers with the CPU, like the service ema below it
//! (`service.rs`); when the answer is no, the painting below goes back in its place. While the game
//! plays it costs nothing: only the check of a flag. Here are the keys and the card's place,
//! without system calls, tested on the Mac.

use hirahira_controls::Action;

use crate::controls::{code, codes};

/// The raw code of Q, which no longer turns the pair.
pub const KEY: u16 = code(Action::Quit);
/// The raw codes that answer yes, as bits: Y, Q, Return, Enter.
const YES: u128 = codes(Action::Yes, 0);
/// Those that answer no: N, Esc.
const NO: u128 = codes(Action::No, 0);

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
    if code >= 128 {
        return None;
    }
    let key = 1_u128 << code;
    if YES & key != 0 {
        Some(Answer::Yes)
    } else if NO & key != 0 {
        Some(Answer::No)
    } else {
        None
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

/// The card, packed: four pixels per byte, two bits each, from the high ones.
pub const PACKED: usize = WIDTH * HEIGHT / 4;

/// Row `row` of the card from its packed bytes, in chunky: as it is written to the screen, a row
/// at a time, so that the whole card is never unpacked in memory.
pub fn unpack_row(packed: &[u8; PACKED], row: usize, pixels: &mut [u8; WIDTH]) {
    let line = &packed[(row % HEIGHT) * WIDTH / 4..][..WIDTH / 4];
    for (index, pixel) in pixels.iter_mut().enumerate() {
        *pixel = line[index / 4] >> (6 - 2 * (index % 4)) & 3;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::layout::{EMA, SCREEN_HEIGHT, SCREEN_WIDTH, SILK};

    /// The release bit in the raw codes.
    const RELEASE: u16 = 0x80;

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
    fn the_card_of_the_assets_unpacks_row_by_row_with_its_faded_rim_and_the_paper_inside() {
        const CARD: [u8; PACKED] = *include_bytes!("../../../assets/build/amiga/question.hhq");
        let (faded, paper) = (1, 2);
        let mut row = [9; WIDTH];
        unpack_row(&CARD, 0, &mut row);
        assert!(row.iter().all(|&pixel| pixel == faded), "the rim on top");
        unpack_row(&CARD, 4, &mut row);
        assert_eq!((row[0], row[1], row[4], row[WIDTH - 1]), (faded, faded, paper, faded));
        let mut again = [9; WIDTH];
        unpack_row(&CARD, HEIGHT + 4, &mut again);
        assert_eq!(again, row, "the rows go round the card");
    }
}
