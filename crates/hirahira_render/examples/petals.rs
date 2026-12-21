//! Counts the petals in flight in every frame of the reference game, and saves strips of frames of
//! a clear, of the longest chain and of the first sweep of a full field: to see and measure how
//! many petals move at once (ADR 0032).
//!
//! `cargo run --release -p hirahira_render --example petals -- <folder> [--time] [--seed N]`
//!
//! The game is the reference one of the core (seed 2026 unless `--seed` says otherwise, 20 000 ticks, buttons drawn by a xorshift
//! with seed 11, ADR 0025), played by a session in the Japanese garden in spring; the frames fall
//! halfway between two ticks, as in a real window. A petal is in flight when the wind has
//! detached it from its flower and it is still visible, or when it is a loose petal of the
//! particles. With `--time` it also draws the frames of the longest chain and of the first sweep
//! at 1920 × 1080 and says how long the GPU took for each.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use hirahira_core::{Buttons, Event, Phase};
use hirahira_game::{Bloom, Image, Scene, Session, TICK};
use hirahira_render::{Layout, Look, catalogue, look, petals};

/// The reference game (ADR 0025).
const SEED: u32 = 2026;
const TICKS: u32 = 20_000;
const BUTTONS_SEED: u32 = 11;
/// How long after a chain or a sweep the petals are still counted as its own.
const TAIL_TICKS: u32 = 120;
/// The size of the frames of the strips, and the window of the frame times.
const STRIP: (u32, u32) = (960, 640);
const TIMED: (u32, u32) = (1920, 1080);

/// The petals in one frame.
#[derive(Clone, Copy, Debug, Default)]
struct Count {
    /// In flight and visible.
    alive: u32,
    /// Released by the wind in this frame.
    born: u32,
    /// Of those in flight, the loose petals of the particles, which are not on a flower.
    loose: u32,
}

/// A stretch of the game: a chain, from its first gust, or a sweep, from the full field.
#[derive(Debug)]
struct Stretch {
    from: u32,
    to: u32,
    /// How many gusts, and how many cells they carried away.
    links: u8,
    cells: u32,
    peak: Count,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(arguments.first().ok_or("missing folder")?);
    let timed = arguments.iter().any(|argument| argument == "--time");
    let seed = match arguments.iter().position(|argument| argument == "--seed") {
        Some(at) => arguments.get(at + 1).ok_or("missing seed")?.parse()?,
        None => SEED,
    };
    std::fs::create_dir_all(&out)?;
    let survey = survey(seed, &out)?;
    let first_clear = survey.chains.iter().find(|stretch| stretch.links == 1).ok_or("no clear")?;
    let longest =
        survey.chains.iter().max_by_key(|stretch| (stretch.links, stretch.cells)).ok_or("no chain")?;
    let first_sweep = survey.sweeps.first().ok_or("no sweep")?;
    report(&survey, first_clear, longest, first_sweep);
    let strips = [
        ("clear", first_clear.from, 6, 12),
        ("chain", longest.from, 8, 16),
        ("sweep", first_sweep.from, 12, 14),
    ];
    capture(seed, &out, &strips, timed.then_some((longest, first_sweep)))
}

/// What the reference game showed: every chain, every sweep and the peak of the whole game.
struct Survey {
    chains: Vec<Stretch>,
    sweeps: Vec<Stretch>,
    overall: Count,
}

/// Plays the game counting the petals of every frame, and writes them in `petals.csv`.
fn survey(seed: u32, out: &Path) -> Result<Survey, Box<dyn std::error::Error>> {
    let mut counter = Counter::default();
    let mut survey = Survey { chains: Vec::new(), sweeps: Vec::new(), overall: Count::default() };
    let mut rows = String::from("tick,phase,alive,born\n");
    let mut chain: Option<Stretch> = None;
    play(seed, |tick, session| {
        let count = counter.count(&session.scene());
        survey.overall = peak(survey.overall, count);
        for event in session.events() {
            follow(&mut survey, &mut chain, tick, *event);
        }
        for stretch in survey.chains.iter_mut().chain(survey.sweeps.iter_mut()) {
            if (stretch.from..=stretch.to).contains(&tick) {
                stretch.peak = peak(stretch.peak, count);
            }
        }
        if let Some(stretch) = &mut chain {
            stretch.peak = peak(stretch.peak, count);
        }
        let phase = match session.game().phase() {
            Phase::Clearing(_) => "clearing",
            Phase::Sweeping => "sweeping",
            _ => "",
        };
        writeln!(rows, "{tick},{phase},{},{}", count.alive, count.born)?;
        Ok(())
    })?;
    std::fs::write(out.join("petals.csv"), rows)?;
    Ok(survey)
}

