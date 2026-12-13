use super::*;
use crate::motion::tests::{at, close};
use crate::presenter::BOUNCE_TICKS;
use crate::presenter::tests::{drop_at, rules, session_with, tick, until};
use crate::scene::{Image, Scene};
use crate::session::{Session, TICK};
use core::time::Duration;
use hirahira_core::{Buttons, Frost, Rules, Timing};

/// I tick per riga della ricaduta nei test: abbastanza per vedere la curva.
const PER_ROW: u16 = 4;

/// Regole in cui niente si porta via e la ricaduta va a 4 tick per riga.
fn falling_rules() -> Rules {
    Rules { group_size: 99, timing: Timing { settle_ticks_per_row: PER_ROW, ..rules().timing }, ..rules() }
}

/// L'altezza del centro del fiore o della brina disegnati nella colonna, vicino a `near`.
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

/// Dove deve stare il fiore che cade di `rows` righe da `start`, `ticks` tick dopo l'inizio.
fn expected(start: u8, rows: u8, ticks: f32) -> f32 {
    let duration = f32::from(rows) * f32::from(PER_ROW);
    f32::from(start) + 0.5 - crate::motion::gravity(f32::from(rows), ticks / duration)
}

/// Segue la caduta di `rows` righe del fiore che parte da (`column`, `start`): a ogni tick e a
/// metà tick il disegno segue la curva, scende sempre più veloce, e arriva quando arriva il core.
fn follow_fall(session: &mut Session, column: u8, start: u8, rows: u8) {
    assert_eq!(session.game().phase(), Phase::Settling);
    let landing = at(column, start - rows);
    let duration = u16::from(rows) * PER_ROW;
    let mut heights = Vec::new();
    for ticks in 0..duration {
        let y = drawn_y(&session.scene(), column, expected(start, rows, f32::from(ticks)));
        assert!(close(y, expected(start, rows, f32::from(ticks))), "tick {ticks}: {y}");
        heights.push(y);
        assert!(session.game().board().is_free(landing), "il core non è ancora arrivato al tick {ticks}");
        session.advance(TICK / 2, Buttons::NONE);
        let half = f32::from(ticks) + 0.5;
        let y = drawn_y(&session.scene(), column, expected(start, rows, half));
        assert!((y - expected(start, rows, half)).abs() < 1e-3, "tick {half}: {y}");
        session.advance(TICK.saturating_sub(TICK / 2), Buttons::NONE);
    }
    assert!(!session.game().board().is_free(landing), "il core arriva insieme al disegno");
    assert_eq!(session.game().phase(), Phase::Settling, "la catena non è ancora partita");
    let arrived = drawn_y(&session.scene(), column, f32::from(landing.row.index()));
    assert!(close(arrived, f32::from(landing.row.index()) + 0.5), "arrivato: {arrived}");
    heights.push(arrived);
    let gaps: Vec<f32> = heights.windows(2).map(|pair| pair[0] - pair[1]).collect();
    assert!(gaps.windows(2).all(|pair| pair[1] > pair[0]), "accelera per tutto il tragitto: {gaps:?}");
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
    assert!(highest > 0.55 && highest < 0.65, "un piccolo salto: {highest}");
    for _ in REBOUND_TICKS..=u16::try_from(BOUNCE_TICKS).unwrap() {
        tick(&mut session, Buttons::NONE);
    }
    assert!(close(drawn_y(&session.scene(), 3, 0.5), 0.5), "poi resta giù");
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
    // La brina cade dalla riga nascosta: 12 righe nella colonna vuota, 10 sopra la coppia.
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
            assert!((0.0..0.1).contains(&(low - 2.5)), "arrivata prima, salta un poco: {low}");
        }
        let board = session.game().board();
        let column = |column: u8| (0..=12).find(|row| !board.is_free(at(column, *row))).unwrap();
        assert_eq!(u16::from(column(0)), 12 - (ticks / PER_ROW).min(12), "nel core scendono insieme");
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
    assert!(close(drawn_y(&session.scene(), 3, 4.0), falling), "in pausa la caduta si ferma");
    session.set_paused(false);
    session.advance(TICK.saturating_sub(TICK / 3), Buttons::NONE);
    assert!(close(drawn_y(&session.scene(), 3, 4.0), expected(4, 4, 8.0)), "e riprende da lì");
}
