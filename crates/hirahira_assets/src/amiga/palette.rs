//! I colori dello schermo dell'Amiga e quelli della montatura.
//!
//! **Lo schermo** è hires interlacciato a 6 piani, 64 colori, e il copper ne ricarica 32 lungo lo
//! schermo ([`copper`](super::copper)):
//!
//! | indici | colori |
//! |--------|--------|
//! | 0–2    | l'inchiostro pieno, l'inchiostro a 2/3 sulla carta, la carta washi: cifre, lettere e montatura |
//! | 3–20   | i 18 colori dei fiori della stagione ([`season_flowers`]) |
//! | 21–23  | il ghiaccio della brina, uguale in tutte le stagioni ([`ICE`]) |
//! | 24–31  | dello sboccio: li scrive il gioco, nel file sono neri |
//! | 32–47  | il gruppo A del dipinto |
//! | 48–63  | il gruppo B del dipinto |
//!
//! Gli sprite usano i banchi 224–239 e 240–255, fuori dai 64 dei piani: li carica il gioco.
//!
//! **La montatura**, kakejiku ed ema ([`mount`](super::mount)), si disegna con i colori di
//! [`interface`]: legno, lacca, seta e cordino della stagione, carta e inchiostro. Sono i colori
//! che *vuole*: l'inchiostro e la carta restano 0–2, il resto si quantizza insieme al dipinto nei
//! colori del copper della sua riga. Gli indici della montatura:
//!
//! | indici | colori |
//! |--------|--------|
//! | 0      | il nero caldo del bordo |
//! | 1–4    | l'inchiostro: scuro, pieno, 2/3 e 1/3 sulla carta |
//! | 5–7    | la carta washi: carta, fibra in ombra, fibra chiara |
//! | 8–13   | il legno: scuro (orli e venature), tetto, nicchia, legno, legno chiaro, oro |
//! | 14–15  | la lacca dei bastoni: chiara e media; la scura è l'inchiostro pieno |
//! | 16–19  | il puntatore, che la montatura non usa |
//! | 20–23  | la stagione: seta chiara, seta, seta in ombra, cordino |

use hirahira_garden::{Dress, JAPANESE_GARDEN};

use super::colour::{Lab, Rgb, lab, mix, rgb_of};
use super::quantize::{Group, median_cut, refine_groups};

/// I colori dello schermo.
pub const SCREEN: usize = 64;
/// L'inchiostro pieno sullo schermo.
pub const SCREEN_INK: u8 = 0;
/// L'inchiostro a 2/3 sulla carta, sullo schermo.
pub const SCREEN_INK_LIGHT: u8 = 1;
/// La carta sullo schermo.
pub const SCREEN_PAPER: u8 = 2;
/// Il primo colore dei fiori sullo schermo.
pub const FLOWERS_START: u8 = 3;
/// I colori dei fiori, ghiaccio compreso.
pub const FLOWERS: usize = 21;
/// Il ghiaccio della brina, gli ultimi tre colori dei fiori, uguali in tutte le stagioni perché la
/// brina cade in ogni stagione: bianco, azzurro pallido e l'ombra grigio-azzurra scura. Anche i
/// fiori li usano.
pub const ICE: [Rgb; 3] = [[236, 244, 250], [176, 204, 228], [88, 112, 140]];
/// Il primo colore del ghiaccio sullo schermo.
pub const ICE_START: u8 = 21;
/// I colori fissi del file: inchiostro, carta e fiori, 0–23.
pub const STATIC: usize = 24;
/// Il primo colore dello sboccio.
pub const BLOOM_START: u8 = 24;
/// Il primo colore del dipinto: il gruppo A, poi il B.
pub const PAINTING_START: u8 = 32;
/// I toni per posto da cui partono i colori dei fiori.
pub const PER_SLOT: usize = 3;
/// I giri di k-means.
pub const ROUNDS: usize = 12;
/// Gli inchiostri del testo sullo schermo, per l'inchiostro scuro, pieno, a 2/3 e a 1/3 della
/// montatura: il colore più vicino tra 0–2.
pub const TEXT_INKS: [u8; 4] = [SCREEN_INK, SCREEN_INK, SCREEN_INK_LIGHT, SCREEN_PAPER];

