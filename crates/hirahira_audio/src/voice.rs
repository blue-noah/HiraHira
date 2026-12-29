//! A voice: a sound that is born, lives and dies away. Voices are few and reused, without allocating.

use core::f32::consts::{LN_2, LOG2_E, TAU};

use hirahira_core::Random;

/// The timbre of a voice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timbre {
    /// A plucked string, like a koto: fundamental and a few harmonics.
    Pluck,
    /// A bell: inharmonic partials, long tail.
    Bell,
    /// A soft pad that rises and falls slowly.
    Pad,
    /// A dull thud that drops in pitch.
    Thump,
    /// The wind: filtered noise that swells and subsides.
    Wind,
    /// A celesta: almost a sine wave, clear, with a light octave.
    Celesta,
    /// A fūrin, the glass wind bell: two slightly detuned partials beating against each other.
    Glass,
    /// Struck wood, like a xylophone: widely spaced partials that die away quickly.
    Wood,
    /// A flute: sine wave with vibrato and a wisp of breath.
    Flute,
    /// A chirp, or a drop in water: a tone that jumps up.
    Chirp,
    /// A sleigh bell: high inharmonic partials and a hiss of metal.
    Jingle,
    /// A cricket: a high tone that trills.
    Cricket,
    /// A cicada: a buzz of noise that pulses at the note's frequency.
    Cicada,
    /// Calm water: noise through a filter that opens and closes slowly, never quite the same. The
    /// note's frequency is where the filter sits.
    Water,
    /// A drop falling into the water, a "plip": a pure tone whose pitch springs up at once.
    Drop,
    /// A breathy bamboo flute, like a shakuhachi: the pitch bends up into the note, the breath is
    /// heard at the start and the vibrato comes late.
    Breath,
    /// Paper unrolling: crackles of high noise. The note's frequency is where the noise begins.
    Paper,
}

impl Timbre {
    /// The partials of the timbre's tone: the ratio of each to the note's frequency, and its
    /// weight. Wind, cicada, water and paper are noise, without a tone of their own.
    #[must_use]
    pub const fn partials(self) -> &'static [(f32, f32)] {
        match self {
            Self::Pluck => &[(1.0, 1.0), (2.0, 0.35), (3.0, 0.12)],
            Self::Bell => &[(1.0, 1.0), (2.76, 0.4), (5.4, 0.18)],
            Self::Pad => &[(1.0, 1.0), (2.0, 0.2), (3.0, 0.08)],
            Self::Thump | Self::Drop => &[(1.0, 1.0)],
            Self::Celesta => &[(1.0, 1.0), (2.0, 0.06), (4.0, 0.1)],
            Self::Glass => &[(1.0, 1.0), (1.006, 0.9), (2.71, 0.35), (5.2, 0.12)],
            Self::Wood => &[(1.0, 1.0), (3.9, 0.35), (9.6, 0.1)],
            Self::Flute => &[(1.0, 1.0), (2.0, 0.12), (3.0, 0.05)],
            Self::Chirp => &[(1.0, 1.0), (2.0, 0.1)],
            Self::Jingle => &[(1.0, 1.0), (1.52, 0.7), (2.37, 0.5), (3.11, 0.3)],
            Self::Cricket => &[(1.0, 1.0), (2.0, 0.2)],
            Self::Breath => &[(1.0, 1.0), (2.0, 0.25), (3.0, 0.06)],
            Self::Wind | Self::Cicada | Self::Water | Self::Paper => &[],
        }
    }

    /// How the pitch moves: what the note's frequency is multiplied by after `time` seconds. The
    /// bamboo flute bends inside its own voice ([`Voice::next`]).
    #[must_use]
    pub fn bend(self, time: f32) -> f32 {
        match self {
            Self::Pad => 1.0 + 0.003 * sine(4.5 * time),
            Self::Thump => 1.0 + 1.5 * exp(-time / 0.03),
            Self::Flute => 1.0 + 0.005 * sine(5.0 * time),
            Self::Chirp => 1.0 + CHIRP_RISE * (time / CHIRP_TIME).min(1.0),
            Self::Drop => 1.0 + DROP_RISE * (1.0 - exp(-time / DROP_TIME)),
            _ => 1.0,
        }
    }

    /// How the loudness moves on top of the envelope after `time` seconds: the cricket's trill.
    #[must_use]
    pub fn swell(self, time: f32) -> f32 {
        if self == Self::Cricket { 0.5 + 0.5 * sine(CRICKET_TRILL * time) } else { 1.0 }
    }
}

