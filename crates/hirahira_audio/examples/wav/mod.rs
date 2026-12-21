//! The WAV files the examples write.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

/// Writes the interleaved stereo `samples`, `rate` frames per second, as a 16-bit WAV in `path`.
pub fn write(path: &Path, rate: u32, samples: &[f32]) -> std::io::Result<()> {
    let mut file = BufWriter::new(File::create(path)?);
    let data = u32::try_from(samples.len() * 2).unwrap_or(u32::MAX);
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + data).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16_u32.to_le_bytes())?;
    file.write_all(&1_u16.to_le_bytes())?;
    file.write_all(&2_u16.to_le_bytes())?;
    file.write_all(&rate.to_le_bytes())?;
    file.write_all(&(rate * 4).to_le_bytes())?;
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
