//! Scenari del riconoscitore: dato un dito che fa qualcosa, quando si alza, allora ne viene un gesto.

use super::*;

/// Il lato di una cella, in punti, come su un telefono in verticale.
const CELL: f32 = 40.0;

/// Le dita sullo schermo di una prova, con l'orologio.
struct Screen {
    gestures: Gestures,
    now: Duration,
}

impl Screen {
    fn new() -> Self {
        Self { gestures: Gestures::default(), now: Duration::ZERO }
    }

    /// Lascia passare `millis` millisecondi.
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

    /// Un dito che si posa in (x, y), scorre fino a `to` in `moves` passi uguali e resta giù:
    /// tutti i gesti che ne vengono.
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
    // Dato un dito che si posa
    let mut screen = Screen::new();
    assert!(screen.down(1, 200.0, 400.0).is_empty(), "posarsi non fa ancora niente");
    // Quando trema di poco e si alza in fretta
    screen.wait(60);
    assert!(screen.moved(1, 206.0, 404.0).is_empty(), "sotto la soglia il dito è fermo");
    screen.wait(60);
    // Allora è un tocco
    assert_eq!(screen.up(1, 206.0, 404.0), [Tap]);
}

#[test]
fn a_tap_ends_the_gesture_and_the_next_finger_starts_a_new_one() {
    let mut screen = Screen::new();
    screen.down(1, 100.0, 100.0);
    assert_eq!(screen.wait(80).up(1, 100.0, 100.0), [Tap]);
    screen.wait(50).down(2, 300.0, 300.0);
    assert_eq!(screen.wait(80).up(2, 300.0, 300.0), [Tap], "due tocchi uno dopo l'altro ruotano due volte");
}

#[test]
fn a_tap_with_two_fingers_rotates_back() {
    // Date due dita che si posano quasi insieme
    let mut screen = Screen::new();
    screen.down(1, 150.0, 400.0);
    assert!(screen.wait(30).down(2, 250.0, 400.0).is_empty());
    // Quando si alzano in fretta, senza muoversi
    assert!(screen.wait(90).up(1, 150.0, 400.0).is_empty(), "la prima che si alza aspetta la seconda");
    // Allora è un tocco con due dita
    assert_eq!(screen.wait(40).up(2, 251.0, 399.0), [TwoFingerTap]);
}

#[test]
fn a_two_finger_tap_held_too_long_does_nothing() {
    let mut screen = Screen::new();
    screen.down(1, 150.0, 400.0);
    screen.wait(30).down(2, 250.0, 400.0);
    assert!(screen.wait(100).up(1, 150.0, 400.0).is_empty());
    assert!(screen.wait(200).up(2, 250.0, 400.0).is_empty(), "il secondo dito è rimasto giù troppo");
}

#[test]
fn a_long_still_press_does_nothing() {
    // Dato un dito che si posa e resta fermo
    let mut screen = Screen::new();
    screen.down(1, 200.0, 400.0);
    assert!(screen.wait(150).moved(1, 203.0, 398.0).is_empty());
    // Quando si alza dopo più di 200 ms
    let gestures = screen.wait(100).up(1, 203.0, 398.0);
    // Allora non ruota niente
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
    // Dato un dito che scorre verso destra di poco più di una cella
    let mut screen = Screen::new();
    let gestures = screen.drag(1, (100.0, 400.0), (100.0 + CELL * 1.2, 404.0), 6);
    // Allora il trascinamento comincia a destra e fa un passo
    assert_eq!(gestures, [Drag(Right), Step(Right)]);
    // Quando si alza, il trascinamento finisce e non ruota
    assert_eq!(screen.wait(16).up(1, 100.0 + CELL * 1.2, 404.0), [Lift]);
}

#[test]
fn dragging_three_cells_sideways_moves_three_columns() {
    // Dato un dito che scorre verso sinistra di tre celle e mezza
    let mut screen = Screen::new();
    let gestures = screen.drag(1, (300.0, 400.0), (300.0 - CELL * 3.5, 395.0), 10);
    // Allora fa tre passi a sinistra, uno per cella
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
    // Il dito trema sul confine della cella: niente passi.
    assert!(screen.wait(16).moved(1, start + CELL * 0.95, 400.0).is_empty());
    assert!(screen.wait(16).moved(1, start + CELL * 1.05, 400.0).is_empty());
    // Torna davvero al punto di partenza: un passo indietro.
    assert_eq!(screen.wait(16).moved(1, start, 400.0), [Step(Left)]);
}

