//! What is seen: the painting, the field drawn cell by cell, the falling pair as sprites, and the
//! ema with the score and the next pairs.
//!
//! Page 0 of the VRAM shows. Page 1 has the painting again, clean, and under it the sheet with
//! blossoms, frosted bud, digits and texts: a cell is drawn by copying its background back and then
//! stamping the blossom, both by the command engine. Only the cells that change are drawn.

use hirahira_core::{
    COLUMNS, Cell, Column, Event, Events, Game, PairKinds, Phase, Position, Row, VISIBLE_ROWS, Variety,
};

use crate::vdp::{self, Copy, HIDE, Part};

#[allow(dead_code, reason = "the converter writes what any of the ROMs needs")]
pub mod assets {
    use super::{Part, Text};
    include!(concat!(env!("HIRAHIRA_MSX_ASSETS"), "/assets.rs"));
}
use assets::{
    DIGIT_HEIGHT, DIGIT_WIDTH, DIGITS_ROW, DIGITS_X, EMA_WIDTH, EMA_X, EMA_Y, FIELD_X, FIELD_Y, SHEET_Y,
};

/// A text of the menu in the VRAM.
#[derive(Clone, Copy)]
pub struct Text {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

/// The side of a cell.
const CELL: u16 = 16;
/// The first row of page 1, with the clean painting.
const CLEAN: u16 = 256;
/// The digits of the score at most.
const DIGITS: usize = 8;
const SCORE_WIDTH: u16 = DIGITS as u16 * DIGIT_WIDTH;
/// The score on the ema, and what the game says before it starts.
const SCORE_Y: u16 = EMA_Y + 28;
/// The next pairs on the ema.
const NEXT_X: [u16; 2] = [EMA_X + 20, EMA_X + 48];
const NEXT_Y: u16 = EMA_Y + 50;
/// The ticks a blossom about to go shows, and those it does not.
const BLINK: u16 = 4;

/// What a cell shows: nothing, a blossom from 1, or the frosted bud.
type Tile = u8;
const EMPTY: Tile = 0;
const FROST: Tile = 7;

/// The field in pixels.
pub const FIELD_WIDTH: u16 = COLUMNS as u16 * CELL;
const FIELD_HEIGHT: u16 = VISIBLE_ROWS as u16 * CELL;

const CELLS: usize = COLUMNS as usize * VISIBLE_ROWS as usize;

/// The cells as they are on the screen, from the top row: openMSX's script compares them with the
/// VRAM.
#[unsafe(no_mangle)]
pub static mut SHOWN: [Tile; CELLS] = [EMPTY; CELLS];

/// What the ticks since the last frame changed: looking at every cell takes most of a frame, so it
/// is done only when one may be different.
#[derive(Default)]
pub struct Changes {
    field: bool,
    next: bool,
}

impl Changes {
    /// Takes in the events of a tick.
    pub fn hear(&mut self, events: &Events) {
        for event in events.iter() {
            match event {
                Event::PairSpawned => self.next = true,
                Event::PairShifted
                | Event::PairRotated
                | Event::SpeedIncreased
                | Event::ChainEnded { .. } => {}
                Event::PairLocked
                | Event::Cleared { .. }
                | Event::FrostDropped { .. }
                | Event::SeasonOver
                | Event::SeasonChanged => self.field = true,
            }
        }
    }

    /// Takes in what a tick changed without an event: the blossoms have gone down a row, those of a
    /// gust have shown or hidden.
    pub fn look(&mut self, game: &Game) {
        self.field |= match game.phase() {
            Phase::Settling => game.progress().elapsed == 0,
            Phase::Clearing(_) => game.progress().elapsed % BLINK == 0,
            Phase::Sweeping => true,
            Phase::Spawning | Phase::Playing(_) => false,
        };
    }

