//! The game's loop: 60 ticks a second, whatever the frames.
//!
//! The BIOS's interrupt counts the frames. After each one the sprites are moved first, while the
//! beam is still above the field, then the ticks are played and the cells that changed are drawn.

use hirahira_core::{Buttons, Game, Rules};

use crate::screen::{Changes, Screen};
use crate::{controls, marks, note};

unsafe extern "C" {
    /// Turns the interrupts on and waits for one.
    fn halt();
}

/// The BIOS's count of the frames, its low byte.
const JIFFY: *const u8 = 0xFC9E as *const u8;
/// The BIOS's description of the machine: bit 7 set at 50 Hz.
const MSX_ID: *const u8 = 0x002B as *const u8;
/// The ticks played after a frame at most. A few take longer, and a change of season much longer: the
/// time over this is let go.
const CATCH_UP: u8 = 4;

/// The seed of the game, which openMSX's script changes before the game starts.
#[unsafe(no_mangle)]
pub static mut GAME_SEED: u32 = 0;
/// The score, the pairs and the seasons, for openMSX's script.
#[unsafe(no_mangle)]
pub static mut GAME_STATE: [u32; 3] = [0; 3];

fn jiffy() -> u8 {
    // SAFETY: a variable of the BIOS.
    unsafe { JIFFY.read_volatile() }
}

/// Waits for `frames` frames to start.
pub fn wait_frames(frames: u8) {
    for _ in 0..frames {
        let seen = jiffy();
        while jiffy() == seen {
            // SAFETY: the BIOS serves the interrupt.
            unsafe { halt() };
        }
    }
}

/// Plays for ever: a season that ends starts another.
pub fn run() -> ! {
    // SAFETY: the BIOS is in page 0.
    let fifty = unsafe { MSX_ID.read_volatile() } & 0x80 != 0;
    let mut screen = Screen::load(fifty);
    let mut game = Game::new(Rules::default(), wait_for_start()).expect("the default rules are valid");
    note(marks::GAME);

    let mut seen = jiffy();
    // At 50 Hz a frame is six fifths of a tick.
    let mut fifths = 0;
    let mut changes = Changes::default();
    loop {
        while jiffy() == seen {
            // SAFETY: the BIOS serves the interrupt.
            unsafe { halt() };
        }
        note(marks::DRAW);
        screen.show_sprites();
        let now = jiffy();
        let frames = now.wrapping_sub(seen).min(CATCH_UP);
        seen = now;
        let mut ticks = frames;
        if fifty {
            fifths += frames;
            if fifths >= 5 {
                fifths -= 5;
                ticks += 1;
            }
        }
        changes.clear();
        for _ in 0..ticks {
            let buttons = controls::buttons();
            note(marks::TICK);
            let events = game.step(buttons);
            note(marks::TICKED);
            changes.hear(events);
            changes.look(&game);
        }
        screen.draw(&game, &changes, frames > 1);
        if changes.any() {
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

/// Waits for a button that rotates, and makes the seed from the time it took.
fn wait_for_start() -> u32 {
    let mut seed = 1_u32;
    loop {
        seed = seed.wrapping_add(1);
        let buttons = controls::buttons();
        if buttons.contains(Buttons::ROTATE_CLOCKWISE) {
            break;
        }
    }
    // SAFETY: written only here; read back because openMSX's script may have changed it.
    unsafe {
        let place = core::ptr::addr_of_mut!(GAME_SEED);
        place.write_volatile(seed);
        note(marks::END);
        place.read_volatile()
    }
}
