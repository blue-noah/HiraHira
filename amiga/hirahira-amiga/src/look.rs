//! Che cosa si vede: i fiori di ogni fotogramma con le loro animazioni semplici, nel campo e
//! nelle nicchie dell'ema. Non sa come si disegna: dà sprite che la piattaforma compone o blitta.
//! La coppia che cade va a parte ([`Look::pair`]): sugli sprite dell'hardware, o nel campo se gli
//! sprite non ci sono. I quadrati di dove atterrerà sono sempre nel campo, nelle celle vuote. I fiori
//! che il vento porta via sono [`Sprite::Blown`]: si ridisegnano una volta sola nei colori dello
//! sboccio, e il resto lo fa la palette ([`crate::bloom`]).
//!
//! La disposizione dello schermo sta in [`layout`], lo stesso file con cui `hirahira_assets`
//! dipinge kakejiku ed ema nei dipinti: il campo di 6 × 12 celle larghe 48 pixel e alte 40, a
//! tutta altezza con 16 righe sopra e sotto, e l'ema accanto. La x di uno sprite è quella del
//! fiore, 4 pixel ([`FLOWER_INSET`]) dentro la sua cella.

use hirahira_core::{Board, Cell, CellMask, Event, Game, Landing, Phase, Position, VISIBLE_ROWS};
use hirahira_garden::Season;

use crate::motion::{Follow, PairPlace};

#[path = "../../../crates/hirahira_assets/src/amiga/layout.rs"]
pub mod layout;

pub use layout::{
    CELL_HEIGHT, CELL_WIDTH, DIGIT_HEIGHT, EMA_CHANGING, FIELD, FLOWER, FLOWER_INSET, LABEL, PREVIEWS, Rect,
    SCORE, SCREEN_HEIGHT, SCREEN_WIDTH,
};

/// I dipinti dell'Amiga, nell'ordine degli asset: le stagioni del giardino giapponese.
const PAINTINGS: [&str; 4] = ["garden-spring", "garden-summer", "garden-autumn", "garden-winter"];

/// Il dipinto, la tavola dei fiori e i colori del kakejiku di una stagione del catalogo: la
/// posizione del suo sfondo tra quelli dell'Amiga, la primavera se non c'è.
#[must_use]
pub fn painting(season: Season) -> usize {
    let file = season.set().backdrop.file;
    PAINTINGS.iter().position(|painting| *painting == file).unwrap_or(0)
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
    /// Il fiore del posto `place`, o la brina se `None`, che il vento porta via: aperto, nei
    /// colori dello sboccio.
    Blown {
        /// Il posto, o `None` per la brina.
        place: Option<u8>,
    },
    /// Il quadrato vuoto di dove atterrerà il fiore del posto `place`, nel suo tono chiaro.
    Outline {
        /// Il posto.
        place: u8,
    },
}

/// Il quadrato di dove atterrerà un fiore: vero se il pixel (`x`, `y`) della cella è sul suo
/// contorno, di due pixel e senza gli angoli, alto 9/10 della cella come un fiore aperto e largo
/// 15/16 dell'altezza, al centro. Un pixel PAL hires interlacciato è largo 16/15 della sua
/// altezza: così sullo schermo è un quadrato. Sul fiore di 40 pixel è alto 36 dalla riga 2, e
/// largo 34 dalla colonna 3.
#[must_use]
pub const fn outline(x: usize, y: usize) -> bool {
    const SIDE: usize = FLOWER.cast_unsigned() as usize;
    const HEIGHT: usize = SIDE * 9 / 10;
    const WIDTH: usize = (HEIGHT * 15 + 8) / 16;
    const TOP: usize = (SIDE - HEIGHT) / 2;
    const BOTTOM: usize = TOP + HEIGHT - 1;
    const LEFT: usize = (SIDE - WIDTH).div_ceil(2);
    const RIGHT: usize = LEFT + WIDTH - 1;
    const THICK: usize = layout::LINE.cast_unsigned() as usize;
    if x < LEFT || x > RIGHT || y < TOP || y > BOTTOM {
        return false;
    }
    let side = x < LEFT + THICK || x + THICK > RIGHT;
    let end = y < TOP + THICK || y + THICK > BOTTOM;
    (side || end) && !(side && end)
}

