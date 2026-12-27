//! The sounds of the MSX (plan `docs/plans/msx-port.md`, section 10): the desktop's own music and
//! effects ([`hirahira_audio::export`]) as notes for the OPLL and the PSG, in the data banks.
//!
//! The music is composed here, [`BEATS`] beats a season, by the desktop's composer; the ROM only
//! reads it. Each season has [`SEASON`] bytes: its tune, [`TUNE`] bytes filled up to
//! [`TAPE`], then a byte per beat, the degree of the melody's note or [`REST`]. A chord of the
//! progression starts every eighth beat, so the tape holds whole progressions and starts again.
//!
//! After the seasons there is the loader's theme (ADR 0036), as if it were a fifth: its first cues are
//! its bells, and its ambience is the wind.
//!
//! The **tune**, little-endian:
//!
//! | Byte | Content |
//! | --- | --- |
//! | 0 | u16: a beat, in 1/256 of a tick; there are 60 ticks a second |
//! | 2 | the OPLL's instrument (high four bits) and volume of the melody, then of the chords |
//! | 4 | the ticks the OPLL holds a note of the melody |
//! | 5 | the PSG's envelope of the melody, then of the chords |
//! | 11 | the four chords, three [`pitch`]es each |
//! | 59 | the [`pitch`] of the melody's first [`DEGREES`] degrees |
//! | 115 | [`CUES`] + 1 u8: the first note of each cue, and the end |
//! | 136 | u8 the least wait between two phrases of the ambience, and u8 what is added to it at most, in [`LOOK`] ticks |
//! | 138 | the [`NOTES`] notes of the cues at most, [`NOTE`] bytes each |
//!
//! A **pitch**: u16 for the OPLL, F-number and block, then u16 the PSG's period. An **envelope**:
//! the PSG's volume, the ticks before it goes down, and those of each step down, 3 dB. A **note**
//! of a cue: u8 the ticks from the note before; u16 its period; i16 what is added to the period at
//! first, halved at every tick, for the timbres whose pitch glides; then the volume, with [`HISS`] for
//! a note with noise and [`MUTE`] for one without its tone, and the ticks of a step down. The noise's
//! period is the low five bits of the note's.

use std::fmt::Write as _;

use hirahira_audio::export::{self, Music, THEME_BELLS, Tone};
use hirahira_audio::{Cue, Timbre};
use hirahira_garden::Sound;

/// The seasons in the order of the data.
pub const SEASONS: [Sound; 4] = [Sound::Spring, Sound::Summer, Sound::Autumn, Sound::Winter];
/// The bytes of a season.
pub const SEASON: usize = TAPE + BEATS;
/// The bytes of a tune.
pub const TUNE: usize = FIRST_NOTE + NOTES * NOTE;
/// Where the notes of the cues are in a tune.
pub const FIRST_NOTE: usize = 115 + CUES + 1 + 2;
/// Where the beats are in a season.
pub const TAPE: usize = 1088;
/// The beats of a season's tape: seven minutes of spring.
pub const BEATS: usize = 512;
/// A beat without a note of the melody.
pub const REST: u8 = 0xFF;
/// The degrees of the scale that the melodies reach.
pub const DEGREES: usize = 14;
/// The cues: the pair turns, it lands, frost falls, the season begins, the eight links of a chain, the
/// pair shifts, the gust ends the season, a rare blossom is born, it is gathered; then the [`PHRASES`] of
/// the ambience.
pub const CUES: usize = 16 + PHRASES;
/// The phrases of a season's ambience: the first that the desktop's would play.
pub const PHRASES: usize = 4;
/// The ticks between two looks at the ambience.
pub const LOOK: u8 = 16;
/// The bytes of a cue's note, and the notes of all the cues at most: winter's.
pub const NOTE: usize = 7;
pub const NOTES: usize = 132;
/// In a note's volume: it has the PSG's noise; it has not its tone.
pub const HISS: u8 = 0x40;
pub const MUTE: u8 = 0x80;
/// The melody of the loader's theme, half a beat each, for its four chords: every phrase ends on E, A or B,
/// where any season's music can take over.
const THEME: [u8; 32] = {
    const R: u8 = REST;
    [
        3, R, 4, R, 6, R, R, R, // A D E
        7, R, 6, R, 4, R, R, R, // B E F♯
        3, R, 5, R, 6, R, R, 8, // A D E
        6, R, 3, R, 4, R, R, R, // E A B
    ]
};
/// The seed of the composer.
const SEED: u32 = 2026;
/// The ticks in a second.
const TICKS: f32 = 60.0;
/// The PSG's clock on every MSX, 3.58 MHz halved, over the 16 of its divider.
const PSG: f32 = 3_579_545.0 / 32.0;
/// The samples a second of the OPLL, which its F-numbers count.
const OPLL: f32 = 3_579_545.0 / 72.0;
/// The PSG's volume of the loudest sound, the landing of spring, whose volume is a quarter.
const LOUDEST: f32 = 12.0;
/// The ticks between the notes of the season's chord: struck one after the other, so that a single
/// channel can play them.
const STRUM: f32 = 7.0;

