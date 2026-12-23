//! The living colours of the MSX (ADR 0037): the light that runs over the painting, as the palette's
//! changes in the order of time, a tape for each season that starts again when it ends.
//!
//! The Amiga moves the light down the screen with the copper, band by band and in 24 bits. The V9968's
//! palette is one for the whole screen, 31 levels a channel: here each of the painting's colours has the
//! light of the height where it is most, and a channel moves by one level at most, those of a colour and
//! those of its neighbours at moments of their own. The colours of the blossoms, of the field and of the
//! ema stand still.
//!
//! A **change** is [`CHANGE`] bytes: the ticks after the one before, the entry of the palette, and its red,
//! green and blue. A chunk of [`CHUNK`] bytes has [`PER_CHUNK`] of them; entry 0 is the end of the tape.

use hirahira_garden::Sound;

use super::PAINTING_COLOURS;
use super::epal::{BORDER, LIGHT_HALF_INDEX, Rgb5};
use super::scene::{EMA, FIELD, HEIGHT, ROD, ROOF, Rect, SILK, WIDTH};
use super::sheet::Stamp;

/// The ticks of a wave, ten seconds, as on the Amiga.
pub const PERIOD: usize = 600;
/// The bytes of a change, those the Z80 reads at a time, and the changes in them.
pub const CHANGE: usize = 5;
pub const CHUNK: usize = 32;
pub const PER_CHUNK: usize = CHUNK / CHANGE;
/// The bytes of a season's tape.
pub const TAPE: usize = 6 * 1024;
/// How much a colour grows and shrinks: with more a channel would move by two levels, with the Amiga's
/// 3% only the lightest would move.
const SWING: f32 = 0.045;
/// The part of a wave between the top of the screen and its bottom.
const SCREEN: f32 = 0.5;
/// How much of a colour's pixels must be in the garden for it to move.
const GARDEN: f32 = 0.75;

/// The swing of red, green and blue, in sixteenths: warmer with more light, but in winter.
const fn tint(season: Sound) -> [f32; 3] {
    match season {
        Sound::Spring => [16.0, 15.0, 13.0],
        Sound::Summer => [16.0, 13.0, 9.0],
        Sound::Autumn => [16.0, 12.0, 9.0],
        Sound::Winter => [11.0, 13.0, 16.0],
    }
}

/// Whether the pixel is of the garden, and not of the kakejiku or of the ema.
fn garden(x: usize, y: usize) -> bool {
    let silk = FIELD.grown(SILK);
    let scroll = Rect {
        x: silk.x - ROD.1,
        y: silk.y - ROD.0,
        width: silk.width + 2 * ROD.1,
        height: silk.height + 2 * ROD.0,
    };
    let board = Rect {
        x: EMA.x - ROOF.1,
        y: EMA.y - ROOF.0,
        width: EMA.width + 2 * ROOF.1,
        height: EMA.height + ROOF.0,
    };
    !scroll.contains(x, y) && !board.contains(x, y)
}

/// The colours that move, each with the mean height of its pixels, from 0, the top, to 1.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "counts of pixels")]
pub fn moving(painting: &[u8], stamps: &[Stamp]) -> Vec<(u8, f32)> {
    let mut count = [[0_usize; 2]; PAINTING_COLOURS];
    let mut heights = [0_usize; PAINTING_COLOURS];
    for (at, &index) in painting.iter().enumerate() {
        let index = usize::from(index);
        let inside = garden(at % WIDTH, at / WIDTH);
        count[index][usize::from(inside)] += 1;
        if inside {
            heights[index] += at / WIDTH;
        }
    }
    for &index in stamps.iter().flat_map(|stamp| &stamp.bytes) {
        // A blossom is seen in many cells.
        count[usize::from(index)][0] += 8;
    }
    (LIGHT_HALF_INDEX + 1..=u8::MAX)
        .zip(count.iter().zip(heights).skip(usize::from(LIGHT_HALF_INDEX) + 1))
        .filter(|&(index, ([still, moving], _))| {
            // The screen's border has it too.
            index != BORDER && *moving > 0 && *moving as f32 >= GARDEN * (still + moving) as f32
        })
        .map(|(index, ([_, moving], height))| (index, height as f32 / (moving * HEIGHT) as f32))
        .collect()
}

/// `colour` at tick `tick` of the wave, at `height`.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "from 0 to 31"
)]
pub fn lit(colour: Rgb5, season: Sound, height: f32, tick: usize) -> Rgb5 {
    let light = (core::f32::consts::TAU * (tick as f32 / PERIOD as f32 - SCREEN * height)).sin();
    let tint = tint(season);
    core::array::from_fn(|channel| {
        let value = f32::from(colour[channel]);
        (value * (1.0 + SWING * tint[channel] / 16.0 * light)).round().clamp(0.0, 31.0) as u8
    })
}

