//! What is seen: the flowers of every frame with their simple animations, in the field and in
//! the niches of the ema. It does not know how to draw: it gives sprites that the platform
//! composes or blits. The falling pair goes apart ([`Look::pair`]): on the hardware sprites, or
//! in the field if the sprites are not there. The squares of where it will land are always in the field, in the empty cells. The
//! flowers the wind carries away are [`Sprite::Blown`]: they are redrawn only once in the colours
//! of the bloom, and the palette does the rest ([`crate::bloom`]).
//!
//! The layout of the screen is in [`layout`], the same file with which `hirahira_assets` paints
//! kakejiku and ema into the paintings: the field of 6 × 12 cells 48 pixels wide and 40 tall, at
//! full height with 16 rows above and below, and the ema beside it. The x of a sprite is that of
//! the flower, 4 pixels ([`FLOWER_INSET`]) inside its cell.

#[cfg(test)]
use hirahira_core::VISIBLE_ROWS;
use hirahira_core::{Board, Cell, Event, Game, Phase, Position};
use hirahira_garden::{Date, Season};

use crate::motion::{Follow, PairPlace};
use crate::sway;

#[path = "../../../crates/hirahira_assets/src/amiga/layout.rs"]
pub mod layout;

pub use layout::{
    CELL_HEIGHT, CELL_WIDTH, DIGIT_HEIGHT, EMA_CHANGING, FIELD, FLOWER, FLOWER_INSET, LABEL, PREVIEWS, Rect,
    SCORE, SCREEN_HEIGHT, SCREEN_WIDTH,
};

/// The Amiga's paintings, in the order of the assets: the seasons of the Japanese garden.
const PAINTINGS: [&str; 4] = ["garden-spring", "garden-summer", "garden-autumn", "garden-winter"];

/// The painting, the flower sheet and the kakejiku colours of a season of the catalogue: the
/// position of its backdrop among the Amiga's, spring if it is not there.
#[must_use]
pub fn painting(season: Season) -> usize {
    let file = season.set().backdrop.file;
    PAINTINGS.iter().position(|painting| *painting == file).unwrap_or(0)
}

/// The painting of the real season on the day `date`: the same as [`painting`] of the season that
/// begins a game that day, without the whole catalogue, which the first part of the program would
/// carry for this alone ([`crate::start`]).
#[must_use]
pub const fn painting_on(date: Date) -> usize {
    // Spring from March, and three months each.
    (date.month as usize + 9) % 12 / 3
}

/// A frame of the flower sheet: the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    /// Open.
    Open,
    /// Open by 2/3.
    TwoThirds,
    /// Open by 1/3.
    OneThird,
    /// Bud.
    Bud,
    /// Turned 30° clockwise.
    Turned30,
    /// Turned 60°.
    Turned60,
}

/// How far a rare blossom has opened: it is born from a bud, and then stays open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Birth {
    /// Open: all of them but the newborn.
    #[default]
    Open,
    /// Open by a third.
    Opening,
    /// In bud.
    Bud,
}

impl Birth {
    /// What a rare blossom born `ticks` ticks ago shows, in the time of the desktop's.
    #[must_use]
    pub const fn at(ticks: u32) -> Self {
        const HALF: u32 = BIRTH_TICKS as u32 / 2;
        match ticks / HALF {
            0 => Self::Bud,
            1 => Self::Opening,
            _ => Self::Open,
        }
    }
}

/// What to draw in a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sprite {
    /// The flower of place `place`, from 0 to 5, in this frame.
    Blossom {
        /// The place: the column of the sheet.
        place: u8,
        /// The frame: the row of the sheet.
        frame: Frame,
    },
    /// A bud with frost.
    Frost,
    /// A rare blossom (ADR 0042), of no place.
    Rare {
        /// How far it has opened since it was born.
        birth: Birth,
    },
    /// A rare blossom that the wind carries away, in the colours of the bloom.
    BlownRare,
    /// The flower of place `place`, or the frost if `None`, that the wind carries away: open, in
    /// the colours of the bloom.
    Blown {
        /// The place, or `None` for the frost.
        place: Option<u8>,
    },
    /// The empty square of where the flower of place `place` will land, in its light tone.
    Outline {
        /// The place.
        place: u8,
    },
}

/// The square of where a flower will land: true if pixel (`x`, `y`) of the cell is on its
/// outline, two pixels thick and without the corners, 9/10 of the cell tall like an open flower
/// and 15/16 of the height wide, centred. A PAL hires interlaced pixel is 16/15 of its height
/// wide: so on the screen it is a square. On the 40 pixel flower it is 36 tall from row 2, and
/// 34 wide from column 3.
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