/// A small number that is not negative, rounded.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the cast saturates")]
fn whole(value: f32) -> u16 {
    value.round() as u16
}

/// As [`whole`], in a byte.
fn byte(value: f32) -> u8 {
    u8::try_from(whole(value)).unwrap_or(u8::MAX)
}

/// The frequency of MIDI note `note`, in hertz.
#[must_use]
pub fn frequency(note: i32) -> f32 {
    440.0 * (f32::from(i16::try_from(note - 69).unwrap_or(0)) / 12.0).exp2()
}

/// The PSG's period of `frequency`.
#[must_use]
pub fn period(frequency: f32) -> u16 {
    whole(PSG / frequency).clamp(1, 0xFFF)
}

/// The OPLL's block, from bit 9, and F-number of `frequency`: the lowest block, for the finest
/// pitch.
#[must_use]
pub fn f_number(frequency: f32) -> u16 {
    let mut number = frequency / OPLL * f32::from(1_u16 << 10) * 512.0;
    let mut block = 0;
    while number >= 511.5 && block < 7 {
        number /= 2.0;
        block += 1;
    }
    block << 9 | whole(number).min(511)
}

/// A pitch: the OPLL's, then the PSG's.
fn pitch(note: i32) -> [u8; 4] {
    let [low, high] = f_number(frequency(note)).to_le_bytes();
    let [fine, coarse] = period(frequency(note)).to_le_bytes();
    [low, high, fine, coarse]
}

/// The PSG's volume for the synthesiser's: a step is 3 dB.
fn volume(volume: f32) -> u8 {
    byte((LOUDEST + 2.0 * (volume / 0.25).log2()).clamp(1.0, 15.0))
}

/// The ticks in which a sound that drops to 1/e in `decay` seconds loses 3 dB.
fn step(decay: f32) -> u8 {
    byte((decay * TICKS * core::f32::consts::LN_2 / 2.0).max(1.0))
}

/// The envelope of `tone` on the PSG.
fn envelope(tone: &Tone, hold: f32) -> [u8; 3] {
    [volume(tone.volume), byte(hold * TICKS), step(tone.decay)]
}

/// The OPLL's instrument for the melody, its volume (0 the loudest) and the ticks it holds a note.
/// Instrument 0 is ours, the chords'.
const fn instrument(melody: Timbre) -> (u8, u8, u8) {
    match melody {
        // Flute: it lasts as long as it is held.
        Timbre::Flute => (4, 5, 18),
        // The loader's bamboo flute: the same, but slow.
        Timbre::Breath => (4, 5, 50),
        // Vibraphone.
        Timbre::Celesta => (12, 3, 40),
        // Guitar, for the koto.
        _ => (2, 3, 40),
    }
}

/// The volume of the chords on the OPLL.
const PAD: u8 = 5;

