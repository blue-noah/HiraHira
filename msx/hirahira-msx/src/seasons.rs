//! The four seasons: their paintings, colours and sprites, from the ROM to the VRAM.
//!
//! Each season has a page of the VRAM, 64 KB as in the ROM: the painting, clean, and under it the
//! sheet of its blossoms and texts. Page 1 has the season that shows and page 3 the next one, or the
//! other way round: the game's quiet frames load it, 256 bytes each, so the change does not wait
//! for the ROM. The change itself is a mist of the paper's colour: the palette fades to it, the
//! screen is drawn again, and the new palette comes out of it. The game waits meanwhile.

use crate::living::Living;
use crate::screen::assets;
use crate::vdp::{self, Copy, Part};
use crate::{sound, wait_frames};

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
    /// The one that comes after it.
    next: u8,
    /// The page of the VRAM it is in.
    page: u8,
    /// The blocks of the next one already in the VRAM.
    loaded: u16,
    /// The light over its painting.
    pub living: Living,
}

/// The palette of `season`, `step` steps into the mist.
fn load_palette(season: u8, step: u8) {
    // A step is three blocks.
    let first = season * assets::FADE_STEPS as u8 + step;
    Part { length: assets::FADES.length, ..assets::FADES.block(first * 3) }.load_palette(0);
}

impl Seasons {
    /// Loads spring and the sprites of all the seasons, with the screen off.
    pub fn load() -> Self {
        for season in 0..assets::SEASONS as u8 {
            // A bank each.
            let patterns = Part { bank: assets::SPRITES.bank + season, ..assets::SPRITES };
            patterns.load(2, u16::from(season) << 14);
        }
        load_palette(0, 0);
        let mut seasons = Self { season: 0, next: 0, page: 3, loaded: 0, living: Living::new() };
        // Here, not in `turn`: there is no music yet.
        while seasons.loaded < PAGE_BLOCKS {
            seasons.prepare();
        }
        seasons.turn();
        seasons.living.start(0);
        seasons
    }

    /// A frame with nothing to draw: moves the light over the painting or, if there is `time` for it, loads
    /// a part of the next season. Until it is all there, at least every other time.
    pub fn rest(&mut self, time: bool) {
        if (self.loaded & 1 != 0 || !self.living.step()) && time {
            self.prepare();
        }
    }

    /// Loads a part of the next season, if any is left.
    pub fn prepare(&mut self) {
        if self.loaded < PAGE_BLOCKS {
            let block = self.loaded as u8;
            assets::PAGES.season(self.next).block(block).load(self.page ^ 2, self.loaded << 8);
            self.loaded += 1;
        }
    }

    /// The next season is spring, for another game: whether it is not the one that shows.
    pub const fn restart(&mut self) -> bool {
        if self.next != 0 && self.season != 0 {
            self.next = 0;
            self.loaded = 0;
        }
        self.season != 0
    }

    /// The next season is the one that shows: its painting is on the screen, alone.
    fn turn(&mut self) {
        while self.loaded < PAGE_BLOCKS {
            self.prepare();
            sound::frame();
        }
        self.season = self.next;
        self.next = (self.season + 1) % assets::SEASONS as u8;
        self.page ^= 2;
        self.loaded = 0;
        let row = u16::from(self.page) << 8;
        // SAFETY: only here.
        unsafe { SEASON_ROW = row };
        vdp::copy((0, row), (0, 0), (256, 212), Copy::Whole);
    }

    /// The mist hides the season that shows, and the next one takes its place: its number. What is
    /// over the painting is to be drawn, then [`Seasons::reveal`].
    pub fn hide(&mut self) -> u8 {
        for step in 1..assets::FADE_STEPS as u8 {
            self.mist(step);
        }
        self.turn();
        self.season
    }

    /// The season comes out of the mist.
    pub fn reveal(&mut self) {
        for step in (0..assets::FADE_STEPS as u8).rev() {
            self.mist(step);
        }
        self.living.start(self.season);
    }

    #[inline(never)]
    fn mist(&self, step: u8) {
        wait_frames(STEP_FRAMES);
        load_palette(self.season, step);
    }
}
