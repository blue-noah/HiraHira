//! Gioca una partita con un giocatore automatico e salva qualche frame in PNG, per controllare il
//! disegno senza aprire la finestra. Come il gioco, la partita comincia nel giardino giapponese
//! nella stagione vera di oggi (ADR 0022).
//!
//! `cargo run --release -p hirahira_render --example snapshot -- <cartella> [larghezza altezza]`

mod autoplay;

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use autoplay::{phase_name, player};
use hirahira_core::{Buttons, Rules};
use hirahira_game::{Session, TICK};
use hirahira_garden::{Date, Season};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(arguments.first().ok_or("manca la cartella")?);
    let width = arguments.get(1).map_or(Ok(2400), |value| value.parse())?;
    let height = arguments.get(2).map_or(Ok(1600), |value| value.parse())?;
    std::fs::create_dir_all(&out)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let today = Date::from_unix_seconds(i64::try_from(now)?);
    let start = Season::on(0, today);
    println!("oggi è il {today:?}: si comincia in {}", start.set().name);
    let mut session = Session::new(Rules::default(), 2026, start)?;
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
            let path = out.join(format!("{shots:02}-{tick:05}-{phase}.png"));
            image::save_buffer(&path, &pixels, width, height, image::ExtendedColorType::Rgba8)?;
            println!("{}", path.display());
            shots += 1;
            session.advance(TICK / 2 + Duration::from_nanos(1), Buttons::NONE);
        }
        last_phase = phase;
    }
    Ok(())
}
