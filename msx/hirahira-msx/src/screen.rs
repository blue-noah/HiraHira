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
use crate::vdp::{self, Copy, END, Part};

#[allow(dead_code, reason = "the converter writes what any of the ROMs needs")]
pub mod assets {
    use super::{Part, Text};
    include!(concat!(env!("HIRAHIRA_MSX_ASSETS"), "/assets.rs"));
}
use assets::{DIGIT_HEIGHT, DIGIT_WIDTH, DIGITS_ROW, DIGITS_X, EMA_WIDTH, EMA_X, EMA_Y, SHEET_Y};

/// A text of the menu in the VRAM.
#[derive(Clone, Copy)]
pub struct Text {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

/// The side of a cell.
pub const CELL: u16 = 16;
/// The field in pixels.
pub const FIELD_WIDTH: u16 = COLUMNS as u16 * CELL;
const FIELD_HEIGHT: u16 = VISIBLE_ROWS as u16 * CELL;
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

/// What a cell shows: nothing, a blossom from 1, the frosted bud, or the rare blossom: its place in the
/// sheet, from 1.
pub type Tile = u8;
pub const EMPTY: Tile = 0;
pub const FROST: Tile = 7;
pub const RARE: Tile = 1 + assets::RARE as Tile;
/// A blossom from 1 to 6 bent by the wind.
pub const BENT: Tile = 16;

/// The gusts, about as often as the desktop's: one every twelve seconds, the first after six. They are counted
/// in frames with nothing else to do, so that the wind never makes a busy one late: seven out of ten. It comes
/// from the left, a column after the other, and each stays bent for a while.
const GUST_EVERY: u16 = 500;
const FIRST_GUST: u16 = 250;
const GUST_COLUMN: u16 = 7;
const GUST_LASTS: u16 = 50;
/// What the gust carries across the picture, and the rows it comes in at.
const CARRIED: [u8; 3] = [24, 70, 130];
/// No blossom is bent.
const STRAIGHT: u8 = u8::MAX;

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
    pub season: bool,
    /// The rows the falling blossoms have gone down.
    rows: u8,
    /// They were falling after the last tick.
    settling: bool,
    /// The pair has turned.
    turned: bool,
    /// The gust has left a rare blossom.
    born: bool,
    /// Something has happened: the frame has much to do.
    busy: bool,
    ticks: u8,
}

impl Changes {
    /// A new frame.
    pub fn clear(&mut self) {
        *self = Self { settling: self.settling, ..Self::default() };
    }

