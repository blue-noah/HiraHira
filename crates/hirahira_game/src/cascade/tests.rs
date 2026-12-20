use super::*;
use hirahira_core::{Column, Row};

fn at(column: u8, row: u8) -> Position {
    Position::new(Column::new(column).unwrap(), Row::new(row).unwrap())
}

/// The default rules' clear.
const CLEAR: u16 = 36;
const SWEEP: u16 = 90;

#[test]
fn with_the_default_rules_a_clear_lights_up_for_6_ticks_cascades_for_12_and_bursts_in_18() {
    let pace = GustPace::of(CLEAR);
    assert_eq!(pace, GustPace { charge: 6, step: 4, spread: 12, burst: 18 });
    assert_eq!(CLEAR, hirahira_core::Rules::default().timing.clear_ticks);
    assert_eq!(SWEEP, hirahira_core::Rules::default().timing.sweep_ticks);
}

#[test]
fn whatever_the_length_of_a_clear_its_last_petal_comes_off_before_it_ends() {
    for clear in 1..=600 {
        let pace = GustPace::of(clear);
        assert_eq!(pace.charge + pace.spread + pace.burst, clear, "{pace:?}");
        assert!(pace.step >= 1);
        for count in 1..=78 {
            let last = pace.moments(count).max().unwrap();
            assert!(last + pace.burst <= clear, "{clear} {count}: {last}");
        }
    }
}

#[test]
fn the_blossoms_of_a_small_group_burst_a_step_apart() {
    let pace = GustPace::of(CLEAR);
    assert_eq!(pace.moments(4).collect::<Vec<_>>(), [6, 10, 14, 18]);
    assert_eq!(pace.moments(2).collect::<Vec<_>>(), [6, 10]);
    assert_eq!(pace.moments(1).collect::<Vec<_>>(), [6]);
    assert_eq!(pace.moments(0).count(), 0);
}

#[test]
fn the_blossoms_of_a_large_group_crowd_into_the_same_spread_in_order() {
    // Given a clear of twenty cells, when the cascade spaces them,
    let pace = GustPace::of(CLEAR);
    let moments: Vec<u16> = pace.moments(20).collect();
    // then it starts with the first after the charge and ends with the last within the spread,
    assert_eq!((moments[0], moments[19]), (6, 18));
    // never going back and never leaving more than a step between two,
    assert!(moments.windows(2).all(|pair| pair[1] >= pair[0] && pair[1] - pair[0] <= pace.step));
    // and no more than two of them burst in the same tick.
    for tick in 6..=18 {
        assert!(moments.iter().filter(|moment| **moment == tick).count() <= 2, "{tick}: {moments:?}");
    }
}

#[test]
fn an_order_beyond_the_group_waits_as_long_as_the_last() {
    let pace = GustPace::of(CLEAR);
    assert_eq!(pace.delay(9, 4), pace.delay(3, 4));
    assert_eq!(pace.delay(0, 0), 0);
}

#[test]
fn long_gusts_do_not_overflow() {
    let pace = GustPace::of(u16::MAX);
    assert_eq!(pace.delay(77, 78), pace.spread);
    let sweep = Cascade::sweep(u16::MAX, u16::MAX);
    assert!(Position::all().all(|position| sweep.burst(position).start >= sweep.burst(position).light));
}

#[test]
fn a_clear_bursts_from_the_cell_that_completed_the_group_outwards() {
    // Given an L of five blossoms completed by the one at (1, 1),
    let cells = [at(0, 0), at(1, 0), at(2, 0), at(1, 1), at(1, 2)];
    let cascade = Cascade::clear(cells, at(1, 1), CLEAR);
    let start = |column, row| cascade.burst(at(column, row)).start;
    // then that one bursts first, after the charge,
    assert_eq!(start(1, 1), 6);
    // its neighbours next, the lower one before the higher one,
    assert!(start(1, 1) < start(1, 0) && start(1, 0) < start(1, 2));
    // and the farthest last, the left before the right.
    assert!(start(1, 2) < start(0, 0) && start(0, 0) < start(2, 0));
    // They all light up together, at the start of the gust,
    assert!(cells.iter().all(|cell| cascade.burst(*cell).light == 0));
    // and every one bursts exactly once, at the moments of a clear of five.
    let mut starts: Vec<u16> = cells.iter().map(|cell| cascade.burst(*cell).start).collect();
    starts.sort_unstable();
    assert_eq!(starts, GustPace::of(CLEAR).moments(5).collect::<Vec<_>>());
    assert_eq!(cascade.pace(), GustPace::of(CLEAR));
}

#[test]
fn a_cell_given_twice_bursts_once() {
    let cascade = Cascade::clear([at(0, 0), at(0, 0), at(0, 1)], at(0, 0), CLEAR);
    assert_eq!((cascade.burst(at(0, 0)).start, cascade.burst(at(0, 1)).start), (6, 10));
    // Even the whole field, and one more.
    let everything = Cascade::clear(Position::all().chain([at(3, 3)]), at(3, 3), CLEAR);
    assert_eq!(everything.burst(at(3, 3)).start, 6);
    assert_eq!(Position::all().map(|position| everything.burst(position).start).max(), Some(18));
}

#[test]
fn the_wind_of_the_sweep_crosses_the_field_from_the_top_left() {
    let sweep = Cascade::sweep(SWEEP, CLEAR);
    let burst = |column, row| sweep.burst(at(column, row));
    // The top left lights up first, as the sweep begins, and the bottom right last.
    assert_eq!(burst(0, ROWS - 1).light, 0);
    let last = burst(COLUMNS - 1, 0);
    assert_eq!(last.start + GustPace::of(CLEAR).burst, SWEEP, "its last petal comes off as the sweep ends");
    for position in Position::all() {
        let here = sweep.burst(position);
        // Every cell bursts once the wind has reached it and charged it,
        assert_eq!(here.start, here.light + GustPace::of(CLEAR).charge);
        // the wind blows to the right and downwards.
        if let Some(right) = position.offset(1, 0) {
            assert!(sweep.burst(right).light > here.light, "{position:?}");
        }
        if let Some(below) = position.offset(0, -1) {
            assert!(sweep.burst(below).light > here.light, "{position:?}");
        }
    }
}

#[test]
fn in_the_sweep_only_a_few_blossoms_burst_in_each_tick() {
    // Before the cascade the whole field burst at once: 72 visible cells in one tick.
    let sweep = Cascade::sweep(SWEEP, CLEAR);
    for tick in 0..SWEEP {
        let bursting = Position::all()
            .filter(|position| position.row.is_visible() && sweep.burst(*position).start == tick)
            .count();
        assert!(bursting <= 3, "{tick}: {bursting}");
    }
}

#[test]
fn without_a_gust_every_cell_would_burst_at_once() {
    let none = Cascade::default();
    assert!(Position::all().all(|position| none.burst(position) == Burst::default()));
    assert_eq!(none.pace(), GustPace::of(CLEAR));
}
