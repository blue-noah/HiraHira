//! What moves, as sprites of mode 3: the pair, the blossoms that fall, the group in bloom and its
//! petals. A blossom that has come to rest stays a sprite until its cell is drawn ([`crate::field`]).
//!
//! **The bloom** has the desktop's times (ADR 0032): the group swells for a moment, then its
//! blossoms burst one after the other. Each grows and fades, which the V9968 does by itself, and lets
//! go of its petals. They start with a push to the right and a little upwards, the wind carries them,
//! gravity makes them fall slowly; they sway and spin, and end small. It is only for the eye: it goes
//! by frames, and the game knows nothing of it.
//!
//! **The list** begins with the petals, always in the same places: every frame only adds their
//! speeds, and what changes slowly, their speeds, their turn and their end, is looked at every
//! [`BEAT`] frames, each petal at a frame of its own. Without petals the list is sent without them.

use hirahira_core::{COLUMNS, Game, Pair, Phase, Position, VISIBLE_ROWS, Variety};

use crate::field::{CORNERS, WIDE};
use crate::screen::{CELL, FROST, Tile, assets};
use crate::vdp::{self, HIDE};

/// The sprites of the V9968, without the petals'.
const MAX: usize = 64 - PETALS;
/// The petals in flight at most. With the six of a row of blossoms they are fewer than the 16
/// sprites of a line.
const PETALS: usize = 12;

/// The frames in which the group swells, those between two bursts at most, those of all the bursts
/// at most, and those a blossom takes to burst.
const CHARGE: u16 = 6;
const BETWEEN: u16 = 4;
const CASCADE: u16 = 12;
const BURST: u16 = 6;
/// The parts of a frame in which the bursts are counted.
const PARTS: u16 = 16;

/// The frames between two looks at a petal: a power of two.
const BEAT: u8 = 8;
/// The life of a petal, in frames, and the last of them, in which it is small.
const LIFE: u8 = 104;
const SMALL: u8 = 24;
/// What the wind and gravity add to a petal's speed at a look, and the fastest fall, a fiftieth of a
/// cell a frame: in 1/256 of a pixel, as everything of the petals.
const WIND: i16 = 26;
const GRAVITY: i16 = 18;
const FALL: i16 = 80;
/// The petals sway to the sides: what it adds to their speed, look after look.
const SWAY: [i16; 8] = [70, 70, -70, -70, -70, -70, 70, 70];
/// The side of a petal, and of a small one.
const PETAL: u8 = 8;
const SMALL_PETAL: u8 = 5;

/// The eight bytes of a sprite: Y and its high bits, the height, translucency and palette set, X and
/// its high bits, the width, the tile.
type Sprite = [u8; 8];
/// The high bits of a coordinate below zero, and those of a Y below the screen: a hidden Y would end
/// the list.
const NEGATIVE: u8 = 3;
const BELOW: u8 = 1;

fn move_down(sprite: &mut Sprite, by: u8) {
    let (y, entered) = sprite[0].overflowing_add(by);
    sprite[0] = y;
    if entered {
        sprite[1] = 0;
    }
}

#[derive(Clone, Copy)]
struct Petal {
    x: u16,
    y: u16,
    speed_x: i16,
    speed_y: i16,
    /// The frames left; with none there is no petal.
    left: u8,
    phase: u8,
    /// The first of its tiles.
    tile: u8,
}

/// A blossom that falls: the rows left, and the column and the cell in which it stops.
#[derive(Clone, Copy)]
pub struct Fall {
    pub rows: u8,
    pub column: u8,
    pub cell: u8,
    pub tile: Tile,
}

/// A blossom of the group in bloom, and the corner of its cell.
#[derive(Clone, Copy)]
struct Bloom {
    tile: Tile,
    x: u8,
    y: u8,
}

