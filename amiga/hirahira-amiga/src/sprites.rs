//! Gli sprite dell'hardware per ciò che si muove: la coppia che cade sugli sprite 2 e 3 uniti,
//! il quadrato di dove atterrerà sullo sprite 5, i petali di uno sboccio sugli sprite 4 e 6. I
//! fiori fermi restano nel campo composto ([`crate::field`]). Qui c'è la parte che non tocca il
//! sistema e si prova sul Mac: i colori, le immagini larghe 64 pixel e le catene di dati che il
//! DMA degli sprite legge riga per riga.
//!
//! **I colori.** `BPLCON4` dà agli sprite dispari, e ai pari uniti a un dispari, un banco di 16
//! colori, e ai pari un altro. Il gioco usa 240–255 ([`BANK`]) per i dispari e 224–239
//! ([`SPARE`]) per i pari: i dipinti li lasciano liberi. Due sprite uniti hanno 15 colori più il
//! trasparente, dal banco dei dispari; uno sprite solo ne ha 3, i posti 4 × (n / 2) + 1–3 del
//! suo banco. A ogni coppia nuova [`Bank::choose`] sceglie i 15 colori tra quelli fissi dei suoi
//! due fiori, in tutti i fotogrammi: i toni delle due famiglie, il contorno, le foglie e gli
//! stami. Se sono più di 15, il colore usato da meno pixel si fonde con il più vicino tra gli
//! altri, finché ne restano 15: vanno via per primi i toni rari, come le punte di un pixel, e
//! restano le famiglie e il contorno. Lo sprite 5, da solo, legge i posti 9–11 del banco della
//! coppia: [`Bank::pin`] ci mette il tono chiaro di ciascuno dei due fiori, per i quadrati.
//!
//! **Le catene.** Il DMA di uno sprite legge le parole di controllo, posizione e altezza, poi le
//! righe dell'immagine, poi di nuovo le parole di controllo: lo stesso sprite si riusa più in
//! basso, dopo almeno una riga vuota. Il copper di sistema, con una `UCopList`, punta ogni canale
//! a una riga finta in cima allo schermo ([`DUMMY_LINE`]); dopo quella, tutta la catena sta nella
//! nostra memoria ([`Chain`]) e cambia senza ricostruire le liste del copper.

use crate::field::{SIDE, Tile};
use crate::look::FIELD;

/// Il primo colore del banco degli sprite dispari e uniti: `SPRITE_BANK` di `hirahira_assets`,
/// `palette.rs`.
pub const BANK: usize = 240;
/// Il primo colore del banco degli sprite pari: `SPARE_BANK` di `hirahira_assets`.
pub const SPARE: usize = 224;
/// I tre colori di uno sprite solo, nel suo banco: dal posto 4 × (n / 2) + 1.
#[must_use]
pub const fn single_colours(channel: usize) -> usize {
    4 * (channel / 2) + 1
}
/// I colori di due sprite uniti, oltre al trasparente.
pub const SLOTS: usize = 15;
/// La larghezza degli sprite, in pixel: 64, con `FMODE` che il sistema mette per il puntatore.
pub const WIDTH: i16 = 64;
/// La riga dello schermo della riga finta che il copper dà a ogni canale: la prima riga dello
/// schermo è la riga 0 del ViewPort.
pub const DUMMY_LINE: i16 = 2;
/// La prima riga in cui può cominciare uno sprite, dopo la riga finta e la riga in cui il DMA
/// legge le parole di controllo.
pub const FIRST_LINE: i16 = DUMMY_LINE + 2;

/// I colori di un fiore, pixel per pixel: 0 è il trasparente.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Indexed {
    /// I colori fissi, riga per riga.
    pub pixels: [[u8; SIDE]; SIDE],
}

impl Indexed {
    /// Un fiore vuoto.
    pub const EMPTY: Self = Self { pixels: [[0; SIDE]; SIDE] };

    /// I colori di uno sprite del campo.
    #[must_use]
    pub fn of(tile: &Tile) -> Self {
        Self { pixels: tile.colours() }
    }

    /// Quanti pixel usano ogni colore fisso, sommati a `usage`; anche lo zero, il trasparente,
    /// che [`Bank::choose`] non guarda.
    pub fn count(&self, usage: &mut [u32; 64]) {
        for &pixel in self.pixels.as_flattened() {
            usage[usize::from(pixel & 63)] += 1;
        }
    }
}

/// I 15 colori del banco per una coppia: quale colore fisso va in ogni posto del banco, e in
/// quale posto finisce ogni colore fisso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bank {
    /// Il colore fisso di ogni posto, da 1 a 15; 0 se il posto è libero.
    pub colours: [u8; SLOTS],
    /// Il posto di ogni colore fisso, da 1 a 15; 0 per il trasparente e i colori non usati.
    pub slot: [u8; 64],
}