/// The cues of season `season`, in the order of [`CUES`], but for the ambience's.
fn cues(season: Sound) -> [Cue; CUES - PHRASES] {
    core::array::from_fn(|at| match at {
        0 => Cue::Turn,
        1 => Cue::Land,
        2 => Cue::Frost,
        3 => Cue::Season(season),
        12 => Cue::Shift,
        13 => Cue::Gust,
        14 => Cue::RareBorn,
        15 => Cue::RareGathered,
        link => Cue::Bloom { chain: u8::try_from(link - 3).unwrap_or(1), cells: 4 },
    })
}

/// The wind of the gust on the PSG, whose only noise is far brighter than the desktop's: for each of its
/// notes the ticks from the cue, the volume, and the noise's period, the lowest at both ends.
const WIND: [(u8, u8, u16); 6] =
    [(0, 4, 31), (10, 6, 29), (22, 8, 26), (36, 9, 23), (58, 8, 26), (76, 6, 30)];
/// The ticks of a step down of the wind.
const WIND_STEP: u8 = 9;

/// The notes of cue `cue` in the order in which they play, with the ticks from the cue in the place of
/// those from the note before.
fn notes(season: Sound, cue: Cue) -> Vec<[u8; NOTE]> {
    let tones = export::cue(season, cue, SEED);
    let mut played: Vec<[u8; NOTE]> = Vec::new();
    // Winter's sleigh bells, metal with a hiss.
    for tone in tones.iter().filter(|tone| tone.timbre == Timbre::Jingle) {
        let mut bell = note(tone, byte(tone.delay * TICKS));
        bell[5] |= HISS;
        played.push(bell);
    }
    // The season's chord comes after them: they would share its channels.
    let bells = played.last().map_or(0.0, |bell| f32::from(bell[0]) + 2.0);
    let others = tones.iter().filter(|tone| tone.timbre != Timbre::Jingle);
    for (at, tone) in (0_u8..).zip(others) {
        if tone.timbre == Timbre::Wind {
            played.extend(WIND.map(|(at, volume, period)| {
                let [fine, coarse] = period.to_le_bytes();
                [at, fine, coarse, 0, 0, volume | HISS | MUTE, WIND_STEP]
            }));
        } else if matches!(cue, Cue::Season(_)) {
            played.push(note(tone, byte(bells + f32::from(at) * STRUM)));
        } else {
            played.push(note(tone, byte(tone.delay * TICKS)));
        }
    }
    played.sort_by_key(|note| note[0]);
    played
}

/// The shortest and the longest wait between two phrases of the ambience, in seconds, as the desktop's.
const fn waits(season: Sound) -> (f32, f32) {
    match season {
        Sound::Spring => (6.0, 14.0),
        Sound::Summer => (12.0, 24.0),
        Sound::Autumn => (3.0, 8.0),
        Sound::Winter => (14.0, 26.0),
    }
}

/// The phrases of the ambience, as [`notes`]. The PSG has no slow attack: what swells is struck again and
/// again, louder and then softer.
fn phrases(season: Sound) -> Vec<Vec<[u8; NOTE]>> {
    export::ambience(season, SEED, 600.0, 1.0 / TICKS)
        .into_iter()
        .take(PHRASES)
        .map(|(_, tones)| phrase(&tones))
        .collect()
}

