//! Traduce lo stato della partita in una scena, tenendo la memoria che serve alle animazioni:
//! spostamenti morbidi della coppia, rimbalzi all'atterraggio, petali, cambio di stagione.

use core::f32::consts::FRAC_PI_2;

use hirahira_core::{Board, COLUMNS, Cell, Event, Game, Pair, Phase, Position, ROWS, Season};

use crate::motion::{angle, frame, settle_towards_zero, shortest_turn, sway};
use crate::particles::Particles;
use crate::scene::{Background, FrostPose, Image, Pose, Scene, Sprite};

const CELLS: usize = COLUMNS as usize * ROWS as usize;
/// Quanto dura il rimbalzo di un fiore appena atterrato.
const LANDING_TICKS: u8 = 15;
/// Quanto dura il passaggio da una stagione all'altra.
const SEASON_FADE_TICKS: u16 = 120;
/// Quanto il vento sposta a destra un fiore che porta via.
const WIND_DRIFT: f32 = 0.35;
const TICKS_PER_SECOND: f32 = 60.0;

/// Dove si vede la coppia: il centro del fiore fisso e l'angolo dell'altro.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PairPose {
    x: f32,
    y: f32,
    angle: f32,
}

/// La memoria delle animazioni, aggiornata a ogni tick.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Presenter {
    ticks: u32,
    shown_pair: Option<PairPose>,
    offset: PairPose,
    landings: [u8; CELLS],
    particles: Particles,
    season: Season,
    previous_season: Season,
    season_ticks: u16,
}

impl Presenter {
    pub(crate) fn new(game: &Game) -> Self {
        Self {
            ticks: 0,
            shown_pair: None,
            offset: PairPose::default(),
            landings: [0; CELLS],
            particles: Particles::default(),
            season: game.season(),
            previous_season: game.season(),
            season_ticks: SEASON_FADE_TICKS,
        }
    }

    /// Registra un tick: `before` e `phase` sono il campo e la fase prima del tick.
    pub(crate) fn observe(&mut self, before: &Board, phase: Phase, game: &Game, events: &[Event]) {
        self.ticks = self.ticks.wrapping_add(1);
        self.season_ticks = self.season_ticks.saturating_add(1).min(SEASON_FADE_TICKS);
        self.particles.tick();
        self.follow_pair(game);
        self.track_landings(before, phase, game, events);
        self.blow_away(before, phase, game.phase());
        for event in events {
            if let Event::SeasonChanged { season } = *event {
                self.previous_season = self.season;
                self.season = season;
                self.season_ticks = 0;
            }
        }
    }

    /// La scena a `alpha` (da 0 a 1) del tempo tra questo tick e il prossimo.
    pub(crate) fn scene(&self, game: &Game, alpha: f32) -> Scene {
        let progress = game.progress();
        let step = ((f32::from(progress.elapsed) + alpha) / f32::from(progress.total)).clamp(0.0, 1.0);
        let mut sprites = Vec::new();
        let phase = game.phase();
        if phase != Phase::Sweeping {
            bridges(game.board(), phase, &mut sprites);
        }
        if let Phase::Playing(pair) = phase {
            ghosts(game.board(), pair, &mut sprites);
        }
        let time = (f32::from(u16::try_from(self.ticks % 3600).unwrap_or(0)) + alpha) / TICKS_PER_SECOND;
        for position in Position::all() {
            let cell = game.board().cell(position);
            if let Some(sprite) = self.cell_sprite(game.board(), phase, position, cell, step, time) {
                sprites.push(sprite);
            }
        }
        if let Phase::Playing(pair) = phase {
            self.pair_sprites(game.board(), pair, step, &mut sprites);
        }
        sprites.extend(self.particles.sprites());
        let next = game.next_pairs();
        Scene {
            background: Background {
                season: self.season,
                previous: self.previous_season,
                mix: f32::from(self.season_ticks) / f32::from(SEASON_FADE_TICKS),
            },
            sprites,
            preview: [next[0], next[1]],
            score: game.score(),
            chain: game.chain(),
        }
    }

    /// Spostamenti e rotazioni della coppia non scattano: il disegno la raggiunge in qualche tick.
    fn follow_pair(&mut self, game: &Game) {
        let Phase::Playing(pair) = game.phase() else {
            self.shown_pair = None;
            self.offset = PairPose::default();
            return;
        };
        let progress = game.progress();
        let start = pose(game.board(), pair, f32::from(progress.elapsed) / f32::from(progress.total));
        if let Some(shown) = self.shown_pair {
            self.offset = PairPose {
                x: settle_towards_zero(shown.x - start.x),
                y: settle_towards_zero(shown.y - start.y),
                angle: settle_towards_zero(shortest_turn(start.angle, shown.angle)),
            };
        }
        let end = pose(game.board(), pair, f32::from(progress.elapsed + 1) / f32::from(progress.total));
        self.shown_pair = Some(PairPose {
            x: end.x + self.offset.x,
            y: end.y + self.offset.y,
            angle: end.angle + self.offset.angle,
        });
    }

