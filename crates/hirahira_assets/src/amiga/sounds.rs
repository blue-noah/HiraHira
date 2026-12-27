//! The sounds of the Amiga 1200 (ADR 0031, ADR 0036): `sounds.hha`, on the first disk at the
//! start of `HiraHira.gme`, the first file the game reads (ADR 0045): the loader's theme plays from it.
//!
//! Paula plays four 8-bit channels, each a sample in Chip RAM at its own rate and volume, with no
//! mixing on the processor. The game plays the desktop's own music and effects
//! ([`hirahira_audio::export`]) with **looped instruments**: each timbre, or each chord of one, is
//! a loop holding a whole number of its periods, drawn from the desktop's partials and normalised
//! to 8 bits; the envelope, the glides of the pitch, the vibrato and the trills are the volume and
//! the period that the game writes once per field, 50 times a second. A loop is a few hundred
//! bytes, and it plays at every pitch and for as long as the note lasts.
//!
//! - **Tonal timbres.** A partial at ratio `p` of the note becomes harmonic `round(p × cycles)`
//!   of a loop of `cycles` periods, with `cycles` the smallest that puts every partial within
//!   [`TUNING`] of where it is: the bell's partials at 2.76 and 5.4 of the note, with 5 periods,
//!   sit at 2.8 and 5.4. Two partials closer than [`BEATING`] beat against each other, like the
//!   fūrin's at 1 and 1.006: the loop has them as one, and their beating is a tremolo of the
//!   volume, faster on higher notes.
//! - **Chords.** Notes struck together in the same way, as the chord of the season change, or
//!   held, as the pads of the music, are one loop: the notes in just intonation (5/4, 3/2, 5/3...),
//!   so that they share a period.
//! - **Variants.** Paula plays at most about 28 600 samples a second (period 124), and has no
//!   filter of its own against the steps between samples: a loop played slowly, a few thousand
//!   samples a second, buzzes. Each loop is long enough for its lowest note to play at least
//!   [`FLOOR`] samples a second, and it is there in up to [`VARIANTS`] variants, each half as long
//!   as the one before and with only the partials below its Nyquist frequency, down to the one its
//!   highest note needs: the game takes the longest one that a note's pitch allows.
//! - **Rates.** Paula reads every sample from Chip RAM, which the game shares on the stock A1200,
//!   so an instrument plays no faster than it needs ([`reach`]): the highest rate at which none of
//!   its notes, a semitone apart, has more than [`LOSS`] of its energy blurred beyond what Paula's
//!   fastest rate blurs, lost above the Nyquist frequency or in the images of the steps between
//!   samples. The pads and the low chords play at 10 000 to 13 000 samples a second, the high
//!   instruments up to 28 600. The game knows it by the shortest period of each instrument.
//! - **Noises.** The wind of the gusts and of winter, and the cicadas, are a stretch of the
//!   desktop's own voice, decimated: the wind at 1 200 samples a second for one whole swell of its
//!   filter, 1.25 s, the cicadas at 12 000 for 10 of their pulses.
//!
//! **The file**: u32 its bytes unpacked, then the file packed with the LZ of the paintings
//! ([`super::pack`]). Unpacked, big-endian:
//!
//! | Byte | Content |
//! | --- | --- |
//! | 0 | `HHAU` |
//! | 4 | u16: version, [`VERSION`] |
//! | 6 | u16: the instruments |
//! | 8 | u32: where the samples start, and u32 their bytes |
//! | 16 | the instruments, [`INSTRUMENT`] bytes each |
//! | | the four seasons, spring first, then the loader's theme: [`RECORDS`] of [`SEASON`] bytes |
//! | | the programs of the cues and the samples |
//!
//! An **instrument**: u32 offset of its samples from their start; u16 bytes of the first variant;
//! u8 variants; u8 flags (1: the tremolo is a beating, its rate a share of the note's frequency);
//! u16 periods of the note in the loop; u16 vibrato depth (of the period, in 1/65 536) and u16 its
//! rate (of a cycle per field, in 1/65 536); u16 tremolo depth and rate, the same way (a beating's
//! rate is the beat's share of the frequency, in 1/65 536); then [`BENDS`] u16, the pitch at each
//! of the first fields in 1/4 096 of the note's, and u16 the pitch after them; u16 the shortest
//! period a note may start with, so that through its glide it stays within Paula's reach and it
//! plays no faster than its rate.
//!
//! A **tone** ([`TONE`] bytes): u8 instrument; u8 fields of delay; u8 fields of attack (0: at
//! once); u8 0; u16 Paula volume at the peak, in 1/256 (64 × 256 at most); u16 fields at the peak;
//! u16 the decay, what the level is multiplied by at each field, in 1/65 536; u16 0; u32 the
//! frequency, in 1/16 Hz.
//!
//! A **season**, or the **theme** (whose cues 0–9 are the bells of the loader's tenths and whose
//! ambience is the wind): u16 tempo in hundredths of a beat per minute; u8 beats per chord; u8 the chance out
//! of 256 of a melody note; i8 the lowest and i8 the highest degree of the melody; [`DEGREES`] u8,
//! the MIDI note of each degree; 4 u8, the lowest MIDI note of each chord; u16 0; the tone of the
//! chords and that of the melody, without frequency; [`CUES`] u32, where the program of each cue is
//! ([`CUE_ORDER`]); u32 where its ambience is and u32 its bytes. A **program**: u16 tones, then the
//! tones, delays from the cue.
//!
//! **The ambience** of a season: what the desktop's nature plays in [`TAPE_SECONDS`] seconds, burst
//! by burst; at the end it starts again. A burst: u16 fields since the previous one, then a
//! program. The four together weigh less than 2 KB packed, so they stay on the first disk.

