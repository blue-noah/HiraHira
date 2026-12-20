//! What another machine needs to play HiraHira's sounds with its own instruments, as the Amiga 1200
//! does with Paula's samples (ADR 0031): each season's music, the notes each cue plays, the
//! ambience as it falls, and the voices one at a time. It all comes from the synthesiser itself, so
//! the other machine plays the same notes, in the same keys and with the same envelopes; only the
//! instruments are its own.

use hirahira_garden::Sound;

use crate::ambience::Nature;
use crate::cue::Cue;
use crate::music::Music as Composer;
use crate::season::SeasonSound;
use crate::synth::Synth;
use crate::voice::{Envelope, Note, Timbre, Voice};

/// How many scale degrees [`Music::degrees`] holds: the melody climbs to the 13th, the cues to the
/// 17th and the eighth link of a chain to the 21st.
pub const DEGREES: usize = 24;

/// A note to play, without its place between the speakers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    /// The timbre.
    pub timbre: Timbre,
    /// The frequency, in hertz. The wind has none: 0.
    pub frequency: f32,
    /// The volume at the peak of the envelope, before the synthesiser's master volume.
    pub volume: f32,
    /// The seconds to the peak.
    pub attack: f32,
    /// The seconds at the peak.
    pub hold: f32,
    /// The seconds in which it then drops to about a third.
    pub decay: f32,
    /// The seconds to wait before it starts.
    pub delay: f32,
}

impl From<Note> for Tone {
    fn from(note: Note) -> Self {
        let Envelope { attack, hold, decay } = note.envelope;
        Self {
            timbre: note.timbre,
            frequency: note.frequency,
            volume: note.volume,
            attack,
            hold,
            decay,
            delay: note.delay,
        }
    }
}

/// A season's music, as the composer plays it ([`crate::music`]): on every beat a chord, if the
/// beat begins one, and with chance [`Music::chance`] a step of the melody's walk through the
/// degrees, between [`Music::range`].
#[derive(Clone, Debug, PartialEq)]
pub struct Music {
    /// The MIDI note of each scale degree, from the tonic.
    pub degrees: [i32; DEGREES],
    /// The three MIDI notes of each chord of the progression, in order.
    pub chords: [[i32; 3]; 4],
    /// Beats per minute.
    pub tempo: f32,
    /// The beats of a chord.
    pub beats_per_chord: u32,
    /// A note of the chords, at the frequency of the first chord's lowest note.
    pub pad: Tone,
    /// A note of the melody, without a frequency.
    pub melody: Tone,
    /// The chance out of 256 that a beat has a melody note.
    pub chance: u32,
    /// The lowest and highest degree of the melody.
    pub range: (i32, i32),
}

/// The music of season `season`.
#[must_use]
pub fn music(season: Sound) -> Music {
    let sound = SeasonSound::of(season);
    let mut degrees = [0; DEGREES];
    for (degree, note) in (0..).zip(&mut degrees) {
        *note = sound.key.degree(degree);
    }
    let pad = Composer::new(season, 1).advance(0.0)[0].map_or(Tone::from(note(Timbre::Pad)), Tone::from);
    let seconds_per_beat = 60.0 / sound.tempo;
    let melody = sound.melody;
    let Envelope { attack, hold, decay } = melody.envelope;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a few beats")]
    let beats_per_chord = ((pad.attack + pad.hold) / seconds_per_beat).round() as u32;
    Music {
        degrees,
        chords: [0, 1, 2, 3].map(|bar| sound.key.chord(bar)),
        tempo: sound.tempo,
        beats_per_chord,
        pad,
        melody: Tone {
            timbre: melody.timbre,
            frequency: 0.0,
            volume: melody.volume,
            attack,
            hold,
            decay,
            delay: 0.0,
        },
        chance: sound.melody_chance,
        range: sound.melody_range,
    }
}

/// The bells of the loader's theme: one at every tenth of the work.
pub const THEME_BELLS: usize = 10;

