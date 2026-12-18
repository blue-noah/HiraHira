use super::*;
use crate::motion::tests::{at, close};
use crate::presenter::BOUNCE_TICKS;
use crate::presenter::tests::{drop_at, rules, session_with, tick, until};
use crate::scene::{Image, Scene};
use crate::session::{Session, TICK};
use core::time::Duration;
use hirahira_core::{Buttons, Frost, Rules, Timing};

/// The settling ticks per row in the tests: enough to see the curve.
const PER_ROW: u16 = 4;

/// Rules in which nothing is carried away and settling goes at 4 ticks per row.
fn falling_rules() -> Rules {
    Rules { group_size: 99, timing: Timing { settle_ticks_per_row: PER_ROW, ..rules().timing }, ..rules() }
}

/// The height of the centre of the blossom or frost drawn in the column, near `near`.
fn drawn_y(scene: &Scene, column: u8, near: f32) -> f32 {
    let x = f32::from(column) + 0.5;
    scene
        .sprites
        .iter()
        .filter(|sprite| matches!(sprite.image, Image::Blossom(_) | Image::Frost) && close(sprite.x, x))
        .map(|sprite| sprite.y)
        .min_by(|left, right| (left - near).abs().total_cmp(&(right - near).abs()))
        .unwrap()
}

/// Where the blossom falling `rows` rows from `start` must be, `ticks` ticks after the start.
fn expected(start: u8, rows: u8, ticks: f32) -> f32 {
    let duration = f32::from(rows) * f32::from(PER_ROW);
    f32::from(start) + 0.5 - crate::motion::gravity(f32::from(rows), ticks / duration)
}

/// Follows the fall by `rows` rows of the blossom starting from (`column`, `start`): on every tick
/// and half tick the drawing follows the curve, goes down ever faster, and lands when the core does.
fn follow_fall(session: &mut Session, column: u8, start: u8, rows: u8) {
    assert_eq!(session.game().phase(), Phase::Settling);
    let landing = at(column, start - rows);
    let duration = u16::from(rows) * PER_ROW;
    let mut heights = Vec::new();
    for ticks in 0..duration {
        let y = drawn_y(&session.scene(), column, expected(start, rows, f32::from(ticks)));
        assert!(close(y, expected(start, rows, f32::from(ticks))), "tick {ticks}: {y}");
        heights.push(y);
        assert!(session.game().board().is_free(landing), "the core has not landed yet at tick {ticks}");
        session.advance(TICK / 2, Buttons::NONE);
        let half = f32::from(ticks) + 0.5;
        let y = drawn_y(&session.scene(), column, expected(start, rows, half));
        assert!((y - expected(start, rows, half)).abs() < 1e-3, "tick {half}: {y}");
        session.advance(TICK.saturating_sub(TICK / 2), Buttons::NONE);
    }
    assert!(!session.game().board().is_free(landing), "the core lands together with the drawing");
    assert_eq!(session.game().phase(), Phase::Settling, "the chain has not started yet");
    let arrived = drawn_y(&session.scene(), column, f32::from(landing.row.index()));
    assert!(close(arrived, f32::from(landing.row.index()) + 0.5), "landed: {arrived}");
    heights.push(arrived);
    let gaps: Vec<f32> = heights.windows(2).map(|pair| pair[0] - pair[1]).collect();
    assert!(gaps.windows(2).all(|pair| pair[1] > pair[0]), "it speeds up all the way: {gaps:?}");
}

#[test]
fn a_blossom_falling_one_row_speeds_up_and_lands_with_the_core() {
    let mut session = session_with(falling_rules());
    drop_at(&mut session, 2, 1);
    drop_at(&mut session, 1, 1);
    follow_fall(&mut session, 1, 1, 1);
}

#[test]
fn a_blossom_falling_two_rows_speeds_up_and_lands_with_the_core() {
    let mut session = session_with(falling_rules());
    drop_at(&mut session, 2, 0);
    drop_at(&mut session, 2, 1);
    follow_fall(&mut session, 3, 2, 2);
}

