//! The joystick during a game (ADR 0026): it moves the pair, its two buttons pressed together open the
//! menu, and on a card it chooses, confirms and goes back. Read once a loop, without system calls.
//!
//! In the game a button turns the pair as soon as it goes down. The second, when it follows the first
//! within a few fields, turns it back and then opens the menu: nothing waits. On a card a button acts
//! when it is let go, and only if the other was not down meanwhile, so that the first of the two never
//! answers a question that both together were to close.

use hirahira_controls::Together;

use crate::controls::Joystick;

/// What the joystick asks of the cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// The two buttons together, or Play on a CD32 pad: the menu, or back to the game from any card.
    Both,
    /// The first button.
    Confirm,
    /// The second button.
    Back,
    /// The stick up.
    Up,
    /// The stick down.
    Down,
    /// The stick to a side.
    Across,
}

/// The joystick from one loop to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stick {
    together: Together,
    /// A card was open.
    open: bool,
    /// What was down when a card opened or closed, or at the gesture on a card: it counts for nothing
    /// until it comes up. One contact at a time, because a joystick may keep the second button's pin low.
    ignored: Joystick,
    last: Joystick,
    /// The buttons that have been down on the card since both were up.
    seen: (bool, bool),
}

impl Stick {
    /// The joystick is `now`, `fields` after the last time, with a card open or not: what the game
    /// sees of it, and what it asks of the cards.
    pub fn read(&mut self, now: Joystick, fields: u32, open: bool) -> (Joystick, Option<Act>) {
        let mut both = false;
        for _ in 0..fields {
            both |= self.together.press(now.fire, now.blue);
        }
        if open != self.open || both && open {
            (self.open, self.ignored, self.seen) = (open, now, (false, false));
        }
        self.ignored = self.ignored.and(now, true);
        let now = now.and(self.ignored, false);
        let last = core::mem::replace(&mut self.last, now);
        if both || now.play && !last.play {
            return (now, Some(Act::Both));
        }
        if !open {
            return (now, None);
        }
        let seen = (self.seen.0 || now.fire, self.seen.1 || now.blue);
        let up = !now.fire && !now.blue;
        self.seen = if up { (false, false) } else { seen };
        let act = match seen {
            (true, false) if up => Some(Act::Confirm),
            (false, true) if up => Some(Act::Back),
            _ if now.up && !last.up => Some(Act::Up),
            _ if now.down && !last.down => Some(Act::Down),
            _ if now.left && !last.left || now.right && !last.right => Some(Act::Across),
            _ => None,
        };
        (Joystick::NONE, act)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::Controls;
    use hirahira_core::{Buttons, Game, Rules};

    const NONE: Joystick = Joystick::NONE;
    const FIRE: Joystick = Joystick { fire: true, ..NONE };
    const BLUE: Joystick = Joystick { blue: true, ..NONE };
    const BOTH: Joystick = Joystick { fire: true, blue: true, ..NONE };

    /// What a series of readings, a field apart, asks for.
    fn acts(stick: &mut Stick, open: bool, series: &[Joystick]) -> Vec<Act> {
        series.iter().filter_map(|&now| stick.read(now, 1, open).1).collect()
    }

    #[test]
    fn in_the_game_the_first_button_turns_at_once_and_the_second_turns_back_and_opens_the_menu() {
        for (first, late) in [(FIRE, 1), (BLUE, 7)] {
            let mut stick = Stick::default();
            for _ in 0..late {
                assert_eq!(stick.read(first, 1, false), (first, None));
            }
            assert_eq!(stick.read(BOTH, 1, false), (BOTH, Some(Act::Both)), "the core sees the second too");
            assert_eq!(stick.read(BOTH, 1, true), (NONE, None));
        }
    }

    #[test]
    fn the_gesture_leaves_the_pair_as_if_nothing_had_been_pressed() {
        for (first, late) in [(NONE, 0), (FIRE, 1), (BLUE, 1), (FIRE, 7), (BLUE, 7)] {
            let new = || Game::new(Rules::default(), 2026).unwrap();
            let (mut game, mut untouched, mut stick) = (new(), new(), Stick::default());
            for now in core::iter::repeat_n(NONE, 60).chain(core::iter::repeat_n(first, late)).chain([BOTH]) {
                game.step(Controls::default().buttons(stick.read(now, 1, false).0));
                untouched.step(Buttons::NONE);
            }
            assert_eq!(game.phase(), untouched.phase(), "{first:?}, {late}");
        }
    }

    #[test]
    fn a_skipped_field_counts_and_a_late_second_button_only_turns() {
        let mut stick = Stick::default();
        for _ in 0..3 {
            assert_eq!(stick.read(FIRE, 3, false), (FIRE, None));
        }
        assert_eq!(stick.read(BOTH, 3, false), (BOTH, None));
    }

    #[test]
    fn on_a_card_a_button_acts_when_it_is_let_go_and_both_go_back_to_the_game() {
        let mut stick = Stick::default();
        assert_eq!(acts(&mut stick, false, &[BOTH]), [Act::Both]);
        assert_eq!(acts(&mut stick, true, &[BOTH, FIRE, NONE]), [], "those of the gesture");
        assert_eq!(acts(&mut stick, true, &[FIRE, FIRE]), []);
        assert_eq!(acts(&mut stick, true, &[NONE, NONE]), [Act::Confirm]);
        assert_eq!(acts(&mut stick, true, &[BLUE, NONE]), [Act::Back]);
        assert_eq!(acts(&mut stick, true, &[FIRE, BOTH, BOTH, BLUE, NONE]), [Act::Both]);
        assert_eq!(acts(&mut stick, true, &[[FIRE; 9].as_slice(), &[BOTH, NONE]].concat()), [], "too late");
        assert_eq!(acts(&mut stick, true, &[FIRE, BOTH]), [Act::Both]);
        // Back in the game, what is still down turns nothing.
        assert_eq!(stick.read(BOTH, 1, false), (NONE, None));
        assert_eq!(stick.read(BLUE, 1, false), (NONE, None));
        assert_eq!(stick.read(NONE, 1, false), (NONE, None));
        assert_eq!(stick.read(BLUE, 1, false), (BLUE, None));
    }

    #[test]
    fn play_opens_the_menu_and_goes_back_once_each_time() {
        let mut stick = Stick::default();
        let play = Joystick { play: true, ..NONE };
        assert_eq!(acts(&mut stick, false, &[NONE, play]), [Act::Both]);
        assert_eq!(acts(&mut stick, true, &[play, play, NONE]), [], "still down from the game");
        assert_eq!(acts(&mut stick, true, &[play]), [Act::Both]);
        assert_eq!(acts(&mut stick, false, &[play, play, NONE, play]), [Act::Both]);
        assert_eq!(Controls::default().buttons(play), Buttons::NONE);
    }

    #[test]
    fn on_a_card_the_stick_moves_once_each_time_and_the_pair_stays() {
        let mut stick = Stick::default();
        let up = Joystick { up: true, ..NONE };
        let down = Joystick { down: true, ..NONE };
        let left = Joystick { left: true, ..NONE };
        let right = Joystick { right: true, ..NONE };
        assert_eq!(acts(&mut stick, true, &[NONE, up, up, NONE, up]), [Act::Up, Act::Up]);
        assert_eq!(
            acts(&mut stick, true, &[down, left, right, right]),
            [Act::Down, Act::Across, Act::Across]
        );
        assert_eq!(stick.read(down, 1, true).0, NONE);
        assert_eq!(stick.read(down, 1, false), (NONE, None), "still down from the card");
    }

    #[test]
    fn a_second_button_that_is_always_low_leaves_the_rest_of_the_joystick_working() {
        let mut stick = Stick::default();
        assert_eq!(acts(&mut stick, false, &[BLUE; 20]), []);
        assert_eq!(acts(&mut stick, false, &[BOTH, BLUE]), []);
        assert_eq!(acts(&mut stick, true, &[BLUE, BOTH, BLUE]), [Act::Confirm]);
        assert_eq!(stick.read(BLUE, 1, false).0, NONE);
        assert_eq!(stick.read(BOTH, 1, false).0, FIRE);
    }
}