/// How a voice rises and dies away, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Envelope {
    /// The time to reach the peak.
    pub(crate) attack: f32,
    /// How long it stays at the peak before dying away (0 for struck sounds).
    pub(crate) hold: f32,
    /// The time in which it drops to about a third, dying away.
    pub(crate) decay: f32,
}

impl Envelope {
    /// A struck sound: rises in 3 milliseconds and dies away in `decay` seconds.
    pub(crate) const fn struck(decay: f32) -> Self {
        Self { attack: 0.003, hold: 0.0, decay }
    }

    /// The volume after `time` seconds, between 0 and 1.
    pub(crate) fn level(self, time: f32) -> f32 {
        if time < self.attack {
            return time / self.attack;
        }
        let after = time - self.attack - self.hold;
        if after <= 0.0 { 1.0 } else { exp(-after / self.decay) }
    }

    /// When the voice is no longer audible.
    pub(crate) fn length(self) -> f32 {
        self.attack + self.hold + SILENT_DECAYS * self.decay
    }
}

/// e to the power `x`, within two parts in a million for the exponents of the voices (a hundred
/// and forty decibels below the sound): several times quicker than [`f32::exp`] in the browser,
/// where that is a software routine and the envelope of every voice calls it at every sample. `x`
/// is turned into powers of two, kept between -126 and 127; adding 1.5 · 2²³ rounds them to a whole
/// number, which lands in the low bits of the sum and becomes the exponent of the result; what is
/// left, between -½ and ½, goes through a polynomial of the fifth degree.
pub(crate) fn exp(x: f32) -> f32 {
    const ROUNDER: f32 = 12_582_912.0;
    let powers = (x * LOG2_E).clamp(-126.0, 127.0);
    let shifted = powers + ROUNDER;
    let fraction = powers - (shifted - ROUNDER);
    let whole = shifted.to_bits().wrapping_sub(ROUNDER.to_bits());
    let scale = f32::from_bits(whole.wrapping_add(127) << 23);
    let tail = EXP[0] + fraction * (EXP[1] + fraction * (EXP[2] + fraction * EXP[3]));
    scale * (1.0 + fraction * (LN_2 + fraction * tail))
}

/// The coefficients of the polynomial of [`exp`] after the first two, fitted to 2^x between -½ and ½.
const EXP: [f32; 4] = [0.240_222_83, 0.055_505_585, 0.009_669_692, 0.001_330_060_9];

/// The sine of `turns` whole turns, sin(2π · turns), within two ten-millionths: as close as the
/// phases it is given, and several times quicker than [`f32::sin`], which is the most expensive
/// thing in the synthesiser. The turn is brought between -½ and ½, then folded into the quarter
/// around zero, where an odd polynomial of the ninth degree follows the sine.
pub(crate) fn sine(turns: f32) -> f32 {
    let turn = turns - (turns + 0.5).floor();
    let folded = turn.abs().min(0.5 - turn.abs()).copysign(turn);
    let square = folded * folded;
    folded * (SINE[0] + square * (SINE[1] + square * (SINE[2] + square * (SINE[3] + square * SINE[4]))))
}

/// The coefficients of the polynomial of [`sine`], fitted to the sine on the quarter turn.
const SINE: [f32; 5] = [TAU, -41.341_713, 81.604_004, -76.609_6, 39.942_184];

/// After seven time constants the volume is below a thousandth.
const SILENT_DECAYS: f32 = 7.0;
/// A chirp rises by half its frequency in this time, then stays.
const CHIRP_RISE: f32 = 0.5;
const CHIRP_TIME: f32 = 0.05;
/// How many times per second a cricket trills.
const CRICKET_TRILL: f32 = 28.0;
/// The water's filter sways with two slow waves and the water laps with a third: their rates, in
/// hertz per hertz of the filter, so that every swell moves at its own pace.
const WATER_SWAY: (f32, f32) = (1.0 / 4_000.0, 1.0 / 1_700.0);
const WATER_LAP: f32 = 1.0 / 900.0;
/// Below this the water has no rumble, in hertz; and how much it is raised to be heard.
const WATER_FLOOR: f32 = 90.0;
const WATER_GAIN: f32 = 3.0;
/// A drop springs up by this much of its pitch, in about this many seconds.
const DROP_RISE: f32 = 0.5;
const DROP_TIME: f32 = 0.012;
/// The bamboo flute: how far below the note it starts and in how many seconds it reaches it, how
/// long the vibrato takes to come, and how long the breath of the attack lasts.
const BREATH_BEND: f32 = 0.03;
const BREATH_BEND_TIME: f32 = 0.18;
const BREATH_VIBRATO_TIME: f32 = 1.2;
const BREATH_CHIFF: f32 = 0.15;
/// How many crackles per second the paper makes.
const PAPER_CRACKLES: f32 = 260.0;
/// The band of a cicada's buzz, in hertz.
const CICADA_HIGH: f32 = 7_000.0;
const CICADA_LOW: f32 = 2_500.0;

