//! Che cosa si vede: la disposizione dello schermo, il kakejiku e l'ema, e i fiori di ogni
//! fotogramma con le loro animazioni semplici. Non sa come si disegna: dà rettangoli e sprite,
//! che la piattaforma blitta.
//!
//! La disposizione è quella delle anteprime della PR #35 (`amiga_preview` di `hirahira_assets`):
//! il campo di 6 × 12 celle da 16 pixel, alto quanto il dipinto tra le bande, la seta e i bastoni
//! del kakejiku attorno, l'ema appeso alla banda di sopra a destra.

use hirahira_core::{Cell, Event, Game, Phase, Position, VISIBLE_ROWS};
use hirahira_garden::Season;

/// I dipinti dell'Amiga, nell'ordine degli asset: le stagioni del giardino giapponese.
const PAINTINGS: [&str; 4] = ["garden-spring", "garden-summer", "garden-autumn", "garden-winter"];

/// Il dipinto, la tavola dei fiori e i colori del kakejiku di una stagione del catalogo: la
/// posizione del suo sfondo tra quelli dell'Amiga, la primavera se non c'è.
#[must_use]
pub fn painting(season: Season) -> usize {
    let file = season.set().backdrop.file;
    PAINTINGS.iter().position(|painting| *painting == file).unwrap_or(0)
}

/// Il lato di una cella.
pub const CELL: i16 = 16;
/// Il campo: x, y, larghezza e altezza in pixel.
pub const FIELD: Rect = Rect { x: 80, y: 32, width: 6 * CELL, height: 12 * CELL };
/// L'ema: la x e la y del tetto, la larghezza.
const EMA_LEFT: i16 = FIELD.x + FIELD.width + 13;
const EMA_TOP: i16 = 12;
const EMA_WIDTH: i16 = 3 * CELL + CELL / 5;
/// Il corpo dell'ema, sotto il tetto.
const BODY_TOP: i16 = EMA_TOP + CELL / 2;
/// La carta del punteggio.
const LABEL_TOP: i16 = BODY_TOP + 2 * CELL + 10;
/// Le parti dell'ema che cambiano: nicchie e carta, da ridisegnare a ogni fotogramma.
pub const EMA_CHANGING: Rect = Rect { x: EMA_LEFT + 4, y: BODY_TOP + 4, width: EMA_WIDTH - 8, height: 54 };
/// Dove comincia la penna del punteggio, e la sua linea di base.
pub const SCORE_PEN: (i16, i16) = (EMA_LEFT + 8, LABEL_TOP + CELL / 2 + 5);

/// I colori fissi della palette (README di `assets/build/amiga`).
mod pen {
    /// La carta washi.
    pub const PAPER: u8 = 5;
    /// Il legno scuro dell'ema e dei bastoni.
    pub const WOOD_DARK: u8 = 7;
    /// Il tetto dell'ema e le punte dei bastoni.
    pub const ROOF: u8 = 8;
    /// Le nicchie dell'ema.
    pub const NICHE: u8 = 9;
    /// Il legno dell'ema.
    pub const WOOD: u8 = 10;
    /// L'oro del gancio.
    pub const GOLD: u8 = 11;
    /// La seta del kakejiku, per stagione.
    pub const SILK: u8 = 12;
    /// Il cordino del kakejiku, per stagione.
    pub const CORD: u8 = 20;
}

/// Un rettangolo in pixel dello schermo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    /// La x a sinistra.
    pub x: i16,
    /// La y in alto.
    pub y: i16,
    /// Larghezza.
    pub width: i16,
    /// Altezza.
    pub height: i16,
}

