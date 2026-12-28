//! The field cell by cell: what is in every cell, and the field composed in our own memory.
//!
//! The field is composed in chunky, one byte per pixel, in Fast RAM: the painting underneath,
//! then the flowers from the season's sheet, with the transparent pixels ([`CLEAR`]) letting the
//! painting through. Only the changed cells are converted to planes ([`crate::planar`]) and
//! written into the buffer's Chip RAM.
//!
//! The cells are 48 pixels wide and 40 tall, and the field starts on a word: the row of a cell
//! fits in three whole words, its own only, from word [`Span::of`]. The flower, 40 × 40, sits in
//! the cell 4 pixels to the right of the edge ([`FLOWER_INSET`]).
//!
//! What to draw in a cell stays abstract ([`Stack`], [`Art`]): with the hardware sprites, what
//! stays here is the settled flowers, those the wind carries away, in the colours of the bloom,
//! and the squares of where the pair will land, in the empty cells.

use hirahira_core::{Board, Cell, CellMask, Column, Game, Pair, Phase, Position, Row};

#[cfg(test)]
use crate::formats::CLEAR;
use crate::gusts::Leans;
use crate::look::{Birth, CELL_HEIGHT, CELL_WIDTH, FLOWER, FLOWER_INSET, Frame, Sprite};
#[cfg(test)]
use crate::look::{FIELD, Placed, outline};
use crate::stems::{Stems, Stubs};

/// The visible columns and rows of the field.
pub const COLUMNS: usize = 6;
/// The visible rows.
pub const ROWS: usize = 12;
/// The visible cells, from the top, row by row.
pub const CELLS: usize = COLUMNS * ROWS;
/// The side of a flower, in pixels, and the height of a cell.
pub const SIDE: usize = FLOWER as usize;
/// The width of a cell.
pub const CELL_PIXELS: usize = CELL_WIDTH as usize;
/// Where the flower starts in the cell.
pub const INSET: usize = FLOWER_INSET as usize;
/// The width of the field.
pub const WIDTH: usize = COLUMNS * CELL_PIXELS;
/// The lines of the field.
pub const HEIGHT: usize = ROWS * CELL_HEIGHT as usize;
/// The words of a field line in a plane: 288 pixels fit in 18 words.
#[cfg(test)]
pub const WORDS: usize = WIDTH / 16;
/// The words of a cell line.
pub const CELL_WORDS: usize = CELL_PIXELS / 16;

const _: () = assert!(CELL_HEIGHT as usize == SIDE && CELL_PIXELS % 16 == 0 && INSET + SIDE <= CELL_PIXELS);

/// A sprite in a cell: `dy` lines below the top of the cell, negative too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layer {
    /// What.
    pub sprite: Sprite,
    /// Where, relative to the top of the cell: from −19 to 19.
    pub dy: i8,
}

/// The sprites of a cell, from the bottom up: at most one settled flower or a ghost, and the
/// two flowers of the falling pair.
///
/// Beside the layers there is their code, one per layer and 0 if empty: the drawing compares
/// every cell twice per field, and on the Amiga comparing the layers, all made of bytes, cost a
/// call and dozens of byte reads per cell. The codes are compared with three longs, and
/// the half stems with one.
#[derive(Clone, Copy, Debug, Default, Eq)]
pub struct Stack {
    codes: [u32; 3],
    /// The half stems under the layers.
    stubs: Stubs,
    layers: [Option<Layer>; 3],
}

impl PartialEq for Stack {
    fn eq(&self, other: &Self) -> bool {
        let (mine, theirs) = (&self.codes, &other.codes);
        mine[0] == theirs[0] && mine[1] == theirs[1] && mine[2] == theirs[2] && self.stubs == other.stubs
    }
}

/// The code of a layer, different for different layers and never 0: the kind of sprite, the
/// place, the frame and `dy`, one byte each.
const fn code(layer: Layer) -> u32 {
    let (kind, place, frame) = match layer.sprite {
        Sprite::Blossom { place, frame } => (1, place, frame as u8),
        Sprite::Frost => (2, 0, 0),
        Sprite::Blown { place: Some(place) } => (3, place, 0),
        Sprite::Blown { place: None } => (4, 0, 0),
        Sprite::Outline { place } => (5, place, 0),
        Sprite::Rare { birth } => (6, 0, birth as u8),
        Sprite::BlownRare => (7, 0, 0),
    };
    u32::from_be_bytes([kind, place, frame, layer.dy.cast_unsigned()])
}

/// Where the code of the first layer has how far its flower leans: four bits, above the frame's.
const LEAN_SHIFT: u32 = 12;
const LEAN: u32 = 15 << LEAN_SHIFT;

impl Stack {
    /// An empty cell.
    pub const EMPTY: Self = Self { codes: [0; 3], stubs: 0, layers: [None; 3] };

