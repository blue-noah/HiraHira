//! I dipinti degli sfondi e la porta da cui arrivano (ADR 0017).
//!
//! Su macOS i dipinti sono inclusi nel programma e arrivano tutti prima del primo frame; nel
//! browser si scaricano a parte, uno dopo l'altro, e li decodifica il browser. Chi li porta è un
//! adapter della porta [`Gallery`]; l'ordine in cui arrivano lo decide [`hang_in_order`], uguale
//! per tutti.

use core::future::Future;

use hirahira_garden::Season;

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

    /// Il dipinto della stagione `season`, quando è pronto: quello del suo sfondo nel catalogo,
    /// [`hirahira_garden::Backdrop`].
    fn painting(&self, season: Season) -> impl Future<Output = Result<Painting, Self::Error>>;
}

/// Chiede alla galleria i dipinti di tutte le stagioni dell'arena di `first`, uno alla volta e
/// nell'ordine di [`loading_order`], e consegna ognuno a `deliver` appena arriva. Un dipinto che
/// manca non ferma gli altri: `deliver` riceve l'errore e si passa alla stagione dopo.
pub async fn hang_in_order<G: Gallery>(
    gallery: &G,
    first: Season,
    deliver: impl FnMut(Season, Result<Painting, G::Error>),
) {
    hang(gallery, loading_order(first), deliver).await;
}

/// Come [`hang_in_order`], e poi le stagioni di tutte le altre arene del catalogo, arena dopo
/// arena: su macOS i dipinti sono nel programma, e si appendono tutti prima del primo frame.
pub async fn hang_everything<G: Gallery>(
    gallery: &G,
    first: Season,
    deliver: impl FnMut(Season, Result<Painting, G::Error>),
) {
    let others = Season::all().filter(move |season| season.arena_index() != first.arena_index());
    hang(gallery, loading_order(first).chain(others), deliver).await;
}

/// Chiede i dipinti di `seasons`, uno alla volta, e consegna ognuno appena arriva.
async fn hang<G: Gallery>(
    gallery: &G,
    seasons: impl Iterator<Item = Season>,
    mut deliver: impl FnMut(Season, Result<Painting, G::Error>),
) {
    for season in seasons {
        deliver(season, gallery.painting(season).await);
    }
}

/// L'ordine in cui arrivano gli sfondi di un'arena: prima quello della stagione `first`, con cui
/// comincia la partita, poi le stagioni che seguono, nell'ordine in cui il giocatore le incontra.
pub fn loading_order(first: Season) -> impl Iterator<Item = Season> {
    let count = first.arena().seasons.len();
    (0..count).map(move |passed| first.after(u16::try_from(passed).unwrap_or(0)))
}

#[cfg(test)]
mod tests {
    use core::cell::RefCell;

    use super::*;
    use crate::block_on;

    /// La stagione `index` del giardino giapponese: 0 è la primavera, 3 l'inverno.
    fn japan(index: usize) -> Season {
        Season::new(0, index).unwrap()
    }

    /// Una galleria finta: ricorda cosa le si chiede e non ha l'autunno.
    #[derive(Debug, Default)]
    struct Fake {
        asked: RefCell<Vec<Season>>,
    }

    impl Gallery for Fake {
        type Error = &'static str;

        fn painting(&self, season: Season) -> impl Future<Output = Result<Painting, Self::Error>> {
            self.asked.borrow_mut().push(season);
            let index = u32::try_from(season.index()).unwrap();
            let painting = Painting::Pixels(Image { width: index, height: 1, pixels: Vec::new() });
            core::future::ready(if season == japan(2) { Err("non c'è") } else { Ok(painting) })
        }
    }

    #[test]
    fn the_first_painting_is_the_season_the_game_starts_in_then_the_ones_that_follow() {
        assert_eq!(loading_order(japan(0)).collect::<Vec<_>>(), (0..4).map(japan).collect::<Vec<_>>());
        assert_eq!(loading_order(japan(2)).collect::<Vec<_>>(), [japan(2), japan(3), japan(0), japan(1)]);
    }

    #[test]
    fn every_season_is_asked_once_and_in_order() {
        let gallery = Fake::default();
        let mut delivered = Vec::new();
        block_on(hang_in_order(&gallery, japan(3), |season, painting| {
            delivered.push((season, painting.map(|Painting::Pixels(image)| image.width)));
        }));
        assert_eq!(*gallery.asked.borrow(), loading_order(japan(3)).collect::<Vec<_>>());
        assert_eq!(
            delivered,
            [(japan(3), Ok(3)), (japan(0), Ok(0)), (japan(1), Ok(1)), (japan(2), Err("non c'è"))],
            "ogni dipinto arriva con la sua stagione, anche quello che manca"
        );
    }

    #[test]
    fn a_missing_painting_does_not_stop_the_ones_after_it() {
        let gallery = Fake::default();
        let mut delivered = Vec::new();
        block_on(hang_in_order(&gallery, japan(2), |season, painting| {
            delivered.push((season, painting.is_ok()));
        }));
        assert_eq!(delivered, [(japan(2), false), (japan(3), true), (japan(0), true), (japan(1), true)]);
    }

    #[test]
    fn everything_hangs_the_arena_of_the_game_first_then_every_other_season_of_the_catalogue() {
        let gallery = Fake::default();
        let mut delivered = Vec::new();
        block_on(hang_everything(&gallery, japan(3), |season, _| delivered.push(season)));
        assert_eq!(delivered[..4], loading_order(japan(3)).collect::<Vec<_>>());
        assert_eq!(delivered.len(), Season::COUNT, "ogni stagione di ogni arena, una volta");
        let mut slots: Vec<usize> = delivered.iter().map(|season| season.slot()).collect();
        slots.sort_unstable();
        assert_eq!(slots, (0..Season::COUNT).collect::<Vec<_>>());
    }
}
