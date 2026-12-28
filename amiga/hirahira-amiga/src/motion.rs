//! The smooth motion of the falling pair, as on the desktop (`hirahira_game`, `motion.rs` and
//! `presenter.rs`), in fixed point: the 68030 of the reference machine has no FPU.
//!
//! The pair falls continuously between one row and the next, at two speeds where a single one would
//! hide half of its rows ([`fallen`]); when it moves sideways, rotates or
//! changes speed, the drawing does not jump but catches up with it: a spring for the shift, one
//! for the rotation, and the vertical offset that shrinks at every tick. The springs have the
//! same constants as the desktop and advance at every tick of the core, 60 per second; the
//! position is read at every frame, with the fraction of a tick the frame carries on top
//! ([`Pace`]).
//!
//! Positions are in 1/256 of a pixel, angles in 1/64 of [`TURN`]ths of a turn.
//!
//! [`Pace`]: crate::controls::Pace

use hirahira_core::{Board, Game, Orientation, Pair, PairKinds, Phase, Position, VISIBLE_ROWS};

use crate::look::{CELL_HEIGHT, CELL_WIDTH, FIELD, FLOWER_INSET};
use crate::sprites::GRID;

/// A pixel, in fixed point.
pub const PIXEL: i32 = 256;
/// A turn, in angle units.
pub const TURN: i32 = 1024;
/// An angle unit, in fixed point.
const ANGLE: i32 = 64;

/// The fifths of a tick in a field: 60 ticks and 50 fields a second.
const FIELD_FIFTHS: i32 = 6;

/// The sine of a quarter turn, in 65 steps, times 16 384.
const QUARTER_SINE: [i32; 65] = [
    0, 402, 804, 1205, 1606, 2006, 2404, 2801, 3196, 3590, 3981, 4370, 4756, 5139, 5520, 5897, 6270, 6639,
    7005, 7366, 7723, 8076, 8423, 8765, 9102, 9434, 9760, 10080, 10394, 10702, 11003, 11297, 11585, 11866,
    12140, 12406, 12665, 12916, 13160, 13395, 13623, 13842, 14053, 14256, 14449, 14635, 14811, 14978, 15137,
    15286, 15426, 15557, 15679, 15791, 15893, 15986, 16069, 16143, 16207, 16261, 16305, 16340, 16364, 16379,
    16384,
];

/// The sine of `angle`, in angle units, times 16 384.
#[must_use]
pub fn sine(angle: i32) -> i32 {
    let angle = angle.rem_euclid(TURN);
    let quarter = TURN / 4;
    let (folded, sign) = match angle / quarter {
        0 => (angle, 1),
        1 => (TURN / 2 - angle, 1),
        2 => (angle - TURN / 2, -1),
        _ => (TURN - angle, -1),
    };
    // 256 units per quarter, 64 steps: 4 units per step, interpolated.
    let step = usize::try_from(folded / 4).unwrap_or(0).min(64);
    let low = QUARTER_SINE[step];
    let high = QUARTER_SINE[(step + 1).min(64)];
    sign * (low + (high - low) * (folded % 4) / 4)
}

/// The cosine of `angle`, times 16 384.
#[must_use]
pub fn cosine(angle: i32) -> i32 {
    sine(angle + TURN / 4)
}

/// The angle of the flower that turns around the fixed one, anticlockwise from the right.
#[must_use]
pub const fn angle(orientation: Orientation) -> i32 {
    match orientation {
        Orientation::Right => 0,
        Orientation::Up => TURN / 4,
        Orientation::Left => TURN / 2,
        Orientation::Down => 3 * TURN / 4,
    }
}

/// The shortest rotation from one angle to the other, between half a turn back and half forward.
#[must_use]
pub const fn shortest_turn(from: i32, to: i32) -> i32 {
    let turn = (to - from).rem_euclid(TURN);
    if turn > TURN / 2 { turn - TURN } else { turn }
}

