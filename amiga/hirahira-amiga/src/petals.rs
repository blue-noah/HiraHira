//! I petali che il vento porta via quando un gruppo sboccia, sugli sprite pari 4 e 6: piccoli, a
//! tre colori, riusati in verticale con la catena del DMA ([`crate::sprites::Chain`]). Il moto è
//! quello del desktop (`hirahira_game`, `particles.rs`), in virgola fissa e misurato in celle:
//! partono con una spinta verso destra e un poco verso l'alto, il vento li porta a destra e la
//! gravità li fa scendere piano; in più ondeggiano di lato e girano su se stessi, con quattro
//! disegni, e alla fine della vita si fanno piccoli.
//!
//! **I colori.** Uno sprite solo ha tre colori, i posti 4 × (n / 2) + 1–3 del banco dei pari
//! (224–239, [`crate::sprites::SPARE`]): ogni canale ha i petali di un tipo di fiore, o della
//! brina, nei suoi toni (`app.rs`). Se un gruppo nuovo è di un tipo che non ha un canale, prende
//! quello con meno petali in volo, e quei petali finiscono.
//!
//! **Le catene.** I petali di un canale si ordinano dall'alto e si uniscono in pezzi: due petali
//! vicini in verticale stanno nello stesso pezzo se insieme sono larghi al più 64 pixel, se no il
//! secondo per quel fotogramma non si vede. Tra un pezzo e l'altro resta almeno una riga vuota,
//! in cui il DMA legge le parole di controllo del pezzo dopo.

use core::ops::Range;

use crate::look::{CELL, SCREEN_HEIGHT, SCREEN_WIDTH};
use crate::motion::{PIXEL, TURN, sine};
use crate::sprites::{FIRST_LINE, Shape, Strip, WIDTH};

/// I canali dei petali: due sprite pari, con i colori del banco dei pari.
pub const CHANNELS: [usize; 2] = [4, 6];
/// I petali in volo al più, in tutti e due i canali.
pub const MAX: usize = 16;
/// Le righe dell'immagine dei petali di un canale: tutti i petali uno sotto l'altro.
pub const STRIP_LINES: usize = MAX * LINES;
/// I pezzi di un canale al più.
pub const SEGMENTS: usize = MAX;

/// I disegni di un petale che gira, e quello piccolo della fine: `1` il corpo, `2` la luce, `3`
/// l'ombra. Con le celle di 20 pixel, circa un terzo di cella come sul desktop; larghi al più
/// [`WIDE`] e alti al più [`TALL`].
pub const ART: [&[&str]; FRAMES] = [
    &[".1122..", "111122.", "1111113", ".13333."],
    &["..122", ".1122", "11113", "1113.", ".33.."],
    &["1112222", ".33333."],
    &["221..", "2211.", "31111", ".3111", "..33."],
    &["12", "13"],
];
/// Un pezzo della catena: l'angolo, la riga sotto l'ultima, e quali petali, un bit per petalo.
type Piece = ((i16, i16), i16, u32);

/// I disegni.
pub const FRAMES: usize = 5;
/// La larghezza e l'altezza di un petale, al più.
pub const WIDE: i16 = 7;
/// L'altezza.
pub const TALL: i16 = 5;
#[allow(clippy::cast_sign_loss, reason = "positiva")]
const LINES: usize = TALL as usize;

/// La vita di un petale, in tick: un poco più dei 100 del desktop, perché cade più piano.
const LIFE: u16 = 110;
/// Gli ultimi tick, in cui il petale è piccolo.
const SMALL: u16 = 24;
/// Un centesimo di cella al tick, in 1/256 di pixel: l'unità delle velocità del desktop.
const HUNDREDTH: i32 = CELL as i32 * PIXEL / 100;
/// Il vento e la gravità del desktop: 0,0008 e 0,0006 celle per tick a ogni tick.
const WIND: i32 = HUNDREDTH * 8 / 100;
const GRAVITY: i32 = HUNDREDTH * 6 / 100;
/// La caduta più veloce: lenta, 0,02 celle al tick.
const FALL: i32 = 2 * HUNDREDTH;
/// L'ondeggiamento di lato: un settimo di cella, un giro in 64 tick.
const SWAY: i32 = CELL as i32 / 7;
const SWAY_SPEED: i32 = TURN / 64;

/// Di che cosa sono i petali di un canale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Il fiore del posto.
    Blossom(u8),
    /// La brina.
    Frost,
}

