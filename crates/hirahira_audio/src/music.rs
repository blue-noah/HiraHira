//! The music: a bed of slow chords and a melody that wanders in the season's scale, with
//! the season's tempo and timbre. It is generative, always different but always calm.

use hirahira_garden::Sound;

use crate::notes::frequency;
use crate::season::SeasonSound;
use crate::voice::{Envelope, Note, Timbre};

/// Beats per chord.
const BEATS_PER_CHORD: u32 = 8;
const PAD_VOLUME: f32 = 0.07;

/// The composer: on each beat it decides which notes to play.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Music {
    sound: SeasonSound,
    beat: u32,
    until_beat: f32,
    degree: i32,
    random: u32,
}

impl Music {
    pub(crate) fn new(season: Sound, seed: u32) -> Self {
        let sound = SeasonSound::of(season);
        Self { sound, beat: 0, until_beat: 0.0, degree: middle(sound), random: seed | 1 }
    }

    /// Changes season: the next chord is already in the new key, with the new tempo.
    pub(crate) fn set_season(&mut self, season: Sound) {
        self.sound = SeasonSound::of(season);
        self.degree = middle(self.sound);
        self.beat = 0;
        self.until_beat = 0.0;
    }

    /// The first beat comes only after `seconds` seconds: the music starts then, with a chord.
    pub(crate) const fn wait(&mut self, seconds: f32) {
        self.until_beat = seconds;
    }

    /// The sound of the current season.
    pub(crate) const fn sound(&self) -> SeasonSound {
        self.sound
    }

    /// Advances by `step` seconds: the notes to start, at most one chord and one melody note.
    pub(crate) fn advance(&mut self, step: f32) -> [Option<Note>; 4] {
        let mut notes = [None; 4];
        self.until_beat -= step;
        if self.until_beat > 0.0 {
            return notes;
        }
        self.until_beat += 60.0 / self.sound.tempo;
        if self.beat.is_multiple_of(BEATS_PER_CHORD) {
            let [first, second, third] = self.chord();
            notes[..3].copy_from_slice(&[Some(first), Some(second), Some(third)]);
        }
        if self.next() % 256 < self.sound.melody_chance {
            notes[3] = Some(self.melody());
        }
        self.beat = self.beat.wrapping_add(1);
        notes
    }

    fn chord(&self) -> [Note; 3] {
        let bar = usize::try_from(self.beat / BEATS_PER_CHORD).unwrap_or(0);
        let length = 60.0 / self.sound.tempo * f32::from(u16::try_from(BEATS_PER_CHORD).unwrap_or(1));
        let mut pans = [-0.4, 0.4, 0.0].into_iter();
        self.sound.key.chord(bar).map(|note| Note {
            timbre: Timbre::Pad,
            frequency: frequency(note),
            volume: PAD_VOLUME,
            pan: pans.next().unwrap_or(0.0),
            envelope: Envelope { attack: 1.8, hold: length - 1.8, decay: 1.2 },
            delay: 0.0,
        })
    }

    /// A step of a random walk through the scale degrees, without large leaps.
    fn melody(&mut self) -> Note {
        let step = i32::try_from(self.next() % 5).unwrap_or(2) - 2;
        let (low, high) = self.sound.melody_range;
        self.degree = (self.degree + step).clamp(low, high);
        let pan = f32::from(u8::try_from(self.next() % 9).unwrap_or(4)) / 4.0 - 1.0;
        let melody = self.sound.melody;
        Note {
            timbre: melody.timbre,
            frequency: frequency(self.sound.key.degree(self.degree)),
            volume: melody.volume,
            pan: pan * 0.5,
            envelope: melody.envelope,
            delay: 0.0,
        }
    }

    fn next(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }
}

