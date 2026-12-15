//! Gli sprite dell'hardware per ciò che si muove, sullo schermo hires interlacciato: la coppia
//! che cade sugli sprite 2+3 e 4+5 uniti, larga 128 pixel; i quadrati di dove atterrerà sugli
//! sprite 7 e 1, uno ciascuno; i petali di uno sboccio sullo sprite 6. I fiori fermi restano nel
//! campo composto ([`crate::field`]). Qui c'è la parte che non tocca il sistema e si prova sul
//! Mac: i colori, le immagini e le catene di dati che il DMA degli sprite legge riga per riga.
//!
//! **I colori.** `BPLCON4` dà agli sprite dispari, e ai pari uniti a un dispari, il banco
//! 240–255 ([`BANK`]), e ai pari il banco 224–239 ([`SPARE`]). Due sprite uniti hanno 15 colori
//! più il trasparente; uno sprite solo ne ha 3, i posti 4 × (n / 2) + 1–3 del suo banco. A ogni
//! coppia nuova [`Bank::choose`] sceglie i colori tra quelli fissi dei suoi due fiori: 13, nei
//! posti 3–15, perché i quadrati di atterraggio sugli sprite 7 e 1 leggono i posti 13–14 e 1–2
//! del banco della coppia, e lì vanno i toni chiari dei due fiori ([`Bank::for_pair`]).
//!
//! **Hires e interlacciato.** Con `SPRES` a hires in `BPLCON3` un pixel di sprite è un pixel
//! dello schermo, e la posizione orizzontale ha il mezzo pixel lowres in `SH1`. In verticale gli
//! sprite contano le righe del semiquadro: un semiquadro mostra le righe pari dello schermo,
//! l'altro le dispari. Così le catene hanno righe diverse in ogni semiquadro, e il gioco le
//! riscrive nella Chip RAM a ogni semiquadro, prima che il fascio arrivi agli sprite
//! ([`Chain::segment`]).
//!
//! **Le catene.** Il DMA di uno sprite legge le parole di controllo, posizione e altezza, poi le
//! righe dell'immagine, poi di nuovo le parole di controllo: lo stesso sprite si riusa più in
//! basso, dopo almeno una riga vuota del semiquadro. Il copper, con una `UCopList`, punta ogni
//! canale a una riga finta in cima allo schermo ([`DUMMY_LINE`]); dopo quella, tutta la catena sta
//! nella nostra memoria.

use crate::field::SIDE;
use crate::formats::CLEAR;
use crate::look::FIELD;
use crate::planar;

/// Il primo colore del banco degli sprite dispari e uniti.
pub const BANK: usize = 240;
/// Il primo colore del banco degli sprite pari.
pub const SPARE: usize = 224;
/// I tre colori di uno sprite solo, nel suo banco: dal posto 4 × (n / 2) + 1.
#[must_use]
pub const fn single_colours(channel: usize) -> usize {
    4 * (channel / 2) + 1
}
/// I colori di due sprite uniti, oltre al trasparente.
pub const SLOTS: usize = 15;
/// I colori della coppia: due posti vanno ai quadrati sullo sprite 1.
pub const PAIR_SLOTS: usize = SLOTS - 2;
/// La larghezza di uno sprite, in pixel: 64, con `FMODE` che il sistema mette per il puntatore.
pub const WIDTH: i16 = 64;
/// La riga del semiquadro, dalla prima dello schermo, della riga finta che il copper dà a ogni
/// canale.
pub const DUMMY_LINE: i16 = 2;
/// La prima riga dello schermo in cui può cominciare uno sprite: due righe del semiquadro dopo la
/// riga finta, quella in cui il DMA legge le parole di controllo.
pub const FIRST_ROW: i16 = 2 * (DUMMY_LINE + 2);

/// I colori di un fiore della tavola, pixel per pixel, spostati di uno: 0 è il trasparente, `c +
/// 1` il colore fisso `c`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Indexed {
    /// I colori, riga per riga.
    pub pixels: [[u8; SIDE]; SIDE],
}

impl Indexed {
    /// Un fiore vuoto.
    pub const EMPTY: Self = Self { pixels: [[0; SIDE]; SIDE] };

    /// I colori della cella di una tavola chunky, dall'angolo, con il passo `stride`.
    #[must_use]
    pub fn of(pixels: &[u8], stride: usize) -> Self {
        let mut indexed = Self::EMPTY;
        for (y, row) in indexed.pixels.iter_mut().enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                let colour = pixels.get(y * stride + x).copied().unwrap_or(CLEAR);
                *pixel = if colour == CLEAR { 0 } else { (colour & 63).saturating_add(1).min(63) };
            }
        }
        indexed
    }

    /// Quanti pixel usano ogni colore, sommati a `usage`; anche lo zero, il trasparente, che
    /// [`Bank::choose`] non guarda.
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

