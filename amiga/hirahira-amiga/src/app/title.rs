//! The second part of the program: from the title screen to a game and back, with what is saved on the
//! disk.

use hirahira_amiga_core::SEED;
use hirahira_core::{Game, Rules};
use hirahira_garden::{Date, Season};

use crate::controls::Joystick;
use crate::extras::Quiet;
use crate::fubuki;
use crate::loader::Loader;
use crate::look;
use crate::memory::{Memory, Owned};
use crate::packed::PackedCell;
use crate::paula;
use crate::pond::screen::Pond;
use crate::save::{Save, Seasons};
use crate::service::Machine;
use crate::start::{Host, RETURN_FAIL, RETURN_OK, SAVE, Start, today};
use crate::sys::dos::Dos;
use crate::sys::{debug, exec, peek16};
use crate::today::Play;
use crate::trace;

use super::canvas::Canvas;
use super::images::{SHEET_CELLS, chip_blocks};
use super::input::read_registers;
use super::{Pieces, World, place};

/// The machine for the service ema: the processor from exec's `AttnFlags`, the ROM from exec's
/// version.
#[optimize(size)]
pub(super) fn machine() -> Machine {
    /// `AttnFlags` and `lib_Version` of ExecBase.
    const ATTN_FLAGS: usize = 296;
    const VERSION: usize = 20;
    // SAFETY: ExecBase is always there.
    let (flags, version) = unsafe { (peek16(exec::base(), ATTN_FLAGS), peek16(exec::base(), VERSION)) };
    // AROS's exec is version 50 or later, the Kickstarts up to 47 (as `Display::remakes`).
    let aros = version >= 50;
    debug::print(
        b"machine: AttnFlags %lx, exec %ld, AROS %ld\n\0",
        &[u32::from(flags), u32::from(version), u32::from(aros)],
    );
    Machine::new(flags, version, aros)
}

/// The 68030's data cache: turned on with `None`, returning the previous bits; put back as it was
/// with those bits. AROS leaves it off, and without it every variable on the stack costs an access
/// to Fast RAM. On the 68020 there is none, and the call does nothing.
fn data_cache(before: Option<u32>) -> u32 {
    let bits = exec::CACRF_ENABLE_D | exec::CACRF_DBE;
    exec::cache_control(before.unwrap_or(bits), bits)
}

/// Writes them, with no requester if the disk is protected or full: then they last until the game is
/// left.
#[optimize(size)]
fn write_save(dos: Option<Dos>, save: &Save) {
    let Some(dos) = dos else { return };
    let mut quiet = Quiet::new();
    quiet.on();
    let file = dos.open_new(SAVE);
    let mut written = 0;
    if file != 0 {
        // SAFETY: the file just opened, then closed.
        unsafe {
            written = dos.write(file, &save.bytes());
            dos.close(file);
        }
    }
    quiet.off();
    debug::print(b"save: %ld bytes written\n\0", &[written]);
}

/// The second part of the program: from the pond to a game and back, until Quit; the demo plays once,
/// and so does the game if the pond does not open. Called by the first part ([`crate::start`]).
///
/// # Safety
///
/// `start` is the first part's, which waits until this returns.
#[unsafe(no_mangle)]
#[inline(never)]
#[optimize(size)]
pub unsafe extern "C" fn hirahira_game(start: *mut Start) -> i32 {
    // SAFETY: as the caller guarantees.
    let start = unsafe { &mut *start };
    let mut first = true;
    // Today's garden has just ended: the pond comes back with its table.
    let mut of_day = None;
    loop {
        let before = start.kept;
        let (result, again) = round(start, first, &mut of_day);
        if start.kept != before && !start.arguments.demo {
            write_save(start.host.dos, &start.kept);
        }
        if !again {
            return result;
        }
        first = false;
    }
}

/// The title screen from its pictures, `file`, with memory of its own that goes back before the game
/// takes any: opened behind the loader, which goes on until it is ready, then fades to the washi from
/// which the pond appears. Meanwhile the disk reads the first season. None if it does not open: then
/// the game starts without it.
#[optimize(size)]
fn title(start: &mut Start, file: &Memory, loader: &mut Loader) -> Option<Pond> {
    let Host { gfx, intuition, .. } = start.host;
    let (fubuki, painting) = (&mut start.fubuki, start.painting);
    loader.start_ahead(painting);
    let pulse = &mut || {
        loader.poll();
        fubuki.iter_mut().for_each(|fubuki| fubuki.pulse());
    };
    let pond = Pond::open(gfx, intuition, file.bytes(), fubuki::WASHI[painting], pulse)?;
    if let Some(fubuki) = fubuki {
        fubuki.finish();
    }
    if !pond.show() {
        return None;
    }
    trace::mark(b"pond", None);
    Some(pond)
}

