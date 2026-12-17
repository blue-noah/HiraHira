//! Il campo cella per cella: che cosa c'è in ogni cella, e il campo composto in memoria nostra.
//!
//! Il campo si compone in chunky, un byte per pixel, in Fast RAM: il dipinto sotto, poi i fiori
//! dalla tavola della stagione, con i pixel trasparenti ([`CLEAR`]) che lasciano il dipinto. Solo
//! le celle cambiate si convertono a piani ([`crate::planar`]) e si scrivono nella Chip RAM del
//! buffer.
//!
//! Le celle sono larghe 48 pixel e alte 40, e il campo comincia su una parola: la riga di una
//! cella sta in tre parole intere, sue soltanto, dalla parola [`Span::of`]. Il fiore, 40 × 40, sta
//! nella cella 4 pixel a destra dell'orlo ([`FLOWER_INSET`]).
//!
//! Che cosa disegnare in una cella resta astratto ([`Stack`], [`Art`]): con gli sprite
//! dell'hardware qui restano i fiori posati, quelli che il vento porta via, nei colori dello
//! sboccio, e i quadrati di dove atterrerà la coppia, nelle celle vuote.

use hirahira_core::{Board, Cell, CellMask, Column, Game, Pair, Phase, Position, Row};

use crate::formats::CLEAR;
use crate::look::{CELL_HEIGHT, CELL_WIDTH, FIELD, FLOWER, FLOWER_INSET, Frame, Placed, Sprite, outline};

/// Le colonne e le righe visibili del campo.
pub const COLUMNS: usize = 6;
/// Le righe visibili.
pub const ROWS: usize = 12;
/// Le celle visibili, dall'alto, riga per riga.
pub const CELLS: usize = COLUMNS * ROWS;
/// Il lato di un fiore, in pixel, e l'altezza di una cella.
pub const SIDE: usize = FLOWER as usize;
/// La larghezza di una cella.
pub const CELL_PIXELS: usize = CELL_WIDTH as usize;
/// Dove comincia il fiore nella cella.
pub const INSET: usize = FLOWER_INSET as usize;
/// La larghezza del campo.
pub const WIDTH: usize = COLUMNS * CELL_PIXELS;
/// Le righe del campo.
pub const HEIGHT: usize = ROWS * CELL_HEIGHT as usize;
/// Le parole di una riga del campo in un piano: 288 pixel stanno in 18 parole.
pub const WORDS: usize = WIDTH / 16;
/// Le parole di una riga di cella.
pub const CELL_WORDS: usize = CELL_PIXELS / 16;

const _: () = assert!(CELL_HEIGHT as usize == SIDE && CELL_PIXELS % 16 == 0 && INSET + SIDE <= CELL_PIXELS);

/// Uno sprite in una cella: `dy` righe più in basso della cima della cella, anche negative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layer {
    /// Che cosa.
    pub sprite: Sprite,
    /// Dove, rispetto alla cima della cella: da −19 a 19.
    pub dy: i8,
}

/// Gli sprite di una cella, dal basso verso l'alto: al massimo un fiore posato o una sagoma, e
/// i due fiori della coppia che scende.
///
/// Accanto agli strati c'è il loro codice, uno per strato e 0 se vuoto: il disegno confronta ogni
/// cella due volte a semiquadro, e sull'Amiga confrontare gli strati, tutti di byte, costava una
/// chiamata e decine di letture a byte per cella. I codici si confrontano con tre long.
#[derive(Clone, Copy, Debug, Default, Eq)]
pub struct Stack {
    codes: [u32; 3],
    layers: [Option<Layer>; 3],
}

impl PartialEq for Stack {
    fn eq(&self, other: &Self) -> bool {
        let (mine, theirs) = (&self.codes, &other.codes);
        mine[0] == theirs[0] && mine[1] == theirs[1] && mine[2] == theirs[2]
    }
}

/// Il codice di uno strato, diverso per strati diversi e mai 0: il tipo di sprite, il posto, il
/// fotogramma e `dy`, un byte ciascuno.
const fn code(layer: Layer) -> u32 {
    let (kind, place, frame) = match layer.sprite {
        Sprite::Blossom { place, frame } => (1, place, frame as u8),
        Sprite::Frost => (2, 0, 0),
        Sprite::Blown { place: Some(place) } => (3, place, 0),
        Sprite::Blown { place: None } => (4, 0, 0),
        Sprite::Outline { place } => (5, place, 0),
    };
    u32::from_be_bytes([kind, place, frame, layer.dy.cast_unsigned()])
}

impl Stack {
    /// Una cella vuota.
    pub const EMPTY: Self = Self { codes: [0; 3], layers: [None; 3] };

