//! The backgrounds bundled in the program, for macOS (ADR 0017 and 0050): the adapter of the
//! [`Gallery`] port that downloads nothing. In the browser this module is absent, and the paintings
//! add no weight to the wasm.

use core::future::{Future, ready};

use hirahira_garden::Season;

use crate::gpu::Error;
use crate::painting::{Gallery, Painting};
use crate::webp;

/// Every WebP of `assets/build`, from the file name, without extension, to its bytes: the table is
/// written by `build.rs`, and a new painting gets into it by itself.
const PAINTINGS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/paintings.rs"));

/// The gallery of the backgrounds bundled in the program: every painting is ready at once.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bundled;

impl Bundled {
    /// The bytes of the WebP named `file`, if it is in the program.
    fn find(file: &str) -> Option<&'static [u8]> {
        PAINTINGS.iter().find(|(name, _)| *name == file).map(|(_, bytes)| *bytes)
    }
}

impl Gallery for Bundled {
    type Error = Error;

    fn painting(&self, season: Season) -> impl Future<Output = Result<Painting, Error>> {
        let file = season.set().backdrop.file;
        let decoded = Self::find(file)
            .ok_or(Error::Missing(file))
            .and_then(|bytes| webp::decode(bytes).map(Painting::Pixels).map_err(Error::Asset));
        ready(decoded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block_on;

    #[test]
    fn every_season_of_every_arena_finds_its_painting_in_the_program_and_in_the_browser() {
        let web = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/build/web");
        for season in Season::all() {
            let file = season.set().backdrop.file;
            assert!(Bundled::find(file).is_some(), "{file}.webp is in the program");
            assert!(web.join(format!("{file}.webp")).is_file(), "{file}.webp is downloaded in the browser");
        }
        assert_eq!(Bundled::find("atlantis"), None);
        assert_eq!(Error::Missing("atlantis").to_string(), "missing painting atlantis");
    }

    #[test]
    fn every_bundled_painting_is_an_opaque_picture_of_the_game_size() {
        for season in Season::all() {
            let Painting::Pixels(image) = block_on(Bundled.painting(season)).unwrap();
            assert_eq!((image.width, image.height), (1920, 1080));
            assert_eq!(image.pixels.len(), 4 * 1920 * 1080);
            assert!(image.pixels.chunks(4).all(|pixel| pixel[3] == 255), "a background is fully opaque");
        }
    }

    #[test]
    fn the_colour_shown_while_a_painting_arrives_is_its_average() {
        for season in Season::all() {
            let Painting::Pixels(image) = block_on(Bundled.painting(season)).unwrap();
            let count = f64::from(image.width * image.height);
            let average = [0, 1, 2].map(|channel| {
                let sum: f64 = image.pixels.chunks(4).map(|pixel| f64::from(pixel[channel])).sum();
                sum / count / 255.0
            });
            for (expected, got) in season.set().backdrop.tone.into_iter().zip(average) {
                assert!((f64::from(expected) - got).abs() < 0.002, "{season:?}: {average:?}");
            }
        }
    }
}