/// The most partials of a timbre: the fūrin's and the sleigh bell's.
const MOST_PARTIALS: usize = 4;

/// A sound to play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Note {
    pub(crate) timbre: Timbre,
    pub(crate) frequency: f32,
    pub(crate) volume: f32,
    /// Left -1, right 1.
    pub(crate) pan: f32,
    pub(crate) envelope: Envelope,
    /// How long to wait before starting, in seconds.
    pub(crate) delay: f32,
}

/// A voice playing a note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Voice {
    note: Note,
    /// Seconds since the start of the note (negative while waiting).
    time: f32,
    phase: f32,
    /// The phases of the partials that are no whole multiple of the note: each one turns by itself.
    overtones: [f32; MOST_PARTIALS],
    noise: Random,
    filtered: f32,
    low: f32,
    /// When the voice started fading and in how many seconds it falls silent, if it has been released.
    release: Option<(f32, f32)>,
    /// What does not change while the note plays, worked out once instead of at every sample: the
    /// gains of the left and right speakers, the sum of the weights of the partials and when the
    /// envelope falls silent.
    gains: (f32, f32),
    weights: f32,
    length: f32,
    /// How far the two filters of the noise move at every sample, where that never changes: worked
    /// out at the first sample, since every sample of a voice has the same step.
    filters: Option<(f32, f32)>,
}

/// How far a filter that lets through what is below `frequency` hertz moves towards its input in
/// `step` seconds.
fn smoothing(frequency: f32, step: f32) -> f32 {
    1.0 - (-TAU * frequency * step).exp()
}

impl Voice {
    pub(crate) fn new(note: Note, seed: u32) -> Self {
        // Simplified constant-power pan.
        let right = f32::midpoint(note.pan, 1.0);
        Self {
            note,
            time: -note.delay,
            phase: 0.0,
            overtones: [0.0; MOST_PARTIALS],
            noise: Random::new(seed | 1),
            filtered: 0.0,
            low: 0.0,
            release: None,
            gains: ((1.0 - right).sqrt(), right.sqrt()),
            weights: note.timbre.partials().iter().map(|(_, weight)| weight).sum(),
            length: note.envelope.length(),
            filters: None,
        }
    }

    /// How long it has been playing, in seconds.
    pub(crate) const fn age(&self) -> f32 {
        self.time
    }

    /// The frequency of the note.
    #[cfg(test)]
    pub(crate) const fn frequency(&self) -> f32 {
        self.note.frequency
    }

    /// Where the note sits between the speakers.
    #[cfg(test)]
    pub(crate) const fn pan(&self) -> f32 {
        self.note.pan
    }

    /// How loud the voice is now: its volume through the envelope and the release.
    #[cfg(test)]
    pub(crate) fn level(&self) -> f32 {
        let time = self.time.max(0.0);
        self.note.volume * self.note.envelope.level(time) * self.fade(time)
    }

    /// How much there is to lose if the voice stops now: how loud it is or, if it is still waiting or
    /// rising, how loud it is about to be.
    pub(crate) fn worth(&self) -> f32 {
        let Envelope { attack, .. } = self.note.envelope;
        self.note.volume * self.note.envelope.level(self.time.max(attack)) * self.fade(self.time.max(0.0))
    }

    /// What is left of the voice after `time` seconds, if it has been released.
    fn fade(&self, time: f32) -> f32 {
        self.release.map_or(1.0, |(start, length)| (1.0 - (time - start) / length).clamp(0.0, 1.0))
    }

    /// It has not made a sound yet: stopping it now cuts nothing.
    pub(crate) fn is_waiting(&self) -> bool {
        self.time <= 0.0
    }

    /// The volume of the note.
    #[cfg(test)]
    pub(crate) const fn volume(&self) -> f32 {
        self.note.volume
    }

