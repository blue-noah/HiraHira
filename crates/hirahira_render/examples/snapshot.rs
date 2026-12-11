//! Gioca una partita con un giocatore automatico e salva qualche frame in PNG, per controllare il
//! disegno senza aprire la finestra.
//!
//! `cargo run --release -p hirahira_render --example snapshot -- <cartella> [larghezza altezza]`

use std::path::PathBuf;
use std::time::Duration;

use hirahira_core::{Buttons, Phase, Rules};
use hirahira_game::{Session, TICK};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(arguments.first().ok_or("manca la cartella")?);
    let width = arguments.get(1).map_or(Ok(2400), |value| value.parse())?;
    let height = arguments.get(2).map_or(Ok(1600), |value| value.parse())?;
    std::fs::create_dir_all(&out)?;
    let mut session = Session::new(Rules::default(), 2026)?;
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

/// Sposta ogni coppia verso una colonna che cambia, la gira ogni tanto e la lascia cadere.
fn player(session: &Session, tick: u32) -> Buttons {
    let Phase::Playing(pair) = session.game().phase() else { return Buttons::NONE };
    if !tick.is_multiple_of(4) {
        return Buttons::NONE;
    }
    let pieces = session.game().pieces();
    let target = u8::try_from((pieces * 7 + 3) % 6).unwrap_or(0);
    let column = pair.pivot().column.index();
    if pieces % 3 == 1 && pair.orientation() == hirahira_core::Orientation::Up {
        return Buttons::ROTATE_CLOCKWISE;
    }
    match column.cmp(&target) {
        std::cmp::Ordering::Less => Buttons::RIGHT,
        std::cmp::Ordering::Greater => Buttons::LEFT,
        std::cmp::Ordering::Equal => Buttons::SOFT_DROP,
    }
}

fn phase_name(phase: Phase) -> String {
    match phase {
        Phase::Spawning => "spawning",
        Phase::Playing(_) => "playing",
        Phase::Settling => "settling",
        Phase::Clearing(_) => "clearing",
        Phase::Sweeping => "sweeping",
    }
    .into()
}
