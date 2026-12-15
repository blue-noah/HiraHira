//! Gioca la partita automatica di `snapshot`, con la stagione che cambia a ogni catena, e salva in
//! PNG i frame dei primi cambi di stagione: l'onda di vento che trasforma i fiori (ADR 0018).
//!
//! `cargo run --release -p hirahira_render --example season -- <cartella> [larghezza altezza cambi]`
//!
//! Per ogni cambio salva otto frame, dal tick del cambio a quando l'onda ha passato la tavoletta, e
//! scrive sulla console quanti fiori ci sono nel campo.

mod autoplay;

use std::path::PathBuf;

use autoplay::{phase_name, player};
use hirahira_core::{Buttons, Cell, Event, Position, Rules, Seasons};
use hirahira_game::{Session, TICK};

/// I tick dal cambio di stagione in cui salvare un frame.
const OFFSETS: [u32; 8] = [0, 10, 18, 26, 34, 44, 58, 90];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(arguments.first().ok_or("manca la cartella")?);
    let number = |index: usize, default: u32| arguments.get(index).map_or(Ok(default), |value| value.parse());
    let (width, height, changes) = (number(1, 1200)?, number(2, 800)?, number(3, 3)?);
    std::fs::create_dir_all(&out)?;

    let rules = Rules { seasons: Seasons { chains_per_season: 1 }, ..Rules::default() };
    let spring = hirahira_garden::Season::new(0, 0).ok_or("manca il giardino giapponese")?;
    let mut session = Session::new(rules, 2026, spring)?;
    // Mezzo tick di anticipo: i frame cadono a metà tra due tick, come in una finestra vera.
    session.advance(TICK / 2, Buttons::NONE);
    let mut current: Option<(u32, String)> = None;
    let mut seen = 0_u32;
    for tick in 1..60 * 600 {
        let previous = session.season().set().name.to_lowercase();
        session.advance(TICK, player(&session, tick));
        if session.events().contains(&Event::SeasonChanged) {
            if seen == changes {
                break;
            }
            seen += 1;
            let season = session.season().set().name.to_lowercase();
            let blossoms = Position::all()
                .filter(|position| matches!(session.game().board().cell(*position), Cell::Blossom(_)))
                .count();
            let phase = phase_name(session.game().phase());
            println!("tick {tick}: da {previous} a {season}, {blossoms} fiori nel campo, fase {phase}");
            current = Some((tick, format!("{seen}-{previous}-{season}")));
        }
        let Some((start, name)) = &current else { continue };
        let offset = tick - start;
        if OFFSETS.contains(&offset) {
            let pixels = hirahira_render::snapshot(&session.scene(), width, height)?;
            let path = out.join(format!("{name}-{offset:02}.png"));
            image::save_buffer(&path, &pixels, width, height, image::ExtendedColorType::Rgba8)?;
            println!("{}", path.display());
        }
    }
    Ok(())
}
