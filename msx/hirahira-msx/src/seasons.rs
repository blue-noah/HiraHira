//! The four seasons: their paintings, colours and sprites, from the ROM to the VRAM.
//!
//! Each season has a page of the VRAM, 64 KB as in the ROM: the painting, clean, and under it the
//! sheet of its blossoms and texts. Page 1 has the season that shows and page 3 the next one, or the
//! other way round: the game's quiet frames load it, 256 bytes each, so the change does not wait
//! for the ROM. The change itself is a mist of the paper's colour: the palette fades to it, the
//! screen is drawn again, and the new palette comes out of it. The game waits meanwhile.

use crate::screen::assets;
use crate::vdp::{self, Copy, Part};
use crate::wait_frames;

/// The blocks of 256 bytes of a page.
const PAGE_BLOCKS: u16 = 256;
/// The frames each step of the mist lasts.
const STEP_FRAMES: u8 = 2;

/// The first row of the page of the season that shows, with 256 rows a page: openMSX's script reads
/// it.
#[unsafe(no_mangle)]
pub static mut SEASON_ROW: u16 = 0;

/// The first row of the clean painting.
pub fn row() -> u16 {
    // SAFETY: only `Seasons` writes it, and nothing interrupts it.
    unsafe { SEASON_ROW }
}

pub struct Seasons {
    /// The one that shows, from 0, spring.
    season: u8,
    /// The page of the VRAM it is in.
    page: u8,
    /// The blocks of the next one already in the VRAM.
    loaded: u16,
}

const fn after(season: u8) -> u8 {
    (season + 1) % assets::SEASONS as u8
}

/// The palette of `season`, `step` steps into the mist.
fn load_palette(season: u8, step: u8) {
    // A step is three blocks.
    let first = season * assets::FADE_STEPS as u8 + step;
    Part { length: assets::FADES.length, ..assets::FADES.block(first * 3) }.load_palette(0);
}

impl Seasons {
    /// Holds the place while [`Seasons::change`] draws.
    pub const NONE: Self = Self { season: 0, page: 0, loaded: 0 };

    /// Loads spring and the sprites of all the seasons, with the screen off.
    pub fn load() -> Self {
        assets::SPRITES.load(2, 0);
        load_palette(0, 0);
        let mut seasons = Self { season: assets::SEASONS as u8 - 1, page: 3, loaded: 0 };
        seasons.turn();
        seasons
    }

    /// Loads a part of the next season, if any is left.
    pub fn prepare(&mut self) {
        if self.loaded < PAGE_BLOCKS {
            let block = self.loaded as u8;
            assets::PAGES.season(after(self.season)).block(block).load(self.page ^ 2, self.loaded << 8);
            self.loaded += 1;
        }
    }

    /// The next season is the one that shows: its painting is on the screen, alone.
    fn turn(&mut self) {
        while self.loaded < PAGE_BLOCKS {
            self.prepare();
        }
        self.season = after(self.season);
        self.page ^= 2;
        self.loaded = 0;
        let row = u16::from(self.page) << 8;
        // SAFETY: only here.
        unsafe { SEASON_ROW = row };
        vdp::copy((0, row), (0, 0), (256, 212), Copy::Whole);
    }

    /// The change to the next season, whose number it gives to `draw`, which draws what is over the
    /// painting while the mist hides it.
    pub fn change(&mut self, draw: impl FnOnce(u8)) {
        for step in 1..assets::FADE_STEPS as u8 {
            wait_frames(STEP_FRAMES);
            load_palette(self.season, step);
        }
        self.turn();
        draw(self.season);
        for step in (0..assets::FADE_STEPS as u8).rev() {
            wait_frames(STEP_FRAMES);
            load_palette(self.season, step);
        }
    }
}
