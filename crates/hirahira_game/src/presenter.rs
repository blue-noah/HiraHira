//! Traduce lo stato della partita in una scena, tenendo la memoria che serve alle animazioni:
//! nascita e movimenti a molla della coppia, atterraggi con l'onda, steli che crescono, riflessi,
//! carica del vento, fiori sfogliati, petali, cambio di stagione, ricaduta con gravità
//! (ADR 0010, 0018).

mod fall;

use core::f32::consts::{FRAC_PI_2, TAU};

use hirahira_core::{Board, COLUMNS, Cell, Event, Game, Pair, Phase, Position, ROWS, Variety};
use hirahira_garden::Season;

use crate::motion::{
    Spring, angle, back_out, between, breath, cup, ease_out, flutter, impulse, scatter, settle_towards_zero,
    shortest_turn, smoothstep, sway,
};
use crate::particles::Particles;
use crate::scene::{Background, Bloom, Image, Scene, Sprite};
use fall::{Fall, is_falling};
use wave::Wave;

mod wave;

const CELLS: usize = COLUMNS as usize * ROWS as usize;
const TICKS_PER_SECOND: f32 = 60.0;
/// Quanto dura il passaggio da una stagione all'altra.
const SEASON_FADE_TICKS: u16 = 120;
/// Quanto il vento sposta a destra la brina che porta via.
const WIND_DRIFT: f32 = 0.35;

/// La coppia nasce da un bocciolo: quanto è grande all'inizio e in quanti tick si apre.
const BUD_SCALE: f32 = 0.55;
const BIRTH_TICKS: f32 = 27.0;
/// In quanti tick i petali della coppia si aprono dal bocciolo: come nella proposta approvata, un
/// poco più della crescita, e quasi tutta l'apertura nei primi tick.
const OPEN_TICKS: f32 = 36.0;
/// In quanti tick la coppia appena nata diventa opaca.
const FADE_IN_TICKS: f32 = 12.0;
/// Il lampo di luce della nascita, che si spegne mentre la coppia si apre.
const BIRTH_FLASH: f32 = 0.3;
/// La coppia in gioco ha una luce che respira tra questi due valori.
const ACTIVE_LIGHT: (f32, f32) = (0.07, 0.13);
const ACTIVE_LIGHT_HZ: f32 = 1.1;
/// In discesa ogni fiore dondola come una foglia, in controfase con l'altro.
const FALL_SWING: f32 = 0.11;
const FALL_SWING_HZ: f32 = 0.8;
const SATELLITE_PHASE: f32 = 1.9;
/// La coppia si inclina verso dove si sposta: radianti per ogni cella al secondo, e il massimo.
const LEAN: f32 = 0.04;
const MAX_LEAN: f32 = 0.35;
/// Quanto cresce la coppia mentre ruota di un quarto di giro.
const TURN_GROWTH: f32 = 0.06;
/// Nella discesa veloce i fiori si stirano e lasciano una scia di copie sempre più trasparenti.
const DROP_STRETCH: (f32, f32) = (0.93, 1.12);
const TRAIL: [f32; 3] = [0.35, 0.2, 0.1];
const TRAIL_GAP: f32 = 0.35;
/// La sagoma di atterraggio respira tra queste opacità, rispetto alla sua opacità piena.
const GHOST_BREATH: (f32, f32) = (0.67, 1.0);
const GHOST_BREATH_HZ: f32 = 0.9;

/// Un fiore che atterra si schiaccia e rimbalza; il colpo scende ai fiori sotto, più debole.
const LANDING: f32 = 0.2;
const BOUNCE_TICKS: i16 = 36;
const RIPPLE_DELAY_TICKS: i16 = 4;
const RIPPLE_ROWS: i16 = 2;
/// Quanto si allarga un fiore per ogni parte di altezza che perde.
const SQUASH_WIDENING: f32 = 0.7;
/// Metà dell'altezza di un fiore, in celle: chi si schiaccia tiene ferma la base.
const HALF_HEIGHT: f32 = 0.35;
/// In quanti tick cresce lo stelo tra due fiori uguali vicini.
const STEM_TICKS: f32 = 21.0;

