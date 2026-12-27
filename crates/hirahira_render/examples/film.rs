//! Plays a game and saves one frame in every few, to look at the animations as a film.
//!
//! `cargo run --release --example film -- <folder> <season 0-3> <from tick> <frames> <ticks between> [width height]`

mod gardener;

use gardener::Gardener;
use hirahira_core::Buttons;
use hirahira_game::{Session, Settings, TICK};
use hirahira_garden::Season;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let folder = std::path::PathBuf::from(arguments.first().ok_or("missing folder")?);
    let numbers = arguments[1..].iter().map(|word| word.parse::<u32>()).collect::<Result<Vec<_>, _>>()?;
    let number = |at: usize, usual: u32| numbers.get(at).copied().unwrap_or(usual);
    let season = Season::new(0, usize::try_from(number(0, 0))?).ok_or("no such season")?;
    let (from, frames, every) = (number(1, 1200), number(2, 60), number(3, 2).max(1));
    let (width, height) = (number(4, 960), number(5, 600));
    std::fs::create_dir_all(&folder)?;
    let mut session = Session::new(Settings::default().rules(), 2026, season)?;
    let mut gardener = Gardener::default();
    for tick in 1..from + frames * every {
        let buttons = gardener.buttons(&session, tick);
        session.advance(TICK, buttons);
        if tick >= from && (tick - from).is_multiple_of(every) {
            session.advance(core::time::Duration::ZERO, Buttons::NONE);
            let pixels = hirahira_render::snapshot(&session.scene(), width, height)?;
            let path = folder.join(format!("{:04}.png", (tick - from) / every));
            image::save_buffer(path, &pixels, width, height, image::ExtendedColorType::Rgba8)?;
        }
    }
    println!("grown {} of {}", session.game().grown(), session.game().rules().garden);
    Ok(())
}
