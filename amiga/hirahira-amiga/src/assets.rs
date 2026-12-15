//! Gli asset incorporati nell'eseguibile, da `assets/build/amiga`: i quattro dipinti del
//! giardino, le tavole dei fiori e il font, circa 310 KB.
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

asset!(GARDEN_SPRING, "garden-spring.iff");
asset!(GARDEN_SUMMER, "garden-summer.iff");
asset!(GARDEN_AUTUMN, "garden-autumn.iff");
asset!(GARDEN_WINTER, "garden-winter.iff");
asset!(BLOSSOMS_SPRING, "blossoms-spring.planes");
asset!(BLOSSOMS_SUMMER, "blossoms-summer.planes");
asset!(BLOSSOMS_AUTUMN, "blossoms-autumn.planes");
asset!(BLOSSOMS_WINTER, "blossoms-winter.planes");
asset!(FONT, "font-12.planes");
asset!(METRICS, "font-12.metrics");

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

/// La tavola del font da 12 pixel.
#[must_use]
pub fn font() -> &'static [u8] {
    &FONT
}

/// Le misure del font da 12 pixel.
#[must_use]
pub fn metrics() -> &'static [u8] {
    &METRICS
}