/// Un petale in volo, in 1/256 di pixel sullo schermo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Petal {
    x: i32,
    y: i32,
    speed_x: i32,
    speed_y: i32,
    age: u16,
    phase: i32,
    spin: u16,
    channel: usize,
}

impl Petal {
    /// L'angolo in alto a sinistra in questo momento, in pixel, e il disegno.
    fn look(&self) -> ((i16, i16), usize) {
        let sway = SWAY * sine(self.phase + i32::from(self.age) * SWAY_SPEED) / 16_384;
        let x = self.x / PIXEL + sway - i32::from(WIDE) / 2;
        let y = self.y / PIXEL - i32::from(TALL) / 2;
        let frame = if LIFE - self.age <= SMALL {
            FRAMES - 1
        } else {
            (usize::from(self.age * self.spin / 64) + usize::try_from(self.phase).unwrap_or(0)) % (FRAMES - 1)
        };
        ((i16::try_from(x).unwrap_or(i16::MAX), i16::try_from(y).unwrap_or(i16::MAX)), frame)
    }
}

/// Un pezzo della catena di un canale: l'angolo sullo schermo e le righe dell'immagine.
pub type Segment = ((i16, i16), Range<usize>);

/// Tutti i petali in volo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Petals {
    items: [Option<Petal>; MAX],
    kinds: [Option<Kind>; 2],
    random: u32,
}

impl Petals {
    /// Nessun petale.
    pub const NEW: Self = Self { items: [None; MAX], kinds: [None; 2], random: 0x2545_F491 };

    /// Il tipo dei petali del canale `channel`, da 0 a 1.
    #[must_use]
    pub fn kind(&self, channel: usize) -> Option<Kind> {
        self.kinds.get(channel).copied().flatten()
    }

    /// Il canale per i petali di `kind`: quello che li ha già, o quello con meno petali in volo,
    /// i cui petali finiscono. Vero in più se i colori del canale cambiano.
    pub fn claim(&mut self, kind: Kind) -> (usize, bool) {
        if let Some(channel) = self.kinds.iter().position(|had| *had == Some(kind)) {
            return (channel, false);
        }
        let flying =
            |channel: usize| self.items.iter().flatten().filter(|petal| petal.channel == channel).count();
        let channel = usize::from(flying(1) < flying(0));
        for slot in &mut self.items {
            if slot.is_some_and(|petal| petal.channel == channel) {
                *slot = None;
            }
        }
        self.kinds[channel] = Some(kind);
        (channel, true)
    }

    /// Un petale nuovo sul canale `channel`, attorno al centro `(x, y)` di una cella, in pixel:
    /// niente se sono già [`MAX`].
    pub fn spawn(&mut self, channel: usize, (x, y): (i16, i16)) {
        let Some(slot) = self.items.iter().position(Option::is_none) else {
            return;
        };
        let spread = i32::from(CELL) * PIXEL * 3 / 10;
        let petal = Petal {
            x: i32::from(x) * PIXEL + self.between(-spread, spread),
            y: i32::from(y) * PIXEL + self.between(-spread, spread),
            speed_x: self.between(HUNDREDTH, 5 * HUNDREDTH),
            speed_y: -self.between(0, 3 * HUNDREDTH),
            age: 0,
            phase: self.between(0, TURN),
            spin: u16::try_from(self.between(8, 24)).unwrap_or(16),
            channel: channel.min(1),
        };
        self.items[slot] = Some(petal);
    }

    /// Un tick: si muovono, e finiscono quelli vecchi o fuori dallo schermo.
    pub fn tick(&mut self) {
        for slot in &mut self.items {
            let Some(petal) = slot else {
                continue;
            };
            petal.age += 1;
            petal.x += petal.speed_x;
            petal.y += petal.speed_y;
            petal.speed_x += WIND;
            petal.speed_y = (petal.speed_y + GRAVITY).min(FALL);
            let gone =
                petal.x >= i32::from(SCREEN_WIDTH) * PIXEL || petal.y >= i32::from(SCREEN_HEIGHT) * PIXEL;
            if petal.age >= LIFE || gone {
                *slot = None;
            }
        }
    }

