//! Turns the state of the game into a scene, keeping the memory the animations need: birth and
//! spring moves of the pair, landings with the ripple, growing stems, shines, the wind's charge,
//! blossoms that burst one after the other, petals, season change, settling under gravity
//! (ADR 0010, 0018, 0032).

mod fall;

use core::f32::consts::{FRAC_PI_2, TAU};

use hirahira_core::{
    Board, COLUMNS, Cell, CellMask, Column, Event, Game, Pair, Phase, Position, ROWS, Row, Variety,
};
use hirahira_garden::Season;

use crate::cascade::{Burst, Cascade, GustPace};
use crate::motion::{
    Spring, angle, back_out, between, breath, cup, ease_out, flutter, impulse, scatter, settle_towards_zero,
    shortest_turn, smoothstep, sway,
};
use crate::particles::Particles;
use crate::scene::{Background, Bloom, Image, PLANTS, Scene, Sprite};
use fall::{Fall, is_falling};
use wave::Wave;

mod wave;

const CELLS: usize = COLUMNS as usize * ROWS as usize;
/// The cell at the bottom left of the field.
const BOTTOM_LEFT: Position = Position::new(Column::new(0).unwrap(), Row::new(0).unwrap());
const TICKS_PER_SECOND: f32 = 60.0;
/// How long the passage from one season to the next lasts.
const SEASON_FADE_TICKS: u16 = 120;
/// How far to the right the wind moves the frost it carries away.
const WIND_DRIFT: f32 = 0.35;

/// The pair is born from a bud: how big it is at the start and in how many ticks it opens.
const BUD_SCALE: f32 = 0.55;
const BIRTH_TICKS: f32 = 27.0;
/// In how many ticks the pair's petals open from the bud: as in the approved proposal, a little
/// longer than the growth, with almost all of the opening in the first ticks.
const OPEN_TICKS: f32 = 36.0;
/// In how many ticks the newborn pair becomes opaque.
const FADE_IN_TICKS: f32 = 12.0;
/// The flash of light at birth, which fades while the pair opens.
const BIRTH_FLASH: f32 = 0.3;
/// The pair in play has a light that breathes between these two values.
const ACTIVE_LIGHT: (f32, f32) = (0.07, 0.13);
const ACTIVE_LIGHT_HZ: f32 = 1.1;
/// While falling each blossom swings like a leaf, in antiphase with the other.
const FALL_SWING: f32 = 0.11;
const FALL_SWING_HZ: f32 = 0.8;
const SATELLITE_PHASE: f32 = 1.9;
/// The pair leans towards where it moves: radians for each cell per second, and the maximum.
const LEAN: f32 = 0.04;
const MAX_LEAN: f32 = 0.35;
/// How much the pair grows while it turns a quarter turn.
const TURN_GROWTH: f32 = 0.06;
/// In the fast drop the blossoms stretch and leave a trail of ever more transparent copies.
const DROP_STRETCH: (f32, f32) = (0.93, 1.12);
const TRAIL: [f32; 3] = [0.35, 0.2, 0.1];
const TRAIL_GAP: f32 = 0.35;
/// The landing silhouette breathes between these opacities, relative to its full opacity.
const GHOST_BREATH: (f32, f32) = (0.67, 1.0);
const GHOST_BREATH_HZ: f32 = 0.9;

/// A blossom that lands squashes and bounces; the knock passes down to the blossoms below, weaker.
const LANDING: f32 = 0.2;
const BOUNCE_TICKS: i16 = 36;
const RIPPLE_DELAY_TICKS: i16 = 4;
const RIPPLE_ROWS: i16 = 2;
/// How much a blossom widens for each part of height it loses.
const SQUASH_WIDENING: f32 = 0.7;
/// Half the height of a blossom, in cells: whatever squashes keeps its base still.
const HALF_HEIGHT: f32 = 0.35;
/// In how many ticks the stem between two equal neighbouring blossoms grows.
const STEM_TICKS: f32 = 21.0;

/// The turn of the plant at `x` in the breeze, in radians: ten sways a minute, a whole number, because
/// the time starts again every minute.
fn plant_sway(time: f32, x: f32) -> f32 {
    0.08 * (core::f32::consts::TAU * time / 6.0 + x).sin()
}