/// A sprite of a cell on the screen. `skip` lines at the top stay out, above the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    /// What.
    pub sprite: Sprite,
    /// The x on the left.
    pub x: i16,
    /// The y at the top, after the skipped lines.
    pub y: i16,
    /// The lines of the sprite skipped at the top.
    pub skip: i16,
}

/// The most sprites in a frame: the field, the pair, the ghosts and the ema.
pub const MAX_SPRITES: usize = 6 * 13 + 2 + 2 + 4;

/// The sprites of a frame.
#[derive(Clone, Copy, Debug)]
pub struct Sprites {
    items: [Placed; MAX_SPRITES],
    len: usize,
}

impl Sprites {
    /// An empty list.
    #[must_use]
    pub const fn new() -> Self {
        const EMPTY: Placed = Placed { sprite: Sprite::Frost, x: 0, y: 0, skip: 0 };
        Self { items: [EMPTY; MAX_SPRITES], len: 0 }
    }

    /// The sprites, in the order in which they are drawn.
    #[must_use]
    pub fn as_slice(&self) -> &[Placed] {
        &self.items[..self.len]
    }

    /// Becomes empty again.
    pub const fn clear(&mut self) {
        self.len = 0;
    }

    fn push(&mut self, placed: Placed) {
        if let Some(slot) = self.items.get_mut(self.len) {
            *slot = placed;
            self.len += 1;
        }
    }

    /// A cell of the field, moved down by `drop` pixels: cut above the field.
    #[cfg(test)]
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

/// The ticks of the pair's birth: from the bud to the open flower.
const BIRTH_TICKS: u16 = 12;
/// The ticks of the turn, when the pair rotates.
const TURN_TICKS: u16 = 8;

/// The memory of the animations: how many ticks ago the pair was born and how many ago it
/// turned, and how the drawing follows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    born: u16,
    turned: u16,
    follow: Follow,
    /// The ticks seen, the clock of the swing.
    ticks: u32,
}

impl Look {
    /// A memory that animates nothing.
    #[must_use]
    pub const fn new() -> Self {
        Self { born: BIRTH_TICKS, turned: TURN_TICKS, follow: Follow::NEW, ticks: 0 }
    }

