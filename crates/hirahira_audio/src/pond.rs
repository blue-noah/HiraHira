//! The pond of the title screen (ADR 0028, 0029): calm water that swells and subsides, now and then
//! a koi that comes up to the surface, and above them a slow, sparse music in the key and with the
//! timbre of the season the game will start in: a few plucked notes, a breathy bamboo flute, a low
//! drone. Nothing repeats: every wait and every pitch comes from a seed.

use crate::notes::frequency;
use crate::season::SeasonSound;
use crate::voice::{Envelope, Note, Timbre};

/// At most this many notes of music start together: a note and its grace note, the flute and the
/// two notes of the drone.
pub(crate) const MUSIC: usize = 5;
/// At most this many sounds of the water start together: a swell, the three sounds of a koi and a
/// distant drop.
pub(crate) const WATER: usize = 5;

/// How often the water swells, in seconds, and how it rises, holds and subsides.
const SWELL_EVERY: (f32, f32) = (3.5, 6.0);
const SWELL_HOLD: (f32, f32) = (2.0, 4.0);
const SWELL_RISE: f32 = 3.0;
const SWELL_FALL: f32 = 1.5;
/// Where the water's filter sits, in hertz: every swell a little different.
const SWELL_FILTER: (f32, f32) = (380.0, 900.0);
const SWELL_VOLUME: f32 = 0.035;
/// How often a koi comes up, in seconds; the first one comes sooner.
const KOI_EVERY: (f32, f32) = (25.0, 55.0);
const KOI_FIRST: (f32, f32) = (8.0, 20.0);
/// How often a drop falls somewhere on the pond, in seconds, how high and how loud.
const DROP_EVERY: (f32, f32) = (6.0, 14.0);
const DROP_PITCH: (f32, f32) = (900.0, 1_500.0);
const DROP_VOLUME: f32 = 0.009;
/// How often a plucked note sounds, in seconds, and how often it has a grace note, out of 256.
const NOTE_EVERY: (f32, f32) = (2.4, 6.5);
const GRACE_CHANCE: u32 = 80;
/// The plucked notes are softer than the game's melody, and ring longer.
const NOTE_VOLUME: f32 = 0.4;
const NOTE_RING: f32 = 1.5;
/// How often the bamboo flute breathes a long note, in seconds, and how long it holds it.
const FLUTE_EVERY: (f32, f32) = (10.0, 20.0);
const FLUTE_HOLD: (f32, f32) = (1.0, 2.5);
const FLUTE_VOLUME: f32 = 0.03;
/// The degrees the flute rests on: the tonic, the third, the fourth and the fifth of the scale.
const FLUTE_DEGREES: [i32; 4] = [0, 2, 3, 4];
/// How often the drone changes chord, in seconds, and how it swells.
const DRONE_EVERY: (f32, f32) = (14.0, 18.0);
const DRONE_VOLUME: f32 = 0.028;
const DRONE: Envelope = Envelope { attack: 4.0, hold: 8.0, decay: 2.5 };
/// The chords of the season's progression the drone moves through.
const DRONE_CHORDS: [usize; 4] = [0, 2, 0, 3];

/// Decides when the pond sounds, and what.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pond {
    random: u32,
    until_swell: f32,
    until_koi: f32,
    until_drop: f32,
    until_note: f32,
    until_flute: f32,
    until_drone: f32,
    /// The scale degree of the last plucked note: the next one wanders from there.
    degree: Option<i32>,
    /// How many chords the drone has played.
    chords: usize,
}

impl Pond {
    /// The pond as the title screen opens: the water rises at once, the drone and the first notes
    /// follow a little later.
    pub(crate) fn new(seed: u32) -> Self {
        let mut pond = Self {
            random: seed | 1,
            until_swell: 0.0,
            until_koi: 0.0,
            until_drop: 0.0,
            until_note: 0.0,
            until_flute: 0.0,
            until_drone: 0.5,
            degree: None,
            chords: 0,
        };
        pond.until_koi = pond.between(KOI_FIRST);
        pond.until_drop = pond.between(DROP_EVERY);
        pond.until_note = pond.between((1.5, 3.0));
        pond.until_flute = pond.between((5.0, 9.0));
        pond
    }