impl Bank {
    /// Sceglie al più 15 colori tra quelli usati da `usage` pixel, fondendo i meno usati con il
    /// più vicino in `rgb`, i colori fissi.
    #[must_use]
    pub fn choose<N: Near + ?Sized>(usage: &[u32; 64], rgb: &N) -> Self {
        Self::choose_few(usage, rgb, SLOTS)
    }

    /// Come [`Bank::choose`], ma al più `slots` colori, da 1 a 15.
    #[must_use]
    pub fn choose_few<N: Near + ?Sized>(usage: &[u32; 64], rgb: &N, slots: usize) -> Self {
        let slots = slots.clamp(1, SLOTS);
        let mut usage = *usage;
        usage[0] = 0;
        // Dove va ogni colore: a se stesso finché non si fonde.
        let mut target: [u8; 64] = core::array::from_fn(|index| u8::try_from(index).unwrap_or(0));
        // Solo i colori usati: sul 68020 si sceglie a ogni coppia nuova, e conta.
        let mut alive = [0_usize; 64];
        let mut count = 0;
        for index in (1..64).filter(|&index| usage[index] > 0) {
            alive[count] = index;
            count += 1;
        }
        while count > slots {
            // Il meno usato, e tra quelli il più alto.
            let Some(at) = (0..count).min_by_key(|&at| (usage[alive[at]], 64 - alive[at])) else {
                break;
            };
            let rare = alive[at];
            alive[at] = alive[count - 1];
            count -= 1;
            let Some(near) =
                alive[..count].iter().copied().min_by_key(|&index| (rgb.distance(rare, index), index))
            else {
                break;
            };
            usage[near] += usage[rare];
            usage[rare] = 0;
            let (rare, near) = (u8::try_from(rare).unwrap_or(0), u8::try_from(near).unwrap_or(0));
            for goes in &mut target {
                if *goes == rare {
                    *goes = near;
                }
            }
        }
        let mut bank = Self { colours: [0; SLOTS], slot: [0; 64] };
        let mut next = 0;
        for index in (1..64).filter(|&index| usage[index] > 0) {
            if let Some(colour) = bank.colours[..slots].get_mut(next) {
                *colour = u8::try_from(index).unwrap_or(0);
                next += 1;
            }
        }
        for (index, goes) in target.iter().enumerate().skip(1) {
            if let Some(slot) = bank.colours.iter().position(|colour| colour == goes) {
                bank.slot[index] = u8::try_from(slot + 1).unwrap_or(0);
            }
        }
        bank
    }

    /// Il posto, da 1 a 15, del colore fisso `colour`, o di quello del banco che lo sostituisce;
    /// se `colour` non è nel banco, del colore del banco più vicino. 0 se il banco è vuoto.
    #[must_use]
    pub fn slot_of(&self, colour: u8, rgb: &[[u8; 3]]) -> u8 {
        let colour = usize::from(colour) % 64;
        match self.slot[colour] {
            0 => {
                let used = self.colours.iter().filter(|fixed| **fixed != 0).copied();
                used.min_by_key(|&fixed| distance(rgb, colour, usize::from(fixed)))
                    .map_or(0, |near| self.slot[usize::from(near)])
            }
            slot => slot,
        }
    }

    /// Mette nel posto `slot`, da 1 a 15, il colore di [`Bank::slot_of`] per `colour`,
    /// scambiandolo con quello che c'era: le immagini fatte dopo seguono i posti nuovi.
    pub fn pin(&mut self, colour: u8, slot: u8, rgb: &[[u8; 3]]) {
        let from = self.slot_of(colour, rgb);
        let (Some(a), Some(b)) = (usize::from(from).checked_sub(1), usize::from(slot).checked_sub(1)) else {
            return;
        };
        if a == b || b >= SLOTS {
            return;
        }
        self.colours.swap(a, b);
        for goes in &mut self.slot {
            if *goes == from {
                *goes = slot;
            } else if *goes == slot {
                *goes = from;
            }
        }
    }
}

/// Le distanze tra i colori fissi: calcolate a ogni scelta dai colori, o lette da una tavola.
pub trait Near {
    /// La distanza tra i colori fissi `left` e `right`.
    fn distance(&self, left: usize, right: usize) -> u32;
}

impl Near for [[u8; 3]] {
    fn distance(&self, left: usize, right: usize) -> u32 {
        distance(self, left, right)
    }
}

impl<const N: usize> Near for [[u8; 3]; N] {
    fn distance(&self, left: usize, right: usize) -> u32 {
        distance(self, left, right)
    }
}

/// Le distanze tra tutti i 64 colori fissi, calcolate una volta per dipinto: sul 68030 sceglie i
/// colori in un quinto del tempo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Distances(pub [[u32; 64]; 64]);