/// How far from the falling pair a resting blossom feels it pass, in cells.
const PASSING_REACH: f32 = 2.2;
/// How much a blossom leans away from the pair beside it, in radians.
const PASSING_LEAN: f32 = 0.5;
/// How much of the way a blossom leans, or comes back, on every tick.
const PASSING_PACE: f32 = 0.14;
/// How much of the way the plants of the garden grow on every tick.
const GARDEN_PACE: f32 = 0.05;
/// The height of the plants, on the lower rod of the scroll, in cells from the bottom of the field.
const PLANT_ROW: f32 = -0.36;
/// The size of a plant, from bud to flower, in cells: small, not to look like another row to play.
const PLANT_SCALE: (f32, f32) = (0.32, 0.54);
/// How much the blossoms charge with light, and swell, before they burst (ADR 0032).
const CHARGE_LIGHT: f32 = 0.42;
const CHARGE_GROWTH: f32 = 0.12;
/// Every so often a shine of light crosses a resting blossom picked at random: every how many
/// ticks, and in how many ticks it crosses it.
const SHINE_EVERY_TICKS: u32 = 150;
const SHINE_TICKS: u16 = 54;
/// The light of a rare blossom breathes between these two values.
const RARE_LIGHT: (f32, f32) = (0.05, 0.3);
const RARE_LIGHT_HZ: f32 = 0.5;
/// Each link of the chain after the first lights the charge a quarter more.
const CHAIN_LIGHT: f32 = 0.25;
/// The light fades while the blossom lets go of its petals: it is out at this part of the burst.
const CHARGE_FADE: f32 = 0.4;

/// Where the pair is seen: the centre of the fixed blossom and the angle of the other.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PairPose {
    x: f32,
    y: f32,
    angle: f32,
}

/// The bounce of a blossom: the ticks since the impact, negative if the knock has yet to arrive.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Bounce {
    ticks: i16,
    amplitude: f32,
}

impl Bounce {
    fn tick(self) -> Self {
        if self.ticks >= BOUNCE_TICKS { Self::default() } else { Self { ticks: self.ticks + 1, ..self } }
    }

    /// How squashed the blossom is, at `alpha` of the way to the next tick.
    fn squash(self, alpha: f32) -> f32 {
        impulse((f32::from(self.ticks) + alpha) / TICKS_PER_SECOND, self.amplitude)
    }
}

/// The shine in progress: the cell of the blossom it crosses and for how many ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shine {
    cell: usize,
    ticks: u16,
}

/// The memory of the animations, updated on every tick.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Presenter {
    ticks: u32,
    /// Where the pair was at the end of the last tick, without the offsets.
    pair: Option<PairPose>,
    /// For how many ticks the pair has been in play: 1 in the tick it is born.
    pair_ticks: u16,
    shift: Spring,
    turn: Spring,
    drop: f32,
    bounces: [Bounce; CELLS],
    /// For how many ticks each cell's stem to the right (even indices) or upwards (odd) has been there.
    stems: [u16; 2 * CELLS],
    shine: Option<Shine>,
    particles: Particles,
    /// The season the game started with: the real one of the arena, on the day the game is
    /// played.
    start: Season,
    season: Season,
    previous_season: Season,
    season_ticks: u16,
    wave: Wave,
    fall: Fall,
    /// When each cell of the gust in progress lights up and bursts.
    cascade: Cascade,
    /// The tick at which a blossom last landed in each cell: the last one to land completes the
    /// group, and the cascade starts from it.
    landed: [u32; CELLS],
    /// How far the garden at the foot of the field has grown, from 0 to 1, as shown.
    garden: f32,
    /// How much each resting blossom leans away from the pair that passes by, in radians.
    leans: [f32; CELLS],
    /// The last rare blossom born: its cell and for how many ticks it has been there.
    newborn: Option<(Position, u16)>,
}

impl Presenter {
    /// The memory of a game that, in the arena of `start`, started in the season `start`.
    pub(crate) fn new(game: &Game, start: Season) -> Self {
        let season = start.after(game.seasons_passed());
        Self {
            ticks: 0,
            pair: None,
            pair_ticks: 0,
            shift: Spring::default(),
            turn: Spring::default(),
            drop: 0.0,
            bounces: [Bounce::default(); CELLS],
            stems: [0; 2 * CELLS],
            shine: None,
            particles: Particles::default(),
            start,
            season,
            previous_season: season,
            season_ticks: SEASON_FADE_TICKS,
            wave: Wave::default(),
            fall: Fall::default(),
            cascade: Cascade::default(),
            landed: [0; CELLS],
            garden: 0.0,
            leans: [0.0; CELLS],
            newborn: None,
        }
    }