use hirahira_audio::export::{self, DEGREES, Tone};
use hirahira_audio::{Cue, Timbre};
use hirahira_garden::Sound;

use super::pack::pack;

/// The format's version.
pub const VERSION: u16 = 3;
/// The bytes of an instrument.
pub const INSTRUMENT: usize = 34;
/// The bytes of a tone.
pub const TONE: usize = 16;
/// The bytes of a season.
pub const SEASON: usize = 6 + DEGREES + 6 + 2 * TONE + 4 * CUES + 8;
/// The fields of a pitch glide that an instrument tells one by one; then the pitch stays.
pub const BENDS: usize = 6;
/// The cues of every season.
pub const CUES: usize = 16;
/// The blossoms of the bloom's cue: the desktop plays a note as each one bursts (ADR 0032), and the
/// Amiga, whose cues are made here, plays the notes of the smallest group, four, at that group's
/// pace whatever the size of the group, while its blossoms burst in the same cascade (ADR 0033).
pub const BLOOM_CELLS: u8 = 4;
/// The cues in the order of the programs: shift, turn, land, frost, gust, season, then the eight
/// links of a chain; the links beyond the eighth climb no further.
pub const CUE_ORDER: [Cue; CUES] = [
    Cue::Shift,
    Cue::Turn,
    Cue::Land,
    Cue::Frost,
    Cue::Gust,
    // The season's own: replaced for each season by `Cue::Season(season)`.
    Cue::Season(Sound::Spring),
    Cue::Bloom { chain: 1, cells: BLOOM_CELLS },
    Cue::Bloom { chain: 2, cells: BLOOM_CELLS },
    Cue::Bloom { chain: 3, cells: BLOOM_CELLS },
    Cue::Bloom { chain: 4, cells: BLOOM_CELLS },
    Cue::Bloom { chain: 5, cells: BLOOM_CELLS },
    Cue::Bloom { chain: 6, cells: BLOOM_CELLS },
    Cue::Bloom { chain: 7, cells: BLOOM_CELLS },
    Cue::Bloom { chain: 8, cells: BLOOM_CELLS },
    Cue::RareBorn,
    Cue::RareGathered,
];
/// The seasons, in the order of the file.
pub const SEASONS: [Sound; 4] = [Sound::Spring, Sound::Summer, Sound::Autumn, Sound::Winter];
/// The records of the file: the four seasons, then the loader's theme ([`export::theme`]).
pub const RECORDS: usize = SEASONS.len() + 1;
/// Paula's clock on a PAL machine, in hertz: a period of `p` plays `PAULA / p` samples a second.
pub const PAULA: u32 = 3_546_895;
/// The shortest period Paula plays with DMA.
pub const SHORTEST: u32 = 124;
/// The fewest samples a second a note plays: as many as most of the Amiga's own samples have.
pub const FLOOR: u32 = 5_000;
/// The fields per second of a PAL screen: the game changes volumes and periods at each one.
pub const FIELDS: f32 = 50.0;
/// Paula's volume per unit of the synthesiser's amplitude, through its master volume of 0.8: the
/// landing of spring, the loudest sound at 0.25, comes to the full 64.
pub const LOUDNESS: f32 = 256.0;
/// How far from its place a partial may move to fit the loop: 1.5 %, a quarter of a semitone.
pub const TUNING: f32 = 0.015;
/// Two partials closer than this beat against each other: 1 %.
pub const BEATING: f32 = 0.01;
/// The most periods in a loop.
pub const MOST_CYCLES: u32 = 64;
/// The most variants of a loop.
pub const VARIANTS: usize = 6;
/// The seed of the synthesiser: the sleigh bells pick their pitches from it, the ambience its
/// moments.
pub const SEED: u32 = 2026;
/// The most of a note's energy that playing it slower may take away, above what Paula's fastest
/// rate already takes: a hundredth.
pub const LOSS: f32 = 0.01;
/// The seconds of ambience in a season's section.
pub const TAPE_SECONDS: f32 = 150.0;
/// The wind's samples per second, and its loop, one swell of its filter, in seconds. It is played
/// as a note of [`WIND_FREQUENCY`] hertz with [`WIND_CYCLES`] periods in the loop.
pub const WIND_RATE: u32 = 1_200;
/// The seconds of the wind's loop.
pub const WIND_SECONDS: f32 = 1.25;
/// The frequency of the wind's notes, which on the desktop have none.
pub const WIND_FREQUENCY: f32 = 4.0;
/// The periods of [`WIND_FREQUENCY`] in the wind's loop.
pub const WIND_CYCLES: u32 = 5;
/// The cicadas' samples per second.
pub const CICADA_RATE: u32 = 12_000;
/// The pulses of the cicadas' buzz in their loop, at [`CICADA_PULSES`] a second.
pub const CICADA_CYCLES: u32 = 10;
/// The pulses per second of the cicadas' loop.
pub const CICADA_PULSES: f32 = 200.0;

/// What an instrument plays: a timbre, struck alone or as a chord of these intervals in semitones
/// from the lowest note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voicing {
    /// The timbre.
    pub timbre: Timbre,
    /// The intervals from the lowest note, 0 first.
    pub chord: Vec<u8>,
}