/// The blossoms of the field that are sprites and the petals; the sprites of the frame.
#[repr(C)]
pub struct Sprites {
    /// The frame's: the petals.
    petal_list: [Sprite; PETALS],
    /// Then, ended by one hidden, the blossoms that fall or have just stopped, and the pair or the
    /// group.
    list: [Sprite; MAX + 1],
    count: usize,
    falls: [Fall; MAX],
    falling: usize,
    /// The pair, to look at it only when it changes, the Y of its sprites and whether it goes down.
    pair: Option<Pair>,
    pair_y: [u8; 2],
    pair_falls: bool,
    /// How far the falling blossoms have slid towards the row below.
    slid: u8,
    /// The first tile of the season.
    season: u8,
    /// The group in bloom, in the order in which its blossoms burst.
    group: [Bloom; MAX],
    group_size: usize,
    /// The parts of a frame between two bursts, and how many blossoms have burst.
    between: u16,
    burst: usize,
    petals: [Petal; PETALS],
    flying: bool,
    random: u16,
}

/// The set and the tile of a blossom or of the frost.
const fn look(tile: Tile) -> (u8, u8) {
    let set = assets::FIRST_SET as u8 + tile - 1;
    (set, if tile == FROST { assets::FROST_TILE as u8 } else { tile - 1 })
}

/// A frame of a petal. Apart, and short: the Z80 has registers for little more.
#[inline(never)]
fn glide(petal: &mut Petal, sprite: &mut Sprite) {
    petal.x = petal.x.wrapping_add_signed(petal.speed_x);
    [sprite[4], _] = petal.x.to_be_bytes();
    petal.y = petal.y.wrapping_add_signed(petal.speed_y);
    [sprite[0], _] = petal.y.to_be_bytes();
}

/// The look at a petal every [`BEAT`] frames.
#[inline(never)]
fn beat(petal: &mut Petal, sprite: &mut Sprite) {
    // Before it leaves the screen, also above: Y = 216 would end the list.
    if petal.left == 0 || sprite[4] >= 232 || sprite[0] >= 200 {
        petal.left = 0;
        sprite[1] = BELOW;
        return;
    }
    let beat = petal.phase.wrapping_add(petal.left / BEAT);
    petal.speed_x += WIND + SWAY[usize::from(beat & 7)];
    if petal.speed_y < FALL {
        petal.speed_y += GRAVITY;
    }
    if petal.left <= SMALL {
        sprite[2] = SMALL_PETAL;
        sprite[6] = SMALL_PETAL;
    }
    sprite[7] = petal.tile + (beat & 3);
}

impl Sprites {
    pub const fn new() -> Self {
        let petal = Petal { x: 0, y: 0, speed_x: 0, speed_y: 0, left: 0, phase: 0, tile: 0 };
        Self {
            petal_list: [[0, BELOW, 0, 0, 0, 0, 0, 0]; PETALS],
            list: [[HIDE; 8]; MAX + 1],
            count: 0,
            falls: [Fall { rows: 0, column: 0, cell: 0, tile: 0 }; MAX],
            falling: 0,
            pair: None,
            pair_y: [0; 2],
            pair_falls: false,
            slid: 0,
            season: 0,
            group: [Bloom { tile: 0, x: 0, y: 0 }; MAX],
            group_size: 0,
            between: 0,
            burst: 0,
            petals: [petal; PETALS],
            flying: false,
            random: 0x2545,
        }
    }

    /// Sends the frame's sprites to the V9968.
    pub fn show(&self) {
        // SAFETY: with `repr(C)` the petals' sprites are right before the others.
        let list = unsafe {
            let (start, petals) =
                if self.flying { (self.petal_list.as_ptr(), PETALS) } else { (self.list.as_ptr(), 0) };
            core::slice::from_raw_parts(start.cast::<u8>(), (petals + self.count) * 8 + 1)
        };
        vdp::sprites(list);
    }

    /// Nothing more moves, and from now on the sprites are those of season `season`.
    pub fn clear(&mut self, season: u8) {
        self.season = season * assets::SEASON_TILES as u8;
        for index in 0..PETALS {
            self.petals[index].left = 0;
            self.petal_list[index][1] = BELOW;
        }
        self.flying = false;
        self.start_field();
        self.pair = None;
        self.end();
    }

    /// The tile of the season's first blossom.
    pub const fn first_tile(&self) -> u8 {
        self.season
    }

    /// Forgets the blossoms: those of the field are about to be given again.
    pub const fn start_field(&mut self) {
        self.falling = 0;
        self.slid = 0;
        self.group_size = 0;
        self.burst = 0;
        self.count = 0;
    }