    /// Torna vuota, sul posto: sull'Amiga assegnare [`Stack::EMPTY`] passa da `memcpy`.
    pub fn clear(&mut self) {
        for (code, layer) in self.codes.iter_mut().zip(&mut self.layers) {
            *code = 0;
            *layer = None;
        }
    }

    fn push(&mut self, layer: Layer) {
        if let Some(index) = self.layers.iter().position(Option::is_none) {
            self.layers[index] = Some(layer);
            self.codes[index] = code(layer);
        }
    }

    /// Gli sprite, nell'ordine in cui si disegnano.
    pub fn layers(&self) -> impl Iterator<Item = Layer> + '_ {
        self.layers.iter().flatten().copied()
    }

    /// Vero se nella cella c'è un fiore portato via dal vento, nei colori dello sboccio.
    #[must_use]
    pub fn is_blown(&self) -> bool {
        self.layers().any(|layer| matches!(layer.sprite, Sprite::Blown { .. }))
    }

    /// La stessa cella con i fiori portati via ancora fermi e nei loro colori: finché i colori
    /// dello sboccio non sono pronti.
    #[must_use]
    pub fn unblown(mut self) -> Self {
        for (layer, code) in self.layers.iter_mut().zip(&mut self.codes) {
            if let Some(layer) = layer {
                layer.sprite = unblown(layer.sprite);
                *code = self::code(*layer);
            }
        }
        self
    }
}

/// Lo sprite con il fiore portato via ancora fermo e nei suoi colori.
const fn unblown(sprite: Sprite) -> Sprite {
    match sprite {
        Sprite::Blown { place: Some(place) } => Sprite::Blossom { place, frame: Frame::Open },
        Sprite::Blown { place: None } => Sprite::Frost,
        sprite => sprite,
    }
}

/// Le celle del campo del core, anche quelle della riga nascosta.
const GAME_CELLS: usize = hirahira_core::COLUMNS as usize * hirahira_core::ROWS as usize;

const _: () = assert!(
    size_of::<Cell>() == 1 && size_of::<Board>() == GAME_CELLS && hirahira_core::COLUMNS as usize == COLUMNS
);

/// Il campo del core come byte, uno per cella, nell'ordine delle celle: dal basso, riga per riga,
/// da sinistra. Confrontarlo così è un ciclo di pochi byte di codice, che sul 68020 sta nella
/// cache delle istruzioni.
fn bytes(board: &Board) -> &[u8; GAME_CELLS] {
    // SAFETY: il campo è grande quanto le sue celle, di un byte ciascuna (sopra): niente byte di
    // riempimento, quindi tutti inizializzati, e nessun valore di `u8` è sbagliato.
    unsafe { &*core::ptr::from_ref(board).cast::<[u8; GAME_CELLS]>() }
}

/// Le pile delle celle della partita ([`crate::look::field_cells`] con [`stack_cell`], e con
/// [`Stack::unblown`] finché lo sboccio non ha i colori) tenute al passo: si rifanno solo quelle
/// delle celle del core che cambiano e dei quadrati d'arrivo che si spostano. Sull'A1200 di serie
/// leggere la partita cella per cella costava 2 ms, e le celle cambiavano in due disegni su tre,
/// spesso solo per i quadrati che seguono la coppia.
#[derive(Clone, Copy, Debug)]
pub struct Cells {
    /// Se le pile sono già di una partita: all'inizio si fanno tutte.
    known: bool,
    /// Il campo del core dell'ultima volta, come byte ([`bytes`]).
    board: [u8; GAME_CELLS],
    /// Le celle che il vento porta via, se la fase le ha, e se è l'onda che spazza il campo.
    wind: (Option<CellMask>, bool),
    /// Se i fiori portati via restano fermi.
    unblown: bool,
    /// La coppia che cade, e i quadrati d'arrivo che si vedono: la cella del core e lo strato. I
    /// quadrati dipendono solo dalla coppia e dal campo, e cercarli costava come rifare una pila.
    pair: Option<Pair>,
    outlines: [Option<(usize, Layer)>; 2],
}

impl Cells {
    /// Ancora senza partita: le pile si fanno tutte alla prima volta.
    pub const NEW: Self = Self {
        known: false,
        board: [0; GAME_CELLS],
        wind: (None, false),
        unblown: false,
        pair: None,
        outlines: [None; 2],
    };

