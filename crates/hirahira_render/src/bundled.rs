//! Gli sfondi inclusi nel programma, per macOS (ADR 0007 e 0017): l'adapter della porta
//! [`Gallery`] che non scarica niente. Nel browser questo modulo non c'è, e i dipinti non pesano
//! sul wasm.

use core::future::{Future, ready};

use hirahira_core::Season;

use crate::gpu::Error;
use crate::painting::{Gallery, Painting, season_index};
use crate::qoi;

const BACKGROUNDS: [&[u8]; 4] = [
    include_bytes!("../../../assets/build/garden-spring.qoi"),
    include_bytes!("../../../assets/build/garden-summer.qoi"),
    include_bytes!("../../../assets/build/garden-autumn.qoi"),
    include_bytes!("../../../assets/build/garden-winter.qoi"),
];

/// La galleria degli sfondi inclusi nel programma: ogni dipinto è subito pronto.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bundled;

impl Gallery for Bundled {
    type Error = Error;

    fn painting(&self, season: Season) -> impl Future<Output = Result<Painting, Error>> {
        ready(qoi::decode(BACKGROUNDS[season_index(season)]).map(Painting::Pixels).map_err(Error::Asset))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backdrop::tone;
    use crate::block_on;

    #[test]
    fn every_bundled_painting_is_an_opaque_picture_of_the_game_size() {
        for season in [Season::Spring, Season::Summer, Season::Autumn, Season::Winter] {
            let Painting::Pixels(image) = block_on(Bundled.painting(season)).unwrap();
            assert_eq!((image.width, image.height), (1280, 720));
            assert_eq!(image.pixels.len(), 4 * 1280 * 720);
            assert!(image.pixels.chunks(4).all(|pixel| pixel[3] == 255), "uno sfondo è tutto opaco");
        }
    }

    #[test]
    fn the_colour_shown_while_a_painting_arrives_is_its_average() {
        for season in [Season::Spring, Season::Summer, Season::Autumn, Season::Winter] {
            let Painting::Pixels(image) = block_on(Bundled.painting(season)).unwrap();
            let count = f64::from(image.width * image.height);
            let average = [0, 1, 2].map(|channel| {
                let sum: f64 = image.pixels.chunks(4).map(|pixel| f64::from(pixel[channel])).sum();
                sum / count / 255.0
            });
            for (expected, got) in tone(season).into_iter().zip(average) {
                assert!((f64::from(expected) - got).abs() < 0.002, "{season:?}: {average:?}");
            }
        }
    }
}
