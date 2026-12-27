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
//!
//! The pause is the same card with other words, "Paused" and "Press P to resume": it stays as long
//! as the game stands still, the music goes on, distant.
//!
//! The menu, which Esc opens as on the desktop, is the same card with three rows: Resume, the sound
//! on or off, and Quit, which asks. The row chosen is a bar in the faded ink with its words in the
//! colour of the paper, drawn from the card as it is copied ([`mark`]).
//!
//! The joystick opens the menu and answers every card too ([`Question::act`]).

use hirahira_controls::Action;

use crate::controls::{code, codes};
use crate::stick::Act;

/// The raw code of Q, which no longer turns the pair.
pub const KEY: u16 = code(Action::Quit);
/// The raw code of P, which pauses and resumes.
pub const PAUSE: u16 = code(Action::Pause);
/// The raw codes that open the menu, and close it: Esc.
const MENU: u128 = codes(Action::OpenMenu, 0);
const BACK: u128 = codes(Action::Back, 0);
/// Those that go up and down its rows, change the sound and take a row.
const UP: u128 = codes(Action::ChooseRow, 0);
const DOWN: u128 = codes(Action::ChooseRow, 1);
const CHANGE: u128 = codes(Action::ChangeValue, 0) | codes(Action::ChangeValue, 1);
const CONFIRM: u128 = codes(Action::Confirm, 0);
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

/// What a key does to the cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Nothing: the key belongs to the game.
    Pass,
    /// A card has to be shown, the first or in place of the other: the game stands still.
    Shown,
    /// The card goes away and the game resumes.
    Resumed,
    /// The game ends: the answer is yes.
    Quit,
    /// The sound goes off or on, and the menu shows it.
    Sound,
    /// A card is open and the key is none of its own: the game does not see it.
    Ignored,
}

/// The cards, in the order of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    /// "Quit HiraHira?"
    Quit,
    /// "Paused", and how to resume.
    Pause,
    /// The menu, with the sound on.
    Menu,
    /// The menu, with the sound off.
    Silent,
}

/// The rows of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Resume,
    Sound,
    Quit,
}

impl Row {
    const ALL: [Self; 3] = [Self::Resume, Self::Sound, Self::Quit];
}

/// What stops the game: the pause, and the menu and the question, which may be opened during a pause
/// too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Question {
    asked: bool,
    menu: Option<Row>,
    paused: bool,
}

impl Question {
    /// The card to show, if the game stands still.
    #[must_use]
    pub const fn card(&self) -> Option<Card> {
        if self.asked {
            Some(Card::Quit)
        } else if self.menu.is_some() {
            Some(Card::Menu)
        } else if self.paused {
            Some(Card::Pause)
        } else {
            None
        }
    }

    /// The row chosen, if the menu is what is shown.
    #[must_use]
    pub const fn row(&self) -> Option<Row> {
        if self.asked { None } else { self.menu }
    }

    /// The game stands still.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.asked || self.menu.is_some() || self.paused
    }

    /// The game does not stop after all: it had no memory to show the card.
    pub const fn cancel(&mut self) {
        (self.asked, self.menu, self.paused) = (false, None, false);
    }

    /// What was open closes: the pause below it, if the game was paused, or the game again.
    const fn close(&mut self) -> Step {
        (self.asked, self.menu) = (false, None);
        if self.paused { Step::Shown } else { Step::Resumed }
    }

    /// A key on the menu, pressed, with row `row` chosen.
    const fn choose(&mut self, row: Row, key: u128) -> Step {
        if BACK & key != 0 {
            return self.close();
        }
        if (UP | DOWN) & key != 0 {
            let next = if DOWN & key != 0 { 1 } else { Row::ALL.len() - 1 };
            self.menu = Some(Row::ALL[(row as usize + next) % Row::ALL.len()]);
            return Step::Shown;
        }
        let confirm = CONFIRM & key != 0;
        match row {
            Row::Resume if confirm => {
                self.paused = false;
                self.close()
            }
            Row::Sound if confirm || CHANGE & key != 0 => Step::Sound,
            Row::Quit if confirm => {
                self.close();
                self.asked = true;
                Step::Shown
            }
            _ => Step::Ignored,
        }
    }

    /// A keyboard event, the raw code with the release bit: Q asks, P pauses and resumes, Esc opens
    /// the menu; an answer that is no goes back to the pause, if the game was paused.
    pub const fn key(&mut self, code: u16) -> Step {
        if self.asked {
            return match answer(code) {
                Some(Answer::Yes) => {
                    self.asked = false;
                    Step::Quit
                }
                Some(Answer::No) => self.close(),
                None => Step::Ignored,
            };
        }
        if code == KEY {
            (self.asked, self.menu) = (true, None);
            Step::Shown
        } else if let Some(row) = self.menu {
            if code < 128 { self.choose(row, 1 << code) } else { Step::Ignored }
        } else if code < 128 && MENU & 1 << code != 0 {
            self.menu = Some(Row::Resume);
            Step::Shown
        } else if code == PAUSE {
            self.paused = !self.paused;
            if self.paused { Step::Shown } else { Step::Resumed }
        } else if !self.paused {
            Step::Pass
        } else {
            Step::Ignored
        }
    }

    /// The joystick, on a card or with its two buttons together: they open the menu, and from any card
    /// they go straight back to the game. The first button takes the row, says yes to the question and
    /// ends the pause; the second closes the menu and says no.
    pub const fn act(&mut self, act: Act) -> Step {
        if matches!(act, Act::Both) {
            if self.is_open() {
                self.cancel();
                return Step::Resumed;
            }
            self.menu = Some(Row::Resume);
            return Step::Shown;
        }
        if let Some(row) = self.row() {
            let key = match act {
                Act::Up => UP,
                Act::Down => DOWN,
                Act::Across => CHANGE,
                Act::Back => BACK,
                _ => CONFIRM,
            };
            return self.choose(row, key);
        }
        match act {
            Act::Confirm if self.asked => {
                self.asked = false;
                Step::Quit
            }
            Act::Back if self.asked => self.close(),
            Act::Confirm if self.paused => {
                self.paused = false;
                Step::Resumed
            }
            _ => Step::Ignored,
        }
    }
}

