//! Gioca la partita automatica di `snapshot` e salva una sequenza di frame in PNG, per montare una
//! clip delle animazioni e guardarle anche rallentate.
//!
//! `cargo run --release -p hirahira_render --example clip -- <cartella> [larghezza altezza dal_tick
//! al_tick passi_per_tick ogni]`
//!
//! Ogni tick si divide in `passi_per_tick` passi uguali e si salva un frame ogni `ogni` passi: con
//! 1 e 2 la clip a 30 frame al secondo va a tempo reale, con 2 e 1 va quattro volte più piano. Sulla
//! console escono la disposizione del campo e i tick di nascite, atterraggi e raffiche, con le celle.

mod autoplay;

use std::path::PathBuf;

use autoplay::{phase_name, player};
use hirahira_core::{Buttons, Event, Phase, Position, Rules};
use hirahira_game::{Session, TICK};
use hirahira_render::Layout;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(arguments.first().ok_or("manca la cartella")?);
    let number = |index: usize, default: u32| arguments.get(index).map_or(Ok(default), |value| value.parse());
    let (width, height) = (number(1, 600)?, number(2, 400)?);
    let (from, to) = (number(3, 840)?, number(4, 1440)?);
    let (steps, every) = (number(5, 1)?.max(1), number(6, 2)?.max(1));
    std::fs::create_dir_all(&out)?;
    let layout = Layout::new(width, height);
    println!("campo {:?}, cella {}", layout.board, layout.cell);

    let spring = hirahira_garden::Season::new(0, 0).ok_or("manca il giardino giapponese")?;
    let mut session = Session::new(Rules::default(), 2026, spring)?;
    let part = TICK / steps;
    let mut shots = 0_u32;
    for tick in 1..=to {
        let before = session.game().phase();
        // I primi passi non arrivano al tick; l'ultimo lo completa con i pulsanti del giocatore.
        for step in 1..=steps {
            let buttons = if step == steps { player(&session, tick) } else { Buttons::NONE };
            let length = if step == steps { TICK.saturating_sub(part * (steps - 1)) } else { part };
            session.advance(length, buttons);
            if step == steps {
                report(tick, before, &session);
            }
            let index = (tick - 1) * steps + step;
            if tick >= from && index.is_multiple_of(every) {
                let pixels = hirahira_render::snapshot(&session.scene(), width, height)?;
                let path = out.join(format!("{shots:04}.png"));
                image::save_buffer(&path, &pixels, width, height, image::ExtendedColorType::Rgba8)?;
                shots += 1;
            }
        }
    }
    println!("{shots} frame in {}", out.display());
    Ok(())
}

/// Scrive sulla console cosa è successo nel tick: nascite, atterraggi e raffiche, con le celle.
fn report(tick: u32, before: Phase, session: &Session) {
    let events = session.events();
    let cells = |positions: &[Position]| {
        positions
            .iter()
            .map(|position| format!("({},{})", position.column.index(), position.row.index()))
            .collect::<Vec<_>>()
            .join(" ")
    };
    if events.contains(&Event::PairSpawned)
        && let Phase::Playing(pair) = session.game().phase()
    {
        println!("{tick}: nasce la coppia in {}", cells(&[pair.pivot(), pair.satellite()]));
    }
    if events.contains(&Event::PairLocked)
        && let Phase::Playing(pair) = before
    {
        println!("{tick}: atterra la coppia in {}", cells(&[pair.pivot(), pair.satellite()]));
    }
    let now = session.game().phase();
    if now != before && matches!(now, Phase::Clearing(_) | Phase::Sweeping) {
        let blown: Vec<Position> = match now {
            Phase::Clearing(mask) => Position::all().filter(|position| mask.contains(*position)).collect(),
            _ => Vec::new(),
        };
        println!("{tick}: {} {}", phase_name(now), cells(&blown));
    }
}
