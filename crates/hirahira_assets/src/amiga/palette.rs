//! La tavolozza dello schermo dell'Amiga: 256 colori, 64 fissi, 160 del dipinto, 16 del gioco e
//! 16 degli sprite.
//!
//! I 64 colori fissi stanno negli indici 0–63. Fiori, testo, legno e lacca sono uguali in tutte
//! le stagioni: non cambiano colore quando cambia il dipinto. Solo i quattro colori della stagione,
//! la seta in tre toni e il cordino, vengono dal [`Dress`] del dipinto: ogni dipinto porta i suoi
//! nella `CMAP`, e il gioco li fonde da una stagione all'altra quando cambia il dipinto. I 160 del
//! dipinto, da [`PAINTING_START`], il gioco li carica con `LoadRGB32` e li spegne in grigio o li
//! fonde senza toccare i fissi. I 16 da [`SPARE_BANK`] sono del gioco: il banco degli sprite pari,
//! con i colori dei petali, e i colori dello sboccio, che cambiano a ogni fotogramma. Gli ultimi
//! 16, da [`SPRITE_BANK`], sono il banco degli sprite dispari e uniti: il gioco ci carica i 15
//! colori della coppia che cade. Nella `CMAP` gli ultimi 32 restano neri.
//!
//! | indici | colori |
//! |--------|--------|
//! | 0      | il nero caldo del bordo dello schermo; trasparente nelle tavole |
//! | 1–4    | l'inchiostro: scuro, pieno, 2/3 e 1/3 sulla carta (l'orlo delle lettere e delle cifre) |
//! | 5–7    | la carta washi: carta, fibra in ombra, fibra chiara |
//! | 8–13   | il legno: scuro (orli e venature), tetto, nicchia, legno, legno chiaro, oro |
//! | 14–15  | la lacca dei bastoni: chiara e media; la scura è l'inchiostro pieno |
//! | 16–19  | riservati al puntatore: Intuition li riscrive, l'arte non li usa |
//! | 20–23  | la stagione: seta chiara, seta, seta in ombra, cordino |
//! | 24–27  | quattro grigi neutri: la brina |
//! | 28–63  | i fiori: cinque toni per famiglia di colore nell'ordine dei posti (giallo, blu, cremisi, bianco, rosa, viola), dal più scuro, poi sei colori di foglie, stami e steli |
//! | 64–223 | il dipinto |
//! | 224–239 | del gioco: i petali sugli sprite pari e i colori dello sboccio |
//! | 240–255 | gli sprite dispari e uniti: il trasparente e i 15 colori della coppia che cade, dal gioco |
//!
//! Le tavole dei fiori e delle lettere usano solo i colori che non cambiano ([`drawable`]): il
//! nero, il puntatore e la stagione restano fuori.

use hirahira_garden::{Dress, Fill, JAPANESE_GARDEN, Palette};

use super::colour::{Lab, Rgb, lab, mix, rgb_of};
use super::quantize::{by_lightness, median_cut};

/// I colori fissi.
pub const FIXED: usize = 64;
/// I colori del dipinto: 160, da [`PAINTING_START`] a 223.
pub const PAINTING: usize = 160;
/// Il primo dei 16 colori del gioco, dopo il dipinto: il banco degli sprite pari, allineato a 16
/// come vuole `BPLCON4`, con i petali, e i colori dello sboccio.
pub const SPARE_BANK: u8 = 224;
/// Il primo colore del banco degli sprite dispari e uniti: gli ultimi 16.
pub const SPRITE_BANK: u8 = 240;
/// Il primo indice del dipinto.
pub const PAINTING_START: u8 = 64;
/// Il nero caldo del bordo dello schermo; nelle tavole, il trasparente.
pub const BLACK: u8 = 0;
/// L'inchiostro scuro, pieno, 2/3 e 1/3 sulla carta.
pub const INK_DARK: u8 = 1;
/// L'inchiostro pieno, 2/3 e 1/3 sulla carta: le lettere.
pub const INK: [u8; 3] = [2, 3, 4];
/// La carta washi.
pub const PAPER: u8 = 5;
/// Le fibre della carta: in ombra e chiare.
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
/// I colori riservati al puntatore.
pub const POINTER: core::ops::RangeInclusive<u8> = 16..=19;
/// La seta della stagione: chiara, piena, in ombra.
pub const SILK: [u8; 3] = [20, 21, 22];
/// Il cordino della stagione.
pub const CORD: u8 = 23;
/// I colori della stagione, che vengono dal dipinto.
pub const SEASON: core::ops::RangeInclusive<u8> = 20..=23;
/// I quattro grigi neutri.
pub const GREYS: u8 = 24;
/// Il primo colore dei fiori.
pub const FLOWERS_START: u8 = 28;
/// I toni di ogni famiglia di colore.
pub const TONES: usize = 5;
/// I colori di foglie, stami e steli.
pub const EXTRAS: usize = 6;
/// I colori dei fiori.
pub const FLOWERS: usize = 6 * TONES + EXTRAS;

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