impl Bank {
    /// I colori della coppia che usa `usage` pixel, nei posti 3–15, con i toni chiari `lights`
    /// dei due fiori nei posti 13 e 14, e nei posti 1 e 2 una loro copia per il secondo
    /// quadrato. I colori sono spostati di uno, come in [`Indexed`].
    #[must_use]
    pub fn for_pair<N: Near + ?Sized>(
        usage: &[u32; 64],
        rgb: &N,
        lights: [u8; 2],
        table: &[[u8; 3]],
    ) -> Self {
        let chosen = Self::choose_few(usage, rgb, PAIR_SLOTS);
        let same = lights[0] == lights[1];
        let mut bank = Self { colours: [0; SLOTS], slot: [0; 64] };
        bank.colours[2..].copy_from_slice(&chosen.colours[..PAIR_SLOTS]);
        for (slot, &chosen) in bank.slot.iter_mut().zip(&chosen.slot) {
            *slot = if chosen == 0 { 0 } else { chosen + 2 };
        }
        bank.pin(lights[0], 13, table);
        if !same && bank.slot_of(lights[1], table) != 13 {
            bank.pin(lights[1], 14, table);
        }
        let (first, second) = (bank.colours[12], bank.colours[13]);
        bank.colours[0] = first;
        bank.colours[1] = if same || second == 0 { first } else { second };
        bank
    }

    /// Il colore, da 1 a 3, di un quadrato sullo sprite da solo che legge i posti `first`–`first + 2`
    /// per il fiore di tono chiaro `light`: il posto con quel colore, se no il primo.
    #[must_use]
    pub fn outline_colour(&self, first: usize, light: u8) -> u8 {
        (0..3_u8)
            .find(|&at| self.colours.get(first - 1 + usize::from(at)) == Some(&light) && light != 0)
            .map_or(1, |at| at + 1)
    }
}

/// Un'immagine chunky per gli sprite, larga `W` pixel e alta `H` righe: in ogni pixel il posto nel
/// banco, 0 trasparente.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C, align(4))]
pub struct Chunky<const W: usize, const H: usize> {
    /// Le righe.
    pub lines: [[u8; W]; H],
    /// Le righe usate.
    pub height: usize,
}

impl<const W: usize, const H: usize> Chunky<W, H> {
    /// Un'immagine vuota, alta zero.
    pub const EMPTY: Self = Self { lines: [[0; W]; H], height: 0 };

    /// Svuota le prime `height` righe, per un'immagine nuova.
    pub fn clear(&mut self, height: usize) {
        self.height = height.min(H);
        for line in &mut self.lines[..self.height] {
            *line = [0; W];
        }
    }

    /// Mette un fiore con l'angolo in (`x`, `y`), nei posti di `bank`, sopra quello che c'è; i
    /// pixel fuori si perdono.
    pub fn place(&mut self, indexed: &Indexed, bank: &Bank, x: i32, y: i32) {
        for (row, pixels) in indexed.pixels.iter().enumerate() {
            let Some(line) = usize::try_from(y + i32::try_from(row).unwrap_or(0))
                .ok()
                .and_then(|at| self.lines[..self.height].get_mut(at))
            else {
                continue;
            };
            for (column, &pixel) in pixels.iter().enumerate() {
                let slot = bank.slot[usize::from(pixel & 63)];
                let at = usize::try_from(x + i32::try_from(column).unwrap_or(0)).ok();
                if let (true, Some(target)) = (slot != 0, at.and_then(|at| line.get_mut(at))) {
                    *target = slot;
                }
            }
        }
    }

    /// Mette un disegno piccolo, riga per riga, con ogni pixel grande `scale` × `scale`: `.`
    /// trasparente, `1`–`3` i colori di uno sprite solo.
    pub fn art(&mut self, rows: &[&str], x: usize, y: usize, scale: usize) {
        for (row, text) in rows.iter().enumerate() {
            for (column, pixel) in text.bytes().enumerate() {
                let value = pixel.wrapping_sub(b'0');
                if !(1..=3).contains(&value) {
                    continue;
                }
                for dy in 0..scale {
                    let Some(line) = self.lines[..self.height].get_mut(y + row * scale + dy) else {
                        continue;
                    };
                    for dx in 0..scale {
                        if let Some(target) = line.get_mut(x + column * scale + dx) {
                            *target = value;
                        }
                    }
                }
            }
        }
    }

