//! Gli sfondi mentre arrivano (ADR 0017): finché il dipinto di una stagione manca, il giardino è
//! del colore medio di quel dipinto; quando arriva, il dipinto sfuma sopra il colore.
//!
//! Un dipinto che arriva prima che la sua stagione si veda compare subito, senza sfumare: su macOS
//! tutti gli sfondi arrivano prima del primo frame, e il gioco si vede come sempre.

use core::time::Duration;

use hirahira_core::Season;
use hirahira_game::Background;

use crate::painting::season_index;

/// Il colore medio di ogni dipinto, in sRGB, dalla primavera all'inverno: la media dei pixel
/// degli sfondi in `assets/build`. Un test controlla che resti quella dei dipinti.
const TONES: [[f32; 3]; 4] =
    [[0.740, 0.662, 0.578], [0.461, 0.522, 0.362], [0.593, 0.438, 0.304], [0.654, 0.702, 0.751]];

/// Il colore medio del dipinto di `season`, in sRGB.
#[must_use]
pub const fn tone(season: Season) -> [f32; 3] {
    TONES[season_index(season)]
}

/// A che punto è il dipinto di una stagione.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Arrival {
    /// Non è ancora arrivato; `seen` se intanto il suo colore si è già visto.
    Awaited { seen: bool },
    /// È arrivato da tanti secondi e sta sfumando sopra il colore.
    Fading(f32),
    /// È appeso: si vede solo il dipinto.
    Hung,
}

/// Come disegnare lo sfondo di una stagione: il colore medio sotto, il dipinto sopra.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// Il colore medio da stendere su tutta la finestra, premoltiplicato; `None` se il dipinto lo
    /// copre tutto.
    pub tone: Option<[f32; 4]>,
    /// L'opacità del dipinto; `None` se non c'è ancora.
    pub painting: Option<f32>,
}

/// I dipinti delle quattro stagioni: quali sono arrivati e quanto si vedono.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrops {
    arrivals: [Arrival; 4],
}

impl Default for Backdrops {
    /// Nessun dipinto è ancora arrivato.
    fn default() -> Self {
        Self { arrivals: [Arrival::Awaited { seen: false }; 4] }
    }
}

impl Backdrops {
    /// Quanto dura la sfumatura dal colore al dipinto appena arrivato.
    pub const FADE: Duration = Duration::from_millis(800);
    /// Tutti i dipinti sono appesi.
    pub const HUNG: Self = Self { arrivals: [Arrival::Hung; 4] };

    /// Il frame sta per mostrare `background`: i colori delle stagioni che si vedono sono visti, e
    /// i loro dipinti, se arrivano dopo, sfumeranno.
    pub fn look(&mut self, background: &Background) {
        self.see(background.season);
        if background.mix < 1.0 {
            self.see(background.previous);
        }
    }

    fn see(&mut self, season: Season) {
        if let Arrival::Awaited { seen } = &mut self.arrivals[season_index(season)] {
            *seen = true;
        }
    }

    /// È arrivato il dipinto di `season`: sfuma se il suo colore si è già visto, altrimenti si
    /// appende subito. Un dipinto che arriva di nuovo non ricomincia la sfumatura.
    pub fn hang(&mut self, season: Season) {
        let arrival = &mut self.arrivals[season_index(season)];
        if let Arrival::Awaited { seen } = *arrival {
            *arrival = if seen { Arrival::Fading(0.0) } else { Arrival::Hung };
        }
    }

    /// È passato `elapsed` dal frame precedente: le sfumature vanno avanti.
    pub fn advance(&mut self, elapsed: Duration) {
        let fade = Self::FADE.as_secs_f32();
        for arrival in &mut self.arrivals {
            if let Arrival::Fading(seconds) = *arrival {
                let seconds = seconds + elapsed.as_secs_f32();
                *arrival = if seconds >= fade { Arrival::Hung } else { Arrival::Fading(seconds) };
            }
        }
    }

    /// Quanto si vede il dipinto di `season` sopra il suo colore, da 0, non arrivato, a 1, appeso.
    #[must_use]
    pub fn presence(&self, season: Season) -> f32 {
        match self.arrivals[season_index(season)] {
            Arrival::Awaited { .. } => 0.0,
            Arrival::Fading(seconds) => smoothstep(seconds / Self::FADE.as_secs_f32()),
            Arrival::Hung => 1.0,
        }
    }

    /// Lo sfondo di `season` visibile per `opacity`, da 0 a 1: il colore e il dipinto, uno sopra
    /// l'altro, si fondono come un solo strato con quell'opacità sopra ciò che c'è sotto.
    #[must_use]
    pub fn layer(&self, season: Season, opacity: f32) -> Layer {
        let presence = self.presence(season);
        let painted = opacity * presence;
        // Il dipinto copre `painted` del colore: il colore si stende un po' più opaco, perché
        // colore e dipinto insieme valgano `opacity` e il dipinto ne prenda `presence`.
        let veil = opacity * (1.0 - presence) / (1.0 - painted).max(f32::EPSILON);
        let [red, green, blue] = tone(season);
        Layer {
            tone: (presence < 1.0).then_some([red * veil, green * veil, blue * veil, veil]),
            painting: (presence > 0.0).then_some(painted),
        }
    }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
#[allow(clippy::float_cmp, reason = "i valori attesi sono calcolati con le stesse operazioni")]
mod tests {
    use hirahira_core::{PairKinds, Variety};
    use hirahira_game::{Morph, Scene};

