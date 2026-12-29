//! Hana-fubuki (ADR 0036): while the game's drawings go into the VRAM a storm of petals turns on the
//! washi, and those that land paint an ensō around the title. A key or a button cuts it short.
//!
//! The converter has drawn the picture and worked out where each petal lands, and when
//! (`crates/hirahira_assets/src/msx/splash.rs`): the picture waits in page 3 of the VRAM, and each stamp
//! of the ensō is a copy. The storm is worked out here: its petals turn around the middle and come
//! nearer as they go out.

use core::mem::MaybeUninit;

use crate::controls::{self, BACK, CHOOSE};
use crate::screen::{Screen, assets};
use crate::seasons::{STEP_FRAMES, Seasons};
use crate::sprites::{BELOW, Petal, Sprite, chance, glide};
use crate::vdp::{self, Copy, END, Part};
use crate::{marks, note, sound, wait_frames};

/// The first row of the picture's page, and its clean rows at the top.
const PICTURE: u16 = 3 << 8;
const CLEAN: u16 = 16;
/// The petals of the storm, and the most that land at a time.
const STORM: usize = 26;
const LANDING: usize = 8;
/// The bytes the ROM gives at a time, those of a frame of the path, and its frames.
const CHUNK: usize = 32;
const STEP: usize = 4;
const FRAMES: u16 = assets::SPLASH_FRAMES;
/// The frames between two bells of the theme, ten in all: they rise as the ensō closes.
const BELL: u16 = FRAMES / 10;
/// The side of a petal in the middle.
const SMALLEST: u8 = 4;
/// The looks between two changes of a petal of the storm: a power of two.
const BEAT: u8 = 4;
/// The frames of a look at the storm.
const PACE: u8 = 2;
/// The looks for which a petal that lands is seen, and how far away it comes from: less near the left edge.
const FLIGHT: u8 = assets::SPLASH_FLIGHT as u8 / PACE;
const FROM: (u8, u8) = (48, 20);
/// The blocks of 256 bytes loaded in a look.
const BLOCKS: u8 = 3;
/// The blocks of a season's patterns.
const PATTERNS: u8 = 64;

struct Splash {
    storm: [Petal; STORM],
    landing: [Petal; LANDING],
    /// The looks before each of them is on the ground.
    left: [u8; LANDING],
    next: usize,
    path: [u8; CHUNK],
    list: [Sprite; STORM + LANDING + 1],
    random: u16,
}

/// At a fixed address, for the Z80's sake, and at zero when the ROM starts.
static mut SPLASH: Splash = Splash {
    storm: [Petal::NONE; STORM],
    landing: [Petal::NONE; LANDING],
    left: [0; LANDING],
    next: 0,
    path: [0; CHUNK],
    list: [[0; 8]; STORM + LANDING + 1],
    random: 0,
};

/// The storm, then the garden in spring, with the game's screen on it: `screen` is written. In the far bank
/// ([`crate::far`]).
pub extern "C" fn open(screen: &mut MaybeUninit<Screen>) {
    let mut seasons = Seasons::new();
    play(&mut seasons);
    screen.write(Screen::open(seasons));
}

