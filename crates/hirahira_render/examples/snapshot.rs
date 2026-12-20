//! Plays a game with an automatic player and saves a few frames as PNG, to check the drawing
//! without opening the window. As in the game, play starts in the Japanese garden in today's
//! real season (ADR 0022), or in the season given after the size: spring, summer, autumn or
//! winter, or `today`. Then, if given, how many blossoms are in play, as chosen in the settings:
//! six show the whole season, wisteria included. Last, if given, the tick of the only frame to
//! save, one of those saved anyway (every 600 ticks, or a gust): the game is played just as far,
//! and the same, frame names included. The game is the same whatever the season, so the frames of
//! two seasons match; the website's captures come from here (`scripts/site-images.sh`). Each file
//! name carries the tick, the season on show and the phase, and the console adds the season's
//! points and how many rows the field fills.
//!
//! `cargo run --release -p hirahira_render --example snapshot -- <folder> [width height [season [blossoms [tick]]]]`

#[allow(dead_code, reason = "only the phase names are needed here")]
mod autoplay;
mod gardener;

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use autoplay::phase_name;
use gardener::Gardener;
use hirahira_core::{Buttons, Position, Rules};
use hirahira_game::{Session, Settings, TICK};
use hirahira_garden::{Date, Season};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(arguments.first().ok_or("missing folder")?);
    let width = arguments.get(1).map_or(Ok(2400), |value| value.parse())?;
    let height = arguments.get(2).map_or(Ok(1600), |value| value.parse())?;
    std::fs::create_dir_all(&out)?;
    let start = starting_season(arguments.get(3).map(String::as_str))?;
    println!("starting in {}", start.set().name);
    let rules = match arguments.get(4) {
        Some(blossoms) => Settings::default().with_blossoms(blossoms.parse()?).rules(),
        None => Rules::default(),
    };
    let only: Option<u32> = arguments.get(5).map(|tick| tick.parse()).transpose()?;
    let last = only.unwrap_or(60 * 600);
    let mut session = Session::new(rules, 2026, start)?;
    let mut gardener = Gardener::default();
    let mut tick = 0_u32;
    let mut shots = 0_u32;
    let mut last_phase = String::new();
    while shots < 400 && tick < last {
        tick += 1;
        let buttons = gardener.buttons(&session, tick);
        session.advance(TICK, buttons);
        let phase = phase_name(session.game().phase());
        let interesting = phase != last_phase && (phase == "clearing" || phase == "sweeping");
        if interesting || tick.is_multiple_of(600) {
            session.advance(TICK / 2, Buttons::NONE);
            if only.is_none_or(|only| only == tick) {
                save(
                    &session,
                    &out.join(format!("{shots:02}-{tick:05}-{}-{phase}.png", season(&session))),
                    (width, height),
                )?;
            }
            shots += 1;
            session.advance(TICK / 2 + Duration::from_nanos(1), Buttons::NONE);
        }
        last_phase = phase;
    }
    Ok(())
}

/// The name of the season on show, in lower case.
fn season(session: &Session) -> String {
    session.season().set().name.to_lowercase()
}

/// Draws the session at `width` × `height` into `path` and says how far the game has got.
fn save(
    session: &Session,
    path: &Path,
    (width, height): (u32, u32),
) -> Result<(), Box<dyn std::error::Error>> {
    let pixels = hirahira_render::snapshot(&session.scene(), width, height)?;
    image::save_buffer(path, &pixels, width, height, image::ExtendedColorType::Rgba8)?;
    let rows = Position::all()
        .filter(|position| !session.game().board().is_free(*position))
        .map(|position| position.row.index() + 1)
        .max()
        .unwrap_or(0);
    println!("{}: {} points, {rows} rows", path.display(), session.scene().score);
    Ok(())
}

/// The season of the Japanese garden called `name`, or today's real one without a name or with `today`.
fn starting_season(name: Option<&str>) -> Result<Season, Box<dyn std::error::Error>> {
    if let Some(name) = name.filter(|name| *name != "today") {
        let season = Season::all()
            .filter(|season| season.arena_index() == 0)
            .find(|season| season.set().name.eq_ignore_ascii_case(name));
        return Ok(season.ok_or_else(|| format!("no season called {name} in the Japanese garden"))?);
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let today = Date::from_unix_seconds(i64::try_from(now)?);
    println!("today is {today:?}");
    Ok(Season::on(0, today))
}