/// A damped spring that brings a value back to zero, overshooting it by about a tenth: the
/// desktop's constants, 22 radians per second and 0.6 of critical damping, at 60 ticks per
/// second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spring {
    /// How far it is from zero.
    pub value: i32,
    /// How much the value changes in a second.
    pub velocity: i32,
}

impl Spring {
    /// The spring after a tick. Below `snap`, both still and slow, it stops at zero.
    #[must_use]
    pub const fn tick(self, snap: i32) -> Self {
        // velocity -= (484 × value + 26.4 × velocity) / 60; value += velocity / 60.
        let velocity = self.velocity - (4840 * self.value + 264 * self.velocity) / 600;
        let value = self.value + velocity / 60;
        if value.abs() < snap && velocity.abs() < snap * 10 {
            Self { value: 0, velocity: 0 }
        } else {
            Self { value, velocity }
        }
    }
}

/// The vertical offset after a tick: it shrinks to 55 %, as on the desktop.
const fn settle(value: i32) -> i32 {
    let next = value * 141 / 256;
    if next.abs() < 4 { 0 } else { next }
}

/// Where the pair is, without the springs: the top left corner of the fixed flower, in 1/256 of
/// a pixel on the screen, and the angle of the flower that turns around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pose {
    x: i32,
    y: i32,
    angle: i32,
}

/// The memory of the pair's motion, updated at every tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Follow {
    /// Where the pair was at the end of the last tick.
    last: Option<Pose>,
    shift: Spring,
    turn: Spring,
    drop: i32,
}

/// The pair to draw in a frame: the two flowers, with the top left corner in pixels on the
/// screen, and their places. Horizontally there is also the half pixel: AGA sprites move by
/// 35 ns, a quarter of a lowres pixel; vertically the lines are already half lines of the field,
/// with interlace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PairPlace {
    /// The places of the two flowers.
    pub kinds: PairKinds,
    /// The fixed flower.
    pub pivot: (i16, i16),
    /// The flower that turns around it.
    pub satellite: (i16, i16),
    /// Half a pixel more to the right, for the pivot and the satellite.
    pub halves: (bool, bool),
    /// The angle of the pivot and of the satellite, in tenths of a degree clockwise: the sway and
    /// the lean ([`crate::sway`]), filled in by [`crate::look::Look::pair`].
    pub sway: (i16, i16),
}

impl Follow {
    /// Nothing to follow.
    pub const NEW: Self = Self {
        last: None,
        shift: Spring { value: 0, velocity: 0 },
        turn: Spring { value: 0, velocity: 0 },
        drop: 0,
    };

    /// Records a tick of the core: shifts, rotations and jumps in speed are added to the
    /// springs, which then advance.
    pub fn observe(&mut self, game: &Game) {
        let Phase::Playing(pair) = game.phase() else {
            *self = Self::default();
            return;
        };
        let progress = game.progress();
        let total = i32::from(progress.total.max(1));
        let elapsed = i32::from(progress.elapsed);
        let start = pose(game.board(), pair, elapsed * 5, total * 5);
        if let Some(last) = self.last {
            self.shift.value += last.x - start.x;
            self.turn.value += shortest_turn(start.angle, last.angle) * ANGLE;
            self.drop += last.y - start.y;
        }
        self.shift = self.shift.tick(PIXEL / 50);
        self.turn = self.turn.tick(ANGLE / 4);
        self.drop = settle(self.drop);
        self.last = Some(pose(game.board(), pair, (elapsed + 1) * 5, total * 5));
    }

