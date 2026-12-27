//! How long the seasons last with the garden to grow, played by the `gardener`:
//! pairs per season, seasons in flower and fields that filled up, over some seeds.
//!
//! `cargo run --release --example balance -- <garden> [seeds] [ticks]`

mod gardener;

use gardener::Gardener;
use hirahira_core::{Event, Rules, Seasons};
use hirahira_game::Session;
use hirahira_garden::{Date, Season};
use std::time::Duration;

fn main() {
    let numbers: Vec<u32> = std::env::args().skip(1).filter_map(|word| word.parse().ok()).collect();
    let number = |at: usize, usual: u32| numbers.get(at).copied().unwrap_or(usual);
    let small = |value: u32| u16::try_from(value).expect("a small number");
    let rules = Rules {
        garden: small(number(0, 0)),
        seasons: Seasons { chains_per_season: if number(0, 0) == 0 { 10 } else { 0 } },
        ..Rules::default()
    };
    let (seeds, ticks) = (number(1, 4), number(2, 36_000));
    let players: Vec<_> = (1..=seeds)
        .map(|seed| {
            std::thread::spawn(move || {
                let mut session =
                    Session::new(rules, seed, Season::on(0, Date { year: 2026, month: 4, day: 10 }))
                        .expect("valid rules");
                let mut gardener = Gardener::default();
                let (mut changes, mut full) = (Vec::new(), 0);
                for tick in 0..ticks {
                    let buttons = gardener.buttons(&session, tick);
                    session.advance(Duration::from_nanos(16_666_667), buttons);
                    for event in session.events() {
                        match event {
                            Event::SeasonChanged => changes.push(session.game().pieces()),
                            Event::SeasonOver => full += 1,
                            _ => {}
                        }
                    }
                }
                (seed, session.game().pieces(), session.game().score(), full, changes)
            })
        })
        .collect();
    for player in players {
        let (seed, pairs, score, full, changes) = player.join().expect("a game");
        println!("seed {seed}: {pairs} pairs, {score} points, full {full}, seasons at {changes:?}");
    }
}
