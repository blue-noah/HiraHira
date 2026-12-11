//! Una voce: un suono che nasce, vive e si spegne. Le voci sono poche e riusate, senza allocare.

use core::f32::consts::TAU;

/// Il timbro di una voce.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Timbre {
    /// Una corda pizzicata, come un koto: fondamentale e qualche armonica.
    Pluck,
    /// Una campana: parziali non armoniche, coda lunga.
    Bell,
    /// Un tappeto morbido che sale e scende lentamente.
    Pad,
    /// Un colpo sordo che scende di tono.
    Thump,
    /// Il vento: rumore filtrato che si gonfia e si placa.
    Wind,
    /// Una celesta: quasi una sinusoide, limpida, con un'ottava leggera.
    Celesta,
    /// Un fūrin, la campanella di vetro: due parziali appena stonate che battono tra loro.
    Glass,
    /// Un legno percosso, come uno xilofono: parziali lontane che si spengono presto.
    Wood,
    /// Un flauto: sinusoide con vibrato e un filo di fiato.
    Flute,
    /// Un cinguettio, o una goccia nell'acqua: un tono che sale di scatto.
    Chirp,
    /// Un sonaglio: parziali acute non armoniche e un soffio di metallo.
    Jingle,
    /// Un grillo: un tono acuto che trilla.
    Cricket,
    /// Una cicala: un ronzio di rumore che pulsa alla frequenza della nota.
    Cicada,
}

/// Come una voce sale e si spegne, in secondi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Envelope {
    /// Il tempo per arrivare al massimo.
    pub(crate) attack: f32,
    /// Quanto resta al massimo prima di spegnersi (0 per i suoni percossi).
    pub(crate) hold: f32,
    /// Il tempo in cui si riduce a circa un terzo, spegnendosi.
    pub(crate) decay: f32,
}

impl Envelope {
    /// Un suono percosso: sale in 3 millesimi e si spegne in `decay` secondi.
    pub(crate) const fn struck(decay: f32) -> Self {
        Self { attack: 0.003, hold: 0.0, decay }
    }

    /// Il volume dopo `time` secondi, tra 0 e 1.
    pub(crate) fn level(self, time: f32) -> f32 {
        if time < self.attack {
            return time / self.attack;
        }
        let after = time - self.attack - self.hold;
        if after <= 0.0 { 1.0 } else { (-after / self.decay).exp() }
    }

    /// Quando la voce è ormai inudibile.
    pub(crate) fn length(self) -> f32 {
        self.attack + self.hold + SILENT_DECAYS * self.decay
    }
}

/// Dopo sette costanti di tempo il volume è sotto un millesimo.
const SILENT_DECAYS: f32 = 7.0;
/// Un cinguettio sale di metà della sua frequenza in questo tempo, poi resta.
const CHIRP_RISE: f32 = 0.5;
const CHIRP_TIME: f32 = 0.05;
/// Quante volte al secondo trilla un grillo.
const CRICKET_TRILL: f32 = 28.0;
/// La banda del ronzio di una cicala, in hertz.
const CICADA_HIGH: f32 = 7_000.0;
const CICADA_LOW: f32 = 2_500.0;

/// Un suono da suonare.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Note {
    pub(crate) timbre: Timbre,
    pub(crate) frequency: f32,
    pub(crate) volume: f32,
    /// A sinistra -1, a destra 1.
    pub(crate) pan: f32,
    pub(crate) envelope: Envelope,
    /// Quanto aspettare prima di cominciare, in secondi.
    pub(crate) delay: f32,
}

/// Una voce che suona una nota.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Voice {
    note: Note,
    /// Secondi dall'inizio della nota (negativi durante l'attesa).
    time: f32,
    phase: f32,
    noise: u32,
    filtered: f32,
    low: f32,
    /// Quando la voce ha cominciato a sfumare e in quanti secondi tace, se la si è congedata.
    release: Option<(f32, f32)>,
}

impl Voice {
    pub(crate) const fn new(note: Note, seed: u32) -> Self {
        Self { note, time: -note.delay, phase: 0.0, noise: seed | 1, filtered: 0.0, low: 0.0, release: None }
    }

    /// Da quanto suona, in secondi.
    pub(crate) const fn age(&self) -> f32 {
        self.time
    }

