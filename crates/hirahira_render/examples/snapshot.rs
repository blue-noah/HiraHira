//! Plays a game with an automatic player and saves a few frames as PNG, to check the drawing
//! without opening the window. As in the game, play starts in the Japanese garden in today's
//! real season (ADR 0022), or in the season given after the size: spring, summer, autumn or
//! winter, or `today`. Then, if given, how many blossoms are in play, as chosen in the settings:
//! six show the whole season, wisteria included. The game is the same whatever the season, so the
//! frames of two seasons match; the website's captures come from here (`scripts/site-images.sh`).
//! Each file name carries the tick, the season on show and the phase.
//!
//! `cargo run --release -p hirahira_render --example snapshot -- <folder> [width height [season [blossoms]]]`

mod autoplay;

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use autoplay::{phase_name, player};
use hirahira_core::{Buttons, Rules};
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
    let mut session = Session::new(rules, 2026, start)?;
    let mut tick = 0_u32;
    let mut shots = 0_u32;
    let mut last_phase = String::new();
    while shots < 400 && tick < 60 * 600 {
        tick += 1;
        let buttons = player(&session, tick);
        session.advance(TICK, buttons);
        let phase = phase_name(session.game().phase());
        let interesting = phase != last_phase && (phase == "clearing" || phase == "sweeping");
        if interesting || tick.is_multiple_of(600) {
            session.advance(TICK / 2, Buttons::NONE);
            let pixels = hirahira_render::snapshot(&session.scene(), width, height)?;
            let season = session.season().set().name.to_lowercase();
            let path = out.join(format!("{shots:02}-{tick:05}-{season}-{phase}.png"));
            image::save_buffer(&path, &pixels, width, height, image::ExtendedColorType::Rgba8)?;
            println!("{}", path.display());
            shots += 1;
            session.advance(TICK / 2 + Duration::from_nanos(1), Buttons::NONE);
        }
        last_phase = phase;
    }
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