/// The pond and a game: the return code, and whether to go back to the pond. The `first` time the
/// loader is on the screen and the theme plays; then both the sounds and the pond are read again.
/// `of_day` is the day of today's garden, if it has been played to its end.
#[optimize(size)]
fn round(start: &mut Start, first: bool, of_day: &mut Option<Date>) -> (i32, bool) {
    let host = start.host;
    let Host { dos, gfx, intuition, joystick, timer, .. } = host;
    let arguments = start.arguments;
    let demo = arguments.demo;
    let say = &|text: &[u8]| host.say(text);
    let season = Season::on(0, if demo { arguments.start() } else { today(dos) });
    start.painting = look::painting(season);
    let pictures = if first || start.again().is_some() { start.arrived(b"pond-read") } else { None };
    let Some(Ok(mut loader)) = dos.map(Loader::open) else {
        say(b"HiraHira cannot open HiraHira.dat next to it.\n\0");
        return (RETURN_FAIL, false);
    };
    let mut again = false;
    let pond = pictures.and_then(|file| title(start, &file, &mut loader));
    // The loader leaves only now that the pond is in front, or that there is none.
    start.fubuki = None;
    let kept = &mut start.kept;
    let mut play = Play::Endless;
    if let Some(mut pond) = pond {
        let stick = || {
            joystick.map_or_else(read_registers, |joystick| Joystick::from_port(joystick.read_joy_port(1)))
        };
        let shown = of_day.take();
        let Some(chosen) = pond.choose(stick, || loader.poll(), timer, kept, shown) else {
            drop(pond);
            paula::stop();
            return (RETURN_OK, false);
        };
        play = chosen;
        again = true;
    }
    let Some(memory) = Owned::<World>::room() else {
        say(b"HiraHira is out of memory.\n\0");
        return (RETURN_FAIL, false);
    };
    let canvas = Canvas::new();
    let sheet = Memory::new(SHEET_CELLS * PackedCell::BYTES, exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
    let (glyph, chip) = chip_blocks();
    let cache = data_cache(None);
    // The demo plays the reference game, whose rules are the core's own.
    let rules = match play {
        Play::Endless if demo && !arguments.garden => Rules::default(),
        Play::Endless => kept.rules(),
        Play::Today(_) => Rules::today(),
    };
    let seed = play.seed().unwrap_or_else(|| if demo { SEED } else { host.seed() });
    let result = match (Game::new(rules, seed), canvas, sheet, chip) {
        (Ok(game), Some(canvas), Some(sheet), (Some(planar), Some(glyphs))) => {
            let pieces = Pieces {
                gfx,
                timer,
                game,
                start: season,
                planar,
                glyphs,
                glyph,
                sheet,
                loader,
                canvas,
                demo,
                nasty: arguments.nasty,
                plain: arguments.plain,
            };
            // SAFETY: our memory, as large as a World, which `place` writes whole.
            let mut world = unsafe {
                place(memory.at(0), pieces);
                Owned::<World>::new(memory)
            };
            world.seasons = Seasons::new(match play {
                Play::Endless => kept.best,
                Play::Today(day) => {
                    trace::event(b"today", b"seed", seed);
                    kept.garden.of(day)
                }
            });
            let result = world.play(intuition, joystick, say);
            let best = world.seasons.best;
            match play {
                Play::Endless => kept.best = best,
                Play::Today(day) => {
                    kept.garden.keep(day, best);
                    *of_day = world.ended.then_some(day);
                }
            }
            kept.sound = !paula::muted();
            result
        }
        (Err(_), _, _, _) => RETURN_FAIL,
        _ => {
            say(b"HiraHira is out of memory.\n\0");
            RETURN_FAIL
        }
    };
    data_cache(Some(cache));
    // Paula goes back, if the game did not get to play.
    paula::stop();
    (result, again && result == RETURN_OK)
}