    /// Il quadrato di dove atterrerà un fiore ([`crate::look::outline`]) con l'angolo in (`x`,
    /// `y`), nel colore `value` di uno sprite solo.
    pub fn outline(&mut self, x: usize, y: usize, value: u8) {
        for row in 0..SIDE {
            let Some(line) = self.lines[..self.height].get_mut(y + row) else {
                continue;
            };
            for column in (0..SIDE).filter(|&column| crate::look::outline(column, row)) {
                if let Some(target) = line.get_mut(x + column) {
                    *target = value;
                }
            }
        }
    }
}

/// I bit del quadrato di atterraggio, riga per riga, nelle prime tre parole.
const OUTLINE: [[u16; 3]; SIDE] = {
    let mut rows = [[0; 3]; SIDE];
    let mut y = 0;
    while y < SIDE {
        let mut x = 0;
        while x < SIDE {
            if crate::look::outline(x, y) {
                rows[y][x / 16] |= 0x8000 >> (x % 16);
            }
            x += 1;
        }
        y += 1;
    }
    rows
};

/// I piani di un'immagine per gli sprite: per ogni riga i quattro piani, `WORDS` parole ciascuno.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strip<const WORDS: usize, const H: usize> {
    /// Le righe: per piano, le parole da sinistra.
    pub lines: [[[u16; WORDS]; 4]; H],
    /// Le righe usate.
    pub height: usize,
}

impl<const WORDS: usize, const H: usize> Strip<WORDS, H> {
    /// Un'immagine vuota, alta zero.
    pub const EMPTY: Self = Self { lines: [[[0; WORDS]; 4]; H], height: 0 };

    /// Il fiore `indexed` nei posti di `bank`, con l'angolo in alto a sinistra: come
    /// [`Chunky::place`] in un'immagine vuota e poi [`Self::convert`], ma senza il chunky, e solo
    /// le parole che il fiore copre. Sul 68030 costava circa 5 ms a fiore, e la coppia ne rifà due
    /// a ogni fotogramma della nascita o della rotazione.
    pub fn flower(&mut self, indexed: &Indexed, bank: &Bank) {
        const WIDE: usize = SIDE.div_ceil(16) * 16;
        self.height = SIDE.min(H);
        for (line, pixels) in self.lines.iter_mut().zip(&indexed.pixels) {
            let mut slots = [0_u8; WIDE];
            for (slot, &pixel) in slots.iter_mut().zip(pixels) {
                *slot = bank.slot[usize::from(pixel & 63)];
            }
            for words in line.iter_mut() {
                for word in words.iter_mut().skip(WIDE / 16) {
                    *word = 0;
                }
            }
            line_planes(line, &slots);
        }
    }

    /// Il quadrato di dove atterrerà un fiore ([`crate::look::outline`]), con l'angolo in alto a
    /// sinistra, nel colore `value` di uno sprite solo: i bit del quadrato sono fissi, e il colore
    /// sceglie in quali piani vanno.
    pub fn outline(&mut self, value: u8) {
        self.height = SIDE.min(H);
        for (line, bits) in self.lines.iter_mut().zip(&OUTLINE) {
            for (plane, words) in line.iter_mut().enumerate() {
                let on = value >> plane & 1 == 1;
                for (word, target) in words.iter_mut().enumerate() {
                    *target = if on { bits.get(word).copied().unwrap_or(0) } else { 0 };
                }
            }
        }
    }

    /// I piani dell'immagine chunky `chunky`, larga `16 × WORDS`.
    pub fn convert<const W: usize>(&mut self, chunky: &Chunky<W, H>) {
        self.height = chunky.height;
        for (line, pixels) in self.lines.iter_mut().zip(&chunky.lines).take(chunky.height) {
            line_planes(line, pixels);
        }
    }
}

/// I 4 piani di una riga di sprite dai pixel `pixels`, al più `WORDS` parole. Sull'Amiga con il
/// c2p di riga in assembler, una chiamata per riga: i piani 4 e 5, che gli sprite non hanno,
/// vanno in una parola di scarto. Una chiamata per gruppo di 16 pixel costava il doppio.
fn line_planes<const WORDS: usize>(line: &mut [[u16; WORDS]; 4], pixels: &[u8]) {
    let pixels = &pixels[..pixels.len().min(WORDS * 16) / 16 * 16];
    #[cfg(target_arch = "m68k")]
    {
        let mut spare = [0_u16; WORDS];
        let [a, b, c, d] = line;
        let planes = [
            a.as_mut_ptr(),
            b.as_mut_ptr(),
            c.as_mut_ptr(),
            d.as_mut_ptr(),
            spare.as_mut_ptr(),
            spare.as_mut_ptr(),
        ];
        // SAFETY: ogni piano ha WORDS parole, e i gruppi sono al più WORDS.
        unsafe { planar::row6(pixels, &planes) };
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        let [a, b, c, d] = line;
        planar::row(pixels, &mut [a.as_mut_slice(), b.as_mut_slice(), c.as_mut_slice(), d.as_mut_slice()]);
    }
}

