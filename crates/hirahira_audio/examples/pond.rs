//! Records the sounds of the title screen to WAV files, to listen to them without playing (ADR
//! 0029): half a minute of the pond per season, with the splashes of the petals told by the real
//! title screen; the effects of the petals one by one; and, per season, the start of the game,
//! where the pond fades into the garden.
//!
//! `cargo run --release -p hirahira_audio --example pond -- <folder>`

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use hirahira_audio::{Cue, Place, Synth};
use hirahira_game::{Press, Stage, Title};
use hirahira_garden::Sound;

const RATE: u32 = 48_000;
const SEED: u32 = 2026;
const SEASONS: [Sound; 4] = [Sound::Spring, Sound::Summer, Sound::Autumn, Sound::Winter];
/// The frames of the title screen: one every sixtieth of a second.
const FRAME: usize = (RATE / 60) as usize;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("missing folder")?);
    std::fs::create_dir_all(&out)?;
    for (index, season) in SEASONS.into_iter().enumerate() {
        let name = format!("pond-{}-{season:?}.wav", index + 1).to_lowercase();
        save(&out.join(name), &pond(season, 30.0, None))?;
        let name = format!("transition-{}-{season:?}.wav", index + 1).to_lowercase();
        save(&out.join(name), &pond(season, 20.0, Some(8.0)))?;
    }
    // The petals are chosen one after the other, then in a hurry: the hurried drops are softer, or
    // not played.
    let mut choices: Vec<(f32, Cue)> = [0, 1, 2, 1, 0]
        .iter()
        .enumerate()
        .map(|(at, petal)| (0.5 + 0.8 * at_seconds(at), Cue::Choose(*petal)))
        .collect();
    choices.extend(
        (0..12).map(|at| (5.0 + 0.03 * at_seconds(at), Cue::Choose(u8::try_from(at % 3).unwrap_or(0)))),
    );
    let effects: [(&str, Vec<(f32, Cue)>); 4] = [
        ("effect-1-choose", choices),
        ("effect-2-confirm", vec![(0.5, Cue::Confirm), (2.5, Cue::Confirm)]),
        ("effect-3-settings", vec![(0.5, Cue::Rustle), (2.5, Cue::Rustle)]),
        (
            "effect-4-splash",
            (0..6)
                .map(|at| (0.5 + 0.9 * at_seconds(at), Cue::Splash(-0.8 + 0.32 * at_seconds(at))))
                .collect(),
        ),
    ];
    for (name, script) in effects {
        save(&out.join(format!("{name}.wav")), &effect(&script, 7.0))?;
    }
    Ok(())
}

fn at_seconds(index: usize) -> f32 {
    f32::from(u16::try_from(index).unwrap_or(0))
}

/// `seconds` seconds of the pond in `season`, driven by the real title screen: its splashes, and,
/// if `play` says when, Enter on Play, which starts the game.
fn pond(season: Sound, seconds: f32, play: Option<f32>) -> Vec<f32> {
    let mut synth = Synth::new(RATE, SEED, season).at(Place::Pond);
    let mut title = Title::new(Stage::WIDE);
    let mut samples = Vec::new();
    let mut block = vec![0.0_f32; 2 * FRAME];
    let mut time = 0.0;
    let mut played = false;
    while time < seconds {
        if play.is_some_and(|at| time >= at) && !played {
            title.press(Press::Confirm);
            played = true;
        }
        title.advance(Duration::from_secs_f32(1.0 / 60.0));
        for event in title.take_events() {
            synth.cue(Cue::from(event));
        }
        synth.render(&mut block, 2);
        samples.extend_from_slice(&block);
        time += 1.0 / 60.0;
    }
    samples
}

/// `seconds` seconds of the effects of `script` on the pond in spring, without its water, so that
/// only its sparse music lies under them, as soft as it is in the game.
fn effect(script: &[(f32, Cue)], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(RATE, SEED, Sound::Spring).at(Place::Pond);
    synth.set_ambience(false);
    let mut samples = Vec::new();
    let mut block = vec![0.0_f32; 2 * FRAME / 4];
    let mut time = 0.0;
    let mut cues = script.iter().peekable();
    while time < seconds {
        while let Some((_, cue)) = cues.next_if(|(at, _)| *at <= time) {
            synth.cue(*cue);
        }
        synth.render(&mut block, 2);
        samples.extend_from_slice(&block);
        time += 1.0 / 240.0;
    }
    samples
}

fn save(path: &Path, samples: &[f32]) -> std::io::Result<()> {
    write_wav(path, samples)?;
    println!("{}", path.display());
    Ok(())
}

/// A 16-bit stereo WAV.
fn write_wav(path: &Path, samples: &[f32]) -> std::io::Result<()> {
    let mut file = BufWriter::new(File::create(path)?);
    let data = u32::try_from(samples.len() * 2).unwrap_or(u32::MAX);
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + data).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16_u32.to_le_bytes())?;
    file.write_all(&1_u16.to_le_bytes())?;
    file.write_all(&2_u16.to_le_bytes())?;
    file.write_all(&RATE.to_le_bytes())?;
    file.write_all(&(RATE * 4).to_le_bytes())?;
    file.write_all(&4_u16.to_le_bytes())?;
    file.write_all(&16_u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data.to_le_bytes())?;
    for sample in samples {
        #[allow(clippy::cast_possible_truncation, reason = "the sample is already between -1 and 1")]
        let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        file.write_all(&value.to_le_bytes())?;
    }
    file.flush()
}