    /// The pair in this frame, `fifths` fifths of a tick after the last tick: nothing if there is
    /// none.
    #[must_use]
    pub fn place(&self, game: &Game, fifths: u8) -> Option<PairPlace> {
        let Phase::Playing(pair) = game.phase() else {
            return None;
        };
        let progress = game.progress();
        let step = i32::from(progress.elapsed) * 5 + i32::from(fifths.min(4));
        let target = pose(game.board(), pair, step, i32::from(progress.total.max(1)) * 5);
        let x = target.x + self.shift.value;
        let y = target.y + self.drop;
        let turn = target.angle * ANGLE + self.turn.value;
        // Two different flowers side by side: the copper changes bank between them.
        let kinds = pair.kinds();
        let level = sine(turn / ANGLE).abs() < LEVEL;
        let x = if level && kinds.pivot != kinds.satellite { roomy(x) } else { x };
        // The satellite turns on an ellipse: one cell away, 48 pixels horizontally and 40
        // vertically.
        let reach = (i32::from(CELL_WIDTH) * PIXEL, i32::from(CELL_HEIGHT) * PIXEL);
        let turn = turn / ANGLE;
        let around = (x + reach.0 * cosine(turn) / 16_384, y - reach.1 * sine(turn) / 16_384);
        let (pivot, pivot_half) = pixels(x, y);
        let (satellite, satellite_half) = pixels(around.0, around.1);
        Some(PairPlace { kinds, pivot, satellite, halves: (pivot_half, satellite_half), sway: (0, 0) })
    }

    /// How fast the drawing catches up with a shift, in 1/256 of a pixel per second, rightwards
    /// if positive: the pair leans with it ([`crate::sway::lean`]).
    #[must_use]
    pub const fn velocity(&self) -> i32 {
        self.shift.velocity
    }
}

/// The sine, times 16 384, under which the pair counts as level: the satellite less than 4 rows up or
/// down.
const LEVEL: i32 = 1638;
/// How far past a point of the copper's grid the pair can be, from its place in a column, and still
/// leave room between its two flowers for a bank that shows late: measured on the frames of the four
/// seasons, sway included ([`crate::sprites::SWITCH_LATE`]).
const ROOM: i32 = 3 * PIXEL;

/// The place nearest to `x`, in 1/256 of a pixel, where two flowers side by side leave the copper a
/// point with room: at most 2.5 pixels away, while the pair slides. At rest in a column the pair does
/// not move.
#[must_use]
pub fn roomy(x: i32) -> i32 {
    let grid = i32::from(GRID) * PIXEL;
    let past = (x - i32::from(FIELD.x + FLOWER_INSET) * PIXEL).rem_euclid(grid);
    if past <= ROOM {
        x
    } else if past - ROOM <= grid - past {
        x - past + ROOM
    } else {
        x - past + grid
    }
}

/// A point in 1/256 of a pixel, rounded to the pixel vertically and to the half pixel
/// horizontally: the pixel, and whether there is the extra half.
fn pixels(x: i32, y: i32) -> ((i16, i16), bool) {
    let round = |value: i32, unit: i32| (value + unit / 2).div_euclid(unit);
    let halves = round(x, PIXEL / 2);
    let x = i16::try_from(halves.div_euclid(2)).unwrap_or(0);
    ((x, i16::try_from(round(y, PIXEL)).unwrap_or(0)), halves.rem_euclid(2) == 1)
}

/// The pose of the pair at `step` out of `total` of the row's time: it moves down only if it can
/// fall.
fn pose(board: &Board, pair: Pair, step: i32, total: i32) -> Pose {
    let pivot = pair.pivot();
    let row = i32::from(VISIBLE_ROWS) - 1 - i32::from(pivot.row.index());
    let column = i32::from(pivot.column.index()) * i32::from(CELL_WIDTH);
    let x = (i32::from(FIELD.x + FLOWER_INSET) + column) * PIXEL;
    let y = (i32::from(FIELD.y) + row * i32::from(CELL_HEIGHT)) * PIXEL;
    let falling = can_fall(board, pivot, pair.satellite()) && can_fall(board, pair.satellite(), pivot);
    let fall = if falling { fallen(step, total) } else { 0 };
    Pose { x, y: y + fall, angle: angle(pair.orientation()) }
}