    /// Un fiore rimbalza quando atterra: dalla coppia o dopo una caduta.
    fn track_landings(&mut self, before: &Board, phase: Phase, game: &Game, events: &[Event]) {
        let board = game.board();
        for position in Position::all() {
            let landing = &mut self.landings[index(position)];
            *landing = if board.cell(position).is_empty() { 0 } else { landing.saturating_sub(1) };
        }
        if let Phase::Playing(pair) = phase
            && events.contains(&Event::PairLocked)
        {
            for position in [pair.pivot(), pair.satellite()] {
                if !board.is_floating(position) {
                    self.landings[index(position)] = LANDING_TICKS;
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
                self.landings[index(below)] = LANDING_TICKS;
            }
        }
    }

    /// Quando una raffica finisce, i fiori che ha portato via diventano petali.
    fn blow_away(&mut self, before: &Board, phase: Phase, now: Phase) {
        let blown: &dyn Fn(Position) -> bool = match (phase, now) {
            (Phase::Clearing(mask), Phase::Settling) => &move |position| mask.contains(position),
            (Phase::Sweeping, Phase::Spawning) => &|_| true,
            _ => return,
        };
        for position in Position::all().filter(|position| position.row.is_visible() && blown(*position)) {
            let (x, y) = centre(position);
            self.particles.burst(before.cell(position), x + WIND_DRIFT, y);
        }
    }

    fn cell_sprite(
        &self,
        board: &Board,
        phase: Phase,
        position: Position,
        cell: Cell,
        step: f32,
        time: f32,
    ) -> Option<Sprite> {
        let (mut x, mut y) = centre(position);
        let floating = board.is_floating(position);
        if floating && phase == Phase::Settling {
            y -= step;
        }
        let blowing = match phase {
            Phase::Clearing(mask) => mask.contains(position),
            Phase::Sweeping => true,
            _ => false,
        };
        let mut rotation = 0.0;
        let image = match cell {
            Cell::Empty => return None,
            Cell::Frost if blowing => Image::Frost(FrostPose::Melting(frame(step, 3))),
            Cell::Frost => Image::Frost(FrostPose::Idle),
            Cell::Blossom(blossom) if blowing => {
                x += WIND_DRIFT * step;
                Image::Blossom(blossom, Pose::Wind(frame(step, 5)))
            }
            Cell::Blossom(blossom) if !floating && self.landings[index(position)] > 0 => {
                let done = 1.0 - f32::from(self.landings[index(position)]) / f32::from(LANDING_TICKS);
                Image::Blossom(blossom, Pose::Landing(frame(done, 3)))
            }
            Cell::Blossom(blossom) => {
                rotation = sway(time, position);
                Image::Blossom(blossom, Pose::Idle)
            }
        };
        Some(Sprite { image, x, y, scale: 1.0, rotation, opacity: 1.0 })
    }

    fn pair_sprites(&self, board: &Board, pair: Pair, step: f32, sprites: &mut Vec<Sprite>) {
        let target = pose(board, pair, step);
        let x = target.x + self.offset.x;
        let y = target.y + self.offset.y;
        let turn = target.angle + self.offset.angle;
        let kinds = pair.kinds();
        let blossom = |blossom, x, y| Sprite {
            image: Image::Blossom(blossom, Pose::Idle),
            x,
            y,
            scale: 1.0,
            rotation: 0.0,
            opacity: 1.0,
        };
        sprites.push(blossom(kinds.satellite, x + turn.cos(), y + turn.sin()));
        sprites.push(blossom(kinds.pivot, x, y));
    }
}

/// Dove si vede la coppia a questo avanzamento della discesa di una riga.
fn pose(board: &Board, pair: Pair, step: f32) -> PairPose {
    let (x, y) = centre(pair.pivot());
    let falling =
        can_fall(board, pair.pivot(), pair.satellite()) && can_fall(board, pair.satellite(), pair.pivot());
    PairPose { x, y: if falling { y - step } else { y }, angle: angle(pair.orientation()) }
}

fn can_fall(board: &Board, position: Position, partner: Position) -> bool {
    position.offset(0, -1).is_some_and(|below| below == partner || board.is_free(below))
}

/// Gli steli tra fiori uguali vicini, fermi e visibili.
fn bridges(board: &Board, phase: Phase, sprites: &mut Vec<Sprite>) {
    let still = |position: Position| {
        let blown = matches!(phase, Phase::Clearing(mask) if mask.contains(position));
        position.row.is_visible() && !board.is_floating(position) && !blown
    };
    for position in Position::all().filter(|position| still(*position)) {
        let Cell::Blossom(blossom) = board.cell(position) else { continue };
        let (x, y) = centre(position);
        for (columns, rows, rotation) in [(1, 0, 0.0), (0, 1, FRAC_PI_2)] {
            if let Some(next) = position.offset(columns, rows)
                && still(next)
                && board.cell(next) == Cell::Blossom(blossom)
            {
                let (dx, dy) = (f32::from(columns) * 0.5, f32::from(rows) * 0.5);
                sprites.push(Sprite {
                    image: Image::Bridge,
                    x: x + dx,
                    y: y + dy,
                    scale: 1.0,
                    rotation,
                    opacity: 1.0,
                });
            }
        }
    }
}

/// Le sagome di dove atterrerà la coppia.
fn ghosts(board: &Board, pair: Pair, sprites: &mut Vec<Sprite>) {
    for landing in pair.landing(board) {
        if landing.position.row.is_visible() {
            let (x, y) = centre(landing.position);
            sprites.push(Sprite {
                image: Image::Ghost(landing.blossom),
                x,
                y,
                scale: 1.0,
                rotation: 0.0,
                opacity: 1.0,
            });
        }
    }
}

fn centre(position: Position) -> (f32, f32) {
    (f32::from(position.column.index()) + 0.5, f32::from(position.row.index()) + 0.5)
}

fn index(position: Position) -> usize {
    usize::from(position.row.index()) * usize::from(COLUMNS) + usize::from(position.column.index())
}

#[cfg(test)]
mod tests;