/// An instrument: its loop in up to [`VARIANTS`] variants, and how the game moves it.
#[derive(Clone, Debug, PartialEq)]
pub struct Instrument {
    /// The periods of the note in the loop.
    pub cycles: u32,
    /// The loops, each half as long as the one before.
    pub variants: Vec<Vec<i8>>,
    /// The vibrato: depth, of the period, and rate, cycles per field, both in 1/65 536.
    pub vibrato: (u16, u16),
    /// The tremolo: how far the volume drops from the peak and the rate, as the vibrato; if
    /// `beating`, the rate is a share of the note's frequency.
    pub tremolo: (u16, u16),
    /// The tremolo is the beating of two partials.
    pub beating: bool,
    /// The pitch at each of the first fields, then after them, in 1/4 096 of the note's.
    pub bends: [u16; BENDS + 1],
    /// The shortest period a note may start with: through its glide it stays within Paula's reach,
    /// and it plays no faster than the instrument needs ([`reach`]).
    pub floor: u16,
}

/// The sounds of the Amiga: `sounds.hha`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sounds {
    /// The file, packed.
    pub file: Vec<u8>,
    /// The file before packing.
    pub raw: Vec<u8>,
}

/// The just ratio of an interval of `semitones`, from 0 to 24, as a reduced fraction.
#[must_use]
pub const fn just(semitones: u8) -> (u32, u32) {
    const OCTAVE: [(u32, u32); 12] = [
        (1, 1),
        (16, 15),
        (9, 8),
        (6, 5),
        (5, 4),
        (4, 3),
        (45, 32),
        (3, 2),
        (8, 5),
        (5, 3),
        (16, 9),
        (15, 8),
    ];
    let (top, bottom) = OCTAVE[(semitones % 12) as usize];
    let top = top << (semitones / 12);
    let common = gcd(top, bottom);
    (top / common, bottom / common)
}

const fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// A partial: its ratio to the note and its weight.
type Partial = (f32, f32);

/// The partials of `voicing`: ratio to the lowest note and weight, each note's weights divided by
/// the timbre's total as the desktop does; the pairs that beat taken as one. Also the smallest
/// number of periods the chord's notes share, and the beating (the ratio between the two partials,
/// and twice the weaker one's share of the timbre: how far the volume drops).
fn partials(voicing: &Voicing) -> (Vec<Partial>, u32, Option<Partial>) {
    let own = voicing.timbre.partials();
    let total: f32 = own.iter().map(|(_, weight)| weight).sum();
    let mut merged: Vec<(f32, f32)> = Vec::new();
    let mut beat = None;
    for &(ratio, weight) in own {
        if let Some(near) = merged.iter_mut().find(|(other, _)| (ratio / *other - 1.0).abs() < BEATING) {
            beat = Some((ratio / near.0 - 1.0, 2.0 * weight.min(near.1) / total));
            near.1 += weight;
        } else {
            merged.push((ratio, weight));
        }
    }
    let mut common = 1;
    let mut chord = Vec::new();
    for &interval in &voicing.chord {
        let (top, bottom) = just(interval);
        common = common * bottom / gcd(common, bottom);
        #[allow(clippy::cast_precision_loss, reason = "small fractions")]
        let note = top as f32 / bottom as f32;
        chord.extend(merged.iter().map(|(ratio, weight)| (ratio * note, weight / total)));
    }
    (chord, common, beat)
}

/// The partials as harmonics of a loop of `cycles` periods.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "small loops"
)]
fn harmonics(partials: &[(f32, f32)], cycles: u32) -> Vec<(u32, f32)> {
    partials
        .iter()
        .map(|(ratio, weight)| (((ratio * cycles as f32).round() as u32).max(1), *weight))
        .collect()
}

/// A loop of `length` samples with the harmonics below its Nyquist frequency.
#[allow(clippy::cast_precision_loss, reason = "small loops")]
fn wave(harmonics: &[(u32, f32)], length: u32) -> Vec<f32> {
    (0..length)
        .map(|at| {
            harmonics
                .iter()
                .filter(|(harmonic, _)| 2 * harmonic < length)
                .map(|(harmonic, weight)| {
                    weight
                        * (core::f32::consts::TAU * ((harmonic * at) % length) as f32 / length as f32).sin()
                })
                .sum()
        })
        .collect()
}

/// The periods in the loop for `partials` of a chord that shares `common` periods: the fewest that
/// put every partial within [`TUNING`] of its place.
#[allow(clippy::cast_precision_loss, reason = "small loops")]
fn cycles(partials: &[(f32, f32)], common: u32) -> u32 {
    let fits = |cycles: u32| {
        partials.iter().all(|(ratio, _)| {
            let harmonic = (ratio * cycles as f32).round().max(1.0);
            (harmonic / (ratio * cycles as f32) - 1.0).abs() <= TUNING
        })
    };
    (1..=MOST_CYCLES)
        .map(|times| common * times)
        .find(|&cycles| fits(cycles) || cycles >= MOST_CYCLES)
        .unwrap_or(common)
}

/// The lengths of the variants of a loop of `cycles` periods whose highest harmonic is `highest`,
/// for notes from `low` to `high` hertz: the first long enough for `low` to play at [`FLOOR`]
/// samples a second, the last short enough for `high` to play within Paula's reach.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "small loops"
)]
fn lengths(cycles: u32, highest: u32, (low, high): (f32, f32), reach: f32) -> Vec<u32> {
    let floor = (FLOOR as f32 * cycles as f32 / low.max(1.0)).ceil() as u32;
    let longest = floor.max(2 * highest + 2).next_power_of_two().max(8);
    let mut lengths = Vec::new();
    for variant in 0..VARIANTS {
        let length = longest >> variant;
        if length <= 2 * cycles {
            break;
        }
        lengths.push(length);
        if length as f32 * high / cycles as f32 <= reach {
            break;
        }
    }
    lengths
}