    /// Becomes empty again, in place: on the Amiga assigning [`Stack::EMPTY`] goes through
    /// `memcpy`.
    pub fn clear(&mut self) {
        for (code, layer) in self.codes.iter_mut().zip(&mut self.layers) {
            *code = 0;
            *layer = None;
        }
        self.stubs = 0;
    }

    fn push(&mut self, layer: Layer) {
        if let Some(index) = self.layers.iter().position(Option::is_none) {
            self.layers[index] = Some(layer);
            self.codes[index] = code(layer);
        }
    }

    /// The sprites, in the order in which they are drawn.
    pub fn layers(&self) -> impl Iterator<Item = Layer> + '_ {
        self.layers.iter().flatten().copied()
    }

    /// The half stems under the flower.
    #[must_use]
    pub const fn stubs(&self) -> Stubs {
        self.stubs
    }

    /// The same cell with its flower leaning.
    #[cfg(test)]
    #[must_use]
    pub fn leaning(mut self, lean: i8) -> Self {
        self.bend(lean);
        self
    }

    /// How far the top of the flower leans, in pixels, to the right if positive.
    #[must_use]
    pub const fn lean(&self) -> i8 {
        #[allow(clippy::cast_possible_truncation, reason = "four bits, with their sign")]
        let lean = ((self.codes[0] >> LEAN_SHIFT) << 4) as u8;
        lean.cast_signed() >> 4
    }

    /// Whether the wind bends its flower: the open ones; a frozen bud stays stiff.
    fn bends(&self) -> bool {
        matches!(self.layers[0], Some(Layer { sprite: Sprite::Blossom { .. } | Sprite::Rare { .. }, .. }))
    }

    /// The flower, the first layer, leans by `lean` pixels in a gust ([`crate::gusts`]).
    fn bend(&mut self, lean: i8) {
        self.codes[0] = self.codes[0] & !LEAN | u32::from(lean.cast_unsigned() & 15) << LEAN_SHIFT;
    }

    /// Whether it is the same cell but for its stems and for how far its flower leans.
    fn alike(&self, other: &Self) -> bool {
        (self.codes[0] ^ other.codes[0]) & !LEAN == 0 && self.codes[1..] == other.codes[1..]
    }

    /// True if the cell holds a flower carried away by the wind, in the colours of the bloom.
    #[must_use]
    pub fn is_blown(&self) -> bool {
        self.layers().any(|layer| matches!(layer.sprite, Sprite::Blown { .. } | Sprite::BlownRare))
    }

    /// The same cell with the blown flowers still at rest and in their own colours: until the
    /// colours of the bloom are ready.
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

/// The sprite with the blown flower still at rest and in its own colours.
const fn unblown(sprite: Sprite) -> Sprite {
    match sprite {
        Sprite::Blown { place: Some(place) } => Sprite::Blossom { place, frame: Frame::Open },
        Sprite::Blown { place: None } => Sprite::Frost,
        Sprite::BlownRare => Sprite::Rare { birth: Birth::Open },
        sprite => sprite,
    }
}

/// How a flower the wind carries away is drawn, in the cascade of its gust (ADR 0032): the same
/// for the other cells, which it does not touch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wind {
    /// Still at rest and in its own colours: the wind has not reached it yet, or the colours of
    /// the bloom are not ready.
    #[default]
    Rest,
    /// Lit up, in the colours of the bloom.
    Lit,
    /// Burst into petals: the painting shows through.
    Gone,
}

/// The cells of the core's field, including those of the hidden row.
pub const GAME_CELLS: usize = hirahira_core::COLUMNS as usize * hirahira_core::ROWS as usize;

const _: () = assert!(
    size_of::<Cell>() == 1 && size_of::<Board>() == GAME_CELLS && hirahira_core::COLUMNS as usize == COLUMNS
);

/// The core's field as bytes, one per cell, in the order of the cells: from the bottom, row by
/// row, from the left. Comparing it like this is a loop of a few bytes of code, which on the
/// 68020 fits in the instruction cache.
fn bytes(board: &Board) -> &[u8; GAME_CELLS] {
    // SAFETY: the field is as big as its cells, one byte each (above): no padding bytes, so all
    // of them are initialised, and no `u8` value is wrong.
    unsafe { &*core::ptr::from_ref(board).cast::<[u8; GAME_CELLS]>() }
}

/// An empty cell in those bytes.
// SAFETY: a cell is one initialised byte (above).
const EMPTY: u8 = unsafe { core::mem::transmute::<Cell, u8>(Cell::Empty) };
/// A rare blossom in those bytes.
// SAFETY: a cell is one initialised byte (above).
const RARE: u8 = unsafe { core::mem::transmute::<Cell, u8>(Cell::Rare) };

/// The cell on the screen, from the top left, of core cell `at`, from the bottom; none if it is above the field.
fn on_screen(at: usize) -> Option<usize> {
    (ROWS - 1).checked_sub(at / COLUMNS).map(|row| row * COLUMNS + at % COLUMNS)
}

