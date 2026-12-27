//! What each key of the keymap and each contact of the joystick does on the MSX: tables made at compile time
//! from `hirahira_controls`, by rows of the keyboard's matrix. No key is read but through them.
//!
//! There is nothing of the machine here, so the workspace's tests press every key on the Mac too
//! (`crates/hirahira_assets/tests/msx_keys.rs`); `msx/tools/controls.tcl` presses them in the emulator.

use hirahira_controls::{Action, Platform, ways};
use hirahira_core::Buttons;

/// A row of the matrix and what each of its eight keys does, nothing if zero.
pub type Row = (u8, [u8; 8]);

const LEFT: u8 = Buttons::LEFT.bits();
const RIGHT: u8 = Buttons::RIGHT.bits();
const CLOCKWISE: u8 = Buttons::ROTATE_CLOCKWISE.bits();
const COUNTER_CLOCKWISE: u8 = Buttons::ROTATE_COUNTER_CLOCKWISE.bits();
const DROP: u8 = Buttons::SOFT_DROP.bits();

// The keys of the menus.
pub const UP: u8 = 1;
pub const DOWN: u8 = 2;
pub const CHOOSE: u8 = 4;
pub const BACK: u8 = 8;
pub const YES: u8 = 16;
pub const NO: u8 = 32;
pub const LESS: u8 = 64;
pub const MORE: u8 = 128;

// What is asked once for each time a key goes down, in the game and out of it.
pub const OPEN_MENU: u8 = 1;
pub const QUIT: u8 = 2;
pub const PAUSE: u8 = 4;
pub const SOUND: u8 = 8;

/// What the keys of a row do, from `hirahira_controls`; made at compile time. `rows` are all the rows
/// that are read.
const fn row(row: u8, rows: &[u8], actions: &[(Action, usize, u8)]) -> Row {
    let mut meanings = [0; 8];
    let mut index = 0;
    while index < actions.len() {
        let (action, place, meaning) = actions[index];
        let ways = ways(Platform::Msx, action);
        let mut way = 0;
        while way < ways.len() {
            let (on, bit) = ways[way][place].msx().expect("a key of the MSX");
            let mut read = 0;
            while rows[read] != on {
                read += 1;
                assert!(read < rows.len(), "a key in a row that is not read");
            }
            if on == row {
                meanings[bit as usize] = meaning;
            }
            way += 1;
        }
        index += 1;
    }
    (row, meanings)
}

/// The tables of `rows`, which must be all those that `actions` need.
const fn table<const ROWS: usize>(rows: [u8; ROWS], actions: &[(Action, usize, u8)]) -> [Row; ROWS] {
    let mut table = [(0, [0; 8]); ROWS];
    let mut at = 0;
    while at < ROWS {
        table[at] = row(rows[at], &rows, actions);
        at += 1;
    }
    table
}

/// The pair's keys, the bits of [`Buttons`]: they are read at every tick.
pub const GAME: [Row; 4] = table(
    [2, 3, 5, 8],
    &[
        (Action::Move, 0, LEFT),
        (Action::Move, 1, RIGHT),
        (Action::RotateClockwise, 0, CLOCKWISE),
        (Action::RotateCounterClockwise, 0, COUNTER_CLOCKWISE),
        (Action::SoftDrop, 0, DROP),
    ],
);
/// The orders.
pub const ORDERS: [Row; 2] = table(
    [4, 7],
    &[
        (Action::OpenMenu, 0, OPEN_MENU),
        (Action::Quit, 0, QUIT),
        (Action::Pause, 0, PAUSE),
        (Action::Sound, 0, SOUND),
    ],
);
/// The keys of the menus and of the question.
pub const MENU: [Row; 6] = table(
    [2, 3, 4, 5, 7, 8],
    &[
        (Action::ChooseRow, 0, UP),
        (Action::ChooseRow, 1, DOWN),
        (Action::ChangeValue, 0, LESS),
        (Action::ChangeValue, 1, MORE),
        (Action::Confirm, 0, CHOOSE),
        (Action::Back, 0, BACK),
        (Action::Yes, 0, YES),
        (Action::No, 0, NO),
    ],
);

/// What the joystick's contacts do, from bit 0 up, down, left, right and the two buttons. In a game up does
/// nothing, not to rotate while moving. Both buttons turn the pair, one each way: together they pause
/// (`hirahira_controls::Together`).
pub const JOYSTICK: [u8; 6] = [0, DROP, LEFT, RIGHT, CLOCKWISE, COUNTER_CLOCKWISE];
pub const MENU_JOYSTICK: [u8; 6] = [UP, DOWN, LESS, MORE, CHOOSE, BACK];
/// The bits of its two buttons.
pub const FIRST_BUTTON: u8 = 1 << 4;
pub const SECOND_BUTTON: u8 = 1 << 5;
/// The bits of the joystick's byte that are not contacts.
pub const NO_CONTACTS: u8 = 0xC0;

/// The actions of the bits at 0 of `line`. The keys are read at every tick, nearly always with none down.
#[inline(never)]
pub fn actions(mut line: u8, meanings: &[u8]) -> u8 {
    let mut bits = 0;
    if line == 0xFF {
        return bits;
    }
    for &meaning in meanings {
        if line & 1 == 0 {
            bits |= meaning;
        }
        line >>= 1;
    }
    bits
}

#[cfg(test)]
mod tests {
    use hirahira_controls::Scope;

    use super::*;

    /// What the contacts or the keys at 0 do in `rows`.
    fn pressed(rows: &[Row], down: (u8, u8)) -> u8 {
        rows.iter()
            .map(|(row, meanings)| actions(if *row == down.0 { !(1 << down.1) } else { 0xFF }, meanings))
            .fold(0, |bits, more| bits | more)
    }

