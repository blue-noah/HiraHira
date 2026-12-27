//! What moves, as sprites of mode 3: the pair, the blossoms that fall, the group in bloom and its
//! petals, the rare blossom that opens, and the plants of the garden. A blossom that has come to rest stays a sprite until its cell is drawn ([`crate::field`]).
//!
//! **The bloom** has the desktop's times (ADR 0032): the group swells for a moment, then its
//! blossoms burst one after the other. Each grows and fades, which the V9968 does by itself, drawn on
//! 32 dots, two sprites side by side, and lets go of its petals. They start with a push to the right and a little upwards, the wind carries them,
//! gravity makes them fall slowly; they sway and spin, and end small. It is only for the eye: it goes
//! by frames, and the game knows nothing of it.
//!
//! **The list** begins with what is always in the same places: the plants of the garden and the rare
//! blossom that opens, then the petals. They stay in the VRAM, in both of the tables that take turns, and
//! are sent again only when they change. Every frame only adds to the petals their
//! speeds, and what changes slowly, their speeds, their turn and their end, is looked at every
//! [`BEAT`] frames, each petal at a frame of its own.
//!
//! **What crosses the air**, petals, specks, leaves or snow by season, comes before all of them. Its flights
//! are in the ROM, sprites ready for the table, and go there without passing here ([`Sprites::drift`]).

use hirahira_core::{COLUMNS, Game, Orientation, Pair, Phase, Progress, VISIBLE_ROWS};

use crate::field::{CORNERS, WIDE};
use crate::motion::{Motion, OPEN};
use crate::screen::{CELL, EMPTY, FROST, RARE, Tile, assets};
use crate::vdp::{self, END};

/// The sprites of the V9968, without the petals' and the fixed ones.
/// One less, for the end of the list.
const MAX: usize = 63 - PETALS - FIXED - AIR;
/// The petals in flight at most. With the six of a row of blossoms they are fewer than the 16
/// sprites of a line.
const PETALS: usize = 12;

/// Those that cross the air, and the frames between two steps of theirs, about a pixel each: a power of two.
const AIR: usize = assets::FLYING as usize;
const DRIFT: u8 = 4;
/// The bytes of a step, in a bank of them.
const AIR_STEP: u16 = (AIR * 8) as u16;
const _: () = assert!(assets::AIR.address == 0x8000 && assets::AIR_STEPS * AIR_STEP == 0x4000);

/// The plants of the garden, one a column, and after them the rare blossom that opens: always in the list.
const PLANTS: usize = COLUMNS as usize;
const BIRTH: usize = PLANTS;
const FIXED: usize = PLANTS + 1;
/// The growth of a plant, in steps of [`PLANT_STEP`] that change how it looks: 128 in all.
const PLANT_BITS: u16 = 7;
const PLANT_STEP: u8 = 32;
/// The middle of the plants, on the lower rod of the scroll, and the side of one in bud, in pixels: a dot
/// more every step.
const PLANT_Y: u8 = (assets::FIELD_Y + 16 * VISIBLE_ROWS as u16 + 4) as u8;
const PLANT: u8 = 6;

/// The side of a rare blossom that opens, every [`BIRTH_STEP`] ticks: from a bud, and a little more than
/// open before the end. As long as the desktop's.
const OPENING: [u8; 9] = [8, 12, 14, 16, 16, 18, 18, 16, 16];
const BIRTH_STEP: u8 = 3;
const BIRTH_TICKS: u8 = OPENING.len() as u8 * BIRTH_STEP;
/// The grains of pollen it lets go when it is born.
const POLLEN: u8 = 3;

/// The frames in which the group swells, those between two bursts at most, those of all the bursts
/// at most, and those a blossom takes to burst.
const CHARGE: u16 = 6;
const BETWEEN: u16 = 4;
const CASCADE: u16 = 12;
const BURST: u16 = 6;
/// The tables of sprites of the V9968: one shows while the other is written.
const TABLES: u8 = 2;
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
/// How much faster those that a gust carries across the picture start.
const CARRIED: i16 = 384;
/// The petals sway to the sides: what it adds to their speed, look after look.
const SWAY: [i16; 8] = [70, 70, -70, -70, -70, -70, 70, 70];
/// The left of the tablet with the score, less a petal, its width with one, and its end.
const TABLET_X: u8 = (assets::EMA_X - PETAL as u16) as u8;
const TABLET_WIDTH: u8 = assets::EMA_WIDTH as u8 + PETAL;
const TABLET_END: u8 = assets::EMA_Y as u8 + 96;
/// The side of a petal, and of a small one.
const PETAL: u8 = 8;
const SMALL_PETAL: u8 = 5;

