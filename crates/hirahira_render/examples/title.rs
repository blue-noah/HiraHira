//! Draws the title screen, the pond (ADR 0028), and saves the frames as PNG, to check it without
//! opening the window:
//!
//! - `title-wide-*.png`: the pond at a few moments, in the window of the command line;
//! - `title-portrait-*.png`: on a phone held upright, 390 × 844 points at 3 pixels per point;
//! - `title-square.png`: in a window as wide as it is tall;
//! - `title-play.png`, `title-today.png`, `title-settings.png`, `title-scores.png`, `title-quit.png`: each petal
//!   chosen, after the guide koi has had time to reach it;
//! - `title-menu.png`: the settings, the menu in front of the dimmed pond;
//! - `title-leaving-*.png`: the transition into the game, the petals sinking and the water fading
//!   into the garden.
//!
//! With `--time` it also measures how long the GPU takes to draw the pond, frame by frame. With
//! `--hint` it draws only the hint at the bottom: `hint-<width>x<height>.png` in four windows, and
//! `hint-koi.png` at the moment a koi comes closest to it in two minutes.
//!
//! `cargo run --release -p hirahira_render --example title -- <folder> [width height] [--time | --hint]`

use std::path::PathBuf;
use std::time::Duration;

use hirahira_game::{Menu, Press, Row, Session, Settings, Stage, Title};
use hirahira_garden::Season;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let timing = arguments.iter().any(|argument| argument == "--time");
    let numbers: Vec<&String> =
        arguments.iter().skip(1).filter(|argument| !argument.starts_with("--")).collect();
    let out = PathBuf::from(arguments.first().ok_or("missing folder")?);
    let width = numbers.first().map_or(Ok(1920), |value| value.parse())?;
    let height = numbers.get(1).map_or(Ok(1080), |value| value.parse())?;
    std::fs::create_dir_all(&out)?;

    let spring = Season::new(0, 0).ok_or("missing Japanese garden")?;
    let session = Session::new(Settings::default().rules(), 2026, spring)?;
    let scene = session.scene();
    let save = |name: &str,
                (w, h): (u32, u32),
                title: &Title,
                menu: Option<&Menu>|
     -> Result<(), Box<dyn std::error::Error>> {
        let view = title.view();
        let menu = menu.and_then(Menu::view);
        let pixels =
            hirahira_render::snapshot_with(&scene, view.as_ref(), (menu.as_ref(), None, None), w, h)?;
        let path = out.join(format!("{name}.png"));
        image::save_buffer(&path, &pixels, w, h, image::ExtendedColorType::Rgba8)?;
        println!("{}", path.display());
        Ok(())
    };
    let wide = (width, height);
    let stage = Stage::new(width, height);

    if arguments.iter().any(|argument| argument == "--hint") {
        return hint(&out, &save);
    }

    // The pond at a few moments.
    let mut title = Title::new(stage);
    let mut clock = 0.0;
    for moment in [3.0_f32, 8.0, 15.0, 24.0] {
        advance(&mut title, moment - clock);
        clock = moment;
        save(&format!("title-wide-{moment:02}"), wide, &title, None)?;
    }

    // On a phone held upright, and in a square window.
    let portrait = (390 * 3, 844 * 3);
    for (name, size, seconds) in [
        ("title-portrait-08", portrait, 8.0),
        ("title-portrait-20", portrait, 20.0),
        ("title-square", (1200, 1200), 10.0),
    ] {
        let mut title = Title::new(Stage::new(size.0, size.1));
        advance(&mut title, seconds);
        save(name, size, &title, None)?;
    }

    // Every petal chosen, the guide having had time to reach it.
    for (name, presses) in [
        ("title-play", &[][..]),
        ("title-today", &[Press::Down][..]),
        ("title-settings", &[Press::Down, Press::Down][..]),
        ("title-scores", &[Press::Down; 3][..]),
        ("title-quit", &[Press::Down; 4][..]),
    ] {
        let mut title = Title::new(stage);
        advance(&mut title, 4.0);
        for press in presses {
            title.press(*press);
            advance(&mut title, 0.4);
        }
        advance(&mut title, 7.0);
        save(name, wide, &title, None)?;
    }

    // The settings in front of the dimmed pond.
    let mut title = Title::new(stage);
    advance(&mut title, 4.0);
    title.press(Press::Down);
    title.press(Press::Down);
    title.press(Press::Confirm);
    let mut menu = Menu::closed(Settings::default());
    menu.open_on(Row::Blossoms);
    for _ in 0..60 {
        title.advance(Duration::from_secs_f32(1.0 / 60.0));
        menu.advance(Duration::from_secs_f32(1.0 / 60.0));
    }
    save("title-menu", wide, &title, Some(&menu))?;
    let portrait_stage = Stage::new(portrait.0, portrait.1);
    title.set_stage(portrait_stage);
    save("title-menu-portrait", portrait, &title, Some(&menu))?;

    // The transition into the game.
    let mut title = Title::new(stage);
    advance(&mut title, 6.0);
    title.press(Press::Confirm);
    let mut since = 0.0;
    for moment in [0.3_f32, 0.8, 1.3, 1.7] {
        advance(&mut title, moment - since);
        since = moment;
        save(&format!("title-leaving-{:02}", (moment * 10.0).round()), wide, &title, None)?;
    }

    if timing {
        measure(&scene, wide)?;
        measure(&scene, (2880, 1800))?;
    }
    Ok(())
}