    pub const fn any_falling(&self) -> bool {
        let mut falling = 0;
        while falling < self.falling {
            if self.falls[falling].rows > 0 {
                return true;
            }
            falling += 1;
        }
        false
    }

    pub const fn any_petals(&self) -> bool {
        self.flying
    }

    /// A blossom as it is on the screen, at `x` and `y`; `above` if it is over the field.
    fn put(&mut self, tile: Tile, (x, y): (u8, u8), above: bool) {
        if self.count == MAX {
            return;
        }
        let (set, tile) = look(tile);
        // A sprite shows from the line below its Y.
        let y = y.wrapping_sub(1);
        let high = if above && y >= 0x80 { NEGATIVE } else { 0 };
        self.list[self.count] = [y, high, CELL as u8, set, x, 0, CELL as u8, self.season + tile];
        self.count += 1;
    }

    /// A blossom that falls, or has stopped if it has no rows left.
    pub fn fall(&mut self, fall: Fall, at: (u8, u8), above: bool) {
        if self.count < MAX {
            self.falls[self.count] = fall;
            self.put(fall.tile, at, above);
            self.falling = self.count;
        }
    }

    /// A blossom of the group in bloom.
    pub const fn bloom(&mut self, tile: Tile, (x, y): (u8, u8)) {
        if self.group_size < MAX {
            self.group[self.group_size] = Bloom { tile, x, y };
            self.group_size += 1;
        }
    }

    /// All the blossoms have been given.
    pub fn end_field(&mut self) {
        for index in 0..self.group_size {
            let Bloom { tile, x, y } = self.group[index];
            self.put(tile, (x, y), false);
        }
        self.group_size = self.count - self.falling;
        if self.group_size == 0 {
            return;
        }
        let gaps = (self.group_size as u16).saturating_sub(1).max(1);
        self.between = (CASCADE * PARTS / gaps).min(BETWEEN * PARTS);
    }

    /// The falling blossoms have gone down a row: gives to `land` those that stop, with their cell.
    pub fn drop_row(&mut self, mut land: impl FnMut(Fall)) {
        for index in 0..self.falling.min(MAX) {
            let fall = &mut self.falls[index];
            if fall.rows > 0 {
                fall.rows -= 1;
                if fall.rows == 0 {
                    land(*fall);
                }
                move_down(&mut self.list[index], CELL as u8 - self.slid);
            }
        }
        self.slid = 0;
    }

    /// Moves everything to this frame; `drawn` if the blossoms that have stopped are on the screen.
    pub fn step(&mut self, game: &Game, drawn: bool) {
        let phase = game.phase();
        if !matches!(phase, Phase::Clearing(_)) {
            self.group_size = 0;
        }
        if drawn && !matches!(phase, Phase::Settling | Phase::Clearing(_)) && self.falling > 0 {
            self.start_field();
            self.pair = None;
        }
        self.count = self.falling + self.group_size;
        match phase {
            Phase::Playing(pair) => self.follow_pair(game, pair),
            Phase::Settling => {
                let progress = game.progress();
                self.slide((progress.elapsed * CELL / progress.total.max(1)) as u8);
            }
            Phase::Clearing(_) => self.swell(game.progress().elapsed),
            Phase::Spawning | Phase::Sweeping => {}
        }
    }

    /// Moves the petals, if there are any.
    pub fn step_petals(&mut self) {
        if self.flying {
            self.fly();
        }
    }

    /// The list ends here.
    pub const fn end(&mut self) {
        self.list[self.count][0] = HIDE;
    }

    /// The pair. Between a row and the next it slides, if it can go down.
    fn follow_pair(&mut self, game: &Game, pair: Pair) {
        if self.pair != Some(pair) {
            self.pair = Some(pair);
            let kinds = pair.kinds();
            self.pair_falls = true;
            self.add_to_pair(game, pair.pivot(), kinds.pivot);
            self.add_to_pair(game, pair.satellite(), kinds.satellite);
        } else {
            self.count += 2;
        }
        if self.pair_falls {
            let progress = game.progress();
            let slid = (progress.elapsed * CELL / progress.total.max(1)) as u8;
            for (sprite, y) in self.list[self.falling..].iter_mut().zip(self.pair_y) {
                sprite[0] = y.wrapping_add(slid);
                // The hidden row is above the field: a Y below zero.
                sprite[1] = if sprite[0] >= 0xE0 { NEGATIVE } else { 0 };
            }
        }
    }