/// The degrees of D major's pentatonic scale, from D4, in semitones.
const PENTATONIC: [i32; 5] = [0, 2, 4, 7, 9];

/// The loader's theme, which only the Amiga plays, while the game reads its first season (ADR
/// 0036): slow, in D major's pentatonic, a pad of suspended chords, A, B, A and E, each phrase
/// ending on E–A–B, which belongs to every season's key, so the season's music can take over from
/// any of them; and a breathed bamboo flute wandering above it.
#[must_use]
pub fn theme() -> Music {
    let mut degrees = [0; DEGREES];
    for (degree, note) in (0_i32..).zip(&mut degrees) {
        *note =
            62 + 12 * degree.div_euclid(5) + PENTATONIC[usize::try_from(degree.rem_euclid(5)).unwrap_or(0)];
    }
    let pad = music(Sound::Spring).pad;
    Music {
        degrees,
        chords: [[57, 62, 64], [59, 64, 66], [57, 62, 64], [52, 57, 59]],
        tempo: 66.0,
        beats_per_chord: 4,
        pad: Tone { frequency: frequency(57), volume: pad.volume * 0.9, ..pad },
        melody: Tone {
            timbre: Timbre::Breath,
            frequency: 0.0,
            volume: 0.05,
            attack: 0.5,
            hold: 0.9,
            decay: 0.8,
            delay: 0.0,
        },
        chance: 96,
        range: (3, 9),
    }
}

/// The bell of the theme's tenth `tenth`, from 0: a fūrin, rising on the scale from D5 as the work
/// goes on.
#[must_use]
pub fn theme_bell(tenth: usize) -> Vec<Tone> {
    let degree = theme().degrees[5 + tenth.min(THEME_BELLS - 1)];
    vec![Tone {
        timbre: Timbre::Glass,
        frequency: frequency(degree),
        volume: 0.1,
        attack: 0.0,
        hold: 0.0,
        decay: 1.6,
        delay: 0.0,
    }]
}

/// The wind under the theme, for `seconds` seconds looking every `step` seconds, as
/// [`ambience`]: a gust every five to nine seconds.
#[must_use]
pub fn theme_wind(seconds: f32, step: f32) -> Vec<(u32, Vec<Tone>)> {
    let gust = Tone {
        timbre: Timbre::Wind,
        frequency: 0.0,
        volume: 0.08,
        attack: 2.0,
        hold: 1.5,
        decay: 1.5,
        delay: 0.0,
    };
    let mut random = 2026_u32;
    let mut time = 0.5;
    let mut heard = Vec::new();
    while time < seconds {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a few thousand looks")]
        heard.push(((time / step).round() as u32, vec![gust]));
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        #[allow(clippy::cast_precision_loss, reason = "a share")]
        let share = (random % 1000) as f32 / 1000.0;
        time += 5.0 + 4.0 * share;
    }
    heard
}

/// The frequency of MIDI note `note`.
fn frequency(note: i32) -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "audible notes are small")]
    let semitones = (note - 69) as f32;
    440.0 * (semitones / 12.0).exp2()
}

/// A beat of the composer: the chord's three MIDI notes if the beat begins one, and the melody's
/// MIDI note if the beat has one.
pub type Beat = (Option<[i32; 3]>, Option<i32>);

/// The first `count` beats the composer plays in season `season` from seed `seed`: another
/// machine's composer must play the same ones.
#[must_use]
pub fn beats(season: Sound, seed: u32, count: usize) -> Vec<Beat> {
    let mut composer = Composer::new(season, seed);
    let beat = 60.0 / SeasonSound::of(season).tempo;
    (0..count)
        .map(|_| {
            let [first, second, third, melody] = composer.advance(beat);
            let chord = first
                .zip(second)
                .zip(third)
                .map(|((first, second), third)| [first, second, third].map(|note| midi(note.frequency)));
            (chord, melody.map(|note| midi(note.frequency)))
        })
        .collect()
}