/// Shows the storm while the sprites, the menu's texts and the first season go into the VRAM: when it
/// ends, all is of the paper's colour.
#[optimize(size)]
fn play(seasons: &mut Seasons) {
    // SAFETY: the only reference, in a function that is called once.
    let splash = unsafe { &mut *core::ptr::addr_of_mut!(SPLASH) };
    // What shows from the first frame: the petals, the paper and the texts.
    assets::SPLASH.load(3, 0);
    assets::SPRITES.load(2, 0);
    load_palette(0);
    let mut row = 0;
    while row < 212 {
        vdp::copy((0, PICTURE), (0, row), (256, CLEAN), Copy::Whole);
        row += CLEAN;
    }
    for text in assets::SPLASH_TEXTS {
        show((text.x, text.y), (text.width, text.height));
    }
    splash.start();
    vdp::sprites(&END, 0);
    vdp::show();
    note(marks::PICTURE);
    sound::play_season(sound::THEME);

    let mut rest = Rest { block: 0, season: 1 };
    let (mut frame, mut look) = (0, 0);
    let (mut bell, mut rings) = (0, BELL);
    let mut seen = vdp::frames();
    while frame < FRAMES && controls::menu() & (CHOOSE | BACK) == 0 {
        while vdp::frames().wrapping_sub(seen) < PACE {
            wait_frames(1);
        }
        let now = vdp::frames();
        vdp::sprites(splash.list.as_flattened(), 0);
        // The ensō keeps the time, whatever a look at the storm takes.
        for _ in 0..now.wrapping_sub(seen) {
            if frame < FRAMES {
                splash.step(frame);
                frame += 1;
            }
        }
        seen = now;
        if frame >= rings {
            sound::ring(bell);
            bell += 1;
            rings += BELL;
        }
        splash.blow(look);
        look = look.wrapping_add(1);
        for _ in 0..BLOCKS {
            rest.load(seasons);
        }
    }
    sound::play_season(0);
    for step in 1..assets::FADE_STEPS as u8 {
        wait_frames(STEP_FRAMES);
        load_palette(step);
    }
    vdp::sprites(&END, 0);
    while rest.load(seasons) {
        sound::frame();
    }
    note(marks::OPENED);
}

/// The splash's palette, `step` steps into the paper.
fn load_palette(step: u8) {
    Part { length: assets::FADES.length, ..assets::SPLASH_FADES.block(step * 3) }.load_palette(0);
}

/// Shows a part of the picture.
fn show(at: (u16, u16), size: (u16, u16)) {
    vdp::copy((at.0, PICTURE + at.1), at, size, Copy::Whole);
}

/// What is still to be loaded, a block at a time: the patterns of the other seasons, the menu's texts,
/// then the first season's painting.
struct Rest {
    block: u8,
    season: u8,
}

impl Rest {
    /// Loads a block: whether there was one.
    #[optimize(size)]
    #[inline(never)]
    fn load(&mut self, seasons: &mut Seasons) -> bool {
        let count = assets::SEASONS as u8;
        if self.season > count {
            return seasons.prepare();
        }
        let blocks = if self.season == count {
            let address = assets::MENU_Y + u16::from(self.block) << 8;
            assets::MENU.block(self.block).load(0, address);
            (assets::MENU.length >> 8) as u8
        } else {
            // A bank each.
            let patterns = Part { bank: assets::SPRITES.bank + self.season, ..assets::SPRITES };
            let address = u16::from(self.season) << 14 | u16::from(self.block) << 8;
            patterns.block(self.block).load(2, address);
            PATTERNS
        };
        self.block += 1;
        if self.block == blocks {
            self.block = 0;
            self.season += 1;
        }
        true
    }
}

impl Splash {
    #[optimize(size)]
    fn start(&mut self) {
        self.random = 0x2545;
        for sprite in &mut self.list {
            *sprite = [0, BELOW, 0, 0, 0, 0, 0, 0];
        }
        self.list[STORM + LANDING] = [END[0], END[1], 0, 0, 0, 0, 0, 0];
        for index in 0..STORM {
            let kind = index as u8 % 6;
            let sprite = &mut self.list[LANDING + index];
            sprite[1] = 0;
            // With no size it would be as large as the screen.
            sprite[2] = SMALLEST;
            sprite[6] = SMALLEST;
            sprite[3] = assets::FIRST_SET as u8 + kind;
            self.storm[index].tile = assets::FIRST_PETAL as u8 + kind * 4;
            // All over the screen.
            self.put(index, 0xBF, [index as u8 * 73, index as u8 * 151]);
        }
    }