    /// A tick gone by, with its events and the game after the tick.
    pub fn observe(&mut self, events: impl Iterator<Item = Event>, game: &Game) {
        self.follow.observe(game);
        self.ticks = self.ticks.wrapping_add(1);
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

    /// The ticks seen so far.
    #[must_use]
    pub const fn ticks(&self) -> u32 {
        self.ticks
    }

    /// The frame of the pair: it is born from the bud and, when it turns, it really turns.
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

    /// The falling pair in this frame, `fifths` fifths of a tick after the last tick, to the
    /// pixel, and its frame: nothing if there is none. Its flowers sway and lean only when open
    /// ([`crate::sway`]).
    #[must_use]
    pub fn pair(&self, game: &Game, fifths: u8) -> Option<(PairPlace, Frame)> {
        let mut place = self.follow.place(game, fifths)?;
        let frame = self.pair_frame();
        if frame == Frame::Open {
            let clock = self.ticks.wrapping_mul(5).wrapping_add(u32::from(fifths.min(4)));
            let velocity = self.follow.velocity();
            place.sway = (sway::angle(clock, velocity, false), sway::angle(clock, velocity, true));
        }
        Some((place, frame))
    }

    /// The sprites of the field and of the previews for the game as it is now, with the squares
    /// of where the pair will land in the empty cells where it is not already. With `pair_too`
    /// also the pair, in the field, when the hardware sprites are missing.
    #[cfg(test)]
    #[must_use]
    pub fn sprites(&self, game: &Game, pair_too: bool) -> Sprites {
        let mut sprites = Sprites::new();
        self.sprites_into(game, pair_too, &mut sprites);
        sprites
    }

    /// Like [`Look::sprites`], into `sprites`: on the Amiga a returned list is copied with
    /// `memcpy`, and the drawing asked for it at every field.
    #[cfg(test)]
    pub fn sprites_into(&self, game: &Game, pair_too: bool, sprites: &mut Sprites) {
        sprites.clear();
        field_cells(game, |sprite, position| sprites.cell(sprite, position, 0));
        if let Phase::Playing(pair) = game.phase()
            && pair_too
        {
            let progress = game.progress();
            // The pair falls continuously between one row and the next.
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

/// The sprites of the cells without the falling pair: the settled flowers, those the wind carries
/// away and the landing squares, each still in its cell, in the order in which they are drawn.
#[cfg(test)]
pub fn field_cells(game: &Game, mut each: impl FnMut(Sprite, Position)) {
    let phase = game.phase();
    let board = game.board();
    for position in Position::all() {
        if let Some(sprite) = settled(&phase, position, board.cell(position)) {
            each(sprite, position);
        }
    }
    for (sprite, position) in outlines(&phase, board).into_iter().flatten() {
        each(sprite, position);
    }
}

/// The landing squares that are seen, outside the pair, in the order in which they are drawn:
/// the sprite and the cell.
pub(crate) fn outlines(phase: &Phase, board: &Board) -> [Option<(Sprite, Position)>; 2] {
    match phase {
        Phase::Playing(pair) => pair.landing(board).map(|landing| {
            (landing.position != pair.pivot() && landing.position != pair.satellite())
                .then_some((Sprite::Outline { place: landing.blossom.index() }, landing.position))
        }),
        _ => [None; 2],
    }
}

/// The previews in the ema, at the end of `sprites`: the next pair open, the one after in bud.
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

/// The flower settled in a cell, `None` if it is empty: open, or carried away by the wind in the
/// burst and, when the field is full, in the wave that sweeps it.
pub(crate) fn settled(phase: &Phase, position: Position, cell: Cell) -> Option<Sprite> {
    let blown = match phase {
        Phase::Clearing(mask) => mask.contains(position),
        Phase::Sweeping => true,
        _ => false,
    };
    match cell {
        Cell::Empty => None,
        Cell::Rare if blown => Some(Sprite::BlownRare),
        Cell::Rare => Some(Sprite::Rare { birth: Birth::Open }),
        Cell::Blossom(variety) if blown => Some(Sprite::Blown { place: Some(variety.index()) }),
        Cell::Blossom(variety) => Some(Sprite::Blossom { place: variety.index(), frame: Frame::Open }),
        Cell::Frost if blown => Some(Sprite::Blown { place: None }),
        Cell::Frost => Some(Sprite::Frost),
    }
}

/// The digits of a number, from the left, without allocating.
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
    fn the_start_knows_the_painting_of_every_month() {
        for month in 1..=12 {
            let date = Date { year: 2027, month, day: 1 };
            assert_eq!(painting_on(date), painting(Season::on(0, date)), "month {month}");
        }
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
    fn the_open_pair_sways_out_of_phase_and_leans_after_a_shift() {
        let mut game = game();
        let mut look = Look::new();
        while !matches!(game.phase(), Phase::Playing(_)) {
            let events = *game.step(Buttons::NONE);
            look.observe(events.iter(), &game);
        }
        let (place, frame) = look.pair(&game, 0).unwrap();
        assert_eq!((frame, place.sway), (Frame::Bud, (0, 0)), "the bud does not sway");
        let mut swings = Vec::new();
        for _ in 0..80 {
            let events = *game.step(Buttons::NONE);
            look.observe(events.iter(), &game);
            if let Some((place, Frame::Open)) = look.pair(&game, 2) {
                swings.push(place.sway);
            }
        }
        assert!(swings.iter().all(|(pivot, satellite)| pivot.abs() <= 63 && satellite.abs() <= 63));
        assert!(swings.iter().any(|(pivot, _)| *pivot > 50) && swings.iter().any(|(pivot, _)| *pivot < -50));
        assert!(swings.iter().any(|(pivot, satellite)| pivot != satellite), "out of phase");
        let events = *game.step(Buttons::RIGHT);
        look.observe(events.iter(), &game);
        let leans: Vec<i32> = (0..6)
            .filter_map(|_| {
                let events = *game.step(Buttons::NONE);
                look.observe(events.iter(), &game);
                look.pair(&game, 0)
                    .map(|(place, _)| i32::from(place.sway.0) - sway::swing(look.ticks * 5, false))
            })
            .collect();
        assert!(leans.iter().all(|lean| *lean > 0), "clockwise, towards the right: {leans:?}");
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
        // The flower in the hidden row stays out: only the one in the first row is seen.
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
        assert_eq!(outlines.len(), 2, "only the squares in the field, even with the pair on the sprites");
        assert!(outlines.iter().all(|sprite| matches!(sprite, Sprite::Outline { .. })));
        assert_eq!(in_field(true).len(), 4, "and the pair");
    }

    #[test]
    fn the_reference_game_shows_clears_sweeps_and_frost() {
        // The reference game: seed 2026, buttons from the xorshift with seed 11.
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
                _ => assert!(!blown, "only in the burst and in the wave"),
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
        // The cells on the left in row 10 and on the right in row 11 of the spring screen: the
        // frost, the lily of the valley bud in grey, not a wrong violet flower. In the first
        // season there are five kinds in play: the violet one is not there yet.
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
        assert_eq!((row(2).len(), row(2)[0], *row(2).last().unwrap()), (30, 5, 34), "the top side");
        assert_eq!(row(20), [3, 4, 35, 36]);
        assert_eq!(row(37).len(), 30);
        assert!(!outline(3, 2) && !outline(40, 20));
        // 34 hires interlaced pixels are 34 × 16/15 ≈ 36 lines wide: a square.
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
