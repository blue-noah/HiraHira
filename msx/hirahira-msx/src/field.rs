//! The cells of the field on the screen: what each must show, and the queue of those to draw.

use hirahira_core::{COLUMNS, ROWS, VISIBLE_ROWS};

use crate::screen::{BENT, CELL, EMPTY, FROST, Tile, assets, clean, draw_tile};

pub const WIDE: usize = COLUMNS as usize;
const CELLS: usize = WIDE * VISIBLE_ROWS as usize;
/// Room for every cell, and for some to be there twice.
const QUEUE: usize = CELLS + 24;

/// The line below the field.
const FLOOR: u8 = (assets::FIELD_Y + VISIBLE_ROWS as u16 * CELL) as u8;
/// The corner of each cell of the core's field: the hidden row is above the screen's.
pub const CORNERS: [(u8, u8); WIDE * ROWS as usize] = {
    let mut corners = [(0, 0); WIDE * ROWS as usize];
    let mut cell = 0;
    while cell < corners.len() {
        let x = assets::FIELD_X as usize + cell % WIDE * CELL as usize;
        let y = FLOOR.wrapping_sub((cell / WIDE + 1) as u8 * CELL as u8);
        corners[cell] = (x as u8, y);
        cell += 1;
    }
    corners
};

/// The cells as they are on the screen, from the bottom row, as the core's: openMSX's script compares
/// them with the VRAM.
#[unsafe(no_mangle)]
pub static mut SHOWN: [Tile; CELLS] = [EMPTY; CELLS];

fn shown() -> &'static mut [Tile; CELLS] {
    // SAFETY: only `Field` uses it, one call at a time, and openMSX.
    unsafe { &mut *core::ptr::addr_of_mut!(SHOWN) }
}

pub struct Field {
    /// What each cell must show.
    want: [Tile; CELLS],
    /// The blossoms at rest in each column.
    pub heights: [u8; WIDE],
    /// The cells that are not as they must be are all here. One that is here twice, or has changed
    /// again, may already be right.
    queue: [u8; QUEUE],
    queued: usize,
}

impl Field {
    pub const fn new() -> Self {
        Self { want: [EMPTY; CELLS], heights: [0; WIDE], queue: [0; QUEUE], queued: 0 }
    }

    /// An empty field, as it is on the screen.
    pub fn clear(&mut self) {
        *shown() = [EMPTY; CELLS];
        self.want = [EMPTY; CELLS];
        self.heights = [0; WIDE];
        self.queued = 0;
    }

    /// All the cells are drawn.
    pub const fn done(&self) -> bool {
        self.queued == 0
    }

    /// From now on `cell` must show `tile`; the hidden row does not show.
    pub fn set(&mut self, cell: u8, tile: Tile) {
        let cell = usize::from(cell);
        if cell < CELLS && self.want[cell] != tile {
            self.want[cell] = tile;
            if self.queued == QUEUE {
                self.queue_all();
            } else {
                self.queue[self.queued] = cell as u8;
                self.queued += 1;
            }
        }
    }

    /// A blossom comes to rest in `cell`, in `column`.
    pub fn land(&mut self, column: u8, cell: u8, tile: Tile) {
        self.heights[usize::from(column)] += 1;
        self.set(cell, tile);
    }

    /// The wind bends the blossom at the top of `column`: its cell, if there is one that bends.
    pub fn bend(&mut self, column: u8) -> Option<u8> {
        let height = self.heights[usize::from(column)].checked_sub(1)?;
        let cell = height * COLUMNS + column;
        let tile = *self.want.get(usize::from(cell))?;
        (tile != EMPTY && tile < FROST).then(|| {
            self.set(cell, tile | BENT);
            cell
        })
    }

    /// The blossom in `cell`, if it is still there, is straight again.
    pub fn straighten(&mut self, cell: u8) {
        let tile = self.want[usize::from(cell)];
        if tile & BENT != 0 {
            self.set(cell, tile & !BENT);
        }
    }

    /// What `cell` must show, but for the wind.
    pub const fn wanted(&self, cell: usize) -> Tile {
        self.want[cell] & !BENT
    }

    /// Draws every cell: there is nothing on the screen but the painting.
    pub fn redraw(&mut self) {
        *shown() = [EMPTY; CELLS];
        self.queue_all();
        self.draw(u8::MAX);
    }

    /// Makes the queue again, of the cells that are not right.
    fn queue_all(&mut self) {
        self.queued = 0;
        for (cell, (shown, want)) in shown().iter().zip(&self.want).enumerate() {
            if shown != want {
                self.queue[self.queued] = cell as u8;
                self.queued += 1;
            }
        }
    }

    /// Draws the last cells of the queue, with `copies` copies at most.
    pub fn draw(&mut self, mut copies: u8) {
        while copies > 0 && self.queued > 0 {
            let cell = usize::from(self.queue[self.queued - 1]);
            let want = self.want[cell];
            let shown = &mut shown()[cell];
            if *shown != want {
                let place = (u16::from(CORNERS[cell].0), u16::from(CORNERS[cell].1));
                copies -= 1;
                if *shown != EMPTY {
                    clean(place, (CELL, CELL));
                    *shown = EMPTY;
                } else {
                    draw_tile(want, place);
                    *shown = want;
                }
            }
            if *shown == want {
                self.queued -= 1;
            }
        }
    }
}