    pub const fn any(&self) -> bool {
        self.field || self.next
    }
}

pub struct Screen {
    score: u32,
    /// The attributes of the pair's two sprites, 8 bytes each, and the end.
    sprites: [u8; 17],
}

const fn tile(cell: Cell) -> Tile {
    match cell {
        Cell::Empty => EMPTY,
        Cell::Blossom(variety) => 1 + variety.index(),
        Cell::Frost => FROST,
    }
}

/// Puts back the painting.
fn clean(at: (u16, u16), size: (u16, u16)) {
    vdp::copy((at.0, CLEAN + at.1), at, size, Copy::Whole);
}

/// Draws the `size` pixels at x and row `sheet` of the sheet.
fn stamp(sheet: (u16, u16), at: (u16, u16), size: (u16, u16)) {
    vdp::copy((sheet.0, SHEET_Y + sheet.1), at, size, Copy::Stamp);
}

fn draw_tile(tile: Tile, at: (u16, u16)) {
    stamp((u16::from(tile - 1) * CELL, 0), at, (CELL, CELL));
}

/// The x of something `width` wide in the middle of the ema.
const fn centred(width: u16) -> u16 {
    EMA_X + (EMA_WIDTH - width) / 2
}

impl Screen {
    /// Loads everything, with the screen off and the interrupts off.
    pub fn load() -> Self {
        assets::PALETTE.load_palette(0);
        assets::SPRITE_PALETTE.load_palette(assets::SPRITE_ENTRY as u8);
        assets::PAINTING.load(0, 0);
        assets::SHEET.load(1, (SHEET_Y - CLEAN) << 8);
        assets::SPRITES.load(2, 0);
        assets::MENU.load(0, assets::MENU_Y << 8);
        vdp::copy((0, 0), (0, CLEAN), (256, 212), Copy::Whole);
        let title = (assets::TITLE_WIDTH, assets::TITLE_HEIGHT);
        stamp((0, assets::TITLE_ROW), (centred(title.0), EMA_Y + 8), title);
        let screen = Self { score: u32::MAX, sprites: [HIDE; 17] };
        screen.move_pair();
        screen
    }

    /// The ema before a game: no score and no pairs.
    pub fn title(&mut self) {
        clean((EMA_X + 2, SCORE_Y), (EMA_WIDTH - 4, NEXT_Y + 2 * CELL - SCORE_Y));
        let start = (assets::START_WIDTH, assets::START_HEIGHT);
        stamp((assets::START_X, assets::START_ROW), (centred(start.0), SCORE_Y), start);
    }

    /// Only the paper in the field: no blossoms, no pair, no words.
    #[inline(never)]
    pub fn clear_field(&mut self) {
        self.sprites = [HIDE; 17];
        self.move_pair();
        clean((FIELD_X, FIELD_Y), (FIELD_WIDTH, FIELD_HEIGHT));
        // SAFETY: only this module uses it, and openMSX.
        unsafe { core::ptr::addr_of_mut!(SHOWN).write([EMPTY; CELLS]) };
    }

    /// Shows a blossom at `(x, y)`, beside the chosen row of the menu.
    pub fn mark(&mut self, x: u8, y: u8) {
        self.sprites = [HIDE; 17];
        let side = CELL as u8;
        self.sprites[..8].copy_from_slice(&[y - 1, 0, side, assets::FIRST_SET as u8, x, 0, side, 0]);
        self.move_pair();
    }

    /// All of `game`, in an empty field.
    pub fn start(&mut self, game: &Game) {
        self.score = u32::MAX;
        self.draw(game, &Changes { field: true, next: true });
    }

    /// Shows the pair where [`Screen::follow_pair`] put it.
    pub fn move_pair(&self) {
        vdp::sprites(&self.sprites);
    }

    /// Prepares the sprites of the pair. Between a row and the next it slides, if it can go down.
    pub fn follow_pair(&mut self, game: &Game) {
        let Phase::Playing(pair) = game.phase() else {
            self.sprites[0] = HIDE;
            return;
        };
        let kinds = pair.kinds();
        let blossoms = [(pair.pivot(), kinds.pivot), (pair.satellite(), kinds.satellite)];
        let falls = blossoms
            .iter()
            .all(|(position, _)| position.offset(0, -1).is_some_and(|below| game.board().is_free(below)));
        let slid = if falls {
            let progress = game.progress();
            (progress.elapsed * CELL / progress.total.max(1)) as u8
        } else {
            0
        };
        for ((position, variety), sprite) in blossoms.into_iter().zip(self.sprites.as_chunks_mut::<8>().0) {
            // The hidden row is above the field; a sprite shows from the line below its Y.
            let down = VISIBLE_ROWS - position.row.index();
            let y = (FIELD_Y as u8 + down * CELL as u8 + slid).wrapping_sub(CELL as u8 + 1);
            let above = position.row.index() == VISIBLE_ROWS && y >= 0x80;
            let index = variety.index();
            *sprite = [
                y,
                if above { 3 } else { 0 }, // the high bits of a negative Y; 16 lines
                CELL as u8,
                assets::FIRST_SET as u8 + index,
                FIELD_X as u8 + position.column.index() * CELL as u8,
                0,
                CELL as u8,
                index,
            ];
        }
    }