    /// La frequenza della nota.
    #[cfg(test)]
    pub(crate) const fn frequency(&self) -> f32 {
        self.note.frequency
    }

    /// Il timbro della voce.
    pub(crate) const fn timbre(&self) -> Timbre {
        self.note.timbre
    }

    /// Congeda la voce: sfuma fino a tacere in `seconds` secondi. Un secondo congedo non cambia
    /// il primo.
    pub(crate) fn release(&mut self, seconds: f32) {
        if self.release.is_none() {
            self.release = Some((self.time.max(0.0), seconds.max(f32::EPSILON)));
        }
    }

    /// La voce ha finito.
    pub(crate) fn is_done(&self) -> bool {
        let released = self.release.is_some_and(|(start, length)| self.time > start + length);
        released || self.time > self.note.envelope.length()
    }

    /// Il prossimo campione stereo, avanzando di `step` secondi.
    pub(crate) fn next(&mut self, step: f32) -> (f32, f32) {
        let time = self.time;
        self.time += step;
        if time < 0.0 {
            return (0.0, 0.0);
        }
        let note = self.note;
        let sample = match note.timbre {
            Timbre::Pluck => self.partials(step, note.frequency, &[(1.0, 1.0), (2.0, 0.35), (3.0, 0.12)]),
            Timbre::Bell => self.partials(step, note.frequency, &[(1.0, 1.0), (2.76, 0.4), (5.4, 0.18)]),
            Timbre::Pad => {
                let vibrato = 1.0 + 0.003 * (TAU * 4.5 * time).sin();
                self.partials(step, note.frequency * vibrato, &[(1.0, 1.0), (2.0, 0.2), (3.0, 0.08)])
            }
            Timbre::Thump => {
                let fall = 1.0 + 1.5 * (-time / 0.03).exp();
                self.partials(step, note.frequency * fall, &[(1.0, 1.0)])
            }
            Timbre::Wind => self.wind(time),
            Timbre::Celesta => self.partials(step, note.frequency, &[(1.0, 1.0), (2.0, 0.06), (4.0, 0.1)]),
            Timbre::Glass => {
                self.partials(step, note.frequency, &[(1.0, 1.0), (1.006, 0.9), (2.71, 0.35), (5.2, 0.12)])
            }
            Timbre::Wood => self.partials(step, note.frequency, &[(1.0, 1.0), (3.9, 0.35), (9.6, 0.1)]),
            Timbre::Flute => self.flute(step, time, note.frequency),
            Timbre::Chirp => {
                let rise = 1.0 + CHIRP_RISE * (time / CHIRP_TIME).min(1.0);
                self.partials(step, note.frequency * rise, &[(1.0, 1.0), (2.0, 0.1)])
            }
            Timbre::Jingle => self.jingle(step, note.frequency),
            Timbre::Cricket => {
                let trill = 0.5 + 0.5 * (TAU * CRICKET_TRILL * time).sin();
                trill * self.partials(step, note.frequency, &[(1.0, 1.0), (2.0, 0.2)])
            }
            Timbre::Cicada => self.cicada(step, note.frequency),
        };
        let fade =
            self.release.map_or(1.0, |(start, length)| (1.0 - (time - start) / length).clamp(0.0, 1.0));
        let level = sample * note.volume * note.envelope.level(time) * fade;
        // Pan a potenza costante semplificato.
        let right = f32::midpoint(note.pan, 1.0);
        (level * (1.0 - right).sqrt(), level * right.sqrt())
    }

    /// Una somma di sinusoidi su multipli (anche non interi) della frequenza.
    fn partials(&mut self, step: f32, frequency: f32, partials: &[(f32, f32)]) -> f32 {
        self.phase = (self.phase + frequency * step).fract();
        let total: f32 = partials.iter().map(|(_, weight)| weight).sum();
        partials.iter().map(|(ratio, weight)| weight * (TAU * self.phase * ratio).sin()).sum::<f32>() / total
    }

    /// Rumore bianco, tra -1 e 1.
    fn white(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        f32::from(u16::try_from(self.noise >> 16).unwrap_or(0)) / 32_768.0 - 1.0
    }