/// The stacks of the game's cells ([`crate::look::field_cells`] with [`stack_cell`], and the
/// flowers the wind carries away as their [`Wind`] says) kept in step: only those of the core
/// cells that change and of the landing squares that move are rebuilt. On the stock A1200 reading the
/// game cell by cell cost 2 ms, and the cells changed in two draws out of three, often only for
/// the squares that follow the pair.
#[derive(Clone, Copy, Debug)]
pub struct Cells {
    /// Whether the stacks already belong to a game: at the start they are all built.
    known: bool,
    /// The core's field of the last time, as bytes ([`bytes`]).
    board: [u8; GAME_CELLS],
    /// The cells the wind carries away, if the phase has them, and whether it is the wave
    /// sweeping the field.
    wind: (Option<CellMask>, bool),
    /// How each core cell the wind carries away is drawn.
    winds: [Wind; GAME_CELLS],
    /// When a flower last arrived in each core cell, in [`Cells::update`] calls that found the
    /// field changed: the cell that completed a group is where a clear starts.
    landed: [u32; GAME_CELLS],
    changes: u32,
    /// The falling pair, and the landing squares that are seen: the core cell and the layer. The
    /// squares depend only on the pair and the field, and finding them cost as much as rebuilding
    /// a stack.
    pair: Option<Pair>,
    outlines: [Option<(usize, Layer)>; 2],
    /// The stems between equal neighbours, and whether the field changed since they followed it.
    stems: Stems,
    stems_due: bool,
    /// The rare blossom being born, as on the desktop at most one: its core cell, which follows it
    /// while it falls, the tick it was born at and what it shows.
    newborn: Option<(usize, u32, Birth)>,
    /// Where one has just been born, until the game takes it ([`Cells::born`]), and whether there is any in the field.
    born: Option<usize>,
    rares: bool,
    /// The core cell of the flower at the top of each column, as the last gust found it.
    tops: [Option<usize>; COLUMNS],
}

impl Cells {
    /// No game yet: the stacks are all built the first time.
    pub const NEW: Self = Self {
        known: false,
        board: [0; GAME_CELLS],
        wind: (None, false),
        winds: [Wind::Rest; GAME_CELLS],
        landed: [0; GAME_CELLS],
        changes: 0,
        pair: None,
        outlines: [None; 2],
        stems: Stems::NEW,
        stems_due: true,
        newborn: None,
        born: None,
        rares: false,
        tops: [None; COLUMNS],
    };

    /// The cell on the screen, from the top left, where a rare blossom has just been born: once.
    pub fn born(&mut self) -> Option<usize> {
        self.born.take().and_then(on_screen)
    }

    /// The cell on the screen, from the top left, of the rare blossom that is opening: it may fall meanwhile.
    #[must_use]
    pub fn opening(&self) -> Option<usize> {
        self.newborn.and_then(|(at, ..)| on_screen(at))
    }

    /// Whether there is a rare blossom in the field.
    #[must_use]
    pub const fn rares(&self) -> bool {
        self.rares
    }

    /// Brings `stacks`, which were those of the last call, to the game `game`, with the flowers
    /// the wind carries away as `winds` says, core cell by core cell, and with the stems at
    /// `clock` ([`Stems::advance`]), and marks the rebuilt stacks in `pending`. True if there is any.
    ///
    /// While the wind blows the stems stay as they are, and a cell loses its halves when its flower
    /// lights up: taking them away at once would redraw every cell once more.
    pub fn update(
        &mut self,
        game: &Game,
        winds: &[Wind; GAME_CELLS],
        clock: (u32, bool),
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
        let all = !self.known || wind != self.wind;
        let moved = outlines != self.outlines;
        let same_winds = *winds == self.winds;
        self.stems_due |= !same_board;
        let grown = wind == (None, false)
            && self.stems.advance(core::mem::take(&mut self.stems_due).then_some(game.board()), clock);
        let (opened, was) = self.open_rare(board, same_board, clock.0);
        if !all && !moved && same_board && same_winds && !grown && !opened {
            self.pair = pair;
            return false;
        }
        let (stems, newborn) = (&self.stems, self.newborn);
        let mut restack = |at: usize| {
            let birth = newborn.filter(|(cell, ..)| *cell == at).map_or(Birth::Open, |(.., birth)| birth);
            let still = (winds[at], stems.stubs(at), birth);
            if let Some(index) = restack(game, &phase, still, &outlines, at, stacks) {
                pending[index] = true;
            }
        };
        if !same_board {
            self.changes = self.changes.wrapping_add(1);
            self.rares = game.rules().rare != 0 && board.contains(&RARE);
        }
        for at in 0..ROWS * COLUMNS {
            let arrived = !same_board && board[at] != self.board[at];
            if arrived {
                self.landed[at] = self.changes;
            }
            let grown = grown && stems.touched[at];
            if all || arrived || grown || (!same_winds && winds[at] != self.winds[at]) {
                restack(at);
            }
        }
        if moved {
            for &(at, _) in self.outlines.iter().chain(&outlines).flatten() {
                restack(at);
            }
        }
        if opened {
            for (at, ..) in [was, newborn].into_iter().flatten() {
                restack(at);
            }
        }
        if grown {
            self.stems.touched = [false; GAME_CELLS];
        }
        self.known = true;
        self.board = *board;
        self.wind = wind;
        self.winds = *winds;
        self.pair = pair;
        self.outlines = outlines;
        true
    }