fn phrase(tones: &[Tone]) -> Vec<[u8; NOTE]> {
    /// The ticks between two pulses of a cricket, and how many a trill has.
    const PULSE: u8 = 3;
    const PULSES: u8 = 6;
    /// The ticks between two breaths of a cicada, the volume of each, and the noise's period.
    const BREATH: u8 = 18;
    const CICADA: [u8; 15] = [1, 2, 2, 3, 3, 4, 4, 4, 4, 4, 4, 3, 3, 2, 1];
    const HIGH: u8 = 2;
    let mut played: Vec<[u8; NOTE]> = Vec::new();
    for tone in tones {
        let at = byte(tone.delay * TICKS);
        match tone.timbre {
            Timbre::Cricket => played.extend((0..PULSES).map(|pulse| {
                let mut note = note(tone, at + pulse * PULSE);
                note[6] = 1;
                note
            })),
            // One at a time: two would share the only noise.
            Timbre::Cicada if played.is_empty() => {
                played.extend(
                    (0_u8..)
                        .zip(CICADA)
                        .map(|(breath, volume)| [breath * BREATH, HIGH, 0, 0, 0, volume | HISS | MUTE, 5]),
                );
            }
            Timbre::Cicada => {}
            Timbre::Wind => played.extend(WIND.map(|(at, volume, period)| {
                let [fine, coarse] = period.to_le_bytes();
                // Three times as long as the gust, and far away.
                [at * 3, fine, coarse, 0, 0, volume.saturating_sub(4).max(1) | HISS | MUTE, 2 * WIND_STEP]
            })),
            _ => played.push(note(tone, at)),
        }
    }
    played
}

/// The bytes of a cue's note, `delay` ticks after the one before.
fn note(tone: &Tone, delay: u8) -> [u8; NOTE] {
    // The glides end long before a second.
    let last = period(tone.frequency * tone.timbre.bend(1.0));
    let first = period(tone.frequency * tone.timbre.bend(0.0));
    let [fine, coarse] = last.to_le_bytes();
    let [low, high] = first.wrapping_sub(last).to_le_bytes();
    [delay, fine, coarse, low, high, volume(tone.volume), step(tone.decay)]
}

/// The tune of season `season`.
#[must_use]
pub fn tune(season: Sound) -> Vec<u8> {
    let phrases = cues(season).map(|cue| notes(season, cue)).into_iter().chain(phrases(season)).collect();
    written(&export::music(season), phrases, waits(season))
}

/// The tune of the loader's theme: a chord lasts eight beats here and four there, so its beats are halved.
#[must_use]
pub fn theme() -> Vec<u8> {
    let theme = export::theme();
    let music = Music { tempo: theme.tempo * 2.0, ..theme };
    let mut phrases: Vec<_> = (0..THEME_BELLS)
        .map(|tenth| export::theme_bell(tenth).iter().map(|tone| note(tone, 0)).collect())
        .collect();
    phrases.resize(CUES - PHRASES, Vec::new());
    phrases.extend(export::theme_wind(60.0, 1.0).iter().take(PHRASES).map(|(_, tones)| phrase(tones)));
    written(&music, phrases, (5.0, 9.0))
}

/// The bytes of a tune: `music`, the notes of its cues, and the waits of its ambience in seconds.
fn written(music: &Music, phrases: Vec<Vec<[u8; NOTE]>>, (least, most): (f32, f32)) -> Vec<u8> {
    let Music { degrees, chords, tempo, pad, melody, .. } = *music;
    let (patch, loudness, held) = instrument(melody.timbre);
    let mut bytes = whole(TICKS * 60.0 * 256.0 / tempo).to_le_bytes().to_vec();
    bytes.extend([patch << 4 | loudness, PAD, held]);
    bytes.extend(envelope(&melody, melody.attack + melody.hold));
    // On the PSG the chords' notes are struck in turn, one a beat.
    bytes.extend(envelope(&pad, 0.0));
    bytes.extend(chords.into_iter().flatten().flat_map(pitch));
    bytes.extend(degrees.into_iter().take(DEGREES).flat_map(pitch));
    let mut starts = vec![0];
    let mut played = Vec::new();
    for phrase in phrases {
        let mut before = None;
        for mut note in phrase {
            // At least a tick between two notes.
            let at = before.map_or(note[0], |before: u8| note[0].max(before + 1));
            note[0] = at - before.unwrap_or(0);
            played.extend(note);
            before = Some(at);
        }
        starts.push(u8::try_from(played.len() / NOTE).unwrap_or(u8::MAX));
    }
    bytes.extend(starts);
    bytes.extend([least, most - least].map(|wait| byte(wait * TICKS / f32::from(LOOK))));
    bytes.extend(played);
    bytes
}

