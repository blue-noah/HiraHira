//! The synthesiser: mixes the season's music, effects and ambient sounds, adds a light echo
//! and limits the volume. On the title screen it plays the pond instead of the music and the
//! ambience, until the game starts and the one fades into the other (ADR 0029).

use hirahira_core::Rules;
use hirahira_game::GustPace;
use hirahira_garden::Sound;

use crate::ambience::Nature;
use crate::cue::Cue;
use crate::music::Music;
use crate::notes::frequency;
use crate::pond::Pond;
use crate::season::{SeasonSound, Voicing};
use crate::voice::{Envelope, Note, Timbre, Voice};

/// The most voices that play together, for music and effects: enough for a chain of sixteen links in
/// winter, whose celestas ring for six seconds, over the music.
const VOICES: usize = 64;
/// The ambience voices: kept apart, so the ambience never steals a voice from the music. The pond
/// needs the most: its swells of water, a koi and a distant drop.
const AMBIENT_VOICES: usize = 10;
/// In how many seconds the pad and ambience of the ending season fade: as long as the background.
const SEASON_FADE: f32 = 2.0;
/// In how many seconds the ambience falls silent when it is switched off.
const AMBIENCE_FADE: f32 = 0.5;
/// The sleigh bells: how many rings in one shake and at what frequencies, in hertz.
const JINGLES: usize = 6;
const JINGLE_PITCHES: [f32; 6] = [2_350.0, 2_780.0, 3_310.0, 3_920.0, 4_650.0, 5_400.0];
/// The echo delay, in seconds.
const ECHO_DELAY: f32 = 0.37;
const ECHO_FEEDBACK: f32 = 0.35;
const ECHO_MIX: f32 = 0.3;
const MASTER: f32 = 0.8;
/// The rates of the audio outputs, in samples per second. Beyond the highest, a step would be lost in
/// the rounding of the seconds a long note counts.
const RATES: (u32, u32) = (8_000, 768_000);
/// In how many seconds the master volume goes from silence to full: a jump would click.
const VOLUME_RAMP: f32 = 0.015;
/// The drops of the petals of the title screen: the scale degree of each petal, from the first,
/// where it sits between the speakers, and how loud.
const PLIP_DEGREES: [i32; 4] = [8, 7, 6, 5];
const PLIP_PANS: [f32; 4] = [-0.15, 0.0, 0.15, 0.05];
const PLIP_VOLUME: f32 = 0.026;
/// A drop closer than this to the last one is not played, and one closer than the calm is softer:
/// a sweep of the pointer, or keys pressed in a hurry, never rattle.
const PLIP_GAP: f32 = 0.07;
const PLIP_CALM: f32 = 0.3;
/// How loud the koto of a confirmed petal is, the paper of the settings and the drop of a small
/// petal.
const CONFIRM_VOLUME: f32 = 0.021;
const RUSTLE_VOLUME: f32 = 0.05;
const SPLASH_VOLUME: f32 = 0.014;
/// How long the koto of a confirmed petal rings, in seconds.
const CONFIRM_RING: f32 = 0.5;
/// A season in the high scores: the degrees of the koto's rising phrase, how far apart its notes
/// are, in seconds, and how loud: softer than the koto of a confirmation, since it has four notes.
const HONOUR_DEGREES: [i32; 4] = [0, 2, 4, 7];
const HONOUR_STEP: f32 = 0.16;
const HONOUR_VOLUME: f32 = 0.011;
/// The pluck of a letter of the initials: from this degree upwards, one per letter, through two
/// octaves of the scale; how loud and how long it rings.
const LETTER_DEGREE: i32 = 7;
const LETTER_DEGREES: u8 = 14;
const LETTER_VOLUME: f32 = 0.022;
const LETTER_RING: f32 = 0.09;
/// The start of the game: the pond's music fades in as long as the title screen takes to dissolve,
/// its water a little longer; the game's first chord comes after a second, while they fade.
const LEAVE_FADE: f32 = 1.9;
const WATER_FADE: f32 = 2.5;
const MUSIC_AFTER: f32 = 1.0;
/// The swell of the start: a soft chord and a breath of water that rise with the dissolve.
const SWELL: Envelope = Envelope { attack: 0.9, hold: 0.3, decay: 0.5 };
const SWELL_VOLUME: f32 = 0.026;

/// The notes of a clear (ADR 0032): at most so many, never closer than so many ticks, as soft as
/// this part of the season's bloom voicing, and spread so far across the stereo field.
const BLOOM_NOTES: i32 = 4;
const BLOOM_GAP_TICKS: u16 = 4;
const BLOOM_SOFTER: f32 = 0.75;
const BLOOM_PAN: f32 = 0.3;

/// Where the player is: the music and the ambience depend on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The title screen: the pond, its water and its slow music (ADR 0028, 0029).
    Pond,
    /// The game: the season's music and ambient sounds.
    Garden,
}

/// Produces the game's samples. Reserves its memory on creation and then never allocates again: it
/// can run in the audio thread.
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
    /// The volume of the last sample, on its way to `volume`; none before the first sample.
    gain: Option<f32>,
    seed: u32,
    /// The pond, while the title screen is shown.
    pond: Option<Pond>,
    /// The seconds since the last drop of a petal, up to the calm.
    since_plip: f32,
}