    /// Takes in the events of a tick.
    pub fn hear(&mut self, events: &Events) {
        self.busy = true;
        for event in events.iter() {
            match event {
                Event::PairSpawned => self.next = true,
                Event::PairRotated => self.turned = true,
                Event::RareBorn => self.born = true,
                Event::PairShifted
                | Event::SpeedIncreased
                | Event::RareGathered { .. }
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
        self.ticks += 1;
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
    /// The rare blossom that the gust in progress will leave.
    meeting: Option<Fall>,
    /// The rows the last gust has swept, from the top.
    swept: u8,
    /// The blossoms of [`NEXT`] drawn already.
    next: usize,
    /// The points on the ema: those of the game but for those before the last full field.
    score: u32,
    pub since: u32,
    /// The pairs left of today's garden on the ema, none in an endless game, and those to show.
    left: u8,
    pairs: u8,
    /// The last frame drew nothing, to be on time.
    skipped: bool,
    /// The ticks before the next step of the gust, the columns it has bent and straightened, and the cells of
    /// the blossoms it has bent.
    until_gust: u16,
    gust: u8,
    bent: [u8; WIDE],
}

const fn tile(cell: Cell) -> Tile {
    match cell {
        Cell::Empty => EMPTY,
        Cell::Rare => RARE,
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
    let place = if tile & BENT == 0 {
        (u16::from(tile - 1) * CELL, 0)
    } else {
        assets::BENT[usize::from(tile - BENT - 1) % assets::BENT.len()]
    };
    stamp(place, at, (CELL, CELL));
}

/// The x of something `width` wide in the middle of the ema.
const fn centred(width: u16) -> u16 {
    EMA_X + (EMA_WIDTH - width) / 2
}

/// The ema's first line: the name of the game or, in today's garden, the room for the pairs left.
fn draw_title(today: bool) {
    clean((EMA_X + 2, EMA_Y + 8), (EMA_WIDTH - 4, DIGIT_HEIGHT));
    if today {
        write_text(assets::LEFT_TODAY, EMA_X + 8, EMA_Y + 8);
        return;
    }
    let title = (assets::TITLE_WIDTH, assets::TITLE_HEIGHT);
    stamp((0, assets::TITLE_ROW), (centred(title.0), EMA_Y + 8), title);
}

/// The ema before a game: no score and no pairs.
pub fn title() {
    clean((EMA_X + 2, SCORE_Y), (EMA_WIDTH - 4, NEXT_Y + 2 * CELL - SCORE_Y));
    let start = (assets::START_WIDTH, assets::START_HEIGHT);
    stamp((assets::START_X, assets::START_ROW), (centred(start.0), SCORE_Y), start);
}

/// Only the paper in the field: no blossoms, no sprites, no words. The game knows nothing of it:
/// [`Screen::resume`] shows it again.
#[inline(never)]
pub fn clear_field() {
    vdp::sprites(&END, 0);
    clean((assets::FIELD_X, assets::FIELD_Y), (FIELD_WIDTH, FIELD_HEIGHT));
}

/// Shows a blossom at `(x, y)`, beside the chosen row of the menu.
pub fn mark(x: u8, y: u8) {
    let side = CELL as u8;
    vdp::sprites(&[y - 1, 0, side, assets::FIRST_SET as u8, x, 0, side, 0, END[0], END[1]], 0);
}

impl Screen {
    /// The garden in spring comes out of the paper: all is in the VRAM, and the screen of the paper's colour.
    /// Called only by [`crate::splash`], and in the far bank too (`msx/Makefile`).
    #[inline(never)]
    pub fn open(mut seasons: Seasons) -> Self {
        seasons.turn();
        let mut screen = Self {
            seasons,
            sprites: Sprites::new(),
            field: Field::new(),
            due: Due::Nothing,
            meeting: None,
            swept: 0,
            next: 0,
            score: u32::MAX,
            since: 0,
            left: 0,
            pairs: 0,
            skipped: false,
            until_gust: FIRST_GUST,
            gust: 0,
            bent: [STRAIGHT; WIDE],
        };
        draw_title(false);
        title();
        screen.seasons.reveal();
        screen
    }

    /// A new game, on an empty field.
    pub fn start(&mut self, game: &Game) {
        self.sprites.clear(0);
        self.sprites.plant(game.rules().garden);
        self.field.clear();
        self.due = Due::Nothing;
        self.meeting = None;
        self.next = 0;
        self.score = u32::MAX;
        self.since = 0;
        self.until_gust = FIRST_GUST;
        self.gust = 0;
        self.bent = [STRAIGHT; WIDE];
        self.pairs = game.rules().pairs as u8;
        self.left = 0;
        if self.pairs != 0 {
            draw_title(true);
        }
    }

    /// The game again, after [`clear_field`].
    pub fn resume(&mut self) {
        self.sprites.forget_tables();
        self.field.redraw();
    }

    /// After a game the garden is in spring again.
    pub fn leave(&mut self) {
        let other = self.seasons.restart();
        if other {
            self.seasons.hide();
            // The menu's marker is one of the sprites.
            vdp::patterns(0);
        }
        if other || self.pairs != 0 {
            draw_title(false);
            title();
        }
        if other {
            self.seasons.reveal();
        }
    }

    /// Shows the sprites where [`Screen::draw`] put them, from the next frame.
    pub fn show_sprites(&mut self) {
        self.sprites.show();
    }

    /// Moves the sprites to where `game` is now, for the next frame, and draws a part of what has
    /// changed. A frame that is `late`, or has much else to do, draws nothing, but never two in a row.
    pub fn draw(&mut self, game: &Game, changes: &Changes, late: bool) {
        if changes.next {
            self.next = 0;
            self.sprites.new_pair();
        }
        if changes.turned {
            self.sprites.turn_pair();
        }
        if changes.born
            && let Some(rare) = self.meeting.take()
        {
            self.sprites.bear(rare, CORNERS[usize::from(rare.cell + rare.rows * COLUMNS)]);
        }
        for _ in 0..changes.rows {
            self.sprites.drop_row(|fall| self.field.land(fall.column, fall.cell, fall.tile));
        }
        if changes.season {
            self.change_season(game);
        }
        // The petals wait: a sixtieth of a second does not show, a late frame does.
        if !changes.busy {
            self.sprites.step_petals();
        }
        self.sprites.grow(game.grown());
        self.seasons.living.pass(changes.ticks);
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
            self.sprites.step(game, self.field.done(), changes.ticks, &self.field.heights);
            self.sprites.end();
            if self.sprites.has_opened() {
                self.show_born();
            }
            // The blossoms that have just become sprites show only from the next frame: their cells
            // wait.
            self.skipped = looked || !vdp::sprites_shown() || late && !self.skipped;
            if !self.skipped {
                if self.field.done() {
                    self.draw_ema(game, changes.busy);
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
                || self.score != self.points(game)
                || self.sprites.any_falling()
                || self.sprites.any_birth();
        }
    }

    /// The wind: a gust now and then bends the blossoms at the top of the columns and the plants, and carries
    /// petals across. It waits until the field is `still`.
    #[optimize(size)]
    #[inline(never)]
    fn blow(&mut self, still: bool) {
        if !still {
            self.until_gust = 1;
            return;
        }
        let step = usize::from(self.gust);
        let column = step % WIDE;
        self.gust += 1;
        self.until_gust = GUST_COLUMN;
        if step < WIDE {
            self.bent[column] = self.field.bend(column as u8).unwrap_or(STRAIGHT);
            if let Some(&y) = CARRIED.get(column) {
                self.sprites.carry(1 + column as Tile, y);
            }
            if column == WIDE - 1 {
                self.until_gust = GUST_LASTS - GUST_COLUMN * (WIDE as u16 - 1);
            }
        } else {
            let cell = core::mem::replace(&mut self.bent[column], STRAIGHT);
            if cell != STRAIGHT {
                self.field.straighten(cell);
            }
            if column == WIDE - 1 {
                self.gust = 0;
                self.until_gust = GUST_EVERY - GUST_LASTS - GUST_COLUMN * (WIDE as u16 - 1);
            }
        }
        self.sprites.bend_plant(column as u8, step < WIDE);
    }

    /// The rare blossom that was opening is from now on in its cell.
    fn show_born(&mut self) {
        if let Some(rare) = self.sprites.end_birth() {
            self.field.set(rare.cell, RARE);
        }
    }

    /// The next season comes out of the mist with the field and the ema already drawn.
    fn change_season(&mut self, game: &Game) {
        self.show_born();
        let season = self.seasons.hide();
        self.sprites.clear(season);
        self.sprites.show();
        self.field.redraw();
        draw_title(self.pairs != 0);
        self.score = u32::MAX;
        self.left = 0;
        self.next = 0;
        while self.score != self.points(game) || self.left != self.pairs_left(game) {
            self.draw_ema(game, true);
        }
        self.seasons.reveal();
    }

    /// Looks at what the field waited for.
    fn look(&mut self, game: &Game) {
        self.show_born();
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

    /// Notes what the cells must show after frost has come in: over the blossoms at rest, in the hidden
    /// row or, if this frame is late, already below it.
    #[optimize(size)]
    #[inline(never)]
    fn frost(&mut self, game: &Game) {
        for column in 0..COLUMNS {
            let _ = (0..ROWS).rev().any(|row| self.arrive(game, column, row));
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

    /// The group `mask` blooms: gives it to the sprites, with what is above it and will fall. Where the
    /// gust will leave a rare blossom there is no gap: what is above rests on it.
    fn bloom(&mut self, game: &Game, mask: &CellMask) {
        let meeting =
            game.meeting().map_or(u8::MAX, |place| place.row.index() * COLUMNS + place.column.index());
        let cells = game.board().cells();
        let mut bit = 1;
        for column in 0..COLUMNS {
            let height = self.field.heights[usize::from(column)];
            let mut gap = 0;
            let mut cell = column;
            for (row, group) in (0..height).zip(mask.rows()) {
                if group & bit != 0 {
                    if cell == meeting {
                        let to = cell - gap * COLUMNS;
                        self.meeting = Some(Fall { rows: gap, column, cell: to, tile: RARE });
                    } else {
                        if gap == 0 {
                            self.field.heights[usize::from(column)] = row;
                        }
                        gap += 1;
                    }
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
        let falls = self.sprites.fall(fall, CORNERS[usize::from(cell)], above);
        if gap > 0 {
            self.field.set(cell, EMPTY);
            if !falls {
                self.field.land(column, fall.cell, tile);
            }
        } else {
            self.field.land(column, cell, tile);
        }
    }

    /// The gust that ends the season has swept `rows` rows, from the top: every other blossom leaves
    /// a petal.
    fn sweep(&mut self, rows: u8) {
        if rows == 0 {
            self.show_born();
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

    /// The points since the last full field.
    fn points(&self, game: &Game) -> u32 {
        game.score() - self.since
    }

    /// The pairs left of today's garden.
    fn pairs_left(&self, game: &Game) -> u8 {
        self.pairs.saturating_sub(game.pieces() as u8)
    }

    /// Draws the next thing on the ema that is not up to date; if all is, it moves the light
    /// over the painting or prepares the next season.
    fn draw_ema(&mut self, game: &Game, busy: bool) {
        if let Some(&place) = NEXT.get(self.next) {
            let pair = &game.next_pairs()[self.next / 2];
            let blossom = if self.next % 2 == 0 { pair.satellite } else { pair.pivot };
            // The first pair open, the second in bud.
            let first = if self.next < 2 { 0 } else { assets::BUDS as u8 };
            clean(place, (CELL, CELL));
            draw_tile(1 + first + blossom.index(), place);
            self.next += 1;
        } else if self.score != self.points(game) {
            self.score = self.points(game);
            let widest = DIGITS as u16 * DIGIT_WIDTH;
            clean((centred(widest), SCORE_Y), (widest, DIGIT_HEIGHT));
            write_number(self.score, dark_digits(), EMA_X + EMA_WIDTH / 2, SCORE_Y);
        } else if self.left != self.pairs_left(game) {
            self.left = self.pairs_left(game);
            let wide = 3 * DIGIT_WIDTH;
            let x = EMA_X + EMA_WIDTH - 8 - wide;
            clean((x, EMA_Y + 8), (wide, DIGIT_HEIGHT));
            write_number(u32::from(self.left), dark_digits(), x + wide / 2, EMA_Y + 8);
        } else {
            self.until_gust -= 1;
            if self.until_gust == 0 {
                self.blow(matches!(game.phase(), Phase::Playing(_)));
            } else {
                // The sprites are on the screen, or this frame would have drawn nothing.
                if !busy {
                    self.sprites.drift();
                }
                self.seasons.rest(!self.sprites.any_petals());
            }
        }
    }
}

/// Writes `text` with its left upper corner at `(x, y)`.
#[inline(never)]
pub fn write_text(text: Text, x: u16, y: u16) {
    vdp::copy((text.x, text.y), (x, y), (text.width, text.height), Copy::Stamp);
}

/// The digits of the sheet of the season, for the ema: their x and row in the VRAM.
fn dark_digits() -> (u16, u16) {
    (DIGITS_X, seasons::row() + SHEET + DIGITS_ROW)
}

/// Writes `number` in `font`, the digits' x and row in the VRAM, with its middle at x `middle`.
#[inline(never)]
pub fn write_number(mut number: u32, font: (u16, u16), middle: u16, y: u16) {
    let mut digits = [0; DIGITS];
    let mut first = DIGITS - 1;
    // By subtractions: a division of 32 bits is a call on the Z80, and there would be two a digit.
    for index in 0..DIGITS {
        while number >= WORTH[index] && digits[index] < 9 {
            number -= WORTH[index];
            digits[index] += 1;
        }
        if digits[index] != 0 && index < first {
            first = index;
        }
    }
    let mut x = middle - (DIGITS - first) as u16 * DIGIT_WIDTH / 2;
    for &digit in &digits[first..] {
        vdp::copy((font.0 + digit * DIGIT_WIDTH, font.1), (x, y), (DIGIT_WIDTH, DIGIT_HEIGHT), Copy::Stamp);
        x += DIGIT_WIDTH;
    }
}