/// The tape of `season`: [`TAPE`] bytes.
///
/// # Panics
///
/// If the changes do not fit: a painting has at most [`PAINTING_COLOURS`] colours, and they do.
#[must_use]
pub fn tape(painting: &[u8], stamps: &[Stamp], palette: &[Rgb5], season: Sound) -> Vec<u8> {
    let moving = moving(painting, stamps);
    let colours = |tick| -> Vec<Rgb5> {
        moving.iter().map(|&(index, height)| lit(palette[usize::from(index)], season, height, tick)).collect()
    };
    let mut shown = colours(PERIOD - 1);
    let mut changes = Vec::new();
    let mut last = 0;
    for tick in 0..PERIOD {
        let now = colours(tick);
        for (&(index, _), (old, new)) in moving.iter().zip(shown.iter().zip(&now)) {
            if old != new {
                let [red, green, blue] = *new;
                let ticks = u8::try_from(tick - last).unwrap_or(u8::MAX);
                changes.push([ticks, index, red, green, blue]);
                last = tick;
            }
        }
        shown = now;
    }
    changes.push([u8::try_from(PERIOD - last).unwrap_or(u8::MAX), 0, 0, 0, 0]);
    let mut bytes = Vec::with_capacity(TAPE);
    for chunk in changes.chunks(PER_CHUNK) {
        bytes.extend(chunk.concat());
        bytes.resize(bytes.len().next_multiple_of(CHUNK), 0);
    }
    assert!(bytes.len() <= TAPE);
    bytes.resize(TAPE, 0);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A garden of colours 5 to 7, from the top; the field and the ema of colour 8.
    fn painting() -> Vec<u8> {
        (0..WIDTH * HEIGHT)
            .map(|at| {
                if garden(at % WIDTH, at / WIDTH) {
                    5 + u8::try_from(at / WIDTH * 3 / HEIGHT).unwrap()
                } else {
                    8
                }
            })
            .collect()
    }

    #[test]
    fn only_the_gardens_colours_move_each_at_its_height() {
        let blossom = Stamp { width: 1, height: 1_000, bytes: vec![6; 10_000] };
        let moving = moving(&painting(), &[blossom]);
        assert_eq!(moving.iter().map(|&(index, _)| index).collect::<Vec<_>>(), [5, 7]);
        assert!(moving[0].1 < 0.34 && moving[1].1 > 0.66);
    }

    #[test]
    fn a_channel_moves_by_a_level_at_most_and_the_light_comes_later_below() {
        for season in [Sound::Spring, Sound::Summer, Sound::Autumn, Sound::Winter] {
            for value in 0..32 {
                for tick in 0..PERIOD {
                    let lit = lit([value; 3], season, 0.3, tick);
                    assert!(lit.iter().all(|&level| level.abs_diff(value) <= 1));
                }
            }
        }
        let first = |height| (0..PERIOD).find(|&tick| lit([25; 3], Sound::Spring, height, tick)[0] == 26);
        assert!(first(0.0) < first(0.5));
        assert_eq!(lit([25; 3], Sound::Winter, 0.0, PERIOD / 4), [26; 3]);
        assert_eq!(lit([14; 3], Sound::Winter, 0.0, PERIOD / 4), [14, 15, 15], "cooler with more light");
    }

    #[test]
    fn the_tape_goes_round_the_wave_and_comes_back() {
        let palette = [[0; 3], [1; 3], [2; 3], [3; 3], [4; 3], [30; 3], [25; 3], [20; 3], [28; 3]];
        let tape = tape(&painting(), &[], &palette, Sound::Spring);
        assert_eq!(tape.len(), TAPE);
        let changes: Vec<&[u8]> =
            tape.chunks(CHUNK).flat_map(|chunk| chunk[..PER_CHUNK * CHANGE].chunks(CHANGE)).collect();
        let end = changes.iter().position(|change| change[1] == 0).unwrap();
        let ticks: usize = changes[..=end].iter().map(|change| usize::from(change[0])).sum();
        assert_eq!(ticks, PERIOD);
        assert!(changes[..end].iter().all(|change| (5..8).contains(&change[1])));
        let last = changes[..end].iter().rev().find(|change| change[1] == 5).unwrap();
        assert_eq!(last[2..], lit([30; 3], Sound::Spring, moving(&painting(), &[])[0].1, PERIOD - 1));
    }
}