/// How much of a note at `note` hertz of a loop of `cycles` periods with `harmonics`, in variants
/// of `lengths`, is not the note when it plays at `reach` samples a second at most: the share of
/// its energy in the harmonics at or above the Nyquist frequency of the variant it takes, which it
/// loses, plus that of their images, which Paula's steps between samples put at the rate less each
/// harmonic, with `f / (rate − f)` of its amplitude.
#[allow(clippy::cast_precision_loss, reason = "small loops")]
fn blur(harmonics: &[(u32, f32)], cycles: u32, lengths: &[u32], note: f32, reach: f32) -> f32 {
    let length = lengths
        .iter()
        .copied()
        .find(|length| *length as f32 * note / cycles as f32 <= reach)
        .unwrap_or_else(|| lengths.last().copied().unwrap_or(2));
    let rate = length as f32 * note / cycles as f32;
    let total: f32 = harmonics.iter().map(|(_, weight)| weight * weight).sum();
    let blur: f32 = harmonics
        .iter()
        .map(|(harmonic, weight)| {
            if 2 * harmonic >= length {
                return weight * weight;
            }
            let frequency = *harmonic as f32 * note / cycles as f32;
            let image = frequency / (rate - frequency);
            weight * weight * image * image
        })
        .sum();
    blur / total.max(f32::MIN_POSITIVE)
}

/// The highest rate the notes from `low` to `high` hertz of a loop of `cycles` periods with
/// `harmonics` play at, in samples a second: the lowest at which no note, a semitone apart, has
/// more than [`LOSS`] of its energy blurred ([`blur`]) beyond what Paula's fastest rate already
/// blurs; and not below twice [`FLOOR`], so that every note still plays at least [`FLOOR`] samples
/// a second. Paula reads a word for every two samples, from Chip RAM: on the stock A1200 the game
/// shares it, and the low voices need not take the time of the high ones.
#[allow(clippy::cast_precision_loss, reason = "small loops")]
fn reach(harmonics: &[(u32, f32)], cycles: u32, (low, high): (f32, f32)) -> f32 {
    let highest = harmonics.iter().map(|(harmonic, _)| *harmonic).max().unwrap_or(1);
    let fastest = (PAULA / SHORTEST) as f32;
    let range = (low, high);
    let quickest = lengths(cycles, highest, range, fastest);
    let worse = |reach: f32| {
        let lengths = lengths(cycles, highest, range, reach);
        let mut note = low;
        let mut most = 0.0_f32;
        while note <= high * 1.001 {
            let note_at = note.min(high);
            most = most.max(
                blur(harmonics, cycles, &lengths, note_at, reach)
                    - blur(harmonics, cycles, &quickest, note_at, fastest),
            );
            note = if note < high && note * 1.059_463 > high { high } else { note * 1.059_463 };
        }
        most
    };
    let mut reach = 2.0 * FLOOR as f32;
    while reach < fastest && worse(reach) > LOSS {
        reach *= 1.05;
    }
    reach.min(fastest)
}

/// `samples` at `rate` brought to `rate / factor` samples a second, through a windowed sinc low
/// pass at nine tenths of the new Nyquist frequency. The samples are a loop: the end continues
/// into the start.
#[allow(clippy::cast_precision_loss, reason = "short filters and indices")]
#[must_use]
pub fn decimate(samples: &[f32], factor: usize) -> Vec<f32> {
    let half = 8 * factor;
    let cutoff = 0.45 / factor as f32;
    let taps: Vec<f32> = (0..=2 * half)
        .map(|tap| {
            let x = tap as f32 - half as f32;
            let sinc = if tap == half {
                2.0 * cutoff
            } else {
                (core::f32::consts::TAU * cutoff * x).sin() / (core::f32::consts::PI * x)
            };
            sinc * (0.5 - 0.5 * (core::f32::consts::TAU * tap as f32 / (2 * half) as f32).cos())
        })
        .collect();
    (0..samples.len() / factor)
        .map(|out| {
            let centre = out * factor + samples.len();
            taps.iter()
                .enumerate()
                .map(|(tap, weight)| weight * samples[(centre + tap - half) % samples.len()])
                .sum()
        })
        .collect()
}

/// The noise loop of `timbre`, the wind or the cicadas: its periods and its samples, at the
/// synthesiser's amplitude for volume 1.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "seconds of samples"
)]
fn noise(timbre: Timbre) -> (u32, Vec<f32>) {
    const RATE: u32 = 48_000;
    let (rate, seconds, frequency, cycles) = if timbre == Timbre::Wind {
        (WIND_RATE, WIND_SECONDS, 0.0, WIND_CYCLES)
    } else {
        (CICADA_RATE, CICADA_CYCLES as f32 / CICADA_PULSES, CICADA_PULSES, CICADA_CYCLES)
    };
    // The second stretch: the filters have settled, and the swell or the pulses start again where
    // they started.
    let held = export::hold(timbre, frequency, 2.0 * seconds, RATE, SEED);
    let stretch = (seconds * RATE as f32).round() as usize;
    (cycles, decimate(&held[stretch..2 * stretch], (RATE / rate) as usize))
}

/// The swing of the vibrato or tremolo in `curve`, sampled every millisecond from 2 to 12 seconds:
/// its lowest and highest value, and its rate in cycles per field in 1/65 536. None if it does not
/// swing.
#[allow(clippy::cast_precision_loss, reason = "small values")]
fn wobble(curve: impl Fn(f32) -> f32) -> Option<(f32, f32, u16)> {
    let samples: Vec<f32> = (0..10_000).map(|at| curve(2.0 + at as f32 / 1_000.0)).collect();
    let (low, high) = samples
        .iter()
        .fold((f32::MAX, f32::MIN), |(low, high), sample| (low.min(*sample), high.max(*sample)));
    let middle = f32::midpoint(low, high);
    let rises = samples.windows(2).filter(|pair| pair[0] < middle && pair[1] >= middle).count();
    (high - low >= 1e-4).then(|| (low, high, share(rises as f32 / 10.0 / FIELDS)))
}

