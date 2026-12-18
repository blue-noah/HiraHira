//! Recogniser scenarios: given a finger that does something, when it lifts, then a gesture results.

use super::*;

/// The side of a cell, in points, as on a phone held upright.
const CELL: f32 = 40.0;

/// The fingers on the screen of a test, with the clock.
struct Screen {
    gestures: Gestures,
    now: Duration,
}

impl Screen {
    fn new() -> Self {
        Self { gestures: Gestures::default(), now: Duration::ZERO }
    }

    /// Lets `millis` milliseconds pass.
    fn wait(&mut self, millis: u64) -> &mut Self {
        self.now += Duration::from_millis(millis);
        self
    }

    fn send(&mut self, id: u64, finger: Finger, x: f32, y: f32) -> Vec<Gesture> {
        self.gestures.touch(Touch { id, finger, x, y, time: self.now }, CELL)
    }

    fn down(&mut self, id: u64, x: f32, y: f32) -> Vec<Gesture> {
        self.send(id, Finger::Down, x, y)
    }

    fn moved(&mut self, id: u64, x: f32, y: f32) -> Vec<Gesture> {
        self.send(id, Finger::Moved, x, y)
    }

    fn up(&mut self, id: u64, x: f32, y: f32) -> Vec<Gesture> {
        self.send(id, Finger::Up, x, y)
    }

    fn cancelled(&mut self, id: u64, x: f32, y: f32) -> Vec<Gesture> {
        self.send(id, Finger::Cancelled, x, y)
    }

    /// A finger that lands at (x, y), slides to `to` in `moves` equal steps and stays down:
    /// all the gestures that result.
    fn drag(&mut self, id: u64, (x, y): (f32, f32), to: (f32, f32), moves: u16) -> Vec<Gesture> {
        let mut gestures = self.down(id, x, y);
        for part in 1..=moves {
            let share = f32::from(part) / f32::from(moves);
            self.wait(16);
            gestures.extend(self.moved(id, x + (to.0 - x) * share, y + (to.1 - y) * share));
        }
        gestures
    }
}

use Direction::{Down, Left, Right, Up};
use Gesture::{Drag, Hold, Lift, Step, Tap, TwoFingerTap};

#[test]
fn a_short_still_tap_rotates() {
    // Given a finger that lands
    let mut screen = Screen::new();
    assert!(screen.down(1, 200.0, 400.0).is_empty(), "landing does nothing yet");
    // When it trembles slightly and lifts quickly
    screen.wait(60);
    assert!(screen.moved(1, 206.0, 404.0).is_empty(), "below the threshold the finger is still");
    screen.wait(60);
    // Then it is a tap
    assert_eq!(screen.up(1, 206.0, 404.0), [Tap]);
}

#[test]
fn a_tap_ends_the_gesture_and_the_next_finger_starts_a_new_one() {
    let mut screen = Screen::new();
    screen.down(1, 100.0, 100.0);
    assert_eq!(screen.wait(80).up(1, 100.0, 100.0), [Tap]);
    screen.wait(50).down(2, 300.0, 300.0);
    assert_eq!(screen.wait(80).up(2, 300.0, 300.0), [Tap], "two taps one after the other rotate twice");
}

#[test]
fn a_tap_with_two_fingers_rotates_back() {
    // Given two fingers that land almost together
    let mut screen = Screen::new();
    screen.down(1, 150.0, 400.0);
    assert!(screen.wait(30).down(2, 250.0, 400.0).is_empty());
    // When they lift quickly, without moving
    assert!(screen.wait(90).up(1, 150.0, 400.0).is_empty(), "the first to lift waits for the second");
    // Then it is a two-finger tap
    assert_eq!(screen.wait(40).up(2, 251.0, 399.0), [TwoFingerTap]);
}

#[test]
fn a_two_finger_tap_held_too_long_does_nothing() {
    let mut screen = Screen::new();
    screen.down(1, 150.0, 400.0);
    screen.wait(30).down(2, 250.0, 400.0);
    assert!(screen.wait(100).up(1, 150.0, 400.0).is_empty());
    assert!(screen.wait(200).up(2, 250.0, 400.0).is_empty(), "the second finger stayed down too long");
}

#[test]
fn a_long_still_press_does_nothing() {
    // Given a finger that lands and stays still
    let mut screen = Screen::new();
    screen.down(1, 200.0, 400.0);
    assert!(screen.wait(150).moved(1, 203.0, 398.0).is_empty());
    // When it lifts after more than 200 ms
    let gestures = screen.wait(100).up(1, 203.0, 398.0);
    // Then nothing rotates
    assert!(gestures.is_empty());
}