    /// Advances by `step` seconds: the notes of music and the sounds of the water to start, in the
    /// key and with the timbre of `sound`.
    pub(crate) fn advance(
        &mut self,
        step: f32,
        sound: SeasonSound,
    ) -> ([Option<Note>; MUSIC], [Option<Note>; WATER]) {
        let mut music = [None; MUSIC];
        let mut water = [None; WATER];
        if runs_out(&mut self.until_swell, step) {
            self.until_swell += self.between(SWELL_EVERY);
            water[0] = Some(self.swell());
        }
        if runs_out(&mut self.until_koi, step) {
            self.until_koi += self.between(KOI_EVERY);
            let [bubble, slosh, second] = self.koi();
            water[1..4].copy_from_slice(&[Some(bubble), Some(slosh), Some(second)]);
        }
        if runs_out(&mut self.until_drop, step) {
            self.until_drop += self.between(DROP_EVERY);
            water[4] = Some(self.drop());
        }
        if runs_out(&mut self.until_note, step) {
            self.until_note += self.between(NOTE_EVERY);
            let (note, grace) = self.pluck(sound);
            music[0] = Some(note);
            music[1] = grace;
        }
        if runs_out(&mut self.until_flute, step) {
            self.until_flute += self.between(FLUTE_EVERY);
            music[2] = Some(self.flute(sound));
        }
        if runs_out(&mut self.until_drone, step) {
            self.until_drone += self.between(DRONE_EVERY);
            let [low, fifth] = self.drone(sound);
            music[3] = Some(low);
            music[4] = Some(fifth);
        }
        (music, water)
    }

    /// A swell of calm water: it rises, holds and subsides, somewhere between the speakers.
    fn swell(&mut self) -> Note {
        Note {
            timbre: Timbre::Water,
            frequency: self.between(SWELL_FILTER),
            volume: SWELL_VOLUME,
            pan: self.between((-0.6, 0.6)),
            envelope: Envelope { attack: SWELL_RISE, hold: self.between(SWELL_HOLD), decay: SWELL_FALL },
            delay: 0.0,
        }
    }

    /// A koi comes up to the surface: a low bubble, the water moved by its mouth, a smaller bubble.
    fn koi(&mut self) -> [Note; 3] {
        let pan = self.between((-0.7, 0.7));
        let pitch = self.between((160.0, 240.0));
        let bubble = |pitch, volume, delay| Note {
            timbre: Timbre::Drop,
            frequency: pitch,
            volume,
            pan,
            envelope: Envelope::struck(0.08),
            delay,
        };
        let slosh = Note {
            timbre: Timbre::Water,
            frequency: 1_400.0,
            volume: 0.05,
            pan,
            envelope: Envelope { attack: 0.04, hold: 0.08, decay: 0.25 },
            delay: 0.02,
        };
        [bubble(pitch, 0.03, 0.0), slosh, bubble(pitch * 1.6, 0.018, self.between((0.12, 0.2)))]
    }

    /// A drop somewhere on the pond, faint and never at the same pitch.
    fn drop(&mut self) -> Note {
        Note {
            timbre: Timbre::Drop,
            frequency: self.between(DROP_PITCH),
            volume: DROP_VOLUME,
            pan: self.between((-0.9, 0.9)),
            envelope: Envelope::struck(0.04),
            delay: 0.0,
        }
    }

    /// A plucked note in the season's timbre that wanders through its scale without large leaps,
    /// and now and then a grace note a degree away.
    fn pluck(&mut self, sound: SeasonSound) -> (Note, Option<Note>) {
        let (low, high) = sound.melody_range;
        let step = i32::try_from(self.next() % 5).unwrap_or(2) - 2;
        let degree = self.degree.map_or(i32::midpoint(low, high), |degree| (degree + step).clamp(low, high));
        self.degree = Some(degree);
        let voicing = sound.melody;
        let envelope = Envelope { decay: voicing.envelope.decay * NOTE_RING, ..voicing.envelope };
        let note = Note {
            timbre: voicing.timbre,
            frequency: frequency(sound.key.degree(degree)),
            volume: voicing.volume * NOTE_VOLUME,
            pan: self.between((-0.5, 0.5)),
            envelope,
            delay: 0.0,
        };
        let grace = (self.next() % 256 < GRACE_CHANCE).then(|| {
            let degree = if degree < high { degree + 1 } else { degree - 1 };
            Note {
                frequency: frequency(sound.key.degree(degree)),
                volume: note.volume * 0.7,
                delay: self.between((0.16, 0.26)),
                ..note
            }
        });
        (note, grace)
    }

    /// A long breathed note of the bamboo flute, on a degree the season's key rests on.
    fn flute(&mut self, sound: SeasonSound) -> Note {
        let degree = FLUTE_DEGREES[usize::try_from(self.next() % 4).unwrap_or(0)];
        Note {
            timbre: Timbre::Breath,
            frequency: frequency(sound.key.degree(degree)),
            volume: FLUTE_VOLUME,
            pan: self.between((-0.3, 0.3)),
            envelope: Envelope { attack: 0.8, hold: self.between(FLUTE_HOLD), decay: 0.7 },
            delay: 0.0,
        }
    }