/// A share in 1/65 536.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a share")]
fn share(value: f32) -> u16 {
    (value * 65_536.0).round().clamp(0.0, 65_535.0) as u16
}

/// The loops of `voicing` at the synthesiser's amplitude for volume 1, for notes from `low` to
/// `high` hertz, its periods and the highest rate it plays at ([`reach`]).
#[allow(clippy::cast_precision_loss, reason = "Paula's rates")]
fn loops(voicing: &Voicing, range: (f32, f32)) -> (u32, Vec<Vec<f32>>, f32) {
    if voicing.timbre.partials().is_empty() {
        let (cycles, samples) = noise(voicing.timbre);
        return (cycles, vec![samples], (PAULA / SHORTEST) as f32);
    }
    let (partials, common, _) = partials(voicing);
    let cycles = cycles(&partials, common);
    let harmonics = harmonics(&partials, cycles);
    let highest = harmonics.iter().map(|(harmonic, _)| *harmonic).max().unwrap_or(1);
    let reach = reach(&harmonics, cycles, range);
    let lengths = lengths(cycles, highest, range, reach);
    (cycles, lengths.into_iter().map(|length| wave(&harmonics, length)).collect(), reach)
}

/// The synthesiser's amplitude at volume 1 that the full scale of the loops of `voicing` stands
/// for: their peak, measured on a long loop.
#[must_use]
pub fn peak(voicing: &Voicing) -> f32 {
    let samples = if voicing.timbre.partials().is_empty() {
        noise(voicing.timbre).1
    } else {
        let (partials, common, _) = partials(voicing);
        wave(&harmonics(&partials, cycles(&partials, common)), 4_096)
    };
    samples.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
}

/// The instrument of `voicing`, for notes from `low` to `high` hertz.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "8-bit samples and small values"
)]
#[must_use]
pub fn instrument(voicing: &Voicing, range: (f32, f32)) -> Instrument {
    let timbre = voicing.timbre;
    let (cycles, loops, reach) = loops(voicing, range);
    let scale = 127.0 / peak(voicing).max(f32::MIN_POSITIVE);
    let variants = loops
        .iter()
        .map(|samples| {
            samples.iter().map(|sample| (sample * scale).round().clamp(-127.0, 127.0) as i8).collect()
        })
        .collect();
    // The vibrato swings the period around the note's, by half the swing; the tremolo drops the
    // volume from the peak, by the whole swing.
    let vibrato = wobble(|time| timbre.bend(time))
        .map_or((0, 0), |(low, high, rate)| (share((high - low) / (high + low)), rate));
    let (tremolo, beating) = match partials(voicing).2 {
        Some((ratio, drop)) => ((share(drop), share(ratio)), true),
        None => (
            wobble(|time| timbre.swell(time))
                .map_or((0, 0), |(low, high, rate)| (share((high - low) / high), rate)),
            false,
        ),
    };
    let mut bends = [4_096_u16; BENDS + 1];
    if vibrato.0 == 0 {
        for (field, bend) in (0_u8..).zip(&mut bends) {
            let time = if usize::from(field) == BENDS { 60.0 } else { (f32::from(field) + 0.5) / FIELDS };
            *bend = (timbre.bend(time) * 4_096.0).round().clamp(0.0, 65_535.0) as u16;
        }
    }
    let steepest = bends.iter().copied().max().unwrap_or(4_096).max(4_096);
    let floor = (SHORTEST * u32::from(steepest) / 4_096).max((PAULA as f32 / reach).ceil() as u32);
    let floor = u16::try_from(floor).unwrap_or(u16::MAX);
    Instrument { cycles, variants, vibrato, tremolo, beating, bends, floor }
}

/// The tones in `tones` grouped into what one instrument plays: the notes struck together in the
/// same way become one chord, on the lowest. Each with its voicing.
#[must_use]
pub fn group(tones: &[Tone]) -> Vec<(Voicing, Tone)> {
    let mut groups: Vec<(Voicing, Tone)> = Vec::new();
    for tone in tones {
        let same = |other: &Tone| {
            other.timbre == tone.timbre
                && other.delay.to_bits() == tone.delay.to_bits()
                && other.volume.to_bits() == tone.volume.to_bits()
                && [other.attack, other.hold, other.decay].map(f32::to_bits)
                    == [tone.attack, tone.hold, tone.decay].map(f32::to_bits)
        };
        match groups.iter_mut().find(|(_, other)| same(other)) {
            Some((voicing, lowest)) => {
                let low = lowest.frequency.min(tone.frequency);
                let notes: Vec<f32> = voicing
                    .chord
                    .iter()
                    .map(|interval| lowest.frequency * (f32::from(*interval) / 12.0).exp2())
                    .chain([tone.frequency])
                    .collect();
                let mut chord: Vec<u8> = notes.iter().map(|note| interval(low, *note)).collect();
                chord.sort_unstable();
                chord.dedup();
                voicing.chord = chord;
                lowest.frequency = low;
            }
            None => groups.push((Voicing { timbre: tone.timbre, chord: vec![0] }, *tone)),
        }
    }
    groups
}

/// The semitones from `low` up to `high` hertz.
fn interval(low: f32, high: f32) -> u8 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "chords within two octaves")]
    let semitones = (12.0 * (high / low).log2()).round().clamp(0.0, 24.0) as u8;
    semitones
}