#[test]
fn a_blossom_falling_four_rows_speeds_up_all_the_way_not_row_by_row() {
    let mut session = session_with(falling_rules());
    drop_at(&mut session, 2, 0);
    drop_at(&mut session, 2, 0);
    drop_at(&mut session, 2, 1);
    follow_fall(&mut session, 3, 4, 4);
}

#[test]
fn a_blossom_hops_a_little_after_its_fall_and_comes_to_rest() {
    let mut session = session_with(falling_rules());
    drop_at(&mut session, 2, 0);
    drop_at(&mut session, 2, 1);
    for _ in 0..2 * PER_ROW {
        tick(&mut session, Buttons::NONE);
    }
    let mut highest = 0.0_f32;
    for _ in 0..REBOUND_TICKS {
        highest = highest.max(drawn_y(&session.scene(), 3, 0.5));
        tick(&mut session, Buttons::NONE);
    }
    assert!(highest > 0.55 && highest < 0.65, "a small hop: {highest}");
    for _ in REBOUND_TICKS..=u16::try_from(BOUNCE_TICKS).unwrap() {
        tick(&mut session, Buttons::NONE);
    }
    assert!(close(drawn_y(&session.scene(), 3, 0.5), 0.5), "then it stays down");
    assert_eq!(session.presenter().fall.arrivals[index(at(3, 0))], None);
}

#[test]
fn frost_in_two_columns_falls_together_each_to_its_own_row() {
    let frost = Frost { enabled: true, every_pieces: 1, count: 6 };
    let mut session = session_with(Rules { frost, ..falling_rules() });
    drop_at(&mut session, 2, 0);
    until(&mut session, Buttons::NONE, |session| {
        session.events().iter().any(|event| matches!(event, Event::FrostDropped { .. }))
    });
    // The frost drops from the hidden row: 12 rows in the empty column, 10 above the pair.
    let (open, short) = (12_u8, 10_u8);
    for ticks in 0..u16::from(open) * PER_ROW {
        let scene = session.scene();
        let elapsed = f32::from(ticks);
        let high = expected(12, open, elapsed);
        assert!(close(drawn_y(&scene, 0, high), high), "tick {ticks}");
        let still = ticks < u16::from(short) * PER_ROW;
        let low = drawn_y(&scene, 2, if still { expected(12, short, elapsed) } else { 2.5 });
        if still {
            assert!(close(low, expected(12, short, elapsed)), "tick {ticks}: {low}");
        } else {
            assert!((0.0..0.1).contains(&(low - 2.5)), "landed earlier, it hops a little: {low}");
        }
        let board = session.game().board();
        let column = |column: u8| (0..=12).find(|row| !board.is_free(at(column, *row))).unwrap();
        assert_eq!(u16::from(column(0)), 12 - (ticks / PER_ROW).min(12), "in the core they go down together");
        tick(&mut session, Buttons::NONE);
    }
    assert!(close(drawn_y(&session.scene(), 0, 0.5), 0.5));
    assert_eq!(session.game().board().cell(at(0, 0)), hirahira_core::Cell::Frost);
}

#[test]
fn a_falling_blossom_stands_still_while_the_game_is_paused() {
    let mut session = session_with(falling_rules());
    drop_at(&mut session, 2, 0);
    drop_at(&mut session, 2, 0);
    drop_at(&mut session, 2, 1);
    for _ in 0..7 {
        tick(&mut session, Buttons::NONE);
    }
    session.advance(TICK / 3, Buttons::NONE);
    let falling = drawn_y(&session.scene(), 3, 4.0);
    session.set_paused(true);
    session.advance(Duration::from_secs(2), Buttons::NONE);
    assert!(close(drawn_y(&session.scene(), 3, 4.0), falling), "while paused the fall stops");
    session.set_paused(false);
    session.advance(TICK.saturating_sub(TICK / 3), Buttons::NONE);
    assert!(close(drawn_y(&session.scene(), 3, 4.0), expected(4, 4, 8.0)), "and resumes from there");
}
