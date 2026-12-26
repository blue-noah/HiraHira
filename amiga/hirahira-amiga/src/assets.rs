//! The assets: in the executable only the score digits, packed ([`crate::unpack`]), and the card
//! of the question before quitting, written and packed by the assets ([`question`]);
//! the sounds and the loader's theme are in `HiraHira.snd` on disk 1 ([`crate::loader`]);
//! the loader's pictures and tables, `loader.hhl` ([`crate::fubuki`]), and those of the seasons,
//! the garden paintings with the kakejiku and ema already painted in, the flower sheets and the
//! flowers for the sprites with their banks, are in `HiraHira.dat`, next to the executable: the
//! loader reads only the sections it shows, when it opens, the game one season at a time
//! ([`crate::loader`]).
//!
//! The Makefile writes `HiraHira.dat`, lining up the loader's file and then, for each season,
//! from spring to winter, the painting, the flower sheet and the flowers for the sprites, each
//! season from a block of 512 bytes ([`season_offset`]). Their
//! sizes are read here at compile time, from the same files: the bytes do not go into the
//! executable. So is the fingerprint of each season's flowers for the sprites ([`banks_print`]):
//! the extras of the second disk name the one their sway frames were made for
//! ([`crate::extras`]). After the four seasons come the words of the service ema
//! ([`crate::service`]), read once after the first painting ([`SERVICE_OFFSET`],
//! [`crate::loader::Loader::want_words`]).
//!
//! The digits and the card are in a section of their own, `.assets`, which becomes a data hunk
//! separate from the code's (`game.ld`). The code names them with absolute addresses, thanks to the
//! "large" code model.

use crate::formats::fingerprint;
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

/// The fingerprint of an asset of `HiraHira.dat`.
macro_rules! print {
    ($file:literal) => {
        fingerprint(include_bytes!(concat!("../../../assets/build/amiga/", $file)))
    };
}

asset!(DIGITS, "digits.hhs");
asset!(METRICS, "digits.metrics");

/// The card of the question before quitting, already written and packed by the assets: a file of
/// another size does not compile.
#[unsafe(link_section = ".assets")]
static CARD: [u8; question::PACKED] = *include_bytes!("../../../assets/build/amiga/question.hhq");

/// The sizes of the parts of each season in `HiraHira.dat`, in their order: the painting, the
/// flower sheet, the flowers for the sprites.
#[allow(clippy::cast_possible_truncation, reason = "assets of a few hundred KB")]
const PARTS: [[u32; 3]; 4] = [
    [size!("garden-spring.hhp"), size!("blossoms-spring.hhc"), size!("sprites-spring.hhb")],
    [size!("garden-summer.hhp"), size!("blossoms-summer.hhc"), size!("sprites-summer.hhb")],
    [size!("garden-autumn.hhp"), size!("blossoms-autumn.hhc"), size!("sprites-autumn.hhb")],
    [size!("garden-winter.hhp"), size!("blossoms-winter.hhc"), size!("sprites-winter.hhb")],
];

/// The fingerprints of the flowers for the sprites of each season, the `.hhb`.
const BANKS_PRINTS: [u32; 4] = [
    print!("sprites-spring.hhb"),
    print!("sprites-summer.hhb"),
    print!("sprites-autumn.hhb"),
    print!("sprites-winter.hhb"),
];

/// The fingerprint of the flowers for the sprites of season `season` ([`fingerprint`]).
#[must_use]
pub const fn banks_print(season: usize) -> u32 {
    BANKS_PRINTS[season % 4]
}

/// The bytes of season `season`, from 0, spring, to 3, winter.
#[must_use]
pub const fn season_bytes(season: usize) -> u32 {
    let parts = PARTS[season % 4];
    parts[0] + parts[1] + parts[2]
}

/// Where the loader's file, `loader.hhl`, starts in `HiraHira.dat`: first, so that at the start
/// its sections are read just before the first season, without moving the floppy's head far.
pub const LOADER_OFFSET: u32 = 0;

/// The filesystem's block: with Kickstart 3.1 a read that starts on one goes straight into the
/// game's memory, one that does not goes through the filesystem's buffers, and from the floppy
/// the first season took 1.6 s longer.
const BLOCK: u32 = 512;

/// Where season `season` starts in `HiraHira.dat`: after the loader's file, each season on a
/// block ([`BLOCK`]), as the Makefile pads them.
#[must_use]
pub const fn season_offset(season: usize) -> u32 {
    #[allow(clippy::cast_possible_truncation, reason = "25 KB")]
    let mut offset = (LOADER_OFFSET + size!("loader.hhl")).next_multiple_of(BLOCK);
    let mut before = 0;
    while before < season % 4 {
        offset = (offset + season_bytes(before)).next_multiple_of(BLOCK);
        before += 1;
    }
    offset
}

/// Where the words and figures of the service ema ([`crate::service`]) start in `HiraHira.dat`:
/// after the four seasons.
pub const SERVICE_OFFSET: u32 = season_offset(3) + season_bytes(3);

// Each season on a block, after the one before it.
const _: () = {
    let mut season = 0;
    while season < 4 {
        assert!(season_offset(season).is_multiple_of(BLOCK));
        assert!(season == 0 || season_offset(season) >= season_offset(season - 1) + season_bytes(season - 1));
        season += 1;
    }
};

/// The bytes of the words and figures of the service ema.
#[allow(clippy::cast_possible_truncation, reason = "8 KB")]
pub const SERVICE_BYTES: u32 = size!("service.hhe");

/// The bytes of the title screen's pictures ([`crate::pond`]), `HiraHira.pnd`: a file of its own,
/// because at the end of `HiraHira.dat` the floppy took 15 s to reach and read them.
pub const POND_BYTES: usize = size!("pond.hhw") as usize;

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