    /// Records a tick: `before` and `phase` are the field and the phase before the tick.
    pub(crate) fn observe(&mut self, before: &Board, phase: Phase, game: &Game, events: &[Event]) {
        self.ticks = self.ticks.wrapping_add(1);
        self.season_ticks = self.season_ticks.saturating_add(1).min(SEASON_FADE_TICKS);
        self.wave.tick();
        self.particles.tick();
        self.follow_pair(game);
        self.track_bounces(before, phase, game, events);
        self.lean_away(game);
        self.grow_stems(game);
        self.pass_shine(game);
        self.blow_away(before, phase, game);
        self.start_gust(phase, game);
        self.burst_frost(game);
        self.open_rare(before, game, events);
        self.fall.observe(before, phase, game, events);
        self.grow_garden(game, events);
        for event in events {
            if *event == Event::SeasonChanged {
                self.previous_season = self.season;
                self.season = self.start.after(game.seasons_passed());
                self.season_ticks = 0;
                self.particles.retire();
                self.wave = Wave::start();
            }
        }
        self.wave.follow(before, phase, game, self.pair_ticks == 1, &mut self.particles);
    }

    /// The season on show.
    pub(crate) const fn season(&self) -> Season {
        self.season
    }

    /// The scene at `alpha` (from 0 to 1) of the time between this tick and the next.
    /// `rest` is the seconds spent paused, which keep breath and sway going gently. The sprites go
    /// in `sprites`, emptied first.
    pub(crate) fn scene(&self, game: &Game, alpha: f32, rest: f32, mut sprites: Vec<Sprite>) -> Scene {
        let progress = game.progress();
        let step = ((f32::from(progress.elapsed) + alpha) / f32::from(progress.total)).clamp(0.0, 1.0);
        let time =
            (f32::from(u16::try_from(self.ticks % 3600).unwrap_or(0)) + alpha) / TICKS_PER_SECOND + rest;
        sprites.clear();
        self.stem_sprites(game, alpha, &mut sprites);
        if let Phase::Playing(pair) = game.phase() {
            ghosts(game.board(), pair, time, &mut sprites);
        }
        for position in Position::all() {
            if let Some(sprite) = self.cell_sprite(game, position, time, alpha) {
                sprites.push(self.wave.cell(sprite, position, alpha));
            }
        }
        let pair_from = sprites.len();
        if let Phase::Playing(pair) = game.phase() {
            self.pair_sprites(game, pair, step, time, alpha, &mut sprites);
        }
        self.wave.pass_over(&mut sprites, pair_from, alpha);
        sprites.extend(self.particles.sprites(time, alpha));
        let next = game.next_pairs();
        let mix = f32::from(self.season_ticks) / f32::from(SEASON_FADE_TICKS);
        let (from, to) = (self.previous_season.set().light, self.season.set().light);
        Scene {
            background: Background {
                season: self.season,
                previous: self.previous_season,
                mix,
                tint: [0, 1, 2].map(|channel| between((from[channel], to[channel]), mix)),
            },
            sprites,
            wind: Some(time),
            garden: self.plants(game, time),
            preview: [next[0], next[1]],
            preview_morph: self.wave.preview(alpha),
            score: game.score(),
            best: None,
            left: None,
            chain: game.chain(),
            grey: 0.0,
            pause: None,
        }
    }

    /// The plants catch up with the garden of the core; when they are all in flower and the season
    /// changes, the wind carries their petals away.
    fn grow_garden(&mut self, game: &Game, events: &[Event]) {
        let garden = game.rules().garden;
        if garden == 0 {
            return;
        }
        if events.contains(&Event::SeasonChanged) {
            for (slot, kind) in (0_u8..).zip(Variety::ALL.into_iter().cycle().take(PLANTS)) {
                self.particles.burst(Cell::Blossom(kind), f32::from(slot) + 0.5, PLANT_ROW);
            }
            self.garden = 0.0;
        }
        let grown = f32::from(game.grown()) / f32::from(garden);
        self.garden += (grown - self.garden) * GARDEN_PACE;
    }

