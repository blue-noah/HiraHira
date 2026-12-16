//! Gli asset: nell'eseguibile solo le cifre del punteggio, compresse ([`crate::unpack`]); quelli
//! delle stagioni, i dipinti del giardino con kakejiku ed ema già dipinti, le tavole dei fiori e i
//! fiori per gli sprite con i loro banchi, stanno in `HiraHira.dat`, accanto all'eseguibile, e si
//! leggono una stagione alla volta ([`crate::loader`]).
//!
//! `HiraHira.dat` lo scrive il Makefile, mettendo in fila per ogni stagione, dalla primavera
//! all'inverno, il dipinto, la tavola dei fiori e i fiori per gli sprite. Le loro misure qui si
//! leggono mentre si compila, dagli stessi file: i byte non entrano nell'eseguibile.
//!
//! Le cifre stanno in una sezione loro, `.assets`, che diventa un hunk di dati separato da quello
//! del codice (`game.ld`). Il codice le nomina con indirizzi assoluti, grazie al modello di codice
//! "large".

macro_rules! asset {
    ($name:ident, $file:literal) => {
        #[unsafe(link_section = ".assets")]
        static $name: [u8; include_bytes!(concat!("../../../assets/build/amiga/", $file)).len()] =
            *include_bytes!(concat!("../../../assets/build/amiga/", $file));
    };
}

/// La misura di un asset di `HiraHira.dat`.
macro_rules! size {
    ($file:literal) => {
        include_bytes!(concat!("../../../assets/build/amiga/", $file)).len() as u32
    };
}

asset!(DIGITS, "digits.hhs");
asset!(METRICS, "digits.metrics");

/// Le misure delle parti di ogni stagione in `HiraHira.dat`, nel loro ordine: il dipinto, la
/// tavola dei fiori, i fiori per gli sprite.
#[allow(clippy::cast_possible_truncation, reason = "asset di qualche centinaio di KB")]
const PARTS: [[u32; 3]; 4] = [
    [size!("garden-spring.hhp"), size!("blossoms-spring.hhs"), size!("sprites-spring.hhb")],
    [size!("garden-summer.hhp"), size!("blossoms-summer.hhs"), size!("sprites-summer.hhb")],
    [size!("garden-autumn.hhp"), size!("blossoms-autumn.hhs"), size!("sprites-autumn.hhb")],
    [size!("garden-winter.hhp"), size!("blossoms-winter.hhs"), size!("sprites-winter.hhb")],
];

/// I byte della stagione `season`, da 0, primavera, a 3, inverno.
#[must_use]
pub const fn season_bytes(season: usize) -> u32 {
    let parts = PARTS[season % 4];
    parts[0] + parts[1] + parts[2]
}

/// Dove comincia la stagione `season` in `HiraHira.dat`.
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

/// I byte della stagione più grande: il blocco che le tiene tutte, una alla volta.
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

/// Le tre parti di una stagione letta: il dipinto, la tavola dei fiori, i fiori per gli sprite.
#[must_use]
pub fn parts(season: usize, bytes: &[u8]) -> (&[u8], &[u8], &[u8]) {
    let [painting, blossoms, _] = PARTS[season % 4].map(|size| size as usize);
    let (painting_bytes, rest) = bytes.split_at(painting.min(bytes.len()));
    let (blossoms_bytes, sprites_bytes) = rest.split_at(blossoms.min(rest.len()));
    (painting_bytes, blossoms_bytes, sprites_bytes)
}

/// La tavola delle cifre del punteggio.
#[must_use]
pub fn digits() -> &'static [u8] {
    &DIGITS
}

/// Le misure delle cifre del punteggio.
#[must_use]
pub fn metrics() -> &'static [u8] {
    &METRICS
}
