//! Piccole funzioni di movimento: angoli, ondeggiamento, respiro, fremito, molle, colpi smorzati,
//! curve di ingresso, apertura dei petali, caduta con gravità e rimbalzo.

use core::f32::consts::{FRAC_PI_2, PI, TAU};

use hirahira_core::{Orientation, Position};

use crate::scene::Morph;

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

/// Quanto ondeggia un fiore fermo in questa cella, in radianti: ogni cella ha la sua fase.
pub(crate) fn sway(time: f32, position: Position) -> f32 {
    SWAY_AMPLITUDE * (time * SWAY_SPEED + phase(position)).sin()
}

/// La grandezza di un fiore che respira in questa cella, attorno a 1.
pub(crate) fn breath(time: f32, position: Position) -> f32 {
    1.0 + BREATH_AMPLITUDE * (TAU * BREATH_HZ * time + phase(position)).sin()
}

/// La fase del fremito dei petali di un fiore fermo in questa cella, in secondi: lo stesso tempo e
/// la stessa fase del respiro e dell'ondeggiamento, così il fiore si muove tutto insieme.
pub(crate) fn flutter(time: f32, position: Position) -> f32 {
    time + phase(position)
}

/// La fase di una cella: celle vicine non si muovono all'unisono.
fn phase(position: Position) -> f32 {
    f32::from(position.column.index()) * 1.7 + f32::from(position.row.index()) * 0.9
}

const SWAY_AMPLITUDE: f32 = 0.06;
const SWAY_SPEED: f32 = 1.6;
const BREATH_AMPLITUDE: f32 = 0.025;
const BREATH_HZ: f32 = 0.35;

/// Un valore tra `low` e `high`: `t` va da 0 a 1.
pub(crate) fn between((low, high): (f32, f32), t: f32) -> f32 {
    low + (high - low) * t
}

/// Da 0 a 1 con partenza e arrivo morbidi; fuori dall'intervallo resta a 0 o a 1.
pub(crate) fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Da 0 a 1 superando di poco la meta prima di tornarci, come un piccolo rimbalzo.
pub(crate) fn back_out(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0) - 1.0;
    1.0 + (BACK + 1.0) * u * u * u + BACK * u * u
}

const BACK: f32 = 1.7;

/// Da 0 a 1, veloce all'inizio e morbido all'arrivo.
pub(crate) fn ease_out(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

/// Quanto restano aperti i petali di un fiore schiacciato di `squash`: si chiudono a coppa mentre il
/// fiore si abbassa e si riaprono quando torna su, senza chiudersi mai più di metà.
pub(crate) fn cup(squash: f32) -> f32 {
    (1.0 - CUP * squash.max(0.0)).clamp(0.5, 1.0)
}

const CUP: f32 = 1.5;

/// Un fiore che cambia stagione, `t` tick dopo che il vento lo ha raggiunto. Prima resta il fiore
/// della stagione vecchia, aperto; poi si chiude a bocciolo e rimpicciolisce; chiuso, cambia
/// forma; infine si riapre come fiore della stagione nuova, con un piccolo rimbalzo.
pub(crate) fn morph(t: f32) -> Morph {
    if t < 0.0 {
        return Morph { previous: true, ..Morph::DONE };
    }
    if t < MORPH_CLOSE_TICKS {
        let closed = smoothstep(t / MORPH_CLOSE_TICKS);
        return Morph { previous: true, open: 1.0 - closed, scale: between((1.0, MORPH_BUD), closed) };
    }
    let reopened = (t - MORPH_CLOSE_TICKS) / MORPH_OPEN_TICKS;
    if reopened >= 1.0 {
        return Morph::DONE;
    }
    Morph { previous: false, open: ease_out(reopened), scale: between((MORPH_BUD, 1.0), back_out(reopened)) }
}

/// Quanto dura il cambio di forma di un fiore, dall'arrivo del vento alla fine del rimbalzo.
pub(crate) const MORPH_TICKS: f32 = MORPH_CLOSE_TICKS + MORPH_OPEN_TICKS;
/// In quanti tick il fiore si chiude, e in quanti si riapre: si chiude più in fretta, come al
/// passaggio di una folata, e si riapre piano.
const MORPH_CLOSE_TICKS: f32 = 14.0;
const MORPH_OPEN_TICKS: f32 = 24.0;
/// Quanto è grande il bocciolo, rispetto al fiore: abbastanza da mostrare sempre il colore del posto.
const MORPH_BUD: f32 = 0.7;

/// Un numero che sembra a caso, sempre lo stesso per lo stesso seme: per le scelte solo estetiche.
pub(crate) const fn scatter(seed: u32) -> u32 {
    let mut value = seed.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    value ^= value >> 15;
    value = value.wrapping_mul(0x2C1B_3C6D);
    value ^ (value >> 12)
}

/// Un colpo smorzato, `t` secondi dopo l'urto: sale subito, oscilla e si spegne. Zero prima.
pub(crate) fn impulse(t: f32, amplitude: f32) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    amplitude * (-IMPULSE_DECAY * t).exp() * (IMPULSE_FREQUENCY * t).sin()
}

