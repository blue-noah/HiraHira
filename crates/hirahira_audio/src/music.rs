//! La musica: un tappeto di accordi lenti e una melodia pizzicata che vaga nella scala della
//! stagione. È generativa, sempre diversa ma sempre tranquilla.

use hirahira_core::Season;

use crate::notes::{Key, frequency};
use crate::voice::{Envelope, Note, Timbre};

/// Battiti al minuto.
const TEMPO: f32 = 66.0;
/// Battiti per accordo.
const BEATS_PER_CHORD: u32 = 8;
/// Probabilità su 256 che un battito abbia una nota della melodia.
const MELODY_CHANCE: u32 = 150;
const PAD_VOLUME: f32 = 0.07;
const MELODY_VOLUME: f32 = 0.11;

/// Il compositore: a ogni battito decide che note suonare.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Music {
    key: Key,
    beat: u32,
    until_beat: f32,
    degree: i32,
    random: u32,
}

impl Music {
    pub(crate) fn new(season: Season, seed: u32) -> Self {
        Self { key: Key::of(season), beat: 0, until_beat: 0.0, degree: 5, random: seed | 1 }
    }

    /// Cambia tonalità: il prossimo accordo è già nella nuova stagione.
    pub(crate) fn set_season(&mut self, season: Season) {
        self.key = Key::of(season);
        self.beat = 0;
        self.until_beat = 0.0;
    }

    /// La tonalità in corso.
    pub(crate) const fn key(&self) -> Key {
        self.key
    }

    /// Avanza di `step` secondi: le note da cominciare, al massimo un accordo e una melodia.
    pub(crate) fn advance(&mut self, step: f32) -> [Option<Note>; 4] {
        let mut notes = [None; 4];
        self.until_beat -= step;
        if self.until_beat > 0.0 {
            return notes;
        }
        self.until_beat += 60.0 / TEMPO;
        if self.beat.is_multiple_of(BEATS_PER_CHORD) {
            let [first, second, third] = self.chord();
            notes[..3].copy_from_slice(&[Some(first), Some(second), Some(third)]);
        }
        if self.next() % 256 < MELODY_CHANCE {
            notes[3] = Some(self.melody());
        }
        self.beat = self.beat.wrapping_add(1);
        notes
    }

    fn chord(&self) -> [Note; 3] {
        let bar = usize::try_from(self.beat / BEATS_PER_CHORD).unwrap_or(0);
        let length = 60.0 / TEMPO * f32::from(u16::try_from(BEATS_PER_CHORD).unwrap_or(1));
        let mut pans = [-0.4, 0.4, 0.0].into_iter();
        self.key.chord(bar).map(|note| Note {
            timbre: Timbre::Pad,
            frequency: frequency(note),
            volume: PAD_VOLUME,
            pan: pans.next().unwrap_or(0.0),
            envelope: Envelope { attack: 1.8, hold: length - 1.8, decay: 1.2 },
            delay: 0.0,
        })
    }

    /// Un passo di una passeggiata casuale tra i gradi della scala, senza salti grandi.
    fn melody(&mut self) -> Note {
        let step = i32::try_from(self.next() % 5).unwrap_or(2) - 2;
        self.degree = (self.degree + step).clamp(3, 11);
        let pan = f32::from(u8::try_from(self.next() % 9).unwrap_or(4)) / 4.0 - 1.0;
        Note {
            timbre: Timbre::Pluck,
            frequency: frequency(self.key.degree(self.degree)),
            volume: MELODY_VOLUME,
            pan: pan * 0.5,
            envelope: Envelope { attack: 0.004, hold: 0.0, decay: 0.7 },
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Le note suonate in `seconds` secondi.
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
        let mut music = Music::new(Season::Spring, 3);
        let heard = listen(&mut music, 0.005);
        let pads: Vec<_> = heard.iter().filter(|note| note.timbre == Timbre::Pad).collect();
        assert_eq!(pads.len(), 3);
        assert!((pads[0].frequency - frequency(50)).abs() < 1e-3);
        assert!(pads.iter().all(|pad| pad.envelope.attack > 1.0));
    }

    #[test]
    fn chords_change_every_few_beats_and_a_melody_wanders_between() {
        let mut music = Music::new(Season::Summer, 9);
        let heard = listen(&mut music, 60.0);
        let chords = heard.iter().filter(|note| note.timbre == Timbre::Pad).count() / 3;
        assert_eq!(chords, 9, "66 battiti in un minuto, un accordo ogni 8");
        let melody: Vec<_> = heard.iter().filter(|note| note.timbre == Timbre::Pluck).collect();
        assert!((25..=50).contains(&melody.len()));
        let key = Key::of(Season::Summer);
        let lowest = frequency(key.degree(3)) - 1e-3;
        let highest = frequency(key.degree(11)) + 1e-3;
        assert!(melody.iter().all(|note| (lowest..=highest).contains(&note.frequency)));
        assert!(melody.iter().all(|note| note.pan.abs() <= 0.5));
        let distinct =
            melody.windows(2).filter(|pair| (pair[0].frequency - pair[1].frequency).abs() > 1e-3).count();
        assert!(distinct > melody.len() / 3);
    }

    #[test]
    fn a_new_season_changes_key_at_once() {
        let mut music = Music::new(Season::Spring, 5);
        listen(&mut music, 3.0);
        music.set_season(Season::Autumn);
        assert_eq!(music.key(), Key::of(Season::Autumn));
        let heard = listen(&mut music, 0.005);
        let pad = heard.iter().find(|note| note.timbre == Timbre::Pad).unwrap();
        assert!((pad.frequency - frequency(Key::of(Season::Autumn).chord(0)[0])).abs() < 1e-3);
    }

    #[test]
    fn the_same_seed_composes_the_same_music() {
        let first = listen(&mut Music::new(Season::Winter, 11), 20.0);
        let second = listen(&mut Music::new(Season::Winter, 11), 20.0);
        assert_eq!(first, second);
        assert_ne!(first, listen(&mut Music::new(Season::Winter, 12), 20.0));
    }
}