impl Distances {
    /// Le distanze tra i colori fissi `rgb`.
    #[must_use]
    pub fn of(rgb: &[[u8; 3]]) -> Self {
        Self(core::array::from_fn(|left| core::array::from_fn(|right| distance(rgb, left, right))))
    }

    /// Le riempie in posto, senza una tavola di 16 KiB sulla pila.
    pub fn fill(&mut self, rgb: &[[u8; 3]]) {
        for (left, row) in self.0.iter_mut().enumerate() {
            for (right, value) in row.iter_mut().enumerate() {
                *value = distance(rgb, left, right);
            }
        }
    }
}

impl Near for Distances {
    fn distance(&self, left: usize, right: usize) -> u32 {
        self.0.get(left).and_then(|row| row.get(right)).copied().unwrap_or(u32::MAX)
    }
}

/// La distanza tra due colori fissi, pesata come vede l'occhio: il verde conta di più.
fn distance(rgb: &[[u8; 3]], left: usize, right: usize) -> u32 {
    let (Some(left), Some(right)) = (rgb.get(left), rgb.get(right)) else {
        return u32::MAX;
    };
    [2, 4, 3]
        .iter()
        .zip(left.iter().zip(right))
        .map(|(weight, (a, b))| weight * u32::from(a.abs_diff(*b)).pow(2))
        .sum()
}

/// Un fiore pronto per gli sprite: per ogni riga la maschera e i quattro piani del posto nel
/// banco, allineati a sinistra in una parola lunga.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    masks: [u32; SIDE],
    planes: [[u32; 4]; SIDE],
}

impl Shape {
    /// Un fiore vuoto.
    pub const EMPTY: Self = Self { masks: [0; SIDE], planes: [[0; 4]; SIDE] };

    /// Il quadrato vuoto di dove atterrerà un fiore ([`crate::look::OUTLINE`]), nei piani del
    /// colore `value`, da 1 a 3, di uno sprite solo.
    #[must_use]
    pub fn outline(value: u32) -> Self {
        let mut shape = Self::EMPTY;
        for ((mask, planes), row) in shape.masks.iter_mut().zip(&mut shape.planes).zip(crate::look::OUTLINE) {
            *mask = row;
            for (plane, bits) in planes.iter_mut().enumerate().take(2) {
                if value >> plane & 1 == 1 {
                    *bits = row;
                }
            }
        }
        shape
    }

    /// Un disegno piccolo, riga per riga: `.` trasparente, `1`–`3` i colori di uno sprite solo.
    #[must_use]
    pub fn art(rows: &[&str]) -> Self {
        let mut shape = Self::EMPTY;
        for ((mask, planes), row) in shape.masks.iter_mut().zip(&mut shape.planes).zip(rows) {
            for (x, pixel) in row.bytes().enumerate().take(SIDE) {
                let value = u32::from(pixel.wrapping_sub(b'0'));
                if (1..=3).contains(&value) {
                    let bit = 1 << (31 - x);
                    *mask |= bit;
                    planes[0] |= if value & 1 == 1 { bit } else { 0 };
                    planes[1] |= if value & 2 == 2 { bit } else { 0 };
                }
            }
        }
        shape
    }

    /// Il fiore `indexed` nei posti di `bank`.
    #[must_use]
    pub fn of(indexed: &Indexed, bank: &Bank) -> Self {
        let mut shape = Self::EMPTY;
        // Riga per riga in variabili locali: sul 68020 senza Fast RAM ogni accesso alla memoria
        // costa, e la conversione si rifà a ogni coppia nuova.
        for ((pixels, mask), planes) in indexed.pixels.iter().zip(&mut shape.masks).zip(&mut shape.planes) {
            let (mut covered, mut p0, mut p1, mut p2, mut p3) = (0_u32, 0_u32, 0_u32, 0_u32, 0_u32);
            for &pixel in pixels {
                let slot = u32::from(bank.slot[usize::from(pixel & 63)]);
                covered = covered << 1 | u32::from(slot != 0);
                p0 = p0 << 1 | (slot & 1);
                p1 = p1 << 1 | (slot >> 1 & 1);
                p2 = p2 << 1 | (slot >> 2 & 1);
                p3 = p3 << 1 | (slot >> 3);
            }
            let align = 32 - u32::try_from(SIDE).unwrap_or(0);
            *mask = covered << align;
            *planes = [p0 << align, p1 << align, p2 << align, p3 << align];
        }
        shape
    }
}

/// Un'immagine larga 64 pixel per due sprite uniti: per ogni riga i quattro piani, ognuno in due
/// parole lunghe, la metà sinistra e la destra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strip<const H: usize> {
    /// Le righe: piano 0 a sinistra e a destra, poi il piano 1, 2 e 3.
    pub lines: [[u32; 8]; H],
    /// Le righe usate.
    pub height: usize,
    /// Cresce a ogni [`Strip::clear`]: le catene riconoscono un'immagine che hanno già.
    version: u32,
}