    /// The low drone: the root and the fifth of the next chord of the season, slow to rise.
    fn drone(&mut self, sound: SeasonSound) -> [Note; 2] {
        let [root, fifth, _] = sound.key.chord(DRONE_CHORDS[self.chords % DRONE_CHORDS.len()]);
        self.chords = self.chords.wrapping_add(1);
        [(root, -0.3), (fifth, 0.3)].map(|(note, pan)| Note {
            timbre: Timbre::Pad,
            frequency: frequency(note),
            volume: DRONE_VOLUME,
            pan,
            envelope: DRONE,
            delay: 0.0,
        })
    }

    fn next(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }

    /// A number between `range.0` and `range.1`.
    fn between(&mut self, range: (f32, f32)) -> f32 {
        let unit = f32::from(u16::try_from(self.next() >> 16).unwrap_or(0)) / 65_535.0;
        range.0 + (range.1 - range.0) * unit
    }
}

/// Counts a wait down by `step` seconds: true when it has run out.
fn runs_out(wait: &mut f32, step: f32) -> bool {
    *wait -= step;
    *wait <= 0.0
}

#[cfg(test)]
mod tests {
    use hirahira_garden::Sound;

    use super::*;
    use crate::season::tests::SEASONS;

    /// Notes, each with the moment it started.
    type Heard = Vec<(f32, Note)>;

    /// The notes of music and the sounds of the water of `seconds` seconds.
    fn listen(pond: &mut Pond, sound: SeasonSound, seconds: f32) -> (Heard, Heard) {
        let (mut music, mut water) = (Vec::new(), Vec::new());
        let mut time = 0.0;
        while time < seconds {
            let (notes, sounds) = pond.advance(0.01, sound);
            music.extend(notes.into_iter().flatten().map(|note| (time, note)));
            water.extend(sounds.into_iter().flatten().map(|note| (time, note)));
            time += 0.01;
        }
        (music, water)
    }

    fn of(notes: &[(f32, Note)], timbre: Timbre) -> Vec<(f32, Note)> {
        notes.iter().copied().filter(|(_, note)| note.timbre == timbre).collect()
    }

    #[test]
    fn the_water_rises_at_once_and_swells_without_a_pause() {
        // Given the pond in spring, for three minutes
        let (_, water) = listen(&mut Pond::new(7), SeasonSound::of(Sound::Spring), 180.0);
        let swells = of(&water, Timbre::Water);
        let swells: Vec<_> = swells.iter().filter(|(_, note)| note.envelope.attack > 1.0).collect();
        // Then the first swell starts at once
        assert!(swells[0].0 < 0.02);
        // And every next one starts before the last has subsided, so the water never stops
        for pair in swells.windows(2) {
            let gap = pair[1].0 - pair[0].0;
            assert!((3.4..=6.1).contains(&gap), "{gap}");
            let (_, last) = pair[0];
            assert!(gap < last.envelope.attack + last.envelope.hold + last.envelope.decay);
        }
        // And no two swells are the same
        for pair in swells.windows(2) {
            assert!((pair[0].1.frequency - pair[1].1.frequency).abs() > 1e-3);
        }
        assert!(swells.iter().all(|(_, note)| (380.0..=900.0).contains(&note.frequency)));
    }

    #[test]
    fn a_koi_comes_up_now_and_then() {
        // Given the pond for five minutes
        let (_, water) = listen(&mut Pond::new(3), SeasonSound::of(Sound::Autumn), 300.0);
        let bubbles: Vec<_> =
            of(&water, Timbre::Drop).into_iter().filter(|(_, note)| note.frequency < DROP_PITCH.0).collect();
        // Then a koi comes up within the first twenty seconds, and rarely after
        let first = bubbles[0].0;
        assert!(first <= 20.0, "{first}");
        let rises = bubbles.len() / 2;
        assert!((5..=13).contains(&rises), "{rises} koi in five minutes");
        // And each rise is a low bubble, then a smaller and higher one
        for pair in bubbles.chunks(2) {
            assert!(pair[0].1.frequency < 250.0 && pair[1].1.frequency > pair[0].1.frequency);
            assert!(pair[1].1.volume < pair[0].1.volume && pair[1].1.delay > 0.1);
        }
    }