    /// The timbre of the voice.
    pub(crate) const fn timbre(&self) -> Timbre {
        self.note.timbre
    }

    /// The note it plays.
    pub(crate) const fn note(&self) -> Note {
        self.note
    }

    /// Releases the voice: it fades to silence in `seconds` seconds. A second release does not change
    /// the first.
    pub(crate) fn release(&mut self, seconds: f32) {
        if self.release.is_none() {
            self.release = Some((self.time.max(0.0), seconds.max(f32::EPSILON)));
        }
    }

    /// The voice has finished.
    pub(crate) fn is_done(&self) -> bool {
        let released = self.release.is_some_and(|(start, length)| self.time > start + length);
        released || self.time > self.length
    }

    /// The next stereo sample, advancing by `step` seconds.
    pub(crate) fn next(&mut self, step: f32) -> (f32, f32) {
        let time = self.time;
        self.time += step;
        if time < 0.0 {
            return (0.0, 0.0);
        }
        let note = self.note;
        let frequency = note.frequency * note.timbre.bend(time);
        let sample = match note.timbre {
            Timbre::Wind => self.wind(time),
            Timbre::Flute => self.flute(step, frequency),
            Timbre::Jingle => self.jingle(step, frequency),
            Timbre::Cricket => {
                note.timbre.swell(time) * self.partials(step, frequency, note.timbre.partials())
            }
            Timbre::Cicada => self.cicada(step, note.frequency),
            Timbre::Water => self.water(step, time, note.frequency),
            Timbre::Breath => self.breath(step, time, note.frequency),
            Timbre::Paper => self.paper(step, note.frequency),
            tonal => self.partials(step, frequency, tonal.partials()),
        };
        let level = sample * note.volume * note.envelope.level(time) * self.fade(time);
        (level * self.gains.0, level * self.gains.1)
    }

    /// A sum of sine waves at multiples (even non-integer ones) of the frequency: the partials of the
    /// voice's own timbre. A whole multiple follows the phase of the note; any other has its own,
    /// because where the note's turn starts again it is halfway through one of its own.
    fn partials(&mut self, step: f32, frequency: f32, partials: &[(f32, f32)]) -> f32 {
        let turn = frequency * step;
        self.phase = (self.phase + turn).fract();
        let mut sum = 0.0;
        for ((ratio, weight), own) in partials.iter().zip(&mut self.overtones) {
            let phase = if ratio.fract() == 0.0 {
                self.phase * ratio
            } else {
                *own = (*own + turn * ratio).fract();
                *own
            };
            sum += weight * sine(phase);
        }
        sum / self.weights
    }

    /// White noise, between -1 and 1.
    fn white(&mut self) -> f32 {
        f32::from(u16::try_from(self.noise.next_u32() >> 16).unwrap_or(0)) / 32_768.0 - 1.0
    }

    /// A sine wave, its vibrato already in `frequency`, and a wisp of breath.
    fn flute(&mut self, step: f32, frequency: f32) -> f32 {
        let tone = self.partials(step, frequency, Timbre::Flute.partials());
        let white = self.white();
        self.filtered += 0.2 * (white - self.filtered);
        tone + 0.08 * self.filtered
    }

    /// High partials and the hiss of metal: noise without its lows.
    fn jingle(&mut self, step: f32, frequency: f32) -> f32 {
        let ring = self.partials(step, frequency, Timbre::Jingle.partials());
        let white = self.white();
        self.filtered += 0.3 * (white - self.filtered);
        ring + 0.25 * (white - self.filtered)
    }

    /// Noise narrowed between two filters, in rapid pulses like a cicada's tymbals.
    fn cicada(&mut self, step: f32, pulses: f32) -> f32 {
        let white = self.white();
        let (high, low) =
            *self.filters.get_or_insert_with(|| (smoothing(CICADA_HIGH, step), smoothing(CICADA_LOW, step)));
        self.filtered += high * (white - self.filtered);
        self.low += low * (white - self.low);
        self.phase = (self.phase + pulses * step).fract();
        let pulse = sine(self.phase).max(0.0);
        (self.filtered - self.low) * pulse * 3.0
    }