#[test]
fn a_tap_at_exactly_the_time_limit_still_counts() {
    let mut screen = Screen::new();
    screen.down(1, 200.0, 400.0);
    assert_eq!(screen.wait(200).up(1, 200.0, 400.0), [Tap]);
}

#[test]
fn dragging_one_cell_sideways_moves_one_column() {
    // Given a finger that slides right by a little more than one cell
    let mut screen = Screen::new();
    let gestures = screen.drag(1, (100.0, 400.0), (100.0 + CELL * 1.2, 404.0), 6);
    // Then the drag starts to the right and takes one step
    assert_eq!(gestures, [Drag(Right), Step(Right)]);
    // When it lifts, the drag ends and does not rotate
    assert_eq!(screen.wait(16).up(1, 100.0 + CELL * 1.2, 404.0), [Lift]);
}

#[test]
fn dragging_three_cells_sideways_moves_three_columns() {
    // Given a finger that slides left by three and a half cells
    let mut screen = Screen::new();
    let gestures = screen.drag(1, (300.0, 400.0), (300.0 - CELL * 3.5, 395.0), 10);
    // Then it takes three steps left, one per cell
    assert_eq!(gestures, [Drag(Left), Step(Left), Step(Left), Step(Left)]);
    assert_eq!(screen.wait(16).up(1, 300.0 - CELL * 3.5, 395.0), [Lift]);
}

#[test]
fn a_fast_flick_takes_every_cell_it_crosses_at_once() {
    let mut screen = Screen::new();
    screen.down(1, 100.0, 400.0);
    let gestures = screen.wait(16).moved(1, 100.0 + CELL * 2.0, 400.0);
    assert_eq!(gestures, [Drag(Right), Step(Right), Step(Right)]);
}

#[test]
fn coming_back_takes_steps_back_but_trembling_on_the_edge_does_not() {
    let mut screen = Screen::new();
    let start = 100.0;
    screen.drag(1, (start, 400.0), (start + CELL * 1.05, 400.0), 4);
    // The finger trembles on the cell boundary: no steps.
    assert!(screen.wait(16).moved(1, start + CELL * 0.95, 400.0).is_empty());
    assert!(screen.wait(16).moved(1, start + CELL * 1.05, 400.0).is_empty());
    // It really goes back to the starting point: one step back.
    assert_eq!(screen.wait(16).moved(1, start, 400.0), [Step(Left)]);
}

#[test]
fn dragging_down_holds_until_the_finger_lifts() {
    // Given a finger that slides down
    let mut screen = Screen::new();
    let gestures = screen.drag(1, (200.0, 300.0), (200.0, 300.0 + CELL * 0.5), 3);
    // Then the downward drag starts
    assert_eq!(gestures, [Drag(Down)]);
    // When it stays down for a long time, still sliding, it does not end
    assert_eq!(screen.wait(500).moved(1, 200.0, 300.0 + CELL * 1.5), [Step(Down)]);
    // Then it ends only when it lifts
    assert_eq!(screen.wait(500).up(1, 200.0, 300.0 + CELL * 1.5), [Lift]);
}

#[test]
fn dragging_up_is_a_drag_up_with_its_own_steps() {
    let mut screen = Screen::new();
    let gestures = screen.drag(1, (200.0, 500.0), (200.0, 500.0 - CELL * 2.2), 4);
    assert_eq!(gestures, [Drag(Up), Step(Up), Step(Up)]);
}

#[test]
fn once_horizontal_the_vertical_movement_is_ignored() {
    // Given a drag settled as horizontal
    let mut screen = Screen::new();
    assert_eq!(screen.drag(1, (100.0, 400.0), (100.0 + CELL * 1.1, 405.0), 3), [Drag(Right), Step(Right)]);
    // When the finger then goes down by many cells
    let gestures = screen.wait(16).moved(1, 100.0 + CELL * 1.1, 405.0 + CELL * 4.0);
    // Then the descent does not count
    assert!(gestures.is_empty());
    assert_eq!(screen.wait(16).moved(1, 100.0 + CELL * 2.2, 405.0 + CELL * 4.0), [Step(Right)]);
}