/// Uno sprite di una cella sullo schermo. `skip` righe in alto restano fuori, sopra il campo.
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

    /// Torna vuota.
    pub const fn clear(&mut self) {
        self.len = 0;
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
        let x = FIELD.x + FLOWER_INSET + i16::from(position.column.index()) * CELL_WIDTH;
        let y = FIELD.y + row * CELL_HEIGHT + drop;
        let skip = (FIELD.y - y).max(0);
        if skip < FLOWER {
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

/// La memoria delle animazioni: da quanti tick è nata la coppia e da quanti ha girato, e come
/// la segue il disegno.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    born: u16,
    turned: u16,
    follow: Follow,
}

impl Look {
    /// Una memoria che non anima niente.
    #[must_use]
    pub const fn new() -> Self {
        Self { born: BIRTH_TICKS, turned: TURN_TICKS, follow: Follow::NEW }
    }

    /// Un tick passato, con i suoi eventi e la partita dopo il tick.
    pub fn observe(&mut self, events: impl Iterator<Item = Event>, game: &Game) {
        self.follow.observe(game);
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

    /// La coppia che cade in questo fotogramma, `fifths` quinti di tick dopo l'ultimo tick, al
    /// pixel, e il suo fotogramma: nulla se non c'è.
    #[must_use]
    pub fn pair(&self, game: &Game, fifths: u8) -> Option<(PairPlace, Frame)> {
        Some((self.follow.place(game, fifths)?, self.pair_frame()))
    }

    /// Gli sprite del campo e delle anteprime per la partita com'è ora, con i quadrati di dove
    /// atterrerà la coppia nelle celle vuote dove non c'è già. Con `pair_too` anche la coppia,
    /// nel campo, quando mancano gli sprite dell'hardware.
    #[must_use]
    pub fn sprites(&self, game: &Game, pair_too: bool) -> Sprites {
        let mut sprites = Sprites::new();
        self.sprites_into(game, pair_too, &mut sprites);
        sprites
    }

    /// Come [`Look::sprites`], in `sprites`: sull'Amiga una lista restituita si copia con
    /// `memcpy`, e il disegno la chiedeva a ogni semiquadro.
    pub fn sprites_into(&self, game: &Game, pair_too: bool, sprites: &mut Sprites) {
        sprites.clear();
        field_cells(game, |sprite, position| sprites.cell(sprite, position, 0));
        if let Phase::Playing(pair) = game.phase()
            && pair_too
        {
            let progress = game.progress();
            // La coppia scende con continuità tra una riga e l'altra.
            let drop = i16::try_from(
                u32::from(progress.elapsed) * u32::from(CELL_HEIGHT.cast_unsigned())
                    / u32::from(progress.total.max(1)),
            )
            .unwrap_or(0);
            let frame = self.pair_frame();
            let kinds = pair.kinds();
            sprites.cell(Sprite::Blossom { place: kinds.pivot.index(), frame }, pair.pivot(), drop);
            sprites.cell(Sprite::Blossom { place: kinds.satellite.index(), frame }, pair.satellite(), drop);
        }
        previews_into(game, sprites);
    }
}

/// Gli sprite delle celle senza la coppia che scende: i fiori posati, quelli che il vento porta
/// via e i quadrati d'arrivo, ognuno fermo nella sua cella, nell'ordine in cui si disegnano.
pub fn field_cells(game: &Game, mut each: impl FnMut(Sprite, Position)) {
    let phase = game.phase();
    let board = game.board();
    for position in Position::all() {
        if let Some(sprite) = settled(&phase, position, board.cell(position)) {
            each(sprite, position);
        }
    }
    if let Phase::Playing(pair) = phase {
        for landing in pair.landing(board) {
            if landing.position != pair.pivot() && landing.position != pair.satellite() {
                each(Sprite::Outline { place: landing.blossom.index() }, landing.position);
            }
        }
    }
}

/// Tutto quello da cui vengono le celle di [`field_cells`]: due partite con la stessa chiave hanno
/// le stesse celle. Sull'A1200 di serie rifare le celle costava due millisecondi a fotogramma,
/// confrontare la chiave molto meno: mentre la coppia scende le celle restano quelle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellsKey {
    board: Board,
    /// Le celle che la raffica porta via, tutte nell'onda che spazza il campo.
    blown: Option<CellMask>,
    sweeping: bool,
    /// I quadrati d'arrivo che si vedono, fuori dalla coppia.
    outlines: [Option<Landing>; 2],
}

impl CellsKey {
    /// La chiave delle celle di `game`.
    #[must_use]
    pub fn of(game: &Game) -> Self {
        let phase = game.phase();
        let board = game.board();
        let outlines = match phase {
            Phase::Playing(pair) => pair.landing(board).map(|landing| {
                (landing.position != pair.pivot() && landing.position != pair.satellite()).then_some(landing)
            }),
            _ => [None; 2],
        };
        let blown = match phase {
            Phase::Clearing(mask) => Some(mask),
            _ => None,
        };
        Self { board: board.clone(), blown, sweeping: matches!(phase, Phase::Sweeping), outlines }
    }
}

/// Le anteprime nell'ema, in fondo a `sprites`: la prossima coppia aperta, quella dopo in
/// bocciolo.
pub fn previews_into(game: &Game, sprites: &mut Sprites) {
    let next = game.next_pairs();
    let previews = [(0, Frame::Open, PREVIEWS[0]), (1, Frame::Bud, PREVIEWS[1])];
    for (index, frame, (x, y)) in previews {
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
                y: y + FLOWER,
                skip: 0,
            };
            sprites.push(below);
        }
    }
}