/// How far down its cell the pair is at `step` out of `total` of the cell's time, both in fifths of a
/// tick, in 1/256 of a row.
///
/// The screen is interlaced: a field shows every other row. At an odd number of rows per field, one at
/// the start of the game and three later, both fields show the same rows of the flowers and the other
/// half is never seen. Near those speeds ([`beats`]) the pair takes the first half of the cell's time
/// half a row per field slower and the second half as much faster: it lands on the same tick, and the
/// two fields share the flower's rows.
fn fallen(step: i32, total: i32) -> i32 {
    let step = step.clamp(0, total);
    let cell = i32::from(CELL_HEIGHT) * PIXEL;
    if !beats(total) {
        return cell * step / total.max(1);
    }
    let half = cell / 2;
    let slower = total * PIXEL / (4 * FIELD_FIFTHS);
    if 2 * step < total {
        (half - slower) * 2 * step / total
    } else {
        half - slower + (half + slower) * (2 * step - total) / total
    }
}

/// Whether a cell every `total` fifths of a tick is within a fifth of a row per field from an odd
/// number of rows.
const fn beats(total: i32) -> bool {
    let speed = 100 * CELL_HEIGHT as i32 * FIELD_FIFTHS / if total > 0 { total } else { 1 };
    (speed % 200 - 100).abs() <= 20
}

