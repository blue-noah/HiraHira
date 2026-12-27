//! With and without the rare blossoms: how long the seasons are, how often one is born, and whether
//! playing for them pays. Some players
//! look at the pair in play and at the next one, the others only at the pair in play.
//!
//! `cargo run --release -p hirahira_core --example pollination -- [rare] [seeds] [pairs] [garden] [kinds]`

use hirahira_core::{
    Buttons, COLUMNS, Cell, Event, Game, Orientation, Phase, Position, Rules, Seasons, Timing, Varieties,
};

const TURNS: [Orientation; 4] = [Orientation::Up, Orientation::Right, Orientation::Down, Orientation::Left];
type Target = (u8, Orientation);

#[derive(Clone, Copy, Default)]
struct Tally {
    born: u32,
    gathered: u32,
    /// Growth from ordinary blossoms, and from the rare ones.
    plain: i32,
    rare: i32,
    chains: [u32; 6],
    full: u32,
    seasons: u32,
}

/// Plays the pair to `target`; false if it cannot get there.
fn place(game: &mut Game, target: Target, tally: &mut Tally) -> bool {
    let (pieces, mut last, mut press, mut link) = (game.pieces(), None, false, 0);
    for _ in 0..3000 {
        let mut buttons = Buttons::NONE;
        if let Phase::Playing(pair) = game.phase() {
            if game.pieces() > pieces {
                return last == Some(target);
            }
            let column = pair.pivot().column.index();
            last = Some((column, pair.orientation()));
            press = !press;
            buttons = if last == Some(target) {
                Buttons::SOFT_DROP
            } else if !press {
                Buttons::NONE
            } else if pair.orientation() != target.1 {
                Buttons::ROTATE_CLOCKWISE
            } else if column < target.0 {
                Buttons::RIGHT
            } else {
                Buttons::LEFT
            };
        }
        let events = *game.step(buttons);
        let full = events.iter().any(|event| event == Event::SeasonOver);
        for event in events.iter() {
            match event {
                Event::Cleared { chain, blossoms, .. } => {
                    tally.plain += i32::from(blossoms) * i32::from(chain);
                    link = i32::from(chain);
                }
                Event::RareGathered { count } => {
                    tally.gathered += u32::from(count);
                    tally.rare += i32::from(count) * i32::from(game.rules().rare) * link;
                }
                Event::RareBorn => tally.born += 1,
                Event::ChainEnded { length } => tally.chains[usize::from(length.min(6)) - 1] += 1,
                Event::SeasonChanged => tally.seasons += 1,
                _ => {}
            }
        }
        if full {
            tally.full += 1;
            return true;
        }
    }
    false
}

fn field(game: &Game, aware: bool) -> i64 {
    let board = game.board();
    let mut heights = [0_i64; COLUMNS as usize];
    let (mut touching, mut rare) = (0, 0);
    for at in Position::all() {
        let cell = board.cell(at);
        if cell.is_empty() {
            continue;
        }
        let column = usize::from(at.column.index());
        heights[column] = heights[column].max(i64::from(at.row.index()) + 1);
        let near = [(1, 0), (0, 1), (-1, 0), (0, -1)].map(|(x, y)| at.offset(x, y));
        match cell {
            Cell::Blossom(_) => {
                touching += near[..2]
                    .iter()
                    .flatten()
                    .filter(|other| board.cell(**other) == cell)
                    .fold(0, |count, _| count + 1);
            }
            Cell::Rare if aware => {
                // Worth more next to blossoms that already have a companion.
                let ready = near.iter().flatten().filter(|other| {
                    let kind = board.cell(**other);
                    matches!(kind, Cell::Blossom(_))
                        && [(1, 0), (0, 1), (-1, 0), (0, -1)]
                            .iter()
                            .any(|(x, y)| other.offset(*x, *y).is_some_and(|next| board.cell(next) == kind))
                });
                rare += 2 + ready.fold(0, |count, _| count + 1);
            }
            _ => {}
        }
    }
    let height: i64 = heights.iter().map(|height| height * height).sum();
    let entry = if heights[2] >= 9 { 20_000 } else { 0 };
    touching * 30 - height * 3 - entry + rare * i64::from(game.rules().rare) * 10
}

