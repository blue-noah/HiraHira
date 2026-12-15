//! Registra 45 secondi per stagione in file WAV, per ascoltare musica, effetti e suoni d'ambiente
//! senza giocare: atterraggi, spostamenti, una catena di tre raffiche e il vento del campo pieno.
//!
//! `cargo run --release -p hirahira_audio --example listen -- <cartella>`

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;

use hirahira_audio::{Cue, Synth};
use hirahira_garden::Sound;

const RATE: u32 = 48_000;
const SECONDS: u32 = 45;

/// Quando suona ogni segnale, in decimi di secondo dall'inizio.
const SCRIPT: [(u32, Cue); 12] = [
    (20, Cue::Land),
    (35, Cue::Shift),
    (40, Cue::Shift),
    (60, Cue::Land),
    (80, Cue::Turn),
    (100, Cue::Land),
    (120, Cue::Bloom(1)),
    (135, Cue::Bloom(2)),
    (150, Cue::Bloom(3)),
    (200, Cue::Land),
    (260, Cue::Frost),
    (320, Cue::Gust),
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("manca la cartella")?);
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

/// Un WAV a 16 bit, stereo.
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
        #[allow(clippy::cast_possible_truncation, reason = "il campione è già tra -1 e 1")]
        let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        file.write_all(&value.to_le_bytes())?;
    }
    file.flush()
}
