//! The background paintings and the port they arrive through (ADR 0017).
//!
//! On macOS the paintings are bundled in the program and all arrive before the first frame; in the
//! browser they are downloaded separately, one after the other, and the browser decodes them. What
//! brings them is an adapter of the [`Gallery`] port; the order in which they arrive is decided by
//! [`hang_in_order`], the same for everyone.

use core::future::Future;
use core::time::Duration;

use hirahira_garden::Season;

/// An RGBA image with 8 bits per channel, row by row from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The pixels, four bytes each.
    pub pixels: Vec<u8>,
}

/// The painting of a background, ready to upload to the GPU.
#[derive(Debug)]
pub enum Painting {
    /// Pixels already decoded by the game: the backgrounds bundled in the program.
    Pixels(Image),
    /// An image decoded by the browser, which the GPU copies without going through the wasm.
    #[cfg(target_arch = "wasm32")]
    Bitmap(web_sys::ImageBitmap),
}

/// The port of the painted backgrounds: the painting of every season arrives from here.
pub trait Gallery {
    /// Why a painting does not arrive.
    type Error;

    /// The painting of the season `season`, when it is ready: the one of its background in the
    /// catalogue, [`hirahira_garden::Backdrop`].
    fn painting(&self, season: Season) -> impl Future<Output = Result<Painting, Self::Error>>;
}

/// Asks the gallery for the paintings of all the seasons of the arena of `first`, one at a time and
/// in the order of [`loading_order`], and hands each one to `deliver` as soon as it arrives. A
/// missing painting does not stop the others: `deliver` receives the error and the next season
/// follows. Those missing are asked for again after each of the [`WAITS`], which `rest` lets pass:
/// the network comes and goes.
pub async fn hang_in_order<G: Gallery>(
    gallery: &G,
    first: Season,
    rest: impl AsyncFn(Duration),
    mut deliver: impl FnMut(Season, Result<Painting, G::Error>),
) {
    let mut missing: Vec<Season> = loading_order(first).collect();
    let mut waits = WAITS.into_iter();
    loop {
        let mut still = Vec::new();
        hang(gallery, missing.into_iter(), |season, painting| {
            if painting.is_err() {
                still.push(season);
            }
            deliver(season, painting);
        })
        .await;
        missing = still;
        let Some(wait) = waits.next().filter(|_| !missing.is_empty()) else { return };
        rest(Duration::from_secs(wait)).await;
    }
}

/// The seconds before the paintings that did not arrive are asked for again, each time longer: about
/// half an hour in all, and then the seasons keep their colours.
pub const WAITS: [u64; 7] = [2, 5, 15, 60, 300, 600, 900];

/// Like [`hang_in_order`], and then the seasons of all the other arenas of the catalogue, arena
/// after arena: on macOS the paintings are in the program, and they are all hung before the first
/// frame.
pub async fn hang_everything<G: Gallery>(
    gallery: &G,
    first: Season,
    deliver: impl FnMut(Season, Result<Painting, G::Error>),
) {
    let others = Season::all().filter(move |season| season.arena_index() != first.arena_index());
    hang(gallery, loading_order(first).chain(others), deliver).await;
}

/// Asks for the paintings of `seasons`, one at a time, and hands each one over as soon as it arrives.
async fn hang<G: Gallery>(
    gallery: &G,
    seasons: impl Iterator<Item = Season>,
    mut deliver: impl FnMut(Season, Result<Painting, G::Error>),
) {
    for season in seasons {
        deliver(season, gallery.painting(season).await);
    }
}

/// The order in which an arena's backgrounds arrive: first the one of the season `first`, in which
/// the game starts, then the seasons that follow, in the order the player meets them.
pub fn loading_order(first: Season) -> impl Iterator<Item = Season> {
    let count = first.arena().seasons.len();
    (0..count).map(move |passed| first.after(u16::try_from(passed).unwrap_or(0)))
}

#[cfg(test)]
mod tests {
    use core::cell::RefCell;

    use super::*;
    use crate::block_on;

    /// The season `index` of the Japanese garden: 0 is spring, 3 winter.
    fn japan(index: usize) -> Season {
        Season::new(0, index).unwrap()
    }