const IMPULSE_FREQUENCY: f32 = 20.0;
const IMPULSE_DECAY: f32 = 6.5;

/// Quante righe ha percorso un fiore che cade di `rows` righe con accelerazione costante, a `t`
/// (da 0 a 1) del tempo della caduta: `rows × t²`. Parte fermo e arriva alla velocità più alta;
/// fuori dall'intervallo resta alla partenza o all'arrivo.
pub(crate) fn gravity(rows: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    rows * t * t
}

/// Quanto si solleva un fiore arrivato da una caduta, `t` secondi dopo l'arrivo: il colpo smorzato
/// di [`impulse`] prima lo schiaccia, poi lo fa saltare un poco e si spegne. Non scende mai sotto
/// il punto d'arrivo; il salto più alto è circa 0,23 × `height`.
pub(crate) fn rebound(t: f32, height: f32) -> f32 {
    (-impulse(t, height)).max(0.0)
}

/// Una molla smorzata che riporta un valore a zero, superandolo di circa un decimo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Spring {
    /// Quanto manca a zero.
    pub(crate) value: f32,
    /// Quanto cambia il valore in un secondo.
    pub(crate) velocity: f32,
}

impl Spring {
    /// La molla dopo un tick. A riposo si ferma esattamente a zero.
    pub(crate) fn tick(self) -> Self {
        let velocity = self.velocity - (STIFFNESS * self.value + DAMPING * self.velocity) / TICKS_PER_SECOND;
        let value = self.value + velocity / TICKS_PER_SECOND;
        if value.abs() < SNAP && velocity.abs() < SNAP_SPEED {
            Self::default()
        } else {
            Self { value, velocity }
        }
    }
}

