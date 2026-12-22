//! The game's loop: 60 ticks a second, whatever the frames.
//!
//! The interrupt counts the frames ([`vdp::frames`]). After each one the sprites are moved first,
//! while the beam is still above the field, then the ticks are played and the cells that changed
//! are drawn.

use hirahira_core::{Event, Game, Rules};

use crate::menu::{self, Menu};
use crate::screen::{Changes, Screen};
use crate::{controls, marks, note, sound, vdp};

unsafe extern "C" {
    /// Turns the interrupts on and waits for one.
    fn halt();
}

/// The BIOS's description of the machine: bit 7 set at 50 Hz.
const MSX_ID: *const u8 = 0x002B as *const u8;
/// The ticks played after a frame at most. The search of the groups takes up to six frames: the
/// blossoms have settled and nothing moves, so the time over this is let go.
const CATCH_UP: u8 = 4;

/// The seed of the game, which openMSX's script changes before the game starts.
#[unsafe(no_mangle)]
pub static mut GAME_SEED: u32 = 0;
/// The score, the pairs and the seasons, for openMSX's script.
#[unsafe(no_mangle)]
pub static mut GAME_STATE: [u32; 3] = [0; 3];

/// The menu, a game, and the menu again, for ever.
pub fn run() -> ! {
    // SAFETY: the BIOS is in page 0.
    let fifty = unsafe { MSX_ID.read_volatile() } & 0x80 != 0;
    vdp::serve_frames();
    vdp::screen(fifty);
    let mut screen = Screen::load();
    vdp::show();
    sound::start(fifty);
    sound::play_season(0);
    let mut menu = Menu::new();
    loop {
        let seed = announce(menu.play(&mut screen));
        menu::keep(play(&mut screen, &mut menu, seed, fifty));
    }
}

/// Plays a game until the player leaves it, and gives its score. It has no other end: a season that
/// is over starts another.
fn play(screen: &mut Screen, menu: &mut Menu, seed: u32, fifty: bool) -> u32 {
    let mut game = Game::new(Rules::default(), seed).expect("the default rules are valid");
    screen.start(&game);
    // The menu's music goes on, unless the last game was left in another season.
    if sound::season() != 0 {
        sound::play_season(0);
    }
    note(marks::GAME);

    let mut seen = vdp::frames();
    // At 50 Hz a frame is six fifths of a tick.
    let mut fifths = 0;
    loop {
        while vdp::frames() == seen {
            // SAFETY: the BIOS serves the interrupt.
            unsafe { halt() };
        }
        if controls::escape() {
            if menu.leaves(screen) {
                return game.score();
            }
            screen.follow_pair(&game);
            screen.start(&game);
            note(marks::RESUMED);
            // The time of the question does not count.
            seen = vdp::frames();
            continue;
        }
        note(marks::DRAW);
        screen.move_pair();
        let now = vdp::frames();
        let frames = now.wrapping_sub(seen).min(CATCH_UP);
        seen = now;
        note(marks::SOUND);
        sound::frame();
        note(marks::SOUNDED);
        let mut ticks = frames;
        if fifty {
            fifths += frames;
            if fifths >= 5 {
                fifths -= 5;
                ticks += 1;
            }
        }
        let mut changes = Changes::default();
        for _ in 0..ticks {
            let buttons = controls::buttons();
            note(marks::TICK);
            let events = game.step(buttons);
            note(marks::TICKED);
            changes.hear(events);
            if !events.is_empty() {
                note(marks::SOUND);
                sound::hear(events);
                if events.contains(Event::SeasonChanged) {
                    sound::change_season(game.seasons_passed() as u8 & 3);
                }
                note(marks::SOUNDED);
            }
            changes.look(&game);
        }
        screen.follow_pair(&game);
        if changes.any() {
            screen.draw(&game, &changes);
            // SAFETY: written only here, and read only by openMSX.
            unsafe {
                core::ptr::addr_of_mut!(GAME_STATE).write_volatile([
                    game.score(),
                    game.pieces(),
                    u32::from(game.seasons_passed()),
                ]);
            }
        }
        note(marks::DRAWN);
    }
}

/// Shows `seed` to openMSX's script, which may change it.
fn announce(seed: u32) -> u32 {
    // SAFETY: used only here and by openMSX.
    unsafe {
        let place = core::ptr::addr_of_mut!(GAME_SEED);
        place.write_volatile(seed);
        note(marks::END);
        place.read_volatile()
    }
}
