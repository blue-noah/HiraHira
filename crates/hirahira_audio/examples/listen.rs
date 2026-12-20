//! Records 45 seconds per season to WAV files, to listen to music, effects and ambient sounds
//! without playing: landings, shifts, a chain of three gusts and the wind of the full field.
//!
//! `cargo run --release -p hirahira_audio --example listen -- <cartella>`

use std::fs::File;
use std::io::{BufWriter, Write};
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
        write_wav(&path, &samples)?;
        println!("{}", path.display());
    }
    Ok(())
}

/// A 16-bit stereo WAV.
fn write_wav(path: &PathBuf, samples: &[f32]) -> std::io::Result<()> {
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