impl Synth {
    /// A synthesiser at `sample_rate` samples per second, with the music and ambience of
    /// season `season`: the one the game starts with.
    #[must_use]
    pub fn new(sample_rate: u32, seed: u32, season: Sound) -> Self {
        #[allow(clippy::cast_precision_loss, reason = "whole numbers this small are exact")]
        let rate = sample_rate.clamp(RATES.0, RATES.1) as f32;
        let echo = (rate * ECHO_DELAY).round();
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "positive and short delay"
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
            gain: None,
            seed: seed | 1,
            pond: None,
            since_plip: PLIP_CALM,
        }
    }

    /// The same synthesiser, starting in `place`: on the pond it plays the pond's water and music,
    /// in the key and with the timbres of its season, until [`Cue::Leave`].
    #[must_use]
    pub fn at(mut self, place: Place) -> Self {
        self.pond = (place == Place::Pond).then(|| Pond::new(self.seed.rotate_left(8)));
        self
    }

    /// Where the player is.
    #[must_use]
    pub const fn place(&self) -> Place {
        if self.pond.is_some() { Place::Pond } else { Place::Garden }
    }

    /// The master volume, from 0 (muted) to 1. It gets there in a few hundredths of a second, so that
    /// nothing clicks; a synthesiser that has not played yet starts there.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
    }

    /// Turns the ambient sounds on or off. When off, those playing fade quickly.
    pub fn set_ambience(&mut self, on: bool) {
        self.ambience = on;
        if !on {
            self.fade_ambience(AMBIENCE_FADE);
        }
    }

    /// The ambient sounds fade in `seconds` seconds, and those still waiting never start.
    fn fade_ambience(&mut self, seconds: f32) {
        fade(&mut self.ambient, seconds);
    }

    /// Plays the cue, with the timbres of the current season.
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
            Cue::Bloom { chain, cells } => self.bloom(chain, cells),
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
            Cue::RareBorn => self.phrase(Timbre::Bell, [12, 17], (0.06, 0.6), 0.09),
            Cue::RareGathered => self.phrase(Timbre::Pluck, [10, 12, 15, 17], (0.09, 0.5), 0.07),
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
            Cue::Choose(petal) => self.plip(petal),
            Cue::Confirm => {
                for (degree, volume, delay) in [(3, 0.7, 0.0), (5, 1.0, 0.03)] {
                    self.play(Note {
                        timbre: Timbre::Pluck,
                        frequency: frequency(key.degree(degree)),
                        volume: CONFIRM_VOLUME * volume,
                        pan: 0.0,
                        envelope: Envelope::struck(CONFIRM_RING),
                        delay,
                    });
                }
            }
            Cue::Rustle => {
                for (from, delay) in [(2_400.0, 0.0), (3_200.0, 0.11)] {
                    self.play(Note {
                        timbre: Timbre::Paper,
                        frequency: from,
                        volume: RUSTLE_VOLUME,
                        pan: 0.1,
                        envelope: Envelope { attack: 0.05, hold: 0.1, decay: 0.08 },
                        delay,
                    });
                }
            }
            Cue::Splash(pan) => self.splash(pan),
            Cue::Leave => self.leave_pond(),
            Cue::Return(season) => self.return_to_pond(season),
            Cue::Honour => self.honour(),
            Cue::Letter(letter) => self.play(Note {
                timbre: Timbre::Pluck,
                frequency: frequency(key.degree(LETTER_DEGREE + i32::from(letter % LETTER_DEGREES))),
                volume: LETTER_VOLUME,
                pan: 0.0,
                envelope: Envelope::struck(LETTER_RING),
                delay: 0.0,
            }),
        }
    }

    /// The wind carries a group away: as each blossom bursts in the cascade (ADR 0032), a soft
    /// note, each a step higher, from left to right. Each link of the chain climbs a little. Notes
    /// closer than [`BLOOM_GAP_TICKS`] to the last one are not played, and no more than
    /// [`BLOOM_NOTES`]: a large group never rattles.
    fn bloom(&mut self, chain: u8, cells: u8) {
        let sound = self.music.sound();
        let start = 5 + 2 * i32::from(chain.clamp(1, 8) - 1);
        let pace = GustPace::of(Rules::default().timing.clear_ticks);
        let count = u16::from(cells.max(1));
        let mut last: Option<u16> = None;
        let mut notes = 0;
        for (order, tick) in (0_u16..).zip(pace.moments(count)) {
            if notes == BLOOM_NOTES || last.is_some_and(|last| tick < last + BLOOM_GAP_TICKS) {
                continue;
            }
            last = Some(tick);
            let pan = BLOOM_PAN * (2.0 * f32::from(order) / f32::from((count - 1).max(1)) - 1.0);
            let note = voiced(sound.bloom, frequency(sound.key.degree(start + notes)), pan, seconds(tick));
            self.play(Note { volume: note.volume * BLOOM_SOFTER, ..note });
            notes += 1;
        }
        if sound.jingles {
            self.jingle(0.03, -0.4, 0.4);
        }
    }

    /// The degrees of the key one after the other, `step` seconds apart, at this volume and with this
    /// ring in seconds.
    fn phrase<const N: usize>(
        &mut self,
        timbre: Timbre,
        degrees: [i32; N],
        (volume, ring): (f32, f32),
        step: f32,
    ) {
        let key = self.music.sound().key;
        for (order, degree) in (0_u8..).zip(degrees) {
            self.play(Note {
                timbre,
                frequency: frequency(key.degree(degree)),
                volume,
                pan: 0.0,
                envelope: Envelope::struck(ring),
                delay: step * f32::from(order),
            });
        }
    }

    /// A season has entered the high scores: the paper unrolls, and the koto climbs the season's
    /// chord to its octave, more softly than the koto of a confirmation.
    fn honour(&mut self) {
        self.cue(Cue::Rustle);
        let key = self.music.sound().key;
        for (step, degree) in (0_u8..).zip(HONOUR_DEGREES) {
            self.play(Note {
                timbre: Timbre::Pluck,
                frequency: frequency(key.degree(degree)),
                volume: HONOUR_VOLUME,
                pan: 0.0,
                envelope: Envelope::struck(CONFIRM_RING),
                delay: HONOUR_STEP * f32::from(step),
            });
        }
    }

    /// Another petal is chosen: a drop with its own pitch. Drops too close together are softer,
    /// or not played at all.
    fn plip(&mut self, petal: u8) {
        if self.since_plip < PLIP_GAP {
            return;
        }
        let calm = self.since_plip / PLIP_CALM;
        self.since_plip = 0.0;
        let petal = usize::from(petal).min(PLIP_DEGREES.len() - 1);
        let key = self.music.sound().key;
        self.play(Note {
            timbre: Timbre::Drop,
            frequency: frequency(key.degree(PLIP_DEGREES[petal])),
            volume: PLIP_VOLUME * (0.4 + 0.6 * calm),
            pan: PLIP_PANS[petal],
            envelope: Envelope::struck(0.07),
            delay: 0.0,
        });
    }

    /// A small petal touches the water: a light, high drop, never twice the same, and sometimes a
    /// second, smaller one.
    fn splash(&mut self, pan: f32) {
        let pitch = 1_100.0 + f32::from(u16::try_from(self.random() % 600).unwrap_or(0));
        let drop = Note {
            timbre: Timbre::Drop,
            frequency: pitch,
            volume: SPLASH_VOLUME,
            pan: pan.clamp(-1.0, 1.0) * 0.8,
            envelope: Envelope::struck(0.05),
            delay: 0.0,
        };
        self.play(drop);
        if self.random().is_multiple_of(2) {
            let delay = 0.06 + f32::from(u8::try_from(self.random() % 7).unwrap_or(0)) / 100.0;
            self.play(Note { frequency: pitch * 1.25, volume: SPLASH_VOLUME * 0.6, delay, ..drop });
        }
    }

    /// The game starts: the pond fades while a soft chord and a breath of water rise with the
    /// dissolve; the season's music comes in with its first chord a second later, and its ambience
    /// after its usual wait. Nothing stops at once, so nothing clicks. In the game it does nothing.
    fn leave_pond(&mut self) {
        if self.pond.take().is_none() {
            return;
        }
        self.voices.iter_mut().flatten().for_each(|voice| voice.release(LEAVE_FADE));
        self.fade_ambience(WATER_FADE);
        let sound = self.music.sound();
        for (degree, pan) in [(0, -0.4), (2, -0.1), (4, 0.1), (5, 0.4)] {
            self.play(Note {
                timbre: Timbre::Pad,
                frequency: frequency(sound.key.degree(degree)),
                volume: SWELL_VOLUME,
                pan,
                envelope: SWELL,
                delay: 0.0,
            });
        }
        self.play(Note {
            timbre: Timbre::Water,
            frequency: 900.0,
            volume: 2.0 * SWELL_VOLUME,
            pan: 0.0,
            envelope: SWELL,
            delay: 0.0,
        });
        self.music.wait(MUSIC_AFTER);
        self.nature.set(sound.ambience);
    }

    /// The game is over and the pond comes back, in season `season`: the game's music fades as the
    /// pond's did when the game started, and its ambience with it, while the water rises. Nothing
    /// stops at once here either. On the pond only its season changes.
    fn return_to_pond(&mut self, season: Sound) {
        if self.pond.is_some() {
            self.change_season(season);
            return;
        }
        fade(&mut self.voices, LEAVE_FADE);
        self.fade_ambience(WATER_FADE);
        self.music.set_season(season);
        self.pond = Some(Pond::new(self.random()));
    }

    /// The season changes: the old pad and ambience fade while the new chord comes in. On the pond
    /// only its key and timbres change, for its music and for the game that will follow.
    fn change_season(&mut self, season: Sound) {
        for voice in self.voices.iter_mut().flatten().filter(|voice| voice.timbre() == Timbre::Pad) {
            voice.release(SEASON_FADE);
        }
        self.music.set_season(season);
        let sound = self.music.sound();
        self.nature.set(sound.ambience);
        if self.pond.is_some() {
            return;
        }
        self.fade_ambience(SEASON_FADE);
        for degree in [0, 2, 4] {
            self.play(voiced(sound.chord, frequency(sound.key.degree(degree)), 0.0, 0.0));
        }
        if sound.jingles {
            self.jingle(0.035, -0.8, 0.8);
        }
    }

    /// A shake of sleigh bells: high rings a few hundredths of a second apart, which
    /// cross the stereo field from `from` to `to`.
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

    /// Fills `out` with interleaved samples for `channels` channels: left and right in the first
    /// two, their mean if there is only one channel, silence in the others.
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
        self.since_plip = (self.since_plip + step).min(PLIP_CALM);
        let sound = self.music.sound();
        if let Some(pond) = &mut self.pond {
            let (music, water) = pond.advance(step, sound);
            self.music_and_ambience(&music, &water);
        } else {
            let (music, ambient) = (self.music.advance(step), self.nature.advance(step));
            self.music_and_ambience(&music, &ambient);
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
        // The echo bounces from one side to the other.
        self.echo[self.echo_at] = (left + echo_right * ECHO_FEEDBACK, right + echo_left * ECHO_FEEDBACK);
        self.echo_at = (self.echo_at + 1) % self.echo.len();
        let gain = MASTER * self.ramp();
        (soft_clip((left + ECHO_MIX * echo_left) * gain), soft_clip((right + ECHO_MIX * echo_right) * gain))
    }

    /// The volume of the next sample: a step closer to the master volume.
    fn ramp(&mut self) -> f32 {
        let most = self.step / VOLUME_RAMP;
        let gain = self.gain.map_or(self.volume, |gain| gain + (self.volume - gain).clamp(-most, most));
        self.gain = Some(gain);
        gain
    }

    /// Plays the notes of the music and, if it is on, those of the ambience.
    fn music_and_ambience(&mut self, music: &[Option<Note>], ambient: &[Option<Note>]) {
        for note in music.iter().flatten() {
            self.play(*note);
        }
        if self.ambience {
            for note in ambient.iter().flatten() {
                self.play_ambient(*note);
            }
        }
    }

    /// Puts the note in a free voice, or in place of the one that is missed least.
    fn play(&mut self, note: Note) {
        let voice = Voice::new(note, self.random());
        let slot = self.voices.iter().position(Option::is_none).unwrap_or_else(|| quietest(&self.voices));
        self.voices[slot] = Some(voice);
    }

    /// Like [`Synth::play`], among the ambience voices.
    fn play_ambient(&mut self, note: Note) {
        let voice = Voice::new(note, self.random());
        let slot = self.ambient.iter().position(Option::is_none).unwrap_or_else(|| quietest(&self.ambient));
        self.ambient[slot] = Some(voice);
    }

    /// The notes the voices for music and effects are playing: after a cue on a new synthesiser,
    /// the notes of that cue ([`crate::export`]).
    pub(crate) fn notes(&self) -> impl Iterator<Item = Note> + '_ {
        self.voices.iter().flatten().map(Voice::note)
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