    #[test]
    fn now_and_then_a_faint_drop_falls_somewhere() {
        // Given the pond for two minutes
        let (_, water) = listen(&mut Pond::new(11), SeasonSound::of(Sound::Spring), 120.0);
        let drops: Vec<_> =
            of(&water, Timbre::Drop).into_iter().filter(|(_, note)| note.frequency >= DROP_PITCH.0).collect();
        // Then a drop falls every several seconds, each at its own pitch and place, faintly
        let count = drops.len();
        assert!((8..=20).contains(&count), "{count}");
        assert!(drops.windows(2).all(|pair| (6.0..=14.1).contains(&(pair[1].0 - pair[0].0))));
        assert!(drops.windows(2).all(|pair| (pair[1].1.frequency - pair[0].1.frequency).abs() > 1e-3));
        assert!(drops.iter().all(|(_, note)| note.volume < 0.01 && note.pan.abs() <= 0.9));
    }

    #[test]
    fn the_music_is_sparse_in_the_seasons_key_and_timbre() {
        for season in SEASONS {
            // Given the pond in a season, for two minutes
            let sound = SeasonSound::of(season);
            let (music, _) = listen(&mut Pond::new(5), sound, 120.0);
            // Then the plucked notes have the season's timbre, softer than the game's melody
            let plucks = of(&music, sound.melody.timbre);
            assert!(plucks.iter().all(|(_, note)| note.volume < sound.melody.volume));
            // And they are sparse: one every few seconds
            let first = plucks.iter().filter(|(_, note)| note.delay == 0.0).count();
            assert!((18..=50).contains(&first), "{season:?}: {first} notes in two minutes");
            // And the plucked notes and the flute stay in the season's scale
            let scale: Vec<f32> = (-5..20).map(|degree| frequency(sound.key.degree(degree))).collect();
            let in_scale = |note: &Note| scale.iter().any(|pitch| (pitch - note.frequency).abs() < 1e-3);
            assert!(plucks.iter().chain(&of(&music, Timbre::Breath)).all(|(_, note)| in_scale(note)));
            // And the flute and the drone come now and then
            let flutes = of(&music, Timbre::Breath).len();
            assert!((5..=13).contains(&flutes), "{season:?}: {flutes}");
            let drones = of(&music, Timbre::Pad).len() / 2;
            assert!((6..=9).contains(&drones), "{season:?}: {drones}");
            // And there is nothing else
            assert_eq!(plucks.len() + flutes + 2 * drones, music.len());
        }
    }

    #[test]
    fn the_drone_walks_through_the_seasons_chords() {
        let sound = SeasonSound::of(Sound::Winter);
        let (music, _) = listen(&mut Pond::new(9), sound, 70.0);
        let roots: Vec<f32> =
            of(&music, Timbre::Pad).iter().step_by(2).map(|(_, note)| note.frequency).collect();
        let expected = DRONE_CHORDS.map(|chord| frequency(sound.key.chord(chord)[0]));
        assert!(roots.len() >= 4);
        assert!(
            roots.iter().zip(expected).all(|(root, expected)| (root - expected).abs() < 1e-3),
            "{roots:?}"
        );
    }

    #[test]
    fn the_plucked_notes_wander_without_leaps_and_graces_stay_in_range() {
        let sound = SeasonSound::of(Sound::Summer);
        let (music, _) = listen(&mut Pond::new(13), sound, 600.0);
        let plucks = of(&music, sound.melody.timbre);
        let degrees: Vec<i32> = plucks
            .iter()
            .filter(|(_, note)| note.delay == 0.0)
            .map(|(_, note)| {
                (-5..25)
                    .find(|degree| (frequency(sound.key.degree(*degree)) - note.frequency).abs() < 1e-3)
                    .unwrap()
            })
            .collect();
        let (low, high) = sound.melody_range;
        assert!(degrees.iter().all(|degree| (low..=high).contains(degree)));
        assert!(degrees.windows(2).all(|pair| (pair[1] - pair[0]).abs() <= 2));
        assert!(degrees.contains(&high), "it reaches the top of the range");
        let graces = plucks.iter().filter(|(_, note)| note.delay > 0.0).count();
        assert!(graces > 0 && graces < plucks.len() / 2, "{graces}");
    }

    #[test]
    fn the_same_seed_makes_the_same_pond_and_another_seed_another() {
        let sound = SeasonSound::of(Sound::Spring);
        let first = listen(&mut Pond::new(21), sound, 60.0);
        assert_eq!(first, listen(&mut Pond::new(21), sound, 60.0));
        assert_ne!(first, listen(&mut Pond::new(22), sound, 60.0));
    }
}