/// Opens, extends and closes the chains and the sweeps as the game's events say.
fn follow(survey: &mut Survey, chain: &mut Option<Stretch>, tick: u32, event: Event) {
    match event {
        Event::Cleared { chain: link, blossoms, frost, .. } => {
            let stretch = chain.get_or_insert(Stretch {
                from: tick,
                to: tick,
                links: 0,
                cells: 0,
                peak: Count::default(),
            });
            stretch.links = link;
            stretch.cells += u32::from(blossoms) + u32::from(frost);
        }
        Event::ChainEnded { .. } => {
            if let Some(mut stretch) = chain.take() {
                stretch.to = tick + TAIL_TICKS;
                survey.chains.push(stretch);
            }
        }
        Event::SeasonOver => {
            // The petals of the sweep are not the chain's.
            for stretch in &mut survey.chains {
                stretch.to = stretch.to.min(tick);
            }
            survey.sweeps.push(Stretch {
                from: tick,
                to: tick + 90 + TAIL_TICKS,
                links: 1,
                cells: 0,
                peak: Count::default(),
            });
        }
        _ => {}
    }
}

fn report(survey: &Survey, first_clear: &Stretch, longest: &Stretch, first_sweep: &Stretch) {
    let biggest = |stretches: &[Stretch], pick: fn(Count) -> u32| {
        stretches.iter().map(|stretch| pick(stretch.peak)).max().unwrap_or(0)
    };
    println!(
        "petals in flight in one frame, at most: {} (released in one frame: {}; loose: {})",
        survey.overall.alive, survey.overall.born, survey.overall.loose
    );
    println!(
        "chains: {}; the largest peak of any chain {} in flight, {} released in one frame",
        survey.chains.len(),
        biggest(&survey.chains, |count| count.alive),
        biggest(&survey.chains, |count| count.born)
    );
    for (name, stretch) in [("first clear", first_clear), ("longest chain", longest)] {
        println!(
            "{name}: tick {}, {} gusts, {} cells: at most {} in flight, {} released in one frame",
            stretch.from, stretch.links, stretch.cells, stretch.peak.alive, stretch.peak.born
        );
    }
    println!(
        "sweeps: {}; the first at tick {}: at most {} in flight, {} released in one frame; any sweep at most {} and {}",
        survey.sweeps.len(),
        first_sweep.from,
        first_sweep.peak.alive,
        first_sweep.peak.born,
        biggest(&survey.sweeps, |count| count.alive),
        biggest(&survey.sweeps, |count| count.born)
    );
}

/// Plays the game again and saves the strips, each a name, a first tick, a gap in ticks and a
/// number of frames; with `timed`, it times the frames of the chain and of the sweep.
fn capture(
    seed: u32,
    out: &Path,
    strips: &[(&str, u32, u32, u32)],
    timed: Option<(&Stretch, &Stretch)>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut frames: HashMap<u32, Scene> = HashMap::new();
    let wanted = |tick: u32| {
        strips.iter().any(|(_, from, every, count)| {
            tick >= *from && tick < from + every * count && (tick - from).is_multiple_of(*every)
        })
    };
    let window = |stretch: &Stretch, tick: u32| (stretch.from..stretch.from + 150).contains(&tick);
    let mut timed_chain = Vec::new();
    let mut timed_sweep = Vec::new();
    play(seed, |tick, session| {
        if wanted(tick) {
            frames.insert(tick, session.scene());
        }
        if let Some((chain, sweep)) = timed {
            if window(chain, tick) {
                timed_chain.push(session.scene());
            }
            if window(sweep, tick) {
                timed_sweep.push(session.scene());
            }
        }
        Ok(())
    })?;
    for (name, from, every, count) in strips {
        let scenes: Vec<&Scene> =
            (0..*count).filter_map(|index| frames.get(&(from + index * every))).collect();
        let path = out.join(format!("{name}.png"));
        strip(&scenes, &path)?;
        println!("{} ({count} frames, every {every} ticks from tick {from})", path.display());
    }
    if timed.is_some() {
        for (name, scenes) in [("longest chain", timed_chain), ("first sweep", timed_sweep)] {
            measure(name, &scenes)?;
        }
    }
    Ok(())
}

/// Plays the reference game in a session and calls `look` after every tick.
fn play(
    seed: u32,
    mut look: impl FnMut(u32, &Session) -> Result<(), Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let spring = hirahira_garden::Season::new(0, 0).ok_or("missing Japanese garden")?;
    let mut session = Session::new(hirahira_core::Rules::default(), seed, spring)?;
    // Half a tick ahead: the frames fall halfway between two ticks, as in a real window.
    session.advance(TICK / 2, Buttons::NONE);
    let mut state = BUTTONS_SEED;
    for tick in 1..=TICKS {
        session.advance(TICK, reference_buttons(&mut state));
        look(tick, &session)?;
    }
    Ok(())
}