    /// Vero se non ci sono petali in volo.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.iter().all(Option::is_none)
    }

    /// I petali del canale `channel` in questo momento: li mette uno sotto l'altro in `strip`, con
    /// i disegni `shapes`, e scrive in `segments` i pezzi della catena, dall'alto. Dà quanti pezzi.
    pub fn layout<const H: usize>(
        &self,
        channel: usize,
        shapes: &[Shape; FRAMES],
        strip: &mut Strip<H>,
        segments: &mut [Option<Segment>; SEGMENTS],
    ) -> usize {
        // I petali visibili del canale, dall'alto.
        let mut shown: [Option<((i16, i16), usize)>; MAX] = [None; MAX];
        let mut count = 0;
        for petal in self.items.iter().flatten().filter(|petal| petal.channel == channel) {
            let ((x, y), frame) = petal.look();
            if x >= 0 && y >= FIRST_LINE && y + TALL <= SCREEN_HEIGHT {
                shown[count] = Some(((x, y), frame));
                count += 1;
            }
        }
        let shown = &mut shown[..count];
        shown.sort_unstable_by_key(|petal| petal.map(|((_, y), _)| y));
        // I pezzi: l'angolo, la riga sotto l'ultima, e quali petali.
        let mut pieces: [Option<Piece>; SEGMENTS] = [None; SEGMENTS];
        let mut used = 0_usize;
        for (index, &((x, y), _)) in shown.iter().flatten().enumerate() {
            let bit = 1 << index;
            match used.checked_sub(1).and_then(|last| pieces[last].as_mut()) {
                // Abbastanza sotto il pezzo di prima: uno nuovo, dopo una riga vuota.
                Some((_, bottom, _)) if y > *bottom => {}
                Some(((left, _), bottom, members)) => {
                    let right = shown.iter().flatten().enumerate().filter(|(at, _)| *members >> at & 1 == 1);
                    let right = right.map(|(_, ((x, _), _))| *x + WIDE).max().unwrap_or(*left).max(x + WIDE);
                    if right - (*left).min(x) <= WIDTH {
                        *left = (*left).min(x);
                        *bottom = (*bottom).max(y + TALL);
                        *members |= bit;
                    }
                    continue;
                }
                None => {}
            }
            if let Some(piece) = pieces.get_mut(used) {
                *piece = Some(((x, y), y + TALL, bit));
                used += 1;
            }
        }
        let lines: usize = pieces
            .iter()
            .flatten()
            .map(|((_, top), bottom, _)| usize::try_from(bottom - top).unwrap_or(0))
            .sum();
        strip.clear(lines);
        let mut start = 0;
        *segments = [const { None }; SEGMENTS];
        for (segment, ((left, top), bottom, members)) in segments.iter_mut().zip(pieces.iter().flatten()) {
            for (_, &((x, y), frame)) in
                shown.iter().flatten().enumerate().filter(|(at, _)| members >> at & 1 == 1)
            {
                let column = usize::try_from(x - left).unwrap_or(0);
                let line = i32::try_from(start).unwrap_or(0) + i32::from(y - top);
                strip.place(&shapes[frame], column, line);
            }
            let height = usize::try_from(bottom - top).unwrap_or(0);
            *segment = Some(((*left, *top), start..start + height));
            start += height;
        }
        used
    }

    /// Un numero tra `low` e `high`: il caso dei petali è solo estetico, separato da quello della
    /// partita.
    fn between(&mut self, low: i32, high: i32) -> i32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        let span = u32::try_from(high - low).unwrap_or(0).max(1);
        low + i32::try_from((self.random >> 8) % span).unwrap_or(0)
    }
}

impl Default for Petals {
    fn default() -> Self {
        Self::NEW
    }
}