    /// Calm water: noise between a low filter that sways slowly and a floor without rumble, that
    /// laps gently. The rates come from the filter, so two swells never move together.
    fn water(&mut self, step: f32, time: f32, filter: f32) -> f32 {
        let white = self.white();
        let sway = 1.0
            + 0.45 * sine(filter * WATER_SWAY.0 * time)
            + 0.2 * sine(filter * WATER_SWAY.1 * time + 1.3 / TAU);
        self.filtered += (1.0 - exp(-TAU * filter * sway * step)) * (white - self.filtered);
        let (_, floor) = *self.filters.get_or_insert_with(|| (0.0, smoothing(WATER_FLOOR, step)));
        self.low += floor * (self.filtered - self.low);
        let lap = 0.8 + 0.2 * sine(filter * WATER_LAP * time);
        ((self.filtered - self.low) * lap * WATER_GAIN).clamp(-1.0, 1.0)
    }

    /// A bamboo flute: the tone bends up into the note, the breath is heard most at the start, the
    /// vibrato grows late.
    fn breath(&mut self, step: f32, time: f32, frequency: f32) -> f32 {
        let bend = 1.0 - BREATH_BEND * exp(-time / BREATH_BEND_TIME);
        let vibrato = 1.0 + 0.006 * (time / BREATH_VIBRATO_TIME).min(1.0) * sine(4.8 * time);
        let tone = self.partials(step, frequency * bend * vibrato, Timbre::Breath.partials());
        let white = self.white();
        let (high, low) = *self
            .filters
            .get_or_insert_with(|| (smoothing(3.0 * frequency, step), smoothing(0.5 * frequency, step)));
        self.filtered += high * (white - self.filtered);
        self.low += low * (self.filtered - self.low);
        let breath = (self.filtered - self.low) * (0.3 + 0.7 * exp(-time / BREATH_CHIFF));
        0.85 * tone + 0.6 * breath
    }