/// The voice with the least to lose ([`Voice::worth`]); among equals, the one that has been playing the
/// longest.
fn quietest(voices: &[Option<Voice>]) -> usize {
    let missed = |voice: &Option<Voice>| voice.map_or((0.0, 0.0), |voice| (voice.worth(), -voice.age()));
    voices
        .iter()
        .map(missed)
        .enumerate()
        .min_by(|(_, first), (_, second)| first.0.total_cmp(&second.0).then(first.1.total_cmp(&second.1)))
        .map_or(0, |(index, _)| index)
}

/// The voices fade to silence in `seconds` seconds; those still waiting never start.
fn fade(voices: &mut [Option<Voice>], seconds: f32) {
    for slot in voices {
        if slot.is_some_and(|voice| voice.is_waiting()) {
            *slot = None;
        }
        if let Some(voice) = slot {
            voice.release(seconds);
        }
    }
}

/// A note played this way.
const fn voiced(voicing: Voicing, frequency: f32, pan: f32, delay: f32) -> Note {
    Note { timbre: voicing.timbre, frequency, volume: voicing.volume, pan, envelope: voicing.envelope, delay }
}

/// The seconds of `ticks` game ticks.
fn seconds(ticks: u16) -> f32 {
    f32::from(ticks) / 60.0
}

