//! Plays the automatic game of `autoplay` and saves a sequence of frames as PNG, to edit a clip of
//! the animations and watch them slowed down too.
//!
//! `cargo run --release -p hirahira_render --example clip -- <folder> [width height from_tick
//! to_tick steps_per_tick every]`
//!
//! Each tick is split into `steps_per_tick` equal steps and a frame is saved every `every` steps: with
//! 1 and 2 the clip at 30 frames per second runs in real time, with 2 and 1 it runs four times slower.
//! The console shows the field layout and the ticks of spawns, landings and gusts, with the cells.

mod autoplay;

use std::path::PathBuf;

use autoplay::{phase_name, player};
use hirahira_core::{Buttons, Event, Phase, Position, Rules};
use hirahira_game::{Session, TICK};
use hirahira_render::Layout;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(arguments.first().ok_or("missing folder")?);
    let number = |index: usize, default: u32| arguments.get(index).map_or(Ok(default), |value| value.parse());
    let (width, height) = (number(1, 600)?, number(2, 400)?);
    let (from, to) = (number(3, 840)?, number(4, 1440)?);
    let (steps, every) = (number(5, 1)?.max(1), number(6, 2)?.max(1));
    std::fs::create_dir_all(&out)?;
    let layout = Layout::new(width, height);
    println!("field {:?}, cell {}", layout.board, layout.cell);

    let spring = hirahira_garden::Season::new(0, 0).ok_or("missing Japanese garden")?;
    let mut session = Session::new(Rules::default(), 2026, spring)?;
    let part = TICK / steps;
    let mut shots = 0_u32;
    for tick in 1..=to {
        let before = session.game().phase();
        // The first steps do not reach the tick; the last one completes it with the player's buttons.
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

/// Writes to the console what happened in the tick: spawns, landings and gusts, with the cells.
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
        println!("{tick}: pair spawns at {}", cells(&[pair.pivot(), pair.satellite()]));
    }
    if events.contains(&Event::PairLocked)
        && let Phase::Playing(pair) = before
    {
        println!("{tick}: pair lands at {}", cells(&[pair.pivot(), pair.satellite()]));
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