/// La parte della raffica in cui i fiori si caricano di luce prima di volare via: 10 tick su 36.
const CHARGE: f32 = 10.0 / 36.0;
const CHARGE_LIGHT: f32 = 0.42;
const CHARGE_GROWTH: f32 = 0.12;
/// Ogni tanto un riflesso di luce attraversa un fiore fermo scelto a caso: ogni quanti tick, e in
/// quanti tick lo attraversa.
const SHINE_EVERY_TICKS: u32 = 150;
const SHINE_TICKS: u16 = 54;
/// Ogni anello della catena dopo il primo accende la carica di un quarto in più.
const CHAIN_LIGHT: f32 = 0.25;
/// La luce si spegne mentre il fiore vola via: è spenta a questa parte della raffica.
const CHARGE_FADE: f32 = 0.4;

/// Dove si vede la coppia: il centro del fiore fisso e l'angolo dell'altro.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PairPose {
    x: f32,
    y: f32,
    angle: f32,
}

/// Il rimbalzo di un fiore: i tick dall'urto, negativi se il colpo deve ancora arrivare.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Bounce {
    ticks: i16,
    amplitude: f32,
}

impl Bounce {
    fn tick(self) -> Self {
        if self.ticks >= BOUNCE_TICKS { Self::default() } else { Self { ticks: self.ticks + 1, ..self } }
    }

    /// Quanto è schiacciato il fiore, a `alpha` del tempo verso il prossimo tick.
    fn squash(self, alpha: f32) -> f32 {
        impulse((f32::from(self.ticks) + alpha) / TICKS_PER_SECOND, self.amplitude)
    }
}

/// Il riflesso in corso: la cella del fiore che attraversa e da quanti tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shine {
    cell: usize,
    ticks: u16,
}

/// La memoria delle animazioni, aggiornata a ogni tick.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Presenter {
    ticks: u32,
    /// Dove stava la coppia alla fine dell'ultimo tick, senza gli scostamenti.
    pair: Option<PairPose>,
    /// Da quanti tick è in gioco la coppia: 1 nel tick in cui nasce.
    pair_ticks: u16,
    shift: Spring,
    turn: Spring,
    drop: f32,
    bounces: [Bounce; CELLS],
    /// Da quanti tick c'è lo stelo verso destra (indici pari) o verso l'alto (dispari) di ogni cella.
    stems: [u16; 2 * CELLS],
    shine: Option<Shine>,
    particles: Particles,
    /// La stagione con cui è cominciata la partita: quella vera dell'arena, il giorno in cui si
    /// gioca.
    start: Season,
    season: Season,
    previous_season: Season,
    season_ticks: u16,
    wave: Wave,
    fall: Fall,
}