    use super::*;
    use crate::frame::{Draw, Frame, Texture};
    use crate::layout::Layout;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    fn shown(season: Season, previous: Season, mix: f32) -> Background {
        Background { season, previous, mix, tint: [1.0; 3] }
    }

    /// Fonde lo strato sopra un colore di fondo, come la GPU con l'alfa premoltiplicato.
    fn composite(layer: Layer, painting: [f32; 3], below: [f32; 3]) -> [f32; 3] {
        let mut colour = below;
        if let Some([red, green, blue, alpha]) = layer.tone {
            colour = [0, 1, 2].map(|channel| [red, green, blue][channel] + colour[channel] * (1.0 - alpha));
        }
        if let Some(alpha) = layer.painting {
            colour = [0, 1, 2].map(|channel| painting[channel] * alpha + colour[channel] * (1.0 - alpha));
        }
        colour
    }

    #[test]
    fn before_any_painting_arrives_every_season_is_its_average_colour() {
        let backdrops = Backdrops::default();
        for season in [Season::Spring, Season::Summer, Season::Autumn, Season::Winter] {
            assert!(close(backdrops.presence(season), 0.0));
            let [red, green, blue] = tone(season);
            assert_eq!(
                backdrops.layer(season, 1.0),
                Layer { tone: Some([red, green, blue, 1.0]), painting: None }
            );
        }
    }

    #[test]
    fn a_painting_that_arrives_before_its_season_is_seen_hangs_at_once() {
        let mut backdrops = Backdrops::default();
        backdrops.hang(Season::Spring);
        assert!(close(backdrops.presence(Season::Spring), 1.0));
        assert_eq!(backdrops.layer(Season::Spring, 0.5), Layer { tone: None, painting: Some(0.5) });
    }

    #[test]
    fn a_painting_that_arrives_while_its_colour_shows_fades_in() {
        let mut backdrops = Backdrops::default();
        backdrops.look(&shown(Season::Spring, Season::Spring, 1.0));
        backdrops.hang(Season::Spring);
        assert!(close(backdrops.presence(Season::Spring), 0.0), "appena arrivato non si vede ancora");
        backdrops.advance(Backdrops::FADE / 2);
        assert!(close(backdrops.presence(Season::Spring), 0.5), "a metà sfumatura si vede a metà");
        let layer = backdrops.layer(Season::Spring, 1.0);
        assert!(layer.tone.is_some() && layer.painting.is_some(), "colore e dipinto insieme");
        backdrops.advance(Backdrops::FADE);
        assert!(close(backdrops.presence(Season::Spring), 1.0), "a fine sfumatura è appeso");
        assert_eq!(backdrops.layer(Season::Spring, 1.0), Layer { tone: None, painting: Some(1.0) });
        backdrops.advance(Backdrops::FADE);
        assert!(close(backdrops.presence(Season::Summer), 0.0), "l'estate aspetta ancora");
    }

    #[test]
    fn the_fade_starts_slowly_and_ends_gently() {
        let mut backdrops = Backdrops::default();
        backdrops.look(&shown(Season::Winter, Season::Winter, 1.0));
        backdrops.hang(Season::Winter);
        backdrops.advance(Backdrops::FADE / 10);
        let early = backdrops.presence(Season::Winter);
        assert!(early > 0.0 && early < 0.1);
        backdrops.advance(Backdrops::FADE * 8 / 10);
        let late = backdrops.presence(Season::Winter);
        assert!(late > 0.9 && late < 1.0);
    }

    #[test]
    fn a_painting_that_arrives_again_does_not_start_over() {
        let mut backdrops = Backdrops::default();
        backdrops.look(&shown(Season::Summer, Season::Summer, 1.0));
        backdrops.hang(Season::Summer);
        backdrops.advance(Backdrops::FADE / 2);
        backdrops.hang(Season::Summer);
        assert!(close(backdrops.presence(Season::Summer), 0.5));
        let mut hung = Backdrops::HUNG;
        hung.hang(Season::Summer);
        hung.look(&shown(Season::Summer, Season::Autumn, 0.0));
        assert_eq!(hung, Backdrops::HUNG, "guardare un dipinto appeso non cambia niente");
    }

