use super::*;
use crate::board::tests::board;
use crate::geometry::{ROWS, VISIBLE_ROWS, at};
use crate::modes::{Pace, today_seed};
use crate::pair::Orientation;
use crate::rules::{AutoRepeat, Frost, Seasons, Speed, Timing, Varieties};

const SAKURA_PAIR: PairKinds = PairKinds { pivot: Variety::First, satellite: Variety::First };
const SAKURA_JADE: PairKinds = PairKinds { pivot: Variety::First, satellite: Variety::Fifth };

fn rules() -> Rules {
    Rules {
        group_size: 4,
        garden: 0,
        rare: 0,
        pairs: 0,
        varieties: Varieties { initial: 4, max: 5, add_one_every_seasons: 1 },
        speed: Speed {
            start_ticks_per_row: 4,
            fastest_ticks_per_row: 1,
            faster_by_ticks: 0,
            every_pieces: 0,
        },
        timing: Timing {
            soft_drop_ticks_per_row: 1,
            lock_delay_ticks: 2,
            max_lock_resets: 2,
            settle_ticks_per_row: 1,
            clear_ticks: 2,
            sweep_ticks: 3,
        },
        auto_repeat: AutoRepeat { delay_ticks: 2, interval_ticks: 1 },
        seasons: Seasons { chains_per_season: 0 },
        frost: Frost { enabled: false, every_pieces: 1, count: 2 },
        scoring: Rules::default().scoring,
    }
}

fn game_with(rules: Rules) -> Game {
    Game::new(rules, 7).unwrap()
}

fn game() -> Game {
    game_with(rules())
}

fn step(game: &mut Game, buttons: Buttons) -> Vec<Event> {
    game.step(buttons).iter().collect()
}

fn idle(game: &mut Game, ticks: usize) -> Vec<Event> {
    (0..ticks).flat_map(|_| step(game, Buttons::NONE)).collect()
}

fn playing(game: &Game) -> Pair {
    match game.phase() {
        Phase::Playing(pair) => pair,
        other => panic!("the game is not in play: {other:?}"),
    }
}

/// Puts a pair into play with the fixed blossom in this cell and the other above it.
fn put(game: &mut Game, kinds: PairKinds, column: u8, row: u8) {
    let spawn = Pair::spawn_position();
    let columns = i8::try_from(column).unwrap() - i8::try_from(spawn.column.index()).unwrap();
    let rows = i8::try_from(row).unwrap() - i8::try_from(spawn.row.index()).unwrap();
    let pair = Pair::spawn(kinds).unwrap().shifted(columns, rows, &game.board).unwrap();
    game.enter(Phase::Playing(pair));
}

#[test]
fn incoherent_rules_are_refused() {
    let mut rules = rules();
    rules.group_size = 1;
    assert_eq!(Game::new(rules, 1).err(), Some(RulesError::GroupTooSmall));
}

#[test]
fn a_new_game_is_empty_and_no_season_has_passed() {
    let game = game();
    assert!(game.board().is_empty());
    assert_eq!(game.phase(), Phase::Spawning);
    assert_eq!(game.score(), 0);
    assert_eq!(game.seasons_passed(), 0);
    assert_eq!(game.chain(), 0);
    assert_eq!(game.pieces(), 0);
    assert_eq!(game.varieties(), 4);
    assert_eq!(game.rules(), &rules());
    assert_eq!(game.next_pairs().len(), 3);
}

#[test]
fn the_first_tick_spawns_the_first_waiting_pair() {
    let mut game = game();
    let waiting = game.next_pairs().to_vec();
    assert_eq!(step(&mut game, Buttons::NONE), [Event::PairSpawned]);
    let pair = playing(&game);
    assert_eq!(pair.kinds(), waiting[0]);
    assert_eq!(pair.pivot(), Pair::spawn_position());
    assert_eq!(game.next_pairs()[..2], waiting[1..]);
}