/// The card: width and height in hires pixels, and the corner on the screen.
pub const WIDTH: usize = 160;
/// The card's height: even, so that its rims are two rows, one per field.
pub const HEIGHT: usize = 72;
/// The top left corner: below the ema and centred on it, above the service ema, on a word.
pub const CORNER: (usize, usize) = (432, 296);

/// A card, packed: four pixels per byte, two bits each, from the high ones.
pub const PACKED: usize = WIDTH * HEIGHT / 4;
/// The cards, in the order of [`Card`].
pub const CARDS: usize = 4;
/// The top of the first row of the menu, and the height of each: as the assets write them.
const ROWS_TOP: usize = 3;
const ROW_HEIGHT: usize = 22;
/// Between the bar of the row chosen and the sides of the card.
const BAR_SIDE: usize = 5;

/// Row `row` of the card from its packed bytes, in chunky: as it is written to the screen, a row
/// at a time, so that the whole card is never unpacked in memory.
pub fn unpack_row(packed: &[u8; PACKED], row: usize, pixels: &mut [u8; WIDTH]) {
    let line = &packed[(row % HEIGHT) * WIDTH / 4..][..WIDTH / 4];
    for (index, pixel) in pixels.iter_mut().enumerate() {
        *pixel = line[index / 4] >> (6 - 2 * (index % 4)) & 3;
    }
}