    /// Draws what has changed: the cells, the score and, with a new pair, the next ones.
    pub fn draw(&mut self, game: &Game, changes: &Changes) {
        if changes.field {
            draw_field(game);
        }
        if self.score != game.score() {
            self.score = game.score();
            clean((centred(SCORE_WIDTH), SCORE_Y), (SCORE_WIDTH, DIGIT_HEIGHT));
            write_number(self.score, EMA_X + EMA_WIDTH / 2, SCORE_Y);
        }
        if changes.next {
            draw_next(game.next_pairs());
        }
    }
}

fn draw_field(game: &Game) {
    let phase = game.phase();
    let progress = game.progress();
    let hidden = progress.elapsed / BLINK % 2 == 1;
    // The gust that ends the season goes down the field.
    let swept = if matches!(phase, Phase::Sweeping) {
        (u16::from(VISIBLE_ROWS) * progress.elapsed / progress.total.max(1)) as u8
    } else {
        0
    };
    // SAFETY: only this function uses it, and openMSX.
    let shown = unsafe { &mut *core::ptr::addr_of_mut!(SHOWN) };
    let mut places = shown.iter_mut();
    let mut y = FIELD_Y;
    for down in 0..VISIBLE_ROWS {
        let Some(row) = Row::new(VISIBLE_ROWS - 1 - down) else { return };
        let mut x = FIELD_X;
        for column in 0..COLUMNS {
            let (Some(column), Some(place)) = (Column::new(column), places.next()) else { return };
            let position = Position::new(column, row);
            let gone = match &phase {
                Phase::Clearing(mask) => hidden && mask.contains(position),
                Phase::Sweeping => down < swept,
                _ => false,
            };
            let want = if gone { EMPTY } else { tile(game.board().cell(position)) };
            if want != *place {
                if *place != EMPTY {
                    clean((x, y), (CELL, CELL));
                }
                if want != EMPTY {
                    draw_tile(want, (x, y));
                }
                *place = want;
            }
            x += CELL;
        }
        y += CELL;
    }
}

/// Writes `text` with its left upper corner at `(x, y)`.
#[inline(never)]
pub fn write_text(text: Text, x: u16, y: u16) {
    vdp::copy((text.x, text.y), (x, y), (text.width, text.height), Copy::Stamp);
}

/// Writes `number` with its middle at x `middle`.
#[inline(never)]
pub fn write_number(mut number: u32, middle: u16, y: u16) {
    let mut digits = [0; DIGITS];
    let mut count = 0;
    // The compiler must not see the length: it would unroll the loop, with its long division.
    for digit in core::hint::black_box(&mut digits[..]) {
        *digit = (number % 10) as u16;
        number /= 10;
        count += 1;
        if number == 0 {
            break;
        }
    }
    let mut x = middle - count * DIGIT_WIDTH / 2;
    for &digit in digits[..usize::from(count)].iter().rev() {
        stamp((DIGITS_X + digit * DIGIT_WIDTH, DIGITS_ROW), (x, y), (DIGIT_WIDTH, DIGIT_HEIGHT));
        x += DIGIT_WIDTH;
    }
}

/// The next two pairs, the first on the left, as they will come in: the satellite above.
fn draw_next(pairs: &[PairKinds]) {
    let draw = |blossom: Variety, x: u16, y: u16| draw_tile(1 + blossom.index(), (x, y));
    for (pair, x) in pairs.iter().zip(NEXT_X) {
        clean((x, NEXT_Y), (CELL, 2 * CELL));
        draw(pair.satellite, x, NEXT_Y);
        draw(pair.pivot, x, NEXT_Y + CELL);
    }
}