/// Il nero caldo del bordo dello schermo.
pub const BLACK: u8 = 0;
/// L'inchiostro scuro della montatura.
pub const INK_DARK: u8 = 1;
/// L'inchiostro pieno, 2/3 e 1/3 sulla carta, della montatura.
pub const INK: [u8; 3] = [2, 3, 4];
/// La carta washi.
pub const PAPER: u8 = 5;
/// Le fibre della carta in ombra.
pub const PAPER_SHADE: u8 = 6;
/// Le fibre chiare della carta.
pub const PAPER_LIGHT: u8 = 7;
/// Il legno scuro: orli, venature, ombra in cima alle nicchie.
pub const WOOD_DARK: u8 = 8;
/// Il tetto dell'ema e la parte in ombra dei pomoli.
pub const ROOF: u8 = 9;
/// Il fondo delle nicchie, incise nel legno.
pub const NICHE: u8 = 10;
/// Il legno dell'ema.
pub const WOOD: u8 = 11;
/// Il legno chiaro: venature e luce sull'orlo basso delle nicchie.
pub const WOOD_LIGHT: u8 = 12;
/// L'oro opaco: il filetto attorno al campo e la luce dei pomoli.
pub const GOLD: u8 = 13;
/// La lacca dei bastoni, chiara e media.
pub const LACQUER: [u8; 2] = [14, 15];
/// La seta della stagione: chiara, piena, in ombra.
pub const SILK: [u8; 3] = [20, 21, 22];
/// Il cordino della stagione.
pub const CORD: u8 = 23;

const BLACK_RGB: Rgb = [24, 19, 16];
const INK_DARK_RGB: Rgb = [18, 13, 10];
const INK_FULL: Rgb = [38, 28, 23];
const PAPER_RGB: Rgb = [242, 235, 217];
const PAPER_FIBRES: [Rgb; 2] = [[221, 209, 186], [251, 248, 238]];
/// Il legno come sul desktop (`mount.rs` del renderer): scuro, tetto, nicchia (il legno in ombra
/// velato sul legno), legno, legno chiaro, oro.
const WOODS: [Rgb; 6] =
    [[84, 61, 46], [115, 82, 64], [146, 123, 102], [179, 158, 133], [206, 188, 163], [209, 181, 115]];
/// La lacca del bastone e del rullo, in alto e a metà.
const LACQUERS: [Rgb; 2] = [[120, 92, 79], [77, 56, 46]];
/// L'ombra della seta: un marrone quasi nero, come l'ombra portata del desktop.
const SHADOW: Rgb = [20, 15, 13];

/// I 24 colori della montatura, con quelli della stagione di `dress`.
#[must_use]
pub fn interface(dress: &Dress) -> Vec<Rgb> {
    let ink = |share: f32| rgb_of(mix(lab(PAPER_RGB), lab(INK_FULL), share));
    let mut colours = vec![BLACK_RGB, INK_DARK_RGB, INK_FULL, ink(2.0 / 3.0), ink(1.0 / 3.0), PAPER_RGB];
    colours.extend(PAPER_FIBRES);
    colours.extend(WOODS);
    colours.extend(LACQUERS);
    // Il puntatore, che la montatura non usa.
    colours.extend([BLACK_RGB, INK_FULL, dress.cord, PAPER_RGB]);
    colours.extend(season(dress));
    colours
}

/// I quattro colori della stagione: la seta schiarita verso la luce del cielo, la seta, la seta in
/// ombra e il cordino.
#[must_use]
pub fn season(dress: &Dress) -> [Rgb; 4] {
    let silk = lab(dress.silk);
    [rgb_of(mix(silk, lab(dress.glow), 0.45)), dress.silk, rgb_of(mix(silk, lab(SHADOW), 0.2)), dress.cord]
}

/// Lo schermo per i colori della montatura `index`: 0–2 per inchiostro pieno, inchiostro a 2/3
/// e carta, `None` per gli altri, che si quantizzano con il dipinto.
#[must_use]
pub const fn on_screen(index: u8) -> Option<u8> {
    match index {
        INK_DARK | 2 => Some(SCREEN_INK),
        3 => Some(SCREEN_INK_LIGHT),
        PAPER => Some(SCREEN_PAPER),
        _ => None,
    }
}

/// I colori dello schermo 0–2: l'inchiostro pieno, l'inchiostro a 2/3 e la carta, uguali in tutte
/// le stagioni.
#[must_use]
pub fn screen_inks() -> [Rgb; 3] {
    let interface = interface(&first_dress());
    [INK[0], INK[1], PAPER].map(|index| interface[usize::from(index)])
}

/// I 21 colori dei fiori di una stagione, in Oklab e già a 24 bit: [`PER_SLOT`] toni per posto
/// con il median cut sui pixel di quel posto (`slots`), rifiniti con un k-means su tutti i pixel
/// in cui inchiostro, carta e ghiaccio ([`ICE`]) restano fermi; poi il ghiaccio, ultimo.
#[must_use]
pub fn season_flowers(slots: &[Vec<Lab>]) -> Vec<Lab> {
    let fixed: Vec<Lab> = screen_inks().into_iter().chain(ICE).map(lab).collect();
    let samples: Vec<Lab> = slots.iter().flatten().copied().collect();
    let mut centres = fixed.clone();
    for slot in slots {
        centres.extend(median_cut(slot, PER_SLOT));
    }
    let allowed = vec![true; centres.len()];
    let free: Vec<bool> = (0..centres.len()).map(|at| at >= fixed.len()).collect();
    let group = Group { colours: &samples, weight: 1.0, allowed: &allowed };
    let refined = refine_groups(&[group], centres, &free, ROUNDS);
    let mut flowers: Vec<Lab> = refined[fixed.len()..].iter().map(|colour| lab(rgb_of(*colour))).collect();
    let last = flowers.last().copied().unwrap_or(fixed[2]);
    flowers.resize(FLOWERS - ICE.len(), last);
    flowers.extend(&fixed[3..]);
    flowers
}