/// Il kakejiku e l'ema senza i fiori, come rettangoli colorati sopra il dipinto, per la
/// stagione `season` dell'anno, da 0 a 3: cambia il colore di seta e cordino.
pub fn decorations(season: u8, mut paint: impl FnMut(Rect, u8)) {
    let season = season % 4;
    let silk = pen::SILK + season;
    let cord = pen::CORD + season;
    let mut fill = |x: i16, y: i16, width: i16, height: i16, colour: u8| {
        paint(Rect { x, y, width, height }, colour);
    };
    // La seta attorno al campo, che sopra e sotto entra nelle bande.
    let margin = 6;
    let (left, top, width, height) = (FIELD.x - margin, FIELD.y, FIELD.width + 2 * margin, FIELD.height);
    fill(left, top - 5, width, 5, silk);
    fill(left, top + height, width, 5, silk);
    fill(left, top, margin, height, silk);
    fill(FIELD.x + FIELD.width, top, margin, height, silk);
    // Il cordino che lo appende in cima allo schermo, e il gancio.
    let centre = FIELD.x + FIELD.width / 2;
    let reach = width / 2 - 8;
    for step in 0..=reach {
        let y = 4 + step * 15 / reach;
        fill(centre - step - 1, y, 1, 1, cord);
        fill(centre + step, y, 1, 1, cord);
    }
    fill(centre - 1, 2, 2, 2, pen::GOLD);
    // I bastoni, con le punte.
    fill(left - 1, top - 9, width + 2, 4, pen::WOOD_DARK);
    fill(left - 4, top - 9, 3, 4, pen::ROOF);
    fill(left + width + 1, top - 9, 3, 4, pen::ROOF);
    fill(left - 1, top + height + 5, width + 2, 5, pen::WOOD_DARK);
    fill(left - 5, top + height + 5, 4, 5, pen::ROOF);
    fill(left + width + 1, top + height + 5, 4, 5, pen::ROOF);
    // L'ema: il cordino, il tetto, il legno, due nicchie e la carta.
    fill(EMA_LEFT + EMA_WIDTH / 2 - 1, 0, 2, EMA_TOP + 2, cord);
    for row in 0..CELL / 2 {
        let inset = CELL / 2 - row;
        fill(EMA_LEFT + inset, EMA_TOP + row, EMA_WIDTH - 2 * inset, 1, pen::ROOF);
    }
    fill(EMA_LEFT, BODY_TOP, EMA_WIDTH, 3 * CELL + CELL / 2, pen::WOOD);
    fill(EMA_LEFT + 4, BODY_TOP + 4, CELL + 4, 2 * CELL + 4, pen::NICHE);
    fill(EMA_LEFT + CELL + 12, BODY_TOP + 8, CELL, 2 * CELL, pen::NICHE);
    fill(EMA_LEFT + 4, LABEL_TOP, EMA_WIDTH - 8, CELL, pen::PAPER);
}

/// Un fotogramma della tavola dei fiori: la riga.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    /// Aperto.
    Open,
    /// Aperto per 2/3.
    TwoThirds,
    /// Aperto per 1/3.
    OneThird,
    /// Bocciolo.
    Bud,
    /// Girato di 30° in senso orario.
    Turned30,
    /// Girato di 60°.
    Turned60,
    /// La sagoma di atterraggio, velata a scacchi.
    Ghost,
}

/// Che cosa disegnare in una cella.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sprite {
    /// Il fiore del posto `place`, da 0 a 5, in questo fotogramma.
    Blossom {
        /// Il posto: la colonna della tavola.
        place: u8,
        /// Il fotogramma: la riga della tavola.
        frame: Frame,
    },
    /// Un bocciolo con la brina.
    Frost,
}

/// Uno sprite di 16 × 16 pixel sullo schermo. `skip` righe in alto restano fuori, sopra il
/// campo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Che cosa.
    pub sprite: Sprite,
    /// La x a sinistra.
    pub x: i16,
    /// La y in alto, dopo le righe saltate.
    pub y: i16,
    /// Le righe dello sprite saltate in alto.
    pub skip: i16,
}

/// Quanti sprite al massimo in un fotogramma: il campo, la coppia, le sagome e l'ema.
pub const MAX_SPRITES: usize = 6 * 13 + 2 + 2 + 4;

/// Gli sprite di un fotogramma.
#[derive(Clone, Copy, Debug)]
pub struct Sprites {
    items: [Placed; MAX_SPRITES],
    len: usize,
}

impl Sprites {
    /// Una lista vuota.
    #[must_use]
    pub const fn new() -> Self {
        const EMPTY: Placed = Placed { sprite: Sprite::Frost, x: 0, y: 0, skip: 0 };
        Self { items: [EMPTY; MAX_SPRITES], len: 0 }
    }

    /// Gli sprite, nell'ordine in cui si disegnano.
    #[must_use]
    pub fn as_slice(&self) -> &[Placed] {
        &self.items[..self.len]
    }

    fn push(&mut self, placed: Placed) {
        if let Some(slot) = self.items.get_mut(self.len) {
            *slot = placed;
            self.len += 1;
        }
    }

    /// Una cella del campo, spostata in basso di `drop` pixel: tagliata sopra il campo.
    fn cell(&mut self, sprite: Sprite, position: Position, drop: i16) {
        let row = i16::from(VISIBLE_ROWS) - 1 - i16::from(position.row.index());
        let x = FIELD.x + i16::from(position.column.index()) * CELL;
        let y = FIELD.y + row * CELL + drop;
        let skip = (FIELD.y - y).max(0);
        if skip < CELL {
            self.push(Placed { sprite, x, y: y + skip, skip });
        }
    }
}