    /// The plants at the foot of the field: they come into flower one after the other, from the left.
    fn plants(&self, game: &Game, time: f32) -> [Option<Sprite>; PLANTS] {
        let mut plants = [None; PLANTS];
        if game.rules().garden == 0 {
            return plants;
        }
        let kinds = Variety::ALL.into_iter().cycle();
        for ((slot, kind), plant) in (0_u8..).zip(kinds).zip(&mut plants) {
            let grown = (self.garden * f32::from(COLUMNS) - f32::from(slot)).clamp(0.0, 1.0);
            let x = f32::from(slot) + 0.5;
            let bloom = Bloom { open: grown, ..Bloom::OPEN };
            *plant = Some(Sprite {
                rotation: plant_sway(time, x),
                opacity: between((0.45, 1.0), grown),
                bloom,
                ..Sprite::new(Image::Blossom(kind), x, PLANT_ROW).scaled(between(PLANT_SCALE, grown))
            });
        }
        plants
    }

    /// Moves and turns of the pair do not snap: the drawing catches up with it on a spring.
    fn follow_pair(&mut self, game: &Game) {
        let Phase::Playing(pair) = game.phase() else {
            self.pair = None;
            self.pair_ticks = 0;
            self.shift = Spring::default();
            self.turn = Spring::default();
            self.drop = 0.0;
            return;
        };
        let progress = game.progress();
        let start = pose(game.board(), pair, f32::from(progress.elapsed) / f32::from(progress.total));
        if let Some(last) = self.pair {
            self.shift.value += last.x - start.x;
            self.turn.value += shortest_turn(start.angle, last.angle);
            self.drop += last.y - start.y;
        }
        self.shift = self.shift.tick();
        self.turn = self.turn.tick();
        self.drop = settle_towards_zero(self.drop);
        self.pair =
            Some(pose(game.board(), pair, f32::from(progress.elapsed + 1) / f32::from(progress.total)));
        self.pair_ticks = self.pair_ticks.saturating_add(1);
    }

    /// A blossom bounces when it lands: from the pair or after a fall.
    fn track_bounces(&mut self, before: &Board, phase: Phase, game: &Game, events: &[Event]) {
        let board = game.board();
        for position in Position::all() {
            let bounce = &mut self.bounces[index(position)];
            *bounce = if board.cell(position).is_empty() { Bounce::default() } else { bounce.tick() };
        }
        if let Phase::Playing(pair) = phase
            && events.contains(&Event::PairLocked)
        {
            for position in [pair.pivot(), pair.satellite()] {
                if !board.is_floating(position) {
                    self.land(board, position);
                }
            }
        }
        for position in Position::all() {
            let cell = before.cell(position);
            if !matches!(cell, Cell::Blossom(_)) || !before.is_floating(position) {
                continue;
            }
            if let Some(below) = position.offset(0, -1)
                && board.cell(below) == cell
                && !board.is_floating(below)
            {
                self.land(board, below);
            }
        }
    }

    /// The blossoms beside the falling pair lean away from it as it passes, and then come back.
    fn lean_away(&mut self, game: &Game) {
        let pair = self.pair.map(|pose| {
            let satellite = (pose.x + pose.angle.cos(), pose.y + pose.angle.sin());
            [(pose.x, pose.y), satellite]
        });
        for position in Position::all() {
            let here = centre(position);
            let push = |(x, y): (f32, f32)| {
                let (dx, dy) = (here.0 - x, here.1 - y);
                let near = (1.0 - dx.hypot(dy) / PASSING_REACH).max(0.0);
                -PASSING_LEAN * near * dx.clamp(-1.0, 1.0)
            };
            let resting = matches!(game.board().cell(position), Cell::Blossom(_));
            let target = pair.filter(|_| resting).map_or(0.0, |flowers| flowers.map(push).iter().sum());
            let lean = &mut self.leans[index(position)];
            *lean += (target - *lean) * PASSING_PACE;
        }
    }