#[test]
fn once_vertical_the_horizontal_movement_is_ignored() {
    // Given a drag settled as downward
    let mut screen = Screen::new();
    assert_eq!(screen.drag(1, (200.0, 300.0), (204.0, 330.0), 3), [Drag(Down)]);
    // When the finger then slides sideways
    let gestures = screen.wait(16).moved(1, 200.0 + CELL * 3.0, 330.0);
    // Then nothing moves
    assert!(gestures.is_empty());
}

#[test]
fn a_diagonal_decides_by_the_larger_movement_and_a_tie_is_horizontal() {
    let mut steep = Screen::new();
    assert_eq!(steep.drag(1, (0.0, 0.0), (9.0, -12.0), 1), [Drag(Up)]);
    let mut tie = Screen::new();
    assert_eq!(tie.drag(1, (0.0, 0.0), (-8.0, 8.0), 1), [Drag(Left)]);
}

#[test]
fn a_slow_start_after_a_long_press_still_drags() {
    // A finger stays still longer than a tap, then starts sliding: it is a drag.
    let mut screen = Screen::new();
    screen.down(1, 100.0, 400.0);
    let gestures = screen.wait(400).moved(1, 100.0 + CELL * 1.1, 400.0);
    assert_eq!(gestures, [Drag(Right), Step(Right)]);
}

#[test]
fn a_second_finger_during_a_drag_does_no_harm() {
    // Given a dragging finger
    let mut screen = Screen::new();
    screen.drag(1, (100.0, 400.0), (100.0 + CELL * 1.1, 400.0), 3);
    // When a second finger lands, moves and lifts
    assert!(screen.wait(16).down(2, 300.0, 200.0).is_empty());
    assert!(screen.wait(16).moved(2, 300.0 + CELL * 3.0, 200.0).is_empty());
    assert!(screen.wait(16).up(2, 300.0 + CELL * 3.0, 200.0).is_empty(), "it is not a tap");
    // Then the first keeps dragging as before
    assert_eq!(screen.wait(16).moved(1, 100.0 + CELL * 2.1, 400.0), [Step(Right)]);
    assert_eq!(screen.wait(16).up(1, 100.0 + CELL * 2.1, 400.0), [Lift]);
}

#[test]
fn a_finger_left_after_a_drag_is_ignored_until_every_finger_lifts() {
    let mut screen = Screen::new();
    screen.drag(1, (100.0, 400.0), (100.0 + CELL * 1.1, 400.0), 3);
    screen.wait(16).down(2, 300.0, 200.0);
    assert_eq!(screen.wait(16).up(1, 100.0 + CELL * 1.1, 400.0), [Lift]);
    // The second finger, still down, starts neither a drag nor a tap.
    assert!(screen.wait(16).moved(2, 300.0 + CELL * 3.0, 200.0).is_empty());
    assert!(screen.wait(16).up(2, 300.0 + CELL * 3.0, 200.0).is_empty());
    // Then everything starts over.
    screen.down(3, 100.0, 100.0);
    assert_eq!(screen.wait(50).up(3, 100.0, 100.0), [Tap]);
}

#[test]
fn a_third_finger_spoils_the_tap() {
    let mut screen = Screen::new();
    screen.down(1, 100.0, 400.0);
    screen.down(2, 200.0, 400.0);
    assert!(screen.down(3, 300.0, 400.0).is_empty());
    assert!(screen.wait(50).up(1, 100.0, 400.0).is_empty());
    assert!(screen.up(2, 200.0, 400.0).is_empty());
    assert!(screen.up(3, 300.0, 400.0).is_empty());
}

#[test]
fn two_fingers_that_move_do_nothing() {
    let mut screen = Screen::new();
    screen.down(1, 100.0, 400.0);
    screen.down(2, 200.0, 400.0);
    assert!(screen.wait(16).moved(2, 200.0 + CELL * 2.0, 400.0).is_empty());
    assert!(screen.wait(16).moved(1, 100.0 + CELL * 2.0, 400.0).is_empty());
    assert!(screen.up(1, 100.0 + CELL * 2.0, 400.0).is_empty());
    assert!(screen.up(2, 200.0 + CELL * 2.0, 400.0).is_empty());
}

#[test]
fn a_finger_taken_away_by_the_system_is_not_a_tap() {
    let mut screen = Screen::new();
    screen.down(1, 100.0, 400.0);
    screen.down(2, 200.0, 400.0);
    assert!(screen.wait(50).cancelled(1, 100.0, 400.0).is_empty());
    assert!(screen.up(2, 200.0, 400.0).is_empty());
}

