//! Draws the high scores (ADR 0027) and saves the frames as PNG, to check them without opening the
//! window, in a wide window of 1920 × 1080 and on a phone held upright, 390 × 844 points at 3
//! pixels per point:
//!
//! - `scores-petal-*.png`: the pond with the fourth petal, Scores, chosen;
//! - `scores-table-*.png`: the tables over the dimmed pond, on four blossoms, after Scores;
//! - `scores-hi-*.png`: a game in play, with the "HI" below the score on the tablet;
//! - `scores-initials-*.png`: the field has filled and the season enters its table: the initials
//!   are being typed, the cursor on the third letter;
//! - `scores-written-*.png`: the initials written, the season's row lit in the table.
//!
//! The rows of the tables are made up for the pictures.
//!
//! `cargo run --release -p hirahira_render --example scores -- <folder>`

use std::path::{Path, PathBuf};
use std::time::Duration;

use hirahira_core::Buttons;
use hirahira_game::{
    Entry, HighScores, Initials, Press, Scene, Scores, Session, Settings, Stage, TICK, Title,
};
use hirahira_garden::Season;

/// The windows: wide, and a phone held upright.
const WINDOWS: [(&str, (u32, u32)); 2] = [("wide", (1920, 1080)), ("portrait", (390 * 3, 844 * 3))];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("missing folder")?);
    std::fs::create_dir_all(&out)?;
    let spring = Season::new(0, 0).ok_or("missing Japanese garden")?;
    let tables = tables()?;

    for (name, (width, height)) in WINDOWS {
        let stage = Stage::new(width, height);
        // The pond, with the Scores petal chosen and the guide beside it.
        let mut title = Title::new(stage);
        advance_title(&mut title, 4.0);
        title.press(Press::Down);
        title.press(Press::Down);
        title.press(Press::Down);
        advance_title(&mut title, 7.0);
        let resting = Session::new(Settings::default().rules(), 2026, spring)?.scene();
        let view = title.view();
        save(&out, &format!("scores-petal-{name}"), (width, height), &resting, view.as_ref(), None)?;
        // Confirmed: the tables over the dimmed pond.
        title.press(Press::Confirm);
        let mut scores = Scores::new(tables.clone());
        scores.browse(4);
        for _ in 0..90 {
            title.advance(Duration::from_secs_f32(1.0 / 60.0));
            scores.advance(Duration::from_secs_f32(1.0 / 60.0));
        }
        let (view, table) = (title.view(), scores.view());
        save(
            &out,
            &format!("scores-table-{name}"),
            (width, height),
            &resting,
            view.as_ref(),
            table.as_ref(),
        )?;

        // A game in play, with the HI below the score: the game that fills its field below, a
        // little before it does.
        let (seed, ticks) = filled_at(spring)?;
        let mut session = Session::new(Settings::default().rules(), seed, spring)?;
        session.set_best(scores.best(session.blossoms()));
        for _ in 0..ticks.saturating_sub(40) {
            session.advance(TICK, Buttons::SOFT_DROP);
        }
        save(&out, &format!("scores-hi-{name}"), (width, height), &session.scene(), None, None)?;

        // The field fills: the season enters its table and the initials are typed.
        let (mut session, points) = filled(spring)?;
        let mut scores = Scores::new(tables.clone());
        let blossoms = session.blossoms();
        session.set_best(scores.best(blossoms));
        if !scores.season_over(blossoms, points) {
            return Err(format!("a season of {points} does not enter the table").into());
        }
        session.set_paused(true);
        for press in [Press::Up, Press::Up, Press::Up, Press::Right] {
            scores.press(press);
        }
        for _ in 0..6 {
            scores.press(Press::Up);
        }
        scores.press(Press::Confirm);
        let wait = |session: &mut Session, scores: &mut Scores| {
            for _ in 0..90 {
                session.advance(Duration::from_secs_f32(1.0 / 60.0), Buttons::NONE);
                scores.advance(Duration::from_secs_f32(1.0 / 60.0));
            }
        };
        wait(&mut session, &mut scores);
        let view = scores.view();
        save(
            &out,
            &format!("scores-initials-{name}"),
            (width, height),
            &session.scene(),
            None,
            view.as_ref(),
        )?;
        // Enter on the third letter writes them: the row stays lit.
        scores.press(Press::Down);
        scores.press(Press::Down);
        scores.press(Press::Confirm);
        session.set_best(scores.best(blossoms));
        wait(&mut session, &mut scores);
        let view = scores.view();
        save(
            &out,
            &format!("scores-written-{name}"),
            (width, height),
            &session.scene(),
            None,
            view.as_ref(),
        )?;
    }
    Ok(())
}

/// Some tables, made up for the pictures, with five rows for four blossoms.
fn tables() -> Result<HighScores, Box<dyn std::error::Error>> {
    let mut tables = HighScores::default();
    for (initials, score) in [("KEN", 2480), ("AOI", 1960), ("MIO", 1210), ("R.S", 860), ("YUI", 420)] {
        let initials = Initials::new(initials).ok_or("bad initials")?;
        tables.table_mut(4).insert(Entry { initials, score });
    }
    let initials = Initials::new("HAL").ok_or("bad initials")?;
    tables.table_mut(2).insert(Entry { initials, score: 5120 });
    Ok(tables)
}

/// A game with four blossoms played, dropping pairs where they come in, until the field fills with
/// some points: the session at that moment, and the season's points. Any season with points enters
/// the made-up table, which has only five rows.
fn filled(spring: Season) -> Result<(Session, u32), Box<dyn std::error::Error>> {
    let (seed, ticks) = filled_at(spring)?;
    let mut session = Session::new(Settings::default().rules(), seed, spring)?;
    for _ in 0..ticks {
        session.advance(TICK, Buttons::SOFT_DROP);
    }
    let points = session.finished_season().ok_or("the field did not fill")?;
    Ok((session, points))
}

/// The seed of the first such game, and after how many ticks its field fills.
fn filled_at(spring: Season) -> Result<(u32, u32), Box<dyn std::error::Error>> {
    for seed in 1..200 {
        let mut session = Session::new(Settings::default().rules(), seed, spring)?;
        for tick in 1..20_000 {
            session.advance(TICK, Buttons::SOFT_DROP);
            if let Some(points) = session.finished_season() {
                if points > 0 {
                    return Ok((seed, tick));
                }
                break;
            }
        }
    }
    Err("no game filled its field with points".into())
}

fn advance_title(title: &mut Title, seconds: f32) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a few seconds of frames")]
    let frames = (seconds * 60.0).round() as u32;
    for _ in 0..frames {
        title.advance(Duration::from_secs_f32(1.0 / 60.0));
    }
}

fn save(
    out: &Path,
    name: &str,
    (width, height): (u32, u32),
    scene: &Scene,
    pond: Option<&hirahira_game::PondView>,
    scores: Option<&hirahira_game::ScoresView>,
) -> Result<(), Box<dyn std::error::Error>> {
    let pixels = hirahira_render::snapshot_with(scene, pond, (None, scores, None), width, height)?;
    let path = out.join(format!("{name}.png"));
    image::save_buffer(&path, &pixels, width, height, image::ExtendedColorType::Rgba8)?;
    println!("{}", path.display());
    Ok(())
}