#[test]
fn pairs_use_only_the_active_varieties() {
    let mut game = game();
    for _ in 0..200 {
        game.spawn();
        for kinds in game.next_pairs() {
            assert!(kinds.pivot.index() < 4 && kinds.satellite.index() < 4);
        }
    }
}

#[test]
fn the_pair_falls_one_row_every_so_many_ticks() {
    let mut game = game();
    step(&mut game, Buttons::NONE);
    let start = playing(&game).pivot();
    idle(&mut game, 3);
    assert_eq!(playing(&game).pivot(), start);
    assert_eq!(game.progress(), Progress { elapsed: 3, total: 4 });
    idle(&mut game, 1);
    assert_eq!(playing(&game).pivot(), start.offset(0, -1).unwrap());
    assert_eq!(game.progress(), Progress { elapsed: 0, total: 4 });
}

#[test]
fn soft_drop_falls_faster() {
    let mut game = game();
    step(&mut game, Buttons::NONE);
    let start = playing(&game).pivot();
    step(&mut game, Buttons::SOFT_DROP);
    assert_eq!(playing(&game).pivot(), start.offset(0, -1).unwrap());
    assert_eq!(game.progress().total, 1);
}

#[test]
fn the_pair_shifts_until_a_wall() {
    let mut game = game();
    step(&mut game, Buttons::NONE);
    assert_eq!(step(&mut game, Buttons::LEFT), [Event::PairShifted]);
    idle(&mut game, 1);
    assert_eq!(step(&mut game, Buttons::LEFT), [Event::PairShifted]);
    idle(&mut game, 1);
    assert_eq!(playing(&game).pivot().column.index(), 0);
    assert_eq!(step(&mut game, Buttons::LEFT), []);
    assert_eq!(step(&mut game, Buttons::RIGHT), [Event::PairShifted]);
    assert_eq!(playing(&game).pivot().column.index(), 1);
}

#[test]
fn the_pair_rotates_unless_blocked() {
    let mut game = game();
    step(&mut game, Buttons::NONE);
    assert_eq!(step(&mut game, Buttons::ROTATE_CLOCKWISE), [Event::PairRotated]);
    assert_eq!(playing(&game).orientation(), Orientation::Right);
    game.board = board(&[".a.a..", ".a.a.."]);
    put(&mut game, SAKURA_PAIR, 2, 0);
    assert_eq!(step(&mut game, Buttons::ROTATE_COUNTER_CLOCKWISE), []);
    assert_eq!(playing(&game).orientation(), Orientation::Up);
}

#[test]
fn a_resting_pair_locks_after_the_delay() {
    let mut game = game();
    put(&mut game, SAKURA_JADE, 2, 0);
    assert_eq!(idle(&mut game, 2), []);
    assert_eq!(step(&mut game, Buttons::NONE), [Event::PairLocked]);
    assert_eq!(game.board().cell(at(2, 0)), Cell::Blossom(Variety::First));
    assert_eq!(game.board().cell(at(2, 1)), Cell::Blossom(Variety::Fifth));
    assert_eq!(game.pieces(), 1);
    assert_eq!(game.phase(), Phase::Settling);
}

#[test]
fn moving_a_resting_pair_delays_the_lock_a_limited_number_of_times() {
    let mut game = game();
    put(&mut game, SAKURA_JADE, 2, 0);
    assert_eq!(step(&mut game, Buttons::NONE), []);
    assert_eq!(step(&mut game, Buttons::LEFT), [Event::PairShifted]);
    assert_eq!(step(&mut game, Buttons::RIGHT), [Event::PairShifted]);
    assert_eq!(step(&mut game, Buttons::LEFT), [Event::PairShifted]);
    assert_eq!(step(&mut game, Buttons::NONE), [Event::PairLocked]);
}

#[test]
fn soft_drop_on_a_resting_pair_locks_at_once() {
    let mut game = game();
    put(&mut game, SAKURA_JADE, 2, 0);
    assert_eq!(step(&mut game, Buttons::SOFT_DROP), [Event::PairLocked]);
}

