//! Gli asset incorporati nell'eseguibile, da `assets/build/amiga`: i quattro dipinti del
//! giardino, con kakejiku ed ema già dipinti, le tavole dei fiori, i fiori per gli sprite con i
//! loro banchi e le cifre del punteggio, compressi ([`crate::unpack`]).
//!
//! Stanno in una sezione loro, `.assets`, che diventa un hunk di dati separato da quello del
//! codice (`game.ld`): AmigaDOS li carica dove c'è memoria, di solito in Fast RAM, e il gioco
//! copia in Chip RAM solo ciò che il chipset deve leggere. Il codice li nomina con indirizzi
//! assoluti, grazie al modello di codice "large".

macro_rules! asset {
    ($name:ident, $file:literal) => {
        #[unsafe(link_section = ".assets")]
        static $name: [u8; include_bytes!(concat!("../../../assets/build/amiga/", $file)).len()] =
            *include_bytes!(concat!("../../../assets/build/amiga/", $file));
    };
}

asset!(GARDEN_SPRING, "garden-spring.hhp");
asset!(GARDEN_SUMMER, "garden-summer.hhp");
asset!(GARDEN_AUTUMN, "garden-autumn.hhp");
asset!(GARDEN_WINTER, "garden-winter.hhp");
asset!(BLOSSOMS_SPRING, "blossoms-spring.hhs");
asset!(BLOSSOMS_SUMMER, "blossoms-summer.hhs");
asset!(BLOSSOMS_AUTUMN, "blossoms-autumn.hhs");
asset!(BLOSSOMS_WINTER, "blossoms-winter.hhs");
asset!(SPRITES_SPRING, "sprites-spring.hhb");
asset!(SPRITES_SUMMER, "sprites-summer.hhb");
asset!(SPRITES_AUTUMN, "sprites-autumn.hhb");
asset!(SPRITES_WINTER, "sprites-winter.hhb");
asset!(DIGITS, "digits.hhs");
asset!(METRICS, "digits.metrics");

/// Il dipinto della stagione `season` del giardino, da 0, primavera, a 3, inverno.
#[must_use]
pub fn painting(season: usize) -> &'static [u8] {
    match season % 4 {
        0 => &GARDEN_SPRING,
        1 => &GARDEN_SUMMER,
        2 => &GARDEN_AUTUMN,
        _ => &GARDEN_WINTER,
    }
}

/// La tavola dei fiori della stagione `season`.
#[must_use]
pub fn blossoms(season: usize) -> &'static [u8] {
    match season % 4 {
        0 => &BLOSSOMS_SPRING,
        1 => &BLOSSOMS_SUMMER,
        2 => &BLOSSOMS_AUTUMN,
        _ => &BLOSSOMS_WINTER,
    }
}

/// I fiori per gli sprite della stagione `season`, con i loro banchi di colore.
#[must_use]
pub fn sprites(season: usize) -> &'static [u8] {
    match season % 4 {
        0 => &SPRITES_SPRING,
        1 => &SPRITES_SUMMER,
        2 => &SPRITES_AUTUMN,
        _ => &SPRITES_WINTER,
    }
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