impl<const H: usize> Strip<H> {
    /// Un'immagine vuota, alta zero.
    pub const EMPTY: Self = Self { lines: [[0; 8]; H], height: 0, version: 0 };

    /// Svuota le prime `height` righe, per un'immagine nuova.
    pub fn clear(&mut self, height: usize) {
        self.version = self.version.wrapping_add(1).max(1);
        self.height = height.min(H);
        for line in &mut self.lines[..self.height] {
            *line = [0; 8];
        }
    }

    /// Mette un fiore con l'angolo in (`x`, `y`), sopra quello che c'è: `x` da 0 a 63; i pixel
    /// oltre i 64 e le righe fuori dall'immagine si perdono.
    pub fn place(&mut self, shape: &Shape, x: usize, y: i32) {
        let x = u32::try_from(x).unwrap_or(0).min(u32::try_from(WIDTH).unwrap_or(64) - 1);
        for (row, (mask, planes)) in shape.masks.iter().zip(&shape.planes).enumerate() {
            let Ok(at) = usize::try_from(y + i32::try_from(row).unwrap_or(0)) else {
                continue;
            };
            let Some(line) = self.lines[..self.height].get_mut(at) else {
                continue;
            };
            let (mask_left, mask_right) = split(*mask, x);
            for (plane, bits) in planes.iter().enumerate() {
                let (left, right) = split(*bits, x);
                line[2 * plane] = (line[2 * plane] & !mask_left) | left;
                line[2 * plane + 1] = (line[2 * plane + 1] & !mask_right) | right;
            }
        }
    }
}

/// Una parola lunga allineata a sinistra, spostata di `x` bit in 64: le due metà.
const fn split(bits: u32, x: u32) -> (u32, u32) {
    if x == 0 {
        (bits, 0)
    } else if x < 32 {
        (bits >> x, bits << (32 - x))
    } else {
        (0, bits >> (x - 32))
    }
}

/// Dove sta lo schermo per il DMA degli sprite: la posizione orizzontale del pixel 0 e la riga
/// del fascio della riga 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin {
    /// `HSTART` del pixel 0, in pixel lowres.
    pub h: u16,
    /// `VSTART` della riga 0.
    pub v: u16,
}

impl Origin {
    /// Lo schermo PAL lowres di Intuition in cima: `DIWSTRT` a $2C81, quindi `HSTART` 128 e
    /// `VSTART` 44, misurato in Copperline.
    pub const PAL: Self = Self { h: 128, v: 44 };

    /// Le parole di controllo di uno sprite con l'angolo in (`x`, `y`) dello schermo, alto
    /// `lines`, unito al precedente se `attached`.
    #[must_use]
    pub fn control(self, (x, y): (i16, i16), lines: u16, attached: bool) -> (u16, u16) {
        let h = u32::from(self.h).wrapping_add_signed(i32::from(x));
        let start = u32::from(self.v).wrapping_add_signed(i32::from(y));
        let stop = start + u32::from(lines);
        let pos = (start & 0xFF) << 8 | (h >> 1) & 0xFF;
        let ctl = (stop & 0xFF) << 8
            | u32::from(attached) << 7
            | (start >> 8 & 1) << 2
            | (stop >> 8 & 1) << 1
            | (h & 1);
        (u16::try_from(pos).unwrap_or(0), u16::try_from(ctl).unwrap_or(0))
    }
}

/// Le parole di una riga di uno sprite largo 64: due piani da quattro parole.
const LINE_WORDS: usize = 8;

/// La catena di dati di un canale come la legge il DMA, in parole, in memoria nostra: la riga
/// finta, poi per ogni pezzo le parole di controllo e le righe, poi la fine. Si ricorda quali
/// parole sono cambiate dall'ultima volta che è stata copiata in Chip RAM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chain<const N: usize> {
    words: [u16; N],
    cursor: usize,
    changed: Option<(usize, usize)>,
    /// Che cosa c'è già nelle righe dei primi pezzi: se un pezzo è uguale, si riscrivono solo le
    /// sue parole di controllo. Sul 68020 riscrivere le righe a ogni fotogramma costava 10 ms.
    written: [Option<Written>; MEMO],
    segments: usize,
}

/// I pezzi di una catena che si ricordano.
const MEMO: usize = 4;

/// Le righe di un pezzo: dove stanno nella catena, e da quale immagine vengono.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Written {
    cursor: usize,
    version: u32,
    lines: (usize, usize),
    odd: bool,
}

impl<const N: usize> Chain<N> {
    /// Una catena vuota, come la memoria azzerata in Chip RAM.
    pub const EMPTY: Self =
        Self { words: [0; N], cursor: LINE_WORDS, changed: None, written: [None; MEMO], segments: 0 };