#[test]
fn a_split_pair_settles_and_the_next_pair_spawns() {
    let mut game = game();
    game.board = board(&["a....."]);
    let pair =
        Pair::spawn(SAKURA_JADE).unwrap().rotated(crate::pair::Rotation::Clockwise, &game.board).unwrap();
    let pair = pair.shifted(-2, -10, &game.board).unwrap();
    game.enter(Phase::Playing(pair));
    assert_eq!(pair.pivot(), at(0, 1));
    idle(&mut game, 3);
    assert_eq!(game.phase(), Phase::Settling);
    assert!(game.board().is_floating(at(1, 1)));
    assert_eq!(game.progress(), Progress { elapsed: 0, total: 1 });
    idle(&mut game, 1);
    assert_eq!(game.board().cell(at(1, 0)), Cell::Blossom(Variety::Fifth));
    assert_eq!(idle(&mut game, 2), [Event::PairSpawned]);
}

#[test]
fn four_blossoms_are_blown_away() {
    let mut game = game();
    game.board = board(&["a.....", "a....."]);
    put(&mut game, SAKURA_PAIR, 0, 2);
    idle(&mut game, 3);
    let cleared = Event::Cleared { chain: 1, blossoms: 4, frost: 0, points: 40 };
    assert_eq!(step(&mut game, Buttons::NONE), [cleared]);
    assert_eq!(game.chain(), 1);
    assert_eq!(game.score(), 40);
    let Phase::Clearing(mask) = game.phase() else { panic!("no gust") };
    assert_eq!(mask.len(), 4);
    assert_eq!(game.progress(), Progress { elapsed: 0, total: 2 });
    assert_eq!(idle(&mut game, 2), []);
    assert!(game.board().is_empty());
    assert_eq!(step(&mut game, Buttons::NONE), [Event::ChainEnded { length: 1 }]);
    assert_eq!(game.chain(), 0);
    assert_eq!(step(&mut game, Buttons::NONE), [Event::PairSpawned]);
}

#[test]
fn falling_blossoms_make_a_chain() {
    let mut game = game();
    game.board = board(&[".b....", "eb....", "eb....", "baaa.."]);
    put(&mut game, SAKURA_JADE, 4, 0);
    let events = idle(&mut game, 20);
    let first = Event::Cleared { chain: 1, blossoms: 4, frost: 0, points: 40 };
    let second = Event::Cleared { chain: 2, blossoms: 4, frost: 0, points: 240 };
    assert_eq!(
        events,
        [Event::PairLocked, first, second, Event::ChainEnded { length: 2 }, Event::PairSpawned]
    );
    assert_eq!(game.score(), 280);
    assert_eq!(game.board().cell(at(4, 0)), Cell::Blossom(Variety::Fifth));
}

#[test]
fn enough_chains_change_the_season_and_add_a_variety() {
    let mut rules = rules();
    rules.seasons.chains_per_season = 1;
    let mut game = game_with(rules);
    game.board = board(&["a.....", "a....."]);
    put(&mut game, SAKURA_PAIR, 0, 2);
    let events = idle(&mut game, 10);
    assert!(events.contains(&Event::SeasonChanged));
    assert_eq!(game.seasons_passed(), 1);
    assert_eq!(game.varieties(), 5);
}

#[test]
fn a_full_board_ends_the_season_and_sweeps_the_garden() {
    let mut game = game();
    game.board.set(Pair::spawn_position(), Cell::Frost);
    assert_eq!(step(&mut game, Buttons::NONE), [Event::SeasonOver]);
    assert_eq!(game.phase(), Phase::Sweeping);
    assert_eq!(game.progress(), Progress { elapsed: 0, total: 3 });
    assert_eq!(idle(&mut game, 2), []);
    assert_eq!(step(&mut game, Buttons::NONE), [Event::SeasonChanged]);
    assert_eq!(game.seasons_passed(), 1);
    assert!(game.board().is_empty());
    assert_eq!(game.phase(), Phase::Spawning);
    assert_eq!(game.progress(), Progress { elapsed: 0, total: 1 });
    assert_eq!(step(&mut game, Buttons::NONE), [Event::PairSpawned]);
}