/// The tape of season `season`.
#[must_use]
pub fn tape(season: Sound) -> Vec<u8> {
    let degrees = export::music(season).degrees;
    export::beats(season, SEED, BEATS)
        .into_iter()
        .map(|(_, melody)| {
            let degree = melody.and_then(|note| degrees.iter().position(|&degree| degree == note));
            degree.and_then(|degree| u8::try_from(degree).ok()).unwrap_or(REST)
        })
        .collect()
}

/// The sounds of the four seasons and of the loader, up to a whole block of 256 bytes.
#[must_use]
pub fn sounds() -> Vec<u8> {
    let mut data = Vec::new();
    let theme = (theme(), THEME.repeat(BEATS / THEME.len()));
    for (tune, tape) in SEASONS.map(|season| (tune(season), tape(season))).into_iter().chain([theme]) {
        let start = data.len();
        data.extend(tune);
        data.resize(start + TAPE, 0xFF);
        data.extend(tape);
    }
    data.resize(data.len().next_multiple_of(256), 0xFF);
    data
}

/// The music as the desktop composes it, to compare a recording with: for each season its number
/// and tempo, then for each beat the frequencies of its chord, if it starts one, and of the
/// melody, 0 without a note.
#[must_use]
pub fn score() -> String {
    let mut text = String::new();
    for (at, season) in SEASONS.into_iter().enumerate() {
        let _ = writeln!(text, "season {at} {}", export::music(season).tempo);
        for (chord, melody) in export::beats(season, SEED, BEATS) {
            for note in chord.into_iter().flatten() {
                let _ = write!(text, "{:.2} ", frequency(note));
            }
            let _ = writeln!(text, "{:.2}", melody.map_or(0.0, frequency));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frequency the OPLL plays for F-number and block `value`.
    fn played(value: u16) -> f32 {
        f32::from(value & 511) * OPLL * f32::from(1_u16 << (value >> 9)) / 524_288.0
    }

    #[test]
    fn both_chips_play_in_tune() {
        for note in 45..100 {
            let wanted = frequency(note);
            assert!((played(f_number(wanted)) / wanted - 1.0).abs() < 0.002, "OPLL {note}");
            let psg = PSG / f32::from(period(wanted));
            assert!((psg / wanted - 1.0).abs() < 0.013, "PSG {note}");
        }
        assert_eq!(f_number(20_000.0), 7 << 9 | 511, "too high: the highest");
        assert_eq!(period(1.0), 0xFFF);
    }

    #[test]
    fn a_tune_has_its_tempo_chords_and_cues() {
        for season in SEASONS {
            let length = tune(season).len();
            assert!(length <= TUNE && length % NOTE == FIRST_NOTE % NOTE, "{season:?}: {length}");
        }
        let spring = tune(Sound::Spring);
        assert_eq!(u16::from_le_bytes([spring[0], spring[1]]), 50 * 256, "72 beats a minute");
        assert_eq!(spring[2..5], [0x23, PAD, 40]);
        assert_eq!(spring[11..15], pitch(50), "D");
        assert_eq!(spring[59..63], pitch(62));
        assert_eq!(spring[115..132], [0, 1, 2, 5, 8, 12, 16, 20, 24, 28, 32, 36, 40, 41, 47, 49, 53]);
        assert_eq!(tune(Sound::Summer)[2] >> 4, 4, "a flute");
        assert_eq!(tune(Sound::Winter)[2] >> 4, 12, "a vibraphone");
    }

    #[test]
    fn the_landing_glides_down_and_the_season_is_strummed() {
        let spring = tune(Sound::Spring);
        let landing = &spring[FIRST_NOTE + NOTE..][..NOTE];
        assert_eq!(landing[0], 0);
        assert_eq!(u16::from_le_bytes([landing[1], landing[2]]), period(90.0));
        assert!(i16::from_le_bytes([landing[3], landing[4]]) < -700, "it starts higher");
        assert_eq!(landing[5], 12);
        let season = &spring[FIRST_NOTE + 5 * NOTE..];
        assert_eq!([season[0], season[NOTE], season[2 * NOTE]], [0, 7, 7]);
    }

    #[test]
    fn the_gust_is_noise_and_winter_has_its_bells() {
        let gust = notes(Sound::Spring, Cue::Gust);
        assert_eq!(gust.len(), WIND.len());
        assert!(gust.iter().all(|note| note[5] & (HISS | MUTE) == HISS | MUTE));
        let bells = |cue| notes(Sound::Winter, cue).iter().filter(|note| note[5] >> 4 == HISS >> 4).count();
        assert_eq!((bells(Cue::Gust), bells(Cue::Season(Sound::Winter))), (6, 6));
        let winter = tune(Sound::Winter);
        assert_eq!(bells(Cue::Bloom { chain: 1, cells: 4 }), 6);
        let starts = &winter[115..=115 + CUES];
        for (&first, &end) in starts.iter().zip(&starts[1..]) {
            for note in first + 1..end {
                assert_ne!(winter[FIRST_NOTE + usize::from(note) * NOTE], 0, "a tick at least");
            }
        }
    }

    #[test]
    fn the_ambience_is_of_the_season() {
        for season in SEASONS {
            let phrases = phrases(season);
            assert_eq!(phrases.len(), PHRASES);
            let hiss = phrases.iter().flatten().filter(|note| note[5] & HISS != 0).count();
            assert_eq!(hiss > 0, matches!(season, Sound::Summer | Sound::Winter), "{season:?}");
            assert!(phrases.iter().flatten().all(|note| note[5] & 15 <= 7), "{season:?} is soft");
        }
        let two =
            export::ambience(Sound::Summer, SEED, 600.0, 0.1).into_iter().find(|(_, tones)| tones.len() == 2);
        assert_eq!(phrase(&two.unwrap().1).len(), 15, "a cicada at a time");
        assert_eq!(tune(Sound::Spring)[136..138], [23, 30]);
    }

    #[test]
    fn the_tape_is_the_composers_melody() {
        for season in SEASONS {
            let music = export::music(season);
            let tape = tape(season);
            assert_eq!(tape.len(), BEATS);
            for (&degree, (_, melody)) in tape.iter().zip(export::beats(season, SEED, BEATS)) {
                assert!(degree == REST || usize::from(degree) < DEGREES);
                assert_eq!(melody, (degree != REST).then(|| music.degrees[usize::from(degree)]));
            }
        }
        assert_eq!(sounds().len(), 8192, "five of 1600, and 192");
    }

    #[test]
    fn the_loader_has_its_theme_its_bells_and_the_wind() {
        let theme = theme();
        assert!(theme.len() <= TUNE);
        assert_eq!(u16::from_le_bytes([theme[0], theme[1]]), 6982, "132 half beats a minute");
        assert_eq!(theme[2] >> 4, 4, "a flute");
        assert_eq!(
            theme[115..=115 + CUES],
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 10, 10, 10, 10, 10, 10, 16, 22, 28, 34]
        );
        let period = |bell: usize| {
            let at = FIRST_NOTE + bell * NOTE;
            u16::from_le_bytes([theme[at + 1], theme[at + 2]])
        };
        assert!((1..THEME_BELLS).all(|bell| period(bell) < period(bell - 1)), "they rise");
        let sounds = sounds();
        assert_eq!(sounds[4 * SEASON..][..theme.len()], theme);
        assert_eq!(sounds[4 * SEASON + TAPE + 32..][..32], THEME, "it goes round");
        assert!(THEME.iter().all(|&degree| degree == REST || (3..=9).contains(&degree)));
    }

    #[test]
    fn the_score_has_every_beat() {
        let score = score();
        assert_eq!(score.lines().count(), 4 * (BEATS + 1));
        let mut lines = score.lines();
        assert_eq!(lines.next(), Some("season 0 72"));
        assert!(lines.next().unwrap().starts_with("146.83 220.00 369.99 "));
    }
}
