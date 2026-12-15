//! Il sintetizzatore: mescola musica, effetti e suoni d'ambiente della stagione, aggiunge un'eco
//! leggera e limita il volume.

use hirahira_garden::Sound;

use crate::ambience::Nature;
use crate::cue::Cue;
use crate::music::Music;
use crate::notes::frequency;
use crate::season::{SeasonSound, Voicing};
use crate::voice::{Envelope, Note, Timbre, Voice};

/// Le voci che suonano insieme, al massimo, per musica ed effetti.
const VOICES: usize = 32;
/// Le voci dell'ambiente: a parte, così l'ambiente non ruba mai una voce alla musica.
const AMBIENT_VOICES: usize = 8;
/// In quanti secondi sfumano tappeto e ambiente della stagione che finisce: quanto lo sfondo.
const SEASON_FADE: f32 = 2.0;
/// In quanti secondi tace l'ambiente quando lo si spegne.
const AMBIENCE_FADE: f32 = 0.5;
/// I sonagli: quanti rintocchi in una scossa e su che frequenze, in hertz.
const JINGLES: usize = 6;
const JINGLE_PITCHES: [f32; 6] = [2_350.0, 2_780.0, 3_310.0, 3_920.0, 4_650.0, 5_400.0];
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
    nature: Nature,
    ambient: Vec<Option<Voice>>,
    ambience: bool,
    echo: Vec<(f32, f32)>,
    echo_at: usize,
    volume: f32,
    seed: u32,
}

