//! Il movimento morbido della coppia che cade, come sul desktop (`hirahira_game`, `motion.rs` e
//! `presenter.rs`), in virgola fissa: il 68030 della macchina di riferimento non ha la FPU.
//!
//! La coppia scende con continuità tra una riga e l'altra; quando si sposta di lato, ruota o
//! cambia velocità, il disegno non scatta ma la raggiunge: una molla per lo spostamento, una per
//! la rotazione, e lo scarto in verticale che si riduce a ogni tick. Le molle hanno le stesse
//! costanti del desktop e avanzano a ogni tick del core, 60 al secondo; la posizione si legge a
//! ogni fotogramma, con la frazione di tick che il fotogramma porta in più ([`Pace`]).
//!
//! Le posizioni sono in 1/256 di pixel, gli angoli in 1/64 di [`TURN`]-esimi di giro.
//!
//! [`Pace`]: crate::controls::Pace

use hirahira_core::{Board, Game, Orientation, Pair, PairKinds, Phase, Position, VISIBLE_ROWS};

use crate::look::{CELL_HEIGHT, CELL_WIDTH, FIELD, FLOWER_INSET};

/// Un pixel, in virgola fissa.
pub const PIXEL: i32 = 256;
/// Un giro, in unità d'angolo.
pub const TURN: i32 = 1024;
/// Un'unità d'angolo, in virgola fissa.
const ANGLE: i32 = 64;

/// Il seno di un quarto di giro, in 65 passi, per 16 384.
const QUARTER_SINE: [i32; 65] = [
    0, 402, 804, 1205, 1606, 2006, 2404, 2801, 3196, 3590, 3981, 4370, 4756, 5139, 5520, 5897, 6270, 6639,
    7005, 7366, 7723, 8076, 8423, 8765, 9102, 9434, 9760, 10080, 10394, 10702, 11003, 11297, 11585, 11866,
    12140, 12406, 12665, 12916, 13160, 13395, 13623, 13842, 14053, 14256, 14449, 14635, 14811, 14978, 15137,
    15286, 15426, 15557, 15679, 15791, 15893, 15986, 16069, 16143, 16207, 16261, 16305, 16340, 16364, 16379,
    16384,
];

/// Il seno di `angle`, in unità d'angolo, per 16 384.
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
    // 256 unità per quarto, 64 passi: 4 unità per passo, interpolate.
    let step = usize::try_from(folded / 4).unwrap_or(0).min(64);
    let low = QUARTER_SINE[step];
    let high = QUARTER_SINE[(step + 1).min(64)];
    sign * (low + (high - low) * (folded % 4) / 4)
}

/// Il coseno di `angle`, per 16 384.
#[must_use]
pub fn cosine(angle: i32) -> i32 {
    sine(angle + TURN / 4)
}

/// L'angolo del fiore che ruota attorno a quello fisso, in senso antiorario da destra.
#[must_use]
pub const fn angle(orientation: Orientation) -> i32 {
    match orientation {
        Orientation::Right => 0,
        Orientation::Up => TURN / 4,
        Orientation::Left => TURN / 2,
        Orientation::Down => 3 * TURN / 4,
    }
}

/// La rotazione più breve da un angolo all'altro, tra mezzo giro indietro e mezzo avanti.
#[must_use]
pub const fn shortest_turn(from: i32, to: i32) -> i32 {
    let turn = (to - from).rem_euclid(TURN);
    if turn > TURN / 2 { turn - TURN } else { turn }
}

/// Una molla smorzata che riporta un valore a zero, superandolo di circa un decimo: le costanti
/// del desktop, 22 radianti al secondo e 0,6 dello smorzamento critico, a 60 tick al secondo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spring {
    /// Quanto manca a zero.
    pub value: i32,
    /// Quanto cambia il valore in un secondo.
    pub velocity: i32,
}