#[test]
fn frost_falls_after_the_due_pair() {
    let mut rules = rules();
    rules.frost.enabled = true;
    let mut game = game_with(rules);
    put(&mut game, SAKURA_JADE, 0, 0);
    idle(&mut game, 3);
    assert_eq!(step(&mut game, Buttons::NONE), [Event::FrostDropped { count: 2 }]);
    assert_eq!(game.phase(), Phase::Settling);
    let events = idle(&mut game, usize::from(ROWS) + 1);
    assert_eq!(events, [Event::PairSpawned]);
    let frost: Vec<_> =
        Position::all().filter(|position| game.board().cell(*position) == Cell::Frost).collect();
    assert_eq!(frost.len(), 2);
    assert!(frost.iter().all(|position| position.row.index() == 0));
}

#[test]
fn frost_with_no_free_column_falls_nowhere() {
    let mut rules = rules();
    rules.frost.enabled = true;
    let mut game = game_with(rules);
    for position in Position::all() {
        game.board.set(position, Cell::Frost);
    }
    game.frost_pending = true;
    game.enter(Phase::Settling);
    assert_eq!(step(&mut game, Buttons::NONE), []);
    assert_eq!(game.phase(), Phase::Spawning);
    assert_eq!(step(&mut game, Buttons::NONE), [Event::SeasonOver]);
}

#[test]
fn the_fall_speeds_up_after_enough_pairs() {
    let mut rules = rules();
    rules.speed.faster_by_ticks = 1;
    rules.speed.every_pieces = 1;
    let mut game = game_with(rules);
    put(&mut game, SAKURA_JADE, 2, 0);
    idle(&mut game, 2);
    assert_eq!(step(&mut game, Buttons::NONE), [Event::PairLocked, Event::SpeedIncreased]);
}

#[test]
fn the_same_seed_and_buttons_replay_the_same_game() {
    let replay = || {
        let mut game = Game::new(Rules::default(), 2026).unwrap();
        let mut buttons = Random::new(11);
        let mut log = Vec::new();
        for _ in 0..20_000 {
            let pressed = Buttons::from_bits(u8::try_from(buttons.next_u32() & 0xFF).unwrap());
            log.extend(game.step(pressed).iter());
        }
        (game.score(), game.pieces(), game.seasons_passed(), game.board().clone(), log)
    };
    let first = replay();
    assert_eq!(first, replay());
    // Reference game: if it changes, a rule has changed and it must be explained in the PR. Twenty
    // seasons passed: before the season moved out of the core (ADR 0022) it was spring again.
    assert_eq!((first.0, first.1, first.2), (1840, 455, 20));
}

#[test]
fn the_endless_game_of_the_players_replays_the_same_on_the_msx() {
    // Given the rules people play by, with the garden and the rare blossoms, and the reference buttons
    let mut game = Game::new(Rules::endless(4, Pace::Steady), 2026).unwrap();
    let mut buttons = Random::new(11);
    let (mut born, mut gathered) = (0, 0);
    // When the game goes on for five and a half minutes
    for _ in 0..20_000 {
        for event in game.step(Buttons::from_bits(buttons.next_u32().to_le_bytes()[0])).iter() {
            match event {
                Event::RareBorn => born += 1,
                Event::RareGathered { count } => gathered += count,
                _ => {}
            }
        }
    }
    // And what falls comes to rest, as on the MSX before the comparison
    idle(&mut game, 100);
    // Then it is the game of `GARDEN` in msx/Makefile, whose field is written from the top row
    let rows = (0..VISIBLE_ROWS).rev();
    let field: String = rows
        .flat_map(|row| (0..COLUMNS).map(move |column| at(column, row)))
        .map(|position| match game.board().cell(position) {
            Cell::Empty => '0',
            Cell::Blossom(variety) => char::from(b'1' + variety.index()),
            Cell::Frost => '7',
            Cell::Rare => 'e',
        })
        .collect();
    assert_eq!((game.score(), game.pieces(), game.seasons_passed(), born, gathered), (6440, 435, 1, 14, 6));
    assert_eq!(field, "000000000000000000000000000000000000000000000000000000040000030000242377");
}

