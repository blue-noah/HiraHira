//! What is seen: the painting, the field drawn cell by cell, and the ema with the score and the next
//! pairs. What moves is in [`crate::sprites`], the paintings in [`crate::seasons`].
//!
//! Page 0 of the VRAM shows. Another page has the painting again, clean, and under it the sheet with
//! blossoms, frosted bud, digits and texts: a cell is drawn by copying its background back and then
//! stamping the blossom, both by the command engine.
//!
//! **A frame's work has a bound.** When a blossom moves, [`Field`] only notes what its cells want, and
//! each frame draws a few of them ([`COPIES`]). Nobody sees them late: a blossom that starts to fall
//! or blooms becomes a sprite in its place before its cell is cleaned, and one that stops is a sprite
//! until it is drawn. What arrives in the field, or blooms, is looked at in the frame after the
//! tick that did it, already long. The next pairs and the score follow, and with nothing to draw a
//! frame loads a little of the next season.

use hirahira_core::{COLUMNS, Cell, CellMask, Event, Events, Game, Phase, ROWS, VISIBLE_ROWS};

use crate::field::{CORNERS, Field, WIDE};
use crate::seasons::{self, Seasons};
use crate::sprites::{Fall, Sprites};
use crate::vdp::{self, Copy, Part};

#[allow(dead_code, reason = "the converter writes what any of the ROMs needs")]
pub mod assets {
    use super::Part;
    include!(concat!(env!("HIRAHIRA_MSX_ASSETS"), "/assets.rs"));
}
use assets::{DIGIT_HEIGHT, DIGIT_WIDTH, DIGITS_ROW, DIGITS_X, EMA_WIDTH, EMA_X, EMA_Y, SHEET_Y};

/// The side of a cell.
pub const CELL: u16 = 16;
/// The first row of the sheet in its page.
const SHEET: u16 = SHEET_Y - 256;
/// The digits of the score at most, and what each is worth.
const DIGITS: usize = 8;
const WORTH: [u32; DIGITS] = [10_000_000, 1_000_000, 100_000, 10_000, 1000, 100, 10, 1];
/// The score on the ema, and what the game says before it starts.
const SCORE_Y: u16 = EMA_Y + 28;
/// The next pairs on the ema, the first on the left, as they will come in: the satellite above.
const NEXT_Y: u16 = EMA_Y + 50;
const NEXT: [(u16, u16); 4] =
    [(EMA_X + 20, NEXT_Y), (EMA_X + 20, NEXT_Y + CELL), (EMA_X + 48, NEXT_Y), (EMA_X + 48, NEXT_Y + CELL)];
/// The ticks in which the gust that ends the season sweeps a row: all of them take a little less
/// than the core's 90.
const SWEEP_ROW: u16 = 7;
/// The copies of a frame at most: a clean cell or a stamp takes the command engine 1.4 or 2 ms.
const COPIES: u8 = 2;

/// What a cell shows: nothing, a blossom from 1, or the frosted bud.
pub type Tile = u8;
pub const EMPTY: Tile = 0;
pub const FROST: Tile = 7;

/// What the field waits for, noted in the frame before.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Due {
    Nothing,
    /// The look at a pair that has locked.
    Pair,
    /// The look at the frost that has come in.
    Frost,
    /// The look at a group that blooms.
    Bloom,
}

/// Whether something is still to be drawn, or falls: also for openMSX's script.
#[unsafe(no_mangle)]
pub static mut UNDRAWN: bool = false;

/// What the ticks since the last frame changed: looking at every cell would take a good part of a frame.
#[derive(Default)]
pub struct Changes {
    due: Option<Due>,
    next: bool,
    season: bool,
    /// The rows the falling blossoms have gone down.
    rows: u8,
    /// They were falling after the last tick.
    settling: bool,
}

impl Changes {
    /// A new frame.
    pub fn clear(&mut self) {
        *self = Self { settling: self.settling, ..Self::default() };
    }