fn can_fall(board: &Board, position: Position, partner: Position) -> bool {
    position.offset(0, -1).is_some_and(|below| below == partner || board.is_free(below))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hirahira_core::{Buttons, Rules};

    fn game() -> Game {
        Game::new(Rules::default(), 2026).unwrap()
    }

    #[test]
    fn the_sine_goes_round_the_circle() {
        assert_eq!(sine(0), 0);
        assert_eq!(sine(TURN / 4), 16_384);
        assert_eq!(sine(TURN / 2), 0);
        assert_eq!(sine(3 * TURN / 4), -16_384);
        assert_eq!(cosine(0), 16_384);
        assert_eq!(cosine(TURN / 2), -16_384);
        assert!((sine(TURN / 12) - 8165).abs() < 8, "85 units, almost 30 degrees: about a half");
        assert_eq!(sine(-TURN / 4), -16_384);
        assert!((0..TURN).all(|angle| sine(angle).abs() <= 16_384));
    }

    #[test]
    fn the_shortest_turn_is_never_more_than_half_a_circle() {
        assert_eq!(shortest_turn(0, TURN / 4), TURN / 4);
        assert_eq!(shortest_turn(TURN / 4, 0), -TURN / 4);
        assert_eq!(shortest_turn(TURN / 2, 3 * TURN / 4), TURN / 4);
        assert_eq!(shortest_turn(3 * TURN / 4, 0), TURN / 4);
        assert_eq!(shortest_turn(0, TURN / 2), TURN / 2);
    }

    #[test]
    fn a_spring_overshoots_a_little_and_comes_to_rest() {
        let mut spring = Spring { value: 20 * PIXEL, velocity: 0 };
        let mut lowest = spring.value;
        for _ in 0..120 {
            spring = spring.tick(PIXEL / 50);
            lowest = lowest.min(spring.value);
        }
        assert!(lowest < -PIXEL && lowest > -4 * PIXEL, "overshoot {lowest}");
        assert_eq!(spring, Spring::default());
    }

    #[test]
    fn a_new_pair_falls_smoothly_frame_by_frame() {
        let mut game = game();
        let mut follow = Follow::default();
        // Until the pair is born.
        while !matches!(game.phase(), Phase::Playing(_)) {
            game.step(Buttons::NONE);
            follow.observe(&game);
        }
        let first = follow.place(&game, 0).unwrap();
        let mut ys = vec![first.pivot.1];
        let mut pace = crate::controls::Pace::default();
        for _ in 0..100 {
            for _ in 0..pace.ticks() {
                game.step(Buttons::NONE);
                follow.observe(&game);
            }
            if let Some(place) = follow.place(&game, pace.fifths()) {
                ys.push(place.pivot.1);
            }
        }
        let steps: Vec<i16> = ys.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(steps.iter().all(|step| (0..=2).contains(step)), "never backwards nor in jumps: {steps:?}");
        assert!(longest_half(&ys) <= 6, "both halves of the flower's rows are seen: {ys:?}");
        assert!(ys.last().unwrap() - ys[0] >= 30, "it falls: {ys:?}");
    }

    /// The longest run of fields that show the same half of a flower's rows, with its top at `ys`.
    fn longest_half(ys: &[i16]) -> usize {
        let halves: Vec<i16> = (0..).zip(ys).map(|(field, y)| (field + y) & 1).collect();
        halves.chunk_by(|one, next| one == next).map(<[i16]>::len).max().unwrap_or(0)
    }

    #[test]
    fn at_every_speed_the_fields_share_the_rows_and_each_cell_lands_on_time() {
        let speed = Rules::default().speed;
        let cell = i32::from(CELL_HEIGHT) * PIXEL;
        for ticks in speed.fastest_ticks_per_row..=speed.start_ticks_per_row {
            let total = i32::from(ticks) * 5;
            assert_eq!((fallen(0, total), fallen(total, total)), (0, cell), "{ticks} ticks");
            // A hundred cells, field by field.
            let ys: Vec<i16> = (0..100 * total / FIELD_FIFTHS)
                .map(|field| field * FIELD_FIFTHS)
                .map(|at| pixels(0, at / total * cell + fallen(at % total, total)).0.1)
                .collect();
            let most = i16::try_from(cell * FIELD_FIFTHS / total / PIXEL).unwrap() + 2;
            for pair in ys.windows(2) {
                assert!((0..=most).contains(&(pair[1] - pair[0])), "{ticks} ticks: {pair:?}");
            }
            assert!(longest_half(&ys) <= 6, "{ticks} ticks: {} fields", longest_half(&ys));
        }
    }

    #[test]
    fn a_shifted_pair_slides_to_the_next_column() {
        let mut game = game();
        let mut follow = Follow::default();
        while !matches!(game.phase(), Phase::Playing(_)) {
            game.step(Buttons::NONE);
            follow.observe(&game);
        }
        let before = follow.place(&game, 0).unwrap().pivot.0;
        game.step(Buttons::RIGHT);
        follow.observe(&game);
        let mut xs = vec![follow.place(&game, 0).unwrap().pivot.0];
        for _ in 0..30 {
            game.step(Buttons::NONE);
            follow.observe(&game);
            xs.push(follow.place(&game, 0).unwrap().pivot.0);
        }
        assert!(xs[0] < before + 10, "it does not jump: {before} {xs:?}");
        assert!(xs.iter().any(|x| *x > before + CELL_WIDTH), "it overshoots the target a little: {xs:?}");
        assert_eq!(*xs.last().unwrap(), before + CELL_WIDTH);
    }

    #[test]
    fn a_rotated_satellite_swings_round_the_pivot() {
        let mut game = game();
        let mut follow = Follow::default();
        while !matches!(game.phase(), Phase::Playing(_)) {
            game.step(Buttons::NONE);
            follow.observe(&game);
        }
        let place = follow.place(&game, 0).unwrap();
        assert_eq!(place.satellite, (place.pivot.0, place.pivot.1 - CELL_HEIGHT), "above");
        game.step(Buttons::ROTATE_CLOCKWISE);
        follow.observe(&game);
        let mut angles = Vec::new();
        for _ in 0..30 {
            let place = follow.place(&game, 0).unwrap();
            let offset = (place.satellite.0 - place.pivot.0, place.satellite.1 - place.pivot.1);
            // On the ellipse of one cell: (x / 48)² + (y / 40)² = 1, to within a pixel.
            let (x, y) = (f32::from(offset.0), f32::from(offset.1));
            let (wide, high) = (f32::from(CELL_WIDTH), f32::from(CELL_HEIGHT));
            let reach = (x / wide).powi(2) + (y / high).powi(2);
            assert!((reach - 1.0).abs() < 2.5 / high, "always one cell away: {offset:?}");
            angles.push(offset);
            game.step(Buttons::NONE);
            follow.observe(&game);
        }
        assert!(angles.iter().any(|(x, y)| *x > 5 && *y < -5), "it passes through the diagonal: {angles:?}");
        assert_eq!(*angles.last().unwrap(), (CELL_WIDTH, 0), "it ends on the right");
    }

    #[test]
    fn a_level_pair_of_two_kinds_moves_little_to_leave_room_for_the_switch() {
        let column = i32::from(FIELD.x + FLOWER_INSET) * PIXEL;
        for step in -200..200 {
            let x = column + step * PIXEL / 4;
            let (near, next) = (roomy(x), roomy(x + PIXEL / 4));
            assert!((near - x).abs() <= 5 * PIXEL / 2, "{x} {near}");
            assert!(near <= next, "never backwards: {x}");
            assert_eq!(roomy(near), near);
        }
        for column_at in 0..6 {
            let at = column + column_at * i32::from(CELL_WIDTH) * PIXEL;
            assert_eq!(roomy(at), at, "a pair at rest stays in its column");
        }
    }

    #[test]
    fn a_point_rounds_to_the_half_pixel_across_and_the_line_down() {
        assert_eq!(pixels(10 * PIXEL, 7 * PIXEL), ((10, 7), false));
        assert_eq!(pixels(10 * PIXEL + 100, 7 * PIXEL + 100), ((10, 7), true));
        assert_eq!(pixels(10 * PIXEL + 200, 7 * PIXEL + 200), ((11, 8), false));
        assert_eq!(pixels(-PIXEL / 2, 0), ((-1, 0), true));
    }

    #[test]
    fn a_sliding_pair_steps_half_a_pixel_at_a_time() {
        let mut game = game();
        let mut follow = Follow::default();
        while !matches!(game.phase(), Phase::Playing(_)) {
            game.step(Buttons::NONE);
            follow.observe(&game);
        }
        game.step(Buttons::RIGHT);
        follow.observe(&game);
        let mut halves = false;
        for _ in 0..30 {
            game.step(Buttons::NONE);
            follow.observe(&game);
            halves |= follow.place(&game, 0).unwrap().halves.0;
        }
        assert!(halves, "halfway it passes through half pixels");
        assert_eq!(follow.place(&game, 0).unwrap().halves, (false, false), "at rest, on the grid");
    }

    #[test]
    fn without_a_pair_there_is_nothing_to_follow() {
        let game = game();
        let mut follow = Follow::default();
        follow.observe(&game);
        assert_eq!(follow, Follow::default());
        assert_eq!(follow.place(&game, 3), None);
    }

    /// The pair is born in its column and, left alone, comes back to the grid: turned or
    /// shifted, the springs come to rest. On the Amiga this was not so because of an m68k backend
    /// bug (blue-noah/llvm-m68k-builds, patch 0007): the angle read from the previous pair was
    /// 256 << 16.
    #[test]
    fn a_pair_left_alone_rests_on_the_grid_after_turns_and_shifts() {
        let mut game = Game::new(Rules::default(), 2026).unwrap();
        let mut follow = Follow::default();
        let mut state = 11_u32;
        let (mut quiet, mut was_playing) = (0, false);
        let on_grid = |x: i16| (x - FIELD.x - FLOWER_INSET).rem_euclid(CELL_WIDTH) == 0;
        for _ in 0..20_000 {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let buttons = match state % 23 {
                0 => Buttons::LEFT,
                1 => Buttons::RIGHT,
                2 => Buttons::ROTATE_CLOCKWISE,
                3 => Buttons::ROTATE_COUNTER_CLOCKWISE,
                _ => Buttons::NONE,
            };
            quiet = if buttons == Buttons::NONE { quiet + 1 } else { 0 };
            game.step(buttons);
            follow.observe(&game);
            let playing = matches!(game.phase(), Phase::Playing(_));
            if let Some(place) = follow.place(&game, 0) {
                if !was_playing {
                    let column = FIELD.x + FLOWER_INSET + 2 * CELL_WIDTH;
                    assert_eq!(
                        (place.pivot.0, place.satellite.0),
                        (column, column),
                        "it is born in its column"
                    );
                }
                if quiet > 45 {
                    assert!(on_grid(place.pivot.0) && on_grid(place.satellite.0), "{place:?}");
                }
            }
            was_playing = playing;
        }
    }
}
