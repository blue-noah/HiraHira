//! Records 45 seconds per season to WAV files, to listen to music, effects and ambient sounds
//! without playing: landings, shifts, a chain of three gusts and the wind of the full field.
//!
//! `cargo run --release -p hirahira_audio --example listen -- <cartella>`

mod wav;

use std::path::PathBuf;

use hirahira_audio::{Cue, Synth};
use hirahira_garden::Sound;

const RATE: u32 = 48_000;
const SECONDS: u32 = 45;

/// When each cue sounds, in tenths of a second from the start.
const SCRIPT: [(u32, Cue); 12] = [
    (20, Cue::Land),
    (35, Cue::Shift),
    (40, Cue::Shift),
    (60, Cue::Land),
    (80, Cue::Turn),
    (100, Cue::Land),
    (120, Cue::Bloom { chain: 1, cells: 4 }),
    (135, Cue::Bloom { chain: 2, cells: 6 }),
    (150, Cue::Bloom { chain: 3, cells: 9 }),
    (200, Cue::Land),
    (260, Cue::Frost),
    (320, Cue::Gust),
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("missing folder")?);
    std::fs::create_dir_all(&out)?;
    for (index, season) in
        [Sound::Spring, Sound::Summer, Sound::Autumn, Sound::Winter].into_iter().enumerate()
    {
        let mut synth = Synth::new(RATE, 2026, Sound::Spring);
        synth.cue(Cue::Season(season));
        let mut samples = Vec::new();
        let mut block = vec![0.0_f32; 2 * RATE as usize / 10];
        for tenth in 0..SECONDS * 10 {
            for (at, cue) in SCRIPT {
                if at == tenth {
                    synth.cue(cue);
                }
            }
            synth.render(&mut block, 2);
            samples.extend_from_slice(&block);
        }
        let path = out.join(format!("{}-{season:?}.wav", index + 1).to_lowercase());
        wav::write(&path, RATE, &samples)?;
        println!("{}", path.display());
    }
    Ok(())
}