/// Il bit di `SPRxCTL` della posizione orizzontale a 35 ns, solo AGA.
const SH0: u16 = 0x0008;

/// Dove sta lo schermo per il DMA degli sprite: la posizione orizzontale del pixel 0 e la riga
/// del semiquadro della riga 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin {
    /// `HSTART` del pixel 0, in pixel lowres.
    pub h: u16,
    /// `VSTART` della riga 0, in righe del semiquadro.
    pub v: u16,
}

impl Origin {
    /// Lo schermo PAL di Intuition in cima: `DIWSTRT` a $2C81, quindi `HSTART` 128 e `VSTART` 44.
    pub const PAL: Self = Self { h: 128, v: 44 };

    /// Le parole di controllo di uno sprite con l'angolo al pixel hires `x` e alla riga `line` del
    /// semiquadro dalla cima dello schermo, alto `lines` righe del semiquadro, unito al precedente
    /// se `attached`.
    #[must_use]
    pub fn control(self, x: i16, line: i16, lines: u16, attached: bool) -> (u16, u16) {
        let hires = (u32::from(self.h) * 2).wrapping_add_signed(i32::from(x));
        let h = hires >> 1;
        let start = u32::from(self.v).wrapping_add_signed(i32::from(line));
        let stop = start + u32::from(lines);
        let pos = (start & 0xFF) << 8 | (h >> 1) & 0xFF;
        let ctl = (stop & 0xFF) << 8
            | u32::from(attached) << 7
            | (start >> 8 & 1) << 2
            | (stop >> 8 & 1) << 1
            | (hires & 1) << 4
            | (h & 1);
        (u16::try_from(pos).unwrap_or(0), u16::try_from(ctl).unwrap_or(0))
    }
}

/// Dove va un pezzo in un semiquadro: quale delle due righe su due, le parole di controllo, la
/// prima riga di semiquadro e quante, e la prima riga della striscia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    /// 0 se il semiquadro prende le righe `lines.start`, `+ 2`…, 1 se parte da `lines.start + 1`:
    /// anche la variante della catena in Chip RAM.
    pub variant: u8,
    /// `SPRxPOS` e `SPRxCTL`.
    pub control: (u16, u16),
    /// La prima riga di semiquadro.
    pub line: i16,
    /// Le righe del semiquadro.
    pub count: usize,
    /// La prima riga della striscia.
    pub from: usize,
}

impl Placement {
    /// Lo stesso pezzo, mezzo pixel hires più a destra se `half`: il bit dei 35 ns di `SPRxCTL`.
    #[must_use]
    pub const fn shifted(mut self, half: bool) -> Self {
        if half {
            self.control.1 |= SH0;
        }
        self
    }

    /// Il pezzo con le righe `lines` della striscia e la prima allo schermo in `(x, top)`, nel
    /// semiquadro `parity`; nulla se il semiquadro non ne ha righe.
    #[must_use]
    pub fn of(
        origin: Origin,
        (x, top): (i16, i16),
        lines: core::ops::Range<usize>,
        parity: u8,
        odd: bool,
    ) -> Option<Self> {
        let parity = i16::from(parity & 1);
        // La prima riga dello schermo del semiquadro, e quante.
        let skip = (parity - top).rem_euclid(2);
        let first = top + skip;
        let available = i16::try_from(lines.len()).unwrap_or(0) - skip;
        let count = (available + 1) / 2;
        if count <= 0 {
            return None;
        }
        let line = first.div_euclid(2);
        Some(Self {
            variant: u8::try_from(skip).unwrap_or(0),
            control: origin.control(x, line, u16::try_from(count).unwrap_or(0), odd),
            line,
            count: usize::try_from(count).unwrap_or(0),
            from: lines.start + usize::try_from(skip).unwrap_or(0),
        })
    }
}

/// Che cosa contiene una variante di una catena in Chip RAM, a parte le parole di controllo:
/// l'immagine, con un numero che cambia a ogni immagine nuova, e le sue righe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Content {
    /// Il numero dell'immagine.
    pub image: u32,
    /// Le righe della striscia, `lines` di [`Placement::of`].
    pub lines: (u16, u16),
}

/// Dove punta un canale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Una catena vuota, che finisce subito.
    Empty,
    /// Una delle due varianti della sua catena.
    Variant(u8),
}

