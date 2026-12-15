//! Scenari dei pulsanti dei gesti: dato un gesto, quando passano i frame, allora il core vede
//! pressioni e rilasci.

use super::*;
use crate::gestures::{Finger, Gestures, Touch};
use crate::session::{Session, TICK};
use core::time::Duration;
use hirahira_core::{Phase, Rules};

/// I pulsanti dei prossimi `ticks` tick.
fn frames(pad: &mut TouchPad, ticks: usize) -> Vec<Buttons> {
    (0..ticks).map(|_| pad.tick()).collect()
}

const LEFT: Buttons = Buttons::LEFT;
const RIGHT: Buttons = Buttons::RIGHT;
const NONE: Buttons = Buttons::NONE;

#[test]
fn a_tap_presses_clockwise_for_one_tick() {
    // Dato un tocco
    let mut pad = TouchPad::default();
    pad.gesture(Gesture::Tap);
    // Allora la rotazione in senso orario è premuta per un tick, poi rilasciata
    assert_eq!(frames(&mut pad, 3), [Buttons::ROTATE_CLOCKWISE, NONE, NONE]);
}

#[test]
fn a_two_finger_tap_presses_counter_clockwise() {
    let mut pad = TouchPad::default();
    pad.gesture(Gesture::TwoFingerTap);
    assert_eq!(frames(&mut pad, 2), [Buttons::ROTATE_COUNTER_CLOCKWISE, NONE]);
}

#[test]
fn every_step_sideways_is_a_press_and_a_release_one_after_the_other() {
    // Dati tre passi a sinistra arrivati nello stesso frame
    let mut pad = TouchPad::default();
    pad.gesture(Gesture::Drag(Direction::Left));
    for _ in 0..3 {
        pad.gesture(Gesture::Step(Direction::Left));
    }
    pad.gesture(Gesture::Step(Direction::Right));
    // Allora il core li vede uno per volta, ognuno premuto e lasciato
    assert_eq!(frames(&mut pad, 9), [LEFT, NONE, LEFT, NONE, LEFT, NONE, RIGHT, NONE, NONE]);
}

#[test]
fn dragging_down_drops_faster_until_the_finger_lifts() {
    // Dato un trascinamento verso il basso
    let mut pad = TouchPad::default();
    pad.gesture(Gesture::Drag(Direction::Down));
    pad.gesture(Gesture::Step(Direction::Down));
    // Allora la discesa veloce resta premuta, anche insieme a un tocco
    assert_eq!(frames(&mut pad, 2), [Buttons::SOFT_DROP; 2]);
    pad.gesture(Gesture::Tap);
    assert_eq!(pad.tick(), Buttons::SOFT_DROP.with(Buttons::ROTATE_CLOCKWISE));
    // Quando il dito si alza, la discesa veloce finisce
    pad.gesture(Gesture::Lift);
    assert_eq!(frames(&mut pad, 2), [NONE, NONE]);
}

#[test]
fn dragging_up_does_nothing_there_is_no_hard_drop() {
    let mut pad = TouchPad::default();
    pad.gesture(Gesture::Drag(Direction::Up));
    pad.gesture(Gesture::Step(Direction::Up));
    pad.gesture(Gesture::Drag(Direction::Right));
    assert_eq!(frames(&mut pad, 2), [NONE, NONE]);
}

#[test]
fn holding_a_finger_presses_nothing_it_is_for_the_menu() {
    let mut pad = TouchPad::default();
    pad.gesture(Gesture::Hold);
    assert_eq!(frames(&mut pad, 2), [NONE, NONE]);
}

#[test]
fn releasing_everything_forgets_held_and_waiting_presses() {
    let mut pad = TouchPad::default();
    pad.gesture(Gesture::Drag(Direction::Down));
    pad.gesture(Gesture::Step(Direction::Left));
    pad.gesture(Gesture::Step(Direction::Left));
    pad.tick();
    pad.release_all();
    assert_eq!(pad, TouchPad::default());
    assert_eq!(frames(&mut pad, 3), [NONE; 3]);
}

/// La colonna del perno della coppia in gioco, se c'è.
fn pivot_column(session: &Session) -> Option<u8> {
    match session.game().phase() {
        Phase::Playing(pair) => Some(pair.pivot().column.index()),
        _ => None,
    }
}

/// Una partita con la coppia appena entrata, e la colonna del suo perno.
fn playing() -> (Session, u8) {
    let mut session = Session::new(Rules::default(), 7, hirahira_garden::Season::new(0, 0).unwrap()).unwrap();
    while pivot_column(&session).is_none() {
        session.advance(TICK, NONE);
    }
    let column = pivot_column(&session).unwrap();
    (session, column)
}

#[test]
fn a_finger_dragged_three_cells_moves_the_pair_three_columns_in_the_game() {
    // Data una partita con la coppia appena entrata
    let (mut session, start) = playing();
    // Quando un dito scorre a destra di tre celle in pochi frame
    let (mut gestures, mut pad) = (Gestures::default(), TouchPad::default());
    let mut time = Duration::ZERO;
    for (finger, x) in
        [(Finger::Down, 0.0), (Finger::Moved, 70.0), (Finger::Moved, 125.0), (Finger::Up, 125.0)]
    {
        time += TICK;
        for gesture in gestures.touch(Touch { id: 1, finger, x, y: 300.0, time }, 40.0) {
            pad.gesture(gesture);
        }
        session.advance_with(TICK, || pad.tick());
    }
    session.advance_with(TICK * 6, || pad.tick());
    // Allora la coppia è tre colonne più a destra
    assert_eq!(pivot_column(&session), Some(start + 3));
}

#[test]
fn a_slow_frame_moves_one_column_per_step_without_repeating() {
    // Data una coppia in gioco e un passo a sinistra
    let (mut session, start) = playing();
    let mut pad = TouchPad::default();
    pad.gesture(Gesture::Step(Direction::Left));
    // Quando il frame dopo arriva tardi, con molti tick dentro
    session.advance_with(Duration::from_millis(240), || pad.tick());
    // Allora la coppia si sposta di una colonna sola: la ripetizione automatica non parte
    assert_eq!(pivot_column(&session), Some(start - 1));
}