/// The eight bytes of a sprite: Y and its high bits, the height, translucency and palette set, X and
/// its high bits, the width, the tile.
pub type Sprite = [u8; 8];
/// The high bits of a coordinate below zero, and those of a Y below the screen: a hidden Y would end
/// the list.
const NEGATIVE: u8 = 3;
pub const BELOW: u8 = 1;

fn move_down(sprite: &mut Sprite, by: u8) {
    let (y, entered) = sprite[0].overflowing_add(by);
    sprite[0] = y;
    if entered {
        sprite[1] = 0;
    }
}

#[derive(Clone, Copy)]
pub struct Petal {
    pub x: u16,
    pub y: u16,
    pub speed_x: i16,
    pub speed_y: i16,
    /// The frames left; with none there is no petal.
    left: u8,
    phase: u8,
    /// The first of its tiles.
    pub tile: u8,
}

impl Petal {
    pub const NONE: Self = Self { x: 0, y: 0, speed_x: 0, speed_y: 0, left: 0, phase: 0, tile: 0 };
}

/// A blossom that falls: the rows left, and the column and the cell in which it stops.
#[derive(Clone, Copy)]
pub struct Fall {
    pub rows: u8,
    pub column: u8,
    pub cell: u8,
    pub tile: Tile,
}

/// The rare blossom that opens, where the gust left it, while it falls.
struct Birth {
    fall: Fall,
    x: u8,
    y: u8,
    ticks: u8,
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
    /// Hidden: the table has here what crosses the air.
    air_list: [Sprite; AIR],
    /// The frame's: the plants and the rare blossom that opens.
    fixed_list: [Sprite; FIXED],
    /// Then the petals.
    petal_list: [Sprite; PETALS],
    /// Then, ended by one hidden, the blossoms that fall or have just stopped, and the pair or the
    /// group.
    list: [Sprite; MAX + 1],
    count: usize,
    /// In how many of the V9968's two tables the fixed sprites, and the petals, are old, and in how many
    /// all is.
    old_fixed: u8,
    old_petals: u8,
    old_all: u8,
    /// The air's step in the ROM, the bank of the season's flights, the frames it has lasted, and the table that has had it first.
    air: vdp::Part,
    air_bank: u8,
    air_frames: u8,
    air_table: u8,
    /// Whether the season's entrance has begun.
    air_entered: bool,
    falls: [Fall; MAX],
    falling: usize,
    /// The pair, to look at it only when it changes: the column of its pivot and its orientation, its row,
    /// its corner, the lowest row it can go to, and the squares under it.
    pair: Option<(u8, Orientation)>,
    pair_row: u8,
    pair_x: u8,
    pair_y: i16,
    rest: u8,
    /// The ticks of a row at the last frame, and the pixels of a tick.
    pace: u16,
    pace_step: u8,
    /// The tiles of its blossoms, open and in the first of their frames.
    pair_open: [u8; 2],
    pair_frames: [u8; 2],
    squares: usize,
    motion: Motion,
    /// How far the falling blossoms have slid towards the row below.
    slid: u8,
    /// The group in bloom, in the order in which its blossoms burst.
    group: [Bloom; MAX],
    group_size: usize,
    /// The parts of a frame between two bursts, and how many blossoms have burst.
    between: u16,
    burst: usize,
    petals: [Petal; PETALS],
    flying: bool,
    birth: Option<Birth>,
    /// The growth of all the plants as it shows, and as it will be; the garden of the core, and how much of
    /// it was grown at the last look.
    shown: u16,
    growth: u16,
    garden: u16,
    grown: u16,
    /// The plants bent by the wind, a bit each.
    bent: u8,
    random: u16,
}