    /// Takes in the events of a tick.
    pub fn hear(&mut self, events: &Events) {
        for event in events.iter() {
            match event {
                Event::PairSpawned => self.next = true,
                Event::PairShifted
                | Event::PairRotated
                | Event::SpeedIncreased
                | Event::SeasonOver
                | Event::ChainEnded { .. } => {}
                Event::PairLocked => self.due = Some(Due::Pair),
                Event::Cleared { .. } => self.due = Some(Due::Bloom),
                Event::FrostDropped { .. } => self.due = Some(Due::Frost),
                Event::SeasonChanged => self.season = true,
            }
        }
    }

    /// Takes in what a tick changed without an event: the falling blossoms have gone down a row. If
    /// the field has changed too, the look at it counts for this.
    pub fn look(&mut self, game: &Game) {
        let settling = matches!(game.phase(), Phase::Settling);
        // The last row is followed by the search, which finds that nothing falls any more.
        if self.settling && settling && game.progress().elapsed == 0 {
            self.rows += 1;
        }
        self.settling = settling;
    }

    pub const fn any(&self) -> bool {
        self.due.is_some() || self.next || self.season
    }
}

pub struct Screen {
    seasons: Seasons,
    sprites: Sprites,
    field: Field,
    due: Due,
    /// The rows the last gust has swept, from the top.
    swept: u8,
    /// The blossoms of [`NEXT`] drawn already.
    next: usize,
    /// The score on the ema.
    score: u32,
    /// The last frame drew nothing, to be on time.
    skipped: bool,
}

const fn tile(cell: Cell) -> Tile {
    match cell {
        Cell::Empty => EMPTY,
        Cell::Blossom(variety) => 1 + variety.index(),
        Cell::Frost => FROST,
    }
}

/// Puts back the painting.
pub fn clean(at: (u16, u16), size: (u16, u16)) {
    vdp::copy((at.0, seasons::row() + at.1), at, size, Copy::Whole);
}

/// Draws the `size` pixels at x and row `sheet` of the sheet.
fn stamp(sheet: (u16, u16), at: (u16, u16), size: (u16, u16)) {
    vdp::copy((sheet.0, seasons::row() + SHEET + sheet.1), at, size, Copy::Stamp);
}

pub fn draw_tile(tile: Tile, at: (u16, u16)) {
    stamp((u16::from(tile - 1) * CELL, 0), at, (CELL, CELL));
}

/// The x of something `width` wide in the middle of the ema.
const fn centred(width: u16) -> u16 {
    EMA_X + (EMA_WIDTH - width) / 2
}

fn draw_title() {
    let title = (assets::TITLE_WIDTH, assets::TITLE_HEIGHT);
    stamp((0, assets::TITLE_ROW), (centred(title.0), EMA_Y + 8), title);
}

impl Screen {
    /// Loads everything, with the screen off, and shows the garden that waits for the player.
    pub fn load(fifty: bool) -> Self {
        vdp::screen(fifty);
        let screen = Self {
            seasons: Seasons::load(),
            sprites: Sprites::new(),
            field: Field::new(),
            due: Due::Nothing,
            swept: 0,
            next: 0,
            score: u32::MAX,
            skipped: false,
        };
        draw_title();
        let start = (assets::START_WIDTH, assets::START_HEIGHT);
        stamp((assets::START_X, assets::START_ROW), (centred(start.0), SCORE_Y), start);
        screen.show_sprites();
        vdp::show();
        screen
    }

    /// Shows the sprites where [`Screen::draw`] put them.
    pub fn show_sprites(&self) {
        self.sprites.show();
    }