#[test]
fn a_drag_taken_away_by_the_system_lifts() {
    let mut screen = Screen::new();
    screen.drag(1, (200.0, 300.0), (200.0, 340.0), 2);
    assert_eq!(screen.wait(16).cancelled(1, 200.0, 340.0), [Lift]);
}

#[test]
fn unknown_or_repeated_fingers_change_nothing() {
    let mut screen = Screen::new();
    // A finger that never landed moves and lifts.
    assert!(screen.moved(9, 100.0, 100.0).is_empty());
    assert!(screen.up(9, 100.0, 100.0).is_empty());
    // A finger that landed twice counts once.
    screen.down(1, 100.0, 400.0);
    screen.down(1, 100.0, 400.0);
    // An unknown finger moves while another one is down.
    assert!(screen.moved(9, 100.0 + CELL * 3.0, 100.0).is_empty());
    assert_eq!(screen.wait(50).up(1, 100.0, 400.0), [Tap]);
}

#[test]
fn losing_focus_forgets_every_finger() {
    let mut screen = Screen::new();
    screen.drag(1, (100.0, 400.0), (100.0 + CELL * 1.1, 400.0), 3);
    screen.gestures.reset();
    assert_eq!(screen.gestures, Gestures::default());
    // The earlier finger no longer drags and ends nothing.
    assert!(screen.wait(16).moved(1, 100.0 + CELL * 3.0, 400.0).is_empty());
    assert!(screen.up(1, 100.0 + CELL * 3.0, 400.0).is_empty());
}

#[test]
fn a_cell_too_small_or_broken_still_takes_bounded_steps() {
    let mut gestures = Gestures::default();
    let at = |finger, x| Touch { id: 1, finger, x, y: 0.0, time: Duration::ZERO };
    gestures.touch(at(Finger::Down, 0.0), 0.0);
    // With a zero cell the steps are one point each.
    assert_eq!(gestures.touch(at(Finger::Moved, 12.0), 0.0).len(), 1 + 12);
    // The same with a cell that is not a number.
    assert_eq!(gestures.touch(at(Finger::Moved, 14.0), f32::NAN).len(), 2);
}

#[test]
fn a_finger_held_still_for_a_while_is_a_hold_while_it_is_still_down() {
    // Given a finger that lands and barely trembles, below the movement threshold
    let mut screen = Screen::new();
    screen.down(1, 200.0, 400.0);
    assert!(screen.wait(300).moved(1, 200.0 + TAP_SLOP * 0.8, 400.0).is_empty());
    let hold = |screen: &mut Screen, millis| {
        let now = screen.wait(millis).now;
        screen.gestures.wait(now)
    };
    // When the time reaches just before the threshold, it is not held yet
    assert_eq!(hold(&mut screen, 299), None);
    // When it reaches the threshold it is held, only once
    assert_eq!(hold(&mut screen, 1), Some(Hold));
    assert_eq!(hold(&mut screen, 500), None, "only once");
    // And when it lifts nothing rotates
    assert!(screen.up(1, 200.0, 400.0).is_empty());
    assert_eq!(screen.down(2, 200.0, 400.0), [], "then it starts over");
    assert_eq!(screen.wait(100).up(2, 200.0, 400.0), [Tap]);
}

#[test]
fn a_finger_that_moves_or_lifts_or_comes_with_another_is_never_held() {
    let mut screen = Screen::new();
    let hold = |screen: &mut Screen, millis| {
        let now = screen.wait(millis).now;
        screen.gestures.wait(now)
    };
    // Without fingers there is nothing to hold
    assert_eq!(hold(&mut screen, HOLD_TIME.as_millis().try_into().unwrap()), None);
    // A dragging finger is not held
    screen.drag(1, (100.0, 400.0), (100.0 + CELL, 400.0), 4);
    assert_eq!(hold(&mut screen, 1000), None);
    screen.up(1, 100.0 + CELL, 400.0);
    // Two still fingers are not held
    screen.down(2, 100.0, 400.0);
    screen.down(3, 200.0, 400.0);
    assert_eq!(hold(&mut screen, 1000), None);
    // Nor the one that remains when the other lifts
    screen.up(2, 100.0, 400.0);
    assert_eq!(hold(&mut screen, 1000), None);
    screen.up(3, 200.0, 400.0);
    // A finger that has already lifted is not held
    screen.down(4, 100.0, 400.0);
    screen.wait(100).up(4, 100.0, 400.0);
    assert_eq!(hold(&mut screen, 1000), None);
}