    /// Una sinusoide con vibrato e un filo di fiato.
    fn flute(&mut self, step: f32, time: f32, frequency: f32) -> f32 {
        let vibrato = 1.0 + 0.005 * (TAU * 5.0 * time).sin();
        let tone = self.partials(step, frequency * vibrato, &[(1.0, 1.0), (2.0, 0.12), (3.0, 0.05)]);
        let white = self.white();
        self.filtered += 0.2 * (white - self.filtered);
        tone + 0.08 * self.filtered
    }

    /// Parziali acute e il soffio del metallo: rumore senza i suoi bassi.
    fn jingle(&mut self, step: f32, frequency: f32) -> f32 {
        let ring = self.partials(step, frequency, &[(1.0, 1.0), (1.52, 0.7), (2.37, 0.5), (3.11, 0.3)]);
        let white = self.white();
        self.filtered += 0.3 * (white - self.filtered);
        ring + 0.25 * (white - self.filtered)
    }

    /// Rumore stretto tra due filtri, a impulsi rapidi come i timpani di una cicala.
    fn cicada(&mut self, step: f32, pulses: f32) -> f32 {
        let white = self.white();
        self.filtered += (1.0 - (-TAU * CICADA_HIGH * step).exp()) * (white - self.filtered);
        self.low += (1.0 - (-TAU * CICADA_LOW * step).exp()) * (white - self.low);
        self.phase = (self.phase + pulses * step).fract();
        let pulse = (TAU * self.phase).sin().max(0.0);
        (self.filtered - self.low) * pulse * 3.0
    }