/// The MIDI note nearest to `frequency` hertz.
#[must_use]
pub fn midi(frequency: f32) -> i32 {
    #[allow(clippy::cast_possible_truncation, reason = "audible notes are small")]
    let note = (69.0 + 12.0 * (frequency / 440.0).log2()).round() as i32;
    note
}

/// The tones that cue `cue` plays in season `season`, as a synthesiser in that season with seed
/// `seed` plays them: the sleigh bells pick their pitches at random.
#[must_use]
pub fn cue(season: Sound, cue: Cue, seed: u32) -> Vec<Tone> {
    let mut synth = Synth::new(8_000, seed, season);
    synth.cue(cue);
    synth.notes().map(Tone::from).collect()
}

/// The ambience of season `season` from seed `seed`, as the synthesiser would play it for `seconds`
/// seconds, looking every `step` seconds: for each look in which something starts, its index and
/// the tones, each with its delay from that look.
#[must_use]
pub fn ambience(season: Sound, seed: u32, seconds: f32, step: f32) -> Vec<(u32, Vec<Tone>)> {
    let mut nature = Nature::new(SeasonSound::of(season).ambience, seed);
    let mut heard = Vec::new();
    let mut look = 0_u32;
    let mut time = 0.0;
    while time < seconds {
        let tones: Vec<Tone> = nature.advance(step).into_iter().flatten().map(Tone::from).collect();
        if !tones.is_empty() {
            heard.push((look, tones));
        }
        look += 1;
        time += step;
    }
    heard
}

/// `seconds` seconds of one voice of timbre `timbre`, held at `frequency` hertz with volume 1 and
/// without an envelope, mono at `rate` samples per second, from noise seed `seed`.
#[must_use]
pub fn hold(timbre: Timbre, frequency: f32, seconds: f32, rate: u32, seed: u32) -> Vec<f32> {
    let held =
        Note { envelope: Envelope { attack: 0.0, hold: f32::MAX, decay: 1.0 }, frequency, ..note(timbre) };
    let mut voice = Voice::new(held, seed);
    let rate = f32::from(u16::try_from(rate.min(65_535)).unwrap_or(u16::MAX));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a few seconds")]
    let count = (seconds * rate).round() as usize;
    // Centred, both sides carry the same half of the power.
    (0..count).map(|_| voice.next(1.0 / rate).0 * core::f32::consts::SQRT_2).collect()
}