/// The degree halfway through the melody's range: it starts wandering from there.
const fn middle(sound: SeasonSound) -> i32 {
    let (low, high) = sound.melody_range;
    i32::midpoint(low, high)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::Key;

    /// The notes played in `seconds` seconds.
    fn listen(music: &mut Music, seconds: f32) -> Vec<Note> {
        let mut heard = Vec::new();
        let step = 0.01;
        let mut time = 0.0;
        while time < seconds {
            heard.extend(music.advance(step).into_iter().flatten());
            time += step;
        }
        heard
    }

    #[test]
    fn the_first_beat_lays_a_chord() {
        let mut music = Music::new(Sound::Spring, 3);
        let heard = listen(&mut music, 0.005);
        let pads: Vec<_> = heard.iter().filter(|note| note.timbre == Timbre::Pad).collect();
        assert_eq!(pads.len(), 3);
        assert!((pads[0].frequency - frequency(50)).abs() < 1e-3);
        assert!(pads.iter().all(|pad| pad.envelope.attack > 1.0));
    }

    #[test]
    fn chords_change_every_few_beats_and_a_melody_wanders_between() {
        let mut music = Music::new(Sound::Summer, 9);
        let heard = listen(&mut music, 60.0);
        let chords = heard.iter().filter(|note| note.timbre == Timbre::Pad).count() / 3;
        assert_eq!(chords, 9, "66 beats in a minute, one chord every 8");
        let melody: Vec<_> = heard.iter().filter(|note| note.timbre != Timbre::Pad).collect();
        let count = melody.len();
        assert!((20..=45).contains(&count), "{count}");
        assert!(melody.iter().all(|note| note.timbre == Timbre::Flute));
        let key = Key::of(Sound::Summer);
        let lowest = frequency(key.degree(3)) - 1e-3;
        let highest = frequency(key.degree(10)) + 1e-3;
        assert!(melody.iter().all(|note| (lowest..=highest).contains(&note.frequency)));
        assert!(melody.iter().all(|note| note.pan.abs() <= 0.5));
        let distinct =
            melody.windows(2).filter(|pair| (pair[0].frequency - pair[1].frequency).abs() > 1e-3).count();
        assert!(distinct > melody.len() / 3);
    }

    #[test]
    fn a_new_season_changes_key_at_once() {
        let mut music = Music::new(Sound::Spring, 5);
        listen(&mut music, 3.0);
        music.set_season(Sound::Autumn);
        assert_eq!(music.sound().key, Key::of(Sound::Autumn));
        let heard = listen(&mut music, 0.005);
        let pad = heard.iter().find(|note| note.timbre == Timbre::Pad).unwrap();
        assert!((pad.frequency - frequency(Key::of(Sound::Autumn).chord(0)[0])).abs() < 1e-3);
    }

    #[test]
    fn every_season_keeps_its_own_tempo_and_melody() {
        for season in crate::season::tests::SEASONS {
            let sound = SeasonSound::of(season);
            let mut music = Music::new(season, 4);
            let heard = listen(&mut music, 120.0);
            let chords = heard.iter().filter(|note| note.timbre == Timbre::Pad).count() / 3;
            let expected = (sound.tempo * 2.0 / 8.0).ceil();
            assert!(
                (f32::from(u8::try_from(chords).unwrap()) - expected).abs() <= 1.0,
                "{season:?}: {chords}"
            );
            assert!(
                heard
                    .iter()
                    .filter(|note| note.timbre != Timbre::Pad)
                    .all(|note| note.timbre == sound.melody.timbre)
            );
            assert_eq!(music.sound(), sound);
        }
        let mut music = Music::new(Sound::Spring, 4);
        music.set_season(Sound::Winter);
        assert_eq!(music.sound(), SeasonSound::of(Sound::Winter));
    }

    #[test]
    fn the_same_seed_composes_the_same_music() {
        let first = listen(&mut Music::new(Sound::Winter, 11), 20.0);
        let second = listen(&mut Music::new(Sound::Winter, 11), 20.0);
        assert_eq!(first, second);
        assert_ne!(first, listen(&mut Music::new(Sound::Winter, 12), 20.0));
    }
}