    /// The table that `action` must be in, and the bit of the key in `place`. An action that is added to the
    /// keymap must be added here, and a key without a meaning in the table fails the test.
    fn effect(action: Action, place: usize) -> (&'static [Row], u8) {
        match action {
            Action::Move => (&GAME, [LEFT, RIGHT][place]),
            Action::RotateClockwise => (&GAME, CLOCKWISE),
            Action::RotateCounterClockwise => (&GAME, COUNTER_CLOCKWISE),
            Action::SoftDrop => (&GAME, DROP),
            Action::OpenMenu => (&ORDERS, OPEN_MENU),
            Action::Pause => (&ORDERS, PAUSE),
            Action::Quit => (&ORDERS, QUIT),
            Action::Sound => (&ORDERS, SOUND),
            Action::ChooseRow => (&MENU, [UP, DOWN][place]),
            Action::ChangeValue => (&MENU, [LESS, MORE][place]),
            Action::Confirm => (&MENU, CHOOSE),
            Action::Back => (&MENU, BACK),
            Action::Yes => (&MENU, YES),
            Action::No => (&MENU, NO),
            // Not on the MSX: a key would find nothing here.
            Action::QuitAtOnce | Action::Service => (&[], u8::MAX),
        }
    }

    #[test]
    fn every_key_of_the_msx_does_what_the_keymap_says() {
        for action in Action::ALL {
            for (place, key) in ways(Platform::Msx, action).iter().flat_map(|way| way.iter().enumerate()) {
                let (table, bit) = effect(action, place);
                let done = pressed(table, key.msx().unwrap());
                assert_ne!(done & bit, 0, "{key:?} does not {action:?}");
                // Esc goes back in the menus, and Q says yes to the question: only there may a key do two things.
                if action.scope() == Scope::Game {
                    assert_eq!(done, bit, "{key:?} does more than {action:?}");
                }
            }
        }
    }

    #[test]
    fn no_key_does_anything_that_the_keymap_does_not_say() {
        for (table, scopes) in [
            (&GAME[..], &[Scope::Game][..]),
            (&ORDERS, &[Scope::Game, Scope::Everywhere]),
            (&MENU, &[Scope::Menu, Scope::Question]),
        ] {
            for (row, meanings) in table {
                for bit in (0..8).filter(|&bit| meanings[usize::from(bit)] != 0) {
                    let known = Action::ALL
                        .into_iter()
                        .filter(|action| scopes.contains(&action.scope()))
                        .flat_map(|action| ways(Platform::Msx, action).iter().copied().flatten())
                        .any(|key| key.msx() == Some((*row, bit)));
                    assert!(known, "row {row}, bit {bit}");
                }
            }
        }
    }

    #[test]
    fn every_contact_of_the_joystick_does_one_thing() {
        let does = |contacts: &[u8; 6]| [0, 1, 2, 3, 4, 5].map(|contact| actions(!(1 << contact), contacts));
        assert_eq!(does(&JOYSTICK), [0, DROP, LEFT, RIGHT, CLOCKWISE, COUNTER_CLOCKWISE]);
        assert_eq!(does(&MENU_JOYSTICK), [UP, DOWN, LESS, MORE, CHOOSE, BACK]);
        assert_eq!(actions(NO_CONTACTS | 0x3F, &JOYSTICK), 0, "nothing pressed");
        assert_eq!(actions(!FIRST_BUTTON, &JOYSTICK), CLOCKWISE);
        assert_eq!(actions(!SECOND_BUTTON, &JOYSTICK), COUNTER_CLOCKWISE);
    }

    /// The contacts of the table that the website prints too.
    #[test]
    fn the_joystick_does_what_the_shared_table_says() {
        use hirahira_controls::Contact::{Down, First, Left, Right, Second, Up};
        let bit = |contact| [Up, Down, Left, Right, First, Second].iter().position(|&one| one == contact);
        let agrees = |table: &[u8; 6], action, meanings: &[u8]| {
            let ways = hirahira_controls::contacts(Platform::Msx, action);
            assert!(!ways.is_empty(), "no contact for {action:?}");
            for way in ways {
                let done: Vec<u8> = way.iter().map(|&contact| table[bit(contact).unwrap()]).collect();
                assert_eq!(done, meanings, "{action:?}");
            }
        };
        agrees(&JOYSTICK, Action::Move, &[LEFT, RIGHT]);
        agrees(&JOYSTICK, Action::RotateClockwise, &[CLOCKWISE]);
        agrees(&JOYSTICK, Action::RotateCounterClockwise, &[COUNTER_CLOCKWISE]);
        agrees(&JOYSTICK, Action::SoftDrop, &[DROP]);
        agrees(&MENU_JOYSTICK, Action::ChooseRow, &[UP, DOWN]);
        agrees(&MENU_JOYSTICK, Action::ChangeValue, &[LESS, MORE]);
        agrees(&MENU_JOYSTICK, Action::Confirm, &[CHOOSE]);
        agrees(&MENU_JOYSTICK, Action::Back, &[BACK]);
        let both = [[hirahira_controls::Contact::Both].as_slice()];
        assert_eq!(hirahira_controls::contacts(Platform::Msx, Action::Pause), both);
    }

    #[test]
    fn the_tables_are_made_of_the_rows_asked_for() {
        assert_eq!(table([4], &[(Action::Pause, 0, PAUSE)]), [(4, [0, 0, 0, 0, 0, PAUSE, 0, 0])]);
    }

    #[test]
    #[should_panic(expected = "a key in a row that is not read")]
    fn a_key_in_a_row_that_is_not_read_does_not_compile() {
        let _ = table([0], &[(Action::Pause, 0, PAUSE)]);
    }
}