/// Il fiore posato in una cella, `None` se è vuota: aperto, o portato via dal vento nella raffica
/// e, quando il campo è pieno, nell'onda che lo spazza.
fn settled(phase: &Phase, position: Position, cell: Cell) -> Option<Sprite> {
    let blown = match phase {
        Phase::Clearing(mask) => mask.contains(position),
        Phase::Sweeping => true,
        _ => false,
    };
    match cell {
        Cell::Empty => None,
        Cell::Blossom(variety) if blown => Some(Sprite::Blown { place: Some(variety.index()) }),
        Cell::Blossom(variety) => Some(Sprite::Blossom { place: variety.index(), frame: Frame::Open }),
        Cell::Frost if blown => Some(Sprite::Blown { place: None }),
        Cell::Frost => Some(Sprite::Frost),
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
    fn the_field_fills_the_screen_but_sixteen_rows_above_and_below() {
        assert_eq!((FIELD.x, FIELD.y, FIELD.width, FIELD.height), (128, 16, 288, 480));
        assert_eq!(FIELD.bottom(), 496);
        assert_eq!((CELL_WIDTH, CELL_HEIGHT, FLOWER), (48, 40, 40));
        assert!(EMA_CHANGING.x > FIELD.right());
    }

    #[test]
    fn a_new_pair_opens_from_a_bud_and_turns_when_rotated() {
        let mut look = Look::new();
        look.observe([Event::PairSpawned].into_iter(), &game());
        assert_eq!(look.pair_frame(), Frame::Bud);
        let frames: Vec<Frame> = (0..12)
            .map(|_| {
                look.observe(core::iter::empty(), &game());
                look.pair_frame()
            })
            .collect();
        assert_eq!(frames[2], Frame::OneThird);
        assert_eq!(frames[11], Frame::Open);
        look.observe([Event::PairRotated].into_iter(), &game());
        assert_eq!(look.pair_frame(), Frame::Turned30);
        for _ in 0..4 {
            look.observe(core::iter::empty(), &game());
        }
        assert_eq!(look.pair_frame(), Frame::Turned60);
        for _ in 0..4 {
            look.observe(core::iter::empty(), &game());
        }
        assert_eq!(look.pair_frame(), Frame::Open);
    }

    #[test]
    fn the_first_frame_shows_the_next_pairs_in_the_ema() {
        let game = game();
        let sprites = Look::new().sprites(&game, false);
        assert_eq!(sprites.as_slice().len(), 4);
        assert!(sprites.as_slice().iter().all(|placed| placed.x > FIELD.x + FIELD.width));
    }

    #[test]
    fn the_falling_pair_slides_down_and_is_cut_above_the_field() {
        let mut game = game();
        let mut look = Look::new();
        let events = *game.step(Buttons::NONE);
        look.observe(events.iter(), &game);
        let in_field = |sprites: &Sprites| -> Vec<Placed> {
            sprites
                .as_slice()
                .iter()
                .filter(|placed| placed.x < FIELD.x + FIELD.width)
                .filter(|placed| !matches!(placed.sprite, Sprite::Outline { .. }))
                .copied()
                .collect()
        };
        let pair = in_field(&look.sprites(&game, true));
        // Il fiore nella riga nascosta resta fuori: si vede solo quello nella prima riga.
        assert_eq!(pair.len(), 1);
        assert_eq!(pair[0].y, FIELD.y);
        for _ in 0..24 {
            let events = *game.step(Buttons::NONE);
            look.observe(events.iter(), &game);
        }
        let moved = in_field(&look.sprites(&game, true));
        assert_eq!(moved.len(), 2);
        assert!(moved.iter().any(|placed| placed.skip > 0 && placed.y == FIELD.y));
        assert!(moved.iter().any(|placed| placed.y > FIELD.y));
    }

    #[test]
    fn a_falling_pair_shows_its_landing_squares_in_the_field() {
        let mut game = game();
        let mut look = Look::new();
        for _ in 0..30 {
            let events = *game.step(Buttons::NONE);
            look.observe(events.iter(), &game);
        }
        assert!(look.pair(&game, 0).is_some());
        let in_field = |pair_too: bool| -> Vec<Sprite> {
            look.sprites(&game, pair_too)
                .as_slice()
                .iter()
                .filter(|placed| placed.x < FIELD.right())
                .map(|placed| placed.sprite)
                .collect()
        };
        let outlines = in_field(false);
        assert_eq!(outlines.len(), 2, "nel campo solo i quadrati, anche con la coppia sugli sprite");
        assert!(outlines.iter().all(|sprite| matches!(sprite, Sprite::Outline { .. })));
        assert_eq!(in_field(true).len(), 4, "e la coppia");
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
            let events = *game.step(Buttons::from_bits(buttons.to_le_bytes()[0]));
            look.observe(events.iter(), &game);
            let sprites = look.sprites(&game, true);
            for placed in sprites.as_slice() {
                assert!(placed.y >= 0 && placed.y + FLOWER - placed.skip <= SCREEN_HEIGHT);
                assert!(placed.x >= 0 && placed.x + FLOWER <= SCREEN_WIDTH);
                assert!(placed.skip >= 0 && placed.skip < FLOWER);
            }
            let blown = sprites.as_slice().iter().any(|placed| matches!(placed.sprite, Sprite::Blown { .. }));
            match game.phase() {
                Phase::Clearing(_) => seen[0] |= blown,
                Phase::Sweeping => seen[1] |= blown,
                _ => assert!(!blown, "solo nella raffica e nell'onda"),
            }
            seen[2] |= sprites.as_slice().iter().any(|placed| placed.sprite == Sprite::Frost);
            seen[3] |= game.progress().elapsed > 0 && matches!(game.phase(), Phase::Sweeping);
        }
        assert_eq!(seen, [true; 4]);
    }

    #[test]
    fn a_blown_blossom_is_drawn_once_open_and_the_palette_does_the_rest() {
        let position = Position::new(Column::new(0).unwrap(), Row::new(0).unwrap());
        let violet = Cell::Blossom(hirahira_core::Variety::from_index(5).unwrap());
        let open = Some(Sprite::Blossom { place: 5, frame: Frame::Open });
        assert_eq!(settled(&Phase::Spawning, position, violet), open);
        assert_eq!(settled(&Phase::Sweeping, position, violet), Some(Sprite::Blown { place: Some(5) }));
        assert_eq!(settled(&Phase::Sweeping, position, Cell::Frost), Some(Sprite::Blown { place: None }));
        assert_eq!(settled(&Phase::Clearing(hirahira_core::CellMask::default()), position, violet), open);
        assert_eq!(settled(&Phase::Settling, position, Cell::Frost), Some(Sprite::Frost));
        assert_eq!(settled(&Phase::Sweeping, position, Cell::Empty), None);
    }

    #[test]
    fn the_grey_bells_of_the_spring_screenshot_are_frost_not_a_wrong_frame() {
        // Le celle a sinistra nella riga 10 e a destra nella riga 11 dello schermo della
        // primavera: la brina, il bocciolo del mughetto in grigio, non un fiore viola sbagliato.
        // Nella prima stagione i tipi in gioco sono cinque: il viola non c'è ancora.
        let mut game = game();
        let mut look = Look::new();
        let mut buttons = 11_u32;
        for _ in 0..2300 {
            buttons ^= buttons << 13;
            buttons ^= buttons >> 17;
            buttons ^= buttons << 5;
            let events = *game.step(Buttons::from_bits(buttons.to_le_bytes()[0]));
            look.observe(events.iter(), &game);
        }
        assert_eq!(game.varieties(), 5);
        let at = |column: i16, row: i16| {
            let (x, y) = (FIELD.x + FLOWER_INSET + column * CELL_WIDTH, FIELD.y + row * CELL_HEIGHT);
            look.sprites(&game, false)
                .as_slice()
                .iter()
                .find(|placed| (placed.x, placed.y) == (x, y))
                .map(|placed| placed.sprite)
        };
        assert_eq!(at(0, 10), Some(Sprite::Frost));
        assert_eq!(at(5, 11), Some(Sprite::Frost));
        assert_eq!(at(1, 11), Some(Sprite::Blossom { place: 0, frame: Frame::Open }));
    }

    #[test]
    fn the_landing_outline_is_a_square_as_big_as_an_open_blossom_without_corners() {
        let row = |y: usize| (0..40).filter(|&x| outline(x, y)).collect::<Vec<_>>();
        assert!(row(0).is_empty() && row(1).is_empty() && row(38).is_empty());
        assert_eq!((row(2).len(), row(2)[0], *row(2).last().unwrap()), (30, 5, 34), "il lato in alto");
        assert_eq!(row(20), [3, 4, 35, 36]);
        assert_eq!(row(37).len(), 30);
        assert!(!outline(3, 2) && !outline(40, 20));
        // 34 pixel hires interlacciati sono larghi 34 × 16/15 ≈ 36 righe: un quadrato.
        assert_eq!(34 * 16 / 15, 36);
    }

    #[test]
    fn digits_are_written_from_the_left() {
        let mut buffer = [0; 10];
        assert_eq!(digits(0, &mut buffer), b"0");
        assert_eq!(digits(12_480, &mut buffer), b"12480");
        assert_eq!(digits(u32::MAX, &mut buffer), b"4294967295");
    }
}