    /// The blossom in `position` lands: it bounces, and the knock passes down to the blossoms below,
    /// later and weaker, without overriding a stronger bounce already in progress.
    fn land(&mut self, board: &Board, position: Position) {
        self.bounces[index(position)] = Bounce { ticks: 0, amplitude: LANDING };
        self.landed[index(position)] = self.ticks;
        let mut below = position;
        let mut amplitude = LANDING;
        for rows in 1..=RIPPLE_ROWS {
            match below.offset(0, -1) {
                Some(next) if matches!(board.cell(next), Cell::Blossom(_)) => below = next,
                _ => return,
            }
            amplitude /= 2.0;
            let bounce = &mut self.bounces[index(below)];
            if bounce.amplitude < amplitude {
                *bounce = Bounce { ticks: -RIPPLE_DELAY_TICKS * rows, amplitude };
            }
        }
    }

    /// Each stem remembers for how many ticks it has been there, so it grows when it appears.
    fn grow_stems(&mut self, game: &Game) {
        let mut present = [false; 2 * CELLS];
        each_stem(game.board(), game.phase(), |position, upward| present[stem(position, upward)] = true);
        for (age, here) in self.stems.iter_mut().zip(present) {
            *age = if here { age.saturating_add(1) } else { 0 };
        }
    }

    /// Every so often a shine crosses a resting, visible blossom, picked at random.
    fn pass_shine(&mut self, game: &Game) {
        self.shine = self
            .shine
            .map(|shine| Shine { ticks: shine.ticks + 1, ..shine })
            .filter(|shine| shine.ticks < SHINE_TICKS);
        if !self.ticks.is_multiple_of(SHINE_EVERY_TICKS) {
            return;
        }
        let (board, phase) = (game.board(), game.phase());
        let resting = || {
            Position::all().filter(move |position| {
                position.row.is_visible()
                    && matches!(board.cell(*position), Cell::Blossom(_))
                    && !board.is_floating(*position)
                    && !is_blowing(phase, *position)
            })
        };
        let count = resting().count();
        if count > 0 {
            let pick = usize::try_from(scatter(self.ticks / SHINE_EVERY_TICKS)).unwrap_or(0) % count;
            self.shine = resting().nth(pick).map(|position| Shine { cell: index(position), ticks: 0 });
        }
    }

    /// When a gust ends, the blossoms and the frost it carried away keep peeling outside the
    /// field, each from where its own burst has got to and at the same pace.
    fn blow_away(&mut self, before: &Board, phase: Phase, game: &Game) {
        let timing = game.rules().timing;
        let (blown, ticks): (&dyn Fn(Position) -> bool, u16) = match (phase, game.phase()) {
            (Phase::Clearing(mask), Phase::Settling) => {
                (&move |position| mask.contains(position), timing.clear_ticks)
            }
            (Phase::Sweeping, Phase::Spawning) => (&|_| true, timing.sweep_ticks),
            _ => return,
        };
        let burst = f32::from(self.cascade.pace().burst.max(1));
        for position in Position::all().filter(|position| position.row.is_visible() && blown(*position)) {
            let image = match before.cell(position) {
                Cell::Empty => continue,
                Cell::Blossom(blossom) => Image::Blossom(blossom),
                Cell::Frost => Image::Frost,
                Cell::Rare => Image::Rare,
            };
            let start = f32::from(self.cascade.burst(position).start);
            let peel = (Bloom::DETACHED * (f32::from(ticks) - start) / burst).clamp(0.0, 1.0);
            if peel < 1.0 {
                let life = (1.0 - peel) * burst / Bloom::DETACHED;
                self.particles.blow(image, position, centre(position), (1.0 + CHARGE_GROWTH, peel), life);
            }
        }
    }

    /// A gust begins: the cascade says when each of its cells lights up and bursts. A clear
    /// starts from the cell that completed the group, the sweep from the top left.
    fn start_gust(&mut self, phase: Phase, game: &Game) {
        let timing = game.rules().timing;
        self.cascade = match (phase, game.phase()) {
            (Phase::Clearing(_), _) | (Phase::Sweeping, Phase::Sweeping) => return,
            (_, Phase::Clearing(mask)) => {
                let cells = Position::all().filter(|position| mask.contains(*position));
                Cascade::clear(cells, self.origin(&mask), timing.clear_ticks)
            }
            (_, Phase::Sweeping) => Cascade::sweep(timing.sweep_ticks, timing.clear_ticks),
            _ => return,
        };
    }