/// Che cosa scrivere in Chip RAM per un canale, dopo il vertical blank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Write {
    /// Niente: la Chip RAM è già giusta.
    Keep,
    /// Il canale punta alla catena vuota.
    Empty,
    /// Solo le parole di controllo della variante, che ha già le righe giuste.
    Control {
        /// La variante.
        variant: u8,
        /// `SPRxPOS` e `SPRxCTL`.
        control: (u16, u16),
    },
    /// La catena intera, preparata in memoria nostra, nella variante.
    Full {
        /// La variante.
        variant: u8,
        /// Che cosa contiene: nulla se è fatta di più pezzi, che non si riusano.
        content: Option<Content>,
        /// `SPRxPOS` e `SPRxCTL` del primo pezzo.
        control: (u16, u16),
    },
}

impl Write {
    /// Dove punta il canale dopo la scrittura; nulla se non cambia.
    #[must_use]
    pub const fn target(&self) -> Option<Target> {
        match *self {
            Self::Keep => None,
            Self::Empty => Some(Target::Empty),
            Self::Control { variant, .. } | Self::Full { variant, .. } => Some(Target::Variant(variant)),
        }
    }
}

/// Che cosa c'è in Chip RAM per un canale con un pezzo solo: le due varianti della catena, una
/// per ciascuna delle due righe su due, e dove punta. Quando il pezzo si sposta senza cambiare
/// immagine né righe, basta riscriverne le parole di controllo: quattro byte invece della catena.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    contents: [Option<Content>; 2],
    controls: [(u16, u16); 2],
    target: Target,
}

impl Shown {
    /// All'inizio: varianti vuote e il canale sulla prima, azzerata come la catena vuota.
    pub const NEW: Self = Self { contents: [None; 2], controls: [(0, 0); 2], target: Target::Variant(0) };

    /// Che cosa scrivere per mostrare `content` in `placement`, o niente con `None`.
    #[must_use]
    pub fn plan(&self, placement: Option<&Placement>, content: Content) -> Write {
        let Some(placement) = placement else {
            return if self.target == Target::Empty { Write::Keep } else { Write::Empty };
        };
        let variant = placement.variant;
        let index = usize::from(variant & 1);
        if self.contents[index] != Some(content) {
            return Write::Full { variant, content: Some(content), control: placement.control };
        }
        if self.controls[index] == placement.control && self.target == Target::Variant(variant) {
            Write::Keep
        } else {
            Write::Control { variant, control: placement.control }
        }
    }

    /// Ricorda la scrittura appena fatta.
    pub fn apply(&mut self, write: &Write) {
        match *write {
            Write::Keep => {}
            Write::Empty => self.target = Target::Empty,
            Write::Control { variant, control } => {
                self.controls[usize::from(variant & 1)] = control;
                self.target = Target::Variant(variant);
            }
            Write::Full { variant, content, control } => {
                let index = usize::from(variant & 1);
                self.contents[index] = content;
                self.controls[index] = control;
                self.target = Target::Variant(variant);
            }
        }
    }
}

/// Le parole di una riga di uno sprite largo 64: due piani da quattro parole.
const LINE_WORDS: usize = 8;

/// La catena di dati di un canale per un semiquadro, come la legge il DMA, in parole: la riga
/// finta, poi per ogni pezzo le parole di controllo e le righe, poi la fine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chain<const N: usize> {
    words: [u16; N],
    cursor: usize,
    /// La riga del semiquadro sotto l'ultimo pezzo: il prossimo comincia almeno una riga dopo.
    below: i16,
}

impl<const N: usize> Chain<N> {
    /// Una catena vuota.
    pub const EMPTY: Self = Self { words: [0; N], cursor: LINE_WORDS, below: i16::MIN };

    /// Prepara una catena in memoria azzerata, senza costruirla sulla pila.
    ///
    /// # Safety
    ///
    /// `chain` punta a memoria azzerata grande quanto una catena, nostra.
    pub unsafe fn init(chain: *mut Self) {
        // SAFETY: lo garantisce chi chiama; le parole a zero vanno già bene.
        unsafe {
            core::ptr::addr_of_mut!((*chain).cursor).write(LINE_WORDS);
            core::ptr::addr_of_mut!((*chain).below).write(i16::MIN);
        }
    }

    /// Ricomincia dopo la riga finta.
    pub const fn begin(&mut self) {
        self.cursor = LINE_WORDS;
        self.below = i16::MIN;
    }

    fn push(&mut self, value: u16) {
        if let Some(word) = self.words.get_mut(self.cursor) {
            *word = value;
            self.cursor += 1;
        }
    }

