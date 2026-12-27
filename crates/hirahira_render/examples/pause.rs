//! Pictures of the sign of the pause, on a desktop and on a phone, to look at it.
//!
//! Usage: `cargo run --release -p hirahira_render --example pause -- <folder>`

use std::path::PathBuf;

use hirahira_core::Buttons;
use hirahira_game::{PauseView, Resume, Session, Settings, TICK};
use hirahira_garden::Season;
use hirahira_render::snapshot;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("missing folder")?);
    std::fs::create_dir_all(&out)?;
    let spring = Season::new(0, 0).ok_or("missing Japanese garden")?;
    for (name, width, height, resume) in
        [("desktop", 1200, 800, Resume::Key("P")), ("phone", 780, 1688, Resume::Tap)]
    {
        let mut session = Session::new(Settings::default().rules(), 2026, spring)?;
        for _ in 0..1500 {
            session.advance(TICK, Buttons::NONE);
        }
        let mut scene = session.scene();
        (scene.grey, scene.pause) = (1.0, Some(PauseView { unrolled: 1.0, resume }));
        let pixels = snapshot(&scene, width, height)?;
        let path = out.join(format!("pause-{name}.png"));
        image::save_buffer(&path, &pixels, width, height, image::ExtendedColorType::Rgba8)?;
    }
    Ok(())
}
