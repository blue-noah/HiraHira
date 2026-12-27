//! The backgrounds while they arrive (ADR 0017): as long as a season's painting is missing, the garden
//! is the average colour of that painting; when it arrives, the painting fades in over the colour.
//!
//! A painting that arrives before its season is seen appears at once, without fading: on macOS
//! all the backgrounds arrive before the first frame, and the game looks as it always does.

use core::time::Duration;

use hirahira_game::Background;
use hirahira_garden::Season;

/// The average colour of the painting of `season`, in sRGB: the catalogue states it, and a test checks
/// that it stays the average of the painting's pixels.
#[must_use]
pub const fn tone(season: Season) -> [f32; 3] {
    season.set().backdrop.tone
}

/// How far along a season's painting is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Arrival {
    /// It has not arrived yet; `seen` if its colour has already been seen meanwhile.
    Awaited { seen: bool },
    /// It arrived this many seconds ago and is fading in over the colour.
    Fading(f32),
    /// It is hung: only the painting is seen.
    Hung,
}

/// How to draw a season's background: the average colour below, the painting above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// The average colour to spread over the whole window, premultiplied; `None` if the painting
    /// covers it entirely.
    pub tone: Option<[f32; 4]>,
    /// The painting's opacity; `None` if it is not there yet.
    pub painting: Option<f32>,
}

/// The paintings of all the catalogue's seasons: which have arrived and how much they show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrops {
    arrivals: [Arrival; Season::COUNT],
}

impl Default for Backdrops {
    /// No painting has arrived yet.
    fn default() -> Self {
        Self { arrivals: [Arrival::Awaited { seen: false }; Season::COUNT] }
    }
}

impl Backdrops {
    /// How long the fade from the colour to the newly arrived painting lasts.
    pub const FADE: Duration = Duration::from_millis(800);
    /// All the paintings are hung.
    pub const HUNG: Self = Self { arrivals: [Arrival::Hung; Season::COUNT] };

    /// The frame is about to show `background`: the colours of the seasons on show are seen, and
    /// their paintings, if they arrive later, will fade in.
    pub fn look(&mut self, background: &Background) {
        self.see(background.season);
        if background.mix < 1.0 {
            self.see(background.previous);
        }
    }

    fn see(&mut self, season: Season) {
        if let Arrival::Awaited { seen } = &mut self.arrivals[season.slot()] {
            *seen = true;
        }
    }

    /// The painting of `season` has arrived: it fades in if its colour has already been seen, otherwise
    /// it is hung at once. A painting that arrives again does not restart the fade.
    pub fn hang(&mut self, season: Season) {
        let arrival = &mut self.arrivals[season.slot()];
        if let Arrival::Awaited { seen } = *arrival {
            *arrival = if seen { Arrival::Fading(0.0) } else { Arrival::Hung };
        }
    }

    /// `elapsed` has passed since the previous frame: the fades move on.
    pub fn advance(&mut self, elapsed: Duration) {
        let fade = Self::FADE.as_secs_f32();
        for arrival in &mut self.arrivals {
            if let Arrival::Fading(seconds) = *arrival {
                let seconds = seconds + elapsed.as_secs_f32();
                *arrival = if seconds >= fade { Arrival::Hung } else { Arrival::Fading(seconds) };
            }
        }
    }

    /// How much the painting of `season` shows over its colour, from 0, not arrived, to 1, hung.
    #[must_use]
    pub fn presence(&self, season: Season) -> f32 {
        match self.arrivals[season.slot()] {
            Arrival::Awaited { .. } => 0.0,
            Arrival::Fading(seconds) => smoothstep(seconds / Self::FADE.as_secs_f32()),
            Arrival::Hung => 1.0,
        }
    }

