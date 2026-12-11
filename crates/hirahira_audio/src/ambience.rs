//! I suoni d'ambiente: rari e quieti, uno per stagione. Uccellini in primavera, cicale d'estate,
//! grilli in autunno, vento e una campana lontana d'inverno.

use crate::notes::frequency;
use crate::voice::{Envelope, Note, Timbre};

/// Il sottofondo di una stagione.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ambience {
    /// Brevi frasi di cinguettii.
    Birds,
    /// Il ronzio delle cicale, che si gonfia e si placa.
    Cicadas,
    /// Il trillo dei grilli campanella (suzumushi).
    Crickets,
    /// Vento leggero e, ogni tanto, una campana lontana.
    Snow,
}

/// Al massimo tanti suoni comincia l'ambiente in una volta.
pub(crate) const BURST: usize = 4;

/// Decide quando suona l'ambiente e che cosa.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Nature {
    ambience: Ambience,
    /// I secondi che mancano al prossimo suono.
    until: f32,
    random: u32,
}

impl Nature {
    pub(crate) fn new(ambience: Ambience, seed: u32) -> Self {
        let mut nature = Self { ambience, until: 0.0, random: seed | 1 };
        nature.until = nature.wait();
        nature
    }

    /// Cambia stagione: il primo suono arriva dopo un'attesa intera.
    pub(crate) fn set(&mut self, ambience: Ambience) {
        self.ambience = ambience;
        self.until = self.wait();
    }

    /// Avanza di `step` secondi: i suoni da cominciare.
    pub(crate) fn advance(&mut self, step: f32) -> [Option<Note>; BURST] {
        self.until -= step;
        if self.until > 0.0 {
            return [None; BURST];
        }
        self.until = self.wait();
        match self.ambience {
            Ambience::Birds => self.birds(),
            Ambience::Cicadas => self.cicadas(),
            Ambience::Crickets => self.crickets(),
            Ambience::Snow => self.snow(),
        }
    }

    /// Quanto aspettare fino al prossimo suono, in secondi.
    fn wait(&mut self) -> f32 {
        let (shortest, longest) = match self.ambience {
            Ambience::Birds => (6.0, 14.0),
            Ambience::Cicadas => (12.0, 24.0),
            Ambience::Crickets => (3.0, 8.0),
            Ambience::Snow => (14.0, 26.0),
        };
        self.between(shortest, longest)
    }

    /// Da 2 a 4 cinguettii in fila, dallo stesso ramo.
    fn birds(&mut self) -> [Option<Note>; BURST] {
        let count = 2 + self.below(3);
        let pan = self.between(-0.8, 0.8);
        let mut notes = [None; BURST];
        let mut delay = 0.0;
        for note in notes.iter_mut().take(count) {
            *note = Some(Note {
                timbre: Timbre::Chirp,
                frequency: self.between(2_600.0, 3_400.0),
                volume: 0.03,
                pan,
                envelope: Envelope::struck(0.05),
                delay,
            });
            delay += self.between(0.1, 0.18);
        }
        notes
    }

    /// Una o due cicale che cantano qualche secondo.
    fn cicadas(&mut self) -> [Option<Note>; BURST] {
        let mut notes = [None; BURST];
        for note in notes.iter_mut().take(1 + self.below(2)) {
            *note = Some(Note {
                timbre: Timbre::Cicada,
                frequency: self.between(160.0, 240.0),
                volume: 0.035,
                pan: self.between(-0.7, 0.7),
                envelope: Envelope { attack: 1.5, hold: 2.5, decay: 1.0 },
                delay: self.between(0.0, 1.5),
            });
        }
        notes
    }

    /// Da 1 a 3 trilli di grillo.
    fn crickets(&mut self) -> [Option<Note>; BURST] {
        let mut notes = [None; BURST];
        let pitch = self.between(4_200.0, 4_700.0);
        let pan = self.between(-0.6, 0.6);
        let mut delay = 0.0;
        for note in notes.iter_mut().take(1 + self.below(3)) {
            *note = Some(Note {
                timbre: Timbre::Cricket,
                frequency: pitch,
                volume: 0.012,
                pan,
                envelope: Envelope { attack: 0.02, hold: 0.3, decay: 0.08 },
                delay,
            });
            delay += 0.55;
        }
        notes
    }

