//! Lo sboccio con la palette, il trucco classico dell'Amiga: quando il vento porta via un gruppo,
//! o l'onda spazza il campo, le sue celle si ridisegnano una volta sola in pochi colori riservati
//! ([`SLOTS`]), e l'animazione è tutta un cambio di quei colori. Prima un lampo verso una luce
//! calda, poi una dissolvenza verso il tono medio del velo sotto il campo; alla fine le celle si
//! ricompongono una volta con il dipinto. Così uno sboccio costa due ricomposizioni per cella
//! invece di una ogni tre tick, e funziona uguale in qualunque risoluzione.
//!
//! **I colori riservati.** Sono quelli del banco degli sprite pari, 224–239 ([`SPARE`]), che non
//! servono agli sprite pari: il trasparente di ogni coppia di canali, i tre colori del canale 2,
//! che è unito al 3 e legge il banco dei dispari, e nessuno di quelli del puntatore e dei petali.
//! Sono sette. I colori dei fiori del gruppo, tutti i fotogrammi aperti delle varietà che ci sono,
//! si riducono a sette come quelli della coppia ([`Bank::choose_few`]): il primo fotogramma
//! dello sboccio è il fiore com'era, con pochi toni fusi, e da lì parte il lampo.
//!
//! **Il tempo.** Il lampo e la dissolvenza seguono i tick del core da quando i colori sono pronti:
//! la carica per 10/36 della raffica, come sul desktop, e la dissolvenza fino a 35/36: arriva al
//! velo quando il core toglie i fiori, senza fermarsi prima. Più forte a
//! ogni anello della catena. Un solo gruppo alla volta: se il precedente ha ancora celle nei colori
//! riservati, quello dopo resta fermo nei suoi colori finché si liberano (`app.rs`).

use crate::sprites::{Bank, Near, SPARE, single_colours};

/// I canali degli sprite pari che usano il banco dei pari con colori loro: il puntatore e i
/// petali ([`crate::petals::CHANNELS`]).
const EVEN_CHANNELS: [usize; 3] = [0, crate::petals::CHANNELS[0], crate::petals::CHANNELS[1]];

/// Quanti colori riservati ha lo sboccio.
pub const COUNT: usize = 7;

/// I colori riservati, nel banco degli sprite pari: quelli che nessuno sprite pari legge.
pub const SLOTS: [usize; COUNT] = {
    let mut slots = [0; COUNT];
    let mut next = 0;
    let mut index = 0;
    while index < 16 {
        let mut taken = false;
        let mut channel = 0;
        while channel < EVEN_CHANNELS.len() {
            let first = single_colours(EVEN_CHANNELS[channel]);
            taken |= index >= first && index < first + 3;
            channel += 1;
        }
        if !taken {
            slots[next] = SPARE + index;
            next += 1;
        }
        index += 1;
    }
    assert!(next == COUNT, "sette colori liberi nel banco dei pari");
    slots
};

/// Un colore in byte RGB.
pub type Rgb = [u8; 3];

/// I colori di uno sboccio: in quale colore riservato va ogni colore fisso dei fiori del gruppo,
/// e da quale colore parte ogni colore riservato.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours {
    /// Da colore fisso a colore riservato, per [`crate::field::Tile::mapped`].
    pairs: [(u8, u8); 64],
    len: usize,
    /// Il colore fisso da cui parte ogni colore riservato; 0 se non si usa.
    pub start: [u8; COUNT],
}

impl Colours {
    /// I colori per i fiori che usano `usage` pixel di ogni colore fisso, tra i colori fissi `rgb`.
    #[must_use]
    pub fn choose<N: Near + ?Sized>(usage: &[u32; 64], rgb: &N) -> Self {
        let bank = Bank::choose_few(usage, rgb, COUNT);
        let mut colours = Self { pairs: [(0, 0); 64], len: 0, start: [0; COUNT] };
        colours.start.copy_from_slice(&bank.colours[..COUNT]);
        for (fixed, &slot) in (0_u8..).zip(&bank.slot) {
            if let Some(&reserved) = usize::from(slot).checked_sub(1).and_then(|slot| SLOTS.get(slot)) {
                colours.pairs[colours.len] = (fixed, u8::try_from(reserved).unwrap_or(0));
                colours.len += 1;
            }
        }
        colours
    }

    /// Da colore fisso a colore riservato.
    #[must_use]
    pub fn pairs(&self) -> &[(u8, u8)] {
        &self.pairs[..self.len]
    }
}

/// La luce del lampo, in 1/256, al primo anello della catena e in più per ogni anello dopo.
const FLASH: u32 = 150;
const FLASH_PER_LINK: u32 = 25;
const FLASH_MAX: u32 = 220;

