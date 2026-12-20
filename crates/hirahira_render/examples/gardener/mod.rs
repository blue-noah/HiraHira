//! A stronger automatic player than `autoplay`'s, for the frames of `snapshot`: before each pair it
//! tries every column and rotation on a copy of the game, which follows the real rules, and keeps
//! the one that scores and leaves the field lowest, with the blossoms of a kind side by side. It
//! plays like a calm player: the field seldom fills, and the score grows season after season. The
//! rules are those of the game and the play stays deterministic: the same seed gives the same game.

use hirahira_core::{Buttons, COLUMNS, Cell, Game, Orientation, Phase, Position};
use hirahira_game::Session;

/// The rotations the player tries, as clockwise turns from the pair's entry, upright.
const TURNS: [Orientation; 4] = [Orientation::Up, Orientation::Right, Orientation::Down, Orientation::Left];

/// The longest a trial may take, in ticks: enough for the pair to land and every chain to end.
const TRIAL_TICKS: u32 = 3000;

/// Where the pair should go: the column of the fixed blossom and the rotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Target {
    column: u8,
    orientation: Orientation,
}

/// The player: it remembers where the pair in play should go.
#[derive(Debug, Default)]
pub struct Gardener {
    plan: Option<(u32, Target)>,
}

impl Gardener {
    /// The buttons for this tick of the session.
    pub fn buttons(&mut self, session: &Session, tick: u32) -> Buttons {
        let game = session.game();
        let Phase::Playing(_) = game.phase() else { return Buttons::NONE };
        let target = match self.plan {
            Some((pieces, target)) if pieces == game.pieces() => target,
            _ => {
                let target = best(game, tick);
                self.plan = Some((game.pieces(), target));
                target
            }
        };
        steer(game, target, tick)
    }
}

/// The buttons that bring the pair to `target`, a press every fourth tick, as a person would.
fn steer(game: &Game, target: Target, tick: u32) -> Buttons {
    let Phase::Playing(pair) = game.phase() else { return Buttons::NONE };
    if !tick.is_multiple_of(4) {
        return Buttons::NONE;
    }
    if pair.orientation() != target.orientation {
        return Buttons::ROTATE_CLOCKWISE;
    }
    match pair.pivot().column.index().cmp(&target.column) {
        std::cmp::Ordering::Less => Buttons::RIGHT,
        std::cmp::Ordering::Greater => Buttons::LEFT,
        std::cmp::Ordering::Equal => Buttons::SOFT_DROP,
    }
}

/// The best place for the pair in play, from tick `tick`: the first of the best, column by column.
fn best(game: &Game, tick: u32) -> Target {
    let targets = TURNS
        .into_iter()
        .flat_map(|orientation| (0..COLUMNS).map(move |column| Target { column, orientation }));
    let mut choice = Target { column: 2, orientation: Orientation::Up };
    let mut highest = i64::MIN;
    for target in targets {
        if let Some(value) = trial(game, target, tick)
            && value > highest
        {
            highest = value;
            choice = target;
        }
    }
    choice
}

/// How good it is to put the pair at `target`: `None` if the pair cannot get there.
fn trial(game: &Game, target: Target, tick: u32) -> Option<i64> {
    let mut copy = game.clone();
    let pieces = copy.pieces();
    let mut last = None;
    for step in tick..tick + TRIAL_TICKS {
        if let Phase::Playing(pair) = copy.phase() {
            last = Some((pair.orientation(), pair.pivot().column.index()));
        }
        copy.step(steer(&copy, target, step));
        match copy.phase() {
            Phase::Sweeping => return Some(i64::MIN / 2),
            Phase::Spawning | Phase::Playing(_) if copy.pieces() > pieces => {
                let reached = last == Some((target.orientation, target.column));
                return reached.then(|| value(game, &copy));
            }
            _ => {}
        }
    }
    None
}

/// The worth of the field after a move: the points won, the blossoms of a kind that touch, and a
/// low field, above all where the pairs come in.
fn value(before: &Game, after: &Game) -> i64 {
    let points = i64::from(after.score() - before.score());
    let board = after.board();
    let mut heights = [0_i64; COLUMNS as usize];
    let mut touching = 0_i64;
    for position in Position::all() {
        let cell = board.cell(position);
        if cell.is_empty() {
            continue;
        }
        let column = usize::from(position.column.index());
        heights[column] = heights[column].max(i64::from(position.row.index()) + 1);
        if let Cell::Blossom(kind) = cell {
            let same =
                |other: Option<Position>| other.is_some_and(|other| board.cell(other) == Cell::Blossom(kind));
            touching += i64::from(same(position.offset(1, 0))) + i64::from(same(position.offset(0, 1)));
        }
    }
    let height: i64 = heights.iter().map(|height| height * height).sum();
    let entry = if heights[2] >= 9 { 10_000 } else { 0 };
    points * 4 + touching * 30 - height * 3 - entry
}