/// I colori fissi dal nero ai grigi, da 0 a 27: tutto tranne i fiori, con i colori della stagione
/// di `dress`.
#[must_use]
pub fn interface(dress: &Dress) -> Vec<Rgb> {
    let ink = |share: f32| rgb_of(mix(lab(PAPER_RGB), lab(INK_FULL), share));
    let mut colours = vec![BLACK_RGB, INK_DARK_RGB, INK_FULL, ink(2.0 / 3.0), ink(1.0 / 3.0), PAPER_RGB];
    colours.extend(PAPER_FIBRES);
    colours.extend(WOODS);
    colours.extend(LACQUERS);
    // Il puntatore: trasparente, poi inchiostro, cordino e carta, se Intuition non li cambia.
    colours.extend([BLACK_RGB, INK_FULL, dress.cord, PAPER_RGB]);
    colours.extend(season(dress));
    colours.extend([0.35, 0.5, 0.65, 0.8].map(|lightness| rgb_of([lightness, 0.0, 0.0])));
    colours
}

/// I quattro colori della stagione: la seta schiarita verso la luce del cielo, la seta, la seta in
/// ombra e il cordino.
#[must_use]
pub fn season(dress: &Dress) -> [Rgb; 4] {
    let silk = lab(dress.silk);
    [rgb_of(mix(silk, lab(dress.glow), 0.45)), dress.silk, rgb_of(mix(silk, lab(SHADOW), 0.2)), dress.cord]
}

/// I colori dei fiori da cui si parte, dalle tinte del catalogo: per ogni posto, la media nelle
/// quattro stagioni di base, corpo e punta dei petali e dei toni a metà; poi [`EXTRAS`] colori
/// che riassumono foglie, stami e steli di tutti i fiori.
#[must_use]
pub fn flower_seeds() -> Vec<Lab> {
    let seasons = JAPANESE_GARDEN.seasons;
    let mut seeds = Vec::with_capacity(FLOWERS);
    for slot in 0..6 {
        let ramps: Vec<[Lab; TONES]> =
            seasons.iter().map(|season| ramp(season.flowers[slot].rig.palette)).collect();
        for tone in 0..TONES {
            let colours: Vec<Lab> = ramps.iter().map(|ramp| ramp[tone]).collect();
            seeds.push(median_cut(&colours, 1)[0]);
        }
    }
    let mut extras = Vec::new();
    for season in seasons {
        for flower in &season.flowers {
            for whorl in flower.rig.whorls {
                if let Fill::Painted(palette) | Fill::Plain(palette) = whorl.fill {
                    extras.extend([palette.base, palette.middle, palette.tip].map(lab));
                }
            }
        }
    }
    let mut extras = median_cut(&extras, EXTRAS);
    by_lightness(&mut extras);
    seeds.extend(extras);
    seeds
}

/// I cinque toni di un petalo: base, tra base e corpo, corpo, tra corpo e punta, punta.
fn ramp(palette: Palette) -> [Lab; TONES] {
    let [base, middle, tip] = [palette.base, palette.middle, palette.tip].map(lab);
    [base, mix(base, middle, 0.5), middle, mix(middle, tip, 0.5), tip]
}

/// I 64 colori fissi, con i colori `flowers` dei fiori e quelli della stagione di `dress`.
///
/// # Panics
///
/// Se i colori dei fiori non sono [`FLOWERS`].
#[must_use]
pub fn fixed(flowers: &[Lab], dress: &Dress) -> Vec<Rgb> {
    assert_eq!(flowers.len(), FLOWERS, "i colori dei fiori sono {FLOWERS}");
    let mut colours = interface(dress);
    colours.extend(flowers.iter().map(|colour| rgb_of(*colour)));
    colours
}

/// Il colore del contorno dei fiori del posto `slot`, da 0 a 5: il tono più scuro della sua
/// famiglia tra i colori fissi `fixed`.
#[must_use]
pub fn outline(fixed: &[Rgb], slot: usize) -> u8 {
    let first = usize::from(FLOWERS_START) + slot * TONES;
    let lightness = |index: usize| lab(fixed[index])[0];
    let darkest = (first..first + TONES)
        .fold(first, |darkest, index| if lightness(index) < lightness(darkest) { index } else { darkest });
    u8::try_from(darkest).unwrap_or(FLOWERS_START)
}

/// Vero se le tavole di fiori e lettere possono usare l'indice: tutti i fissi tranne il nero, il
/// puntatore e i colori della stagione, che cambiano con il dipinto.
#[must_use]
pub fn drawable(index: u8) -> bool {
    index != BLACK && !POINTER.contains(&index) && !SEASON.contains(&index) && usize::from(index) < FIXED
}