/// Il colore di un colore riservato che parte da `start`, dopo `ticks` tick su `total` della
/// raffica, all'anello `chain` della catena: verso `light`, poi verso `veil`.
#[must_use]
pub fn shade(start: Rgb, light: Rgb, veil: Rgb, (ticks, total): (u16, u16), chain: u8) -> Rgb {
    let total = u32::from(total.max(1));
    let ticks = u32::from(ticks).min(total);
    let charge = (total * 10 / 36).max(1);
    let fade = (total * 35 / 36).max(charge + 1);
    let flash = (FLASH + FLASH_PER_LINK * u32::from(chain.saturating_sub(1))).min(FLASH_MAX);
    if ticks < charge {
        return mix(start, light, flash * smooth(ticks * 256 / charge) / 256);
    }
    let peak = mix(start, light, flash);
    mix(peak, veil, smooth(((ticks - charge) * 256 / (fade - charge)).min(256)))
}

/// La curva morbida 3t² − 2t³, in 1/256.
const fn smooth(t: u32) -> u32 {
    let t = if t > 256 { 256 } else { t };
    t * t * (3 * 256 - 2 * t) / (256 * 256)
}

/// Da `from` a `to` per `share` 256-esimi.
#[must_use]
pub fn mix(from: Rgb, to: Rgb, share: u32) -> Rgb {
    let share = share.min(256);
    core::array::from_fn(|channel| {
        let value = (u32::from(from[channel]) * (256 - share) + u32::from(to[channel]) * share) / 256;
        u8::try_from(value).unwrap_or(u8::MAX)
    })
}

/// Il colore medio dei pixel contati in `counts`, per colore, tra i colori `rgb`.
#[must_use]
pub fn average(counts: &[u32; 256], rgb: &[u8]) -> Rgb {
    let mut sums = [0_u32; 3];
    let mut total = 0_u32;
    for (index, &count) in counts.iter().enumerate().filter(|(_, count)| **count > 0) {
        let Some(colour) = rgb.get(index * 3..index * 3 + 3) else {
            continue;
        };
        for (sum, &value) in sums.iter_mut().zip(colour) {
            *sum += count * u32::from(value);
        }
        total += count;
    }
    sums.map(|sum| u8::try_from(sum / total.max(1)).unwrap_or(u8::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reserved_colours_are_the_seven_no_even_sprite_reads() {
        assert_eq!(SLOTS, [224, 228, 229, 230, 231, 232, 236]);
        for channel in EVEN_CHANNELS {
            let first = SPARE + single_colours(channel);
            assert!(SLOTS.iter().all(|slot| !(first..first + 3).contains(slot)), "canale {channel}");
        }
    }

    #[test]
    fn the_bloom_starts_from_the_blossom_flashes_and_fades_into_the_veil() {
        let (start, light, veil) = ([200, 40, 80], [250, 245, 235], [90, 100, 80]);
        assert_eq!(shade(start, light, veil, (0, 36), 1), start, "il primo fotogramma è il fiore");
        let peak = shade(start, light, veil, (10, 36), 1);
        assert!(peak[1] > 150 && peak[1] < light[1], "verso la luce, non tutta: {peak:?}");
        let middle = shade(start, light, veil, (20, 36), 1);
        assert!(middle[1] < peak[1] && middle[1] > veil[1], "si spegne: {middle:?}");
        assert_ne!(shade(start, light, veil, (30, 36), 1), veil, "si spegne fino alla fine");
        assert_eq!(shade(start, light, veil, (35, 36), 1), veil);
        assert_eq!(shade(start, light, veil, (99, 36), 1), veil, "e resta il velo");
        let chained = shade(start, light, veil, (10, 36), 4);
        assert!(chained[1] > peak[1], "più luce a ogni anello: {chained:?}");
        // Anche l'onda, che dura 90 tick.
        assert_eq!(shade(start, light, veil, (88, 90), 1), veil);
        assert_eq!(shade(start, light, veil, (0, 0), 1), start);
    }

    #[test]
    fn the_colours_of_a_group_melt_into_seven_reserved_ones() {
        let rgb: Vec<Rgb> = (0..64).map(|index| [index * 4; 3]).collect();
        let mut usage = [0; 64];
        for (index, count) in usage.iter_mut().enumerate().skip(28).take(10) {
            *count = u32::try_from(index).unwrap();
        }
        usage[0] = 300;
        let colours = Colours::choose(&usage, rgb.as_slice());
        assert_eq!(colours.pairs().len(), 10, "ogni colore usato ha un posto");
        assert!(colours.pairs().iter().all(|(fixed, reserved)| {
            (28..38).contains(fixed) && SLOTS.contains(&usize::from(*reserved))
        }));
        assert!(colours.start.iter().all(|start| (28..38).contains(start)));
        let few = Colours::choose(&[0; 64], rgb.as_slice());
        assert_eq!((few.pairs().len(), few.start), (0, [0; COUNT]));
    }

    #[test]
    fn the_veil_tone_is_the_average_of_its_pixels() {
        let mut counts = [0; 256];
        counts[1] = 3;
        counts[2] = 1;
        let rgb = [0, 0, 0, 100, 0, 40, 200, 80, 0];
        assert_eq!(average(&counts, &rgb), [125, 20, 30]);
        counts[200] = 5;
        assert_eq!(average(&counts, &rgb), [125, 20, 30], "fuori dai colori non conta");
        assert_eq!(average(&[0; 256], &rgb), [0, 0, 0]);
    }
}
