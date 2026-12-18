//! The assets: in the executable only the score digits, packed ([`crate::unpack`]), and the card
//! of the question before quitting, written at compile time with the fonts ([`question::card`]);
//! those of the seasons, the garden paintings with the kakejiku and ema already painted in, the
//! flower sheets and the flowers for the sprites with their banks, are in `HiraHira.dat`, next to
//! the executable, and are read one season at a time ([`crate::loader`]).
//!
//! The Makefile writes `HiraHira.dat`, lining up for each season, from spring to winter, the
//! painting, the flower sheet and the flowers for the sprites. Their sizes are read here at compile
//! time, from the same files: the bytes do not go into the executable. Of the flowers for the
//! sprites only the part before the sway frames goes into `HiraHira.dat`
//! ([`Banks::sheet_bytes`]): the game does not use them yet, and with them the file would not fit
//! on the disk.
//!
//! The digits and the card are in a section of their own, `.assets`, which becomes a data hunk
//! separate from the code's (`game.ld`). The code names them with absolute addresses, thanks to the
//! "large" code model.

use crate::formats::Banks;
use crate::question;

macro_rules! asset {
    ($name:ident, $file:literal) => {
        #[unsafe(link_section = ".assets")]
        static $name: [u8; include_bytes!(concat!("../../../assets/build/amiga/", $file)).len()] =
            *include_bytes!(concat!("../../../assets/build/amiga/", $file));
    };
}

/// The size of an asset of `HiraHira.dat`.
macro_rules! size {
    ($file:literal) => {
        include_bytes!(concat!("../../../assets/build/amiga/", $file)).len() as u32
    };
}

/// The size of the flowers for the sprites in `HiraHira.dat`: the `.hhb` without its sway frames.
macro_rules! sprites {
    ($file:literal) => {
        Banks::sheet_bytes(include_bytes!(concat!("../../../assets/build/amiga/", $file)))
    };
}

asset!(DIGITS, "digits.hhs");
asset!(METRICS, "digits.metrics");

/// The card of the question before quitting, written at compile time with the 18-pixel font of the
/// assets and packed ([`question::packed_card`]): the font does not go into the executable.
#[unsafe(link_section = ".assets")]
static CARD: [u8; question::PACKED] = question::packed_card(&question::Font::new(
    include_bytes!("../../../assets/build/amiga/font-18.planes"),
    include_bytes!("../../../assets/build/amiga/font-18.metrics"),
));

/// The sizes of the parts of each season in `HiraHira.dat`, in their order: the painting, the
/// flower sheet, the flowers for the sprites without the sway frames.
#[allow(clippy::cast_possible_truncation, reason = "assets of a few hundred KB")]
const PARTS: [[u32; 3]; 4] = [
    [size!("garden-spring.hhp"), size!("blossoms-spring.hhs"), sprites!("sprites-spring.hhb")],
    [size!("garden-summer.hhp"), size!("blossoms-summer.hhs"), sprites!("sprites-summer.hhb")],
    [size!("garden-autumn.hhp"), size!("blossoms-autumn.hhs"), sprites!("sprites-autumn.hhb")],
    [size!("garden-winter.hhp"), size!("blossoms-winter.hhs"), sprites!("sprites-winter.hhb")],
];

/// The bytes of season `season`, from 0, spring, to 3, winter.
#[must_use]
pub const fn season_bytes(season: usize) -> u32 {
    let parts = PARTS[season % 4];
    parts[0] + parts[1] + parts[2]
}

/// Where season `season` starts in `HiraHira.dat`.
#[must_use]
pub const fn season_offset(season: usize) -> u32 {
    let mut offset = 0;
    let mut before = 0;
    while before < season % 4 {
        offset += season_bytes(before);
        before += 1;
    }
    offset
}

/// The bytes of the largest season: the block that holds them all, one at a time.
pub const SEASON_BYTES: u32 = {
    let mut most = 0;
    let mut season = 0;
    while season < 4 {
        if season_bytes(season) > most {
            most = season_bytes(season);
        }
        season += 1;
    }
    most
};

/// The three parts of a season read: the painting, the flower sheet, the flowers for the sprites.
#[must_use]
pub fn parts(season: usize, bytes: &[u8]) -> (&[u8], &[u8], &[u8]) {
    let [painting, blossoms, _] = PARTS[season % 4].map(|size| size as usize);
    let (painting_bytes, rest) = bytes.split_at(painting.min(bytes.len()));
    let (blossoms_bytes, sprites_bytes) = rest.split_at(blossoms.min(rest.len()));
    (painting_bytes, blossoms_bytes, sprites_bytes)
}

/// The sheet of the score digits.
#[must_use]
pub fn digits() -> &'static [u8] {
    &DIGITS
}

/// The metrics of the score digits.
#[must_use]
pub fn metrics() -> &'static [u8] {
    &METRICS
}

/// The card of the question before quitting, packed.
#[must_use]
pub fn card() -> &'static [u8; question::PACKED] {
    &CARD
}