impl Default for Sprites {
    fn default() -> Self {
        Self::new()
    }
}

/// I tick della nascita della coppia: dal bocciolo al fiore aperto.
const BIRTH_TICKS: u16 = 12;
/// I tick del giro, quando la coppia ruota.
const TURN_TICKS: u16 = 8;
/// La parte della raffica in cui i fiori girano, prima di chiudersi.
const SPIN_TICKS: u16 = 18;
/// Nello spazzare il campo, il ritardo di ogni riga dall'alto e quanto dura ogni fiore.
const SWEEP_ROW_DELAY: u16 = 3;
const SWEEP_SPIN_TICKS: u16 = 30;
const SWEEP_CLOSE_TICKS: u16 = 18;

/// La memoria delle animazioni semplici: da quanti tick è nata la coppia e da quanti ha girato.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    born: u16,
    turned: u16,
}

impl Look {
    /// Una memoria che non anima niente.
    #[must_use]
    pub const fn new() -> Self {
        Self { born: BIRTH_TICKS, turned: TURN_TICKS }
    }

    /// Un tick passato, con i suoi eventi.
    pub fn observe(&mut self, events: impl Iterator<Item = Event>) {
        self.born = self.born.saturating_add(1);
        self.turned = self.turned.saturating_add(1);
        for event in events {
            match event {
                Event::PairSpawned => self.born = 0,
                Event::PairRotated => self.turned = 0,
                _ => {}
            }
        }
    }

    /// Il fotogramma della coppia: nasce dal bocciolo e, quando gira, gira davvero.
    const fn pair_frame(self) -> Frame {
        if self.born < BIRTH_TICKS {
            return match self.born * 4 / BIRTH_TICKS {
                0 => Frame::Bud,
                1 => Frame::OneThird,
                2 => Frame::TwoThirds,
                _ => Frame::Open,
            };
        }
        match self.turned * 2 / TURN_TICKS {
            0 => Frame::Turned30,
            1 => Frame::Turned60,
            _ => Frame::Open,
        }
    }

    /// Gli sprite del campo e delle anteprime per la partita com'è ora.
    #[must_use]
    pub fn sprites(&self, game: &Game) -> Sprites {
        let mut sprites = Sprites::new();
        let progress = game.progress();
        let phase = game.phase();
        let board = game.board();
        for position in Position::all() {
            let Some(frame) = settled_frame(&phase, position, progress.elapsed) else {
                continue;
            };
            match board.cell(position) {
                Cell::Empty => {}
                Cell::Blossom(variety) => {
                    sprites.cell(Sprite::Blossom { place: variety.index(), frame }, position, 0);
                }
                Cell::Frost => sprites.cell(Sprite::Frost, position, 0),
            }
        }
        if let Phase::Playing(pair) = phase {
            for landing in pair.landing(board) {
                if landing.position != pair.pivot() && landing.position != pair.satellite() {
                    let ghost = Sprite::Blossom { place: landing.blossom.index(), frame: Frame::Ghost };
                    sprites.cell(ghost, landing.position, 0);
                }
            }
            // La coppia scende con continuità tra una riga e l'altra.
            let drop = i16::try_from(u32::from(progress.elapsed) * 16 / u32::from(progress.total.max(1)))
                .unwrap_or(0);
            let frame = self.pair_frame();
            let kinds = pair.kinds();
            sprites.cell(Sprite::Blossom { place: kinds.pivot.index(), frame }, pair.pivot(), drop);
            sprites.cell(Sprite::Blossom { place: kinds.satellite.index(), frame }, pair.satellite(), drop);
        }
        // Le anteprime nell'ema: la prossima coppia aperta, quella dopo in bocciolo.
        let next = game.next_pairs();
        let previews = [
            (0, Frame::Open, EMA_LEFT + 6, BODY_TOP + 6),
            (1, Frame::Bud, EMA_LEFT + CELL + 12, BODY_TOP + 8),
        ];
        for (index, frame, x, y) in previews {
            if let Some(kinds) = next.get(index) {
                sprites.push(Placed {
                    sprite: Sprite::Blossom { place: kinds.satellite.index(), frame },
                    x,
                    y,
                    skip: 0,
                });
                let below = Placed {
                    sprite: Sprite::Blossom { place: kinds.pivot.index(), frame },
                    x,
                    y: y + CELL,
                    skip: 0,
                };
                sprites.push(below);
            }
        }
        sprites
    }
}