    /// Le parole di controllo, alla larghezza di 64 bit: ognuna seguita da tre parole vuote.
    fn control(&mut self, (pos, ctl): (u16, u16)) {
        for word in [pos, 0, 0, 0, ctl, 0, 0, 0] {
            self.push(word);
        }
    }

    /// Aggiunge un pezzo di `strip`, le righe `lines` con la prima allo schermo in `corner`: solo
    /// quelle del semiquadro `parity`. `half` sceglie la metà larga 64 di una striscia da 128, `odd`
    /// i piani 2 e 3 di uno sprite unito.
    #[allow(clippy::too_many_arguments, reason = "le coordinate di un pezzo")]
    pub fn segment<const WORDS: usize, const H: usize>(
        &mut self,
        origin: Origin,
        corner: (i16, i16),
        strip: &Strip<WORDS, H>,
        lines: core::ops::Range<usize>,
        parity: u8,
        half: usize,
        odd: bool,
    ) {
        if let Some(placement) = Placement::of(origin, corner, lines, parity, odd) {
            self.put(&placement, strip, half, odd);
        }
    }

    /// Aggiunge il pezzo `placement` di `strip`: le parole di controllo, poi le sue righe. Niente
    /// se tocca il pezzo di sopra o se non c'è posto per lui e per la fine.
    pub fn put<const WORDS: usize, const H: usize>(
        &mut self,
        placement: &Placement,
        strip: &Strip<WORDS, H>,
        half: usize,
        odd: bool,
    ) {
        let count = i16::try_from(placement.count).unwrap_or(i16::MAX);
        if placement.line <= self.below || self.cursor + LINE_WORDS * (placement.count + 2) > N {
            return;
        }
        self.control(placement.control);
        self.below = placement.line + count;
        let planes = if odd { 2 } else { 0 };
        for row in strip.lines[..strip.height].iter().skip(placement.from).step_by(2).take(placement.count) {
            for plane in [planes, planes + 1] {
                for word in 0..4 {
                    self.push(row[plane].get(4 * half + word).copied().unwrap_or(0));
                }
            }
        }
    }

    pub fn end(&mut self) {
        self.control((0, 0));
    }

    /// Le parole scritte, dalla riga finta alla fine.
    #[must_use]
    pub fn words(&self) -> &[u16] {
        &self.words[..self.cursor.min(N)]
    }
}