    /// Moves the sprites to where `game` is now, for the next frame, and draws a part of what has
    /// changed. A frame that is `late`, or has much else to do, draws nothing, but never two in a row.
    pub fn draw(&mut self, game: &Game, changes: &Changes, late: bool) {
        if changes.next {
            self.next = 0;
        }
        for _ in 0..changes.rows {
            self.sprites.drop_row(|fall| self.field.land(fall.column, fall.cell, fall.tile));
        }
        if changes.season {
            self.change_season(game);
        }
        self.sprites.step_petals();
        if let Some(due) = changes.due {
            // The sprites stay as they are, the pair where it has locked.
            self.due = due;
        } else {
            let looked = self.due != Due::Nothing;
            if looked {
                self.look(game);
            }
            if matches!(game.phase(), Phase::Sweeping) {
                self.sweep((game.progress().elapsed / SWEEP_ROW) as u8);
            }
            self.sprites.step(game, self.field.done());
            self.sprites.end();
            // The blossoms that have just become sprites show only from the next frame: their cells
            // wait.
            self.skipped = looked || late && !self.skipped;
            if !self.skipped {
                if self.field.done() {
                    self.draw_ema(game);
                } else {
                    self.field.draw(COPIES);
                }
            }
        }
        // SAFETY: only here, and read only by openMSX.
        unsafe {
            UNDRAWN = self.due != Due::Nothing
                || !self.field.done()
                || self.next < NEXT.len()
                || self.score != game.score()
                || self.sprites.any_falling();
        }
    }

    /// The next season comes out of the mist with the field and the ema already drawn.
    fn change_season(&mut self, game: &Game) {
        let mut seasons = core::mem::replace(&mut self.seasons, Seasons::NONE);
        seasons.change(|season| {
            self.sprites.clear(season);
            self.sprites.show();
            self.field.erased();
            while !self.field.done() {
                self.field.draw(COPIES);
            }
            draw_title();
            self.score = u32::MAX;
            self.next = 0;
            while self.score != game.score() {
                self.draw_ema(game);
            }
        });
        self.seasons = seasons;
    }

    /// Looks at what the field waited for.
    fn look(&mut self, game: &Game) {
        // The sprites of the blossoms still to draw are about to go.
        while !self.field.done() {
            self.field.draw(COPIES);
        }
        self.sprites.start_field();
        match game.phase() {
            Phase::Clearing(mask) => self.bloom(game, &mask),
            _ if self.due == Due::Frost => self.frost(game),
            _ => self.pair(game),
        }
        self.sprites.end_field();
        self.due = Due::Nothing;
    }

    /// Notes what the cells must show after frost has come in: it is in the hidden row, over the
    /// blossoms at rest.
    fn frost(&mut self, game: &Game) {
        for column in 0..COLUMNS {
            self.arrive(game, column, ROWS - 1);
        }
    }

    /// Notes what the cells must show after a pair has locked. One of its blossoms rests on the others,
    /// and the second is on it or at its sides, where it may already have fallen a row.
    fn pair(&mut self, game: &Game) {
        for column in 0..COLUMNS {
            let row = self.field.heights[usize::from(column)];
            if self.arrive(game, column, row) {
                let _ = self.arrive(game, column, row + 1)
                    || self.beside(game, column, row)
                    || row > 0 && self.beside(game, column, row - 1);
                return;
            }
        }
    }

    fn beside(&mut self, game: &Game, column: u8, row: u8) -> bool {
        self.arrive(game, column.wrapping_sub(1), row) || self.arrive(game, column + 1, row)
    }

    /// If there is a blossom in `row` of `column`, over those at rest, notes it.
    #[inline(never)]
    fn arrive(&mut self, game: &Game, column: u8, row: u8) -> bool {
        if column >= COLUMNS || row >= ROWS {
            return false;
        }
        let height = self.field.heights[usize::from(column)];
        let cell = row * COLUMNS + column;
        let tile = tile(game.board().cells()[usize::from(cell)]);
        if row < height || tile == EMPTY {
            return false;
        }
        self.put(tile, column, cell, row - height);
        true
    }