#[test]
fn todays_garden_replays_the_same_on_the_msx() {
    // Given the garden of 27 December 2026 and the reference buttons
    let mut game = Game::new(Rules::today(), today_seed(2026, 12, 27)).unwrap();
    let mut buttons = Random::new(11);
    // When it is played to the end of its gust
    let over =
        |game: &Game| game.phase() == Phase::Sweeping && game.progress().elapsed + 1 >= game.progress().total;
    let ticks = (1..20_000).find(|_| {
        game.step(Buttons::from_bits(buttons.next_u32().to_le_bytes()[0]));
        over(&game)
    });
    // Then it is the garden of `TODAY` in msx/Makefile
    assert_eq!((ticks, game.score(), game.pieces()), (Some(1011), 40, 24));
}

#[test]
fn after_the_last_pair_of_a_game_with_an_end_the_field_is_swept() {
    // Given a game of two pairs
    let mut game = Game::new(Rules { pairs: 2, ..rules() }, 1).unwrap();
    // When they land
    let ended =
        (0..1000).any(|_| game.step(Buttons::SOFT_DROP).iter().any(|event| event == Event::SeasonOver));
    assert!(ended, "the game has an end");
    // Then no third comes in, although there is room: the gust carries the two away
    assert_eq!((game.pieces(), game.phase()), (2, Phase::Sweeping));
}

#[test]
fn a_garden_grows_with_every_blossom_and_faster_along_a_chain() {
    // Given a garden to grow, and a chain of two links that waits for a pair
    let mut game = game_with(Rules { garden: 100, ..rules() });
    assert_eq!(game.grown(), 0);
    game.board = board(&["a.....", "a....."]);
    put(&mut game, SAKURA_PAIR, 0, 2);
    // When four blossoms are carried away in one link
    idle(&mut game, 10);
    // Then the garden has grown by four, and the season is still the same
    assert_eq!((game.grown(), game.seasons_passed()), (4, 0));
    // And in the second link of a chain each blossom counts twice
    game.board = board(&["aaaa.."]);
    game.chain = 1;
    game.enter(Phase::Settling);
    idle(&mut game, 4);
    assert_eq!(game.grown(), 12);
}

#[test]
fn a_garden_in_flower_changes_the_season_and_starts_again() {
    // Given a garden that flowers with four blossoms
    let mut game = game_with(Rules { garden: 4, ..rules() });
    game.board = board(&["a.....", "a....."]);
    put(&mut game, SAKURA_PAIR, 0, 2);
    // When they are carried away
    let events = idle(&mut game, 10);
    // Then the season changes and the next garden is bare
    assert!(events.contains(&Event::SeasonChanged));
    assert_eq!((game.grown(), game.seasons_passed()), (0, 1));
}

#[test]
fn a_full_field_halves_the_garden_and_keeps_the_season() {
    // Given a garden half grown and a full field
    let mut game = game_with(Rules { garden: 60, ..rules() });
    game.grown = 31;
    game.board.set(Pair::spawn_position(), Cell::Frost);
    // When the gust sweeps the field
    let events = idle(&mut game, 6);
    // Then half of the garden is left, the season goes on and the field is empty for the next pair
    assert!(events.contains(&Event::SeasonOver) && !events.contains(&Event::SeasonChanged));
    assert_eq!((game.grown(), game.seasons_passed()), (15, 0));
    assert!(events.contains(&Event::PairSpawned));
}