/// Pulsazione di 22 radianti al secondo e smorzamento 0,6 del critico: si assesta in circa 18 tick.
const STIFFNESS: f32 = 484.0;
const DAMPING: f32 = 26.4;
const SNAP_SPEED: f32 = 0.01;
const TICKS_PER_SECOND: f32 = 60.0;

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
    fn neighbouring_blossoms_breathe_out_of_step_and_gently() {
        assert!(!close(breath(1.0, at(0, 0)), breath(1.0, at(1, 0))));
        assert!(close(breath(0.0, at(0, 0)), 1.0));
        assert!(
            (0_u16..200).all(|tick| (breath(f32::from(tick) * 0.05, at(3, 2)) - 1.0).abs() <= 0.025 + 1e-6)
        );
        assert!(close(breath(1.0 / (4.0 * 0.35), at(0, 0)), 1.025));
    }

    #[test]
    fn between_and_smoothstep_go_from_start_to_end() {
        assert!(close(between((2.0, 4.0), 0.0), 2.0) && close(between((2.0, 4.0), 0.25), 2.5));
        assert!(close(smoothstep(-1.0), 0.0) && close(smoothstep(0.5), 0.5) && close(smoothstep(2.0), 1.0));
        assert!(smoothstep(0.1) < 0.1 && smoothstep(0.9) > 0.9);
    }

    #[test]
    fn back_out_overshoots_a_little_and_lands_on_one() {
        assert!(close(back_out(0.0), 0.0) && close(back_out(1.0), 1.0) && close(back_out(3.0), 1.0));
        let peak = (0..=100)
            .map(|step| back_out(f32::from(u8::try_from(step).unwrap()) / 100.0))
            .fold(0.0, f32::max);
        assert!(peak > 1.05 && peak < 1.15, "picco {peak}");
    }

    #[test]
    fn ease_out_starts_fast_and_lands_softly_on_one() {
        assert!(close(ease_out(-1.0), 0.0) && close(ease_out(1.0), 1.0) && close(ease_out(2.0), 1.0));
        assert!(close(ease_out(0.5), 0.875));
        assert!(ease_out(0.1) > 0.25, "parte veloce");
    }

    #[test]
    fn a_squashed_blossom_cups_its_petals_but_never_more_than_half() {
        assert!(close(cup(0.0), 1.0));
        assert!(close(cup(0.1), 0.85));
        assert!(close(cup(-0.1), 1.0), "quando rimbalza in alto i petali restano aperti");
        assert!(close(cup(0.9), 0.5));
    }

    #[test]
    fn before_the_wind_arrives_a_blossom_is_still_the_open_blossom_of_the_old_season() {
        assert_eq!(morph(-5.0), Morph { previous: true, open: 1.0, scale: 1.0 });
        assert_eq!(morph(0.0), Morph { previous: true, open: 1.0, scale: 1.0 });
    }

    #[test]
    fn the_wind_closes_a_blossom_into_a_bud_then_it_changes_and_reopens_with_a_little_bounce() {
        let closing = morph(MORPH_CLOSE_TICKS / 2.0);
        assert!(closing.previous);
        assert!(close(closing.open, 0.5) && close(closing.scale, between((1.0, MORPH_BUD), 0.5)));
        let bud = morph(MORPH_CLOSE_TICKS - 0.001);
        assert!(bud.previous && bud.open < 0.01 && (bud.scale - MORPH_BUD).abs() < 0.01);
        let changed = morph(MORPH_CLOSE_TICKS);
        assert_eq!(changed, Morph { previous: false, open: 0.0, scale: MORPH_BUD });
        let reopening = morph(MORPH_CLOSE_TICKS + MORPH_OPEN_TICKS / 2.0);
        assert!(!reopening.previous && close(reopening.open, 0.875));
        let peak = (0..=100)
            .map(|step| {
                morph(MORPH_CLOSE_TICKS + MORPH_OPEN_TICKS * f32::from(u8::try_from(step).unwrap()) / 100.0)
            })
            .map(|morph| morph.scale)
            .fold(0.0, f32::max);
        assert!(peak > 1.02 && peak < 1.06, "rimbalzo {peak}");
        assert_eq!(morph(MORPH_TICKS), Morph::DONE);
        assert_eq!(morph(MORPH_TICKS + 100.0), Morph::DONE);
    }

    #[test]
    fn a_changing_blossom_never_shrinks_below_its_bud_and_keeps_some_colour() {
        for step in 0..=400_u16 {
            let morph = morph(f32::from(step) / 10.0);
            assert!(morph.scale >= MORPH_BUD - 1e-4 && (0.0..=1.0).contains(&morph.open));
        }
    }

    #[test]
    fn petals_flutter_in_step_with_the_breath_of_their_cell() {
        assert!(close(flutter(2.0, at(0, 0)), 2.0));
        assert!(close(flutter(2.0, at(1, 2)), 2.0 + phase(at(1, 2))));
        assert!(!close(flutter(1.0, at(0, 0)), flutter(1.0, at(1, 0))));
    }

    #[test]
    fn scattered_seeds_look_random_but_repeat() {
        assert_eq!(scatter(5), scatter(5));
        assert_ne!(scatter(5), scatter(6));
        let picks: Vec<u32> = (0..12).map(|seed| scatter(seed) % 4).collect();
        assert!((0..4).all(|pick| picks.contains(&pick)), "{picks:?}");
    }

    #[test]
    fn an_impulse_starts_at_once_rings_and_dies_away() {
        assert!(close(impulse(-0.1, 1.0), 0.0) && close(impulse(0.0, 1.0), 0.0));
        let peak = impulse(core::f32::consts::FRAC_PI_2 / 20.0, 0.2);
        assert!(peak > 0.1 && peak < 0.2, "picco {peak}");
        assert!(impulse(0.2, 0.2) < 0.0, "rimbalza oltre il riposo");
        assert!(impulse(0.6, 0.2).abs() < 0.01);
        assert!(close(impulse(0.1, 0.4), 2.0 * impulse(0.1, 0.2)));
    }

    #[test]
    fn gravity_starts_still_speeds_up_all_the_way_and_lands_on_the_last_row() {
        assert!(close(gravity(4.0, 0.0), 0.0) && close(gravity(4.0, 1.0), 4.0));
        assert!(close(gravity(4.0, -1.0), 0.0) && close(gravity(4.0, 2.0), 4.0));
        assert!(close(gravity(2.0, 0.5), 0.5), "a metà tempo un quarto della strada");
        let steps: Vec<f32> = (0_u8..=20).map(|step| gravity(3.0, f32::from(step) / 20.0)).collect();
        let gaps: Vec<f32> = steps.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(gaps.iter().all(|gap| *gap > 0.0), "scende sempre: {steps:?}");
        assert!(gaps.windows(2).all(|pair| pair[1] > pair[0]), "sempre più veloce: {gaps:?}");
    }

    #[test]
    fn a_rebound_squashes_first_then_hops_a_little_and_dies_away() {
        assert!(close(rebound(-0.1, 1.0), 0.0) && close(rebound(0.0, 1.0), 0.0));
        assert!(close(rebound(0.1, 1.0), 0.0), "prima si schiaccia, non salta");
        let samples: Vec<f32> = (0_u8..=60).map(|tick| rebound(f32::from(tick) / 60.0, 1.0)).collect();
        assert!(samples.iter().all(|lift| *lift >= 0.0), "mai sotto l'arrivo");
        let peak = samples.iter().copied().fold(0.0, f32::max);
        assert!(peak > 0.2 && peak < 0.25, "picco {peak}");
        assert!(close(rebound(0.4, 1.0), 0.0), "dopo 24 tick è di nuovo giù");
        let later = (27_u8..=120).map(|tick| rebound(f32::from(tick) / 60.0, 1.0)).fold(0.0, f32::max);
        assert!(later < 0.04, "i salti dopo il primo si spengono: {later}");
        assert!(close(rebound(0.22, 0.5), 0.5 * rebound(0.22, 1.0)));
    }

    #[test]
    fn a_spring_overshoots_by_about_a_tenth_and_comes_to_rest() {
        let mut spring = Spring { value: 1.0, velocity: 0.0 };
        let mut lowest = 1.0_f32;
        for _ in 0..120 {
            spring = spring.tick();
            lowest = lowest.min(spring.value);
        }
        assert!(lowest < -0.05 && lowest > -0.15, "sovraelongazione {lowest}");
        assert_eq!(spring, Spring::default());
        let first = Spring { value: 1.0, velocity: 0.0 }.tick();
        assert!(first.value < 1.0 && first.velocity < 0.0);
        let moving = Spring { value: 0.0, velocity: 1.0 }.tick();
        assert!(moving.value > 0.0, "una molla veloce non si ferma sullo zero");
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