    /// The group `mask` blooms: gives it to the sprites, with what is above it and will fall.
    fn bloom(&mut self, game: &Game, mask: &CellMask) {
        let cells = game.board().cells();
        let mut bit = 1;
        for column in 0..COLUMNS {
            let height = self.field.heights[usize::from(column)];
            let mut gap = 0;
            let mut cell = column;
            for (row, group) in (0..height).zip(mask.rows()) {
                if group & bit != 0 {
                    if gap == 0 {
                        self.field.heights[usize::from(column)] = row;
                    }
                    gap += 1;
                    self.field.set(cell, EMPTY);
                    self.sprites.bloom(tile(cells[usize::from(cell)]), CORNERS[usize::from(cell)]);
                } else if gap > 0 {
                    self.put(tile(cells[usize::from(cell)]), column, cell, gap);
                }
                cell += COLUMNS;
            }
            bit <<= 1;
        }
    }

    /// Notes a blossom in `cell` of `column`, with `gap` empty cells below: from now on a sprite.
    fn put(&mut self, tile: Tile, column: u8, cell: u8, gap: u8) {
        let above = usize::from(cell) >= WIDE * usize::from(VISIBLE_ROWS);
        let fall = Fall { rows: gap, column, cell: cell - gap * COLUMNS, tile };
        self.sprites.fall(fall, CORNERS[usize::from(cell)], above);
        if gap > 0 {
            self.field.set(cell, EMPTY);
        } else {
            self.field.land(column, cell, tile);
        }
    }

    /// The gust that ends the season has swept `rows` rows, from the top: every other blossom leaves
    /// a petal.
    fn sweep(&mut self, rows: u8) {
        if rows == 0 {
            self.swept = 0;
        }
        self.field.heights = [0; WIDE];
        while self.swept < rows.min(VISIBLE_ROWS) {
            self.swept += 1;
            let first = usize::from(VISIBLE_ROWS - self.swept) * WIDE;
            for cell in first..first + WIDE {
                let tile = self.field.wanted(cell);
                if tile != EMPTY {
                    if (cell ^ usize::from(self.swept)) & 1 == 0 {
                        self.sprites.release(tile, CORNERS[cell]);
                    }
                    self.field.set(cell as u8, EMPTY);
                }
            }
        }
    }

    /// Draws the next thing on the ema that is not up to date; if all is, it prepares the next season.
    fn draw_ema(&mut self, game: &Game) {
        if let Some(&place) = NEXT.get(self.next) {
            let pair = &game.next_pairs()[self.next / 2];
            let blossom = if self.next % 2 == 0 { pair.satellite } else { pair.pivot };
            clean(place, (CELL, CELL));
            draw_tile(1 + blossom.index(), place);
            self.next += 1;
        } else if self.score != game.score() {
            self.score = game.score();
            draw_score(self.score);
        } else if !self.sprites.any_petals() {
            self.seasons.prepare();
        }
    }
}

fn draw_score(mut score: u32) {
    let mut digits = [0; DIGITS];
    let mut first = DIGITS - 1;
    // By subtractions: a division of 32 bits is a call on the Z80, and there would be two a digit.
    for index in 0..DIGITS {
        while score >= WORTH[index] && digits[index] < 9 {
            score -= WORTH[index];
            digits[index] += 1;
        }
        if digits[index] != 0 && index < first {
            first = index;
        }
    }
    let widest = DIGITS as u16 * DIGIT_WIDTH;
    clean((centred(widest), SCORE_Y), (widest, DIGIT_HEIGHT));
    let mut x = centred((DIGITS - first) as u16 * DIGIT_WIDTH);
    for &digit in &digits[first..] {
        stamp((DIGITS_X + digit * DIGIT_WIDTH, DIGITS_ROW), (x, SCORE_Y), (DIGIT_WIDTH, DIGIT_HEIGHT));
        x += DIGIT_WIDTH;
    }
}