    /// The cell of `mask` where a blossom landed last; between cells where blossoms landed together,
    /// or never, the lowest on the left.
    fn origin(&self, mask: &CellMask) -> Position {
        let mut origin = None;
        for position in Position::all().filter(|position| mask.contains(*position)) {
            let later = |origin: Position| self.landed[index(position)] > self.landed[index(origin)];
            if origin.is_none_or(later) {
                origin = Some(position);
            }
        }
        origin.unwrap_or(BOTTOM_LEFT)
    }

    /// Frost that bursts lets go of a sparkle and a few scales of ice, a rare blossom of golden
    /// petals, which the wind carries away.
    fn burst_frost(&mut self, game: &Game) {
        if !matches!(game.phase(), Phase::Clearing(_) | Phase::Sweeping) {
            return;
        }
        let now = game.progress().elapsed;
        for position in Position::all().filter(|position| position.row.is_visible()) {
            let cell = game.board().cell(position);
            if matches!(cell, Cell::Frost | Cell::Rare)
                && is_blowing(game.phase(), position)
                && self.cascade.burst(position).start == now
            {
                let (x, y) = centre(position);
                self.particles.burst(cell, x + WIND_DRIFT, y);
            }
        }
    }

    /// A rare blossom is born in a sparkle and opens from a bud, also while it falls.
    fn open_rare(&mut self, before: &Board, game: &Game, events: &[Event]) {
        let rare = |board: &Board, position: Position| board.cell(position) == Cell::Rare;
        if events.contains(&Event::RareBorn) {
            // The gust ends and leaves it where there was something else.
            self.newborn = Position::all()
                .find(|position| rare(game.board(), *position) && !rare(before, *position))
                .map(|position| (position, 0));
            self.newborn.into_iter().for_each(|(position, _)| {
                let (x, y) = centre(position);
                self.particles.burst(Cell::Rare, x, y);
            });
            return;
        }
        self.newborn =
            self.newborn.filter(|(_, ticks)| f32::from(*ticks) < BIRTH_TICKS).map(|(cell, ticks)| {
                let below = cell.offset(0, -1).filter(|_| !rare(game.board(), cell));
                (below.unwrap_or(cell), ticks + 1)
            });
    }

    /// A rare blossom breathes like the others, and its light with it.
    fn rare(&self, position: Position, (x, y): (f32, f32), time: f32, alpha: f32) -> Sprite {
        let born = self.newborn.filter(|(cell, _)| *cell == position);
        let opened = born.map_or(1.0, |(_, ticks)| ((f32::from(ticks) + alpha) / BIRTH_TICKS).min(1.0));
        let glow = 0.5 + 0.5 * (TAU * RARE_LIGHT_HZ * time + x + y).sin();
        Sprite {
            rotation: sway(time, position),
            light: between(RARE_LIGHT, glow),
            bloom: Bloom { open: ease_out(opened), flutter: Some(flutter(time, position)), ..Bloom::OPEN },
            ..Sprite::new(Image::Rare, x, y)
        }
        .scaled(breath(time, position) * between((BUD_SCALE, 1.0), back_out(opened)))
    }

    /// The stems between equal neighbouring blossoms grow from the centre when the two touch.
    fn stem_sprites(&self, game: &Game, alpha: f32, sprites: &mut Vec<Sprite>) {
        each_stem(game.board(), game.phase(), |position, upward| {
            let (x, y) = centre(position);
            let age = f32::from(self.stems[stem(position, upward)].saturating_sub(1)) + alpha;
            let (x, y, rotation) = if upward { (x, y + 0.5, FRAC_PI_2) } else { (x + 0.5, y, 0.0) };
            let sprite = Sprite::new(Image::Bridge, x, y);
            sprites.push(Sprite { rotation, scale_x: back_out(age / STEM_TICKS), ..sprite });
        });
    }

    fn cell_sprite(&self, game: &Game, position: Position, time: f32, alpha: f32) -> Option<Sprite> {
        let (board, phase) = (game.board(), game.phase());
        let (x, _) = centre(position);
        let y = self.fall.centre_y(game, position, alpha);
        let sprite = match board.cell(position) {
            Cell::Empty => return None,
            // Frost stays still until the wind peels it.
            Cell::Frost => Sprite::new(Image::Frost, x, y),
            Cell::Rare => self.rare(position, (x, y), time, alpha),
            Cell::Blossom(blossom) => self.resting(blossom, position, (x, y), time, alpha),
        };
        if is_blowing(phase, position) {
            let ticks = f32::from(game.progress().elapsed) + alpha;
            let burst = self.cascade.burst(position);
            let sprite = blown(sprite, ticks, (burst, self.cascade.pace()), game.chain());
            // In the hidden row the petals do not fly: they would show above the field.
            let visible = position.row.is_visible();
            return Some(if visible { sprite } else { Sprite { bloom: Bloom::OPEN, ..sprite } });
        }
        Some(sprite)
    }