    /// Un soffio di vento o, una volta su tre, una campana lontana nella tonalità dell'inverno.
    fn snow(&mut self) -> [Option<Note>; BURST] {
        let pan = self.between(-0.5, 0.5);
        let note = if self.below(3) == 0 {
            Note {
                timbre: Timbre::Bell,
                frequency: frequency(DISTANT_BELL),
                volume: 0.04,
                pan,
                envelope: Envelope::struck(3.0),
                delay: 0.0,
            }
        } else {
            Note {
                timbre: Timbre::Wind,
                frequency: 0.0,
                volume: 0.1,
                pan,
                envelope: Envelope { attack: 2.0, hold: 1.5, decay: 1.5 },
                delay: 0.0,
            }
        };
        [Some(note), None, None, None]
    }

    fn next(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }

    /// Un numero da 0 a `count - 1`.
    fn below(&mut self, count: u32) -> usize {
        usize::try_from(self.next() % count).unwrap_or(0)
    }

    /// Un numero tra `low` e `high`.
    fn between(&mut self, low: f32, high: f32) -> f32 {
        let unit = f32::from(u16::try_from(self.next() >> 16).unwrap_or(0)) / 65_535.0;
        low + (high - low) * unit
    }
}

/// La campana lontana dell'inverno: un mi grave.
const DISTANT_BELL: i32 = 52;

#[cfg(test)]
mod tests {
    use super::*;

    /// I suoni di `seconds` secondi d'ambiente.
    fn listen(nature: &mut Nature, seconds: f32) -> Vec<Note> {
        let mut heard = Vec::new();
        let mut time = 0.0;
        while time < seconds {
            heard.extend(nature.advance(0.01).into_iter().flatten());
            time += 0.01;
        }
        heard
    }

    #[test]
    fn birds_sing_short_phrases_every_few_seconds() {
        let heard = listen(&mut Nature::new(Ambience::Birds, 3), 120.0);
        assert!(heard.iter().all(|note| note.timbre == Timbre::Chirp));
        let phrases = heard.iter().filter(|note| note.delay == 0.0).count();
        assert!((8..=20).contains(&phrases), "{phrases} frasi in due minuti");
        assert!(heard.len() >= 2 * phrases && heard.len() <= 4 * phrases);
        assert!(heard.iter().all(|note| (2_600.0..=3_400.0).contains(&note.frequency)));
    }

    #[test]
    fn cicadas_swell_now_and_then_in_summer() {
        let heard = listen(&mut Nature::new(Ambience::Cicadas, 5), 120.0);
        assert!(heard.iter().all(|note| note.timbre == Timbre::Cicada && note.envelope.attack > 1.0));
        let count = heard.len();
        assert!((4..=20).contains(&count), "{count}");
    }

    #[test]
    fn crickets_trill_often_and_softly() {
        let heard = listen(&mut Nature::new(Ambience::Crickets, 7), 60.0);
        assert!(heard.iter().all(|note| note.timbre == Timbre::Cricket && note.volume < 0.02));
        let count = heard.len();
        assert!((8..=60).contains(&count), "{count}");
    }

    #[test]
    fn winter_brings_wind_and_a_distant_bell() {
        let heard = listen(&mut Nature::new(Ambience::Snow, 11), 1_200.0);
        let bells = heard.iter().filter(|note| note.timbre == Timbre::Bell).count();
        let winds = heard.iter().filter(|note| note.timbre == Timbre::Wind).count();
        assert_eq!(bells + winds, heard.len());
        assert!(bells > 0 && winds > bells, "{bells} campane, {winds} venti");
        assert!(heard.iter().filter(|note| note.timbre == Timbre::Bell).all(|bell| bell.frequency < 200.0));
    }

    #[test]
    fn a_new_season_waits_before_its_first_sound() {
        let mut nature = Nature::new(Ambience::Crickets, 7);
        nature.set(Ambience::Snow);
        assert!(listen(&mut nature, 13.9).is_empty());
        assert_eq!(nature.ambience, Ambience::Snow);
    }

    #[test]
    fn the_same_seed_brings_the_same_sounds() {
        let first = listen(&mut Nature::new(Ambience::Birds, 9), 60.0);
        assert_eq!(first, listen(&mut Nature::new(Ambience::Birds, 9), 60.0));
        assert_ne!(first, listen(&mut Nature::new(Ambience::Birds, 10), 60.0));
    }
}