    /// Paper: high noise, in crackles that change loudness a few hundred times a second.
    fn paper(&mut self, step: f32, from: f32) -> f32 {
        let white = self.white();
        let (low, _) = *self.filters.get_or_insert_with(|| (smoothing(from, step), 0.0));
        self.filtered += low * (white - self.filtered);
        self.phase += PAPER_CRACKLES * step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            let unit = f32::midpoint(self.white(), 1.0);
            self.low = 0.15 + 0.85 * unit * unit;
        }
        0.5 * (white - self.filtered) * self.low
    }

    /// Filtered white noise: the filter opens and closes like a gust.
    fn wind(&mut self, time: f32) -> f32 {
        let white = self.white();
        let opening = 0.02 + 0.08 * sine(0.4 * time).abs();
        self.filtered += opening * (white - self.filtered);
        self.filtered * 3.0
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const RATE: f32 = 48_000.0;

    #[test]
    fn the_exponential_is_within_two_millionths_of_the_true_one() {
        let (mut x, mut worst) = (-30.0_f32, 0.0_f64);
        while x < 0.5 {
            let truth = f64::from(x).exp();
            worst = worst.max((f64::from(exp(x)) - truth).abs() / truth);
            x += 0.000_37;
        }
        assert!(worst < 2e-6, "{worst}");
        assert_eq!(exp(0.0).to_bits(), 1.0_f32.to_bits());
        assert!(exp(-1_000.0) > 0.0 && exp(-1_000.0) < 1e-37, "far below it stops at the smallest power");
    }

    #[test]
    fn the_sine_of_turns_is_within_two_ten_millionths_of_the_true_one() {
        let (mut turns, mut worst) = (-3.0_f32, 0.0_f64);
        while turns < 3.0 {
            let truth = (core::f64::consts::TAU * f64::from(turns)).sin();
            worst = worst.max((f64::from(sine(turns)) - truth).abs());
            turns += 0.000_013;
        }
        assert!(worst < 2e-7, "{worst}");
    }

    pub(crate) const ALL: [Timbre; 17] = [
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
        Timbre::Water,
        Timbre::Drop,
        Timbre::Breath,
        Timbre::Paper,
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

    /// The peak and mean energy of a voice played to the end.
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

    /// How many times the sound crosses zero going up, between `from` and `from + seconds` seconds.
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
            assert!(peak > 0.01 && peak <= 0.5 + 1e-3, "{timbre:?}: peak {peak}");
            assert!(energy > 1e-6, "{timbre:?}");
            assert!(samples < 20_000, "{timbre:?}: {samples}");
        }
    }

    /// How strong the tone at `frequency` hertz is in a second of `samples`, from 0 to 1.
    fn strength(samples: &[f32], frequency: f64) -> f64 {
        let (mut real, mut imaginary) = (0.0, 0.0);
        for (at, sample) in (0_u32..).zip(samples) {
            let turn = core::f64::consts::TAU * frequency * f64::from(at) / f64::from(RATE);
            real += f64::from(*sample) * turn.cos();
            imaginary += f64::from(*sample) * turn.sin();
        }
        2.0 * real.hypot(imaginary) / f64::from(RATE)
    }

    /// A second of a tone of `timbre` at `frequency` hertz, at its full volume in the middle.
    fn second(timbre: Timbre, frequency: f32) -> Vec<f32> {
        let envelope = Envelope { attack: 0.0, hold: 10.0, decay: 1.0 };
        let mut voice = Voice::new(Note { frequency, volume: 1.0, envelope, ..note(timbre) }, 1);
        (0..48_000).map(|_| voice.next(1.0 / RATE).0 * core::f32::consts::SQRT_2).collect()
    }

    #[test]
    fn every_partial_sounds_at_its_own_pitch() {
        for timbre in [Timbre::Pluck, Timbre::Bell, Timbre::Celesta, Timbre::Glass, Timbre::Wood] {
            // Given a second of a tone at 500 Hz
            let samples = second(timbre, 500.0);
            let partials = timbre.partials();
            assert!(partials.len() <= MOST_PARTIALS, "{timbre:?}");
            let weights: f32 = partials.iter().map(|(_, weight)| weight).sum();
            // Then each partial is heard at its ratio, as strong as its weight
            for (ratio, weight) in partials {
                let heard = strength(&samples, 500.0 * f64::from(*ratio));
                let expected = f64::from(weight / weights);
                assert!((heard - expected).abs() < 0.01, "{timbre:?} {ratio}: {heard}, not {expected}");
            }
            // And nothing is heard at the multiples of the note where no partial is
            for multiple in 2..12_u8 {
                if partials.iter().all(|(ratio, _)| (ratio - f32::from(multiple)).abs() > 0.05) {
                    let heard = strength(&samples, 500.0 * f64::from(multiple));
                    assert!(heard < 0.005, "{timbre:?} {multiple}: {heard}");
                }
            }
        }
    }

    #[test]
    fn the_glass_beats() {
        // Given a second of the fūrin at 500 Hz, whose first two partials are 3 Hz apart
        let samples = second(Timbre::Glass, 500.0);
        // Then its fundamental swells and all but falls silent three times
        let tones: Vec<f64> = samples.chunks(480).map(|chunk| strength(chunk, 500.0) * 100.0).collect();
        let quiet = tones.windows(2).filter(|pair| pair[0] >= 0.1 && pair[1] < 0.1).count();
        assert_eq!(quiet, 3, "{tones:?}");
    }

    #[test]
    fn a_chirp_rises_by_half_its_pitch_and_stays_there() {
        let start = crossings(&mut Voice::new(held(Timbre::Chirp), 1), 0.0, 0.01);
        let end = crossings(&mut Voice::new(held(Timbre::Chirp), 1), 0.2, 0.1);
        assert!((4..=5).contains(&start), "about 440 Hz at the start: {start} in 10 ms");
        assert!((65..=67).contains(&end), "then 660 Hz: {end} in 100 ms");
    }

    #[test]
    fn a_cricket_trills_and_a_cicada_pulses() {
        // The trill silences the cricket 28 times per second: each time it is almost silent.
        let mut cricket = Voice::new(held(Timbre::Cricket), 1);
        let levels: Vec<f32> = (0..4_800).map(|_| cricket.next(1.0 / RATE).0.abs()).collect();
        let quiet = levels.chunks(48).filter(|chunk| chunk.iter().all(|level| *level < 0.02)).count();
        assert!((2..=40).contains(&quiet), "{quiet}");
        let mut cicada = Voice::new(Note { frequency: 200.0, ..held(Timbre::Cicada) }, 3);
        let levels: Vec<f32> = (0..4_800).map(|_| cicada.next(1.0 / RATE).0.abs()).collect();
        let silent = levels.iter().filter(|level| **level < 1e-6).count();
        assert!(silent > 1_500 && silent < 3_300, "silent between one pulse and the next: {silent}");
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
        assert!(peaks[1] < peaks[0] * 0.6, "fades: {peaks:?}");
        voice.next(1.0 / RATE);
        assert!(voice.is_done(), "silent after a tenth of a second, not after five");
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