    #[test]
    fn during_a_change_of_season_both_seasons_are_seen() {
        let mut backdrops = Backdrops::default();
        backdrops.look(&shown(Season::Summer, Season::Spring, 0.3));
        backdrops.look(&shown(Season::Autumn, Season::Autumn, 1.0));
        for season in [Season::Spring, Season::Summer, Season::Autumn] {
            backdrops.hang(season);
            assert!(close(backdrops.presence(season), 0.0), "{season:?} sfuma");
        }
        backdrops.hang(Season::Winter);
        assert!(close(backdrops.presence(Season::Winter), 1.0), "l'inverno non si è visto");
    }

    #[test]
    fn colour_and_painting_blend_like_a_single_layer_with_the_season_opacity() {
        let painting = [0.9, 0.1, 0.4];
        let below = [0.2, 0.3, 0.8];
        let mut backdrops = Backdrops::default();
        backdrops.look(&shown(Season::Autumn, Season::Autumn, 1.0));
        backdrops.hang(Season::Autumn);
        for step in 0..=4 {
            backdrops.advance(if step == 0 { Duration::ZERO } else { Backdrops::FADE / 4 });
            let presence = backdrops.presence(Season::Autumn);
            for opacity in [0.0, 0.25, 0.6, 1.0] {
                let expected = [0, 1, 2].map(|channel| {
                    let layer =
                        tone(Season::Autumn)[channel] * (1.0 - presence) + painting[channel] * presence;
                    layer * opacity + below[channel] * (1.0 - opacity)
                });
                let got = composite(backdrops.layer(Season::Autumn, opacity), painting, below);
                for channel in 0..3 {
                    assert!(
                        (got[channel] - expected[channel]).abs() < 1e-4,
                        "presenza {presence}, opacità {opacity}: {got:?} invece di {expected:?}"
                    );
                }
            }
        }
    }

    fn garden(season: Season, previous: Season, mix: f32) -> Scene {
        let pair = PairKinds { pivot: Variety::First, satellite: Variety::Second };
        Scene {
            background: shown(season, previous, mix),
            sprites: Vec::new(),
            preview: [pair, pair],
            preview_morph: [Morph::DONE; 2],
            score: 0,
            chain: 0,
            grey: 0.0,
        }
    }

    fn textures(frame: &Frame) -> Vec<Texture> {
        frame
            .batches
            .iter()
            .filter_map(|batch| match batch.draw {
                Draw::Sprites(texture) => Some(texture),
                Draw::Petals(_) | Draw::Ink(_) | Draw::Ornaments | Draw::Letter(_) => None,
            })
            .collect()
    }

    #[test]
    fn while_the_painting_is_awaited_the_frame_lays_the_season_colour_over_the_whole_window() {
        let layout = Layout::new(1600, 900);
        let scene = garden(Season::Summer, Season::Summer, 1.0);
        let frame = Frame::with_backdrops(&scene, &layout, &Backdrops::default());
        let painted = Frame::new(&scene, &layout);
        assert_eq!(textures(&frame)[0], Texture::Tone, "il colore, non il dipinto che non c'è");
        assert!(!textures(&frame).contains(&Texture::Background(Season::Summer)));
        let veil = frame.instances[0];
        let [red, green, blue] = tone(Season::Summer);
        assert_eq!(veil.colour, [red, green, blue, 1.0]);
        assert_eq!(veil.centre, painted.instances[0].centre, "copre la finestra come il dipinto");
        assert_eq!(frame.instances.len(), painted.instances.len(), "un colore al posto del dipinto");
    }

    #[test]
    fn while_the_painting_fades_in_the_frame_draws_the_colour_then_the_painting() {
        let layout = Layout::new(1600, 900);
        let mut backdrops = Backdrops::default();
        let scene = garden(Season::Spring, Season::Spring, 1.0);
        backdrops.look(&scene.background);
        backdrops.hang(Season::Spring);
        backdrops.advance(Backdrops::FADE / 2);
        let frame = Frame::with_backdrops(&scene, &layout, &backdrops);
        assert_eq!(textures(&frame)[..2], [Texture::Tone, Texture::Background(Season::Spring)]);
        assert_eq!(frame.instances[1].colour, [0.5; 4], "il dipinto a metà");
        backdrops.advance(Backdrops::FADE);
        assert_eq!(
            Frame::with_backdrops(&scene, &layout, &backdrops),
            Frame::new(&scene, &layout),
            "a sfumatura finita il frame è quello di sempre"
        );
    }

    #[test]
    fn during_a_change_of_season_each_season_shows_its_colour_or_its_painting() {
        let layout = Layout::new(1600, 900);
        let mut backdrops = Backdrops::default();
        backdrops.hang(Season::Spring);
        let scene = garden(Season::Summer, Season::Spring, 0.25);
        let frame = Frame::with_backdrops(&scene, &layout, &backdrops);
        // La primavera è arrivata e si vede il dipinto; dell'estate, che manca, il colore.
        assert_eq!(textures(&frame), [Texture::Background(Season::Spring), Texture::Tone]);
        let [red, green, blue] = tone(Season::Summer);
        assert_eq!(frame.instances[1].colour, [red * 0.25, green * 0.25, blue * 0.25, 0.25]);
    }
}