    /// A resting blossom centred at (x, y): it breathes, sways, flutters, bounces when it lands and
    /// every so often a shine crosses it.
    fn resting(
        &self,
        blossom: Variety,
        position: Position,
        (x, y): (f32, f32),
        time: f32,
        alpha: f32,
    ) -> Sprite {
        let size = breath(time, position);
        let squash = self.bounces[index(position)].squash(alpha);
        let (scale_x, scale_y) = (size * (1.0 + SQUASH_WIDENING * squash), size * (1.0 - squash));
        let shine = self.shine.filter(|shine| shine.cell == index(position));
        let bloom = Bloom {
            open: cup(squash),
            flutter: Some(flutter(time, position)),
            shine: shine.map(|shine| (f32::from(shine.ticks) + alpha) / f32::from(SHINE_TICKS)),
            ..Bloom::OPEN
        };
        let sprite = Sprite::new(Image::Blossom(blossom), x, y - size * squash * HALF_HEIGHT);
        Sprite {
            scale_x,
            scale_y,
            rotation: sway(time, position) + self.leans[index(position)],
            bloom,
            ..sprite
        }
    }

    fn pair_sprites(
        &self,
        game: &Game,
        pair: Pair,
        step: f32,
        time: f32,
        alpha: f32,
        sprites: &mut Vec<Sprite>,
    ) {
        let target = pose(game.board(), pair, step);
        let (x, y) = (target.x + self.shift.value, target.y + self.drop);
        let turn = target.angle + self.turn.value;
        let age = f32::from(self.pair_ticks.saturating_sub(1)) + alpha;
        let turning = 1.0 + TURN_GROWTH * (self.turn.value.abs() / FRAC_PI_2).min(1.0);
        let size = between((BUD_SCALE, 1.0), back_out(age / BIRTH_TICKS)) * turning;
        let flash = BIRTH_FLASH * (1.0 - age / BIRTH_TICKS).max(0.0);
        let open = ease_out(age / OPEN_TICKS);
        let glow = between(ACTIVE_LIGHT, 0.5 + 0.5 * (TAU * ACTIVE_LIGHT_HZ * time).sin());
        let lean = (-self.shift.velocity * LEAN).clamp(-MAX_LEAN, MAX_LEAN);
        let dropping = is_dropping(game, pair);
        let (stretch_x, stretch_y) = if dropping { DROP_STRETCH } else { (1.0, 1.0) };
        let kinds = pair.kinds();
        let flowers =
            [(kinds.satellite, x + turn.cos(), y + turn.sin(), SATELLITE_PHASE), (kinds.pivot, x, y, 0.0)];
        let look = |blossom, x, y, phase: f32| Sprite {
            scale_x: size * stretch_x,
            scale_y: size * stretch_y,
            rotation: lean + FALL_SWING * (TAU * FALL_SWING_HZ * time + phase).sin(),
            opacity: (age / FADE_IN_TICKS).min(1.0),
            light: glow + flash,
            bloom: Bloom { open, flutter: Some(time + phase), ..Bloom::OPEN },
            ..Sprite::new(Image::Blossom(blossom), x, y)
        };
        if dropping {
            for (copy, opacity) in TRAIL.iter().enumerate().rev() {
                let above = TRAIL_GAP * f32::from(u8::try_from(copy + 1).unwrap_or(1));
                for (blossom, x, y, phase) in flowers {
                    let sprite = look(blossom, x, y + above, phase);
                    sprites.push(Sprite { opacity: sprite.opacity * opacity, light: 0.0, ..sprite });
                }
            }
        }
        sprites.extend(flowers.map(|(blossom, x, y, phase)| look(blossom, x, y, phase)));
    }
}

