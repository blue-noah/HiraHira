//! The game's loop: 60 ticks a second, whatever the frames.
//!
//! The interrupt counts the frames ([`vdp::frames`]). After each one the sprites are moved first,
//! while the beam is still above the field, then the ticks are played and the cells that changed
//! are drawn.

use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;

use hirahira_core::{Event, Game, Phase, Progress, Rules};

use crate::menu::{self, Menu};
use crate::screen::{Changes, Screen, assets};
use crate::{controls, far, marks, note, sound, splash, vdp};

unsafe extern "C" {
    /// Turns the interrupts on and waits for one.
    fn halt();
}

/// The BIOS's description of the machine: bit 7 set at 50 Hz.
const MSX_ID: *const u8 = 0x002B as *const u8;
/// The ticks played after a frame at most. A few take longer, and a change of season much longer: the
/// time over this is let go.
const CATCH_UP: u8 = 4;

/// The seed of the game, which openMSX's script changes before the game starts.
#[unsafe(no_mangle)]
pub static mut GAME_SEED: u32 = 0;
/// Other than zero, the game has the rules of the reference game, [`Rules::default`]: only openMSX's
/// script asks for them, before the game starts.
#[unsafe(no_mangle)]
pub static mut GAME_RULES: u8 = 0;
/// The score, the pairs and the seasons, for openMSX's script.
#[unsafe(no_mangle)]
pub static mut GAME_STATE: [u32; 3] = [0; 3];

/// The only screen and the only game. They have fixed addresses, which the compiler then writes in the
/// instructions of all that works on them: for the Z80 a field of theirs costs a third of one reached
/// through a pointer, or on the stack.
static mut SCREEN: MaybeUninit<Screen> = MaybeUninit::uninit();
static mut GAME: MaybeUninit<Game> = MaybeUninit::uninit();

/// Waits for `frames` frames to start, with the music.
pub fn wait_frames(frames: u8) {
    for _ in 0..frames {
        next_frame(vdp::frames());
        sound::frame();
    }
}

/// Waits for the frame after `seen`.
fn next_frame(seen: u8) {
    while vdp::frames() == seen {
        // SAFETY: the BIOS serves the interrupt.
        unsafe { halt() };
    }
}

/// The menu, a game, and the menu again, for ever.
pub fn run() -> ! {
    // SAFETY: the BIOS is in page 0.
    let fifty = unsafe { MSX_ID.read_volatile() } & 0x80 != 0;
    vdp::serve_frames();
    vdp::screen(fifty, assets::BORDER as u8);
    sound::start(fifty);
    // SAFETY: the only reference, in a function that is called once and does not end.
    let screen = unsafe { &mut *addr_of_mut!(SCREEN) };
    let mut menu = Menu::new();
    // Before the loader's theme: the sound may be off.
    far(menu::recall, &mut menu);
    far(splash::open, screen);
    // SAFETY: `splash::open` has written it.
    let screen = unsafe { screen.assume_init_mut() };
    loop {
        far(menu::open, &mut menu);
        play(screen, &mut menu, fifty);
    }
}

/// Plays the game of the menu and keeps its points: in an endless game those from a full field to the next
/// (ADR 0027), until the player leaves it. Today's garden ends by itself, and only then it counts.
fn play(screen: &mut Screen, menu: &mut Menu, fifty: bool) {
    let seed = announce(menu.seed);
    // SAFETY: only openMSX writes it, while `announce` waits for it.
    let reference = unsafe { addr_of_mut!(GAME_RULES).read_volatile() } != 0;
    let rules = if reference { Rules::REFERENCE } else { menu.rules };
    let game = Game::new(rules, seed).expect("the rules are valid");
    // SAFETY: the only reference: the one of the game before went with its call.
    let game = unsafe { (*addr_of_mut!(GAME)).write(game) };
    screen.start(game);
    // The menu's music goes on, unless the last game was left in another season.
    if sound::season() != 0 {
        sound::play_season(0);
    }
    note(marks::GAME);

    let mut seen = vdp::frames();
    // At 50 Hz a frame is six fifths of a tick.
    let mut fifths = 0;
    let mut changes = Changes::default();
    let today = game.rules().pairs != 0;
    // The gust has begun to sweep a full field: the points until then are in the menu.
    let (mut swept, mut season) = (false, false);
    loop {
        next_frame(seen);
        let orders = controls::orders();
        if orders & controls::SOUND != 0 {
            sound::mute(!sound::muted());
        }
        if orders & !controls::SOUND != 0 {
            far(if orders & controls::PAUSE != 0 { menu::pause } else { menu::ask }, menu);
            if menu.leaves {
                if !today {
                    menu.score = game.score() - screen.since;
                    far(menu::keep, menu);
                }
                screen.leave();
                return;
            }
            screen.resume();
            note(marks::RESUMED);
            // The time of the question, or of the pause, does not count.
            seen = vdp::frames();
            continue;
        }
        note(marks::DRAW);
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
        changes.clear();
        let mut quiet = true;
        for _ in 0..ticks {
            let buttons = controls::buttons();
            note(marks::TICK);
            let events = game.step(buttons);
            note(marks::TICKED);
            if !events.is_empty() {
                changes.hear(events);
                quiet = false;
                note(marks::SOUND);
                sound::hear(events);
                // Not `Events::contains`, which compares whole events: 1 KB of code.
                for event in events.iter() {
                    match event {
                        Event::SeasonChanged => season = true,
                        Event::SeasonOver => swept = true,
                        _ => {}
                    }
                }
                if season {
                    season = false;
                    sound::change_season(game.seasons_passed() as u8 & 3);
                }
                if swept && matches!(game.phase(), Phase::Sweeping) {
                    menu.score = game.score();
                }
                note(marks::SOUNDED);
            }
            changes.look(game);
            // Today's garden ends with its gust, as on the desktop: no season follows.
            if !swept {
                continue;
            }
            let Progress { elapsed, total } = game.progress();
            if !matches!(game.phase(), Phase::Sweeping) {
                // The points of the next field count from here.
                swept = false;
                let score = menu.score;
                menu.score = score - screen.since;
                screen.since = score;
                far(menu::keep, menu);
            } else if today && elapsed + 1 >= total {
                note(marks::ENDED);
                far(menu::keep, menu);
                screen.leave();
                far(menu::results, menu);
                return;
            }
        }
        screen.draw(game, &changes, frames > 1);
        screen.show_sprites();
        if changes.season {
            // The time of the mist does not count either.
            seen = vdp::frames();
        }
        if quiet && vdp::frames() == now {
            sound::spare();
        }
        if changes.any() {
            // SAFETY: written only here, and read only by openMSX.
            unsafe {
                addr_of_mut!(GAME_STATE).write_volatile([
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
        let place = addr_of_mut!(GAME_SEED);
        place.write_volatile(seed);
        note(marks::END);
        place.read_volatile()
    }
}