/// The instruments as the tones ask for them: what each plays, its peak, and its lowest and highest
/// note.
#[derive(Default)]
struct Band {
    voicings: Vec<(Voicing, f32, (f32, f32))>,
}

impl Band {
    /// The number of the instrument of `voicing`, which plays `frequency` too.
    fn number(&mut self, voicing: &Voicing, frequency: f32) -> u8 {
        let index = self.voicings.iter().position(|(other, ..)| other == voicing).unwrap_or_else(|| {
            self.voicings.push((voicing.clone(), peak(voicing), (f32::MAX, 0.0)));
            self.voicings.len() - 1
        });
        let range = &mut self.voicings[index].2;
        if frequency > 0.0 {
            *range = (range.0.min(frequency), range.1.max(frequency));
        }
        u8::try_from(index).unwrap_or(u8::MAX)
    }

    /// Tone `tone`, played by the instrument of `voicing`, in the file's form.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "fields and volumes are small"
    )]
    fn tone(&mut self, voicing: &Voicing, tone: &Tone) -> [u8; TONE] {
        let wind = voicing.timbre == Timbre::Wind;
        let frequency = if wind { WIND_FREQUENCY } else { tone.frequency };
        let number = self.number(voicing, frequency);
        let peak = self.voicings[usize::from(number)].1;
        let fields = |seconds: f32| (seconds * FIELDS).round().clamp(0.0, 65_535.0) as u16;
        let volume = (tone.volume * peak * LOUDNESS * 256.0).round().clamp(0.0, 64.0 * 256.0) as u16;
        // A struck note rises in 3 milliseconds: at once, for a field.
        let attack = if tone.attack < 0.5 / FIELDS { 0 } else { fields(tone.attack).min(255) };
        let decay = share((-1.0 / FIELDS / tone.decay.max(1e-3)).exp());
        let mut bytes = [0; TONE];
        bytes[0] = number;
        bytes[1] = fields(tone.delay).min(255) as u8;
        bytes[2] = attack as u8;
        bytes[4..6].copy_from_slice(&volume.to_be_bytes());
        bytes[6..8].copy_from_slice(&fields(tone.hold).to_be_bytes());
        bytes[8..10].copy_from_slice(&decay.to_be_bytes());
        bytes[12..16].copy_from_slice(&((frequency * 16.0).round() as u32).to_be_bytes());
        bytes
    }

    /// The tones of `tones`, grouped, after their count.
    fn program(&mut self, tones: &[Tone]) -> Vec<u8> {
        let groups = group(tones);
        let mut bytes = u16::try_from(groups.len()).unwrap_or(0).to_be_bytes().to_vec();
        for (voicing, tone) in &groups {
            bytes.extend(self.tone(voicing, tone));
        }
        bytes
    }

    /// The instruments, in the order of their numbers.
    fn instruments(&self) -> Vec<Instrument> {
        self.voicings
            .iter()
            .map(|(voicing, _, (low, high))| instrument(voicing, (low.min(*high), *high)))
            .collect()
    }
}

/// The ambience of `season` in its section's form, through the instruments of `band`.
fn ambience(season: Sound, band: &mut Band) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut last = 0;
    for (look, tones) in export::ambience(season, SEED, TAPE_SECONDS, 1.0 / FIELDS) {
        bytes.extend(u16::try_from(look - last).unwrap_or(u16::MAX).to_be_bytes());
        bytes.extend(band.program(&tones));
        last = look;
    }
    bytes
}

/// The record of `music`, without the places of its programs, with the instruments of `band`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "tempos and notes are small"
)]
fn record(music: &export::Music, band: &mut Band) -> Vec<u8> {
    let lowest = music.chords[0][0];
    let chord = music.chords[0].iter().map(|note| u8::try_from(note - lowest).unwrap_or(0)).collect();
    let pad = Voicing { timbre: music.pad.timbre, chord };
    let melody = Voicing { timbre: music.melody.timbre, chord: vec![0] };
    for chord in music.chords {
        band.number(&pad, music.pad.frequency * ((chord[0] - lowest) as f32 / 12.0).exp2());
    }
    let (low, high) = music.range;
    let base = music.pad.frequency / (f32::from(i16::try_from(lowest).unwrap_or(0) - 69) / 12.0).exp2();
    for degree in &music.degrees[usize::try_from(low).unwrap_or(0)..=usize::try_from(high).unwrap_or(0)] {
        band.number(&melody, base * (f32::from(i16::try_from(*degree).unwrap_or(0) - 69) / 12.0).exp2());
    }
    let mut record = Vec::with_capacity(SEASON);
    record.extend(((music.tempo * 100.0).round() as u16).to_be_bytes());
    record.push(u8::try_from(music.beats_per_chord).unwrap_or(8));
    record.push(u8::try_from(music.chance).unwrap_or(u8::MAX));
    record.extend([low, high].map(|degree| i8::try_from(degree).unwrap_or(0).to_be_bytes()[0]));
    record.extend(music.degrees.map(|note| u8::try_from(note).unwrap_or(0)));
    record.extend(music.chords.map(|chord| u8::try_from(chord[0]).unwrap_or(0)));
    record.extend([0, 0]);
    record.extend(band.tone(&pad, &Tone { frequency: 0.0, ..music.pad }));
    record.extend(band.tone(&melody, &music.melody));
    record
}