/// The resting blossom `sprite` that the wind carries away, `ticks` after the gust began: when the
/// wind reaches it, it charges with light and swells; at its turn in the cascade the petals come
/// off one after the other, while the light fades. Each link of the chain lights the charge more.
/// Breath, sway and flutter go on.
fn blown(sprite: Sprite, ticks: f32, (burst, pace): (Burst, GustPace), chain: u8) -> Sprite {
    let lit = ticks - f32::from(burst.light);
    if lit < 0.0 {
        // The wind of the sweep has not reached it yet.
        return sprite;
    }
    let glow = CHARGE_LIGHT * (1.0 + CHAIN_LIGHT * f32::from(chain.saturating_sub(1)));
    let charge = if pace.charge == 0 { 1.0 } else { (lit / f32::from(pace.charge)).min(1.0) };
    let flight = (ticks - f32::from(burst.start)) / f32::from(pace.burst.max(1));
    let (growth, light, peel) = if flight < 0.0 {
        (CHARGE_GROWTH * back_out(charge), glow * smoothstep(charge), 0.0)
    } else {
        (CHARGE_GROWTH, glow * (1.0 - flight / CHARGE_FADE).max(0.0), (Bloom::DETACHED * flight).min(1.0))
    };
    Sprite {
        scale_x: sprite.scale_x * (1.0 + growth),
        scale_y: sprite.scale_y * (1.0 + growth),
        light: light.min(1.0),
        bloom: Bloom { peel, shine: None, ..sprite.bloom },
        ..sprite
    }
}

/// The wind is carrying the cell away.
fn is_blowing(phase: Phase, position: Position) -> bool {
    match phase {
        Phase::Clearing(mask) => mask.contains(position),
        Phase::Sweeping => true,
        _ => false,
    }
}

/// The pair drops fast: the player is holding down and there is room below.
fn is_dropping(game: &Game, pair: Pair) -> bool {
    let falling = can_fall(game.board(), pair.pivot(), pair.satellite())
        && can_fall(game.board(), pair.satellite(), pair.pivot());
    falling && game.progress().total == game.rules().timing.soft_drop_ticks_per_row
}

/// Where the pair is seen at this progress of its descent by one row.
fn pose(board: &Board, pair: Pair, step: f32) -> PairPose {
    let (x, y) = centre(pair.pivot());
    let falling =
        can_fall(board, pair.pivot(), pair.satellite()) && can_fall(board, pair.satellite(), pair.pivot());
    PairPose { x, y: if falling { y - step } else { y }, angle: angle(pair.orientation()) }
}

fn can_fall(board: &Board, position: Position, partner: Position) -> bool {
    position.offset(0, -1).is_some_and(|below| below == partner || board.is_free(below))
}

/// Calls `found` for each stem between equal neighbouring blossoms that are still and visible: to
/// the right or upwards. During the end-of-season gust there are none.
fn each_stem(board: &Board, phase: Phase, mut found: impl FnMut(Position, bool)) {
    if phase == Phase::Sweeping {
        return;
    }
    let still = |position: Position| {
        let blown = matches!(phase, Phase::Clearing(mask) if mask.contains(position));
        position.row.is_visible() && !is_falling(board, position) && !blown
    };
    for position in Position::all().filter(|position| still(*position)) {
        let Cell::Blossom(blossom) = board.cell(position) else { continue };
        for (columns, rows, upward) in [(1, 0, false), (0, 1, true)] {
            if let Some(next) = position.offset(columns, rows)
                && still(next)
                && board.cell(next) == Cell::Blossom(blossom)
            {
                found(position, upward);
            }
        }
    }
}

/// The silhouettes of where the pair will land: they breathe gently.
fn ghosts(board: &Board, pair: Pair, time: f32, sprites: &mut Vec<Sprite>) {
    let opacity = between(GHOST_BREATH, 0.5 + 0.5 * (TAU * GHOST_BREATH_HZ * time).sin());
    for landing in pair.landing(board) {
        if landing.position.row.is_visible() {
            let (x, y) = centre(landing.position);
            sprites.push(Sprite { opacity, ..Sprite::new(Image::Ghost(landing.blossom), x, y) });
        }
    }
}

fn centre(position: Position) -> (f32, f32) {
    (f32::from(position.column.index()) + 0.5, f32::from(position.row.index()) + 0.5)
}

fn index(position: Position) -> usize {
    usize::from(position.row.index()) * usize::from(COLUMNS) + usize::from(position.column.index())
}

fn stem(position: Position, upward: bool) -> usize {
    2 * index(position) + usize::from(upward)
}

#[cfg(test)]
mod tests;