    /// Rumore bianco filtrato: il filtro si apre e si chiude come una raffica.
    fn wind(&mut self, time: f32) -> f32 {
        let white = self.white();
        let opening = 0.02 + 0.08 * (TAU * 0.4 * time).sin().abs();
        self.filtered += opening * (white - self.filtered);
        self.filtered * 3.0
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const RATE: f32 = 48_000.0;

    pub(crate) const ALL: [Timbre; 13] = [
        Timbre::Pluck,
        Timbre::Bell,
        Timbre::Pad,
        Timbre::Thump,
        Timbre::Wind,
        Timbre::Celesta,
        Timbre::Glass,
        Timbre::Wood,
        Timbre::Flute,
        Timbre::Chirp,
        Timbre::Jingle,
        Timbre::Cricket,
        Timbre::Cicada,
    ];

    pub(crate) fn note(timbre: Timbre) -> Note {
        Note {
            timbre,
            frequency: 440.0,
            volume: 0.5,
            pan: 0.0,
            envelope: Envelope { attack: 0.01, hold: 0.0, decay: 0.05 },
            delay: 0.0,
        }
    }

    fn held(timbre: Timbre) -> Note {
        Note { envelope: Envelope { attack: 0.001, hold: 1.0, decay: 0.1 }, ..note(timbre) }
    }

    /// Il picco e l'energia media di una voce suonata fino alla fine.
    pub(crate) fn play(mut voice: Voice) -> (f32, f32, usize) {
        let (mut peak, mut energy, mut samples) = (0.0_f32, 0.0, 0);
        while !voice.is_done() {
            let (left, right) = voice.next(1.0 / RATE);
            peak = peak.max(left.abs()).max(right.abs());
            energy += left * left + right * right;
            samples += 1;
        }
        (peak, energy / f32::from(u16::try_from(samples.min(60_000)).unwrap()), samples)
    }

    /// Quante volte il suono passa per lo zero salendo, tra `from` e `from + seconds` secondi.
    fn crossings(voice: &mut Voice, from: f32, seconds: f32) -> usize {
        let (mut count, mut last, mut time) = (0, 0.0, 0.0);
        while time < from + seconds {
            let (sample, _) = voice.next(1.0 / RATE);
            if time >= from && last <= 0.0 && sample > 0.0 {
                count += 1;
            }
            last = sample;
            time += 1.0 / RATE;
        }
        count
    }

    #[test]
    fn an_envelope_rises_holds_and_fades() {
        let envelope = Envelope { attack: 0.1, hold: 0.2, decay: 0.5 };
        assert!((envelope.level(0.05) - 0.5).abs() < 1e-5);
        assert!((envelope.level(0.2) - 1.0).abs() < 1e-5);
        assert!((envelope.level(0.8) - (-1.0_f32).exp()).abs() < 1e-5);
        assert!((envelope.length() - 3.8).abs() < 1e-5);
        assert!(envelope.level(envelope.length()) < 1e-3);
        assert_eq!(Envelope::struck(0.4), Envelope { attack: 0.003, hold: 0.0, decay: 0.4 });
    }

    #[test]
    fn every_timbre_sounds_within_range_and_ends() {
        for timbre in ALL {
            let (peak, energy, samples) = play(Voice::new(note(timbre), 7));
            assert!(peak > 0.01 && peak <= 0.5 + 1e-3, "{timbre:?}: picco {peak}");
            assert!(energy > 1e-6, "{timbre:?}");
            assert!(samples < 20_000, "{timbre:?}: {samples}");
        }
    }

    #[test]
    fn a_chirp_rises_by_half_its_pitch_and_stays_there() {
        let start = crossings(&mut Voice::new(held(Timbre::Chirp), 1), 0.0, 0.01);
        let end = crossings(&mut Voice::new(held(Timbre::Chirp), 1), 0.2, 0.1);
        assert!((4..=5).contains(&start), "all'inizio circa 440 Hz: {start} in 10 ms");
        assert!((65..=67).contains(&end), "poi 660 Hz: {end} in 100 ms");
    }

    #[test]
    fn a_cricket_trills_and_a_cicada_pulses() {
        // Il trillo spegne il grillo 28 volte al secondo: a ogni spegnimento c'è quasi silenzio.
        let mut cricket = Voice::new(held(Timbre::Cricket), 1);
        let levels: Vec<f32> = (0..4_800).map(|_| cricket.next(1.0 / RATE).0.abs()).collect();
        let quiet = levels.chunks(48).filter(|chunk| chunk.iter().all(|level| *level < 0.02)).count();
        assert!((2..=40).contains(&quiet), "{quiet}");
        let mut cicada = Voice::new(Note { frequency: 200.0, ..held(Timbre::Cicada) }, 3);
        let levels: Vec<f32> = (0..4_800).map(|_| cicada.next(1.0 / RATE).0.abs()).collect();
        let silent = levels.iter().filter(|level| **level < 1e-6).count();
        assert!(silent > 1_500 && silent < 3_300, "tace fra un impulso e l'altro: {silent}");
    }

    #[test]
    fn a_released_voice_fades_out_and_ends_early() {
        let long = Note { envelope: Envelope { attack: 0.001, hold: 10.0, decay: 1.0 }, ..note(Timbre::Pad) };
        let mut voice = Voice::new(long, 1);
        for _ in 0..4_800 {
            voice.next(1.0 / RATE);
        }
        voice.release(0.1);
        voice.release(5.0);
        let mut peaks = [0.0_f32; 2];
        for peak in &mut peaks {
            for _ in 0..2_400 {
                *peak = peak.max(voice.next(1.0 / RATE).0.abs());
            }
        }
        assert!(peaks[1] < peaks[0] * 0.6, "sfuma: {peaks:?}");
        voice.next(1.0 / RATE);
        assert!(voice.is_done(), "tace dopo un decimo di secondo, non dopo cinque");
        assert_eq!(voice.timbre(), Timbre::Pad);
        let mut waiting = Voice::new(Note { delay: 1.0, ..long }, 1);
        waiting.release(0.5);
        assert!(!waiting.is_done());
    }

    #[test]
    fn a_delayed_note_waits_in_silence() {
        let mut voice = Voice::new(Note { delay: 0.01, ..note(Timbre::Pluck) }, 1);
        for _ in 0..479 {
            assert_eq!(voice.next(1.0 / RATE), (0.0, 0.0));
        }
        let mut heard = false;
        for _ in 0..200 {
            heard |= voice.next(1.0 / RATE).0 != 0.0;
        }
        assert!(heard);
    }

    #[test]
    fn panning_moves_the_sound_between_speakers() {
        let mut left = Voice::new(Note { pan: -1.0, ..note(Timbre::Pluck) }, 1);
        let mut right = Voice::new(Note { pan: 1.0, ..note(Timbre::Pluck) }, 1);
        for _ in 0..100 {
            assert!(left.next(1.0 / RATE).1.abs() < 1e-6);
            assert!(right.next(1.0 / RATE).0.abs() < 1e-6);
        }
        let mut centre = Voice::new(note(Timbre::Pluck), 1);
        for _ in 0..100 {
            let (left, right) = centre.next(1.0 / RATE);
            assert!((left - right).abs() < 1e-6);
        }
    }
}