/// Lets `seconds` pass on the pond, at 60 frames per second.
fn advance(title: &mut Title, seconds: f32) {
    let frame = 1.0 / 60.0;
    let mut elapsed = 0.0;
    while elapsed + frame / 2.0 < seconds {
        title.advance(Duration::from_secs_f32(frame));
        elapsed += frame;
    }
}

/// Draws 300 frames of the pond, five seconds of it, and says how long the GPU took for each.
fn measure(
    scene: &hirahira_game::Scene,
    (width, height): (u32, u32),
) -> Result<(), Box<dyn std::error::Error>> {
    let mut title = Title::new(Stage::new(width, height));
    advance(&mut title, 3.0);
    let mut ponds = Vec::new();
    for _ in 0..300 {
        title.advance(Duration::from_secs_f32(1.0 / 60.0));
        ponds.extend(title.view());
    }
    let mut times =
        hirahira_render::time_frames(ponds.iter().map(|pond| (scene, Some(pond))), width, height)?;
    // The first frames prepare the pipelines and the buffers.
    times.drain(..10);
    times.sort();
    let mean = times.iter().sum::<Duration>() / u32::try_from(times.len())?;
    let at = |percent: usize| times[(times.len() - 1) * percent / 100];
    println!(
        "{width}x{height}: mean {:.2} ms, median {:.2} ms, 95th percentile {:.2} ms, worst {:.2} ms",
        mean.as_secs_f64() * 1e3,
        at(50).as_secs_f64() * 1e3,
        at(95).as_secs_f64() * 1e3,
        at(100).as_secs_f64() * 1e3,
    );
    Ok(())
}

type Save<'a> =
    dyn Fn(&str, (u32, u32), &Title, Option<&Menu>) -> Result<(), Box<dyn std::error::Error>> + 'a;

/// The hint at the bottom in four windows, and at the moment a koi comes closest to it.
fn hint(_: &std::path::Path, save: &Save<'_>) -> Result<(), Box<dyn std::error::Error>> {
    for size in [(1920, 1080), (2880, 1800), (1170, 2532), (1200, 1200)] {
        let mut title = Title::new(Stage::new(size.0, size.1));
        advance(&mut title, 10.0);
        save(&format!("hint-{}x{}", size.0, size.1), size, &title, None)?;
    }
    let stage = Stage::new(1920, 1080);
    let mut title = Title::new(stage);
    let (mut closest, mut when) = (f32::MAX, 0.0);
    let mut clock = 0.0;
    while clock < 120.0 {
        advance(&mut title, 0.25);
        clock += 0.25;
        let view = title.view().ok_or("no pond")?;
        let hint = view.plan.hint;
        for fish in &view.koi {
            let (sin, cos) = fish.heading.sin_cos();
            for step in 0..=10_u8 {
                let u = f32::from(step) / 10.0;
                let (x, y) = (fish.x - u * fish.length * cos, fish.y - u * fish.length * sin);
                let gap = (x.abs() - 0.45).max(0.0).hypot((y - hint.y).abs());
                if gap < closest {
                    (closest, when) = (gap, clock);
                }
            }
        }
    }
    println!("a koi comes within {closest:.3} pond units of the hint, at {when} s");
    let mut title = Title::new(stage);
    advance(&mut title, when);
    save("hint-koi", (1920, 1080), &title, None)
}