    /// Frame `frame` of the path.
    #[optimize(size)]
    #[inline(never)]
    fn step(&mut self, frame: u16) {
        let at = frame as usize % (CHUNK / STEP) * STEP;
        if at == 0 {
            let chunk = (frame / (CHUNK / STEP) as u16) as u8;
            let mut part = assets::SPLASH_PATH.block(chunk >> 3);
            part.address += u16::from(chunk & 7) * CHUNK as u16;
            part.read(&mut self.path);
        }
        if self.path[at] != 0 {
            let side = assets::SPLASH_STAMP;
            show((u16::from(self.path[at]), u16::from(self.path[at + 1])), (side, side));
        }
        if self.path[at + 2] != 0 {
            self.fall((self.path[at + 2], self.path[at + 3]));
        }
    }

    /// Another petal will land at `(x, y)`: it comes from the left and from above.
    #[optimize(size)]
    #[inline(never)]
    fn fall(&mut self, (x, y): (u8, u8)) {
        let index = self.next;
        self.next = (index + 1) % LANDING;
        let kind = index as u8 % 6;
        let (petal, sprite) = (&mut self.landing[index], &mut self.list[index]);
        let from = x.saturating_sub(FROM.0);
        petal.x = u16::from(from) << 8;
        petal.y = u16::from(y - FROM.1) << 8;
        petal.speed_x = i16::from(x - from) * (256 / i16::from(FLIGHT));
        petal.speed_y = i16::from(FROM.1) * 256 / i16::from(FLIGHT);
        self.left[index] = FLIGHT;
        let tile = assets::FIRST_PETAL as u8 + kind * 4 + (index as u8 & 3);
        *sprite = [y - FROM.1, 0, 9, assets::FIRST_SET as u8 + kind, from, 0, 9, tile];
    }

    /// The storm.
    #[inline(never)]
    fn blow(&mut self, look: u8) {
        for index in 0..LANDING {
            let left = self.left[index];
            if left != 0 {
                self.left[index] = left - 1;
                glide(&mut self.landing[index], &mut self.list[index]);
                if left == 1 {
                    self.list[index][1] = BELOW;
                }
            }
        }
        for index in 0..STORM {
            glide(&mut self.storm[index], &mut self.list[LANDING + index]);
            if (look ^ index as u8) & (BEAT - 1) == 0 {
                self.beat(index, look / BEAT);
            }
        }
    }

    /// The look at a petal every [`BEAT`] looks: it turns around the middle, and goes out.
    #[optimize(size)]
    #[inline(never)]
    fn beat(&mut self, index: usize, turn: u8) {
        let petal = &mut self.storm[index];
        let [x, y] = [petal.x, petal.y].map(|at| i16::from(at.to_be_bytes()[0]));
        let (right, down) = (x - assets::SPLASH_X as i16, y - assets::SPLASH_Y as i16);
        // In a look, 1/16 of a radian and 1/64 further out.
        petal.speed_x = right * 4 - down * 16;
        petal.speed_y = right * 16 + down * 4;
        // Where it will be at the next look.
        let (next_x, next_y) = (x + petal.speed_x / 64, y + petal.speed_y / 64);
        let sprite = &mut self.list[LANDING + index];
        let far = right.unsigned_abs().max(down.unsigned_abs());
        let size = SMALLEST + (far / 16) as u8;
        sprite[2] = size;
        sprite[6] = size;
        sprite[7] = petal.tile + (turn + index as u8 & 3);
        if !(0..240).contains(&next_x) || !(0..208).contains(&next_y) {
            // Another is born near the middle.
            let at = chance(&mut self.random).to_le_bytes();
            self.put(index, 0x3F, at);
        }
    }

    /// Puts a petal around the middle, at the bits of `[x, y]` in `spread`: it stands still until the next
    /// look.
    #[optimize(size)]
    #[inline(never)]
    fn put(&mut self, index: usize, spread: u8, [x, y]: [u8; 2]) {
        let petal = &mut self.storm[index];
        let from = |middle: u16, by: u8| u16::from(middle as u8 - spread / 2 + (by & spread)) << 8;
        petal.x = from(assets::SPLASH_X, x);
        petal.y = from(assets::SPLASH_Y, y);
        petal.speed_x = 0;
        petal.speed_y = 0;
    }
}