/// Il vestito della prima stagione del giardino: per le tavole, che non dipendono dalla stagione.
#[must_use]
pub fn first_dress() -> Dress {
    JAPANESE_GARDEN.seasons[0].dress
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dress() -> Dress {
        JAPANESE_GARDEN.seasons[2].dress
    }

    #[test]
    fn the_interface_fills_the_indices_before_the_flowers() {
        let interface = interface(&dress());
        assert_eq!(interface.len(), usize::from(FLOWERS_START));
        assert_eq!(interface[usize::from(PAPER)], PAPER_RGB);
        assert_eq!(interface[usize::from(INK[0])], INK_FULL);
        assert_eq!(interface[usize::from(INK_DARK)], INK_DARK_RGB);
        assert_eq!(interface[usize::from(WOOD)], WOODS[3]);
        assert_eq!(interface[usize::from(GOLD)], WOODS[5]);
        assert_eq!(interface[usize::from(LACQUER[1])], LACQUERS[1]);
        assert_eq!(interface[usize::from(SILK[1])], dress().silk);
        assert_eq!(interface[usize::from(CORD)], dress().cord);
        assert_eq!(usize::from(GREYS) + 4, usize::from(FLOWERS_START));
    }

    #[test]
    fn the_silk_has_a_light_and_a_shaded_tone_of_the_season() {
        let [light, silk, shade, _] = season(&dress()).map(|colour| lab(colour)[0]);
        assert!(light > silk && silk > shade);
        assert_ne!(season(&first_dress()), season(&dress()));
    }

    #[test]
    fn the_ink_on_paper_lightens_step_by_step() {
        let interface = interface(&dress());
        let lightness = INK.map(|index| lab(interface[usize::from(index)])[0]);
        assert!(lightness[0] < lightness[1] && lightness[1] < lightness[2]);
        assert!(lightness[2] < lab(PAPER_RGB)[0]);
    }

    #[test]
    fn the_flower_seeds_are_five_tones_per_family_and_the_extras() {
        let seeds = flower_seeds();
        assert_eq!(seeds.len(), FLOWERS);
        for family in seeds[..6 * TONES].chunks(TONES) {
            assert!(family.windows(2).all(|pair| pair[0][0] <= pair[1][0] + 0.02), "dalla base alla punta");
        }
        // Il giallo è più chiaro del blu, il cremisi più scuro del bianco.
        assert!(seeds[2][0] > seeds[TONES + 2][0]);
        assert!(seeds[2 * TONES + 2][0] < seeds[3 * TONES + 2][0]);
    }

    #[test]
    fn the_fixed_palette_is_the_interface_and_the_flowers() {
        let fixed = fixed(&flower_seeds(), &dress());
        assert_eq!(fixed.len(), FIXED);
        assert_eq!(FIXED + PAINTING, usize::from(SPARE_BANK));
        assert_eq!(usize::from(SPARE_BANK) + 16, usize::from(SPRITE_BANK));
        assert_eq!(usize::from(SPRITE_BANK) + 16, 256);
        assert_eq!(SPRITE_BANK % 16, 0, "BPLCON4 sceglie i banchi a 16 colori");
        assert_eq!(SPARE_BANK % 16, 0);
        assert_eq!(usize::from(PAINTING_START), FIXED);
    }

    #[test]
    #[should_panic(expected = "i colori dei fiori sono 36")]
    fn the_wrong_number_of_flower_colours_is_refused() {
        let _ = fixed(&[], &dress());
    }

    #[test]
    fn the_outline_of_a_slot_is_the_darkest_tone_of_its_family() {
        let mut fixed = fixed(&flower_seeds(), &dress());
        let blue = usize::from(FLOWERS_START) + TONES;
        assert_eq!(outline(&fixed, 1), u8::try_from(blue).unwrap(), "la base è il tono più scuro");
        fixed.swap(blue, blue + 3);
        assert_eq!(outline(&fixed, 1), u8::try_from(blue + 3).unwrap(), "anche se non è il primo");
        let violet = outline(&fixed, 5);
        assert!((FLOWERS_START + 25..FLOWERS_START + 30).contains(&violet));
    }

    #[test]
    fn the_sheets_never_use_the_black_the_pointer_the_season_or_the_painting() {
        assert!(!drawable(BLACK));
        assert!(POINTER.clone().all(|index| !drawable(index)));
        assert!(SEASON.clone().all(|index| !drawable(index)));
        assert!(!drawable(PAINTING_START));
        assert!(!drawable(SPARE_BANK) && !drawable(SPRITE_BANK));
        assert!(drawable(PAPER) && drawable(GREYS) && drawable(63));
    }
}