/// The bar of row `chosen` of the menu, on line `line` of its card in `pixels`: the paper becomes the
/// faded ink, and the ink the paper.
pub fn mark(chosen: Row, line: usize, pixels: &mut [u8; WIDTH]) {
    let top = ROWS_TOP + ROW_HEIGHT * chosen as usize;
    if (top..top + ROW_HEIGHT).contains(&line) {
        for pixel in &mut pixels[BAR_SIDE..WIDTH - BAR_SIDE] {
            *pixel = [2, 2, 1][usize::from(*pixel % 3)];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::layout::{EMA, SCREEN_HEIGHT, SCREEN_WIDTH, SILK};

    /// The release bit in the raw codes.
    const RELEASE: u16 = 0x80;
    const ESC: u16 = 0x45;
    const UP: u16 = 0x4C;
    const DOWN: u16 = 0x4D;

    #[test]
    fn escape_opens_the_menu_whose_rows_go_round_and_closes_it() {
        let mut question = Question::default();
        assert_eq!((question.key(ESC), question.card()), (Step::Shown, Some(Card::Menu)));
        for (code, row) in [(DOWN, Row::Sound), (0x21, Row::Quit), (DOWN, Row::Resume), (UP, Row::Quit)] {
            assert_eq!((question.key(code), question.row()), (Step::Shown, Some(row)), "{code:#x}");
        }
        for code in [ESC | RELEASE, PAUSE, 0x4F, 0x36] {
            assert_eq!(question.key(code), Step::Ignored, "{code:#x}");
        }
        assert_eq!((question.key(ESC), question.row()), (Step::Resumed, None));
        assert!(!question.is_open());
    }

    #[test]
    fn each_row_of_the_menu_does_what_it_says() {
        for confirm in [0x44, 0x43, 0x40] {
            let mut question = Question::default();
            question.key(PAUSE);
            question.key(ESC);
            assert_eq!(question.key(0x4F), Step::Ignored, "Resume has no value");
            assert_eq!(question.key(confirm), Step::Resumed, "Resume ends the pause below too");
            assert!(!question.is_open());
            question.key(ESC);
            question.key(DOWN);
            for code in [confirm, 0x4F, 0x4E] {
                assert_eq!((question.key(code), question.row()), (Step::Sound, Some(Row::Sound)));
            }
            question.key(DOWN);
            assert_eq!((question.key(confirm), question.card()), (Step::Shown, Some(Card::Quit)));
            assert_eq!(question.row(), None);
            assert_eq!(question.key(0x36), Step::Resumed, "no goes back to the game");
        }
        let mut question = Question::default();
        question.key(ESC);
        assert_eq!((question.key(KEY), question.card()), (Step::Shown, Some(Card::Quit)), "Q asks");
    }

    #[test]
    fn the_joystick_opens_the_menu_and_answers_every_card() {
        let mut question = Question::default();
        assert_eq!(question.act(Act::Confirm), Step::Ignored, "no card");
        assert_eq!((question.act(Act::Both), question.row()), (Step::Shown, Some(Row::Resume)));
        assert_eq!(question.act(Act::Confirm), Step::Resumed);
        question.act(Act::Both);
        assert_eq!((question.act(Act::Down), question.row()), (Step::Shown, Some(Row::Sound)));
        assert_eq!((question.act(Act::Across), question.act(Act::Confirm)), (Step::Sound, Step::Sound));
        assert_eq!(question.act(Act::Back), Step::Resumed);
        question.act(Act::Both);
        assert_eq!((question.act(Act::Up), question.row()), (Step::Shown, Some(Row::Quit)));
        assert_eq!((question.act(Act::Confirm), question.card()), (Step::Shown, Some(Card::Quit)));
        assert_eq!(question.act(Act::Down), Step::Ignored);
        assert_eq!(question.act(Act::Back), Step::Resumed);
        question.key(KEY);
        assert_eq!(question.act(Act::Confirm), Step::Quit);
        question.key(PAUSE);
        assert_eq!(question.act(Act::Back), Step::Ignored, "a pause says no to nothing");
        assert_eq!(question.act(Act::Confirm), Step::Resumed);
        for keys in [[PAUSE, KEY], [PAUSE, ESC], [KEY, 0x7F], [PAUSE, 0x7F]] {
            for key in keys {
                question.key(key);
            }
            assert_eq!((question.act(Act::Both), question.card()), (Step::Resumed, None), "{keys:x?}");
        }
    }

    #[test]
    fn the_bar_covers_the_row_chosen_and_only_it() {
        for (index, row) in Row::ALL.into_iter().enumerate() {
            for line in 0..HEIGHT {
                let mut pixels = [2; WIDTH];
                (pixels[40], pixels[41]) = (0, 1);
                mark(row, line, &mut pixels);
                let inside =
                    (ROWS_TOP + ROW_HEIGHT * index..ROWS_TOP + ROW_HEIGHT * (index + 1)).contains(&line);
                let expected = if inside { [1, 2, 2, 1] } else { [2, 0, 1, 2] };
                assert_eq!(pixels[39..43], expected, "{row:?}, line {line}");
                assert_eq!((pixels[0], pixels[WIDTH - 1]), (2, 2));
            }
        }
        const { assert!(ROWS_TOP + ROW_HEIGHT * Row::ALL.len() <= HEIGHT - 2) };
    }

    #[test]
    fn q_asks_and_during_the_game_the_other_keys_belong_to_the_game() {
        let mut question = Question::default();
        assert!(!question.is_open());
        for code in [0x4F, 0x31, 0x15, 0x36, KEY | RELEASE, ESC | RELEASE] {
            assert_eq!(question.key(code), Step::Pass, "{code:#x}");
        }
        assert_eq!(question.key(KEY), Step::Shown);
        assert!(question.is_open());
        question.cancel();
        assert!(!question.is_open());
        assert_eq!(question.key(KEY), Step::Shown);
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
            assert_eq!(question.key(ESC), Step::Shown, "afterwards Esc opens the menu again");
        }
    }

    #[test]
    fn p_pauses_until_p_again_and_the_question_can_be_asked_meanwhile() {
        let mut question = Question::default();
        assert_eq!((question.key(PAUSE), question.card()), (Step::Shown, Some(Card::Pause)));
        for code in [PAUSE | RELEASE, 0x4F, 0x40, 0x44, 0x36, 0x7F] {
            assert_eq!(question.key(code), Step::Ignored, "{code:#x}");
        }
        assert_eq!((question.key(KEY), question.card()), (Step::Shown, Some(Card::Quit)));
        assert_eq!(question.key(PAUSE), Step::Ignored, "the question wants its answer");
        assert_eq!((question.key(0x36), question.card()), (Step::Shown, Some(Card::Pause)), "still paused");
        assert_eq!((question.key(PAUSE), question.card()), (Step::Resumed, None));
        question.key(PAUSE);
        assert_eq!((question.key(ESC), question.card()), (Step::Shown, Some(Card::Menu)));
        assert_eq!((question.key(ESC), question.card()), (Step::Shown, Some(Card::Pause)), "still paused");
        question.cancel();
        assert!(!question.is_open());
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
        const CARD: [u8; PACKED] =
            *include_bytes!("../../../assets/build/amiga/question.hhq").first_chunk().unwrap();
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