    /// A fake gallery: it remembers what it is asked for and has no autumn, or only the second time.
    #[derive(Debug, Default)]
    struct Fake {
        asked: RefCell<Vec<Season>>,
        back: bool,
    }

    impl Gallery for Fake {
        type Error = &'static str;

        fn painting(&self, season: Season) -> impl Future<Output = Result<Painting, Self::Error>> {
            let again = self.asked.borrow().contains(&season);
            self.asked.borrow_mut().push(season);
            let index = u32::try_from(season.index()).unwrap();
            let painting = Painting::Pixels(Image { width: index, height: 1, pixels: Vec::new() });
            core::future::ready(if season == japan(2) && !(self.back && again) {
                Err("missing")
            } else {
                Ok(painting)
            })
        }
    }

    #[test]
    fn the_first_painting_is_the_season_the_game_starts_in_then_the_ones_that_follow() {
        assert_eq!(loading_order(japan(0)).collect::<Vec<_>>(), (0..4).map(japan).collect::<Vec<_>>());
        assert_eq!(loading_order(japan(2)).collect::<Vec<_>>(), [japan(2), japan(3), japan(0), japan(1)]);
    }

    #[test]
    fn every_season_is_asked_in_order_and_the_missing_one_again_after_every_wait() {
        let gallery = Fake::default();
        let (mut delivered, waited) = (Vec::new(), RefCell::new(Vec::new()));
        let rest = async |wait: Duration| waited.borrow_mut().push(wait.as_secs());
        block_on(hang_in_order(&gallery, japan(3), rest, |season, painting| {
            delivered.push((season, painting.map(|Painting::Pixels(image)| image.width)));
        }));
        assert_eq!(gallery.asked.borrow()[..4], loading_order(japan(3)).collect::<Vec<_>>());
        assert_eq!(gallery.asked.borrow()[4..], [japan(2); WAITS.len()]);
        assert_eq!(waited.into_inner(), WAITS);
        assert_eq!(
            delivered[..4],
            [(japan(3), Ok(3)), (japan(0), Ok(0)), (japan(1), Ok(1)), (japan(2), Err("missing"))],
            "every painting arrives with its season, even the missing one"
        );
    }

    #[test]
    fn a_painting_that_arrives_late_is_hung_and_nothing_else_is_asked_for() {
        let gallery = Fake { back: true, ..Fake::default() };
        let (mut delivered, waited) = (Vec::new(), RefCell::new(0));
        let rest = async |_| *waited.borrow_mut() += 1;
        block_on(hang_in_order(&gallery, japan(1), rest, |season, painting| {
            delivered.push((season, painting.is_ok()));
        }));
        let expected = [(1, true), (2, false), (3, true), (0, true), (2, true)];
        assert_eq!(delivered, expected.map(|(index, arrived)| (japan(index), arrived)));
        assert_eq!(waited.into_inner(), 1);
    }

    #[test]
    fn a_missing_painting_does_not_stop_the_ones_after_it() {
        let gallery = Fake::default();
        let mut delivered = Vec::new();
        block_on(hang_in_order(
            &gallery,
            japan(2),
            async |_| (),
            |season, painting| {
                delivered.push((season, painting.is_ok()));
            },
        ));
        assert_eq!(delivered[..4], [(japan(2), false), (japan(3), true), (japan(0), true), (japan(1), true)]);
    }

    #[test]
    fn everything_hangs_the_arena_of_the_game_first_then_every_other_season_of_the_catalogue() {
        let gallery = Fake::default();
        let mut delivered = Vec::new();
        block_on(hang_everything(&gallery, japan(3), |season, _| delivered.push(season)));
        assert_eq!(delivered[..4], loading_order(japan(3)).collect::<Vec<_>>());
        assert_eq!(delivered.len(), Season::COUNT, "every season of every arena, once");
        let mut slots: Vec<usize> = delivered.iter().map(|season| season.slot()).collect();
        slots.sort_unstable();
        assert_eq!(slots, (0..Season::COUNT).collect::<Vec<_>>());
    }
}
