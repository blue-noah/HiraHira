//! Come suona ogni stagione: tonalità e tempo della musica, timbro della melodia, timbri degli
//! effetti e suoni d'ambiente. Primavera di koto, estate di flauto e fūrin, autunno di legni,
//! inverno di celesta e sonagli.

use hirahira_core::Season;

use crate::ambience::Ambience;
use crate::notes::Key;
use crate::voice::{Envelope, Timbre};

/// Un modo di suonare una nota: il timbro, il volume e l'inviluppo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Voicing {
    pub(crate) timbre: Timbre,
    pub(crate) volume: f32,
    pub(crate) envelope: Envelope,
}

impl Voicing {
    const fn struck(timbre: Timbre, volume: f32, decay: f32) -> Self {
        Self { timbre, volume, envelope: Envelope::struck(decay) }
    }
}

/// Il suono di una stagione.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SeasonSound {
    pub(crate) key: Key,
    /// Battiti al minuto.
    pub(crate) tempo: f32,
    pub(crate) melody: Voicing,
    /// Probabilità su 256 che un battito abbia una nota della melodia.
    pub(crate) melody_chance: u32,
    /// I gradi della scala più basso e più alto della melodia.
    pub(crate) melody_range: (i32, i32),
    /// La coppia che si posa, e a che frequenza.
    pub(crate) landing: (Voicing, f32),
    /// L'arpeggio del vento che porta via un gruppo.
    pub(crate) bloom: Voicing,
    /// L'accordo con cui comincia la stagione.
    pub(crate) chord: Voicing,
    /// Se raffiche e cambi di stagione scuotono i sonagli.
    pub(crate) jingles: bool,
    pub(crate) ambience: Ambience,
}

impl SeasonSound {
    pub(crate) const fn of(season: Season) -> Self {
        match season {
            Season::Spring => Self {
                key: Key::of(season),
                tempo: 72.0,
                melody: Voicing::struck(Timbre::Pluck, 0.11, 0.7),
                melody_chance: 160,
                melody_range: (4, 12),
                landing: (Voicing::struck(Timbre::Thump, 0.25, 0.09), 90.0),
                bloom: Voicing::struck(Timbre::Bell, 0.16, 0.9),
                chord: Voicing::struck(Timbre::Pluck, 0.12, 2.0),
                jingles: false,
                ambience: Ambience::Birds,
            },
            Season::Summer => Self {
                key: Key::of(season),
                tempo: 66.0,
                melody: Voicing {
                    timbre: Timbre::Flute,
                    volume: 0.08,
                    envelope: Envelope { attack: 0.06, hold: 0.15, decay: 0.5 },
                },
                melody_chance: 110,
                melody_range: (3, 10),
                landing: (Voicing::struck(Timbre::Chirp, 0.07, 0.06), 520.0),
                bloom: Voicing::struck(Timbre::Glass, 0.12, 1.4),
                chord: Voicing::struck(Timbre::Glass, 0.08, 2.5),
                jingles: false,
                ambience: Ambience::Cicadas,
            },
            Season::Autumn => Self {
                key: Key::of(season),
                tempo: 60.0,
                melody: Voicing::struck(Timbre::Pluck, 0.12, 0.9),
                melody_chance: 115,
                melody_range: (0, 7),
                landing: (Voicing::struck(Timbre::Wood, 0.14, 0.05), 160.0),
                bloom: Voicing::struck(Timbre::Wood, 0.18, 0.35),
                chord: Voicing::struck(Timbre::Wood, 0.12, 0.8),
                jingles: false,
                ambience: Ambience::Crickets,
            },
            Season::Winter => Self {
                key: Key::of(season),
                tempo: 63.0,
                melody: Voicing::struck(Timbre::Celesta, 0.09, 0.8),
                melody_chance: 140,
                melody_range: (5, 13),
                landing: (Voicing::struck(Timbre::Thump, 0.15, 0.06), 70.0),
                bloom: Voicing::struck(Timbre::Celesta, 0.15, 0.9),
                chord: Voicing::struck(Timbre::Celesta, 0.1, 2.0),
                jingles: true,
                ambience: Ambience::Snow,
            },
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const SEASONS: [Season; 4] = [Season::Spring, Season::Summer, Season::Autumn, Season::Winter];

    #[test]
    fn every_season_has_its_own_gust_chord_and_ambience() {
        let sounds = SEASONS.map(SeasonSound::of);
        for (index, sound) in sounds.iter().enumerate() {
            for other in &sounds[index + 1..] {
                assert_ne!(sound.bloom.timbre, other.bloom.timbre);
                assert_ne!(sound.chord.timbre, other.chord.timbre);
                assert_ne!(sound.ambience, other.ambience);
            }
        }
    }

    #[test]
    fn only_winter_shakes_the_sleigh_bells() {
        assert_eq!(SEASONS.map(|season| SeasonSound::of(season).jingles), [false, false, false, true]);
    }

    #[test]
    fn only_summer_has_cicadas() {
        let cicadas = SEASONS.map(|season| SeasonSound::of(season).ambience == Ambience::Cicadas);
        assert_eq!(cicadas, [false, true, false, false]);
    }

    #[test]
    fn winter_is_minor_and_rings_a_celesta() {
        let winter = SeasonSound::of(Season::Winter);
        assert!(winter.key.is_minor());
        assert_eq!(winter.melody.timbre, Timbre::Celesta);
    }

    #[test]
    fn tempos_slow_down_from_spring_to_autumn() {
        let tempos = SEASONS.map(|season| SeasonSound::of(season).tempo);
        let expected = [72.0, 66.0, 60.0, 63.0];
        assert!(tempos.iter().zip(expected).all(|(tempo, expected)| (tempo - expected).abs() < f32::EPSILON));
        for season in SEASONS {
            let (low, high) = SeasonSound::of(season).melody_range;
            assert!(low >= 0 && high - low >= 7, "{season:?}");
        }
    }
}