    /// Prepara una catena in memoria azzerata, senza costruirla sulla pila: è lunga.
    ///
    /// # Safety
    ///
    /// `chain` punta a memoria azzerata grande quanto una catena, nostra.
    pub unsafe fn init(chain: *mut Self) {
        // SAFETY: lo garantisce chi chiama; le parole a zero vanno già bene.
        unsafe {
            core::ptr::addr_of_mut!((*chain).cursor).write(LINE_WORDS);
            core::ptr::addr_of_mut!((*chain).changed).write(None);
            core::ptr::addr_of_mut!((*chain).written).write([None; MEMO]);
            core::ptr::addr_of_mut!((*chain).segments).write(0);
        }
    }

    /// Ricomincia dopo la riga finta.
    pub const fn begin(&mut self) {
        self.cursor = LINE_WORDS;
        self.segments = 0;
    }

    fn mark(&mut self, from: usize, to: usize) {
        self.changed = Some(self.changed.map_or((from, to), |(was, until)| (was.min(from), until.max(to))));
    }

    fn set(&mut self, value: u16) {
        let at = self.cursor;
        if let Some(word) = self.words.get_mut(at) {
            if *word != value {
                *word = value;
                self.mark(at, at + 1);
            }
            self.cursor += 1;
        }
    }

    /// Le parole di controllo, alla larghezza di 64 bit: ognuna seguita da tre parole vuote.
    fn control(&mut self, (pos, ctl): (u16, u16)) {
        for word in [pos, 0, 0, 0, ctl, 0, 0, 0] {
            self.set(word);
        }
    }

    /// Aggiunge un pezzo: le righe `lines` di `strip`, i piani 0 e 1 per lo sprite pari, 2 e 3 per
    /// quello dispari, unito al pari. Se non c'è posto per il pezzo e la fine, non lo aggiunge.
    pub fn segment<const H: usize>(
        &mut self,
        origin: Origin,
        corner: (i16, i16),
        strip: &Strip<H>,
        lines: core::ops::Range<usize>,
        odd: bool,
    ) {
        let height = lines.len();
        if self.cursor + LINE_WORDS * (height + 2) > N || height == 0 {
            return;
        }
        self.control(origin.control(corner, u16::try_from(height).unwrap_or(0), odd));
        let written =
            Written { cursor: self.cursor, version: strip.version, lines: (lines.start, lines.end), odd };
        let index = self.segments;
        self.segments += 1;
        let start = self.cursor;
        self.cursor += LINE_WORDS * height;
        if let Some(memo) = self.written.get_mut(index) {
            if *memo == Some(written) {
                return;
            }
            *memo = Some(written);
        }
        // Le righe cambiano: i pezzi dopo, se c'erano, possono essere sovrascritti.
        for memo in self.written.iter_mut().skip(index + 1) {
            *memo = None;
        }
        let planes = if odd { 4 } else { 0 };
        for (target, line) in
            self.words[start..self.cursor].as_chunks_mut::<LINE_WORDS>().0.iter_mut().zip(&strip.lines[lines])
        {
            for (pair, long) in target.as_chunks_mut::<2>().0.iter_mut().zip(&line[planes..planes + 4]) {
                let [a, b, c, d] = long.to_be_bytes();
                pair[0] = u16::from_be_bytes([a, b]);
                pair[1] = u16::from_be_bytes([c, d]);
            }
        }
        self.mark(start, self.cursor);
    }

    /// Chiude la catena: parole di controllo a zero, lo sprite non riparte più.
    pub fn end(&mut self) {
        self.control((0, 0));
    }

    /// Le parole cambiate dall'ultima copia, e le dimentica.
    pub fn take_changed(&mut self) -> Option<core::ops::Range<usize>> {
        self.changed.take().map(|(from, to)| from..to)
    }

    /// Tutte le parole.
    #[must_use]
    pub const fn words(&self) -> &[u16; N] {
        &self.words
    }
}