/// The buttons of the reference game: the core's 32-bit xorshift.
fn reference_buttons(state: &mut u32) -> Buttons {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    Buttons::from_bits(x.to_le_bytes()[0])
}

const fn peak(left: Count, right: Count) -> Count {
    Count {
        alive: if left.alive > right.alive { left.alive } else { right.alive },
        born: if left.born > right.born { left.born } else { right.born },
        loose: if left.loose > right.loose { left.loose } else { right.loose },
    }
}

/// Counts the petals frame after frame: it remembers how many each flower had already let go.
#[derive(Default)]
struct Counter {
    detached: HashMap<(i32, i32, String), u32>,
    loose: u32,
}

impl Counter {
    fn count(&mut self, scene: &Scene) -> Count {
        let mut alive = 0;
        let mut born = 0;
        let mut detached = HashMap::new();
        let mut loose: u32 = 0;
        for sprite in &scene.sprites {
            match sprite.image {
                Image::Petal(..) => {
                    loose += 1;
                    if sprite.opacity > 0.0 {
                        alive += 1;
                    }
                }
                Image::Blossom(_) | Image::Frost if sprite.bloom.peel > 0.0 => {
                    let season =
                        if sprite.previous { scene.background.previous } else { scene.background.season };
                    let Look::Rig(rig, _) = look(sprite.image, season, catalogue) else { continue };
                    let still = Bloom { peel: 0.0, ..sprite.bloom };
                    let mut gone: u32 = 0;
                    for (moving, resting) in petals(rig, sprite.bloom).zip(petals(rig, still)) {
                        if moving.transform != resting.transform {
                            gone += 1;
                            if moving.opacity > 0.0 {
                                alive += 1;
                            }
                        }
                    }
                    #[allow(clippy::cast_possible_truncation, reason = "cells of the field")]
                    let key =
                        (sprite.x.floor() as i32, sprite.y.floor() as i32, format!("{:?}", sprite.image));
                    born += gone.saturating_sub(self.detached.get(&key).copied().unwrap_or(0));
                    detached.insert(key, gone);
                }
                _ => {}
            }
        }
        born += loose.saturating_sub(self.loose);
        self.detached = detached;
        self.loose = loose;
        Count { alive, born, loose }
    }
}

/// Saves the frames side by side, each cut to the field and to the two cells on its right where
/// the petals fly.
fn strip(scenes: &[&Scene], path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let (width, height) = STRIP;
    let layout = Layout::new(width, height);
    let board = layout.board;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "inside the window")]
    let (left, top, cut_width, cut_height) = (
        (board.x - 0.3 * layout.cell).max(0.0) as u32,
        (board.y - 0.5 * layout.cell).max(0.0) as u32,
        (board.width + 2.6 * layout.cell) as u32,
        (board.height + 1.0 * layout.cell) as u32,
    );
    let cut_width = cut_width.min(width - left);
    let cut_height = cut_height.min(height - top);
    let count = u32::try_from(scenes.len())?;
    let mut sheet = image::RgbaImage::new(cut_width * count.max(1), cut_height);
    for (index, scene) in (0_u32..).zip(scenes) {
        let pixels = hirahira_render::snapshot(scene, width, height)?;
        let frame = image::RgbaImage::from_raw(width, height, pixels).ok_or("wrong frame size")?;
        let cut = image::imageops::crop_imm(&frame, left, top, cut_width, cut_height).to_image();
        image::imageops::replace(&mut sheet, &cut, i64::from(index * cut_width), 0);
    }
    sheet.save(path)?;
    Ok(())
}

/// Draws the scenes at 1920 × 1080 and writes how long the GPU took for each.
fn measure(name: &str, scenes: &[Scene]) -> Result<(), Box<dyn std::error::Error>> {
    let (width, height) = TIMED;
    // Twice, so the first frames, which prepare the pipelines, are left out.
    let warm: Vec<Scene> = scenes.iter().take(10).cloned().chain(scenes.iter().cloned()).collect();
    let mut times = hirahira_render::time_frames(warm.iter().map(|scene| (scene, None)), width, height)?;
    times.drain(..10);
    times.sort();
    let mean = times.iter().sum::<Duration>() / u32::try_from(times.len())?;
    let at = |percent: usize| times[(times.len() - 1) * percent / 100];
    println!(
        "{name}, {} frames at {width}x{height}: mean {:.2} ms, median {:.2} ms, 95th percentile {:.2} ms, worst {:.2} ms",
        times.len(),
        mean.as_secs_f64() * 1e3,
        at(50).as_secs_f64() * 1e3,
        at(95).as_secs_f64() * 1e3,
        at(100).as_secs_f64() * 1e3,
    );
    Ok(())
}