#[test]
fn dragging_down_holds_until_the_finger_lifts() {
    // Dato un dito che scorre verso il basso
    let mut screen = Screen::new();
    let gestures = screen.drag(1, (200.0, 300.0), (200.0, 300.0 + CELL * 0.5), 3);
    // Allora il trascinamento in basso comincia
    assert_eq!(gestures, [Drag(Down)]);
    // Quando resta giù a lungo, scorrendo ancora, non finisce
    assert_eq!(screen.wait(500).moved(1, 200.0, 300.0 + CELL * 1.5), [Step(Down)]);
    // Allora finisce solo quando si alza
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
    // Dato un trascinamento deciso in orizzontale
    let mut screen = Screen::new();
    assert_eq!(screen.drag(1, (100.0, 400.0), (100.0 + CELL * 1.1, 405.0), 3), [Drag(Right), Step(Right)]);
    // Quando il dito poi scende di molte celle
    let gestures = screen.wait(16).moved(1, 100.0 + CELL * 1.1, 405.0 + CELL * 4.0);
    // Allora la discesa non conta
    assert!(gestures.is_empty());
    assert_eq!(screen.wait(16).moved(1, 100.0 + CELL * 2.2, 405.0 + CELL * 4.0), [Step(Right)]);
}

#[test]
fn once_vertical_the_horizontal_movement_is_ignored() {
    // Dato un trascinamento deciso verso il basso
    let mut screen = Screen::new();
    assert_eq!(screen.drag(1, (200.0, 300.0), (204.0, 330.0), 3), [Drag(Down)]);
    // Quando il dito poi scorre di lato
    let gestures = screen.wait(16).moved(1, 200.0 + CELL * 3.0, 330.0);
    // Allora non sposta niente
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
    // Un dito resta fermo più di un tocco, poi comincia a scorrere: è un trascinamento.
    let mut screen = Screen::new();
    screen.down(1, 100.0, 400.0);
    let gestures = screen.wait(400).moved(1, 100.0 + CELL * 1.1, 400.0);
    assert_eq!(gestures, [Drag(Right), Step(Right)]);
}

#[test]
fn a_second_finger_during_a_drag_does_no_harm() {
    // Dato un dito che trascina
    let mut screen = Screen::new();
    screen.drag(1, (100.0, 400.0), (100.0 + CELL * 1.1, 400.0), 3);
    // Quando un secondo dito si posa, si muove e si alza
    assert!(screen.wait(16).down(2, 300.0, 200.0).is_empty());
    assert!(screen.wait(16).moved(2, 300.0 + CELL * 3.0, 200.0).is_empty());
    assert!(screen.wait(16).up(2, 300.0 + CELL * 3.0, 200.0).is_empty(), "non è un tocco");
    // Allora il primo continua a trascinare come prima
    assert_eq!(screen.wait(16).moved(1, 100.0 + CELL * 2.1, 400.0), [Step(Right)]);
    assert_eq!(screen.wait(16).up(1, 100.0 + CELL * 2.1, 400.0), [Lift]);
}

#[test]
fn a_finger_left_after_a_drag_is_ignored_until_every_finger_lifts() {
    let mut screen = Screen::new();
    screen.drag(1, (100.0, 400.0), (100.0 + CELL * 1.1, 400.0), 3);
    screen.wait(16).down(2, 300.0, 200.0);
    assert_eq!(screen.wait(16).up(1, 100.0 + CELL * 1.1, 400.0), [Lift]);
    // Il secondo dito, rimasto giù, non comincia un trascinamento né un tocco.
    assert!(screen.wait(16).moved(2, 300.0 + CELL * 3.0, 200.0).is_empty());
    assert!(screen.wait(16).up(2, 300.0 + CELL * 3.0, 200.0).is_empty());
    // Poi tutto ricomincia.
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
    // Un dito mai posato si muove e si alza.
    assert!(screen.moved(9, 100.0, 100.0).is_empty());
    assert!(screen.up(9, 100.0, 100.0).is_empty());
    // Un dito posato due volte conta una volta.
    screen.down(1, 100.0, 400.0);
    screen.down(1, 100.0, 400.0);
    // Un dito sconosciuto si muove mentre un altro è posato.
    assert!(screen.moved(9, 100.0 + CELL * 3.0, 100.0).is_empty());
    assert_eq!(screen.wait(50).up(1, 100.0, 400.0), [Tap]);
}