/// Saturates softly instead of clipping: stays between -1 and 1.
fn soft_clip(sample: f32) -> f32 {
    let sample = sample.clamp(-3.0, 3.0);
    sample * (27.0 + sample * sample) / (27.0 + 9.0 * sample * sample)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::Music;
    use crate::season::tests::SEASONS;

    const RATE: u32 = 48_000;

    /// Peak and energy of `seconds` seconds in stereo.
    fn listen(synth: &mut Synth, seconds: f32) -> (f32, f32) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "short durations")]
        let mut out = vec![0.0; (seconds * 48_000.0) as usize * 2];
        synth.render(&mut out, 2);
        let peak = out.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        let energy = out.iter().map(|sample| sample * sample).sum::<f32>();
        (peak, energy)
    }

    fn quiet() -> Synth {
        let mut synth = Synth::new(RATE, 3, Sound::Spring);
        // First an opening chord: let it finish.
        listen(&mut synth, 0.01);
        synth.voices.fill(None);
        synth
    }

    #[test]
    fn the_music_starts_by_itself_and_stays_within_range() {
        let mut synth = Synth::new(RATE, 3, Sound::Spring);
        let (peak, energy) = listen(&mut synth, 6.0);
        assert!(peak > 0.01 && peak < 1.0, "peak {peak}");
        assert!(energy > 1.0);
    }

    #[test]
    fn every_cue_makes_a_sound() {
        let cues = [
            Cue::Shift,
            Cue::Turn,
            Cue::Land,
            Cue::Bloom { chain: 1, cells: 4 },
            Cue::Bloom { chain: 9, cells: 4 },
            Cue::Frost,
            Cue::RareBorn,
            Cue::RareGathered,
            Cue::Gust,
            Cue::Season(Sound::Winter),
        ];
        for cue in cues {
            let mut synth = quiet();
            synth.cue(cue);
            assert!(synth.sounding() > 0, "{cue:?}");
            let (peak, _) = listen(&mut synth, 0.3);
            assert!(peak > 0.005, "{cue:?}: peak {peak}");
        }
    }

    #[test]
    fn longer_chains_ring_higher() {
        let highest = |chain| {
            let mut synth = quiet();
            synth.cue(Cue::Bloom { chain, cells: 4 });
            synth.voices.iter().flatten().map(Voice::frequency).fold(0.0_f32, f32::max)
        };
        assert!(highest(2) > highest(1));
        assert!((highest(8) - highest(12)).abs() < 1e-3, "beyond the eighth link it climbs no further");
    }

    /// The notes of a clear of `cells` cells in spring, without bells: when each starts, in
    /// seconds, its pitch and where it sits between the speakers.
    fn bloom_notes(cells: u8) -> Vec<(f32, f32, f32)> {
        let mut synth = quiet();
        synth.cue(Cue::Bloom { chain: 1, cells });
        let mut notes: Vec<(f32, f32, f32)> = synth
            .voices
            .iter()
            .flatten()
            .map(|voice| (-voice.age(), voice.frequency(), voice.pan()))
            .collect();
        notes.sort_by(|left, right| left.0.total_cmp(&right.0));
        notes
    }

    #[test]
    fn each_blossom_of_a_small_clear_sounds_a_soft_note_as_it_bursts() {
        // Given a clear of four blossoms, when its cue sounds,
        let notes = bloom_notes(4);
        // then there is one note per blossom, at the moments of the cascade,
        let pace = GustPace::of(Rules::default().timing.clear_ticks);
        let moments: Vec<f32> = pace.moments(4).map(seconds).collect();
        assert_eq!(notes.len(), 4);
        for ((start, _, _), moment) in notes.iter().zip(&moments) {
            assert!((start - moment).abs() < 1e-4, "{notes:?} {moments:?}");
        }
        // each a step higher than the last, from left to right.
        assert!(notes.windows(2).all(|pair| pair[1].1 > pair[0].1 && pair[1].2 > pair[0].2), "{notes:?}");
        assert!((notes[0].2 + BLOOM_PAN).abs() < 1e-4 && (notes[3].2 - BLOOM_PAN).abs() < 1e-4);
    }

    #[test]
    fn a_large_clear_never_rattles() {
        // Given clears from one cell to the whole field, the notes are at most four and never
        // closer than the gap.
        for cells in 1..=78 {
            let notes = bloom_notes(cells);
            assert!(!notes.is_empty() && notes.len() <= 4, "{cells}: {notes:?}");
            let gap = seconds(BLOOM_GAP_TICKS) - 1e-4;
            assert!(notes.windows(2).all(|pair| pair[1].0 - pair[0].0 >= gap), "{cells}: {notes:?}");
        }
    }

    #[test]
    fn the_notes_of_a_clear_are_softer_than_the_old_three_note_bloom() {
        // The bloom before the cascade: three notes of the season's voicing, 0.09 s apart.
        let old = |season| {
            let mut synth = quiet_in(season);
            let sound = synth.music.sound();
            for (index, pan) in [-0.3, 0.0, 0.3].into_iter().enumerate() {
                let step = u8::try_from(index).unwrap();
                let pitch = frequency(sound.key.degree(5 + i32::from(step)));
                synth.play(voiced(sound.bloom, pitch, pan, 0.09 * f32::from(step)));
            }
            listen(&mut synth, 1.5)
        };
        for season in SEASONS {
            let (old_peak, old_energy) = old(season);
            for cells in [4, 6, 9, 16, 40] {
                let mut synth = quiet_in(season);
                synth.cue(Cue::Bloom { chain: 1, cells });
                synth.voices.iter_mut().for_each(|voice| {
                    if voice.as_ref().is_some_and(|voice| voice.timbre() == Timbre::Jingle) {
                        *voice = None;
                    }
                });
                let (peak, energy) = listen(&mut synth, 1.5);
                assert!(peak <= old_peak, "{season:?} {cells}: peak {peak} > {old_peak}");
                assert!(energy <= old_energy, "{season:?} {cells}: energy {energy} > {old_energy}");
            }
        }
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
        assert!(synth.voices.iter().all(Option::is_none), "no chord: the season has not changed");
    }

    /// A quiet synthesiser, already in the given season.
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
            for cue in
                [Cue::Bloom { chain: 2, cells: 4 }, Cue::Gust, Cue::Season(season), Cue::Land, Cue::Shift]
            {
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
            synth.cue(Cue::Bloom { chain: 1, cells: 4 });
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
        assert_eq!(pads(&synth), 6, "for a little while they play together");
        listen(&mut synth, SEASON_FADE);
        assert_eq!(pads(&synth), 3, "then only winter remains");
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

    /// How many ambience voices appeared in `seconds` seconds, looking every tenth.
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
        assert!(ambient_heard(&mut synth, 30) > 0, "the little birds of spring");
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
        assert_eq!(synth.ambient.iter().flatten().count(), 0, "the little birds fade with the spring");
        let mut cicadas = 0;
        while cicadas == 0 {
            listen(&mut synth, 0.5);
            cicadas = synth.ambient.iter().flatten().filter(|voice| voice.timbre() == Timbre::Cicada).count();
        }
        assert_eq!(synth.ambient.iter().flatten().count(), cicadas, "in summer only cicadas");
        synth.set_ambience(false);
        listen(&mut synth, AMBIENCE_FADE + 0.01);
        assert_eq!(synth.ambient.iter().flatten().count(), 0, "switched off, it falls silent quickly");
        assert_eq!(ambient_heard(&mut synth, 60), 0, "and does not come back");
        synth.set_ambience(true);
        assert!(ambient_heard(&mut synth, 60) > 0, "switched on again, it comes back");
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

    /// The mean volume of a season's music, in decibels, without ambience.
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
        synth.cue(Cue::Bloom { chain: 3, cells: 4 });
        assert_eq!(listen(&mut synth, 1.0), (0.0, 0.0));
        synth.set_volume(7.0);
        assert!((synth.volume - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn too_many_sounds_as_loud_replace_the_oldest() {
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
        assert!(oldest_left < 64.0 * 0.001 + youngest, "the oldest has been replaced");
    }

    #[test]
    fn too_many_sounds_replace_the_one_that_is_missed_least() {
        // Given every voice taken: a long chord, the oldest, a note about to end, and notes just struck
        // or still waiting, which cannot be heard yet
        let mut synth = quiet();
        let held = Envelope { attack: 0.01, hold: 60.0, decay: 1.0 };
        let struck = Note { envelope: held, volume: 0.1, ..crate::voice::tests::note(Timbre::Pad) };
        synth.play(Note { frequency: 100.0, ..struck });
        listen(&mut synth, 0.1);
        synth.play(Note { frequency: 200.0, envelope: Envelope::struck(0.1), ..struck });
        listen(&mut synth, 0.3);
        for index in 2..VOICES {
            synth.play(Note { delay: if index % 2 == 0 { 0.0 } else { 0.5 }, ..struck });
        }
        assert_eq!(synth.sounding(), VOICES);
        // When another one comes
        synth.play(Note { frequency: 300.0, ..struck });
        // Then it takes the place of the note about to end
        let playing =
            |pitch: f32| synth.voices.iter().flatten().any(|voice| (voice.frequency() - pitch).abs() < 1e-3);
        assert!(playing(100.0) && !playing(200.0) && playing(300.0));
        assert_eq!(synth.sounding(), VOICES);
    }

    #[test]
    fn the_volume_glides_without_a_jump() {
        // Given a synthesiser that plays a steady chord
        let mut synth = Synth::new(RATE, 3, Sound::Spring);
        let usual = largest_jump(&render(&mut synth, 3.0));
        for volume in [0.0, 1.0, 0.25] {
            // When the volume changes
            synth.set_volume(volume);
            // Then no sample is further from the last than the ramp and the music themselves go
            let jump = largest_jump(&render(&mut synth, 0.05));
            assert!(jump < 1.5 * usual, "{volume}: {jump} {usual}");
            // And after the ramp the volume is exactly the one asked for
            assert_eq!(synth.gain, Some(volume));
        }
        synth.set_volume(0.0);
        render(&mut synth, VOLUME_RAMP + 0.001);
        assert_eq!(listen(&mut synth, 0.5), (0.0, 0.0), "muted, there is nothing at all");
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
        assert!(peak > 1e-4, "the echo is heard: {peak}");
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
    fn the_step_is_the_one_of_the_output() {
        for (rate, exact) in
            [(44_100, 44_100.0), (96_000, 96_000.0), (192_000, 192_000.0), (384_000, 384_000.0)]
        {
            assert_eq!(Synth::new(rate, 1, Sound::Spring).step.to_bits(), (1.0_f32 / exact).to_bits());
        }
        // Only what no output has is clamped
        assert_eq!(Synth::new(1, 1, Sound::Spring).step.to_bits(), (1.0_f32 / 8_000.0).to_bits());
        let fastest = Synth::new(u32::MAX, 1, Sound::Spring).step;
        assert_eq!(fastest.to_bits(), (1.0_f32 / 768_000.0).to_bits());
        // And even there the seconds of the longest note, half a minute of the pond's drone, go on
        assert!(30.0 + fastest > 30.0);
    }

    #[test]
    fn a_sound_has_the_same_pitch_at_every_rate() {
        for rate in [44_100_u32, 48_000, 96_000, 192_000, 384_000] {
            // Given a tone at 440 Hz and nothing else
            let mut synth = Synth::new(rate, 3, Sound::Spring);
            synth.music.wait(1.0e6);
            synth.set_ambience(false);
            let held = Envelope { attack: 0.001, hold: 1.0, decay: 0.1 };
            synth.play(Note { envelope: held, ..crate::voice::tests::note(Timbre::Pluck) });
            // Then in a quarter of a second of the output, before the echo, it rises 110 times
            let mut out = vec![0.0; usize::try_from(rate / 4).unwrap()];
            synth.render(&mut out, 1);
            let rises = out.windows(2).filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0).count();
            assert!((109..=111).contains(&rises), "{rate}: {rises}");
        }
    }

    /// Renders `seconds` seconds in stereo.
    fn render(synth: &mut Synth, seconds: f32) -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "short durations")]
        let mut out = vec![0.0; (seconds * 48_000.0) as usize * 2];
        synth.render(&mut out, 2);
        out
    }

    /// The peak and the RMS level of `samples`, in decibels below full scale.
    fn levels(samples: &[f32]) -> (f32, f32) {
        let peak = samples.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        let count = f32::from(u16::try_from(samples.len() / 1_000).unwrap()) * 1_000.0;
        let rms = (samples.iter().map(|sample| sample * sample).sum::<f32>() / count).sqrt();
        (20.0 * peak.log10(), 20.0 * rms.log10())
    }

    /// What a cue alone sounds like in `season`, over a second: no music, no ambience.
    fn effect(season: Sound, cue: Cue) -> (f32, f32) {
        let mut synth = quiet_in(season);
        synth.music.wait(1.0e6);
        synth.set_ambience(false);
        synth.echo.fill((0.0, 0.0));
        synth.cue(cue);
        levels(&render(&mut synth, 1.0))
    }

    #[test]
    fn the_title_effects_are_softer_than_the_games() {
        for season in SEASONS {
            // Given the game's shift, its softest and most frequent sound, and its landing
            let shift = effect(season, Cue::Shift);
            let land = effect(season, Cue::Land);
            // Then the drops of the petals and the paper of the settings are softer than the shift,
            // in peak and in RMS
            for cue in [
                Cue::Choose(0),
                Cue::Choose(1),
                Cue::Choose(2),
                Cue::Choose(3),
                Cue::Splash(0.0),
                Cue::Rustle,
                Cue::Letter(0),
                Cue::Letter(27),
            ] {
                let (peak, rms) = effect(season, cue);
                assert!(peak < shift.0 && rms < shift.1, "{season:?} {cue:?}: {peak} {rms} {shift:?}");
            }
            // And the koto of a confirmation, and the phrase of a season in the high scores, are
            // softer than the landing
            for cue in [Cue::Confirm, Cue::Honour] {
                let (peak, rms) = effect(season, cue);
                assert!(peak < land.0 && rms < land.1, "{season:?} {cue:?}: {peak} {rms} {land:?}");
            }
        }
    }

    #[test]
    fn the_pond_is_much_quieter_than_the_garden() {
        for season in SEASONS {
            // Given twenty seconds of the pond and of the game, in the same season
            let pond = levels(&render_at(&mut Synth::new(8_000, 7, season).at(Place::Pond), 8_000, 20.0));
            let garden = levels(&render_at(&mut Synth::new(8_000, 7, season), 8_000, 20.0));
            // Then the pond is softer by several decibels, in peak and in RMS
            assert!(pond.0 < garden.0 - 3.0, "{season:?}: peak {pond:?} {garden:?}");
            assert!(pond.1 < garden.1 - 6.0, "{season:?}: rms {pond:?} {garden:?}");
        }
    }

    /// Renders `seconds` seconds in stereo at `rate` samples per second.
    fn render_at(synth: &mut Synth, rate: u16, seconds: f32) -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "short durations")]
        let mut out = vec![0.0; (seconds * f32::from(rate)) as usize * 2];
        synth.render(&mut out, 2);
        out
    }

    /// The timbres heard in `seconds` seconds, looking every twentieth: every sound of the pond
    /// lasts longer than that.
    fn timbres_heard(synth: &mut Synth, seconds: u16) -> Vec<Timbre> {
        let mut heard = Vec::new();
        for _ in 0..seconds * 20 {
            render_at(synth, 8_000, 0.05);
            for voice in synth.voices.iter().chain(synth.ambient.iter()).flatten() {
                if !heard.contains(&voice.timbre()) {
                    heard.push(voice.timbre());
                }
            }
        }
        heard
    }

    #[test]
    fn on_the_pond_water_and_slow_music_play_instead_of_the_game() {
        // Given a synthesiser that starts on the pond, in spring
        let mut synth = Synth::new(8_000, 3, Sound::Spring).at(Place::Pond);
        assert_eq!(synth.place(), Place::Pond);
        // When half a minute passes
        let heard = timbres_heard(&mut synth, 30);
        // Then water, the koto, the bamboo flute, the drone and a koi are heard
        for timbre in [Timbre::Water, Timbre::Pluck, Timbre::Breath, Timbre::Pad, Timbre::Drop] {
            assert!(heard.contains(&timbre), "{timbre:?} in {heard:?}");
        }
        // And neither the game's music nor its little birds: they wait for the game
        assert_eq!(synth.music, Music::new(Sound::Spring, 3));
        assert!(!heard.contains(&Timbre::Chirp));
        // And a synthesiser that starts in the garden plays the game at once
        let garden = Synth::new(8_000, 3, Sound::Spring).at(Place::Garden);
        assert_eq!(garden.place(), Place::Garden);
    }

    #[test]
    fn the_pond_rings_no_bells_and_takes_the_season_of_the_game() {
        for season in SEASONS {
            // Given the pond in a season, for half a minute
            let mut synth = Synth::new(8_000, 5, season).at(Place::Pond);
            let heard = timbres_heard(&mut synth, 30);
            // Then no bell ever rings, and its plucked notes have the season's timbre
            assert!(!heard.contains(&Timbre::Bell) && !heard.contains(&Timbre::Jingle), "{season:?}");
            assert!(heard.contains(&SeasonSound::of(season).melody.timbre), "{season:?}");
            // And only winter has the celesta
            assert_eq!(heard.contains(&Timbre::Celesta), season == Sound::Winter, "{season:?}");
        }
    }

    #[test]
    fn a_new_arena_retunes_the_pond_without_a_chord() {
        // Given the pond in spring, with its drone
        let mut synth = Synth::new(RATE, 3, Sound::Spring).at(Place::Pond);
        listen(&mut synth, 1.0);
        let before = synth.sounding();
        // When the settings choose an arena that starts in winter
        synth.cue(Cue::Season(Sound::Winter));
        // Then no chord and no bells sound, the drone fades, and the pond is in E minor
        assert_eq!(synth.sounding(), before);
        assert_eq!(jingles(&synth), 0);
        assert_eq!(synth.place(), Place::Pond);
        assert_eq!(synth.music.sound(), SeasonSound::of(Sound::Winter));
        listen(&mut synth, SEASON_FADE + 0.1);
        let timbres: Vec<Timbre> = synth.voices.iter().flatten().map(Voice::timbre).collect();
        assert!(!timbres.contains(&Timbre::Pad), "the drone has faded");
    }

    #[test]
    fn every_title_cue_makes_a_light_sound() {
        for cue in
            [Cue::Choose(0), Cue::Choose(9), Cue::Confirm, Cue::Rustle, Cue::Splash(0.5), Cue::Splash(-4.0)]
        {
            // Given a quiet synthesiser
            let mut synth = quiet();
            // When the cue sounds
            synth.cue(cue);
            // Then a voice plays, and it is heard, softly
            assert!(synth.sounding() > 0, "{cue:?}");
            let (peak, _) = listen(&mut synth, 0.3);
            assert!(peak > 0.002 && peak < 0.05, "{cue:?}: peak {peak}");
        }
    }

    #[test]
    fn each_petal_drops_at_its_own_pitch() {
        let pitch = |petal| {
            let mut synth = quiet();
            synth.cue(Cue::Choose(petal));
            let drop = *synth.voices.iter().flatten().next().unwrap();
            assert_eq!(drop.timbre(), Timbre::Drop);
            drop.frequency()
        };
        let pitches = [0, 1, 2, 3].map(pitch);
        assert!(pitches.windows(2).all(|pair| pair[0] > pair[1]), "from the first petal down: {pitches:?}");
        assert!((pitch(200) - pitches[3]).abs() < 1e-3, "beyond the fourth petal it goes no lower");
    }

    #[test]
    fn drops_in_a_hurry_are_softer_or_not_played() {
        // Given a quiet synthesiser
        let mut synth = quiet();
        let drops = |synth: &Synth| -> Vec<f32> {
            synth
                .voices
                .iter()
                .flatten()
                .filter(|voice| voice.timbre() == Timbre::Drop)
                .map(Voice::volume)
                .collect()
        };
        // When the choice changes twenty times in two tenths of a second
        for petal in 0..20 {
            synth.cue(Cue::Choose(petal % 3));
            listen(&mut synth, 0.01);
        }
        // Then only a few drops are played, and after the first they are softer
        let hurried = drops(&synth);
        assert!((2..=3).contains(&hurried.len()), "{hurried:?}");
        assert!((hurried[0] - PLIP_VOLUME).abs() < 1e-6);
        assert!(hurried[1..].iter().all(|volume| *volume < 0.75 * PLIP_VOLUME), "{hurried:?}");
        // And after a calm moment a drop is played at its full volume again
        synth.voices.fill(None);
        listen(&mut synth, PLIP_CALM);
        synth.cue(Cue::Choose(1));
        assert_eq!(drops(&synth), [PLIP_VOLUME]);
    }

    /// The largest jump between one stereo sample and the next.
    fn largest_jump(samples: &[f32]) -> f32 {
        samples.chunks(2).zip(samples.chunks(2).skip(1)).fold(0.0_f32, |jump, (before, after)| {
            jump.max((after[0] - before[0]).abs()).max((after[1] - before[1]).abs())
        })
    }

    /// The age, the loudness and the full volume of every voice, for the music and for the ambience.
    fn sounds(synth: &Synth) -> Vec<Option<(f32, f32, f32)>> {
        synth
            .voices
            .iter()
            .chain(&synth.ambient)
            .map(|voice| voice.map(|voice| (voice.age(), voice.level(), voice.volume())))
            .collect()
    }

    /// Checks that every voice that has ended since `before`, or has been replaced, was already silent:
    /// a voice cut while it sounds would click. A voice ends by itself below a thousandth of its volume.
    fn assert_nothing_stopped(before: &[Option<(f32, f32, f32)>], synth: &Synth, when: f32) {
        for (was, now) in before.iter().zip(sounds(synth)) {
            if let Some((age, level, volume)) = *was
                && now.is_none_or(|(now, ..)| now < age)
            {
                assert!(level < 1e-4_f32.max(1e-3 * volume), "a voice stopped at {level} after {when} s");
            }
        }
    }

    /// Plays `seconds` seconds one sample at a time, and checks that nothing stops at once.
    fn assert_nothing_stops_at_once(synth: &mut Synth, seconds: f32) {
        let mut frame = [0.0; 2];
        let mut time = 0.0;
        while time < seconds {
            let before = sounds(synth);
            synth.render(&mut frame, 2);
            assert_nothing_stopped(&before, synth, time);
            time += synth.step;
        }
    }

    #[test]
    fn the_pond_never_cuts_a_sound_short() {
        // Given the pond for a minute, with its water, its koi and its music
        let mut synth = Synth::new(8_000, 17, Sound::Summer).at(Place::Pond);
        // Then every sound fades out by itself: none is replaced while it can be heard
        assert_nothing_stops_at_once(&mut synth, 60.0);
    }

    #[test]
    fn a_long_chain_in_winter_never_cuts_a_sound_short() {
        // Given the garden in winter, whose celestas ring for many seconds, with its music and bells
        let mut synth = Synth::new(8_000, 11, Sound::Spring);
        synth.cue(Cue::Season(Sound::Winter));
        assert_nothing_stops_at_once(&mut synth, 9.0);
        // When a chain of sixteen links follows, as fast as the game can go
        let timing = Rules::default().timing;
        let link = seconds(timing.clear_ticks + timing.settle_ticks_per_row);
        for chain in 1..=16 {
            let before = sounds(&synth);
            synth.cue(Cue::Bloom { chain, cells: 12 });
            assert_nothing_stopped(&before, &synth, f32::from(chain) * link);
            assert_nothing_stops_at_once(&mut synth, link);
        }
        // Then no note is cut while it can be heard, not even by the next season
        let before = sounds(&synth);
        synth.cue(Cue::Season(Sound::Spring));
        assert_nothing_stopped(&before, &synth, 0.0);
        assert_nothing_stops_at_once(&mut synth, 3.0);
    }

    /// The RMS level of the quietest tenth of a second.
    fn quietest_tenth(samples: &[f32], rate: u16) -> f32 {
        let tenth = usize::from(rate / 10) * 2;
        samples
            .chunks_exact(tenth)
            .map(|chunk| {
                (chunk.iter().map(|sample| sample * sample).sum::<f32>() / f32::from(rate / 5)).sqrt()
            })
            .fold(f32::MAX, f32::min)
    }

    #[test]
    fn leaving_the_pond_fades_into_the_game_without_a_gap_or_a_click() {
        for (season, ambience) in
            [(Sound::Spring, true), (Sound::Summer, true), (Sound::Autumn, false), (Sound::Winter, true)]
        {
            // Given the pond, with or without the ambience, after a while
            let mut synth = Synth::new(16_000, 11, season).at(Place::Pond);
            synth.set_ambience(ambience);
            let pond = render_at(&mut synth, 16_000, 8.0);
            // When Play is confirmed and the game starts
            synth.cue(Cue::Confirm);
            synth.cue(Cue::Leave);
            assert_eq!(synth.place(), Place::Garden);
            let mut after = render_at(&mut synth, 16_000, 0.01);
            // Then the first sample follows the last one of the pond, with no larger jump than the
            // pond made in its last tenth of a second
            let seam = (after[0] - pond[pond.len() - 2]).abs().max((after[1] - pond[pond.len() - 1]).abs());
            let usual = largest_jump(&pond[pond.len() - 3_200..]);
            assert!(seam <= usual, "{season:?}: {seam} against {usual}");
            // And no voice stops while it can still be heard: everything fades
            assert_nothing_stops_at_once(&mut synth, WATER_FADE + 0.5);
            // And there is never a silent moment between the one and the other
            after.extend(render_at(&mut synth, 16_000, 5.0));
            let quietest = quietest_tenth(&after, 16_000);
            assert!(quietest > 0.001, "{season:?}: {quietest}");
            // And the game's music has come in, its chord in the season's key
            let chord = crate::notes::Key::of(season).chord(0).map(frequency);
            assert!(
                chord.iter().all(|pitch| synth
                    .voices
                    .iter()
                    .flatten()
                    .any(|voice| (voice.frequency() - pitch).abs() < 1e-3)),
                "{season:?}"
            );
            let ambient: Vec<Timbre> = synth.ambient.iter().flatten().map(Voice::timbre).collect();
            assert!(!ambient.contains(&Timbre::Water), "the water has gone");
        }
    }

    #[test]
    fn returning_to_the_pond_fades_the_game_without_a_gap_or_a_click() {
        for season in SEASONS {
            // Given the garden, with a gust whose notes are still to come
            let mut synth = Synth::new(16_000, 11, Sound::Winter);
            let mut played = render_at(&mut synth, 16_000, 8.0);
            synth.cue(Cue::Bloom { chain: 3, cells: 9 });
            played.extend(render_at(&mut synth, 16_000, 0.1));
            let before = sounds(&synth);
            // When the pond comes back, in the season of the next game
            synth.cue(Cue::Return(season));
            assert_eq!((synth.place(), synth.music.sound()), (Place::Pond, SeasonSound::of(season)));
            // Then nothing is cut, and the notes that were waiting never start
            assert_nothing_stopped(&before, &synth, 0.0);
            assert!(synth.voices.iter().flatten().all(|voice| !voice.is_waiting()));
            let mut after = render_at(&mut synth, 16_000, 0.01);
            let last = &played[played.len() - 2..];
            let seam = (after[0] - last[0]).abs().max((after[1] - last[1]).abs());
            let usual = largest_jump(&played[played.len() - 3_200..]);
            assert!(seam <= usual, "{season:?}: {seam} against {usual}");
            assert_nothing_stops_at_once(&mut synth, WATER_FADE + 0.5);
            // And there is never a silent moment, and the water has come
            after.extend(render_at(&mut synth, 16_000, 3.0));
            assert!(quietest_tenth(&after, 16_000) > 0.001, "{season:?}");
            assert!(synth.ambient.iter().flatten().any(|voice| voice.timbre() == Timbre::Water));
            // And from there a new game starts as it does from the first pond
            synth.cue(Cue::Leave);
            assert_eq!(synth.place(), Place::Garden);
        }
    }

    #[test]
    fn returning_to_the_pond_from_the_pond_only_changes_its_season() {
        let mut synth = Synth::new(RATE, 3, Sound::Spring).at(Place::Pond);
        listen(&mut synth, 1.0);
        let pond = synth.pond.clone();
        synth.cue(Cue::Return(Sound::Autumn));
        assert_eq!((&synth.pond, synth.music.sound()), (&pond, SeasonSound::of(Sound::Autumn)));
    }

    #[test]
    fn ambient_sounds_still_waiting_never_start_once_they_must_stop() {
        let stops: [fn(&mut Synth); 4] = [
            |synth| synth.set_ambience(false),
            |synth| synth.cue(Cue::Season(Sound::Winter)),
            |synth| synth.cue(Cue::Return(Sound::Spring)),
            |synth| synth.set_volume(1.0),
        ];
        let left = stops.map(|stop| {
            // Given a little bird that sings and one that waits for its turn
            let mut synth = quiet();
            let bird = crate::voice::tests::note(Timbre::Chirp);
            synth.play_ambient(bird);
            synth.play_ambient(Note { delay: 0.2, ..bird });
            listen(&mut synth, 0.01);
            // When the ambience stops, only the first one is left, to fade
            stop(&mut synth);
            synth.ambient.iter().flatten().count()
        });
        assert_eq!(left, [1, 1, 1, 2], "the volume stops none of them");
    }

    #[test]
    fn leaving_twice_or_from_the_game_changes_nothing() {
        let mut synth = quiet();
        synth.cue(Cue::Leave);
        assert_eq!(synth.sounding(), 0, "in the game there is no pond to leave");
        let mut synth = Synth::new(RATE, 3, Sound::Spring).at(Place::Pond);
        synth.cue(Cue::Leave);
        let swelling = synth.sounding();
        synth.cue(Cue::Leave);
        assert_eq!(synth.sounding(), swelling);
    }

    #[test]
    fn sound_off_silences_the_pond_and_its_effects() {
        // Given the pond with the sound off
        let mut synth = Synth::new(RATE, 3, Sound::Winter).at(Place::Pond);
        synth.set_volume(0.0);
        // When the petals are chosen and confirmed, a petal splashes and the game starts
        for cue in [Cue::Choose(1), Cue::Rustle, Cue::Splash(0.2), Cue::Confirm, Cue::Leave] {
            synth.cue(cue);
            // Then nothing at all is heard
            assert_eq!(listen(&mut synth, 1.0), (0.0, 0.0), "{cue:?}");
        }
    }

    #[test]
    fn ambience_off_takes_the_water_away_and_keeps_the_music_and_the_effects() {
        // Given the pond with the ambience off
        let mut synth = Synth::new(8_000, 3, Sound::Autumn).at(Place::Pond);
        synth.set_ambience(false);
        // Then in half a minute no water and no koi are heard, but the music is
        let heard = timbres_heard(&mut synth, 30);
        assert!(synth.ambient.iter().all(Option::is_none));
        assert!(!heard.contains(&Timbre::Water) && !heard.contains(&Timbre::Drop), "{heard:?}");
        assert!(
            heard.contains(&Timbre::Pluck) && heard.contains(&Timbre::Breath) && heard.contains(&Timbre::Pad)
        );
        // And the effects still sound
        synth.cue(Cue::Splash(0.0));
        assert!(synth.voices.iter().flatten().any(|voice| voice.timbre() == Timbre::Drop));
        // And switched on again, the water comes back
        synth.set_ambience(true);
        assert!(timbres_heard(&mut synth, 10).contains(&Timbre::Water));
        // And switched off, it fades quickly
        synth.set_ambience(false);
        listen(&mut synth, AMBIENCE_FADE + 0.01);
        assert!(synth.ambient.iter().all(Option::is_none));
    }
}
