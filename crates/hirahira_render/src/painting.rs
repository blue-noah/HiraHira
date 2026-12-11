//! I dipinti degli sfondi e la porta da cui arrivano (ADR 0017).
//!
//! Su macOS i dipinti sono inclusi nel programma e arrivano tutti prima del primo frame; nel
//! browser si scaricano a parte, uno dopo l'altro, e li decodifica il browser. Chi li porta è un
//! adapter della porta [`Gallery`]; l'ordine in cui arrivano lo decide [`hang_in_order`], uguale
//! per tutti.

use core::future::Future;

use hirahira_core::Season;

/// Un'immagine RGBA a 8 bit per canale, riga per riga dall'alto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// Larghezza in pixel.
    pub width: u32,
    /// Altezza in pixel.
    pub height: u32,
    /// I pixel, quattro byte ciascuno.
    pub pixels: Vec<u8>,
}

/// Il dipinto di uno sfondo, pronto da caricare sulla GPU.
#[derive(Debug)]
pub enum Painting {
    /// Pixel già decodificati dal gioco: gli sfondi inclusi nel programma.
    Pixels(Image),
    /// Un'immagine decodificata dal browser, che la GPU copia senza passare dal wasm.
    #[cfg(target_arch = "wasm32")]
    Bitmap(web_sys::ImageBitmap),
}

/// La porta degli sfondi dipinti: da qui arriva il dipinto di ogni stagione.
pub trait Gallery {
    /// Perché un dipinto non arriva.
    type Error;

    /// Il dipinto della stagione `season`, quando è pronto.
    fn painting(&self, season: Season) -> impl Future<Output = Result<Painting, Self::Error>>;
}

/// Chiede alla galleria i dipinti di tutte le stagioni, uno alla volta e nell'ordine di
/// [`loading_order`], e consegna ognuno a `deliver` appena arriva. Un dipinto che manca non ferma
/// gli altri: `deliver` riceve l'errore e si passa alla stagione dopo.
pub async fn hang_in_order<G: Gallery>(
    gallery: &G,
    first: Season,
    mut deliver: impl FnMut(Season, Result<Painting, G::Error>),
) {
    for season in loading_order(first) {
        deliver(season, gallery.painting(season).await);
    }
}

/// L'ordine in cui arrivano gli sfondi: prima quello della stagione `first`, con cui comincia la
/// partita, poi le stagioni che seguono, nell'ordine in cui il giocatore le incontra.
#[must_use]
pub fn loading_order(first: Season) -> [Season; 4] {
    let second = first.next();
    let third = second.next();
    [first, second, third, third.next()]
}

/// Il nome del file dello sfondo di `season` pubblicato accanto al gioco nel browser.
#[must_use]
pub const fn file_name(season: Season) -> &'static str {
    match season {
        Season::Spring => "garden-spring.webp",
        Season::Summer => "garden-summer.webp",
        Season::Autumn => "garden-autumn.webp",
        Season::Winter => "garden-winter.webp",
    }
}

/// La posizione della stagione nelle tabelle degli sfondi, dalla primavera.
#[must_use]
pub(crate) const fn season_index(season: Season) -> usize {
    match season {
        Season::Spring => 0,
        Season::Summer => 1,
        Season::Autumn => 2,
        Season::Winter => 3,
    }
}

#[cfg(test)]
mod tests {
    use core::cell::RefCell;

    use super::*;
    use crate::block_on;

    const SEASONS: [Season; 4] = [Season::Spring, Season::Summer, Season::Autumn, Season::Winter];

    /// Una galleria finta: ricorda cosa le si chiede e non ha l'autunno.
    #[derive(Debug, Default)]
    struct Fake {
        asked: RefCell<Vec<Season>>,
    }

    impl Gallery for Fake {
        type Error = &'static str;

        fn painting(&self, season: Season) -> impl Future<Output = Result<Painting, Self::Error>> {
            self.asked.borrow_mut().push(season);
            let index = u32::try_from(season_index(season)).unwrap();
            let painting = Painting::Pixels(Image { width: index, height: 1, pixels: Vec::new() });
            core::future::ready(if season == Season::Autumn { Err("non c'è") } else { Ok(painting) })
        }
    }

    #[test]
    fn the_first_painting_is_the_season_the_game_starts_in_then_the_ones_that_follow() {
        assert_eq!(loading_order(Season::Spring), SEASONS);
        assert_eq!(
            loading_order(Season::Autumn),
            [Season::Autumn, Season::Winter, Season::Spring, Season::Summer]
        );
    }

    #[test]
    fn every_season_is_asked_once_and_in_order() {
        let gallery = Fake::default();
        let mut delivered = Vec::new();
        block_on(hang_in_order(&gallery, Season::Winter, |season, painting| {
            delivered.push((season, painting.map(|Painting::Pixels(image)| image.width)));
        }));
        assert_eq!(*gallery.asked.borrow(), loading_order(Season::Winter));
        assert_eq!(
            delivered,
            [
                (Season::Winter, Ok(3)),
                (Season::Spring, Ok(0)),
                (Season::Summer, Ok(1)),
                (Season::Autumn, Err("non c'è")),
            ],
            "ogni dipinto arriva con la sua stagione, anche quello che manca"
        );
    }

    #[test]
    fn a_missing_painting_does_not_stop_the_ones_after_it() {
        let gallery = Fake::default();
        let mut delivered = Vec::new();
        block_on(hang_in_order(&gallery, Season::Autumn, |season, painting| {
            delivered.push((season, painting.is_ok()));
        }));
        assert_eq!(
            delivered,
            [(Season::Autumn, false), (Season::Winter, true), (Season::Spring, true), (Season::Summer, true)]
        );
    }

    #[test]
    fn each_season_has_its_own_file_and_slot() {
        let names = SEASONS.map(file_name);
        assert_eq!(
            names,
            ["garden-spring.webp", "garden-summer.webp", "garden-autumn.webp", "garden-winter.webp"]
        );
        assert_eq!(SEASONS.map(season_index), [0, 1, 2, 3]);
    }
}