/// Il fotogramma di un fiore posato, `None` se in questo momento non si vede: nella raffica i
/// fiori del gruppo girano e si chiudono; quando il campo è pieno, tutti, un'onda dall'alto.
fn settled_frame(phase: &Phase, position: Position, elapsed: u16) -> Option<Frame> {
    const SPIN: [Frame; 3] = [Frame::Turned30, Frame::Turned60, Frame::Open];
    const CLOSE: [Frame; 3] = [Frame::TwoThirds, Frame::OneThird, Frame::Bud];
    let (local, spin, close) = match phase {
        Phase::Clearing(mask) if mask.contains(position) => (elapsed, SPIN_TICKS, SPIN_TICKS),
        Phase::Sweeping => {
            let from_top = u16::from(VISIBLE_ROWS.saturating_sub(position.row.index()));
            let Some(local) = elapsed.checked_sub(from_top * SWEEP_ROW_DELAY) else {
                return Some(Frame::Open);
            };
            (local, SWEEP_SPIN_TICKS, SWEEP_CLOSE_TICKS)
        }
        _ => return Some(Frame::Open),
    };
    if local < spin {
        Some(SPIN[usize::from(local / 3) % SPIN.len()])
    } else if local < spin + close {
        Some(CLOSE[usize::from((local - spin) * 3 / close)])
    } else {
        None
    }
}

