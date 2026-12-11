//! Il sintetizzatore: mescola musica ed effetti, aggiunge un'eco leggera e limita il volume.

use hirahira_core::Season;

use crate::cue::Cue;
use crate::music::Music;
use crate::notes::frequency;
use crate::voice::{Envelope, Note, Timbre, Voice};

/// Le voci che suonano insieme, al massimo.
const VOICES: usize = 32;
/// Il ritardo dell'eco, in secondi.
const ECHO_DELAY: f32 = 0.37;
const ECHO_FEEDBACK: f32 = 0.35;
const ECHO_MIX: f32 = 0.3;
const MASTER: f32 = 0.8;

/// Produce i campioni del gioco. Riserva la memoria alla creazione e poi non alloca più: può
/// girare nel thread dell'audio.
#[derive(Clone, Debug)]
pub struct Synth {
    step: f32,
    music: Music,
    voices: Vec<Option<Voice>>,
    echo: Vec<(f32, f32)>,
    echo_at: usize,
    volume: f32,
    seed: u32,
}

impl Synth {
    /// Un sintetizzatore a `sample_rate` campioni al secondo, con la musica della primavera.
    #[must_use]
    pub fn new(sample_rate: u32, seed: u32) -> Self {
        let rate = f32::from(u16::try_from(sample_rate.clamp(8_000, 65_535)).unwrap_or(48_000));
        let echo = (rate * ECHO_DELAY).round();
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "ritardo positivo e breve"
        )]
        let echo = vec![(0.0, 0.0); echo as usize];
        Self {
            step: 1.0 / rate,
            music: Music::new(Season::Spring, seed),
            voices: vec![None; VOICES],
            echo,
            echo_at: 0,
            volume: 1.0,
            seed: seed | 1,
        }
    }

    /// Il volume generale, da 0 (muto) a 1.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
    }

    /// Suona il segnale.
    pub fn cue(&mut self, cue: Cue) {
        let key = self.music.key();
        let percussive = |decay| Envelope { attack: 0.003, hold: 0.0, decay };
        match cue {
            Cue::Shift => self.play(Note {
                timbre: Timbre::Pluck,
                frequency: frequency(key.degree(10)),
                volume: 0.05,
                pan: 0.0,
                envelope: percussive(0.04),
                delay: 0.0,
            }),
            Cue::Turn => self.play(Note {
                timbre: Timbre::Bell,
                frequency: frequency(key.degree(12)),
                volume: 0.05,
                pan: 0.0,
                envelope: percussive(0.12),
                delay: 0.0,
            }),
            Cue::Land => self.play(Note {
                timbre: Timbre::Thump,
                frequency: 90.0,
                volume: 0.25,
                pan: 0.0,
                envelope: percussive(0.09),
                delay: 0.0,
            }),
            Cue::Bloom(chain) => {
                // Ogni anello della catena sale di un po'.
                let start = 5 + 2 * i32::from(chain.clamp(1, 8) - 1);
                for (index, pan) in [-0.3, 0.0, 0.3].into_iter().enumerate() {
                    let offset = i32::try_from(index).unwrap_or(0);
                    self.play(Note {
                        timbre: Timbre::Bell,
                        frequency: frequency(key.degree(start + offset)),
                        volume: 0.16,
                        pan,
                        envelope: percussive(0.9),
                        delay: 0.09 * f32::from(u8::try_from(index).unwrap_or(0)),
                    });
                }
            }
            Cue::Frost => {
                for (index, degree) in [13, 15, 17].into_iter().enumerate() {
                    self.play(Note {
                        timbre: Timbre::Bell,
                        frequency: frequency(key.degree(degree)),
                        volume: 0.06,
                        pan: 0.2,
                        envelope: percussive(0.35),
                        delay: 0.04 * f32::from(u8::try_from(index).unwrap_or(0)),
                    });
                }
            }
            Cue::Gust => self.play(Note {
                timbre: Timbre::Wind,
                frequency: 0.0,
                volume: 0.35,
                pan: 0.0,
                envelope: Envelope { attack: 0.6, hold: 0.6, decay: 0.6 },
                delay: 0.0,
            }),
            Cue::Season(season) => {
                self.music.set_season(season);
                let key = self.music.key();
                for degree in [0, 2, 4] {
                    self.play(Note {
                        timbre: Timbre::Bell,
                        frequency: frequency(key.degree(degree)),
                        volume: 0.1,
                        pan: 0.0,
                        envelope: percussive(2.0),
                        delay: 0.0,
                    });
                }
            }
        }
    }

    /// Riempie `out` di campioni intercalati per `channels` canali: sinistro e destro nei primi
    /// due, la media se il canale è uno solo, silenzio negli altri.
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        let channels = channels.max(1);
        for frame in out.chunks_mut(channels) {
            let (left, right) = self.next();
            if let [first, second, rest @ ..] = frame {
                *first = left;
                *second = right;
                rest.fill(0.0);
            } else {
                frame.fill(f32::midpoint(left, right));
            }
        }
    }

    fn next(&mut self) -> (f32, f32) {
        let step = self.step;
        for note in self.music.advance(step).into_iter().flatten() {
            self.play(note);
        }
        let (mut left, mut right) = (0.0, 0.0);
        for slot in &mut self.voices {
            if let Some(voice) = slot {
                let (l, r) = voice.next(step);
                left += l;
                right += r;
                if voice.is_done() {
                    *slot = None;
                }
            }
        }
        let (echo_left, echo_right) = self.echo[self.echo_at];
        // L'eco rimbalza da un lato all'altro.
        self.echo[self.echo_at] = (left + echo_right * ECHO_FEEDBACK, right + echo_left * ECHO_FEEDBACK);
        self.echo_at = (self.echo_at + 1) % self.echo.len();
        let gain = MASTER * self.volume;
        (soft_clip((left + ECHO_MIX * echo_left) * gain), soft_clip((right + ECHO_MIX * echo_right) * gain))
    }

    /// Mette la nota in una voce libera, o al posto della più vecchia.
    fn play(&mut self, note: Note) {
        self.seed = self.seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let voice = Voice::new(note, self.seed);
        let slot = self.voices.iter().position(Option::is_none).unwrap_or(self.oldest());
        self.voices[slot] = Some(voice);
    }

    fn oldest(&self) -> usize {
        self.voices
            .iter()
            .enumerate()
            .max_by(|(_, first), (_, second)| {
                let age = |voice: &Option<Voice>| voice.map_or(0.0, |voice| voice.age());
                age(first).total_cmp(&age(second))
            })
            .map_or(0, |(index, _)| index)
    }

    #[cfg(test)]
    fn sounding(&self) -> usize {
        self.voices.iter().flatten().count()
    }
}

