//! La tavolozza dello schermo dell'Amiga: 256 colori, 64 fissi e 192 del dipinto.
//!
//! I 64 colori fissi sono uguali in tutte le stagioni: interfaccia, testo e fiori non cambiano
//! colore quando cambia il dipinto. Il gioco carica i 192 del dipinto con `LoadRGB32` a partire
//! da [`PAINTING_START`], e può spegnerli in grigio o fonderli con quelli di un'altra stagione
//! senza toccare i fissi. Gli indici fissi:
//!
//! | indici | colori |
//! |--------|--------|
//! | 0      | il nero caldo delle bande e del bordo |
//! | 1–4    | l'inchiostro: scuro, pieno, 2/3 e 1/3 sulla carta (l'orlo delle lettere) |
//! | 5–6    | la carta washi e la sua ombra |
//! | 7–11   | il legno dell'ema: scuro, tetto, nicchia, legno, oro |
//! | 12–15  | la seta del kakejiku: primavera, estate, autunno, inverno |
//! | 16–19  | riservati al puntatore (sprite 0): Intuition li riscrive, l'arte non li usa |
//! | 20–23  | il cordino del kakejiku: primavera, estate, autunno, inverno |
//! | 24–27  | quattro grigi neutri |
//! | 28–63  | i fiori: cinque toni per famiglia di colore nell'ordine dei posti (giallo, blu, cremisi, bianco, rosa, viola), dal più scuro, poi sei colori di foglie, stami e steli |

use hirahira_garden::{Fill, JAPANESE_GARDEN, Palette};

use super::colour::{Lab, Rgb, lab, mix, rgb_of};
use super::quantize::{by_lightness, median_cut};

/// I colori fissi.
pub const FIXED: usize = 64;
/// I colori del dipinto.
pub const PAINTING: usize = 192;
/// Il primo indice del dipinto.
pub const PAINTING_START: u8 = 64;
/// Il nero caldo delle bande sopra e sotto il dipinto, e del bordo.
pub const BAND: u8 = 0;
/// L'inchiostro pieno, 2/3 e 1/3 sulla carta: le lettere.
pub const INK: [u8; 3] = [2, 3, 4];
/// La carta washi.
pub const PAPER: u8 = 5;
/// Il legno dell'ema.
pub const WOOD: u8 = 10;
/// La seta del kakejiku della prima stagione; le altre seguono.
pub const SILK: u8 = 12;
/// Il cordino del kakejiku della prima stagione; le altre seguono.
pub const CORD: u8 = 20;
/// I colori riservati al puntatore.
pub const POINTER: core::ops::RangeInclusive<u8> = 16..=19;
/// Il primo colore dei fiori.
pub const FLOWERS_START: u8 = 28;
/// I toni di ogni famiglia di colore.
pub const TONES: usize = 5;
/// I colori di foglie, stami e steli.
pub const EXTRAS: usize = 6;
/// I colori dei fiori.
pub const FLOWERS: usize = 6 * TONES + EXTRAS;

const BLACK: Rgb = [24, 19, 16];
const INK_DARK: Rgb = [18, 13, 10];
const INK_FULL: Rgb = [38, 28, 23];
const PAPER_RGB: Rgb = [242, 235, 217];
const PAPER_SHADE: Rgb = [179, 163, 140];
const WOODS: [Rgb; 5] = [[84, 61, 46], [115, 82, 64], [117, 94, 77], [179, 158, 133], [209, 181, 115]];

/// I colori fissi dal nero al cordino e ai grigi, da 0 a 27: tutto tranne i fiori.
#[must_use]
pub fn interface() -> Vec<Rgb> {
    let ink = |share: f32| rgb_of(mix(lab(PAPER_RGB), lab(INK_FULL), share));
    let mut colours = vec![BLACK, INK_DARK, INK_FULL, ink(2.0 / 3.0), ink(1.0 / 3.0), PAPER_RGB, PAPER_SHADE];
    colours.extend(WOODS);
    colours.extend(JAPANESE_GARDEN.seasons.iter().map(|season| season.dress.silk));
    // Il puntatore: trasparente, poi inchiostro, cordino e carta, se Intuition non li cambia.
    colours.extend([BLACK, INK_FULL, JAPANESE_GARDEN.seasons[0].dress.cord, PAPER_RGB]);
    colours.extend(JAPANESE_GARDEN.seasons.iter().map(|season| season.dress.cord));
    colours.extend([0.35, 0.5, 0.65, 0.8].map(|lightness| rgb_of([lightness, 0.0, 0.0])));
    colours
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

/// I 64 colori fissi, con i colori `flowers` dei fiori.
///
/// # Panics
///
/// Se i colori dei fiori non sono [`FLOWERS`].
#[must_use]
pub fn fixed(flowers: &[Lab]) -> Vec<Rgb> {
    assert_eq!(flowers.len(), FLOWERS, "i colori dei fiori sono {FLOWERS}");
    let mut colours = interface();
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

/// Vero se l'arte può usare l'indice: tutti i fissi tranne il nero delle bande e il puntatore.
#[must_use]
pub fn drawable(index: u8) -> bool {
    index != BAND && !POINTER.contains(&index) && usize::from(index) < FIXED
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_fills_the_indices_before_the_flowers() {
        let interface = interface();
        assert_eq!(interface.len(), usize::from(FLOWERS_START));
        assert_eq!(interface[usize::from(PAPER)], PAPER_RGB);
        assert_eq!(interface[usize::from(INK[0])], INK_FULL);
        assert_eq!(interface[usize::from(WOOD)], WOODS[3]);
        assert_eq!(interface[usize::from(SILK) + 3], JAPANESE_GARDEN.seasons[3].dress.silk);
        assert_eq!(interface[usize::from(CORD) + 2], JAPANESE_GARDEN.seasons[2].dress.cord);
    }

    #[test]
    fn the_ink_on_paper_lightens_step_by_step() {
        let interface = interface();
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
        let fixed = fixed(&flower_seeds());
        assert_eq!(fixed.len(), FIXED);
        assert_eq!(PAINTING + FIXED, 256);
        assert_eq!(usize::from(PAINTING_START), FIXED);
    }

    #[test]
    #[should_panic(expected = "i colori dei fiori sono 36")]
    fn the_wrong_number_of_flower_colours_is_refused() {
        let _ = fixed(&[]);
    }

    #[test]
    fn the_outline_of_a_slot_is_the_darkest_tone_of_its_family() {
        let mut fixed = fixed(&flower_seeds());
        let blue = usize::from(FLOWERS_START) + TONES;
        assert_eq!(outline(&fixed, 1), u8::try_from(blue).unwrap(), "la base è il tono più scuro");
        fixed.swap(blue, blue + 3);
        assert_eq!(outline(&fixed, 1), u8::try_from(blue + 3).unwrap(), "anche se non è il primo");
        let violet = outline(&fixed, 5);
        assert!((FLOWERS_START + 25..FLOWERS_START + 30).contains(&violet));
    }

    #[test]
    fn the_art_never_uses_the_band_the_pointer_or_the_painting() {
        assert!(!drawable(BAND));
        assert!(POINTER.clone().all(|index| !drawable(index)));
        assert!(!drawable(PAINTING_START));
        assert!(drawable(PAPER) && drawable(63));
    }
}