/// Le cifre di un numero, da sinistra, senza allocare.
#[must_use]
pub fn digits(mut value: u32, buffer: &mut [u8; 10]) -> &[u8] {
    let mut at = buffer.len();
    loop {
        at -= 1;
        buffer[at] = b'0' + u8::try_from(value % 10).unwrap_or(0);
        value /= 10;
        if value == 0 || at == 0 {
            return &buffer[at..];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hirahira_core::{Buttons, Column, Row, Rules};

    fn game() -> Game {
        Game::new(Rules::default(), 2026).unwrap()
    }

    #[test]
    fn every_season_of_the_garden_has_its_painting() {
        for (index, painting) in PAINTINGS.iter().enumerate() {
            let season = Season::new(0, index).unwrap();
            assert_eq!(super::painting(season), index, "{painting}");
            assert_eq!(super::painting(season.after(1)), (index + 1) % 4);
        }
    }

    #[test]
    fn the_field_fills_the_painting_between_the_bands() {
        assert_eq!((FIELD.x, FIELD.y, FIELD.width, FIELD.height), (80, 32, 96, 192));
        assert_eq!(FIELD.y + FIELD.height, 224);
        assert_eq!(EMA_CHANGING.x + EMA_CHANGING.width, EMA_LEFT + EMA_WIDTH - 4);
        const { assert!(EMA_CHANGING.y + EMA_CHANGING.height <= LABEL_TOP + CELL) };
    }

    #[test]
    fn the_decorations_stay_on_the_screen_and_change_colour_with_the_season() {
        let mut spring = Vec::new();
        decorations(0, |rect, colour| spring.push((rect, colour)));
        let mut winter = Vec::new();
        decorations(3, |rect, colour| winter.push((rect, colour)));
        assert_eq!(spring.len(), winter.len());
        assert!(spring.iter().all(|(rect, _)| {
            rect.x >= 0 && rect.y >= 0 && rect.x + rect.width <= 320 && rect.y + rect.height <= 256
        }));
        assert!(spring.iter().any(|(_, colour)| *colour == pen::SILK));
        assert!(winter.iter().any(|(_, colour)| *colour == pen::SILK + 3));
        assert!(!spring.iter().any(|(rect, _)| rect.x < FIELD.x + FIELD.width
            && rect.x + rect.width > FIELD.x
            && rect.y < FIELD.y + FIELD.height
            && rect.y + rect.height > FIELD.y));
    }

    #[test]
    fn a_new_pair_opens_from_a_bud_and_turns_when_rotated() {
        let mut look = Look::new();
        look.observe([Event::PairSpawned].into_iter());
        assert_eq!(look.pair_frame(), Frame::Bud);
        let frames: Vec<Frame> = (0..12)
            .map(|_| {
                look.observe(core::iter::empty());
                look.pair_frame()
            })
            .collect();
        assert_eq!(frames[2], Frame::OneThird);
        assert_eq!(frames[11], Frame::Open);
        look.observe([Event::PairRotated].into_iter());
        assert_eq!(look.pair_frame(), Frame::Turned30);
        for _ in 0..4 {
            look.observe(core::iter::empty());
        }
        assert_eq!(look.pair_frame(), Frame::Turned60);
        for _ in 0..4 {
            look.observe(core::iter::empty());
        }
        assert_eq!(look.pair_frame(), Frame::Open);
    }

    #[test]
    fn the_first_frame_shows_the_next_pairs_in_the_ema() {
        let game = game();
        let sprites = Look::new().sprites(&game);
        assert_eq!(sprites.as_slice().len(), 4);
        assert!(sprites.as_slice().iter().all(|placed| placed.x > FIELD.x + FIELD.width));
    }

    #[test]
    fn the_falling_pair_slides_down_and_is_cut_above_the_field() {
        let mut game = game();
        let mut look = Look::new();
        look.observe(game.step(Buttons::NONE).iter());
        let in_field = |sprites: &Sprites| -> Vec<Placed> {
            sprites
                .as_slice()
                .iter()
                .filter(|placed| placed.x < FIELD.x + FIELD.width)
                .filter(|placed| !matches!(placed.sprite, Sprite::Blossom { frame: Frame::Ghost, .. }))
                .copied()
                .collect()
        };
        let pair = in_field(&look.sprites(&game));
        // Il fiore nella riga nascosta resta fuori: si vede solo quello nella prima riga.
        assert_eq!(pair.len(), 1);
        assert_eq!(pair[0].y, FIELD.y);
        for _ in 0..24 {
            look.observe(game.step(Buttons::NONE).iter());
        }
        let moved = in_field(&look.sprites(&game));
        assert_eq!(moved.len(), 2);
        assert!(moved.iter().any(|placed| placed.skip > 0 && placed.y == FIELD.y));
        assert!(moved.iter().any(|placed| placed.y > FIELD.y));
    }

    #[test]
    fn a_landed_pair_shows_its_ghost_until_it_lands() {
        let mut game = game();
        let mut look = Look::new();
        for _ in 0..30 {
            look.observe(game.step(Buttons::NONE).iter());
        }
        let ghosts = look
            .sprites(&game)
            .as_slice()
            .iter()
            .filter(|placed| matches!(placed.sprite, Sprite::Blossom { frame: Frame::Ghost, .. }))
            .count();
        assert_eq!(ghosts, 2);
    }

    #[test]
    fn the_reference_game_shows_clears_sweeps_and_frost() {
        // La partita di riferimento: seme 2026, pulsanti dallo xorshift con seme 11.
        let mut game = game();
        let mut look = Look::new();
        let mut buttons = 11_u32;
        let mut seen = [false; 4];
        for _ in 0..4000 {
            buttons ^= buttons << 13;
            buttons ^= buttons >> 17;
            buttons ^= buttons << 5;
            look.observe(game.step(Buttons::from_bits(buttons.to_le_bytes()[0])).iter());
            let sprites = look.sprites(&game);
            for placed in sprites.as_slice() {
                assert!(placed.y >= 0 && placed.y + CELL - placed.skip <= 256);
                assert!(placed.skip >= 0 && placed.skip < CELL);
            }
            let frames = |wanted: Frame| {
                sprites
                    .as_slice()
                    .iter()
                    .any(|placed| matches!(placed.sprite, Sprite::Blossom { frame, .. } if frame == wanted))
            };
            match game.phase() {
                Phase::Clearing(_) => seen[0] |= frames(Frame::Turned30) || frames(Frame::Bud),
                Phase::Sweeping => seen[1] |= frames(Frame::OneThird),
                _ => {}
            }
            seen[2] |= sprites.as_slice().iter().any(|placed| placed.sprite == Sprite::Frost);
            seen[3] |= game.progress().elapsed > 0 && matches!(game.phase(), Phase::Sweeping);
        }
        assert_eq!(seen, [true; 4]);
    }

    #[test]
    fn a_swept_blossom_waits_for_the_wave_then_spins_closes_and_disappears() {
        // La riga più bassa: l'onda dall'alto ci arriva dopo 12 righe da 3 tick.
        let position = Position::new(Column::new(0).unwrap(), Row::new(0).unwrap());
        assert_eq!(settled_frame(&Phase::Spawning, position, 0), Some(Frame::Open));
        assert_eq!(settled_frame(&Phase::Sweeping, position, 0), Some(Frame::Open));
        assert_eq!(settled_frame(&Phase::Sweeping, position, 36), Some(Frame::Turned30));
        assert_eq!(settled_frame(&Phase::Sweeping, position, 36 + 30), Some(Frame::TwoThirds));
        assert_eq!(settled_frame(&Phase::Sweeping, position, 36 + 48), None);
    }

    #[test]
    fn digits_are_written_from_the_left() {
        let mut buffer = [0; 10];
        assert_eq!(digits(0, &mut buffer), b"0");
        assert_eq!(digits(12_480, &mut buffer), b"12480");
        assert_eq!(digits(u32::MAX, &mut buffer), b"4294967295");
    }
}