    /// The flowers at the top of the columns bend by `leans`, in `stacks`, already those of the game's
    /// field, and those that no longer are at the top stand up; the cells that changed are marked in
    /// `pending`. True if there is any. Only while a gust crosses the field, and once after it.
    #[inline(never)]
    #[cfg_attr(target_arch = "m68k", optimize(size))]
    pub fn bend(&mut self, leans: Leans, stacks: &mut [Stack; CELLS], pending: &mut [bool; CELLS]) -> bool {
        let mut any = false;
        let mut bend = |at: usize, lean: i8| {
            if let Some(index) = on_screen(at)
                && stacks[index].lean() != lean
                && stacks[index].bends()
            {
                stacks[index].bend(lean);
                pending[index] = true;
                any = true;
            }
        };
        for (column, was) in self.tops.iter_mut().enumerate() {
            let top = (0..ROWS).rev().map(|row| row * COLUMNS + column).find(|&at| self.board[at] != EMPTY);
            if *was != top {
                if let Some(at) = *was {
                    bend(at, 0);
                }
                *was = top;
            }
            if let Some(at) = top {
                bend(at, leans.of(column));
            }
        }
        any
    }

    /// Follows the rare blossom being born, on the field `after` at tick `now`: whether what it shows
    /// changed, and what it was before.
    fn open_rare(
        &mut self,
        after: &[u8; GAME_CELLS],
        same_board: bool,
        now: u32,
    ) -> (bool, Option<(usize, u32, Birth)>) {
        let was = self.newborn;
        if !same_board && self.known {
            let before = &self.board;
            let above = |at: usize| before.get(at + COLUMNS) == Some(&RARE);
            // It appears where there was something else, and not because one above it fell.
            let arrived = |at: usize| after[at] == RARE && before[at] != RARE;
            if let Some(at) = (0..ROWS * COLUMNS).find(|&at| arrived(at) && !above(at)) {
                self.newborn = Some((at, now, Birth::Bud));
                self.born = Some(at);
            } else if let Some((at, ..)) = &mut self.newborn
                && after[*at] != RARE
                && at.checked_sub(COLUMNS).is_some_and(arrived)
            {
                *at -= COLUMNS;
            }
        }
        if let Some((_, born, birth)) = &mut self.newborn {
            *birth = Birth::at(now.wrapping_sub(*born));
            if *birth == Birth::Open {
                self.newborn = None;
            }
        }
        (self.newborn != was, was)
    }

    /// The cell of `mask` where a flower arrived last, as the desktop's presenter finds where a
    /// clear starts; between cells where flowers arrived together the lowest on the left. None if
    /// the mask is empty.
    #[must_use]
    pub fn origin(&self, mask: &CellMask) -> Option<Position> {
        let mut origin: Option<Position> = None;
        for position in Position::all().filter(|position| mask.contains(*position)) {
            let later =
                |origin: Position| self.landed[game_index(position)] > self.landed[game_index(origin)];
            if origin.is_none_or(later) {
                origin = Some(position);
            }
        }
        origin
    }
}

/// Rebuilds the stack of core cell `at`, if it is seen: the settled flower with its half
/// stems and the landing squares. The rebuilt stack.
fn restack(
    game: &Game,
    phase: &Phase,
    (wind, stubs, birth): (Wind, Stubs, Birth),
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
    match crate::look::settled(phase, position, game.board().cell(position)) {
        Some(sprite @ (Sprite::Blown { .. } | Sprite::BlownRare)) => match wind {
            Wind::Rest => {
                stack.stubs = stubs;
                stack.push(Layer { sprite: unblown(sprite), dy: 0 });
            }
            Wind::Lit => stack.push(Layer { sprite, dy: 0 }),
            Wind::Gone => {}
        },
        Some(Sprite::Rare { .. }) => stack.push(Layer { sprite: Sprite::Rare { birth }, dy: 0 }),
        Some(sprite) => {
            stack.stubs = stubs;
            stack.push(Layer { sprite, dy: 0 });
        }
        None => {}
    }
    for &(_, layer) in outlines.iter().flatten().filter(|(index, _)| *index == at) {
        stack.push(layer);
    }
    Some(index)
}

/// The core cell of `position`.
fn game_index(position: Position) -> usize {
    usize::from(position.row.index()) * COLUMNS + usize::from(position.column.index())
}

/// The stack of cell `position`, if it is seen: as in [`stack_cell`].
fn index(position: Position) -> Option<usize> {
    let row = usize::from(position.row.index());
    (row < ROWS).then(|| (ROWS - 1 - row) * COLUMNS + usize::from(position.column.index()))
}