/// La parte di uno sprite alto `height` con l'angolo in `corner` che si vede: nel campo, e dopo
/// la riga finta. L'angolo della parte, e le sue righe.
#[must_use]
pub fn visible(corner: (i16, i16), height: usize) -> Option<((i16, i16), core::ops::Range<usize>)> {
    let top = FIELD.y.max(FIRST_ROW);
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

    #[test]
    fn a_pair_keeps_two_slots_for_the_second_landing_square() {
        let mut usage = [0; 64];
        for (index, count) in usage.iter_mut().enumerate().skip(1).take(20) {
            *count = 100 + u32::try_from(index).unwrap();
        }
        let rgb: Vec<[u8; 3]> = (0..64).map(|index| grey(index * 4)).collect();
        let bank = Bank::for_pair(&usage, rgb.as_slice(), [20, 5], &rgb);
        assert_eq!((bank.colours[12], bank.colours[13]), (20, 5), "i posti 13 e 14");
        assert_eq!((bank.colours[0], bank.colours[1]), (20, 5), "e la copia nei posti 1 e 2");
        assert!(bank.slot.iter().all(|slot| *slot == 0 || *slot >= 3), "la coppia dal posto 3");
        assert_eq!((bank.outline_colour(13, 20), bank.outline_colour(13, 5)), (1, 2));
        assert_eq!((bank.outline_colour(1, 5), bank.outline_colour(1, 33)), (2, 1));
        let same = Bank::for_pair(&usage, rgb.as_slice(), [20, 20], &rgb);
        assert_eq!((same.colours[0], same.colours[1]), (20, 20));
    }

    #[test]
    fn a_blossom_becomes_bank_slots_then_planes() {
        let mut sheet = vec![CLEAR; SIDE * SIDE];
        sheet[0] = 4;
        sheet[1] = 7;
        let indexed = Indexed::of(&sheet, SIDE);
        assert_eq!(indexed.pixels[0][..3], [5, 8, 0]);
        let mut bank = Bank { colours: [0; SLOTS], slot: [0; 64] };
        bank.slot[5] = 0b0101;
        bank.slot[8] = 0b1010;
        let mut chunky = Chunky::<128, 2>::EMPTY;
        chunky.clear(2);
        chunky.place(&indexed, &bank, 63, 1);
        assert_eq!(chunky.lines[1][63..66], [5, 10, 0]);
        let mut strip = Strip::<8, 2>::EMPTY;
        strip.convert(&chunky);
        assert_eq!(strip.lines[1][0][3], 1, "il pixel 63, piano 0");
        assert_eq!(strip.lines[1][1][4], 0x8000, "il pixel 64, piano 1");
        assert_eq!(strip.lines[1][2][3], 1);
        assert_eq!(strip.lines[1][3][4], 0x8000);
        chunky.clear(2);
        chunky.art(&[".12", "3"], 0, 0, 2);
        assert_eq!(chunky.lines[1][..6], [0, 0, 1, 1, 2, 2]);
        chunky.outline(0, 0, 3);
        assert_eq!(chunky.lines[0][..6], [0, 0, 1, 1, 2, 2], "il quadrato comincia dalla riga 2");
    }

    #[test]
    #[allow(clippy::cast_possible_truncation, reason = "colori sotto 64")]
    fn a_flower_and_an_outline_go_straight_to_planes_as_through_the_chunky() {
        let sheet: Vec<u8> =
            (0..SIDE * SIDE).map(|at| if at % 7 == 0 { CLEAR } else { (at % 50) as u8 }).collect();
        let indexed = Indexed::of(&sheet, SIDE);
        let mut bank = Bank { colours: [0; SLOTS], slot: [0; 64] };
        for (index, slot) in bank.slot.iter_mut().enumerate() {
            *slot = (index % 16) as u8;
        }
        let mut chunky = Chunky::<64, SIDE>::EMPTY;
        let mut through = Strip::<4, SIDE>::EMPTY;
        let mut straight = Strip::<4, SIDE>::EMPTY;
        straight.lines = [[[0xFFFF; 4]; 4]; SIDE];
        chunky.clear(SIDE);
        chunky.place(&indexed, &bank, 0, 0);
        through.convert(&chunky);
        straight.flower(&indexed, &bank);
        assert_eq!(straight, through);
        for value in 1..=3 {
            chunky.clear(SIDE);
            chunky.outline(0, 0, value);
            through.convert(&chunky);
            straight.outline(value);
            assert_eq!(straight, through, "colore {value}");
        }
    }

    #[test]
    fn the_control_words_place_a_hires_sprite_on_a_field_line() {
        // Il pixel hires 129 sulla riga 15 del semiquadro: HSTART lowres 192, mezzo pixel in SH1.
        assert_eq!(Origin::PAL.control(129, 15, 20, false), (0x3B60, 0x4F10));
        assert_eq!(Origin::PAL.control(130, 15, 20, true), (0x3B60, 0x4F81));
        // Oltre la riga 255 del fascio servono i bit alti.
        assert_eq!(Origin::PAL.control(0, 240, 20, false), (0x1C40, 0x3006));
    }

    #[test]
    fn each_field_takes_its_own_rows() {
        let mut strip = Strip::<8, 5>::EMPTY;
        strip.height = 5;
        for (row, line) in strip.lines.iter_mut().enumerate() {
            line[0][4] = u16::try_from(row).unwrap() + 1;
            line[2][4] = u16::try_from(row).unwrap() + 11;
        }
        let mut chain = Chain::<64>::EMPTY;
        chain.begin();
        // Dalla riga 31 dello schermo, cinque righe: 31–35.
        chain.segment(Origin::PAL, (0, 31), &strip, 0..5, 0, 1, false);
        chain.end();
        let words = chain.words();
        assert_eq!(words[..8], [0; 8], "la riga finta");
        // Le righe pari 32 e 34, dalla riga 16 del semiquadro.
        assert_eq!(words[8..16], [0x3C40, 0, 0, 0, 0x3E00, 0, 0, 0]);
        assert_eq!(words[16..24], [2, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(words[24], 4);
        assert_eq!(words.len(), 40);
        chain.begin();
        chain.segment(Origin::PAL, (0, 31), &strip, 0..5, 1, 1, true);
        let words = chain.words();
        assert_eq!(words[8..16], [0x3B40, 0, 0, 0, 0x3E80, 0, 0, 0], "31, 33 e 35");
        assert_eq!((words[16], words[24], words[32]), (11, 13, 15));
    }

    #[test]
    fn a_chain_keeps_an_empty_line_between_pieces_and_never_overflows() {
        let mut strip = Strip::<4, 4>::EMPTY;
        strip.height = 4;
        let mut chain = Chain::<48>::EMPTY;
        chain.begin();
        chain.segment(Origin::PAL, (0, 20), &strip, 0..4, 0, 0, false);
        chain.segment(Origin::PAL, (0, 24), &strip, 0..2, 0, 0, false);
        assert_eq!(chain.words().len(), 8 + 8 + 16, "il secondo tocca il primo");
        chain.segment(Origin::PAL, (0, 26), &strip, 0..2, 0, 0, false);
        assert_eq!(chain.words().len(), 32, "non c'è posto per lui e la fine");
        chain.begin();
        chain.segment(Origin::PAL, (0, 26), &strip, 0..0, 0, 0, false);
        chain.segment(Origin::PAL, (0, 27), &strip, 0..1, 0, 0, false);
        assert_eq!(chain.words().len(), 8, "niente righe in questo semiquadro, niente pezzo");
    }

    #[test]
    fn a_piece_takes_every_other_row_starting_from_its_field() {
        let even = Placement::of(Origin::PAL, (0, 31), 0..5, 0, false).unwrap();
        assert_eq!((even.variant, even.line, even.count, even.from), (1, 16, 2, 1), "32 e 34");
        let odd = Placement::of(Origin::PAL, (0, 31), 0..5, 1, true).unwrap();
        assert_eq!((odd.variant, odd.line, odd.count, odd.from), (0, 15, 3, 0), "31, 33 e 35");
        assert_eq!(odd.control, Origin::PAL.control(0, 15, 3, true));
        // Una riga più in basso, le varianti si scambiano.
        assert_eq!(Placement::of(Origin::PAL, (0, 32), 0..5, 0, false).unwrap().variant, 0);
        assert_eq!(Placement::of(Origin::PAL, (0, 26), 0..1, 1, false), None, "nessuna riga dispari");
    }

    #[test]
    fn half_a_pixel_more_sets_the_35_ns_bit_only() {
        let piece = Placement::of(Origin::PAL, (129, 30), 0..40, 0, false).unwrap();
        let shifted = piece.shifted(true);
        assert_eq!(shifted.control, (piece.control.0, piece.control.1 | 0x0008));
        assert_eq!(piece.shifted(false), piece);
        assert_eq!(
            Shown::NEW.plan(Some(&shifted), Content { image: 1, lines: (0, 40) }).target(),
            Some(Target::Variant(0))
        );
    }

    #[test]
    fn a_piece_that_only_moves_rewrites_its_control_words() {
        let content = Content { image: 1, lines: (0, 40) };
        let at = |top| Placement::of(Origin::PAL, (64, top), 0..40, 0, false).unwrap();
        let mut shown = Shown::NEW;
        let first = shown.plan(Some(&at(40)), content);
        assert_eq!(first, Write::Full { variant: 0, content: Some(content), control: at(40).control });
        shown.apply(&first);
        assert_eq!(shown.plan(Some(&at(40)), content), Write::Keep, "fermo");
        assert_eq!(
            shown.plan(Some(&at(42)), content),
            Write::Control { variant: 0, control: at(42).control },
            "due righe più giù: la stessa variante"
        );
        // Una riga più giù serve l'altra variante, ancora vuota; poi basta spostarla.
        let other = shown.plan(Some(&at(41)), content);
        assert!(matches!(other, Write::Full { variant: 1, .. }));
        shown.apply(&other);
        shown.apply(&Write::Keep);
        assert_eq!(shown.plan(Some(&at(41)), content), Write::Keep);
        assert_eq!(
            shown.plan(Some(&at(43)), content),
            Write::Control { variant: 1, control: at(43).control }
        );
        assert_eq!(
            shown.plan(Some(&at(40)), content),
            Write::Control { variant: 0, control: at(40).control }
        );
        // Un'immagine nuova si riscrive tutta.
        assert!(matches!(shown.plan(Some(&at(43)), Content { image: 2, ..content }), Write::Full { .. }));
        // Niente da mostrare: la catena vuota, una volta sola.
        assert_eq!(shown.plan(None, content), Write::Empty);
        shown.apply(&Write::Empty);
        assert_eq!(shown.plan(None, content), Write::Keep);
        assert_eq!(
            shown.plan(Some(&at(41)), content),
            Write::Control { variant: 1, control: at(41).control }
        );
        assert_eq!(
            [Write::Keep, Write::Empty, Write::Control { variant: 1, control: (0, 0) }]
                .map(|write| write.target()),
            [None, Some(Target::Empty), Some(Target::Variant(1))]
        );
    }

    #[test]
    fn only_the_field_shows_sprites() {
        assert_eq!(visible((64, 30), 40), Some(((64, 30), 0..40)));
        assert_eq!(visible((64, FIELD.y - 12), 40), Some(((64, FIELD.y), 12..40)));
        assert_eq!(visible((64, FIELD.y - 40), 40), None);
        assert_eq!(visible((64, FIELD.bottom() - 10), 40), Some(((64, FIELD.bottom() - 10), 0..10)));
        const { assert!(FIELD.y >= FIRST_ROW) };
    }
}