/// The sounds of the Amiga.
#[must_use]
pub fn sounds() -> Sounds {
    let mut band = Band::default();
    let mut records = Vec::new();
    let mut programs = Vec::new();
    let mut ambiences = Vec::new();
    for sound in SEASONS {
        records.push(record(&export::music(sound), &mut band));
        let cues: Vec<Vec<u8>> = CUE_ORDER
            .iter()
            .map(|cue| {
                let cue = if matches!(cue, Cue::Season(_)) { Cue::Season(sound) } else { *cue };
                band.program(&export::cue(sound, cue, SEED))
            })
            .collect();
        programs.push(cues);
        ambiences.push(ambience(sound, &mut band));
    }
    // The theme: its cues are the bells of the tenths of the work, the others silent; its ambience
    // the wind.
    records.push(record(&export::theme(), &mut band));
    programs.push(
        (0..CUES)
            .map(|cue| {
                let bell = if cue < export::THEME_BELLS { export::theme_bell(cue) } else { Vec::new() };
                band.program(&bell)
            })
            .collect(),
    );
    let mut wind = Vec::new();
    let mut last = 0;
    for (look, tones) in export::theme_wind(TAPE_SECONDS / 2.0, 1.0 / FIELDS) {
        wind.extend(u16::try_from(look - last).unwrap_or(u16::MAX).to_be_bytes());
        wind.extend(band.program(&tones));
        last = look;
    }
    ambiences.push(wind);
    let instruments = band.instruments();
    let mut tail: Vec<u8> = Vec::new();
    let start = 16 + INSTRUMENT * instruments.len() + SEASON * RECORDS;
    for ((record, cues), ambience) in records.iter_mut().zip(&programs).zip(&ambiences) {
        for program in cues {
            record.extend(u32::try_from(start + tail.len()).unwrap_or(0).to_be_bytes());
            tail.extend(program);
        }
        record.extend(u32::try_from(start + tail.len()).unwrap_or(0).to_be_bytes());
        record.extend(u32::try_from(ambience.len()).unwrap_or(0).to_be_bytes());
        tail.extend(ambience);
    }
    let mut samples = Vec::new();
    let mut table = Vec::new();
    for instrument in &instruments {
        table.extend(u32::try_from(samples.len()).unwrap_or(0).to_be_bytes());
        table.extend(u16::try_from(instrument.variants[0].len()).unwrap_or(0).to_be_bytes());
        table.push(u8::try_from(instrument.variants.len()).unwrap_or(0));
        table.push(u8::from(instrument.beating));
        table.extend(u16::try_from(instrument.cycles).unwrap_or(0).to_be_bytes());
        for value in [instrument.vibrato.0, instrument.vibrato.1, instrument.tremolo.0, instrument.tremolo.1]
        {
            table.extend(value.to_be_bytes());
        }
        for bend in instrument.bends {
            table.extend(bend.to_be_bytes());
        }
        table.extend(instrument.floor.to_be_bytes());
        for variant in &instrument.variants {
            samples.extend(variant.iter().map(|sample| sample.to_be_bytes()[0]));
        }
    }
    let mut raw = b"HHAU".to_vec();
    raw.extend(VERSION.to_be_bytes());
    raw.extend(u16::try_from(instruments.len()).unwrap_or(0).to_be_bytes());
    raw.extend(u32::try_from(start + tail.len()).unwrap_or(0).to_be_bytes());
    raw.extend(u32::try_from(samples.len()).unwrap_or(0).to_be_bytes());
    raw.extend(table);
    for record in &records {
        raw.extend(record);
    }
    raw.extend(tail);
    raw.extend(samples);
    let mut file = u32::try_from(raw.len()).unwrap_or(0).to_be_bytes().to_vec();
    file.extend(pack(&raw));
    Sounds { file, raw }
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "small test values"
)]
mod tests {
    use super::super::pack::unpack::unpack;
    use super::*;

    fn word(bytes: &[u8], at: usize) -> usize {
        usize::from(u16::from_be_bytes([bytes[at], bytes[at + 1]]))
    }

    fn long(bytes: &[u8], at: usize) -> usize {
        u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize
    }

    const FASTEST: f32 = (PAULA / SHORTEST) as f32;

    fn voicing(timbre: Timbre, chord: &[u8]) -> Voicing {
        Voicing { timbre, chord: chord.to_vec() }
    }

    #[test]
    fn chords_are_in_just_intonation() {
        assert_eq!(just(0), (1, 1));
        assert_eq!(just(4), (5, 4));
        assert_eq!(just(7), (3, 2));
        assert_eq!(just(12), (2, 1), "reduced");
        assert_eq!(just(15), (12, 5));
        assert_eq!(just(24), (4, 1));
    }

    #[test]
    fn a_loop_is_long_enough_for_the_lowest_note_and_short_enough_for_the_highest() {
        // 110 Hz with 2 periods: 5 000 samples a second need 91 samples, so 128.
        assert_eq!(lengths(2, 5, (110.0, 110.0), FASTEST), [128]);
        // Up to 1 760 Hz: 128 samples for 2 periods would need 112 640 a second; 32 need 28 160.
        assert_eq!(lengths(2, 5, (110.0, 1_760.0), FASTEST), [128, 64, 32]);
        // At most six variants, and never fewer than two samples per period.
        assert_eq!(lengths(4, 4, (1.0, 20_000.0), FASTEST), [32_768, 16_384, 8_192, 4_096, 2_048, 1_024]);
        assert_eq!(lengths(4, 4, (5_000.0, 20_000.0), FASTEST), [16]);
    }

    #[test]
    fn decimating_keeps_what_is_below_the_new_nyquist_frequency() {
        let tone = |hertz: f32| -> Vec<f32> {
            (0..4_800).map(|at| (core::f32::consts::TAU * hertz * at as f32 / 48_000.0).sin()).collect()
        };
        let low = decimate(&tone(100.0), 4);
        let high = decimate(&tone(10_000.0), 4);
        assert_eq!(low.len(), 1_200);
        let peak = |samples: &[f32]| samples.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        let (low, high) = (peak(&low), peak(&high));
        assert!((low - 1.0).abs() < 0.02, "{low}");
        assert!(high < 0.02, "{high}");
    }