fn as_u8(value: usize) -> Option<u8> {
    u8::try_from(value).ok()
}

/// What is in every visible cell, from the sprites of the frame: those outside the field, like
/// the previews of the ema, do not count.
#[cfg(test)]
#[must_use]
pub fn stacks(sprites: &[Placed]) -> [Stack; CELLS] {
    let mut stacks = [Stack::EMPTY; CELLS];
    stacks_into(sprites, &mut stacks);
    stacks
}

/// Puts `sprite` into the stack of cell `position`, at rest: like [`stacks_into`] for a cell
/// sprite with no drop ([`crate::look::field_cells`]), without going through screen
/// coordinates. The hidden cells above the field have no stack.
#[cfg(test)]
pub fn stack_cell(stacks: &mut [Stack; CELLS], sprite: Sprite, position: Position) {
    if let Some(at) = index(position) {
        stacks[at].push(Layer { sprite, dy: 0 });
    }
}

/// Like [`stacks`], into `stacks`: on the Amiga a returned array is copied with `memcpy`.
#[cfg(test)]
pub fn stacks_into(sprites: &[Placed], stacks: &mut [Stack; CELLS]) {
    stacks.iter_mut().for_each(Stack::clear);
    for placed in sprites {
        let column = placed.x - FLOWER_INSET - FIELD.x;
        if !(0..FIELD.width).contains(&column) || column % CELL_WIDTH != 0 {
            continue;
        }
        let column = usize::try_from(column / CELL_WIDTH).unwrap_or(0);
        // The true top of the sprite, before the cut above the field.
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

/// The most cells redrawn in a frame only for a stem that grows: it can wait a frame unseen, and on
/// the stock A1200 all of them at once ran past the field.
const STEMS_PER_FRAME: usize = 1;
/// The other cells of a frame beyond which no stem grows in it.
const STEMS_BESIDE: usize = 1;

/// Whether a half stem of `have` is gone in `want`: the other half is no longer there either, and it
/// must not hang alone.
fn lost(have: Stubs, want: Stubs) -> bool {
    have.to_le_bytes().into_iter().zip(want.to_le_bytes()).any(|(have, want)| have > want)
}

/// Brings the cells of `composed`, what is in the frame being drawn, towards `stacks`, what
/// should be there, at most `budget` cells. First, always, even beyond that, the cells where a
/// landing square appears or goes away: so the square follows the pair in the very frame in
/// which it changes column or lands. Then, within the rest, the cells that change for the game,
/// from the bottom, those that go back to the painting after the bloom, and those that go into
/// the colours of the bloom, from the top, like a wave; last those where only a stem grew or a gust bends the flower, at most
/// [`STEMS_PER_FRAME`].
///
/// It looks only at the cells marked in `pending`, the only ones that can differ, and clears the
/// mark on those it brings or that are already equal: on the stock A1200 comparing all the cells
/// at every draw cost almost a millisecond. For every cell brought it calls `brought`.
///
/// How many cells it brought and how many are still different: with no cells brought the draw
/// has nothing new, and with no cells left there is no need to compare again until `stacks`
/// changes.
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
                match have {
                    Some(have) if have.is_blown() => 1,
                    Some(have) if have.alike(want) && !lost(have.stubs, want.stubs) => 4,
                    _ => 0,
                }
            };
            changed[count] = (u8::try_from(index).unwrap_or(0), class);
            count += 1;
        }
    }
    let changed = &changed[..count];
    let class = |wanted: u8| move |&&(_, class): &&(u8, u8)| class == wanted;
    let whole = budget >= CELLS;
    let budget = budget.saturating_sub(changed.iter().filter(class(3)).count());
    let rest = changed
        .iter()
        .rev()
        .filter(class(0))
        .chain(changed.iter().filter(class(1)))
        .chain(changed.iter().filter(class(2)))
        .take(budget);
    let busy = changed.iter().filter(|(_, class)| *class != 4).count();
    let stems = match busy {
        _ if whole => CELLS,
        ..=STEMS_BESIDE => STEMS_PER_FRAME,
        _ => 0,
    };
    let rest = rest.chain(changed.iter().filter(class(4)).take(stems));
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

/// Where the line of a cell is in the field's words: the first of its three words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    /// The first word, from the left.
    pub word: usize,
}

impl Span {
    /// Column `column` of the field.
    #[must_use]
    pub const fn of(column: usize) -> Self {
        Self { word: column * CELL_WORDS }
    }
}

/// A sprite ready to compose.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub enum Tile<'a> {
    /// The pixels of a sheet, from the corner, with the stride between lines and, if there is
    /// one, the table that changes the colours: [`CLEAR`] is transparent.
    Pixels {
        /// The pixels from the top left corner.
        pixels: &'a [u8],
        /// The stride between one line and the next.
        stride: usize,
        /// From colour to colour, for the bloom.
        map: Option<&'a [u8; 256]>,
    },
    /// The square of where a flower will land ([`outline`]), in one colour.
    Outline(u8),
}