    /// Porta `stacks`, che erano quelle dell'ultima chiamata, alla partita `game`, con i fiori
    /// portati via fermi se `unblown`, e segna in `pending` le pile rifatte. Vero se ce n'è
    /// qualcuna.
    pub fn update(
        &mut self,
        game: &Game,
        unblown: bool,
        stacks: &mut [Stack; CELLS],
        pending: &mut [bool; CELLS],
    ) -> bool {
        let phase = game.phase();
        let board = bytes(game.board());
        let wind = match phase {
            Phase::Clearing(mask) => (Some(mask), false),
            Phase::Sweeping => (None, true),
            _ => (None, false),
        };
        let pair = match phase {
            Phase::Playing(pair) => Some(pair),
            _ => None,
        };
        let same_board = self.known && *board == self.board;
        let outlines = if same_board && pair == self.pair {
            self.outlines
        } else {
            crate::look::outlines(&phase, game.board()).map(|outline| {
                outline.map(|(sprite, position)| (game_index(position), Layer { sprite, dy: 0 }))
            })
        };
        let all = !self.known || wind != self.wind || unblown != self.unblown;
        let moved = outlines != self.outlines;
        if !all && !moved && same_board {
            self.pair = pair;
            return false;
        }
        let mut restack = |at: usize| {
            if let Some(index) = restack(game, &phase, unblown, &outlines, at, stacks) {
                pending[index] = true;
            }
        };
        for at in 0..ROWS * COLUMNS {
            if all || board[at] != self.board[at] {
                restack(at);
            }
        }
        if moved {
            for &(at, _) in self.outlines.iter().chain(&outlines).flatten() {
                restack(at);
            }
        }
        *self = Self { known: true, board: *board, wind, unblown, pair, outlines };
        true
    }
}

/// Rifà la pila della cella del core `at`, se si vede: il fiore posato e i quadrati d'arrivo.
/// La pila rifatta.
fn restack(
    game: &Game,
    phase: &Phase,
    unblown: bool,
    outlines: &[Option<(usize, Layer)>; 2],
    at: usize,
    stacks: &mut [Stack; CELLS],
) -> Option<usize> {
    let row = as_u8(at / COLUMNS).and_then(Row::new)?;
    let column = as_u8(at % COLUMNS).and_then(Column::new)?;
    let position = Position::new(column, row);
    let index = index(position)?;
    let stack = stacks.get_mut(index)?;
    stack.clear();
    if let Some(sprite) = crate::look::settled(phase, position, game.board().cell(position)) {
        stack.push(Layer { sprite: if unblown { self::unblown(sprite) } else { sprite }, dy: 0 });
    }
    for &(_, layer) in outlines.iter().flatten().filter(|(index, _)| *index == at) {
        stack.push(layer);
    }
    Some(index)
}

/// La cella del core di `position`.
fn game_index(position: Position) -> usize {
    usize::from(position.row.index()) * COLUMNS + usize::from(position.column.index())
}

/// La pila della cella `position`, se si vede: come in [`stack_cell`].
fn index(position: Position) -> Option<usize> {
    let row = usize::from(position.row.index());
    (row < ROWS).then(|| (ROWS - 1 - row) * COLUMNS + usize::from(position.column.index()))
}

fn as_u8(value: usize) -> Option<u8> {
    u8::try_from(value).ok()
}

/// Che cosa c'è in ogni cella visibile, dagli sprite del fotogramma: quelli fuori dal campo,
/// come le anteprime dell'ema, non contano.
#[must_use]
pub fn stacks(sprites: &[Placed]) -> [Stack; CELLS] {
    let mut stacks = [Stack::EMPTY; CELLS];
    stacks_into(sprites, &mut stacks);
    stacks
}

/// Mette `sprite` nella pila della cella `position`, fermo: come [`stacks_into`] per uno sprite
/// di cella senza discesa ([`crate::look::field_cells`]), senza passare dalle coordinate dello
/// schermo. Le celle nascoste sopra il campo non hanno pila.
pub fn stack_cell(stacks: &mut [Stack; CELLS], sprite: Sprite, position: Position) {
    if let Some(at) = index(position) {
        stacks[at].push(Layer { sprite, dy: 0 });
    }
}

/// Come [`stacks`], in `stacks`: sull'Amiga un array restituito si copia con `memcpy`.
pub fn stacks_into(sprites: &[Placed], stacks: &mut [Stack; CELLS]) {
    stacks.iter_mut().for_each(Stack::clear);
    for placed in sprites {
        let column = placed.x - FLOWER_INSET - FIELD.x;
        if !(0..FIELD.width).contains(&column) || column % CELL_WIDTH != 0 {
            continue;
        }
        let column = usize::try_from(column / CELL_WIDTH).unwrap_or(0);
        // La cima vera dello sprite, prima del taglio sopra il campo.
        let top = placed.y - placed.skip - FIELD.y;
        for row in [top.div_euclid(CELL_HEIGHT), top.div_euclid(CELL_HEIGHT) + 1] {
            let dy = top - row * CELL_HEIGHT;
            let Ok(row) = usize::try_from(row) else {
                continue;
            };
            if row < ROWS && dy > -CELL_HEIGHT && dy < CELL_HEIGHT {
                let dy = i8::try_from(dy).unwrap_or(0);
                stacks[row * COLUMNS + column].push(Layer { sprite: placed.sprite, dy });
            }
        }
    }
}