/// The set of the frost and of the rare blossom.
const LAST_SET: u8 = assets::FIRST_SET as u8 + FROST - 1;

/// The set and the tile of a blossom, of the frost or of the rare blossom.
#[inline(always)]
const fn look(tile: Tile) -> (u8, u8) {
    // Only the last two are out of the ordinary, and a comparison finds them both.
    if tile < FROST {
        (assets::FIRST_SET as u8 + tile - 1, tile - 1)
    } else if tile == FROST {
        (LAST_SET, assets::FROST_TILE as u8)
    } else {
        (LAST_SET, assets::RARE_TILE as u8)
    }
}

/// The pixels gone down towards the next row, `elapsed * CELL / total`, a bit at a time: the compiler's
/// division costs four times as much. A row takes fewer than 128 ticks.
#[inline(never)]
const fn slid(progress: Progress) -> u8 {
    let (mut rest, total) = (progress.elapsed as u8, progress.total as u8);
    if rest >= total {
        return CELL as u8;
    }
    let mut pixels = 0;
    let mut bit = CELL as u8 / 2;
    while bit != 0 {
        rest <<= 1;
        if rest >= total {
            rest -= total;
            pixels |= bit;
        }
        bit >>= 1;
    }
    pixels
}

/// The tile of frame `frame` of blossom `tile` in the pair.
const fn frame_tile(tile: Tile, frame: u8) -> u8 {
    assets::FIRST_FRAME as u8 + (tile - 1) * assets::FRAMES as u8 + frame
}
/// The y of the corner of row 0.
const FLOOR_Y: i16 = CORNERS[0].1 as i16;
/// The high bits of the Y of a pattern of 16 × 32 dots, half of a blossom that bursts.
const TALL: u8 = 1 << 6;