impl Presenter {
    /// La memoria di una partita che, nell'arena di `start`, è cominciata nella stagione `start`.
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
        }
    }

    /// Registra un tick: `before` e `phase` sono il campo e la fase prima del tick.
    pub(crate) fn observe(&mut self, before: &Board, phase: Phase, game: &Game, events: &[Event]) {
        self.ticks = self.ticks.wrapping_add(1);
        self.season_ticks = self.season_ticks.saturating_add(1).min(SEASON_FADE_TICKS);
        self.wave.tick();
        self.particles.tick();
        self.follow_pair(game);
        self.track_bounces(before, phase, game, events);
        self.grow_stems(game);
        self.pass_shine(game);
        self.blow_away(before, phase, game);
        self.fall.observe(before, phase, game, events);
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

    /// La stagione che si vede.
    pub(crate) const fn season(&self) -> Season {
        self.season
    }

    /// La scena a `alpha` (da 0 a 1) del tempo tra questo tick e il prossimo.
    /// `rest` sono i secondi passati in pausa, che fanno continuare piano respiro e ondeggiamento.
    pub(crate) fn scene(&self, game: &Game, alpha: f32, rest: f32) -> Scene {
        let progress = game.progress();
        let step = ((f32::from(progress.elapsed) + alpha) / f32::from(progress.total)).clamp(0.0, 1.0);
        let time =
            (f32::from(u16::try_from(self.ticks % 3600).unwrap_or(0)) + alpha) / TICKS_PER_SECOND + rest;
        let mut sprites = Vec::new();
        self.stem_sprites(game, alpha, &mut sprites);
        if let Phase::Playing(pair) = game.phase() {
            ghosts(game.board(), pair, time, &mut sprites);
        }
        for position in Position::all() {
            if let Some(sprite) = self.cell_sprite(game, position, step, time, alpha) {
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
            preview: [next[0], next[1]],
            preview_morph: self.wave.preview(alpha),
            score: game.score(),
            chain: game.chain(),
            grey: 0.0,
        }
    }

    /// Spostamenti e rotazioni della coppia non scattano: il disegno la raggiunge con una molla.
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

    /// Un fiore rimbalza quando atterra: dalla coppia o dopo una caduta.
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

    /// Il fiore in `position` atterra: rimbalza, e il colpo scende ai fiori sotto, in ritardo e
    /// più debole, senza coprire un rimbalzo più forte già in corso.
    fn land(&mut self, board: &Board, position: Position) {
        self.bounces[index(position)] = Bounce { ticks: 0, amplitude: LANDING };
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

    /// Ogni stelo ricorda da quanti tick c'è, per crescere quando nasce.
    fn grow_stems(&mut self, game: &Game) {
        let mut present = [false; 2 * CELLS];
        each_stem(game.board(), game.phase(), |position, upward| present[stem(position, upward)] = true);
        for (age, here) in self.stems.iter_mut().zip(present) {
            *age = if here { age.saturating_add(1) } else { 0 };
        }
    }

    /// Ogni tanto un riflesso attraversa un fiore fermo e visibile, scelto a caso.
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

    /// Quando una raffica finisce, i fiori e la brina che ha portato via continuano a sfogliarsi
    /// fuori dal campo, allo stesso ritmo; la brina lascia anche stelline e gocce.
    fn blow_away(&mut self, before: &Board, phase: Phase, game: &Game) {
        let timing = game.rules().timing;
        let (blown, ticks): (&dyn Fn(Position) -> bool, u16) = match (phase, game.phase()) {
            (Phase::Clearing(mask), Phase::Settling) => {
                (&move |position| mask.contains(position), timing.clear_ticks)
            }
            (Phase::Sweeping, Phase::Spawning) => (&|_| true, timing.sweep_ticks),
            _ => return,
        };
        // La raffica stacca i petali fino a `Bloom::DETACHED`: il volo finisce la sfoglia.
        let gust = f32::from(ticks) * (1.0 - CHARGE);
        let life = gust * (1.0 - Bloom::DETACHED) / Bloom::DETACHED;
        for position in Position::all().filter(|position| position.row.is_visible() && blown(*position)) {
            let (x, y) = centre(position);
            let image = match before.cell(position) {
                Cell::Empty => continue,
                Cell::Blossom(blossom) => Image::Blossom(blossom),
                Cell::Frost => {
                    self.particles.burst(Cell::Frost, x + WIND_DRIFT, y);
                    Image::Frost
                }
            };
            self.particles.blow(image, position, (x, y), 1.0 + CHARGE_GROWTH, life);
        }
    }

    /// Gli steli tra fiori uguali vicini crescono dal centro quando i due si toccano.
    fn stem_sprites(&self, game: &Game, alpha: f32, sprites: &mut Vec<Sprite>) {
        each_stem(game.board(), game.phase(), |position, upward| {
            let (x, y) = centre(position);
            let age = f32::from(self.stems[stem(position, upward)].saturating_sub(1)) + alpha;
            let (x, y, rotation) = if upward { (x, y + 0.5, FRAC_PI_2) } else { (x + 0.5, y, 0.0) };
            let sprite = Sprite::new(Image::Bridge, x, y);
            sprites.push(Sprite { rotation, scale_x: back_out(age / STEM_TICKS), ..sprite });
        });
    }

    fn cell_sprite(
        &self,
        game: &Game,
        position: Position,
        step: f32,
        time: f32,
        alpha: f32,
    ) -> Option<Sprite> {
        let (board, phase) = (game.board(), game.phase());
        let (x, _) = centre(position);
        let y = self.fall.centre_y(game, position, alpha);
        let sprite = match board.cell(position) {
            Cell::Empty => return None,
            // La brina sta ferma finché il vento non la sfoglia.
            Cell::Frost => Sprite::new(Image::Frost, x, y),
            Cell::Blossom(blossom) => self.resting(blossom, position, (x, y), time, alpha),
        };
        if is_blowing(phase, position) {
            let sprite = blown(sprite, step, game.chain());
            // Nella riga nascosta i petali non volano: si vedrebbero sopra il campo.
            let visible = position.row.is_visible();
            return Some(if visible { sprite } else { Sprite { bloom: Bloom::OPEN, ..sprite } });
        }
        Some(sprite)
    }

    /// Un fiore posato con centro in (x, y): respira, ondeggia, freme, rimbalza quando atterra e ogni
    /// tanto lo attraversa un riflesso.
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
        Sprite { scale_x, scale_y, rotation: sway(time, position), bloom, ..sprite }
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

/// Il fiore fermo `sprite` che il vento porta via: prima si carica di luce e si gonfia, poi i
/// petali si staccano uno dopo l'altro, mentre la luce si spegne. Ogni anello della catena accende
/// la carica di più. Respiro, ondeggiamento e fremito continuano.
fn blown(sprite: Sprite, step: f32, chain: u8) -> Sprite {
    let glow = CHARGE_LIGHT * (1.0 + CHAIN_LIGHT * f32::from(chain.saturating_sub(1)));
    let charge = step / CHARGE;
    let gust = ((step - CHARGE) / (1.0 - CHARGE)).max(0.0);
    let (growth, light) = if charge < 1.0 {
        (CHARGE_GROWTH * back_out(charge), glow * smoothstep(charge))
    } else {
        (CHARGE_GROWTH, glow * (1.0 - gust / CHARGE_FADE).max(0.0))
    };
    Sprite {
        scale_x: sprite.scale_x * (1.0 + growth),
        scale_y: sprite.scale_y * (1.0 + growth),
        light: light.min(1.0),
        bloom: Bloom { peel: Bloom::DETACHED * gust, shine: None, ..sprite.bloom },
        ..sprite
    }
}

/// Il vento sta portando via la cella.
fn is_blowing(phase: Phase, position: Position) -> bool {
    match phase {
        Phase::Clearing(mask) => mask.contains(position),
        Phase::Sweeping => true,
        _ => false,
    }
}

/// La coppia scende veloce: il giocatore tiene premuto e c'è spazio sotto.
fn is_dropping(game: &Game, pair: Pair) -> bool {
    let falling = can_fall(game.board(), pair.pivot(), pair.satellite())
        && can_fall(game.board(), pair.satellite(), pair.pivot());
    falling && game.progress().total == game.rules().timing.soft_drop_ticks_per_row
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

/// Chiama `found` per ogni stelo tra fiori uguali vicini, fermi e visibili: verso destra o verso
/// l'alto. Durante la raffica di fine stagione non ce ne sono.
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

/// Le sagome di dove atterrerà la coppia: respirano piano.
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