/// A note of timbre `timbre` in the middle, full, at 440 Hz.
const fn note(timbre: Timbre) -> Note {
    Note { timbre, frequency: 440.0, volume: 1.0, pan: 0.0, envelope: Envelope::struck(1.0), delay: 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theme_is_pentatonic_and_ends_each_phrase_suspended() {
        let theme = theme();
        assert_eq!(&theme.degrees[..7], &[62, 64, 66, 69, 71, 74, 76]);
        let scale = |note: i32| PENTATONIC.contains(&(note - 62).rem_euclid(12));
        assert!(theme.chords.iter().flatten().all(|note| scale(*note)));
        assert_eq!(theme.chords[3], [52, 57, 59]);
        assert_eq!(midi(theme.pad.frequency), 57);
        assert_eq!((theme.melody.timbre, theme.pad.timbre), (Timbre::Breath, Timbre::Pad));
        let bells: Vec<i32> = (0..=THEME_BELLS).map(|tenth| midi(theme_bell(tenth)[0].frequency)).collect();
        assert!(bells.windows(2).take(THEME_BELLS - 1).all(|pair| pair[0] < pair[1]));
        assert_eq!(bells[THEME_BELLS], bells[THEME_BELLS - 1]);
        let wind = theme_wind(60.0, 0.02);
        assert!(wind.len() > 6 && wind.len() < 13);
        assert!(wind.windows(2).all(|pair| (250..=450).contains(&(pair[1].0 - pair[0].0))));
        assert_eq!(wind[0].1[0].timbre, Timbre::Wind);
    }
    use crate::season::tests::SEASONS;

    #[test]
    fn winter_is_minor_in_e_and_its_chords_follow_the_progression() {
        let winter = music(Sound::Winter);
        assert_eq!(&winter.degrees[..6], &[64, 67, 69, 71, 74, 76]);
        assert_eq!(winter.chords, [[52, 59, 67], [57, 64, 72], [60, 67, 75], [59, 66, 74]]);
        assert!((winter.tempo - 63.0).abs() < f32::EPSILON);
        assert_eq!(winter.beats_per_chord, 8);
        assert_eq!(winter.pad.timbre, Timbre::Pad);
        assert_eq!(midi(winter.pad.frequency), 52);
        assert!((winter.pad.attack - 1.8).abs() < 1e-6 && (winter.pad.decay - 1.2).abs() < 1e-6);
        assert_eq!(winter.melody.timbre, Timbre::Celesta);
        assert_eq!((winter.chance, winter.range), (140, (5, 13)));
    }

    #[test]
    fn the_beats_are_the_composers() {
        for season in SEASONS {
            let beats = beats(season, 7, 64);
            let chords: Vec<usize> =
                (0..).zip(&beats).filter(|(_, beat)| beat.0.is_some()).map(|(at, _)| at).collect();
            assert_eq!(chords, [0, 8, 16, 24, 32, 40, 48, 56], "{season:?}");
            assert_eq!(beats[8].0, Some(music(season).chords[1]));
            let melody = beats.iter().filter_map(|beat| beat.1).count();
            assert!((10..60).contains(&melody), "{season:?}: {melody}");
        }
    }

    #[test]
    fn a_cue_plays_the_synthesisers_notes() {
        let land = cue(Sound::Autumn, Cue::Land, 3);
        assert_eq!(land.len(), 1);
        assert_eq!(land[0].timbre, Timbre::Wood);
        assert!((land[0].frequency - 160.0).abs() < 1e-3);
        let season = cue(Sound::Spring, Cue::Season(Sound::Winter), 3);
        assert_eq!(season.iter().filter(|tone| tone.timbre == Timbre::Celesta).count(), 3);
        assert_eq!(season.iter().filter(|tone| tone.timbre == Timbre::Jingle).count(), 6);
        assert!(season.iter().any(|tone| tone.delay > 0.0));
    }

    #[test]
    fn the_ambience_falls_now_and_then() {
        let crickets = ambience(Sound::Autumn, 5, 60.0, 0.02);
        assert!(crickets.len() > 5);
        assert!(crickets.windows(2).all(|pair| pair[1].0 > pair[0].0 + 100));
        assert!(crickets.iter().flat_map(|(_, tones)| tones).all(|tone| tone.timbre == Timbre::Cricket));
    }

    #[test]
    fn a_held_voice_keeps_its_tone() {
        let tone = hold(Timbre::Pluck, 500.0, 0.1, 8_000, 1);
        assert_eq!(tone.len(), 800);
        let peak = tone.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        assert!(peak > 0.5 && peak <= 1.0, "{peak}");
        assert!((tone[16] - tone[32]).abs() < 1e-3, "500 Hz at 8 kHz repeats every 16 samples");
        assert_eq!(hold(Timbre::Wind, 0.0, 0.01, 100_000, 1).len(), 655, "at most 65 535 a second");
    }

    #[test]
    fn timbres_tell_their_partials_bend_and_swell() {
        assert_eq!(Timbre::Wood.partials().len(), 3);
        assert!(Timbre::Cicada.partials().is_empty());
        assert!((Timbre::Thump.bend(0.0) - 2.5).abs() < 1e-6);
        assert!((Timbre::Chirp.bend(1.0) - 1.5).abs() < 1e-6);
        assert!((Timbre::Bell.bend(0.3) - 1.0).abs() < f32::EPSILON);
        assert!(Timbre::Cricket.swell(0.75 / 28.0) < 1e-3);
        assert!((Timbre::Pluck.swell(0.1) - 1.0).abs() < f32::EPSILON);
        assert_eq!(midi(440.0), 69);
    }
}