#[cfg(test)]
impl Tile<'_> {
    /// The colour of pixel (`x`, `y`) of the cell, or nothing if it is transparent.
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

/// The sheets of the sprites.
#[cfg(test)]
pub trait Art {
    /// The sprite ready, if there is one.
    fn tile(&self, sprite: Sprite) -> Option<Tile<'_>>;
}

/// The composed field, in chunky: 288 × 480.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
#[repr(C, align(4))]
pub struct Field {
    /// The pixels, line by line.
    pub pixels: [u8; WIDTH * HEIGHT],
}

#[cfg(test)]
impl Field {
    /// Composes cell `index`: on top of the painting `background`, with the corner of the field
    /// at its start and lines `stride` long, the sprites of the stack. It touches only the
    /// pixels of the cell.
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
                let lean = if dy == 0 { stack.lean() } else { 0 };
                let mut below = 0;
                let strip = crate::gusts::strips(lean).iter().position(|&rows| {
                    below += usize::from(rows);
                    y < below
                });
                let shift = crate::gusts::shift(lean, strip.unwrap_or(0));
                let lean = isize::from(shift.cast_signed()) - INSET.cast_signed();
                let start = (corner + y * WIDTH).wrapping_add_signed(lean);
                let target = &mut self.pixels[start..start + SIDE];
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
            Layer { sprite: Sprite::Rare { birth: Birth::Open }, dy: 0 },
            Layer { sprite: Sprite::Rare { birth: Birth::Bud }, dy: 0 },
            Layer { sprite: Sprite::BlownRare, dy: 0 },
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
        assert_eq!(stack(&layers[10..]).unblown(), stack(&layers[8..9]), "a rare blossom blown is open");
        assert!(stack(&layers[10..]).is_blown());
    }

    #[test]
    fn a_rare_blossom_is_born_in_bud_and_opens_also_while_it_falls() {
        let mut cells = Cells { known: true, ..Cells::NEW };
        let mut step = |rares: &[usize], now: u32| {
            let mut board = [0; GAME_CELLS];
            rares.iter().for_each(|&at| board[at] = RARE);
            let same = board == cells.board;
            let changed = cells.open_rare(&board, same, now).0;
            cells.board = board;
            (changed, cells.newborn.map(|(at, _, birth)| (at, birth)))
        };
        assert_eq!(step(&[14], 100), (true, Some((14, Birth::Bud))));
        assert_eq!(step(&[14], 102), (false, Some((14, Birth::Bud))));
        assert_eq!(step(&[8], 105), (true, Some((8, Birth::Bud))), "a row below, still in bud");
        assert_eq!(step(&[2], 107), (true, Some((2, Birth::Opening))));
        assert_eq!(step(&[2], 112), (true, None), "open");
        assert_eq!(step(&[2, 20], 200), (true, Some((20, Birth::Bud))), "only the new one");
        assert_eq!(step(&[2, 14], 230), (true, None));
        assert_eq!(step(&[2, 8], 235), (false, None), "an open one that falls is not born again");
    }

    #[test]
    fn the_sparkle_finds_the_rare_blossom_where_it_is_born_once_and_follows_it_down() {
        let mut cells = Cells { known: true, ..Cells::NEW };
        let mut step = |at: usize, now: u32| {
            let mut board = [0; GAME_CELLS];
            board[at] = RARE;
            let same = board == cells.board;
            cells.open_rare(&board, same, now);
            cells.board = board;
            (cells.born(), cells.opening())
        };
        // Column 2 of the third row from the bottom: on the screen the rows go down from the top.
        let cell = |up: usize| (ROWS - 1 - up) * COLUMNS + 2;
        assert_eq!(step(2 * COLUMNS + 2, 100), (Some(cell(2)), Some(cell(2))));
        assert_eq!(step(COLUMNS + 2, 105), (None, Some(cell(1))));
        assert_eq!(step(2, 110), (None, Some(cell(0))));
        assert_eq!(step(2, 140), (None, None), "open");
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
        assert!(clearing > 0 && sweeping > 0, "bursts {clearing}, waves {sweeping}");
    }

    #[test]
    fn the_cells_kept_in_step_are_those_of_the_game_rebuilt_from_nothing() {
        use crate::look::field_cells;
        use hirahira_core::{Buttons, Game, Phase, Rules};
        let mut game = Game::new(Rules::default(), 7).unwrap();
        let moves =
            [Buttons::NONE, Buttons::LEFT, Buttons::RIGHT, Buttons::ROTATE_CLOCKWISE, Buttons::SOFT_DROP];
        let (mut random, mut cells, mut kept) = (54_321_u32, Cells::NEW, [Stack::EMPTY; CELLS]);
        let (mut different, mut still, mut blown, mut origins) = (0, 0, 0, 0);
        let (mut stemmed, mut leaning) = (0, 0);
        for tick in 0..20_000 {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            game.step(moves[(random >> 16) as usize % moves.len()]);
            // Each cell at rest, lit or gone, the same for many ticks in a row.
            let winds: [Wind; GAME_CELLS] = core::array::from_fn(|at| {
                [Wind::Rest, Wind::Lit, Wind::Gone][(random >> 28) as usize * (at + 1) % 7 % 3]
            });
            blown += usize::from(matches!(game.phase(), Phase::Clearing(_) | Phase::Sweeping));
            let mut rebuilt = [Stack::EMPTY; CELLS];
            field_cells(&game, |sprite, position| {
                let at = game_index(position);
                let sprite = match (sprite, winds[at]) {
                    (Sprite::Blown { .. }, Wind::Gone) => return,
                    (Sprite::Blown { .. }, Wind::Rest) => unblown(sprite),
                    _ => sprite,
                };
                stack_cell(&mut rebuilt, sprite, position);
            });
            let before = kept;
            let mut pending = [false; CELLS];
            // A gust now and then, also while the game has its own.
            let leans = crate::gusts::leans(tick % 1000);
            let mut changed = cells.update(&game, &winds, (tick, true), &mut kept, &mut pending);
            // The game's own gust holds the garden's.
            let held = matches!(game.phase(), Phase::Clearing(_) | Phase::Sweeping);
            changed |= !held && cells.bend(leans, &mut kept, &mut pending);
            // The stems are checked on their own (`stems.rs`): here, that every stack at rest has them.
            for (position, at) in Position::all().map(|position| (position, game_index(position))) {
                let Some(index) = index(position) else { continue };
                let rest = !game.board().is_free(position) && !kept[index].is_blown();
                let gone = kept[index].layers().count() == 0;
                let stubs = if rest && !gone { cells.stems.stubs(at) } else { 0 };
                assert_eq!(kept[index].stubs, stubs, "cell {at} at {tick}");
                stemmed += usize::from(stubs != 0);
                rebuilt[index].stubs = stubs;
                let bends = matches!(
                    crate::look::settled(&game.phase(), position, game.board().cell(position)),
                    Some(Sprite::Blossom { .. } | Sprite::Rare { .. })
                );
                let column = usize::from(position.column.index());
                let mut above = (at + COLUMNS..ROWS * COLUMNS).step_by(COLUMNS);
                let top = above.all(|above| bytes(game.board())[above] == EMPTY);
                let lean = match (held, bends && top) {
                    (true, _) => kept[index].lean(),
                    (false, true) => leans.of(column),
                    (false, false) => 0,
                };
                rebuilt[index].bend(lean);
                leaning += usize::from(lean != 0);
            }
            assert_eq!(kept, rebuilt);
            assert!(changed || kept == before, "stacks changed without saying so");
            for (index, (now, was)) in kept.iter().zip(&before).enumerate() {
                assert!(pending[index] || now == was, "stack {index} changed without a mark");
            }
            different += usize::from(changed);
            still += usize::from(!changed);
            // A clear starts where a flower arrived last.
            if let Phase::Clearing(mask) = game.phase() {
                let origin = cells.origin(&mask).unwrap();
                let landed = |position: Position| cells.landed[game_index(position)];
                assert!(mask.contains(origin));
                assert!(
                    Position::all()
                        .filter(|position| mask.contains(*position))
                        .all(|p| landed(p) <= landed(origin))
                );
                origins +=
                    usize::from(Some(origin) != Position::all().find(|position| mask.contains(*position)));
            }
        }
        assert!(stemmed > 1000 && leaning > 1000, "{stemmed} {leaning}");
        assert!(origins > 10, "clears that do not start from the first cell: {origins}");
        assert_eq!(Cells::NEW.origin(&CellMask::default()), None);
        assert!(
            different > 1000 && still > 1000 && blown > 100,
            "changed {different}, still {still}, bursts {blown}"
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
        // Twelve lines above the field: eight of them are seen in the first cell.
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
        // A square from before, which goes away.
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
            "only the cells that wait stay marked"
        );
        assert_eq!(
            (composed[40], composed[41], composed[30]),
            (Some(stacks[40]), Some(stacks[41]), Some(Stack::EMPTY)),
            "three cells of squares, even beyond the two"
        );
        assert!((0..10).all(|index| composed[index] == Some(Stack::EMPTY)), "the rest waits");
        assert_eq!(advance(&stacks, &mut composed, &mut pending, 4, |_| {}), (4, 6));
        let done: Vec<usize> = (0..10).filter(|&index| composed[index] == Some(stacks[index])).collect();
        assert_eq!(done, [6, 7, 8, 9], "four cells, from the bottom");
        assert_eq!(advance(&stacks, &mut composed, &mut pending, CELLS, |_| {}), (6, 0));
        assert!(composed.iter().zip(&stacks).all(|(have, want)| *have == Some(*want)));
        assert_eq!(advance(&stacks, &mut composed, &mut pending, CELLS, |_| {}), (0, 0), "nothing to bring");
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
    fn a_stem_grows_a_cell_at_a_time_when_little_else_is_drawn_and_goes_at_once() {
        let flower = Layer { sprite: OPEN, dy: 0 };
        let cell = |stubs: Stubs| {
            let mut stack = Stack::EMPTY;
            stack.push(flower);
            stack.stubs = stubs;
            stack
        };
        let mut stacks = [cell(0); CELLS];
        let mut composed = stacks.map(Some);
        for index in [3, 4, 5] {
            stacks[index] = cell(1);
        }
        let mut pending = [true; CELLS];
        assert_eq!(advance(&stacks, &mut composed, &mut pending, 6, |_| {}), (1, 2), "one cell");
        // Two other cells: the stems wait.
        composed[60] = Some(Stack::EMPTY);
        composed[61] = Some(Stack::EMPTY);
        pending[60] = true;
        pending[61] = true;
        let mut brought = Vec::new();
        assert_eq!(advance(&stacks, &mut composed, &mut pending, 6, |index| brought.push(index)), (2, 2));
        assert_eq!(brought, [61, 60]);
        assert_eq!(advance(&stacks, &mut composed, &mut pending, CELLS, |_| {}), (2, 0), "the whole field");
        // The halves that go do not wait.
        for index in [3, 4, 5] {
            stacks[index] = cell(0);
            pending[index] = true;
        }
        assert_eq!(advance(&stacks, &mut composed, &mut pending, 6, |_| {}), (3, 0));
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

    /// A test sheet of two cells: in the second, a flower in the left half from the fourth line,
    /// in colour 9; the rest transparent.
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
                Sprite::Blown { .. } | Sprite::BlownRare => {
                    Some(Tile::Pixels { pixels: &self.0[SIDE..], stride: 2 * SIDE, map: Some(&self.1) })
                }
                Sprite::Outline { .. } => Some(Tile::Outline(5)),
                Sprite::Frost | Sprite::Rare { .. } => None,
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
    #[allow(clippy::large_stack_arrays, reason = "the whole field, only in the tests")]
    fn a_cell_is_the_painting_with_the_blossom_on_top() {
        let background = background();
        let mut field = Box::new(Field { pixels: [0; WIDTH * HEIGHT] });
        let stack = stacks(&[at(1, FIELD.y + 2 * CELL_HEIGHT, 0)])[2 * COLUMNS + 1];
        field.compose(2 * COLUMNS + 1, &stack, &background, WIDTH, &art());
        // The flower starts 4 pixels inside the cell.
        let at = |x: usize, y: usize| field.pixels[(2 * SIDE + y) * WIDTH + CELL_PIXELS + INSET + x];
        let under = |x: usize, y: usize| background[(2 * SIDE + y) * WIDTH + CELL_PIXELS + INSET + x];
        assert_eq!((at(0, 3), at(0, 4), at(19, 39), at(20, 39)), (under(0, 3), 9, 9, under(20, 39)));
        let left = (2 * SIDE + 4) * WIDTH + CELL_PIXELS + INSET - 1;
        assert_eq!(field.pixels[left], background[left], "left of the flower, the painting");
        assert_eq!(field.pixels[0], 0, "the other cells stay as they are");
    }

    #[test]
    #[allow(clippy::large_stack_arrays, reason = "the whole field, only in the tests")]
    fn a_falling_blown_blossom_is_cut_by_its_cell_and_recoloured() {
        let background = background();
        let mut field = Box::new(Field { pixels: [0; WIDTH * HEIGHT] });
        let mut stack = Stack::EMPTY;
        stack.push(Layer { sprite: Sprite::Blown { place: Some(1) }, dy: -30 });
        field.compose(0, &stack, &background, WIDTH, &art());
        // Lines 30–39 of the flower in lines 0–9 of the cell, from column 4.
        assert_eq!(
            (field.pixels[INSET], field.pixels[9 * WIDTH + INSET], field.pixels[9 * WIDTH + INSET + 20]),
            (27, 27, background[9 * WIDTH + INSET + 20])
        );
        assert_eq!(field.pixels[10 * WIDTH + INSET], background[10 * WIDTH + INSET]);
        assert_eq!(field.pixels[0], background[0], "the 4 pixels left of the flower are the painting");
        let mut stack = Stack::EMPTY;
        stack.push(Layer { sprite: Sprite::Outline { place: 0 }, dy: 0 });
        stack.push(Layer { sprite: Sprite::Frost, dy: 0 });
        field.compose(5, &stack, &background, WIDTH, &art());
        let row = &field.pixels[20 * WIDTH + 5 * CELL_PIXELS..20 * WIDTH + 6 * CELL_PIXELS];
        assert_eq!(
            row.iter().filter(|pixel| **pixel == 5).map(|_| 1).sum::<usize>(),
            4,
            "the two sides of the square, two pixels each"
        );
    }
}