/// Porta verso `stacks`, che cosa dovrebbe esserci, le celle di `composed`, che cosa c'è nel
/// fotogramma che si disegna, al più `budget` celle. Prima, sempre, anche oltre, le celle dove un
/// quadrato di atterraggio compare o se ne va: così il quadrato segue la coppia nel fotogramma
/// stesso in cui lei cambia colonna o atterra. Poi, nel resto, le celle che cambiano per il gioco,
/// dal basso, quelle che tornano al dipinto dopo lo sboccio, e quelle che vanno nei colori dello
/// sboccio, dall'alto, come un'onda.
///
/// Guarda solo le celle segnate in `pending`, le sole che possono essere diverse, e toglie il segno
/// a quelle che porta o che sono già uguali: sull'A1200 di serie confrontare tutte le celle a ogni
/// disegno costava quasi un millisecondo. Per ogni cella portata chiama `brought`.
///
/// Quante celle ha portato e quante restano diverse: senza celle portate il disegno non ha niente
/// di nuovo, e senza celle rimaste non serve rifare il confronto finché `stacks` non cambia.
pub fn advance(
    stacks: &[Stack; CELLS],
    composed: &mut [Option<Stack>; CELLS],
    pending: &mut [bool; CELLS],
    budget: usize,
    mut brought: impl FnMut(usize),
) -> (usize, usize) {
    let squared = |stack: &Stack| stack.layers().any(|layer| matches!(layer.sprite, Sprite::Outline { .. }));
    let mut changed = [(0_u8, 0_u8); CELLS];
    let mut count = 0;
    for index in 0..CELLS {
        if !pending[index] {
            continue;
        }
        let (want, have) = (&stacks[index], &composed[index]);
        if have.as_ref() == Some(want) {
            pending[index] = false;
        } else {
            let class = if squared(want) || have.as_ref().is_some_and(squared) {
                3
            } else if want.is_blown() {
                2
            } else {
                u8::from(have.is_some_and(|have| have.is_blown()))
            };
            changed[count] = (u8::try_from(index).unwrap_or(0), class);
            count += 1;
        }
    }
    let changed = &changed[..count];
    let class = |wanted: u8| move |&&(_, class): &&(u8, u8)| class == wanted;
    let budget = budget.saturating_sub(changed.iter().filter(class(3)).count());
    let rest = changed
        .iter()
        .rev()
        .filter(class(0))
        .chain(changed.iter().filter(class(1)))
        .chain(changed.iter().filter(class(2)))
        .take(budget);
    let mut count = 0;
    for &(index, _) in changed.iter().filter(class(3)).chain(rest) {
        let index = usize::from(index);
        composed[index] = Some(stacks[index]);
        pending[index] = false;
        brought(index);
        count += 1;
    }
    (count, changed.len() - count)
}

/// Dove sta la riga di una cella nelle parole del campo: la prima delle sue tre parole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    /// La prima parola, da sinistra.
    pub word: usize,
}

impl Span {
    /// La colonna `column` del campo.
    #[must_use]
    pub const fn of(column: usize) -> Self {
        Self { word: column * CELL_WORDS }
    }
}

/// Uno sprite pronto da comporre.
#[derive(Clone, Copy, Debug)]
pub enum Tile<'a> {
    /// I pixel di una tavola, dall'angolo, con il passo tra le righe e, se c'è, la tavola che
    /// cambia i colori: [`CLEAR`] è trasparente.
    Pixels {
        /// I pixel dall'angolo in alto a sinistra.
        pixels: &'a [u8],
        /// Il passo tra una riga e l'altra.
        stride: usize,
        /// Da colore a colore, per lo sboccio.
        map: Option<&'a [u8; 256]>,
    },
    /// Il quadrato di dove atterrerà un fiore ([`outline`]), in un colore.
    Outline(u8),
}