    #[test]
    fn instruments_carry_the_motion_of_their_timbres() {
        let pad = instrument(&voicing(Timbre::Pad, &[0, 7, 15]), (82.0, 165.0));
        assert!(pad.vibrato.0 > 0 && pad.vibrato.1 > 0);
        assert_eq!(pad.bends, [4_096; BENDS + 1], "a vibrato, no glide");
        assert!(!pad.beating);
        let glass = instrument(&voicing(Timbre::Glass, &[0]), (2_000.0, 2_000.0));
        assert!(glass.beating && glass.tremolo.0 > 0 && glass.tremolo.1 > 0);
        let cricket = instrument(&voicing(Timbre::Cricket, &[0]), (4_000.0, 4_500.0));
        assert!(!cricket.beating);
        // A trill of 28 a second: more than half a cycle per field.
        assert!(cricket.tremolo.1 > 32_768, "{:?}", cricket.tremolo);
        let thump = instrument(&voicing(Timbre::Thump, &[0]), (60.0, 60.0));
        assert!(thump.bends[0] > thump.bends[3] && thump.bends[3] > thump.bends[BENDS]);
        let wind = instrument(&voicing(Timbre::Wind, &[0]), (WIND_FREQUENCY, WIND_FREQUENCY));
        assert_eq!(wind.cycles, WIND_CYCLES);
        assert_eq!(wind.variants.len(), 1);
        assert_eq!(wind.variants[0].len(), 1_500);
        let cicada = instrument(&voicing(Timbre::Cicada, &[0]), (CICADA_PULSES, CICADA_PULSES));
        assert_eq!(cicada.variants[0].len(), 600);
        for instrument in [pad, glass, cricket, thump, wind, cicada] {
            let loudest = instrument.variants[0].iter().map(|sample| sample.unsigned_abs()).max();
            assert!(loudest.is_some_and(|loudest| loudest > 100), "full scale: {loudest:?}");
        }
    }

    #[test]
    fn notes_struck_together_become_one_chord() {
        let tone = |frequency| Tone {
            timbre: Timbre::Celesta,
            frequency,
            volume: 0.1,
            attack: 0.003,
            hold: 0.0,
            decay: 0.5,
            delay: 0.0,
        };
        let groups = group(&[tone(660.0), tone(440.0), Tone { delay: 0.1, ..tone(550.0) }]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].0, voicing(Timbre::Celesta, &[0, 7]));
        assert!((groups[0].1.frequency - 440.0).abs() < 1e-3);
        assert_eq!(groups[1].0, voicing(Timbre::Celesta, &[0]));
    }

    #[test]
    fn the_file_holds_the_music_the_cues_and_the_ambience_of_every_season() {
        let sounds = sounds();
        let raw = &sounds.raw;
        assert_eq!(long(&sounds.file, 0), raw.len());
        let mut unpacked = vec![0; raw.len()];
        assert_eq!(unpack(&sounds.file[4..], &mut unpacked), Some(raw.len()));
        assert_eq!(&unpacked, raw);
        assert_eq!(&raw[..6], b"HHAU\0\x03");
        let instruments = word(raw, 6);
        let (samples, bytes) = (long(raw, 8), long(raw, 12));
        assert_eq!(samples + bytes, raw.len());
        for index in 0..instruments {
            let at = 16 + INSTRUMENT * index;
            let (offset, length, variants) = (long(raw, at), word(raw, at + 4), usize::from(raw[at + 6]));
            assert!(variants >= 1 && length >= 8);
            let total: usize = (0..variants).map(|variant| length >> variant).sum();
            assert!(offset + total <= bytes, "instrument {index}");
            assert!(word(raw, at + 32) >= SHORTEST as usize);
        }
        let tones = |at: usize| (0..word(raw, at)).map(move |index| at + 2 + TONE * index);
        let musics = SEASONS.map(export::music).into_iter().chain([export::theme()]);
        for (index, music) in musics.enumerate() {
            let season = SEASONS.get(index);
            let record = 16 + INSTRUMENT * instruments + SEASON * index;
            assert_eq!(word(raw, record), (music.tempo * 100.0).round() as usize);
            assert_eq!(
                raw[record + 30..record + 34],
                music.chords.map(|chord| u8::try_from(chord[0]).unwrap())
            );
            // Every chord has the shape of the first: one instrument plays them all.
            assert!(music.chords.iter().all(|chord| chord.map(|note| note - chord[0])
                == [0, music.chords[0][1] - music.chords[0][0], music.chords[0][2] - music.chords[0][0]]));
            for tone in [record + 36, record + 52] {
                assert!(usize::from(raw[tone]) < instruments);
            }
            for cue in 0..CUES {
                let program = long(raw, record + 68 + 4 * cue);
                assert_eq!(
                    word(raw, program) > 0,
                    season.is_some() || cue < export::THEME_BELLS,
                    "{season:?} {cue}"
                );
                assert!(tones(program).all(|tone| usize::from(raw[tone]) < instruments));
            }
            let (tape, length) = (long(raw, record + SEASON - 8), long(raw, record + SEASON - 4));
            let mut at = tape;
            let mut bursts = 0;
            while at < tape + length {
                at += 2;
                assert!(tones(at).all(|tone| usize::from(raw[tone]) < instruments));
                at += 2 + TONE * word(raw, at);
                bursts += 1;
            }
            assert_eq!(at, tape + length);
            assert!(bursts >= 5, "{season:?}: {bursts}");
        }
    }
}
