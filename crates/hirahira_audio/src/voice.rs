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
}

impl Voice {
    pub(crate) const fn new(note: Note, seed: u32) -> Self {
        Self { note, time: -note.delay, phase: 0.0, noise: seed | 1, filtered: 0.0 }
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

    /// La voce ha finito.
    pub(crate) fn is_done(&self) -> bool {
        self.time > self.note.envelope.length()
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
        };
        let level = sample * note.volume * note.envelope.level(time);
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

    /// Rumore bianco filtrato: il filtro si apre e si chiude come una raffica.
    fn wind(&mut self, time: f32) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        let white = f32::from(u16::try_from(self.noise >> 16).unwrap_or(0)) / 32_768.0 - 1.0;
        let opening = 0.02 + 0.08 * (TAU * 0.4 * time).sin().abs();
        self.filtered += opening * (white - self.filtered);
        self.filtered * 3.0
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const RATE: f32 = 48_000.0;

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

    #[test]
    fn an_envelope_rises_holds_and_fades() {
        let envelope = Envelope { attack: 0.1, hold: 0.2, decay: 0.5 };
        assert!((envelope.level(0.05) - 0.5).abs() < 1e-5);
        assert!((envelope.level(0.2) - 1.0).abs() < 1e-5);
        assert!((envelope.level(0.8) - (-1.0_f32).exp()).abs() < 1e-5);
        assert!((envelope.length() - 3.8).abs() < 1e-5);
        assert!(envelope.level(envelope.length()) < 1e-3);
    }

    #[test]
    fn every_timbre_sounds_within_range_and_ends() {
        for timbre in [Timbre::Pluck, Timbre::Bell, Timbre::Pad, Timbre::Thump, Timbre::Wind] {
            let (peak, energy, samples) = play(Voice::new(note(timbre), 7));
            assert!(peak > 0.01 && peak <= 0.5 + 1e-3, "{timbre:?}: picco {peak}");
            assert!(energy > 1e-6, "{timbre:?}");
            assert!(samples < 20_000, "{timbre:?}: {samples}");
        }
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