/// Un pezzo di sprite da mettere su un canale: l'angolo sullo schermo e le righe dell'immagine.
/// Le righe sopra [`FIELD`] e prima di [`FIRST_LINE`] si tagliano.
#[must_use]
pub fn visible(corner: (i16, i16), height: usize) -> Option<((i16, i16), core::ops::Range<usize>)> {
    let top = FIELD.y.max(FIRST_LINE);
    let skip = usize::try_from(top - corner.1).unwrap_or(0);
    let bottom = usize::try_from(FIELD.bottom() - corner.1).unwrap_or(0).min(height);
    (skip < bottom).then_some(((corner.0, corner.1.max(top)), skip..bottom))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(level: u8) -> [u8; 3] {
        [level, level, level]
    }

    #[test]
    fn a_pair_with_few_colours_keeps_them_all_in_order() {
        let mut usage = [0; 64];
        usage[30] = 10;
        usage[5] = 3;
        usage[0] = 99;
        let rgb: Vec<[u8; 3]> = (0..64).map(grey).collect();
        let bank = Bank::choose(&usage, rgb.as_slice());
        assert_eq!(bank.colours[..3], [5, 30, 0]);
        assert_eq!((bank.slot[5], bank.slot[30], bank.slot[0], bank.slot[7]), (1, 2, 0, 0));
    }

    #[test]
    fn with_more_than_fifteen_colours_the_rarest_melt_into_their_nearest() {
        let mut usage = [0; 64];
        for (index, count) in usage.iter_mut().enumerate().skip(1).take(18) {
            *count = 100 + u32::try_from(index).unwrap();
        }
        // Il 4 è raro e vicino al 3; il 10 è raro e vicino all'11.
        usage[4] = 1;
        usage[10] = 2;
        usage[17] = 3;
        let rgb: Vec<[u8; 3]> = (0..64).map(|index| grey(index * 4)).collect();
        let bank = Bank::choose(&usage, rgb.as_slice());
        assert_eq!(bank.colours.iter().filter(|colour| **colour != 0).count(), SLOTS);
        assert!(!bank.colours.contains(&4) && !bank.colours.contains(&10) && !bank.colours.contains(&17));
        assert!(bank.slot[4] == bank.slot[3] || bank.slot[4] == bank.slot[5]);
        assert!(bank.slot[10] == bank.slot[9] || bank.slot[10] == bank.slot[11]);
        assert!((1..=18).all(|index| (1..=15).contains(&bank.slot[index])), "ogni colore ha un posto");
    }

    #[test]
    fn a_melted_colour_follows_its_nearest_when_that_melts_too() {
        let mut usage = [0; 64];
        for count in usage.iter_mut().skip(1).take(17) {
            *count = 50;
        }
        usage[1] = 1;
        usage[2] = 2;
        // 1 si fonde nel 2, poi il 2 (ora 3 pixel) nel 3.
        let rgb: Vec<[u8; 3]> = (0..64).map(|index| grey(index * 4)).collect();
        let bank = Bank::choose(&usage, rgb.as_slice());
        assert_eq!(bank.slot[1], bank.slot[3]);
        assert_eq!(bank.slot[2], bank.slot[3]);
    }

    #[test]
    fn a_pinned_colour_moves_to_its_slot_and_the_images_follow() {
        let mut usage = [0; 64];
        for (index, count) in usage.iter_mut().enumerate().skip(1).take(12) {
            *count = u32::try_from(index).unwrap();
        }
        let rgb: Vec<[u8; 3]> = (0..64).map(|index| grey(index * 4)).collect();
        let mut bank = Bank::choose(&usage, rgb.as_slice());
        assert_eq!(bank.slot_of(5, &rgb), 5);
        bank.pin(5, 9, &rgb);
        assert_eq!((bank.slot[5], bank.colours[8]), (9, 5));
        assert_eq!((bank.slot[9], bank.colours[4]), (5, 9), "quello che c'era va al posto del 5");
        // Un colore che non c'è: il più vicino, il 12.
        assert_eq!(bank.slot_of(14, &rgb), bank.slot[12]);
        bank.pin(14, 10, &rgb);
        assert_eq!(bank.colours[9], 12);
        let before = bank;
        bank.pin(5, 9, &rgb);
        bank.pin(5, 16, &rgb);
        assert_eq!(bank, before, "già lì, o un posto che non c'è");
        let empty = Bank { colours: [0; SLOTS], slot: [0; 64] };
        assert_eq!(empty.slot_of(5, &rgb), 0);
        let mut still = empty;
        still.pin(5, 9, &rgb);
        assert_eq!(still, empty);
    }

    #[test]
    fn a_few_colours_are_enough_for_a_bloom() {
        let mut usage = [0; 64];
        for count in usage.iter_mut().skip(1).take(12) {
            *count = 5;
        }
        let rgb: Vec<[u8; 3]> = (0..64).map(|index| grey(index * 4)).collect();
        let bank = Bank::choose_few(&usage, rgb.as_slice(), 7);
        assert_eq!(bank.colours.iter().filter(|colour| **colour != 0).count(), 7);
        assert!((1..=12).all(|index| (1..=7).contains(&bank.slot[index])));
    }

    #[test]
    fn the_landing_outline_and_the_petals_are_single_sprites_of_three_colours() {
        let second = Shape::outline(2);
        assert_eq!(second.masks[1], crate::look::OUTLINE[1]);
        assert_eq!(second.planes[1], [0, crate::look::OUTLINE[1], 0, 0]);
        let both = Shape::outline(3);
        assert_eq!(both.planes[9][..2], [crate::look::OUTLINE[9]; 2]);
        let petal = Shape::art(&[".12", "3x."]);
        assert_eq!(petal.masks[..2], [0x6000_0000, 0x8000_0000]);
        assert_eq!(petal.planes[0][..2], [0x4000_0000, 0x2000_0000]);
        assert_eq!(petal.planes[1][..2], [0x8000_0000, 0x8000_0000]);
        assert_eq!(single_colours(5), 9, "lo sprite 5 legge i posti 9–11 del banco dei dispari");
        assert_eq!((single_colours(4), single_colours(6)), (9, 13));
    }

    #[test]
    fn a_shape_puts_each_pixel_in_the_planes_of_its_slot() {
        let mut indexed = Indexed::EMPTY;
        indexed.pixels[0][0] = 30;
        indexed.pixels[0][19] = 5;
        indexed.pixels[1][2] = 7;
        let mut bank = Bank { colours: [0; SLOTS], slot: [0; 64] };
        bank.slot[30] = 0b1010;
        bank.slot[5] = 0b0001;
        let shape = Shape::of(&indexed, &bank);
        assert_eq!(shape.masks[0], 0x8000_1000);
        assert_eq!(shape.planes[0], [0x0000_1000, 0x8000_0000, 0, 0x8000_0000]);
        assert_eq!(shape.masks[1], 0, "il 7 non è nel banco: trasparente");
        let mut usage = [0; 64];
        indexed.count(&mut usage);
        assert_eq!((usage[30], usage[5], usage[7], usage[0]), (1, 1, 1, 397), "anche il trasparente");
    }

    #[test]
    fn a_shape_lands_anywhere_in_the_sixty_four_pixels() {
        let mut indexed = Indexed::EMPTY;
        indexed.pixels[0] = [9; SIDE];
        let mut bank = Bank { colours: [0; SLOTS], slot: [0; 64] };
        bank.slot[9] = 0b0101;
        let shape = Shape::of(&indexed, &bank);
        let mut strip = Strip::<4>::EMPTY;
        strip.clear(3);
        strip.place(&shape, 0, 0);
        assert_eq!(strip.lines[0][0..2], [0xFFFF_F000, 0]);
        strip.clear(3);
        strip.place(&shape, 20, 1);
        assert_eq!(strip.lines[1][0..2], [0x0000_0FFF, 0xFF00_0000]);
        assert_eq!(strip.lines[1][4..6], [0x0000_0FFF, 0xFF00_0000], "il piano 2");
        assert_eq!(strip.lines[1][2..4], [0, 0], "il piano 1 è vuoto");
        strip.clear(3);
        strip.place(&shape, 44, -1);
        assert_eq!(strip.lines[0], [0; 8], "la riga sopra si perde");
        strip.place(&shape, 44, 2);
        assert_eq!(strip.lines[2][0..2], [0, 0x000F_FFFF]);
        strip.place(&shape, 44, 3);
        assert_eq!(strip.height, 3, "la riga sotto si perde");
    }

    #[test]
    fn a_shape_on_top_covers_only_its_mask() {
        let mut full = Indexed::EMPTY;
        full.pixels[0] = [9; SIDE];
        let mut dot = Indexed::EMPTY;
        dot.pixels[0][1] = 3;
        let mut bank = Bank { colours: [0; SLOTS], slot: [0; 64] };
        bank.slot[9] = 0b0001;
        bank.slot[3] = 0b0010;
        let mut strip = Strip::<1>::EMPTY;
        strip.clear(1);
        strip.place(&Shape::of(&full, &bank), 0, 0);
        strip.place(&Shape::of(&dot, &bank), 0, 0);
        assert_eq!(strip.lines[0][0], 0xBFFF_F000);
        assert_eq!(strip.lines[0][2], 0x4000_0000);
    }

    #[test]
    fn the_control_words_place_a_sprite_on_the_screen() {
        // Il pixel 64 sulla riga 30: HSTART 192, VSTART 74, VSTOP 114.
        assert_eq!(Origin::PAL.control((64, 30), 40, false), (0x4A60, 0x7200));
        assert_eq!(Origin::PAL.control((65, 30), 40, true), (0x4A60, 0x7281));
        // Oltre la riga 255 del fascio servono i bit alti.
        assert_eq!(Origin::PAL.control((0, 240), 20, false), (0x1C40, 0x3006));
    }

    #[test]
    fn a_chain_has_the_dummy_line_then_segments_then_the_end() {
        let mut strip = Strip::<2>::EMPTY;
        strip.clear(2);
        strip.lines[0] = [0x1111_2222, 0x3333_4444, 5, 6, 0x7777_8888, 9, 10, 11];
        let mut chain = Chain::<64>::EMPTY;
        chain.begin();
        chain.segment(Origin::PAL, (64, 30), &strip, 0..2, false);
        chain.end();
        let words = chain.words();
        assert_eq!(words[..8], [0; 8], "la riga finta");
        assert_eq!(words[8..16], [0x4A60, 0, 0, 0, 0x4C00, 0, 0, 0]);
        assert_eq!(words[16..24], [0x1111, 0x2222, 0x3333, 0x4444, 0, 5, 0, 6]);
        assert_eq!(words[32..40], [0; 8], "la fine");
        assert_eq!(chain.take_changed(), Some(8..32), "il controllo e le righe; la fine era già a zero");
        assert_eq!(chain.take_changed(), None);
        let mut odd = Chain::<64>::EMPTY;
        odd.begin();
        odd.segment(Origin::PAL, (64, 30), &strip, 0..1, true);
        assert_eq!(odd.words()[12], 0x4B80, "unito");
        assert_eq!(odd.words()[16..20], [0x7777, 0x8888, 0, 9]);
    }

    #[test]
    fn a_chain_rewrites_the_lines_of_a_piece_only_when_its_image_changes() {
        let mut strip = Strip::<4>::EMPTY;
        strip.clear(4);
        strip.lines[0][0] = 0xAAAA_0000;
        let mut chain = Chain::<128>::EMPTY;
        let build = |chain: &mut Chain<128>, strip: &Strip<4>, lines: core::ops::Range<usize>| {
            chain.begin();
            chain.segment(Origin::PAL, (0, 30), strip, lines, false);
            chain.segment(Origin::PAL, (0, 60), strip, 0..1, false);
            chain.end();
            chain.take_changed()
        };
        let _ = build(&mut chain, &strip, 0..2);
        assert_eq!(build(&mut chain, &strip, 0..2), None, "niente di nuovo");
        // La stessa immagine con un pezzo più corto: il secondo pezzo scivola e si riscrive.
        assert_eq!(build(&mut chain, &strip, 0..1), Some(12..41), "fino alla fine, che si è spostata");
        assert_eq!(chain.words()[32], 0xAAAA, "il secondo pezzo, riscritto al suo nuovo posto");
        // Un'immagine nuova con le stesse righe: si riscrivono le righe.
        strip.clear(4);
        strip.lines[0][0] = 0x5555_0000;
        assert_eq!(build(&mut chain, &strip, 0..1), Some(16..40));
        assert_eq!(chain.words()[16], 0x5555);
    }

    #[test]
    fn a_chain_copies_only_what_changed_and_never_overflows() {
        let mut strip = Strip::<2>::EMPTY;
        strip.clear(2);
        let mut chain = Chain::<40>::EMPTY;
        chain.begin();
        chain.segment(Origin::PAL, (64, 30), &strip, 0..2, false);
        chain.end();
        let _ = chain.take_changed();
        chain.begin();
        chain.segment(Origin::PAL, (64, 31), &strip, 0..2, false);
        chain.end();
        assert_eq!(chain.take_changed(), Some(8..13), "solo le parole di controllo");
        chain.begin();
        chain.segment(Origin::PAL, (64, 31), &strip, 0..2, false);
        chain.segment(Origin::PAL, (64, 40), &strip, 0..2, false);
        chain.end();
        assert_eq!(chain.words()[32..40], [0; 8], "il secondo pezzo non ci sta");
        chain.begin();
        chain.segment(Origin::PAL, (64, 31), &strip, 0..0, false);
        assert_eq!(chain.cursor, 8, "niente righe, niente pezzo");
    }

    #[test]
    fn only_the_field_shows_sprites() {
        assert_eq!(visible((64, 30), 40), Some(((64, 30), 0..40)));
        assert_eq!(visible((64, FIELD.y - 12), 40), Some(((64, FIELD.y), 12..40)));
        assert_eq!(visible((64, FIELD.y - 40), 40), None);
        assert_eq!(visible((64, FIELD.bottom() - 10), 40), Some(((64, FIELD.bottom() - 10), 0..10)));
        const { assert!(FIELD.y >= FIRST_LINE) };
    }

    #[test]
    fn the_table_of_distances_chooses_the_same_colours_as_the_colours_themselves() {
        let rgb: [[u8; 3]; 64] = core::array::from_fn(|index| {
            let index = u8::try_from(index).unwrap();
            [index.wrapping_mul(37), index.wrapping_mul(91), index.wrapping_mul(13)]
        });
        let usage: [u32; 64] = core::array::from_fn(|index| u32::try_from(index * 7 % 11).unwrap());
        let table = Distances::of(&rgb);
        let mut filled = Distances([[0; 64]; 64]);
        filled.fill(&rgb);
        assert_eq!(filled, table);
        assert_eq!(Bank::choose(&usage, &table), Bank::choose(&usage, rgb.as_slice()));
        assert_eq!(Bank::choose_few(&usage, &table, 7), Bank::choose_few(&usage, &rgb, 7));
    }
}
