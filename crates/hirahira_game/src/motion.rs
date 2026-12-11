//! Piccole funzioni di movimento: angoli, frame delle animazioni, ondeggiamento, smorzamento.

use core::f32::consts::{FRAC_PI_2, PI, TAU};

use hirahira_core::{Orientation, Position};

/// L'angolo del fiore che ruota attorno a quello fisso, in radianti in senso antiorario da destra.
pub(crate) const fn angle(orientation: Orientation) -> f32 {
    match orientation {
        Orientation::Right => 0.0,
        Orientation::Up => FRAC_PI_2,
        Orientation::Left => PI,
        Orientation::Down => -FRAC_PI_2,
    }
}

/// La rotazione più breve per passare da un angolo all'altro, tra -π e π.
pub(crate) fn shortest_turn(from: f32, to: f32) -> f32 {
    let turn = (to - from).rem_euclid(TAU);
    if turn > PI { turn - TAU } else { turn }
}

/// Il frame di un'animazione di `frames` immagini, a questo avanzamento da 0 a 1.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "l'avanzamento è tra 0 e 1 e i frame sono pochi"
)]
pub(crate) fn frame(progress: f32, frames: u8) -> u8 {
    let last = frames.saturating_sub(1);
    ((progress.clamp(0.0, 1.0) * f32::from(frames)) as u8).min(last)
}

/// Quanto ondeggia un fiore fermo in questa cella, in radianti: ogni cella ha la sua fase.
pub(crate) fn sway(time: f32, position: Position) -> f32 {
    let phase = f32::from(position.column.index()) * 1.7 + f32::from(position.row.index()) * 0.9;
    SWAY_AMPLITUDE * (time * SWAY_SPEED + phase).sin()
}

const SWAY_AMPLITUDE: f32 = 0.06;
const SWAY_SPEED: f32 = 1.6;

/// Riduce un valore verso zero a ogni tick, per spostamenti e rotazioni morbidi.
pub(crate) fn settle_towards_zero(value: f32) -> f32 {
    let next = value * EASING;
    if next.abs() < SNAP { 0.0 } else { next }
}

const EASING: f32 = 0.55;
const SNAP: f32 = 0.001;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use hirahira_core::{Column, Row};

    pub(crate) fn close(left: f32, right: f32) -> bool {
        (left - right).abs() < 1e-4
    }

    pub(crate) fn at(column: u8, row: u8) -> Position {
        Position::new(Column::new(column).unwrap(), Row::new(row).unwrap())
    }

    #[test]
    fn angles_go_counter_clockwise_from_the_right() {
        assert!(close(angle(Orientation::Right), 0.0));
        assert!(close(angle(Orientation::Up), FRAC_PI_2));
        assert!(close(angle(Orientation::Left), PI));
        assert!(close(angle(Orientation::Down), -FRAC_PI_2));
    }

    #[test]
    fn the_shortest_turn_is_never_more_than_half_a_circle() {
        assert!(close(shortest_turn(0.0, FRAC_PI_2), FRAC_PI_2));
        assert!(close(shortest_turn(FRAC_PI_2, 0.0), -FRAC_PI_2));
        assert!(close(shortest_turn(PI, -FRAC_PI_2), FRAC_PI_2));
        assert!(close(shortest_turn(-FRAC_PI_2, PI), -FRAC_PI_2));
        assert!(close(shortest_turn(0.0, PI), PI));
    }

    #[test]
    fn frames_split_the_progress_evenly() {
        assert_eq!(frame(0.0, 5), 0);
        assert_eq!(frame(0.19, 5), 0);
        assert_eq!(frame(0.2, 5), 1);
        assert_eq!(frame(0.99, 5), 4);
        assert_eq!(frame(1.0, 5), 4);
        assert_eq!(frame(7.0, 5), 4);
        assert_eq!(frame(-1.0, 5), 0);
        assert_eq!(frame(0.5, 0), 0);
    }

    #[test]
    fn neighbouring_blossoms_sway_out_of_step_and_gently() {
        let left = sway(1.0, at(0, 0));
        let right = sway(1.0, at(1, 0));
        let above = sway(1.0, at(0, 1));
        assert!(!close(left, right));
        assert!(!close(left, above));
        assert!(close(left, SWAY_AMPLITUDE * SWAY_SPEED.sin()));
        assert!((0_u16..100).all(|tick| sway(f32::from(tick) * 0.1, at(2, 3)).abs() <= SWAY_AMPLITUDE));
    }

    #[test]
    fn values_settle_to_zero() {
        assert!(close(settle_towards_zero(1.0), EASING));
        assert!(close(settle_towards_zero(-1.0), -EASING));
        assert!(close(settle_towards_zero(0.0015), 0.0));
        let mut value = 1.0;
        for _ in 0..20 {
            value = settle_towards_zero(value);
        }
        assert!(close(value, 0.0));
    }
}