    #[inline(never)]
    fn add_to_pair(&mut self, game: &Game, position: Position, variety: Variety) {
        let cell = usize::from(position.row.index() * COLUMNS + position.column.index());
        self.pair_falls &= cell >= WIDE && game.board().cells()[cell - WIDE].is_empty();
        self.put(1 + variety.index(), CORNERS[cell], cell >= WIDE * usize::from(VISIBLE_ROWS));
        self.pair_y[self.count - self.falling - 1] = self.list[self.count - 1][0];
    }

    fn slide(&mut self, slid: u8) {
        let by = slid.wrapping_sub(self.slid);
        self.slid = slid;
        for index in 0..self.falling.min(MAX) {
            if self.falls[index].rows > 0 {
                move_down(&mut self.list[index], by);
            }
        }
    }

    /// The group, `elapsed` frames after it was found.
    fn swell(&mut self, elapsed: u16) {
        let mut start = CHARGE * PARTS;
        let now = elapsed * PARTS;
        for index in 0..self.group_size {
            let sprite = &mut self.list[self.falling + index];
            let Bloom { x, y, .. } = self.group[index];
            let grown = if now < start {
                (elapsed.min(CHARGE) / 2) as u8
            } else {
                let age = (now - start) / PARTS;
                if age >= BURST {
                    sprite[1] = BELOW;
                    start += self.between;
                    continue;
                }
                // Always clearer: 25%, 50%, 75% of the background.
                sprite[3] = sprite[3] & 0x0F | (1 + age as u8 / 2) << 6;
                4 + age as u8
            };
            sprite[0] = y - 1 - grown;
            sprite[2] = CELL as u8 + 2 * grown;
            sprite[4] = x - grown;
            sprite[6] = CELL as u8 + 2 * grown;
            start += self.between;
        }
        while self.burst < self.group_size && now >= CHARGE * PARTS + self.burst as u16 * self.between {
            let Bloom { tile, x, y } = self.group[self.burst];
            self.release(tile, (x, y));
            if self.group_size <= PETALS / 2 {
                self.release(tile, (x, y));
            }
            self.burst += 1;
        }
    }

    /// A petal of blossom `tile` leaves the cell at `at`, if there is room for it.
    pub fn release(&mut self, tile: Tile, (x, y): (u8, u8)) {
        let [low, high] = self.next_random().to_le_bytes();
        let Some(place) = self.petals.iter().position(|petal| petal.left == 0) else { return };
        let (petal, sprite) = (&mut self.petals[place], &mut self.petal_list[place]);
        let (x, y) = (x + (low & 7), y + (high & 7));
        *petal = Petal {
            x: u16::from_be_bytes([x, 0]),
            y: u16::from_be_bytes([y, 0]),
            speed_x: 40 + i16::from(low >> 1),
            speed_y: -i16::from(high >> 1),
            left: LIFE - (low & BEAT - 1),
            phase: high & 7,
            tile: self.season + assets::FIRST_PETAL as u8 + (tile - 1) * 4,
        };
        *sprite = [y, 0, PETAL, assets::FIRST_SET as u8 + tile - 1, x, 0, PETAL, petal.tile];
        self.flying = true;
    }

    /// Moves the petals.
    fn fly(&mut self) {
        self.flying = false;
        // By index, here and below: the start of a `zip` costs the Z80 as much as a petal.
        for index in 0..PETALS {
            let petal = &mut self.petals[index];
            if petal.left != 0 {
                let sprite = &mut self.petal_list[index];
                petal.left -= 1;
                glide(petal, sprite);
                if petal.left % BEAT == 0 {
                    beat(petal, sprite);
                }
                self.flying = true;
            }
        }
    }

    /// The petals' chance, a 16-bit xorshift, apart from the game's.
    const fn next_random(&mut self) -> u16 {
        let mut x = self.random;
        x ^= x << 7;
        x ^= x >> 9;
        x ^= x << 8;
        self.random = x;
        x
    }
}