/// Growth is what fills the garden: a blossom of the first link is worth 40.
fn best(game: &Game, aware: bool, short: bool) -> Target {
    let targets = || TURNS.into_iter().flat_map(|turn| (0..COLUMNS).map(move |column| (column, turn)));
    let worth = |tally: &Tally| {
        i64::from(tally.plain + if aware { tally.rare } else { 0 }) * 40 - i64::from(tally.full) * 1_000_000
    };
    let mut choice = ((2, Orientation::Up), i64::MIN);
    for first in targets() {
        let (mut game, mut tally) = (game.clone(), Tally::default());
        if !place(&mut game, first, &mut tally) {
            continue;
        }
        let mut value = i64::MIN;
        if tally.full > 0 {
            value = worth(&tally);
        } else if short {
            value = worth(&tally) + field(&game, aware);
        } else {
            for second in targets() {
                let (mut game, mut tally) = (game.clone(), tally);
                if place(&mut game, second, &mut tally) {
                    value = value.max(worth(&tally) + field(&game, aware));
                }
            }
        }
        if value > choice.1 {
            choice = (first, value);
        }
    }
    choice.0
}

fn main() {
    let numbers: Vec<u32> = std::env::args().skip(1).filter_map(|word| word.parse().ok()).collect();
    let number = |at: usize, usual: u32| numbers.get(at).copied().unwrap_or(usual);
    let (rare, seeds, pairs, garden) = (number(0, 6), number(1, 12), number(2, 600), number(3, 100));
    let kinds = u8::try_from(number(4, 4)).expect("a few kinds");
    println!("{kinds} kinds, rare {rare}, garden {garden}, {seeds} seeds of {pairs} pairs");
    let players = [("no rule", 0, false), ("ignores it", rare, false), ("plays for it", rare, true)];
    for (index, (name, rare, aware)) in players.into_iter().chain(players).enumerate() {
        let short = index >= players.len();
        let sight = if short { "one pair" } else { "two pairs" };
        let games: Vec<_> = (1..=seeds)
            .map(|seed| std::thread::spawn(move || play((rare, garden, kinds), seed, pairs, aware, short)))
            .collect();
        let results: Vec<_> = games.into_iter().map(|game| game.join().expect("a game")).collect();
        let mut sum = Tally::default();
        let mut other = 0;
        for (tally, different) in &results {
            sum.born += tally.born;
            sum.gathered += tally.gathered;
            sum.plain += tally.plain;
            sum.rare += tally.rare;
            sum.full += tally.full;
            sum.seasons += tally.seasons;
            other += different;
            for (all, one) in sum.chains.iter_mut().zip(tally.chains) {
                *all += one;
            }
        }
        let total = f64::from(seeds * pairs);
        let per_season: Vec<_> = results.iter().map(|(tally, _)| pairs / tally.seasons.max(1)).collect();
        println!(
            "{sight}, {name:>12}: {:.1} pairs/season {per_season:?}, full {}, born {:.1}/100, gathered {:.1}/100, growth/pair {:.2}+{:.2}, chains {:?}, other move {:.1}%",
            total / f64::from(sum.seasons.max(1)),
            sum.full,
            f64::from(sum.born) * 100.0 / total,
            f64::from(sum.gathered) * 100.0 / total,
            f64::from(sum.plain) / total,
            f64::from(sum.rare) / total,
            sum.chains,
            f64::from(other) * 100.0 / total,
        );
    }
}

fn play(
    (rare, garden, kinds): (u32, u32, u8),
    seed: u32,
    pairs: u32,
    aware: bool,
    short: bool,
) -> (Tally, u32) {
    let small = |value: u32| u16::try_from(value).expect("a small number");
    let usual = Rules::default();
    let rules = Rules {
        garden: small(garden),
        rare: small(rare),
        varieties: Varieties { initial: kinds, max: kinds, add_one_every_seasons: 0 },
        seasons: Seasons { chains_per_season: 0 },
        // Only the choices are measured: the waits are as short as they can be.
        timing: Timing {
            lock_delay_ticks: 0,
            settle_ticks_per_row: 1,
            clear_ticks: 1,
            sweep_ticks: 1,
            ..usual.timing
        },
        ..usual
    };
    let mut game = Game::new(rules, seed).expect("valid rules");
    let (mut tally, mut different) = (Tally::default(), 0);
    while game.pieces() < pairs {
        while !matches!(game.phase(), Phase::Playing(_)) {
            game.step(Buttons::NONE);
        }
        let target = best(&game, aware, short);
        if rare != 0 && best(&game, !aware, short) != target {
            different += 1;
        }
        place(&mut game, target, &mut tally);
    }
    (tally, different)
}