impl Spring {
    /// La molla dopo un tick. Sotto `snap`, fermo e veloce, si ferma a zero.
    #[must_use]
    pub const fn tick(self, snap: i32) -> Self {
        // velocità -= (484 × valore + 26,4 × velocità) / 60; valore += velocità / 60.
        let velocity = self.velocity - (4840 * self.value + 264 * self.velocity) / 600;
        let value = self.value + velocity / 60;
        if value.abs() < snap && velocity.abs() < snap * 10 {
            Self { value: 0, velocity: 0 }
        } else {
            Self { value, velocity }
        }
    }
}

/// Lo scarto in verticale dopo un tick: si riduce al 55 %, come sul desktop.
const fn settle(value: i32) -> i32 {
    let next = value * 141 / 256;
    if next.abs() < 4 { 0 } else { next }
}

/// Dove sta la coppia, senza le molle: l'angolo in alto a sinistra del fiore fisso, in 1/256 di
/// pixel sullo schermo, e l'angolo del fiore che gli gira attorno.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pose {
    x: i32,
    y: i32,
    angle: i32,
}

/// La memoria del movimento della coppia, aggiornata a ogni tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Follow {
    /// Dove stava la coppia alla fine dell'ultimo tick.
    last: Option<Pose>,
    shift: Spring,
    turn: Spring,
    drop: i32,
}

/// La coppia da disegnare in un fotogramma: i due fiori, con l'angolo in alto a sinistra in
/// pixel sullo schermo, e i loro posti. In orizzontale c'è anche il mezzo pixel: gli sprite AGA si
/// spostano di 35 ns, un quarto di pixel lowres; in verticale le righe sono già mezze righe del
/// semiquadro, con l'interlacciato.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PairPlace {
    /// Il posti dei due fiori.
    pub kinds: PairKinds,
    /// Il fiore fisso.
    pub pivot: (i16, i16),
    /// Il fiore che gli gira attorno.
    pub satellite: (i16, i16),
    /// Mezzo pixel in più a destra, per il perno e il satellite.
    pub halves: (bool, bool),
}

impl Follow {
    /// Niente da seguire.
    pub const NEW: Self = Self {
        last: None,
        shift: Spring { value: 0, velocity: 0 },
        turn: Spring { value: 0, velocity: 0 },
        drop: 0,
    };

    /// Registra un tick del core: spostamenti, rotazioni e salti di velocità si aggiungono alle
    /// molle, che poi avanzano.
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

    /// La coppia in questo fotogramma, `fifths` quinti di tick dopo l'ultimo tick: nulla se non
    /// c'è.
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
        // Il satellite gira su un'ellisse: una cella più in là, 48 pixel in orizzontale e 40 in
        // verticale.
        let reach = (i32::from(CELL_WIDTH) * PIXEL, i32::from(CELL_HEIGHT) * PIXEL);
        let turn = turn / ANGLE;
        let around = (x + reach.0 * cosine(turn) / 16_384, y - reach.1 * sine(turn) / 16_384);
        let (pivot, pivot_half) = pixels(x, y);
        let (satellite, satellite_half) = pixels(around.0, around.1);
        Some(PairPlace { kinds: pair.kinds(), pivot, satellite, halves: (pivot_half, satellite_half) })
    }
}

/// Un punto in 1/256 di pixel, arrotondato al pixel in verticale e al mezzo pixel in orizzontale:
/// il pixel e se c'è il mezzo in più.
fn pixels(x: i32, y: i32) -> ((i16, i16), bool) {
    let round = |value: i32, unit: i32| (value + unit / 2).div_euclid(unit);
    let halves = round(x, PIXEL / 2);
    let x = i16::try_from(halves.div_euclid(2)).unwrap_or(0);
    ((x, i16::try_from(round(y, PIXEL)).unwrap_or(0)), halves.rem_euclid(2) == 1)
}