/// Il vestito della prima stagione del giardino: per le tavole, che non dipendono dalla stagione.
#[must_use]
pub fn first_dress() -> Dress {
    JAPANESE_GARDEN.seasons[0].dress
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amiga::colour::{distance, nearest};

    fn dress() -> Dress {
        JAPANESE_GARDEN.seasons[2].dress
    }

    #[test]
    fn the_interface_has_the_mount_colours_and_the_season() {
        let interface = interface(&dress());
        assert_eq!(interface.len(), 24);
        assert_eq!(interface[usize::from(PAPER)], PAPER_RGB);
        assert_eq!(interface[usize::from(INK[0])], INK_FULL);
        assert_eq!(interface[usize::from(INK_DARK)], INK_DARK_RGB);
        assert_eq!(interface[usize::from(WOOD)], WOODS[3]);
        assert_eq!(interface[usize::from(GOLD)], WOODS[5]);
        assert_eq!(interface[usize::from(LACQUER[1])], LACQUERS[1]);
        assert_eq!(interface[usize::from(SILK[1])], dress().silk);
        assert_eq!(interface[usize::from(CORD)], dress().cord);
    }

    #[test]
    fn the_silk_has_a_light_and_a_shaded_tone_of_the_season() {
        let [light, silk, shade, _] = season(&dress()).map(|colour| lab(colour)[0]);
        assert!(light > silk && silk > shade);
        assert_ne!(season(&first_dress()), season(&dress()));
    }

    #[test]
    fn ink_and_paper_go_to_the_first_three_screen_colours_and_the_rest_to_the_painting() {
        assert_eq!(screen_inks(), [INK_FULL, interface(&dress())[usize::from(INK[1])], PAPER_RGB]);
        assert_eq!([INK_DARK, INK[0], INK[1], PAPER].map(on_screen), [Some(0), Some(0), Some(1), Some(2)]);
        assert_eq!([GOLD, WOOD, SILK[0], INK[2], PAPER_SHADE].map(on_screen), [None; 5]);
        assert_eq!(STATIC, usize::from(FLOWERS_START) + FLOWERS);
        assert_eq!((STATIC, usize::from(BLOOM_START)), (24, 24));
        assert_eq!(usize::from(PAINTING_START) + 32, SCREEN);
    }

    #[test]
    fn the_text_inks_are_the_nearest_screen_colours() {
        let interface = interface(&dress());
        let screen = screen_inks().map(lab);
        for (ink, chosen) in [INK_DARK, INK[0], INK[1], INK[2]].into_iter().zip(TEXT_INKS) {
            assert_eq!(nearest(&screen, lab(interface[usize::from(ink)])), usize::from(chosen), "{ink}");
        }
    }

    #[test]
    fn the_season_flowers_are_tones_of_each_slot_and_the_ice_last() {
        // Sei posti di due colori ciascuno.
        let slots: Vec<Vec<Lab>> = (0..6_u8)
            .map(|slot| {
                let hue = lab([40 * slot, 200 - 30 * slot, 90]);
                let dark = lab([20 * slot, 100 - 15 * slot, 40]);
                [vec![hue; 50], vec![dark; 30]].concat()
            })
            .collect();
        let flowers = season_flowers(&slots);
        assert_eq!(flowers.len(), FLOWERS);
        let close = |colour: Lab| flowers.iter().any(|flower| distance(*flower, colour) < 1e-4);
        assert!(slots.iter().flatten().all(|colour| close(*colour)), "ogni tono ha il suo colore");
        let ice: Vec<Rgb> = flowers[FLOWERS - 3..].iter().map(|colour| rgb_of(*colour)).collect();
        assert_eq!(ice, ICE, "il ghiaccio è uguale in ogni stagione");
        assert!(flowers.iter().all(|colour| distance(lab(rgb_of(*colour)), *colour) < 1e-12), "a 24 bit");
        assert_eq!(usize::from(ICE_START), usize::from(FLOWERS_START) + FLOWERS - 3);
    }

    #[test]
    fn without_pixels_the_flowers_are_padded() {
        let flowers = season_flowers(&[]);
        assert_eq!(flowers.len(), FLOWERS);
        assert_eq!(rgb_of(flowers[0]), PAPER_RGB);
    }
}