/// I disegni dei petali, pronti per gli sprite.
#[must_use]
pub fn shapes() -> [Shape; FRAMES] {
    ART.map(Shape::art)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::FIELD;

    fn centre() -> (i16, i16) {
        (FIELD.x + CELL / 2, FIELD.y + 5 * CELL + CELL / 2)
    }

    #[test]
    fn a_petal_drifts_right_with_the_wind_falls_slowly_and_ends() {
        let mut petals = Petals::NEW;
        petals.spawn(0, centre());
        let start = petals.items[0].unwrap();
        let mut lowest = start.y;
        for _ in 0..60 {
            petals.tick();
            lowest = lowest.max(petals.items[0].unwrap().y);
        }
        let later = petals.items[0].unwrap();
        assert!(later.x > start.x + 10 * PIXEL, "il vento lo porta a destra");
        assert!(later.speed_y > 0 && later.speed_y <= FALL, "scende, piano");
        assert!(later.y < start.y + 2 * i32::from(CELL) * PIXEL, "non cade come un sasso");
        for _ in 60..LIFE {
            petals.tick();
        }
        assert!(petals.is_empty(), "dopo la sua vita finisce");
    }

    #[test]
    fn a_petal_sways_spins_and_ends_small() {
        let mut petals = Petals::NEW;
        petals.spawn(0, centre());
        let mut frames = [false; FRAMES];
        let mut xs = Vec::new();
        for _ in 0..LIFE - 1 {
            petals.tick();
            let ((x, _), frame) = petals.items[0].unwrap().look();
            frames[frame] = true;
            xs.push(i32::from(x) - petals.items[0].unwrap().x / PIXEL);
        }
        assert_eq!(frames, [true; FRAMES], "gira con tutti i disegni, e alla fine è piccolo");
        let (low, high) = (xs.iter().min().unwrap(), xs.iter().max().unwrap());
        assert!(high - low >= SWAY, "ondeggia: {low} {high}");
    }

    #[test]
    fn petals_leaving_the_screen_end() {
        let mut petals = Petals::NEW;
        petals.spawn(1, (SCREEN_WIDTH - 1, FIELD.y + CELL));
        for _ in 0..30 {
            petals.tick();
        }
        assert!(petals.is_empty());
    }

    #[test]
    fn there_are_at_most_sixteen_petals() {
        let mut petals = Petals::NEW;
        for _ in 0..40 {
            petals.spawn(0, centre());
        }
        assert_eq!(petals.items.iter().flatten().count(), MAX);
    }

    #[test]
    fn a_kind_keeps_its_channel_and_a_new_one_takes_the_emptier() {
        let mut petals = Petals::NEW;
        assert_eq!(petals.claim(Kind::Blossom(2)), (0, true));
        assert_eq!(petals.claim(Kind::Blossom(2)), (0, false));
        petals.spawn(0, centre());
        assert_eq!(petals.claim(Kind::Frost), (1, true));
        petals.spawn(1, centre());
        petals.spawn(1, centre());
        assert_eq!(petals.kind(1), Some(Kind::Frost));
        // Il terzo tipo prende il canale con meno petali, e quelli finiscono.
        assert_eq!(petals.claim(Kind::Blossom(4)), (0, true));
        assert_eq!(petals.items.iter().flatten().filter(|petal| petal.channel == 0).count(), 0);
        assert_eq!(petals.items.iter().flatten().filter(|petal| petal.channel == 1).count(), 2);
        assert_eq!(petals.kind(0), Some(Kind::Blossom(4)));
        assert_eq!(petals.kind(7), None);
    }

    #[test]
    fn petals_close_together_share_a_piece_and_far_ones_get_their_own_after_a_blank_line() {
        let shapes = shapes();
        let mut petals = Petals::NEW;
        let place = |petals: &mut Petals, slot: usize, x: i16, y: i16| {
            // Fase zero: il seno è zero e non ondeggia.
            let petal = Petal {
                x: i32::from(x + WIDE / 2) * PIXEL,
                y: i32::from(y + TALL / 2) * PIXEL,
                speed_x: 0,
                speed_y: 0,
                age: 0,
                phase: 0,
                spin: 0,
                channel: 0,
            };
            petals.items[slot] = Some(petal);
        };
        place(&mut petals, 0, 100, 50);
        place(&mut petals, 1, 130, 52);
        place(&mut petals, 2, 100, 50 + TALL);
        place(&mut petals, 3, 300, 54);
        place(&mut petals, 4, 100, 200);
        let mut strip = Strip::<STRIP_LINES>::EMPTY;
        let mut segments = [const { None }; SEGMENTS];
        assert_eq!(petals.layout(0, &shapes, &mut strip, &mut segments), 2);
        // I primi due nello stesso pezzo; il terzo tocca il pezzo ma ci sta; il quarto è troppo a
        // destra e per ora non si vede; il quinto ha il suo pezzo.
        let (corner, lines) = segments[0].clone().unwrap();
        assert_eq!(corner, (100, 50));
        assert_eq!(lines, 0..usize::try_from(2 * TALL).unwrap());
        let (corner, lines) = segments[1].clone().unwrap();
        assert_eq!((corner, lines.len()), ((100, 200), LINES));
        assert_eq!(strip.height, lines.end);
        assert_ne!(strip.lines[0], [0; 8], "il disegno del primo petale");
        assert!(petals.layout(1, &shapes, &mut strip, &mut segments) == 0 && segments[0].is_none());
    }
}