/// La posa della coppia a `step` su `total` del tempo della riga: scende solo se può cadere.
fn pose(board: &Board, pair: Pair, step: i32, total: i32) -> Pose {
    let pivot = pair.pivot();
    let row = i32::from(VISIBLE_ROWS) - 1 - i32::from(pivot.row.index());
    let column = i32::from(pivot.column.index()) * i32::from(CELL_WIDTH);
    let x = (i32::from(FIELD.x + FLOWER_INSET) + column) * PIXEL;
    let y = (i32::from(FIELD.y) + row * i32::from(CELL_HEIGHT)) * PIXEL;
    let falling = can_fall(board, pivot, pair.satellite()) && can_fall(board, pair.satellite(), pivot);
    let fall = if falling { step.clamp(0, total) * i32::from(CELL_HEIGHT) * PIXEL / total.max(1) } else { 0 };
    Pose { x, y: y + fall, angle: angle(pair.orientation()) }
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
        assert!((sine(TURN / 12) - 8165).abs() < 8, "85 unità, quasi 30 gradi: circa un mezzo");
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
        assert!(lowest < -PIXEL && lowest > -4 * PIXEL, "sovraelongazione {lowest}");
        assert_eq!(spring, Spring::default());
    }

    #[test]
    fn a_new_pair_falls_smoothly_frame_by_frame() {
        let mut game = game();
        let mut follow = Follow::default();
        // Fino alla nascita della coppia.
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
        assert!(steps.iter().all(|step| (0..=1).contains(step)), "mai indietro né a scatti: {steps:?}");
        assert!(ys.last().unwrap() - ys[0] >= 30, "scende: {ys:?}");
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
        assert!(xs[0] < before + 10, "non scatta: {before} {xs:?}");
        assert!(xs.iter().any(|x| *x > before + CELL_WIDTH), "supera un poco la meta: {xs:?}");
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
        assert_eq!(place.satellite, (place.pivot.0, place.pivot.1 - CELL_HEIGHT), "sopra");
        game.step(Buttons::ROTATE_CLOCKWISE);
        follow.observe(&game);
        let mut angles = Vec::new();
        for _ in 0..30 {
            let place = follow.place(&game, 0).unwrap();
            let offset = (place.satellite.0 - place.pivot.0, place.satellite.1 - place.pivot.1);
            // Sull'ellisse di una cella: (x / 48)² + (y / 40)² = 1, a un pixel.
            let (x, y) = (f32::from(offset.0), f32::from(offset.1));
            let (wide, high) = (f32::from(CELL_WIDTH), f32::from(CELL_HEIGHT));
            let reach = (x / wide).powi(2) + (y / high).powi(2);
            assert!((reach - 1.0).abs() < 2.5 / high, "sempre a una cella: {offset:?}");
            angles.push(offset);
            game.step(Buttons::NONE);
            follow.observe(&game);
        }
        assert!(angles.iter().any(|(x, y)| *x > 5 && *y < -5), "passa in diagonale: {angles:?}");
        assert_eq!(*angles.last().unwrap(), (CELL_WIDTH, 0), "arriva a destra");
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
        assert!(halves, "a metà strada passa da mezzi pixel");
        assert_eq!(follow.place(&game, 0).unwrap().halves, (false, false), "ferma, sulla griglia");
    }

    #[test]
    fn without_a_pair_there_is_nothing_to_follow() {
        let game = game();
        let mut follow = Follow::default();
        follow.observe(&game);
        assert_eq!(follow, Follow::default());
        assert_eq!(follow.place(&game, 3), None);
    }

    /// La coppia nasce nella sua colonna e, lasciata stare, torna sulla griglia: girata o
    /// spostata, le molle si fermano. Sull'Amiga non era così per un errore del backend m68k
    /// (`amiga/llvm-patches`, patch 0007): l'angolo letto dalla coppia di prima valeva 256 << 16.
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
                        "nasce nella sua colonna"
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