impl Tile<'_> {
    /// Il colore del pixel (`x`, `y`) della cella, o nulla se è trasparente.
    #[must_use]
    pub fn pixel(&self, x: usize, y: usize) -> Option<u8> {
        match *self {
            Self::Pixels { pixels, stride, map } => {
                let pixel = *pixels.get(y * stride + x)?;
                (pixel != CLEAR).then(|| map.map_or(pixel, |map| map[usize::from(pixel)]))
            }
            Self::Outline(colour) => outline(x, y).then_some(colour),
        }
    }
}

/// Le tavole degli sprite.
pub trait Art {
    /// Lo sprite pronto, se c'è.
    fn tile(&self, sprite: Sprite) -> Option<Tile<'_>>;
}

/// Il campo composto, in chunky: 288 × 480.
#[derive(Clone, Debug, PartialEq, Eq)]
#[repr(C, align(4))]
pub struct Field {
    /// I pixel, riga per riga.
    pub pixels: [u8; WIDTH * HEIGHT],
}

impl Field {
    /// Compone la cella `index`: sopra il dipinto `background`, con l'angolo del campo al suo
    /// inizio e righe lunghe `stride`, gli sprite della pila. Tocca solo i pixel della cella.
    pub fn compose(&mut self, index: usize, stack: &Stack, background: &[u8], stride: usize, art: &impl Art) {
        let (row, column) = (index / COLUMNS, index % COLUMNS);
        let corner = row * SIDE * WIDTH + column * CELL_PIXELS;
        let under = row * SIDE * stride + column * CELL_PIXELS;
        for y in 0..SIDE {
            let target = &mut self.pixels[corner + y * WIDTH..corner + y * WIDTH + CELL_PIXELS];
            if let Some(source) = background.get(under + y * stride..under + y * stride + CELL_PIXELS) {
                target.copy_from_slice(source);
            }
        }
        let corner = corner + INSET;
        for layer in stack.layers() {
            let Some(tile) = art.tile(layer.sprite) else {
                continue;
            };
            let dy = isize::from(layer.dy);
            for y in 0..SIDE {
                let Ok(from) = usize::try_from(y.cast_signed() - dy) else {
                    continue;
                };
                if from >= SIDE {
                    continue;
                }
                let target = &mut self.pixels[corner + y * WIDTH..corner + y * WIDTH + SIDE];
                match tile {
                    Tile::Pixels { pixels, stride, map } => {
                        let Some(source) = pixels.get(from * stride..from * stride + SIDE) else {
                            continue;
                        };
                        for (pixel, &colour) in target.iter_mut().zip(source) {
                            if colour != CLEAR {
                                *pixel = map.map_or(colour, |map| map[usize::from(colour)]);
                            }
                        }
                    }
                    Tile::Outline(_) => {
                        for (x, pixel) in target.iter_mut().enumerate() {
                            if let Some(colour) = tile.pixel(x, from) {
                                *pixel = colour;
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN: Sprite = Sprite::Blossom { place: 1, frame: Frame::Open };

    fn at(column: i16, y: i16, skip: i16) -> Placed {
        Placed { sprite: OPEN, x: FIELD.x + FLOWER_INSET + column * CELL_WIDTH, y, skip }
    }

    #[test]
    fn stacks_are_equal_only_with_the_same_layers_in_the_same_order() {
        let layers = [
            Layer { sprite: OPEN, dy: 0 },
            Layer { sprite: OPEN, dy: -3 },
            Layer { sprite: Sprite::Blossom { place: 1, frame: Frame::Bud }, dy: 0 },
            Layer { sprite: Sprite::Blossom { place: 2, frame: Frame::Open }, dy: 0 },
            Layer { sprite: Sprite::Frost, dy: 0 },
            Layer { sprite: Sprite::Blown { place: Some(0) }, dy: 0 },
            Layer { sprite: Sprite::Blown { place: None }, dy: 0 },
            Layer { sprite: Sprite::Outline { place: 0 }, dy: 0 },
        ];
        let stack = |of: &[Layer]| {
            let mut stack = Stack::EMPTY;
            for layer in of {
                stack.push(*layer);
            }
            stack
        };
        for (index, first) in layers.iter().enumerate() {
            for (other, second) in layers.iter().enumerate() {
                assert_eq!(stack(&[*first]) == stack(&[*second]), index == other, "{first:?} {second:?}");
            }
        }
        assert_ne!(stack(&layers[..2]), stack(&[layers[1], layers[0]]));
        let open = Layer { sprite: Sprite::Blossom { place: 0, frame: Frame::Open }, dy: 0 };
        assert_eq!(stack(&layers[5..7]).unblown(), stack(&[open, layers[4]]));
        assert_eq!(Stack::default(), Stack::EMPTY);
    }

    #[test]
    fn the_cells_of_the_game_stack_like_the_sprites_of_the_field() {
        use crate::look::{Look, field_cells};
        use hirahira_core::{Buttons, Game, Phase, Rules};
        let mut game = Game::new(Rules::default(), 2026).unwrap();
        let look = Look::new();
        let moves = [
            Buttons::NONE,
            Buttons::LEFT,
            Buttons::RIGHT,
            Buttons::ROTATE_CLOCKWISE,
            Buttons::ROTATE_COUNTER_CLOCKWISE,
            Buttons::SOFT_DROP,
        ];
        let (mut random, mut clearing, mut sweeping) = (12_345_u32, 0, 0);
        for _ in 0..20_000 {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            game.step(moves[(random >> 16) as usize % moves.len()]);
            clearing += usize::from(matches!(game.phase(), Phase::Clearing(_)));
            sweeping += usize::from(matches!(game.phase(), Phase::Sweeping));
            let mut direct = [Stack::EMPTY; CELLS];
            field_cells(&game, |sprite, position| stack_cell(&mut direct, sprite, position));
            assert_eq!(direct, stacks(look.sprites(&game, false).as_slice()));
        }
        assert!(clearing > 0 && sweeping > 0, "raffiche {clearing}, onde {sweeping}");
    }

    #[test]
    fn the_cells_kept_in_step_are_those_of_the_game_rebuilt_from_nothing() {
        use crate::look::field_cells;
        use hirahira_core::{Buttons, Game, Phase, Rules};
        let mut game = Game::new(Rules::default(), 7).unwrap();
        let moves =
            [Buttons::NONE, Buttons::LEFT, Buttons::RIGHT, Buttons::ROTATE_CLOCKWISE, Buttons::SOFT_DROP];
        let (mut random, mut cells, mut kept) = (54_321_u32, Cells::NEW, [Stack::EMPTY; CELLS]);
        let (mut different, mut still, mut blown) = (0, 0, 0);
        for _ in 0..20_000 {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            game.step(moves[(random >> 16) as usize % moves.len()]);
            let unblown = random >> 30 == 0;
            blown += usize::from(matches!(game.phase(), Phase::Clearing(_) | Phase::Sweeping));
            let mut rebuilt = [Stack::EMPTY; CELLS];
            field_cells(&game, |sprite, position| stack_cell(&mut rebuilt, sprite, position));
            if unblown {
                rebuilt = rebuilt.map(Stack::unblown);
            }
            let before = kept;
            let mut pending = [false; CELLS];
            let changed = cells.update(&game, unblown, &mut kept, &mut pending);
            assert_eq!(kept, rebuilt);
            assert!(changed || kept == before, "pile cambiate senza dirlo");
            for (index, (now, was)) in kept.iter().zip(&before).enumerate() {
                assert!(pending[index] || now == was, "pila {index} cambiata senza segno");
            }
            different += usize::from(changed);
            still += usize::from(!changed);
        }
        assert!(
            different > 1000 && still > 1000 && blown > 100,
            "cambiate {different}, ferme {still}, raffiche {blown}"
        );
    }

    #[test]
    fn a_settled_blossom_fills_its_cell() {
        let stacks = stacks(&[at(2, FIELD.y + 3 * CELL_HEIGHT, 0)]);
        assert_eq!(stacks[3 * COLUMNS + 2].layers().collect::<Vec<_>>(), [Layer { sprite: OPEN, dy: 0 }]);
        assert_eq!(stacks.iter().filter(|stack| **stack != Stack::EMPTY).count(), 1);
    }

    #[test]
    fn a_falling_blossom_touches_two_cells() {
        let stacks = stacks(&[at(0, FIELD.y + 5 * CELL_HEIGHT + 6, 0)]);
        assert_eq!(stacks[5 * COLUMNS].layers().next(), Some(Layer { sprite: OPEN, dy: 6 }));
        assert_eq!(stacks[6 * COLUMNS].layers().next(), Some(Layer { sprite: OPEN, dy: -34 }));
    }

    #[test]
    fn a_blossom_cut_above_the_field_keeps_its_true_top() {
        // Dodici righe sopra il campo: se ne vedono otto nella prima cella.
        let stacks = stacks(&[at(4, FIELD.y, 12)]);
        assert_eq!(stacks[4].layers().next(), Some(Layer { sprite: OPEN, dy: -12 }));
        assert_eq!(stacks.iter().filter(|stack| **stack != Stack::EMPTY).count(), 1);
    }

    #[test]
    fn sprites_outside_the_field_do_not_count() {
        let ema = Placed { sprite: OPEN, x: 410, y: 52, skip: 0 };
        let between = Placed { sprite: OPEN, x: FIELD.x, y: FIELD.y, skip: 0 };
        let below = at(0, FIELD.y + FIELD.height, 0);
        assert!(stacks(&[ema, between, below]).iter().all(|stack| *stack == Stack::EMPTY));
    }

    #[test]
    fn landing_squares_come_and_go_first_and_the_rest_waits_from_the_bottom() {
        let square = |place| Sprite::Outline { place };
        let mut stacks = [Stack::EMPTY; CELLS];
        for stack in stacks.iter_mut().take(10) {
            stack.push(Layer { sprite: OPEN, dy: 0 });
        }
        stacks[40].push(Layer { sprite: square(1), dy: 0 });
        stacks[41].push(Layer { sprite: square(2), dy: 0 });
        let mut composed = [Some(Stack::EMPTY); CELLS];
        // Un quadrato di prima, che se ne va.
        let mut old = Stack::EMPTY;
        old.push(Layer { sprite: square(3), dy: 0 });
        composed[30] = Some(old);
        let mut pending = [true; CELLS];
        let mut brought = Vec::new();
        assert_eq!(advance(&stacks, &mut composed, &mut pending, 2, |index| brought.push(index)), (3, 10));
        assert_eq!(brought, [30, 40, 41]);
        assert_eq!(
            (0..CELLS).filter(|&index| pending[index]).collect::<Vec<_>>(),
            (0..10).collect::<Vec<_>>(),
            "restano segnate solo le celle che aspettano"
        );
        assert_eq!(
            (composed[40], composed[41], composed[30]),
            (Some(stacks[40]), Some(stacks[41]), Some(Stack::EMPTY)),
            "tre celle di quadrati, anche oltre le due"
        );
        assert!((0..10).all(|index| composed[index] == Some(Stack::EMPTY)), "il resto aspetta");
        assert_eq!(advance(&stacks, &mut composed, &mut pending, 4, |_| {}), (4, 6));
        let done: Vec<usize> = (0..10).filter(|&index| composed[index] == Some(stacks[index])).collect();
        assert_eq!(done, [6, 7, 8, 9], "quattro celle, dal basso");
        assert_eq!(advance(&stacks, &mut composed, &mut pending, CELLS, |_| {}), (6, 0));
        assert!(composed.iter().zip(&stacks).all(|(have, want)| *have == Some(*want)));
        assert_eq!(advance(&stacks, &mut composed, &mut pending, CELLS, |_| {}), (0, 0), "niente da portare");
        assert!(pending.iter().all(|pending| !pending));
    }

    #[test]
    fn only_the_marked_cells_are_brought() {
        let mut stacks = [Stack::EMPTY; CELLS];
        stacks[3].push(Layer { sprite: OPEN, dy: 0 });
        stacks[4].push(Layer { sprite: OPEN, dy: 0 });
        let mut composed = [Some(Stack::EMPTY); CELLS];
        let mut pending = [false; CELLS];
        pending[4] = true;
        assert_eq!(advance(&stacks, &mut composed, &mut pending, CELLS, |_| {}), (1, 0));
        assert_eq!((composed[3], composed[4]), (Some(Stack::EMPTY), Some(stacks[4])));
    }

    #[test]
    fn blown_cells_wait_for_the_cells_of_the_game() {
        let blown = Sprite::Blown { place: Some(2) };
        let mut stacks = [Stack::EMPTY; CELLS];
        stacks[0].push(Layer { sprite: blown, dy: 0 });
        stacks[5].push(Layer { sprite: OPEN, dy: 0 });
        let mut was = Stack::EMPTY;
        was.push(Layer { sprite: blown, dy: 0 });
        let mut composed = [Some(Stack::EMPTY); CELLS];
        composed[9] = Some(was);
        let mut pending = [true; CELLS];
        advance(&stacks, &mut composed, &mut pending, 2, |_| {});
        assert_eq!(
            (composed[5], composed[9], composed[0]),
            (Some(stacks[5]), Some(Stack::EMPTY), Some(Stack::EMPTY))
        );
        advance(&stacks, &mut composed, &mut pending, 2, |_| {});
        assert_eq!(composed[0], Some(stacks[0]));
    }

    #[test]
    fn a_cell_takes_at_most_three_layers() {
        let mut stack = Stack::EMPTY;
        for dy in 0..5 {
            stack.push(Layer { sprite: OPEN, dy });
        }
        assert_eq!(stack.layers().count(), 3);
    }

    #[test]
    fn every_cell_row_is_three_whole_words_of_its_own() {
        assert_eq!((WORDS, CELL_WORDS), (18, 3));
        let spans: Vec<usize> = (0..COLUMNS).map(|column| Span::of(column).word).collect();
        assert_eq!(spans, [0, 3, 6, 9, 12, 15]);
    }

    /// Una tavola di prova di due celle: nella seconda, un fiore nella metà sinistra dalla quarta
    /// riga, nel colore 9; il resto trasparente.
    fn sheet() -> Vec<u8> {
        let mut pixels = vec![CLEAR; 2 * SIDE * SIDE];
        for y in 4..SIDE {
            for x in 0..SIDE / 2 {
                pixels[y * 2 * SIDE + SIDE + x] = 9;
            }
        }
        pixels
    }

    struct Sheet(Vec<u8>, [u8; 256]);

    impl Art for Sheet {
        fn tile(&self, sprite: Sprite) -> Option<Tile<'_>> {
            match sprite {
                Sprite::Blossom { .. } => {
                    Some(Tile::Pixels { pixels: &self.0[SIDE..], stride: 2 * SIDE, map: None })
                }
                Sprite::Blown { .. } => {
                    Some(Tile::Pixels { pixels: &self.0[SIDE..], stride: 2 * SIDE, map: Some(&self.1) })
                }
                Sprite::Outline { .. } => Some(Tile::Outline(5)),
                Sprite::Frost => None,
            }
        }
    }

    fn art() -> Sheet {
        let mut map: [u8; 256] = core::array::from_fn(|index| u8::try_from(index).unwrap());
        map[9] = 27;
        Sheet(sheet(), map)
    }

    fn background() -> Vec<u8> {
        (0..WIDTH * HEIGHT).map(|index| u8::try_from(32 + index % 32).unwrap()).collect()
    }

    #[test]
    #[allow(clippy::large_stack_arrays, reason = "il campo intero, solo nelle prove")]
    fn a_cell_is_the_painting_with_the_blossom_on_top() {
        let background = background();
        let mut field = Box::new(Field { pixels: [0; WIDTH * HEIGHT] });
        let stack = stacks(&[at(1, FIELD.y + 2 * CELL_HEIGHT, 0)])[2 * COLUMNS + 1];
        field.compose(2 * COLUMNS + 1, &stack, &background, WIDTH, &art());
        // Il fiore comincia 4 pixel dentro la cella.
        let at = |x: usize, y: usize| field.pixels[(2 * SIDE + y) * WIDTH + CELL_PIXELS + INSET + x];
        let under = |x: usize, y: usize| background[(2 * SIDE + y) * WIDTH + CELL_PIXELS + INSET + x];
        assert_eq!((at(0, 3), at(0, 4), at(19, 39), at(20, 39)), (under(0, 3), 9, 9, under(20, 39)));
        let left = (2 * SIDE + 4) * WIDTH + CELL_PIXELS + INSET - 1;
        assert_eq!(field.pixels[left], background[left], "a sinistra del fiore il dipinto");
        assert_eq!(field.pixels[0], 0, "le altre celle restano come sono");
    }

    #[test]
    #[allow(clippy::large_stack_arrays, reason = "il campo intero, solo nelle prove")]
    fn a_falling_blown_blossom_is_cut_by_its_cell_and_recoloured() {
        let background = background();
        let mut field = Box::new(Field { pixels: [0; WIDTH * HEIGHT] });
        let mut stack = Stack::EMPTY;
        stack.push(Layer { sprite: Sprite::Blown { place: Some(1) }, dy: -30 });
        field.compose(0, &stack, &background, WIDTH, &art());
        // Le righe 30–39 del fiore nelle righe 0–9 della cella, dalla colonna 4.
        assert_eq!(
            (field.pixels[INSET], field.pixels[9 * WIDTH + INSET], field.pixels[9 * WIDTH + INSET + 20]),
            (27, 27, background[9 * WIDTH + INSET + 20])
        );
        assert_eq!(field.pixels[10 * WIDTH + INSET], background[10 * WIDTH + INSET]);
        assert_eq!(field.pixels[0], background[0], "i 4 pixel a sinistra del fiore sono il dipinto");
        let mut stack = Stack::EMPTY;
        stack.push(Layer { sprite: Sprite::Outline { place: 0 }, dy: 0 });
        stack.push(Layer { sprite: Sprite::Frost, dy: 0 });
        field.compose(5, &stack, &background, WIDTH, &art());
        let row = &field.pixels[20 * WIDTH + 5 * CELL_PIXELS..20 * WIDTH + 6 * CELL_PIXELS];
        assert_eq!(
            row.iter().filter(|pixel| **pixel == 5).map(|_| 1).sum::<usize>(),
            4,
            "i due lati del quadrato, di due pixel"
        );
    }
}