#[test]
fn a_group_beside_almost_a_group_of_another_kind_leaves_a_rare_blossom() {
    // Given three blossoms of another kind beside a group that waits for a pair
    let field = ["b.....", "ba....", "ba...."];
    let mut game = game_with(Rules { rare: 6, garden: 100, ..rules() });
    game.board = board(&field);
    put(&mut game, SAKURA_PAIR, 1, 2);
    // When the group is carried away
    let mut events = Vec::new();
    let mut meetings = Vec::new();
    for _ in 0..10 {
        events.extend(step(&mut game, Buttons::NONE));
        meetings.extend(game.meeting());
    }
    // Then until the gust ends it is known where the rare blossom will be
    assert_eq!(meetings, [at(1, 0); 2]);
    assert_eq!(game.meeting(), None);
    // And a rare blossom is where the two touched, and the garden has grown by the four
    assert!(events.contains(&Event::RareBorn));
    assert_eq!(game.board, board(&["b.....", "b.....", "b*...."]));
    assert_eq!(game.grown(), 4);
    // And without the rule, or beside only two, nothing is left
    for (rare, field) in [(0, field), (6, ["......", "ba....", "ba...."])] {
        let mut game = game_with(Rules { rare, garden: 100, ..rules() });
        game.board = board(&field);
        put(&mut game, SAKURA_PAIR, 1, 2);
        assert!(!idle(&mut game, 10).contains(&Event::RareBorn));
    }
}

#[test]
fn a_rare_blossom_is_gathered_by_a_group_beside_it_and_feeds_the_garden() {
    // Given a rare blossom beside a group, in the second link of a chain
    let mut game = game_with(Rules { rare: 6, garden: 100, ..rules() });
    game.board = board(&["aaaa*."]);
    game.chain = 1;
    game.enter(Phase::Settling);
    // When the group is carried away
    let events = idle(&mut game, 4);
    // Then the rare blossom goes with it, and all of them count twice
    assert!(events.contains(&Event::RareGathered { count: 1 }));
    assert!(game.board().is_empty());
    assert_eq!(game.grown(), 2 * (4 + 6));
}

#[test]
fn a_group_is_pollinated_from_any_side() {
    // Given a group with three blossoms of another kind below, above, to its left or to its right
    for (field, left) in [
        (["......", "aaaa..", "bbbc.."], ["......", "*.....", "bbbc.."]),
        (["......", "bbb...", "aaaa.."], ["......", "bbb...", "*....."]),
        (["b.....", "b.....", "baaaa."], ["b.....", "b.....", "b*...."]),
        (["....b.", "....b.", "aaaab."], ["....b.", "....b.", "...*b."]),
    ] {
        let mut game = game_with(Rules { rare: 6, ..rules() });
        game.board = board(&field);
        game.enter(Phase::Settling);
        // When it is carried away, then it leaves its rare blossom where the two touched
        assert!((0..9).any(|_| step(&mut game, Buttons::NONE).contains(&Event::RareBorn)), "{field:?}");
        assert_eq!(game.board, board(&left), "{field:?}");
    }
}

/// The joystick's two buttons together pause (`hirahira_controls::Together`): the second one undoes the turn
/// of the first by itself, so the pause needs neither a delay nor the core.
#[test]
fn two_opposite_turns_one_just_after_the_other_leave_the_pair_as_it_was() {
    let (one, other) = (Buttons::ROTATE_CLOCKWISE, Buttons::ROTATE_COUNTER_CLOCKWISE);
    for first in [one, other] {
        for ticks_between in 0..=8 {
            let mut touched = Game::new(Rules::default(), 7).unwrap();
            let mut untouched = touched.clone();
            step(&mut touched, Buttons::NONE);
            step(&mut untouched, Buttons::NONE);
            for _ in 0..ticks_between {
                step(&mut touched, first);
                step(&mut untouched, Buttons::NONE);
            }
            if ticks_between > 0 {
                assert_ne!(playing(&touched), playing(&untouched), "the first turns at once");
            }
            step(&mut touched, one.with(other));
            step(&mut untouched, Buttons::NONE);
            assert_eq!(playing(&touched), playing(&untouched), "{ticks_between} ticks after {first:?}");
        }
    }
}