/// A frame of a petal. Apart, and short: the Z80 has registers for little more.
#[inline(never)]
pub fn glide(petal: &mut Petal, sprite: &mut Sprite) {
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
    // Before the tablet, whose numbers it would cover, it fades: at the next look it is gone.
    if sprite[4].wrapping_add(8 * ((petal.speed_x >> 8) as u8).wrapping_add(1)) >= TABLET_X
        && sprite[0] < TABLET_END
        && sprite[4] < TABLET_X + TABLET_WIDTH
    {
        sprite[3] |= 2 << 6;
        petal.left = BEAT;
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
    if petal.tile != assets::POLLEN_TILE as u8 {
        sprite[7] = petal.tile + (beat & 3);
    }
}

impl Sprites {
    pub const fn new() -> Self {
        Self {
            air_list: [[0, BELOW, 0, 0, 0, 0, 0, 0]; AIR],
            fixed_list: [[0, BELOW, 0, 0, 0, 0, 0, 0]; FIXED],
            petal_list: [[0, BELOW, 0, 0, 0, 0, 0, 0]; PETALS],
            list: [[END[0], END[1], 0, 0, 0, 0, 0, 0]; MAX + 1],
            count: 0,
            old_fixed: TABLES,
            old_petals: TABLES,
            old_all: TABLES,
            air: vdp::Part { length: AIR_STEP, ..assets::AIR },
            air_bank: assets::AIR.bank,
            air_frames: 0,
            air_table: 0,
            air_entered: false,
            falls: [Fall { rows: 0, column: 0, cell: 0, tile: 0 }; MAX],
            falling: 0,
            pair: None,
            pair_row: 0,
            pair_x: 0,
            pair_y: 0,
            rest: 0,
            pace: 0,
            pace_step: 0,
            pair_open: [0; 2],
            pair_frames: [0; 2],
            squares: 0,
            motion: Motion::new(),
            slid: 0,
            group: [Bloom { tile: 0, x: 0, y: 0 }; MAX],
            group_size: 0,
            between: 0,
            burst: 0,
            petals: [Petal::NONE; PETALS],
            flying: false,
            birth: None,
            shown: 0,
            growth: 0,
            garden: 0,
            grown: 0,
            bent: 0,
            random: 0x2545,
        }
    }

    /// Sends to the V9968 the frame's sprites that its hidden table does not have.
    pub fn show(&mut self) {
        let mut after = AIR + FIXED + PETALS;
        if self.old_fixed | self.old_petals | self.old_all != 0 {
            after = if self.old_all > 0 {
                0
            } else if self.old_fixed > 0 {
                AIR
            } else {
                AIR + FIXED
            };
            // Otherwise the table is the same as the last time.
            if vdp::sprites_shown() {
                self.old_fixed = self.old_fixed.saturating_sub(1);
                self.old_petals = self.old_petals.saturating_sub(1);
                self.old_all = self.old_all.saturating_sub(1);
            }
        }
        // SAFETY: with `repr(C)` the air's sprites, the fixed ones, the petals' and the others are one after the other.
        let list = unsafe {
            let start = self.air_list.as_ptr().add(after);
            core::slice::from_raw_parts(
                start.cast::<u8>(),
                (AIR + FIXED + PETALS - after + self.count) * 8 + END.len(),
            )
        };
        vdp::sprites(list, after as u8);
    }

    /// Something else has been written in the V9968's tables.
    pub const fn forget_tables(&mut self) {
        self.old_fixed = TABLES;
        self.old_petals = TABLES;
        self.old_all = TABLES;
        self.air_frames = 0;
    }

    /// What crosses the air goes on by a step every [`DRIFT`] calls, one a frame that has time for it. A step
    /// is in one piece in the ROM, and after the last one comes the first.
    pub fn drift(&mut self) {
        // The tables are about to be written from here, without the air.
        if self.old_all != 0 {
            return;
        }
        // The two tables take the step one after the other.
        match self.air_frames {
            0 => {
                self.air.address += AIR_STEP;
                if self.air.address == 0xC000 {
                    self.air.address = 0x8000;
                    // The first step of the entrance, if it has not begun, or of the flights.
                    if core::mem::replace(&mut self.air_entered, true) {
                        self.air.bank = self.air_bank;
                    }
                }
                self.air_table = vdp::hidden_table();
                self.air.load(0, u16::from_be_bytes([vdp::SPRITES[usize::from(self.air_table)], 0]));
            }
            1 => {
                let table = vdp::hidden_table();
                if table == self.air_table {
                    return;
                }
                self.air.load(0, u16::from_be_bytes([vdp::SPRITES[usize::from(table)], 0]));
            }
            _ => {}
        }
        self.air_frames = (self.air_frames + 1) % DRIFT;
    }

    /// Nothing more moves, and from now on the sprites are those of season `season`.
    pub fn clear(&mut self, season: u8) {
        vdp::patterns(season);
        // The season's entrance, in the banks after those of the flights.
        self.air_bank = assets::AIR.bank + season;
        self.air.bank = self.air_bank + assets::SEASONS as u8;
        self.air.address = 0xC000 - AIR_STEP;
        self.air_entered = false;
        for index in 0..PETALS {
            self.petals[index].left = 0;
            self.petal_list[index][1] = BELOW;
        }
        self.flying = false;
        self.birth = None;
        self.fixed_list[BIRTH][1] = BELOW;
        self.plant(self.garden);
        self.forget_tables();
        self.start_field();
        self.pair = None;
        self.end();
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
        self.list[self.count] = [y, high, CELL as u8, set, x, 0, CELL as u8, tile];
        self.count += 1;
    }

    /// A blossom that falls, or has stopped if it has no rows left: whether there is a sprite for it.
    pub fn fall(&mut self, fall: Fall, at: (u8, u8), above: bool) -> bool {
        let room = self.count < MAX;
        if room {
            self.falls[self.count] = fall;
            self.put(fall.tile, at, above);
            self.falling = self.count;
        }
        room
    }

    /// The gust has left a rare blossom at `(x, y)`: it opens from a bud, also while it falls.
    pub fn bear(&mut self, fall: Fall, (x, y): (u8, u8)) {
        self.birth = Some(Birth { fall, x, y, ticks: 0 });
        for _ in 0..POLLEN {
            self.release(RARE, (x, y));
        }
    }

    pub const fn any_birth(&self) -> bool {
        self.birth.is_some()
    }

    /// The rare blossom is open and has stopped.
    pub const fn has_opened(&self) -> bool {
        matches!(&self.birth, Some(Birth { fall: Fall { rows: 0, .. }, ticks: BIRTH_TICKS.., .. }))
    }

    /// The rare blossom that was opening is about to be drawn: its sprite goes after that.
    pub fn end_birth(&mut self) -> Option<Fall> {
        self.birth.take().map(|birth| birth.fall)
    }

    /// The rare blossom, `ticks` after the last frame, or its sprite away once it is drawn in its cell.
    #[inline(never)]
    fn open(&mut self, ticks: u8) {
        self.old_fixed = TABLES;
        let sprite = &mut self.fixed_list[BIRTH];
        let Some(birth) = &mut self.birth else {
            sprite[1] = BELOW;
            return;
        };
        let side = OPENING[usize::from(birth.ticks / BIRTH_STEP).min(OPENING.len() - 1)];
        birth.ticks = birth.ticks.saturating_add(ticks);
        let slid = if birth.fall.rows > 0 { self.slid } else { 0 };
        let corner = CELL as u8 / 2 - side / 2;
        let (y, x) = (birth.y + slid + corner - 1, birth.x + corner);
        *sprite = [y, 0, side, LAST_SET, x, 0, side, assets::RARE_TILE as u8];
    }

    /// Bare plants for a `garden` that flowers when it has grown so much, or none if it is zero.
    pub fn plant(&mut self, garden: u16) {
        self.garden = garden;
        (self.shown, self.growth, self.grown) = (0, 0, 0);
        self.bent = 0;
        for plant in 0..PLANTS {
            self.fixed_list[plant][1] = BELOW;
            if garden != 0 {
                self.show_plant(plant as u8);
            }
        }
    }

    /// The garden has grown to `grown`: the plants catch up with it, frame after frame.
    pub fn grow(&mut self, grown: u16) {
        if grown != self.grown {
            self.grown = grown;
            self.growth = (grown << PLANT_BITS) / self.garden * PLANTS as u16;
        }
        let (from, to) = (self.shown, self.growth);
        if from == to {
            return;
        }
        self.shown = if to > from { from + (to - from) / 16 + 1 } else { from - (from - to) / 16 - 1 };
        // Those between the two, which are nearly always one.
        let (first, last) = (from.min(self.shown) >> PLANT_BITS, from.max(self.shown) >> PLANT_BITS);
        for plant in first..=last.min(PLANTS as u16 - 1) {
            self.show_plant(plant as u8);
        }
        self.old_fixed = TABLES;
    }

    /// The wind bends plant `plant`, or leaves it.
    pub fn bend_plant(&mut self, plant: u8, bent: bool) {
        if self.garden != 0 {
            let bit = 1 << plant;
            self.bent = if bent { self.bent | bit } else { self.bent & !bit };
            self.show_plant(plant);
            self.old_fixed = TABLES;
        }
    }

    /// Plant `plant`, from the left: they come into flower one after the other, each from a faint bud.
    #[inline(never)]
    fn show_plant(&mut self, plant: u8) {
        const WHOLE: u16 = 1 << PLANT_BITS;
        let grown = self.shown.saturating_sub(u16::from(plant) << PLANT_BITS).min(WHOLE) as u8;
        let step = grown / PLANT_STEP;
        let side = PLANT + step;
        // A frame of the pair, and whether a quarter of the background shows.
        let (tile, clear) = match step {
            0 | 1 => (frame_tile(plant + 1, step), 1),
            2 | 3 => (frame_tile(plant + 1, 2), 0),
            _ if self.bent >> plant & 1 != 0 => (frame_tile(plant + 1, assets::BENT_FRAME as u8), 0),
            _ => (plant, 0),
        };
        let x = assets::FIELD_X as u8 + plant * CELL as u8 + (CELL as u8 - side) / 2;
        self.fixed_list[usize::from(plant)] =
            [PLANT_Y - side / 2 - 1, 0, side, clear << 6 | assets::FIRST_SET as u8 + plant, x, 0, side, tile];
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
        if let Some(Birth { fall, y, .. }) = &mut self.birth
            && fall.rows > 0
        {
            fall.rows -= 1;
            *y += CELL as u8;
            if fall.rows == 0 {
                // It is drawn when it has opened.
                land(Fall { tile: EMPTY, ..*fall });
            }
        }
        self.slid = 0;
    }

    /// Another pair is born.
    pub const fn new_pair(&mut self) {
        self.pair = None;
        self.motion.restart();
    }

    /// The pair turns.
    pub const fn turn_pair(&mut self) {
        self.motion.turn();
    }

    /// Moves everything to this frame, `ticks` after the last; `drawn` if the blossoms that have stopped
    /// are on the screen, `heights` how many are at rest in each column.
    pub fn step(&mut self, game: &Game, drawn: bool, ticks: u8, heights: &[u8; WIDE]) {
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
            Phase::Playing(pair) => self.follow_pair(game, pair, ticks, heights),
            Phase::Settling => {
                self.slide(slid(game.progress()));
            }
            Phase::Clearing(_) => self.swell(game.progress().elapsed),
            Phase::Spawning | Phase::Sweeping => {}
        }
        if self.birth.is_some() || drawn && self.fixed_list[BIRTH][1] != BELOW {
            self.open(ticks);
        }
    }

    /// Moves the petals, if there are any.
    pub fn step_petals(&mut self) {
        if self.flying {
            self.fly();
        }
    }

    /// The list ends here.
    #[inline(never)]
    pub const fn end(&mut self) {
        self.list[self.count][0] = END[0];
        self.list[self.count][1] = END[1];
    }

    /// The pair, drawn as it catches up with the game ([`Motion`]), and the squares of where it will land,
    /// on the blossoms at rest, `heights` for each column.
    fn follow_pair(&mut self, game: &Game, pair: Pair, ticks: u8, heights: &[u8; WIDE]) {
        if self.falling > MAX - 4 {
            return;
        }
        let (row, place) = (pair.pivot().row.index(), (pair.pivot().column.index(), pair.orientation()));
        let sideways = self.pair != Some(place);
        let moved = sideways || self.pair_row != row;
        if moved {
            self.pair_row = row;
            // Next to its place the pair covers the squares.
            if sideways || row <= self.rest + 1 {
                self.look_at_pair(pair, heights);
            }
            self.pair = Some(place);
            self.pair_y = FLOOR_Y - i16::from(row) * CELL as i16;
        }
        let progress = game.progress();
        let falls = row > self.rest;
        let mut y = self.pair_y;
        if falls {
            y += i16::from(slid(progress));
        }
        // When the pair goes down faster the drawing must not jump either.
        if moved || self.pace != progress.total {
            if self.pace != progress.total {
                self.pace = progress.total;
                self.pace_step = slid(Progress { elapsed: 1, ..progress });
            }
            self.motion.jump(y, if falls { ticks * self.pace_step } else { 0 });
            if sideways {
                self.motion.go(self.pair_x, place.1);
            }
        }
        let (x, y) = self.motion.follow(y, ticks);
        let (right, down) = self.motion.around();
        let frames = self.motion.frames();
        self.place(0, x, y, frames.0);
        self.place(1, x + i16::from(right), y + i16::from(down), frames.1);
        self.count += 2 + self.squares;
    }

    /// Blossom `blossom` of the pair, 0 or 1, at `(x, y)`, in its frame `frame`.
    #[inline(never)]
    fn place(&mut self, blossom: usize, x: i16, y: i16, frame: u8) {
        let sprite = &mut self.list[self.falling + blossom];
        // A sprite shows from the line below its Y. Above the screen and on its left they are negative.
        let y = y - 1;
        sprite[0] = y as u8;
        sprite[1] = (y >> 8) as u8 & NEGATIVE;
        sprite[4] = x as u8;
        sprite[5] = (x >> 8) as u8 & NEGATIVE;
        sprite[7] = if frame == OPEN { self.pair_open[blossom] } else { self.pair_frames[blossom] + frame };
    }

    /// The pair is in other columns, has turned, or is about to land: its sprites, the lowest row for its
    /// pivot, and the squares under it.
    #[inline(never)]
    fn look_at_pair(&mut self, pair: Pair, heights: &[u8; WIDE]) {
        let (pivot, satellite) = (pair.pivot(), pair.satellite());
        let (column, beside) = (pivot.column.index(), satellite.column.index());
        let (row, other) = (pivot.row.index(), satellite.row.index());
        let (mut lands, mut lands_beside) = (heights[usize::from(column)], heights[usize::from(beside)]);
        // One on the other, or side by side.
        if row > other {
            lands += 1;
        } else if other > row {
            lands_beside += 1;
        }
        self.rest = if column == beside { lands } else { lands.max(lands_beside) };
        self.pair_x = CORNERS[usize::from(column)].0;

        let count = self.falling;
        self.count = count + 2;
        let kinds = pair.kinds();
        let tiles = [1 + kinds.pivot.index(), 1 + kinds.satellite.index()];
        for (blossom, &tile) in tiles.iter().enumerate() {
            // The rest is written at every frame, by `place`.
            let sprite = &mut self.list[self.falling + blossom];
            sprite[2] = CELL as u8;
            sprite[3] = assets::FIRST_SET as u8 + tile - 1;
            sprite[6] = CELL as u8;
            self.pair_open[blossom] = tile - 1;
            self.pair_frames[blossom] = frame_tile(tile, 0);
        }
        let covered =
            |column_of: u8, at: u8| column_of == column && at == row || column_of == beside && at == other;
        if lands < VISIBLE_ROWS && !covered(column, lands) {
            self.put_square(tiles[0], lands * COLUMNS + column);
        }
        if lands_beside < VISIBLE_ROWS && !covered(beside, lands_beside) {
            self.put_square(tiles[1], lands_beside * COLUMNS + beside);
        }
        self.squares = self.count - count - 2;
        self.count = count;
    }

    /// The square of where blossom `tile` will land.
    #[inline(never)]
    fn put_square(&mut self, tile: Tile, cell: u8) {
        self.put(tile, CORNERS[usize::from(cell)], false);
        self.list[self.count - 1][7] = assets::SQUARE_TILE as u8;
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
        // The right halves of the blossoms that burst are after the group.
        self.count = self.falling + self.group_size;
        for index in 0..self.group_size {
            let sprite = &mut self.list[self.falling + index];
            let Bloom { tile, x, y } = self.group[index];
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
                let grown = 4 + age as u8;
                if self.count < MAX && tile < FROST {
                    let side = CELL as u8 / 2 + grown;
                    let left = assets::FIRST_BLOOM as u8 + (tile - 1) * 2;
                    *sprite = [y - 1 - grown, TALL, 2 * side, sprite[3], x - grown, 0, side, left];
                    let mut right = *sprite;
                    right[4] = x + CELL as u8 / 2;
                    right[7] = left + 1;
                    self.list[self.count] = right;
                    self.count += 1;
                    start += self.between;
                    continue;
                }
                grown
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
        let [low, high] = chance(&mut self.random).to_le_bytes();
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
            tile: match tile {
                FROST => assets::FROST_PETAL as u8,
                RARE => assets::POLLEN_TILE as u8,
                _ => assets::FIRST_PETAL as u8 + (tile - 1) * 4,
            },
        };
        *sprite = [y, 0, PETAL, look(tile).0, x, 0, PETAL, petal.tile];
        self.old_petals = TABLES;
        self.flying = true;
    }

    /// The wind carries a petal of blossom `tile` across the picture, from the left at `y`; in winter it is
    /// snow, which is what the palette has.
    pub fn carry(&mut self, tile: Tile, y: u8) {
        let Some(place) = self.petals.iter().position(|petal| petal.left == 0) else { return };
        self.release(tile, (0, y));
        self.petals[place].speed_x += CARRIED;
    }

    /// Moves the petals.
    fn fly(&mut self) {
        self.old_petals = TABLES;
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
}

/// The petals' chance, a 16-bit xorshift, apart from the game's.
#[inline(never)]
pub const fn chance(random: &mut u16) -> u16 {
    let mut x = *random;
    x ^= x << 7;
    x ^= x >> 9;
    x ^= x << 8;
    *random = x;
    x
}