/// Satura dolcemente invece di tagliare: resta tra -1 e 1.
fn soft_clip(sample: f32) -> f32 {
    let sample = sample.clamp(-3.0, 3.0);
    sample * (27.0 + sample * sample) / (27.0 + 9.0 * sample * sample)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// Picco ed energia di `seconds` secondi in stereo.
    fn listen(synth: &mut Synth, seconds: f32) -> (f32, f32) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "durate brevi")]
        let mut out = vec![0.0; (seconds * 48_000.0) as usize * 2];
        synth.render(&mut out, 2);
        let peak = out.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        let energy = out.iter().map(|sample| sample * sample).sum::<f32>();
        (peak, energy)
    }

    fn quiet() -> Synth {
        let mut synth = Synth::new(RATE, 3);
        // Prima un accordo d'avvio: lo si lascia finire.
        listen(&mut synth, 0.01);
        synth.voices.fill(None);
        synth
    }

    #[test]
    fn the_music_starts_by_itself_and_stays_within_range() {
        let mut synth = Synth::new(RATE, 3);
        let (peak, energy) = listen(&mut synth, 6.0);
        assert!(peak > 0.01 && peak < 1.0, "picco {peak}");
        assert!(energy > 1.0);
    }

    #[test]
    fn every_cue_makes_a_sound() {
        let cues = [
            Cue::Shift,
            Cue::Turn,
            Cue::Land,
            Cue::Bloom(1),
            Cue::Bloom(9),
            Cue::Frost,
            Cue::Gust,
            Cue::Season(Season::Winter),
        ];
        for cue in cues {
            let mut synth = quiet();
            synth.cue(cue);
            assert!(synth.sounding() > 0, "{cue:?}");
            let (peak, _) = listen(&mut synth, 0.3);
            assert!(peak > 0.005, "{cue:?}: picco {peak}");
        }
    }

    #[test]
    fn longer_chains_ring_higher() {
        let highest = |chain| {
            let mut synth = quiet();
            synth.cue(Cue::Bloom(chain));
            synth.voices.iter().flatten().map(Voice::frequency).fold(0.0_f32, f32::max)
        };
        assert!(highest(2) > highest(1));
        assert!((highest(8) - highest(12)).abs() < 1e-3, "oltre l'ottavo anello non sale più");
    }

    #[test]
    fn a_season_changes_the_key_of_the_music() {
        let mut synth = quiet();
        synth.cue(Cue::Season(Season::Autumn));
        assert_eq!(synth.music.key(), crate::notes::Key::of(Season::Autumn));
    }

    #[test]
    fn muting_silences_everything() {
        let mut synth = Synth::new(RATE, 3);
        synth.set_volume(0.0);
        synth.cue(Cue::Bloom(3));
        assert_eq!(listen(&mut synth, 1.0), (0.0, 0.0));
        synth.set_volume(7.0);
        assert!((synth.volume - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn too_many_sounds_replace_the_oldest() {
        let mut synth = quiet();
        for _ in 0..VOICES {
            synth.cue(Cue::Gust);
            listen(&mut synth, 0.001);
        }
        assert_eq!(synth.sounding(), VOICES);
        let youngest = synth.voices.iter().flatten().map(Voice::age).fold(f32::MAX, f32::min);
        synth.cue(Cue::Land);
        assert_eq!(synth.sounding(), VOICES);
        let oldest_left = synth.voices.iter().flatten().map(Voice::age).fold(0.0_f32, f32::max);
        assert!(oldest_left < 32.0 * 0.001 + youngest, "la più vecchia è stata sostituita");
    }

    #[test]
    fn sounds_fade_and_free_their_voice() {
        let mut synth = quiet();
        synth.cue(Cue::Shift);
        listen(&mut synth, 0.5);
        assert_eq!(synth.sounding(), 0);
    }

    #[test]
    fn the_echo_repeats_a_sound_later() {
        let mut synth = quiet();
        synth.cue(Cue::Turn);
        listen(&mut synth, ECHO_DELAY - 0.02);
        synth.voices.fill(None);
        let (peak, _) = listen(&mut synth, 0.1);
        assert!(peak > 1e-4, "l'eco si sente: {peak}");
    }

    #[test]
    fn channels_are_filled_for_any_layout() {
        let mut synth = Synth::new(RATE, 3);
        let mut mono = vec![0.0; 4_800];
        synth.render(&mut mono, 1);
        assert!(mono.iter().any(|sample| *sample != 0.0));
        let mut surround = vec![1.0; 6 * 4_800];
        synth.render(&mut surround, 6);
        assert!(surround.chunks(6).all(|frame| frame[2..].iter().all(|sample| *sample == 0.0)));
        assert!(surround.chunks(6).any(|frame| frame[0] != 0.0));
        let mut none: Vec<f32> = Vec::new();
        synth.render(&mut none, 0);
    }

    #[test]
    fn loud_mixes_saturate_softly() {
        assert!((soft_clip(0.0)).abs() < f32::EPSILON);
        assert!((soft_clip(0.1) - 0.1).abs() < 0.001);
        assert!((soft_clip(3.0) - 1.0).abs() < 1e-6);
        assert!((soft_clip(50.0) - 1.0).abs() < 1e-6);
        assert!((soft_clip(-50.0) + 1.0).abs() < 1e-6);
    }

    #[test]
    fn odd_sample_rates_are_clamped() {
        assert!((Synth::new(1, 1).step - 1.0 / 8_000.0).abs() < 1e-9);
        assert!((Synth::new(1_000_000, 1).step - 1.0 / 65_535.0).abs() < 1e-9);
    }
}
