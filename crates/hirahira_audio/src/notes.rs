//! Scale e accordi: ogni stagione ha la sua tonalità pentatonica.

use hirahira_core::Season;

/// La frequenza in hertz di una nota MIDI (69 = la a 440 Hz).
pub(crate) fn frequency(note: i32) -> f32 {
    let semitones = f32::from(i16::try_from(note - 69).unwrap_or(0));
    440.0 * (semitones / 12.0).exp2()
}

/// La tonalità di una stagione.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    /// La tonica, come nota MIDI dell'ottava centrale.
    root: i32,
    /// La scala pentatonica, in semitoni dalla tonica.
    scale: [i32; 5],
    /// La giro di accordi: tonica di ogni accordo, in semitoni dalla tonica.
    progression: [i32; 4],
    /// Terza maggiore (4) o minore (3) degli accordi.
    third: i32,
}

const MAJOR: [i32; 5] = [0, 2, 4, 7, 9];
const MINOR: [i32; 5] = [0, 3, 5, 7, 10];

impl Key {
    /// Primavera in re, estate in sol, autunno in la minore, inverno in mi minore.
    pub(crate) const fn of(season: Season) -> Self {
        match season {
            Season::Spring => Self { root: 62, scale: MAJOR, progression: [0, 9, 5, 7], third: 4 },
            Season::Summer => Self { root: 67, scale: MAJOR, progression: [0, 5, 9, 7], third: 4 },
            Season::Autumn => Self { root: 57, scale: MINOR, progression: [0, 8, 3, 10], third: 3 },
            Season::Winter => Self { root: 64, scale: MINOR, progression: [0, 5, 8, 7], third: 3 },
        }
    }

    /// La nota del grado `degree` della scala (0 = tonica), salendo di ottava ogni cinque gradi.
    pub(crate) const fn degree(self, degree: i32) -> i32 {
        let octave = degree.div_euclid(5);
        self.root + 12 * octave + self.scale[degree.rem_euclid(5) as usize]
    }

    /// La tonalità è minore.
    #[cfg(test)]
    pub(crate) const fn is_minor(self) -> bool {
        self.third == 3
    }

    /// Le tre note dell'accordo `bar` del giro, nell'ottava bassa.
    pub(crate) const fn chord(self, bar: usize) -> [i32; 3] {
        let root = self.root - 12 + self.progression[bar % 4];
        [root, root + 7, root + 12 + self.third]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_follow_equal_temperament() {
        assert!((frequency(69) - 440.0).abs() < 1e-3);
        assert!((frequency(81) - 880.0).abs() < 1e-2);
        assert!((frequency(60) - 261.626).abs() < 1e-2);
    }

    #[test]
    fn each_season_has_its_key() {
        assert_eq!(Key::of(Season::Spring).degree(0), 62);
        assert_eq!(Key::of(Season::Summer).degree(0), 67);
        assert_eq!(Key::of(Season::Autumn).degree(1), 60);
        assert_eq!(Key::of(Season::Winter).degree(2), 69);
    }

    #[test]
    fn degrees_climb_through_octaves() {
        let spring = Key::of(Season::Spring);
        assert_eq!([4, 5, 6, -1].map(|degree| spring.degree(degree)), [71, 74, 76, 59]);
    }

    #[test]
    fn chords_cycle_through_the_progression() {
        let spring = Key::of(Season::Spring);
        assert_eq!(spring.chord(0), [50, 57, 66]);
        assert_eq!(spring.chord(1), [59, 66, 75]);
        assert_eq!(spring.chord(4), spring.chord(0));
        assert_eq!(Key::of(Season::Autumn).chord(2), [48, 55, 63]);
        assert_eq!(Key::of(Season::Summer).chord(3), [62, 69, 78]);
        assert_eq!(Key::of(Season::Winter).chord(1), [57, 64, 72]);
    }
}