#[test]
fn losing_focus_forgets_every_finger() {
    let mut screen = Screen::new();
    screen.drag(1, (100.0, 400.0), (100.0 + CELL * 1.1, 400.0), 3);
    screen.gestures.reset();
    assert_eq!(screen.gestures, Gestures::default());
    // Il dito di prima non trascina più e non finisce niente.
    assert!(screen.wait(16).moved(1, 100.0 + CELL * 3.0, 400.0).is_empty());
    assert!(screen.up(1, 100.0 + CELL * 3.0, 400.0).is_empty());
}

#[test]
fn a_cell_too_small_or_broken_still_takes_bounded_steps() {
    let mut gestures = Gestures::default();
    let at = |finger, x| Touch { id: 1, finger, x, y: 0.0, time: Duration::ZERO };
    gestures.touch(at(Finger::Down, 0.0), 0.0);
    // Con una cella nulla i passi sono di un punto.
    assert_eq!(gestures.touch(at(Finger::Moved, 12.0), 0.0).len(), 1 + 12);
    // Con una cella che non è un numero lo stesso.
    assert_eq!(gestures.touch(at(Finger::Moved, 14.0), f32::NAN).len(), 2);
}

#[test]
fn a_finger_held_still_for_a_while_is_a_hold_while_it_is_still_down() {
    // Dato un dito che si posa e trema appena, sotto la soglia del movimento
    let mut screen = Screen::new();
    screen.down(1, 200.0, 400.0);
    assert!(screen.wait(300).moved(1, 200.0 + TAP_SLOP * 0.8, 400.0).is_empty());
    let hold = |screen: &mut Screen, millis| {
        let now = screen.wait(millis).now;
        screen.gestures.wait(now)
    };
    // Quando il tempo arriva poco prima della soglia, non è ancora tenuto
    assert_eq!(hold(&mut screen, 299), None);
    // Quando arriva alla soglia è tenuto, una volta sola
    assert_eq!(hold(&mut screen, 1), Some(Hold));
    assert_eq!(hold(&mut screen, 500), None, "una volta sola");
    // E quando si alza non ruota niente
    assert!(screen.up(1, 200.0, 400.0).is_empty());
    assert_eq!(screen.down(2, 200.0, 400.0), [], "poi si ricomincia");
    assert_eq!(screen.wait(100).up(2, 200.0, 400.0), [Tap]);
}

#[test]
fn a_finger_that_moves_or_lifts_or_comes_with_another_is_never_held() {
    let mut screen = Screen::new();
    let hold = |screen: &mut Screen, millis| {
        let now = screen.wait(millis).now;
        screen.gestures.wait(now)
    };
    // Senza dita non c'è niente da tenere
    assert_eq!(hold(&mut screen, HOLD_TIME.as_millis().try_into().unwrap()), None);
    // Un dito che trascina non è tenuto
    screen.drag(1, (100.0, 400.0), (100.0 + CELL, 400.0), 4);
    assert_eq!(hold(&mut screen, 1000), None);
    screen.up(1, 100.0 + CELL, 400.0);
    // Due dita ferme non sono tenute
    screen.down(2, 100.0, 400.0);
    screen.down(3, 200.0, 400.0);
    assert_eq!(hold(&mut screen, 1000), None);
    // Nemmeno quella che resta quando l'altra si alza
    screen.up(2, 100.0, 400.0);
    assert_eq!(hold(&mut screen, 1000), None);
    screen.up(3, 200.0, 400.0);
    // Un dito che si è già alzato non è tenuto
    screen.down(4, 100.0, 400.0);
    screen.wait(100).up(4, 100.0, 400.0);
    assert_eq!(hold(&mut screen, 1000), None);
}