impl Synth {
    /// Un sintetizzatore a `sample_rate` campioni al secondo, con la musica e l'ambiente della
    /// stagione `season`: quella con cui comincia la partita.
    #[must_use]
    pub fn new(sample_rate: u32, seed: u32, season: Sound) -> Self {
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
            music: Music::new(season, seed),
            voices: vec![None; VOICES],
            nature: Nature::new(SeasonSound::of(season).ambience, seed.rotate_left(16)),
            ambient: vec![None; AMBIENT_VOICES],
            ambience: true,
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

    /// Accende o spegne i suoni d'ambiente. Spenti, quelli che suonano sfumano in fretta.
    pub fn set_ambience(&mut self, on: bool) {
        self.ambience = on;
        if !on {
            self.ambient.iter_mut().flatten().for_each(|voice| voice.release(AMBIENCE_FADE));
        }
    }

    /// Suona il segnale, con i timbri della stagione in corso.
    pub fn cue(&mut self, cue: Cue) {
        let sound = self.music.sound();
        let key = sound.key;
        match cue {
            Cue::Shift => self.play(Note {
                timbre: Timbre::Pluck,
                frequency: frequency(key.degree(10)),
                volume: 0.05,
                pan: 0.0,
                envelope: Envelope::struck(0.04),
                delay: 0.0,
            }),
            Cue::Turn => self.play(Note {
                timbre: Timbre::Bell,
                frequency: frequency(key.degree(12)),
                volume: 0.05,
                pan: 0.0,
                envelope: Envelope::struck(0.12),
                delay: 0.0,
            }),
            Cue::Land => {
                let (voicing, pitch) = sound.landing;
                self.play(voiced(voicing, pitch, 0.0, 0.0));
            }
            Cue::Bloom(chain) => {
                // Ogni anello della catena sale di un po'.
                let start = 5 + 2 * i32::from(chain.clamp(1, 8) - 1);
                for (index, pan) in [-0.3, 0.0, 0.3].into_iter().enumerate() {
                    let offset = i32::try_from(index).unwrap_or(0);
                    let delay = 0.09 * f32::from(u8::try_from(index).unwrap_or(0));
                    self.play(voiced(sound.bloom, frequency(key.degree(start + offset)), pan, delay));
                }
                if sound.jingles {
                    self.jingle(0.03, -0.4, 0.4);
                }
            }
            Cue::Frost => {
                for (index, degree) in [13, 15, 17].into_iter().enumerate() {
                    self.play(Note {
                        timbre: Timbre::Bell,
                        frequency: frequency(key.degree(degree)),
                        volume: 0.06,
                        pan: 0.2,
                        envelope: Envelope::struck(0.35),
                        delay: 0.04 * f32::from(u8::try_from(index).unwrap_or(0)),
                    });
                }
            }
            Cue::Gust => {
                self.play(Note {
                    timbre: Timbre::Wind,
                    frequency: 0.0,
                    volume: 0.35,
                    pan: 0.0,
                    envelope: Envelope { attack: 0.6, hold: 0.6, decay: 0.6 },
                    delay: 0.0,
                });
                if sound.jingles {
                    self.jingle(0.035, -0.8, 0.8);
                }
            }
            Cue::Season(season) => self.change_season(season),
        }
    }

    /// La stagione cambia: tappeto e ambiente di prima sfumano mentre entra l'accordo nuovo.
    fn change_season(&mut self, season: Sound) {
        for voice in self.voices.iter_mut().flatten().filter(|voice| voice.timbre() == Timbre::Pad) {
            voice.release(SEASON_FADE);
        }
        self.ambient.iter_mut().flatten().for_each(|voice| voice.release(SEASON_FADE));
        self.music.set_season(season);
        let sound = self.music.sound();
        self.nature.set(sound.ambience);
        for degree in [0, 2, 4] {
            self.play(voiced(sound.chord, frequency(sound.key.degree(degree)), 0.0, 0.0));
        }
        if sound.jingles {
            self.jingle(0.035, -0.8, 0.8);
        }
    }

    /// Una scossa di sonagli: rintocchi acuti a pochi centesimi di secondo l'uno dall'altro, che
    /// attraversano lo stereo da `from` a `to`.
    fn jingle(&mut self, volume: f32, from: f32, to: f32) {
        let mut delay = 0.0;
        for index in 0..JINGLES {
            let pitch = JINGLE_PITCHES[usize::try_from(self.random() % 6).unwrap_or(0)];
            let along = f32::from(u8::try_from(index).unwrap_or(0))
                / f32::from(u8::try_from(JINGLES - 1).unwrap_or(1));
            let ring = 0.12 + 0.08 * f32::from(u8::try_from(self.random() % 8).unwrap_or(0)) / 7.0;
            self.play(Note {
                timbre: Timbre::Jingle,
                frequency: pitch,
                volume,
                pan: from + (to - from) * along,
                envelope: Envelope::struck(ring),
                delay,
            });
            delay += 0.01 + 0.015 * f32::from(u8::try_from(self.random() % 16).unwrap_or(0)) / 15.0;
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
        let ambient = self.nature.advance(step);
        if self.ambience {
            for note in ambient.into_iter().flatten() {
                self.play_ambient(note);
            }
        }
        let (mut left, mut right) = (0.0, 0.0);
        for slot in self.voices.iter_mut().chain(self.ambient.iter_mut()) {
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
        let voice = Voice::new(note, self.random());
        let slot = self.voices.iter().position(Option::is_none).unwrap_or(oldest(&self.voices));
        self.voices[slot] = Some(voice);
    }

    /// Come [`Synth::play`], tra le voci dell'ambiente.
    fn play_ambient(&mut self, note: Note) {
        let voice = Voice::new(note, self.random());
        let slot = self.ambient.iter().position(Option::is_none).unwrap_or(oldest(&self.ambient));
        self.ambient[slot] = Some(voice);
    }

    fn random(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        self.seed >> 8
    }

    #[cfg(test)]
    fn sounding(&self) -> usize {
        self.voices.iter().flatten().count()
    }
}

/// La voce che suona da più tempo.
fn oldest(voices: &[Option<Voice>]) -> usize {
    voices
        .iter()
        .enumerate()
        .max_by(|(_, first), (_, second)| {
            let age = |voice: &Option<Voice>| voice.map_or(0.0, |voice| voice.age());
            age(first).total_cmp(&age(second))
        })
        .map_or(0, |(index, _)| index)
}

/// Una nota suonata in questo modo.
const fn voiced(voicing: Voicing, frequency: f32, pan: f32, delay: f32) -> Note {
    Note { timbre: voicing.timbre, frequency, volume: voicing.volume, pan, envelope: voicing.envelope, delay }
}

/// Satura dolcemente invece di tagliare: resta tra -1 e 1.
fn soft_clip(sample: f32) -> f32 {
    let sample = sample.clamp(-3.0, 3.0);
    sample * (27.0 + sample * sample) / (27.0 + 9.0 * sample * sample)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::season::tests::SEASONS;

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
        let mut synth = Synth::new(RATE, 3, Sound::Spring);
        // Prima un accordo d'avvio: lo si lascia finire.
        listen(&mut synth, 0.01);
        synth.voices.fill(None);
        synth
    }

    #[test]
    fn the_music_starts_by_itself_and_stays_within_range() {
        let mut synth = Synth::new(RATE, 3, Sound::Spring);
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
            Cue::Season(Sound::Winter),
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
        synth.cue(Cue::Season(Sound::Autumn));
        assert_eq!(synth.music.sound().key, crate::notes::Key::of(Sound::Autumn));
    }

    #[test]
    fn a_new_synth_plays_the_season_the_game_starts_in_without_a_chord() {
        let synth = Synth::new(RATE, 3, Sound::Winter);
        assert_eq!(synth.music.sound(), SeasonSound::of(Sound::Winter));
        assert_eq!(synth.nature, Nature::new(SeasonSound::of(Sound::Winter).ambience, 3_u32.rotate_left(16)));
        assert!(synth.voices.iter().all(Option::is_none), "nessun accordo: la stagione non è cambiata");
    }

    /// Un sintetizzatore quieto, già nella stagione indicata.
    fn quiet_in(season: Sound) -> Synth {
        let mut synth = quiet();
        synth.cue(Cue::Season(season));
        synth.voices.fill(None);
        synth
    }

    fn jingles(synth: &Synth) -> usize {
        synth.voices.iter().flatten().filter(|voice| voice.timbre() == Timbre::Jingle).count()
    }

    #[test]
    fn only_winter_rewards_with_sleigh_bells() {
        for season in SEASONS {
            for cue in [Cue::Bloom(2), Cue::Gust, Cue::Season(season), Cue::Land, Cue::Shift] {
                let mut synth = quiet_in(season);
                synth.cue(cue);
                let shaken = season == Sound::Winter && !matches!(cue, Cue::Land | Cue::Shift);
                assert_eq!(jingles(&synth), if shaken { JINGLES } else { 0 }, "{season:?} {cue:?}");
            }
        }
    }

    #[test]
    fn sleigh_bells_cross_the_stereo_a_few_hundredths_apart() {
        let mut synth = quiet_in(Sound::Winter);
        synth.cue(Cue::Gust);
        listen(&mut synth, 0.2);
        let (_, energy) = listen(&mut synth, 0.3);
        assert!(energy > 0.0);
        let mut synth = quiet_in(Sound::Winter);
        synth.jingle(0.03, -0.8, 0.8);
        let bells: Vec<Voice> = synth.voices.iter().flatten().copied().collect();
        assert_eq!(bells.len(), JINGLES);
        let ages: Vec<f32> = bells.iter().map(Voice::age).collect();
        assert!(
            ages.windows(2).all(|pair| pair[1] < pair[0] - 0.009 && pair[1] > pair[0] - 0.026),
            "{ages:?}"
        );
        assert!(bells.iter().all(|bell| JINGLE_PITCHES.contains(&bell.frequency())));
    }

    #[test]
    fn every_season_lands_and_blows_with_its_own_timbre() {
        let mut timbres = Vec::new();
        for season in SEASONS {
            let mut synth = quiet_in(season);
            synth.cue(Cue::Bloom(1));
            let bloom = synth
                .voices
                .iter()
                .flatten()
                .find(|voice| voice.timbre() != Timbre::Jingle)
                .unwrap()
                .timbre();
            assert_eq!(bloom, SeasonSound::of(season).bloom.timbre);
            timbres.push(bloom);
            let mut synth = quiet_in(season);
            synth.cue(Cue::Land);
            assert_eq!(
                synth.voices.iter().flatten().next().unwrap().timbre(),
                SeasonSound::of(season).landing.0.timbre
            );
        }
        assert_eq!(timbres, [Timbre::Bell, Timbre::Glass, Timbre::Wood, Timbre::Celesta]);
    }

    #[test]
    fn the_old_season_fades_out_while_the_new_one_comes_in() {
        let mut synth = Synth::new(RATE, 3, Sound::Spring);
        listen(&mut synth, 1.0);
        let pads = |synth: &Synth| {
            synth.voices.iter().flatten().filter(|voice| voice.timbre() == Timbre::Pad).count()
        };
        assert_eq!(pads(&synth), 3);
        synth.cue(Cue::Season(Sound::Winter));
        listen(&mut synth, 0.01);
        assert_eq!(pads(&synth), 6, "per un poco suonano insieme");
        listen(&mut synth, SEASON_FADE);
        assert_eq!(pads(&synth), 3, "poi resta solo l'inverno");
        let chord = crate::notes::Key::of(Sound::Winter).chord(0).map(frequency);
        let sounding: Vec<f32> = synth
            .voices
            .iter()
            .flatten()
            .filter(|voice| voice.timbre() == Timbre::Pad)
            .map(Voice::frequency)
            .collect();
        assert!(sounding.iter().all(|pitch| chord.iter().any(|note| (note - pitch).abs() < 1e-3)));
    }

    /// Quante voci d'ambiente sono comparse in `seconds` secondi, guardando ogni decimo.
    fn ambient_heard(synth: &mut Synth, seconds: u16) -> usize {
        let mut most = 0;
        for _ in 0..seconds * 10 {
            listen(synth, 0.1);
            most = most.max(synth.ambient.iter().flatten().count());
        }
        most
    }

    #[test]
    fn ambient_sounds_play_until_switched_off() {
        let mut synth = Synth::new(8_000, 3, Sound::Spring);
        assert!(ambient_heard(&mut synth, 30) > 0, "gli uccellini della primavera");
        assert!(
            synth
                .ambient
                .iter()
                .flatten()
                .chain(synth.voices.iter().flatten())
                .all(|voice| voice.timbre() != Timbre::Cicada)
        );
        let held = Envelope { attack: 0.01, hold: 60.0, decay: 1.0 };
        synth.play_ambient(Note { envelope: held, ..crate::voice::tests::note(Timbre::Chirp) });
        synth.cue(Cue::Season(Sound::Summer));
        listen(&mut synth, SEASON_FADE + 0.1);
        assert_eq!(synth.ambient.iter().flatten().count(), 0, "gli uccellini sfumano con la primavera");
        let mut cicadas = 0;
        while cicadas == 0 {
            listen(&mut synth, 0.5);
            cicadas = synth.ambient.iter().flatten().filter(|voice| voice.timbre() == Timbre::Cicada).count();
        }
        assert_eq!(synth.ambient.iter().flatten().count(), cicadas, "d'estate solo cicale");
        synth.set_ambience(false);
        listen(&mut synth, AMBIENCE_FADE + 0.01);
        assert_eq!(synth.ambient.iter().flatten().count(), 0, "spento, tace in fretta");
        assert_eq!(ambient_heard(&mut synth, 60), 0, "e non torna");
        synth.set_ambience(true);
        assert!(ambient_heard(&mut synth, 60) > 0, "riacceso, torna");
    }

    #[test]
    fn ambient_sounds_never_steal_a_voice_from_the_music() {
        let mut synth = quiet();
        for _ in 0..AMBIENT_VOICES + 2 {
            synth.play_ambient(Note { delay: 0.0, ..crate::voice::tests::note(Timbre::Cricket) });
        }
        assert_eq!(synth.ambient.iter().flatten().count(), AMBIENT_VOICES);
        assert_eq!(synth.sounding(), 0);
    }

    /// Il volume medio della musica di una stagione, in decibel, senza ambiente.
    fn loudness(season: Sound) -> f32 {
        let mut synth = Synth::new(8_000, 21, Sound::Spring);
        synth.set_ambience(false);
        synth.cue(Cue::Season(season));
        synth.voices.fill(None);
        let mut out = vec![0.0; 8_000 * 2 * 90];
        synth.render(&mut out, 2);
        let samples = f32::from(u16::try_from(out.len() / 1_000).unwrap()) * 1_000.0;
        10.0 * (out.iter().map(|sample| sample * sample).sum::<f32>() / samples).log10()
    }

    #[test]
    fn every_season_plays_about_as_loud_as_the_others() {
        let levels = SEASONS.map(loudness);
        let mean = levels.iter().sum::<f32>() / 4.0;
        assert!(levels.iter().all(|level| (level - mean).abs() <= 1.0), "{levels:?}");
    }

    #[test]
    fn muting_silences_everything() {
        let mut synth = Synth::new(RATE, 3, Sound::Spring);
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
        let mut synth = Synth::new(RATE, 3, Sound::Spring);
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
        assert!((Synth::new(1, 1, Sound::Spring).step - 1.0 / 8_000.0).abs() < 1e-9);
        assert!((Synth::new(1_000_000, 1, Sound::Spring).step - 1.0 / 65_535.0).abs() < 1e-9);
    }
}
