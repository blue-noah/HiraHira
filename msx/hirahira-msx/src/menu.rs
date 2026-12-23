//! The menu before the game, the question before leaving it, and the best scores of the session.
//!
//! They are written in light ink on the veil of the field, which is empty then, with a blossom beside the
//! chosen row: the falling pair's sprite. Up and down move it, the space bar, Return or the first
//! button of the joystick choose, Esc or the second button go back.

use crate::controls::{self, BACK, CHOOSE, DOWN, NO, UP, YES};
use crate::screen::{FIELD_WIDTH, Text, assets, write_number, write_text};
use crate::{marks, note, screen, sound, vdp};

/// The frames an arrow is held before it moves again, and then between a move and the next.
const FIRST_REPEAT: u8 = 24;
const REPEAT: u8 = 10;

/// The first row of the choices, the next one's distance, and where their words start.
const ROWS_Y: u16 = assets::FIELD_Y + 64;
const ROW: u16 = 26;
const WORDS_X: u16 = assets::FIELD_X + 30;
const MARKER_X: u16 = assets::FIELD_X + 8;
/// The question, above its answers.
const QUESTION_Y: u16 = assets::FIELD_Y + 36;
/// The heading of the scores, the first of them and the distance to the next.
const HEADING_Y: u16 = assets::FIELD_Y + 12;
const SCORES_Y: u16 = assets::FIELD_Y + 34;
const SCORE_ROW: u16 = 15;
const MIDDLE: u16 = assets::FIELD_X + FIELD_WIDTH / 2;

/// The best scores kept, as on the desktop.
const BEST: usize = 10;

/// The best scores of the session, the highest first, zero where there is none yet. openMSX's
/// script reads them.
#[unsafe(no_mangle)]
pub static mut BEST_SCORES: [u32; BEST] = [0; BEST];

/// [`Menu::play`], in the far bank ([`crate::far`]).
pub extern "C" fn open(menu: &mut Menu) {
    menu.play();
}

/// [`Menu::asks`], in the far bank.
pub extern "C" fn ask(menu: &mut Menu) {
    menu.leaves = menu.asks();
}

pub struct Menu {
    /// Grows while the menu waits, so that the player's time makes the seed of the game.
    pub seed: u32,
    /// Whether the player wants to leave the game, after [`ask`].
    pub leaves: bool,
    /// The keys held at the last frame.
    held: u8,
    /// The frames before an arrow that is held moves again.
    wait: u8,
}

impl Menu {
    pub const fn new() -> Self {
        Self { seed: 1, leaves: false, held: u8::MAX, wait: 0 }
    }

    /// Shows the menu until the player chooses to play.
    fn play(&mut self) {
        let mut row = 0;
        loop {
            screen::clear_field();
            screen::title();
            let sound_row = if sound::muted() { assets::SOUND_OFF } else { assets::SOUND_ON };
            let rows = [assets::PLAY, assets::SCORES, sound_row];
            note(marks::MENU);
            row = self.choose(&rows, row, 0).0;
            match row {
                0 => break,
                1 => self.scores(),
                _ => sound::mute(!sound::muted()),
            }
        }
        self.release();
        screen::clear_field();
    }

    /// Asks whether to leave the game, on the field, which hides it.
    fn asks(&mut self) -> bool {
        screen::clear_field();
        write_text(assets::LEAVE, MIDDLE - assets::LEAVE.width / 2, QUESTION_Y);
        note(marks::QUESTION);
        // As on the desktop the blossom starts on "Yes", and Esc stays in the game.
        let (row, key) = self.choose(&[assets::YES, assets::NO], 0, BACK | YES | NO);
        self.release();
        screen::clear_field();
        key & YES != 0 || key & (BACK | NO) == 0 && row == 0
    }

    /// Shows the best scores until a key.
    fn scores(&mut self) {
        screen::clear_field();
        write_text(assets::BEST, MIDDLE - assets::BEST.width / 2, HEADING_Y);
        let best = best();
        if best.first() == Some(&0) {
            write_text(assets::NONE_YET, MIDDLE - assets::NONE_YET.width / 2, ROWS_Y);
        }
        let mut y = SCORES_Y;
        for &mut score in best {
            if score == 0 {
                break;
            }
            write_number(score, (assets::LIGHT_DIGITS.x, assets::LIGHT_DIGITS.y), MIDDLE, y);
            y += SCORE_ROW;
        }
        note(marks::SCORES);
        while self.press() & (CHOOSE | BACK) == 0 {}
    }

    /// Lets the player choose among `rows`, from the row `at`: the row, and the key that ended it,
    /// [`CHOOSE`] or one of `others`.
    #[inline(never)]
    fn choose(&mut self, rows: &[Text], mut at: u8, others: u8) -> (u8, u8) {
        let mut y = ROWS_Y;
        for &words in rows {
            write_text(words, WORDS_X, y);
            y += ROW;
        }
        loop {
            screen::mark(MARKER_X as u8, (ROWS_Y - 2 + u16::from(at) * ROW) as u8);
            let key = self.press();
            let end = key & (CHOOSE | others);
            if end != 0 {
                return (at, end);
            }
            // The blossom stops at the ends, so a key held too long goes nowhere.
            if key & UP != 0 {
                at = at.saturating_sub(1);
            }
            if key & DOWN != 0 && usize::from(at) + 1 < rows.len() {
                at += 1;
            }
        }
    }

    /// Waits a frame: the keys just pressed, and the arrows again while they are held.
    #[inline(never)]
    fn press(&mut self) -> u8 {
        let keys = self.frame();
        let mut pressed = keys & !self.held;
        self.held = keys;
        let arrows = keys & (UP | DOWN);
        if pressed & arrows != 0 {
            self.wait = FIRST_REPEAT;
        } else if arrows != 0 {
            self.wait = self.wait.saturating_sub(1);
            if self.wait == 0 {
                self.wait = REPEAT;
                pressed |= arrows;
            }
        }
        pressed
    }

    /// Waits until no key is held: the one that answered must not turn the pair.
    fn release(&mut self) {
        while self.frame() != 0 {}
        // Whatever is held when the menu comes back was not pressed for it.
        self.held = u8::MAX;
    }

    /// Reads the keys, which leaves the interrupts on, waits for the next frame and goes on with the
    /// music.
    #[inline(never)]
    fn frame(&mut self) -> u8 {
        let keys = controls::menu();
        let seen = vdp::frames();
        while vdp::frames() == seen {
            self.seed = self.seed.wrapping_add(1);
        }
        sound::frame();
        keys
    }
}

/// The best scores, their length hidden from the compiler: it would unroll the loops over them, in
/// half a KB each.
fn best() -> &'static mut [u32] {
    // SAFETY: only this module uses them, one function at a time, and openMSX.
    let best: &mut [u32] = unsafe { &mut *core::ptr::addr_of_mut!(BEST_SCORES) };
    core::hint::black_box(best)
}

/// Puts `score` among the best, if it is one of them. A game without points is not kept. In
/// the far bank.
pub extern "C" fn keep(score: &mut u32) {
    for place in best() {
        if *score > *place {
            core::mem::swap(place, score);
        }
    }
}