    /// The background of `season` visible by `opacity`, from 0 to 1: the colour and the painting, one
    /// over the other, blend like a single layer with that opacity over whatever is below.
    #[must_use]
    pub fn layer(&self, season: Season, opacity: f32) -> Layer {
        let presence = self.presence(season);
        let painted = opacity * presence;
        // The painting covers `painted` of the colour: the colour is spread a little more opaque, so that
        // colour and painting together amount to `opacity` and the painting takes `presence` of it.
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
#[allow(clippy::float_cmp, reason = "the expected values are computed with the same operations")]
mod tests {
    use hirahira_core::{PairKinds, Variety};
    use hirahira_game::{Morph, Scene};

    use super::*;

    /// The seasons of the Japanese garden.
    const SPRING: Season = japan(0);
    const SUMMER: Season = japan(1);
    const AUTUMN: Season = japan(2);
    const WINTER: Season = japan(3);

    const fn japan(index: usize) -> Season {
        Season::new(0, index).unwrap()
    }
    use crate::frame::{Draw, Frame, Texture};
    use crate::layout::Layout;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    fn shown(season: Season, previous: Season, mix: f32) -> Background {
        Background { season, previous, mix, tint: [1.0; 3] }
    }

    /// Blends the layer over a base colour, like the GPU with premultiplied alpha.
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
        for season in (0..4).map(japan) {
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
        backdrops.hang(SPRING);
        assert!(close(backdrops.presence(SPRING), 1.0));
        assert_eq!(backdrops.layer(SPRING, 0.5), Layer { tone: None, painting: Some(0.5) });
    }

    #[test]
    fn a_painting_that_arrives_while_its_colour_shows_fades_in() {
        let mut backdrops = Backdrops::default();
        backdrops.look(&shown(SPRING, SPRING, 1.0));
        backdrops.hang(SPRING);
        assert!(close(backdrops.presence(SPRING), 0.0), "just arrived, it does not show yet");
        backdrops.advance(Backdrops::FADE / 2);
        assert!(close(backdrops.presence(SPRING), 0.5), "halfway through the fade it shows halfway");
        let layer = backdrops.layer(SPRING, 1.0);
        assert!(layer.tone.is_some() && layer.painting.is_some(), "colour and painting together");
        backdrops.advance(Backdrops::FADE);
        assert!(close(backdrops.presence(SPRING), 1.0), "at the end of the fade it is hung");
        assert_eq!(backdrops.layer(SPRING, 1.0), Layer { tone: None, painting: Some(1.0) });
        backdrops.advance(Backdrops::FADE);
        assert!(close(backdrops.presence(SUMMER), 0.0), "summer is still waiting");
    }

    #[test]
    fn the_fade_starts_slowly_and_ends_gently() {
        let mut backdrops = Backdrops::default();
        backdrops.look(&shown(WINTER, WINTER, 1.0));
        backdrops.hang(WINTER);
        backdrops.advance(Backdrops::FADE / 10);
        let early = backdrops.presence(WINTER);
        assert!(early > 0.0 && early < 0.1);
        backdrops.advance(Backdrops::FADE * 8 / 10);
        let late = backdrops.presence(WINTER);
        assert!(late > 0.9 && late < 1.0);
    }

    #[test]
    fn a_painting_that_arrives_again_does_not_start_over() {
        let mut backdrops = Backdrops::default();
        backdrops.look(&shown(SUMMER, SUMMER, 1.0));
        backdrops.hang(SUMMER);
        backdrops.advance(Backdrops::FADE / 2);
        backdrops.hang(SUMMER);
        assert!(close(backdrops.presence(SUMMER), 0.5));
        let mut hung = Backdrops::HUNG;
        hung.hang(SUMMER);
        hung.look(&shown(SUMMER, AUTUMN, 0.0));
        assert_eq!(hung, Backdrops::HUNG, "looking at a hung painting changes nothing");
    }

    #[test]
    fn during_a_change_of_season_both_seasons_are_seen() {
        let mut backdrops = Backdrops::default();
        backdrops.look(&shown(SUMMER, SPRING, 0.3));
        backdrops.look(&shown(AUTUMN, AUTUMN, 1.0));
        for season in [SPRING, SUMMER, AUTUMN] {
            backdrops.hang(season);
            assert!(close(backdrops.presence(season), 0.0), "{season:?} fades in");
        }
        backdrops.hang(WINTER);
        assert!(close(backdrops.presence(WINTER), 1.0), "winter has not been seen");
    }

    #[test]
    fn colour_and_painting_blend_like_a_single_layer_with_the_season_opacity() {
        let painting = [0.9, 0.1, 0.4];
        let below = [0.2, 0.3, 0.8];
        let mut backdrops = Backdrops::default();
        backdrops.look(&shown(AUTUMN, AUTUMN, 1.0));
        backdrops.hang(AUTUMN);
        for step in 0..=4 {
            backdrops.advance(if step == 0 { Duration::ZERO } else { Backdrops::FADE / 4 });
            let presence = backdrops.presence(AUTUMN);
            for opacity in [0.0, 0.25, 0.6, 1.0] {
                let expected = [0, 1, 2].map(|channel| {
                    let layer = tone(AUTUMN)[channel] * (1.0 - presence) + painting[channel] * presence;
                    layer * opacity + below[channel] * (1.0 - opacity)
                });
                let got = composite(backdrops.layer(AUTUMN, opacity), painting, below);
                for channel in 0..3 {
                    assert!(
                        (got[channel] - expected[channel]).abs() < 1e-4,
                        "presence {presence}, opacity {opacity}: {got:?} instead of {expected:?}"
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
            wind: None,
            garden: [None; hirahira_game::PLANTS],
            preview_morph: [Morph::DONE; 2],
            score: 0,
            best: None,
            left: None,
            chain: 0,
            grey: 0.0,
            pause: None,
        }
    }

    fn textures(frame: &Frame) -> Vec<Texture> {
        frame
            .batches
            .iter()
            .filter_map(|batch| match batch.draw {
                Draw::Sprites(texture) => Some(texture),
                Draw::Petals(_) | Draw::Ink(_) | Draw::Ornaments | Draw::Letter(_) | Draw::Figures => None,
            })
            .collect()
    }

    #[test]
    fn while_the_painting_is_awaited_the_frame_lays_the_season_colour_over_the_whole_window() {
        let layout = Layout::new(1600, 900);
        let scene = garden(SUMMER, SUMMER, 1.0);
        let frame = Frame::with_backdrops(&scene, &layout, &Backdrops::default());
        let painted = Frame::new(&scene, &layout);
        assert_eq!(textures(&frame)[0], Texture::Tone, "the colour, not the painting that is missing");
        assert!(!textures(&frame).contains(&Texture::Background(SUMMER)));
        let veil = frame.instances[0];
        let [red, green, blue] = tone(SUMMER);
        assert_eq!(veil.colour, [red, green, blue, 1.0]);
        assert_eq!(veil.centre, painted.instances[0].centre, "it covers the window like the painting");
        assert_eq!(frame.instances.len(), painted.instances.len(), "a colour in place of the painting");
    }

    #[test]
    fn while_the_painting_fades_in_the_frame_draws_the_colour_then_the_painting() {
        let layout = Layout::new(1600, 900);
        let mut backdrops = Backdrops::default();
        let scene = garden(SPRING, SPRING, 1.0);
        backdrops.look(&scene.background);
        backdrops.hang(SPRING);
        backdrops.advance(Backdrops::FADE / 2);
        let frame = Frame::with_backdrops(&scene, &layout, &backdrops);
        assert_eq!(textures(&frame)[..2], [Texture::Tone, Texture::Background(SPRING)]);
        assert_eq!(frame.instances[1].colour, [0.5; 4], "the painting halfway");
        backdrops.advance(Backdrops::FADE);
        assert_eq!(
            Frame::with_backdrops(&scene, &layout, &backdrops),
            Frame::new(&scene, &layout),
            "once the fade is over the frame is the usual one"
        );
    }

    #[test]
    fn during_a_change_of_season_each_season_shows_its_colour_or_its_painting() {
        let layout = Layout::new(1600, 900);
        let mut backdrops = Backdrops::default();
        backdrops.hang(SPRING);
        let scene = garden(SUMMER, SPRING, 0.25);
        let frame = Frame::with_backdrops(&scene, &layout, &backdrops);
        // Spring has arrived and its painting shows; of summer, which is missing, the colour.
        assert_eq!(textures(&frame), [Texture::Background(SPRING), Texture::Tone]);
        let [red, green, blue] = tone(SUMMER);
        assert_eq!(frame.instances[1].colour, [red * 0.25, green * 0.25, blue * 0.25, 0.25]);
    }
}
