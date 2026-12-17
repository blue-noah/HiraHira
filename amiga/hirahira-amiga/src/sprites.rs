//! Gli sprite dell'hardware per ciò che si muove, sullo schermo hires interlacciato: la coppia
//! che cade sugli sprite 2+3 e 4+5 uniti, larga 128 pixel; i petali di uno sboccio sullo sprite 6.
//! Gli sprite 1 e 7 sono liberi; lo 0 è del puntatore. I fiori fermi e i quadrati di dove
//! atterrerà la coppia restano nel campo ([`crate::field`]). Qui c'è la parte che non tocca il
//! sistema e si prova sul Mac: i colori, le immagini e le catene di dati che il DMA degli sprite
//! legge riga per riga.
//!
//! **I colori.** `BPLCON4` dà agli sprite dispari, e ai pari uniti a un dispari, un banco di 16
//! colori, e ai pari il banco 224–239 ([`SPARE`]). Due sprite uniti hanno 15 colori più il
//! trasparente; uno sprite solo ne ha 3, i posti 4 × (n / 2) + 1–3 del suo banco. Ogni fiore della
//! stagione ha il suo banco, nei colori 64–175, con i fotogrammi già a piani nei suoi posti: la
//! coppia prende il banco del fiore riga per riga, e dove due fiori diversi stanno sulle stesse
//! righe il copper cambia banco a metà riga, nel vuoto tra loro ([`plan`]). Solo una riga senza un
//! punto tra i due fiori fa prendere alla coppia un banco fuso, 240–255 ([`BANK`]): [`Bank::choose`]
//! sceglie i 15 colori tra quelli fissi dei due fiori quando nasce una coppia di due tipi.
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

use crate::copper::{self, Change, Plan};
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
}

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
        // Il posto c'è, controllato sopra: le righe si copiano a blocchi di quattro parole, senza
        // il controllo di ogni parola, che sul 68020 costava più della copia.
        let rows = strip.lines[..strip.height].iter().skip(placement.from).step_by(2).take(placement.count);
        let start = self.cursor;
        let end = start + LINE_WORDS * rows.len();
        for (line, row) in self.words[start..end].as_chunks_mut::<LINE_WORDS>().0.iter_mut().zip(rows) {
            for (slot, plane) in line.as_chunks_mut::<4>().0.iter_mut().zip([planes, planes + 1]) {
                match row[plane].get(4 * half..4 * half + 4) {
                    Some(words) => slot.copy_from_slice(words),
                    None => slot.fill(0),
                }
            }
        }
        self.cursor = end;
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

/// Un fiore della coppia in un semiquadro, per i suoi banchi lungo lo schermo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape<'a> {
    /// L'angolo in alto a sinistra dell'immagine sullo schermo, prima del taglio sopra il campo.
    pub corner: (i16, i16),
    /// Le righe dell'immagine che si vedono, dalla prima all'ultima esclusa.
    pub rows: (usize, usize),
    /// Se sta mezzo pixel più a destra.
    pub half: bool,
    /// `BPLCON4` con il suo banco.
    pub bank: u16,
    /// Il primo e l'ultimo pixel che si disegnano in ogni riga dell'immagine, contorno compreso;
    /// il primo dopo l'ultimo in una riga vuota.
    pub extents: &'a [[u8; 2]],
}

/// Di quanti pixel il copper può sbagliare il punto in cui cambia banco a metà riga, prima o
/// dopo: misurato in Copperline, un pixel a cavallo.
pub const SWITCH_SLACK: i16 = 1;
/// La griglia dei punti del copper: un'attesa ogni 2 colour clock, 8 pixel hires.
pub const GRID: i16 = 8;

/// Il colour clock di un'attesa che cambia banco dal pixel hires `x` dello schermo, sulla
/// griglia: un colour clock è largo 4 pixel, e il banco nuovo si vede dal pixel
/// `4 * at - SWITCH_ORIGIN` ([`copper::SWITCH_ORIGIN`]).
#[must_use]
pub const fn clock_of(x: i16) -> i16 {
    #[allow(clippy::cast_possible_truncation, reason = "248")]
    let origin = copper::SWITCH_ORIGIN as i16;
    (x + origin) / 4
}

/// Il punto della griglia in cui il copper può passare dal banco di un fiore che finisce al pixel
/// `left` a quello di un fiore che comincia al pixel `right`, a metà del vuoto tra loro: almeno
/// [`SWITCH_SLACK`] pixel lontano da tutti e due anche se il copper sbaglia di un pixel.
#[must_use]
pub fn switch_point(left: i16, right: i16) -> Option<i16> {
    let (low, high) = (left + 1 + SWITCH_SLACK, right - SWITCH_SLACK);
    let middle = (low + high).div_euclid(2);
    let below = middle.div_euclid(GRID) * GRID;
    [below, below + GRID]
        .into_iter()
        .filter(|point| (low..=high).contains(point))
        .min_by_key(|point| (point - middle).abs())
}

/// I banchi della coppia lungo il semiquadro `parity` (0 le righe pari dello schermo): ogni fiore
/// prende i colori dal suo banco, riga per riga, dall'inizio della prima riga in cui si vede. In
/// una riga con due fiori diversi il banco cambia a metà riga nel vuoto tra loro
/// ([`switch_point`]), e torna quello di sinistra all'inizio della riga dopo. Una riga senza punto
/// lascia tutta la riga al fiore di sinistra, e si conta in [`Plan::blind`].
#[must_use]
pub fn plan(flowers: [Option<Shape>; 2], parity: u8) -> Plan {
    let mut plan = Plan::EMPTY;
    plan_into(flowers, parity, &mut plan);
    plan
}

/// Un fiore di [`Shape`] lungo le righe di un semiquadro, per [`plan_into`]: a ogni riga del
/// semiquadro la riga dell'immagine scende di due. Un fiore che non c'è non ha righe.
#[derive(Clone, Copy)]
struct Lane<'a> {
    /// La riga dell'immagine nella riga 0 del semiquadro.
    base: i16,
    /// Le righe dell'immagine che si vedono e hanno estremi, dalla prima all'ultima esclusa.
    rows: (i16, i16),
    /// Il pixel dello schermo della colonna 0 dell'immagine, per il primo pixel e per l'ultimo, che
    /// ha anche il mezzo pixel.
    x: (i16, i16),
    bank: u16,
    extents: &'a [[u8; 2]],
}

impl<'a> Lane<'a> {
    const NONE: Self = Self { base: 0, rows: (0, 0), x: (0, 0), bank: 0, extents: &[] };

    fn of(shape: Option<&Shape<'a>>, parity: i16) -> Self {
        shape.map_or(Self::NONE, |shape| {
            let row = |row: usize| i16::try_from(row).unwrap_or(i16::MAX);
            let end = shape.rows.1.min(shape.extents.len());
            Self {
                base: parity - shape.corner.1,
                rows: (row(shape.rows.0), row(end)),
                x: (shape.corner.0, shape.corner.0 + i16::from(shape.half)),
                bank: shape.bank,
                extents: shape.extents,
            }
        })
    }

    /// Le righe del semiquadro in cui il fiore ha righe dell'immagine, dalla prima all'ultima
    /// esclusa.
    fn lines(&self) -> (i16, i16) {
        let line = |row: i16| (row - self.base + 1).div_euclid(2);
        if self.rows.0 < self.rows.1 { (line(self.rows.0), line(self.rows.1)) } else { (0, 0) }
    }

    /// Dove disegna nella riga `line` del semiquadro, se disegna: il primo e l'ultimo pixel hires
    /// dello schermo che tocca, il mezzo pixel compreso.
    #[inline]
    fn span(&self, line: i16) -> Option<(i16, i16)> {
        let row = 2 * line + self.base;
        if row < self.rows.0 || row >= self.rows.1 {
            return None;
        }
        let [first, last] = *self.extents.get(row.cast_unsigned() as usize)?;
        (first <= last).then(|| (self.x.0 + i16::from(first), self.x.1 + i16::from(last)))
    }
}

/// Come [`plan`], in `plan`: sul 68030 copiare un piano costa quasi quanto farlo.
///
/// Si guarda ogni riga solo dove ci sono due fiori di banchi diversi. Altrove, fino al prossimo
/// bordo di un fiore, tutte le righe danno lo stesso banco: contano solo la prima con un fiore,
/// che può cambiarlo, e l'ultima, che chiude le righe del piano. Sull'A1200 di serie una riga
/// costava 100 µs, e una coppia una sopra l'altra ne ha 40.
pub fn plan_into(flowers: [Option<Shape>; 2], parity: u8, plan: &mut Plan) {
    plan.clear();
    let lines = flowers.iter().flatten().map(|shape| {
        let top = shape.corner.1 + i16::try_from(shape.rows.0).unwrap_or(0);
        let bottom = shape.corner.1 + i16::try_from(shape.rows.1).unwrap_or(0);
        (top, bottom)
    });
    let (Some(top), Some(bottom)) =
        (lines.clone().map(|(top, _)| top).min(), lines.map(|(_, end)| end).max())
    else {
        return;
    };
    let parity = i16::from(parity & 1);
    let pair_lanes = flowers.each_ref().map(|shape| Lane::of(shape.as_ref(), parity));
    let [one, other] = pair_lanes.map(|lane| lane.lines());
    let end = (bottom - parity).div_euclid(2) + 1;
    let mut current = None;
    let mut line = (top - parity).div_euclid(2);
    while line < end {
        let covers = |(from, to): (i16, i16)| from <= line && line < to;
        if covers(one) && covers(other) && pair_lanes[0].bank != pair_lanes[1].bank {
            plan_line(&pair_lanes, line, plan, &mut current);
            line += 1;
            continue;
        }
        let next =
            [one.0, one.1, other.0, other.1].into_iter().filter(|&edge| edge > line).fold(end, i16::min);
        let shows = |line: &i16| pair_lanes.iter().any(|lane| lane.span(*line).is_some());
        if let Some(first) = (line.max(0)..next).find(shows) {
            plan_line(&pair_lanes, first, plan, &mut current);
            if let Some(last) = (first + 1..next).rev().find(shows) {
                plan_line(&pair_lanes, last, plan, &mut current);
            }
        }
        line = next;
    }
}

/// La riga `line` del semiquadro nel piano: il banco a inizio riga, se cambia, e quello del fiore
/// di destra a metà riga, se è diverso.
fn plan_line(lanes: &[Lane; 2], line: i16, plan: &mut Plan, current: &mut Option<u16>) {
    let [one, other] = lanes;
    let (start, split) = match (one.span(line), other.span(line)) {
        (None, None) => return,
        (Some(span), None) => ((one.bank, span.0), None),
        (None, Some(span)) => ((other.bank, span.0), None),
        (Some(left), Some(right)) if one.bank == other.bank => ((one.bank, left.0.min(right.0)), None),
        (Some(first), Some(second)) => {
            let (left, right) = if first.0 <= second.0 {
                ((first, one.bank), (second, other.bank))
            } else {
                ((second, other.bank), (first, one.bank))
            };
            let point = switch_point(left.0.1, right.0.0);
            plan.blind += u16::from(point.is_none());
            ((left.1, left.0.0), point.map(|point| (point, right.1, right.0.0)))
        }
    };
    let Ok(line) = u16::try_from(line) else {
        return;
    };
    if current.is_none() {
        plan.lines.0 = line;
    }
    plan.lines.1 = line;
    if *current != Some(start.0) {
        let change = Change { line, at: 0, value: start.0, limit: start.1 - SWITCH_SLACK };
        if !plan.push(change) {
            plan.blind += 1;
        }
    }
    *current = Some(start.0);
    if let Some((point, bank, first)) = split {
        let at = u8::try_from(clock_of(point)).unwrap_or(u8::MAX);
        let change = Change { line, at, value: bank, limit: first - SWITCH_SLACK };
        if !plan.push(change) {
            plan.blind += 1;
        }
        *current = Some(bank);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un disco largo 2·`radius` pixel al centro di un'immagine di 40 righe.
    fn disc(radius: i16) -> [[u8; 2]; SIDE] {
        core::array::from_fn(|row| {
            let dy = i16::try_from(row).unwrap() - 20;
            if dy.abs() >= radius {
                return [0xFF, 0];
            }
            let half = (0..=radius).rev().find(|half| half * half <= radius * radius - dy * dy).unwrap_or(0);
            let half = u8::try_from(half).unwrap();
            [20 - half, 19 + half]
        })
    }

    /// Dove la riga di schermo `y` di `shape` disegna, se disegna: il primo e l'ultimo pixel hires
    /// dello schermo che tocca, il mezzo pixel compreso.
    pub(super) fn span(shape: &Shape, y: i16) -> Option<(i16, i16)> {
        let row = usize::try_from(y - shape.corner.1).ok()?;
        if !(shape.rows.0..shape.rows.1).contains(&row) {
            return None;
        }
        let [first, last] = *shape.extents.get(row)?;
        (first <= last).then(|| {
            let x = shape.corner.0;
            (x + i16::from(first), x + i16::from(last) + i16::from(shape.half))
        })
    }

    /// Il piano come lo faceva [`plan_into`] prima del giro nella cache: il riferimento.
    fn reference(flowers: [Option<Shape>; 2], parity: u8, plan: &mut Plan) {
        plan.clear();
        let lines = flowers.iter().flatten().map(|shape| {
            let top = shape.corner.1 + i16::try_from(shape.rows.0).unwrap_or(0);
            let bottom = shape.corner.1 + i16::try_from(shape.rows.1).unwrap_or(0);
            (top, bottom)
        });
        let (Some(top), Some(bottom)) =
            (lines.clone().map(|(top, _)| top).min(), lines.map(|(_, end)| end).max())
        else {
            return;
        };
        let parity = i16::from(parity & 1);
        let mut current = None;
        for line in (top - parity).div_euclid(2)..=(bottom - parity).div_euclid(2) {
            let y = 2 * line + parity;
            let mut spans =
                flowers.iter().flatten().filter_map(|shape| span(shape, y).map(|span| (span, shape.bank)));
            let (first, second) = (spans.next(), spans.next());
            let (start, split) = match (first, second) {
                (None, _) => continue,
                (Some((span, bank)), None) => ((bank, span.0), None),
                (Some((one, bank)), Some((other, other_bank))) if bank == other_bank => {
                    ((bank, one.0.min(other.0)), None)
                }
                (Some(one), Some(other)) => {
                    let (left, right) = if one.0.0 <= other.0.0 { (one, other) } else { (other, one) };
                    let point = switch_point(left.0.1, right.0.0);
                    plan.blind += u16::from(point.is_none());
                    ((left.1, left.0.0), point.map(|point| (point, right.1, right.0.0)))
                }
            };
            let Ok(line) = u16::try_from(line) else {
                continue;
            };
            if current.is_none() {
                plan.lines.0 = line;
            }
            plan.lines.1 = line;
            if current != Some(start.0) {
                let change = Change { line, at: 0, value: start.0, limit: start.1 - SWITCH_SLACK };
                if !plan.push(change) {
                    plan.blind += 1;
                }
            }
            current = Some(start.0);
            if let Some((point, bank, first)) = split {
                let at = u8::try_from(clock_of(point)).unwrap_or(u8::MAX);
                let change = Change { line, at, value: bank, limit: first - SWITCH_SLACK };
                if !plan.push(change) {
                    plan.blind += 1;
                }
                current = Some(bank);
            }
        }
    }

    #[test]
    fn the_plan_is_the_one_of_the_reference_for_any_pair() {
        // Anche righe vuote in mezzo al fiore: un anello, e righe a caso.
        let mut ring = disc(18);
        for row in [12, 13, 20, 27] {
            ring[row] = [0xFF, 0];
        }
        let mut holes = disc(14);
        for row in (3..SIDE).step_by(5) {
            holes[row] = [0xFF, 0];
        }
        let discs = [disc(16), disc(9), disc(19), [[0xFF, 0]; SIDE], ring, holes];
        let mut random = 11_u32;
        let mut next = |below: u32| {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (random >> 16) % below
        };
        for _ in 0..100_000 {
            let flower = |next: &mut dyn FnMut(u32) -> u32| {
                (next(6) > 0).then(|| {
                    let corner =
                        (i16::try_from(next(400)).unwrap() - 40, i16::try_from(next(300)).unwrap() - 60);
                    let from = usize::try_from(next(12)).unwrap();
                    let to = usize::try_from(next(44)).unwrap().max(from);
                    let banks = [0xE6, 0xE9, 0xEC];
                    Shape {
                        corner,
                        rows: (from, to),
                        half: next(2) == 0,
                        bank: banks[usize::try_from(next(3)).unwrap()],
                        extents: &discs[usize::try_from(next(6)).unwrap()],
                    }
                })
            };
            let flowers = [flower(&mut next), flower(&mut next)];
            let parity = u8::try_from(next(2)).unwrap();
            let mut want = Plan::EMPTY;
            reference(flowers, parity, &mut want);
            let made = plan(flowers, parity);
            assert!(made.same(&want), "{flowers:?} {parity}");
        }
    }

    fn shape(corner: (i16, i16), bank: u16, extents: &[[u8; 2]]) -> Shape<'_> {
        Shape { corner, rows: (0, SIDE), half: false, bank, extents }
    }

    #[test]
    fn the_point_is_on_the_grid_in_the_middle_of_the_gap_and_one_pixel_away() {
        assert_eq!(switch_point(100, 120), Some(112));
        assert_eq!(switch_point(100, 105), Some(104));
        assert_eq!(switch_point(100, 103), None);
        // Il punto 104 sarebbe a un pixel dal fiore di sinistra: se il copper anticipa di un pixel
        // il cambio cade sull'ultimo pixel del fiore.
        assert_eq!(switch_point(103, 112), None);
        assert_eq!(switch_point(102, 112), Some(104));
        assert_eq!(clock_of(104), 88);
    }

    #[test]
    fn two_different_flowers_side_by_side_change_bank_in_the_gap_and_back_on_every_line() {
        let extents = disc(16);
        let plan =
            plan([Some(shape((152, 100), 0xE6, &extents)), Some(shape((200, 100), 0xE9, &extents))], 0);
        // Il disco va dalla riga 105 alla 135 dello schermo: le righe 53–67 del semiquadro pari.
        assert_eq!(plan.lines, (53, 67));
        assert_eq!(plan.blind, 0);
        let changes = plan.changes();
        assert_eq!(changes.len(), 2 * 15);
        // Riga 106, quattordici sopra il centro: il disco comincia al pixel 13.
        assert_eq!(changes[0], Change { line: 53, at: 0, value: 0xE6, limit: 152 + 13 - 1 });
        assert!(
            changes[1..]
                .chunks(2)
                .all(|pair| pair[0].value == 0xE9 && i16::from(pair[0].at) == clock_of(192))
        );
        assert!(changes[2..].chunks(2).all(|pair| pair[0].value == 0xE6 && pair[0].at == 0));
        // Ogni riga dispari dello schermo, ma solo quelle in cui si vede un fiore.
        let odd = super::plan(
            [Some(shape((152, 100), 0xE6, &extents)), Some(shape((200, 100), 0xE9, &extents))],
            1,
        );
        assert_eq!(odd.lines, (52, 67));
    }

    #[test]
    fn flowers_of_one_kind_or_alone_take_one_bank_from_their_first_line() {
        let extents = disc(16);
        let same =
            plan([Some(shape((152, 100), 0xE6, &extents)), Some(shape((200, 100), 0xE6, &extents))], 0);
        assert_eq!(same.changes(), &[Change { line: 53, at: 0, value: 0xE6, limit: 164 }]);
        let alone = plan([None, Some(shape((200, 100), 0xE9, &extents))], 0);
        assert_eq!((alone.lines, alone.changes()[0].value, alone.len), ((53, 67), 0xE9, 1));
        assert_eq!(plan([None, None], 0), Plan::EMPTY);
    }

    #[test]
    fn one_above_the_other_changes_bank_at_the_start_of_the_lower_lines() {
        let extents = disc(20);
        let plan =
            plan([Some(shape((152, 100), 0xE6, &extents)), Some(shape((160, 140), 0xE9, &extents))], 0);
        assert_eq!(plan.blind, 0);
        assert_eq!(
            plan.changes()[1..],
            [Change { line: 71, at: 0, value: 0xE9, limit: 160 + 12 - 1 }],
            "{:?}",
            plan.changes()
        );
    }

    #[test]
    fn lines_where_the_flowers_touch_have_no_point_and_stay_to_the_left_one() {
        let extents = disc(20);
        let plan =
            plan([Some(shape((152, 100), 0xE6, &extents)), Some(shape((190, 110), 0xE9, &extents))], 0);
        assert!(plan.blind > 0);
        assert!(plan.changes().iter().all(|change| change.at == 0 || change.value == 0xE9));
    }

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
    }

    #[test]
    #[allow(clippy::cast_possible_truncation, reason = "colori sotto 64")]
    fn a_flower_goes_straight_to_planes_as_through_the_chunky() {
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

#[cfg(test)]
mod sweep {
    use super::tests::span;
    use super::*;
    use crate::copper;
    use crate::formats::Banks;
    use crate::motion::{TURN, cosine, sine};

    const SEASONS: [&str; 4] = ["spring", "summer", "autumn", "winter"];

    /// Gli estremi delle righe di ogni fotogramma di ogni fiore della stagione, dai file veri.
    fn extents(season: &str) -> Vec<Vec<[[u8; 2]; SIDE]>> {
        let path = format!("{}/../../assets/build/amiga/sprites-{season}.hhb", env!("CARGO_MANIFEST_DIR"));
        let file = std::fs::read(path).unwrap();
        let banks = Banks::parse(&file).unwrap();
        (0..usize::from(banks.flowers))
            .map(|flower| {
                (0..usize::from(banks.frames))
                    .map(|frame| {
                        let mut bytes = vec![0; banks.bytes() + 2 * SIDE];
                        crate::unpack::unpack(banks.packed(flower, frame).unwrap(), &mut bytes).unwrap();
                        let mut rows = [[0; 2]; SIDE];
                        for (row, pair) in rows.iter_mut().zip(bytes[banks.bytes()..].chunks(2)) {
                            *row = [pair[0], pair[1]];
                        }
                        rows
                    })
                    .collect()
            })
            .collect()
    }

    /// Le righe senza punto della coppia `kinds` nel fotogramma `frame`, con il satellite
    /// all'angolo `angle` e il perno a `halves` mezzi pixel da x = 200, nei due semiquadri.
    fn blind(
        all: &[Vec<[[u8; 2]; SIDE]>],
        kinds: (usize, usize),
        frame: usize,
        angle: i32,
        halves: i32,
    ) -> u16 {
        let round = |value: i32, unit: i32| (value + unit / 2).div_euclid(unit);
        // Come `motion`: in 1/256 di pixel, al mezzo pixel in orizzontale e al pixel in verticale.
        let x = 200 * 256 + halves * 128 + 48 * 256 * cosine(angle) / 16_384;
        let y = 200 * 256 - 40 * 256 * sine(angle) / 16_384;
        let satellite = round(x, 128);
        let shape = |corner: (i32, i32), half: bool, kind: usize| Shape {
            corner: (i16::try_from(corner.0).unwrap(), i16::try_from(corner.1).unwrap()),
            rows: (0, SIDE),
            half,
            bank: 0xE4 + u16::try_from(kind).unwrap(),
            extents: &all[kind][frame],
        };
        let shapes = [
            Some(shape((200 + halves / 2, 200), halves % 2 == 1, kinds.0)),
            Some(shape((satellite.div_euclid(2), round(y, 256)), satellite % 2 == 1, kinds.1)),
        ];
        plan(shapes, 0).blind + plan(shapes, 1).blind
    }

    /// Il copper che legge la lista vera 0 di `program`, con lo schermo dalla riga `top` del
    /// fascio, e i blocchi dei posti come li scrive il gioco: i cambi di `plan` messi come dice
    /// `placed`, poi il ritorno. Ogni istruzione prende [`copper::CLOCKS_PER_INSTRUCTION`] colour
    /// clock, un salto in più [`copper::JUMP_CLOCKS`]; un'attesa confronta gli 8 bit bassi della
    /// riga del fascio. I `MOVE` di `BPLCON4`, quando valgono (colour clock dalla riga 0 dello
    /// schermo) e il valore.
    fn copper_moves(
        program: &copper::Program,
        top: u16,
        plan: &Plan,
        placed: &copper::Placed,
    ) -> Vec<(i32, u16)> {
        use copper::{CLOCKS_PER_INSTRUCTION as STEP, JUMP_CLOCKS, LINE_CLOCKS, registers};
        let mut list = vec![0_u16; copper::LIST_WORDS];
        let length = copper::raw(program, top, 0, |at, word| list[at] = word);
        let screen = top;
        let top = i32::from(top);
        // Dal vertical blank: il copper comincia prima della prima riga dello schermo.
        let mut clock = -20 * LINE_CLOCKS;
        let mut moves = Vec::new();
        let wait = |clock: i32, word: u16| -> i32 {
            let (vp, hp) = (i32::from(word >> 8), i32::from(word & 0xFE));
            let mut at = clock + STEP;
            loop {
                let (line, h) = (at.div_euclid(LINE_CLOCKS), at.rem_euclid(LINE_CLOCKS));
                let v = (top + line) & 0xFF;
                if top + line >= 312 {
                    return i32::MAX / 2;
                }
                if (v, h) >= (vp, hp) {
                    return at;
                }
                at = if v == vp { line * LINE_CLOCKS + hp } else { (line + 1) * LINE_CLOCKS };
            }
        };
        let mut entry = 0;
        let mut at = 0;
        while at + 1 < length {
            let (first, second) = (list[at], list[at + 1]);
            at += 2;
            if first & 1 == 1 {
                if first == 0xFFFF {
                    break;
                }
                clock = wait(clock, first);
                continue;
            }
            match first {
                registers::BPLCON4 => moves.push((clock, second)),
                0x086 => entry = usize::from(second),
                0x08A => {
                    clock += STEP + JUMP_CLOCKS;
                    let (from, to) = placed.blocks[entry];
                    for change in &plan.changes()[usize::from(from)..usize::from(to)] {
                        clock = wait(clock, copper::wait_word(screen, change.line, change.at));
                        moves.push((clock, change.value));
                        clock += STEP;
                    }
                    clock += 2 * STEP + JUMP_CLOCKS;
                }
                _ => {}
            }
            clock += STEP;
        }
        moves
    }

    /// I pixel dei fiori di `shapes` nel semiquadro `parity` che il copper di `moves` non mostra
    /// col banco del loro fiore, anche se cambia un pixel prima o dopo; senza le righe in cui
    /// due fiori diversi non lasciano un punto. E quanti pixel si sono guardati.
    fn wrong_pixels(shapes: &[Option<Shape>; 2], parity: u8, moves: &[(i32, u16)]) -> (u32, u32) {
        use copper::LINE_CLOCKS;
        let bank_at = |clock: i32| {
            let after = moves.partition_point(|(at, _)| *at <= clock);
            moves.get(after.wrapping_sub(1)).map_or(copper::BPLCON4_BANKS, |(_, value)| *value)
        };
        let (mut wrong, mut seen) = (0, 0);
        for y in (i16::from(parity)..512).step_by(2) {
            let spans: Vec<((i16, i16), u16)> = shapes
                .iter()
                .flatten()
                .filter_map(|shape| span(shape, y).map(|span| (span, shape.bank)))
                .collect();
            if let [(one, a), (other, b)] = spans[..] {
                let (left, right) = if one.0 <= other.0 { (one, other) } else { (other, one) };
                if a != b && switch_point(left.1, right.0).is_none() {
                    continue;
                }
            }
            for shape in shapes.iter().flatten() {
                let Some((first, last)) = span(shape, y) else { continue };
                for x in first..=last {
                    let line = i32::from(y / 2);
                    let pixel = |x: i16| line * LINE_CLOCKS + (i32::from(x) + copper::SWITCH_ORIGIN) / 4;
                    seen += 1;
                    // Il pixel x prende il banco scritto dopo l'attesa al colour clock (x + SWITCH_ORIGIN) / 4.
                    if [x - 1, x, x + 1].iter().any(|x| bank_at(pixel(*x)) != shape.bank) {
                        wrong += 1;
                    }
                }
            }
        }
        (wrong, seen)
    }

    #[test]
    fn every_pixel_of_the_falling_pair_takes_the_bank_of_its_flower_down_the_whole_screen() {
        let all = extents("summer");
        let mut program = copper::Program::new(&[]);
        program.set_jumps(0, 0, core::array::from_fn(|entry| u16::try_from(entry).unwrap()));
        let top = 44;
        let (mut wrong, mut seen, mut late) = (0, 0, 0);
        // La coppia che cade per tutto lo schermo, ogni riga, girata a ogni ottavo di giro e al
        // mezzo pixel: passa da tutte le fasce, dalle loro ricariche e dalla riga 255 del fascio.
        for (kinds, y) in
            [(1, 2), (4, 0), (2, 5)].into_iter().flat_map(|kinds| (0..500).map(move |y| (kinds, y)))
        {
            for (turn, halves) in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 7), (7, 9)] {
                let angle = turn * TURN / 8;
                // Aperti, girati di 30° e di 60°, in bocciolo.
                let frame = [0, 4, 5, 3][usize::try_from(turn).unwrap() % 4];
                let round = |value: i32, unit: i32| (value + unit / 2).div_euclid(unit);
                let x = 230 * 256 + halves * 128 + 48 * 256 * cosine(angle) / 16_384;
                let dy = -40 * 256 * sine(angle) / 16_384;
                let satellite = round(x, 128);
                // Come `visible`: si vedono solo le righe nel campo.
                let field = (i32::from(crate::look::FIELD.y), i32::from(crate::look::FIELD.bottom()));
                let shape = |corner: (i32, i32), half: bool, kind: usize| Shape {
                    corner: (i16::try_from(corner.0).unwrap(), i16::try_from(corner.1).unwrap()),
                    rows: (
                        usize::try_from((field.0 - corner.1).clamp(0, 40)).unwrap(),
                        usize::try_from((field.1 - corner.1).clamp(0, 40)).unwrap(),
                    ),
                    half,
                    bank: copper::flower_bplcon4(kind),
                    extents: &all[kind][frame],
                };
                let shapes = [
                    Some(shape((230 + halves / 2, y), halves % 2 == 1, kinds.0)),
                    Some(shape((satellite.div_euclid(2), y + round(dy, 256)), satellite % 2 == 1, kinds.1)),
                ];
                for parity in 0..2 {
                    let plan = plan(shapes, parity);
                    let placed = program.pair(top, &plan, |_, _| {});
                    late += u32::from(placed.late);
                    let moves = copper_moves(&program, top, &plan, &placed);
                    let (bad, all) = wrong_pixels(&shapes, parity, &moves);
                    wrong += bad;
                    seen += all;
                }
            }
        }
        assert_eq!((wrong, late), (0, 0), "di {seen} pixel");
        assert!(seen > 10_000_000, "{seen}");
    }

    #[test]
    fn two_different_flowers_side_by_side_always_have_a_point_in_every_season() {
        for season in SEASONS {
            let all = extents(season);
            for (one, other) in (0..6).flat_map(|one| (0..6).map(move |other| (one, other))) {
                // Aperti, e mentre nascono: a destra e a sinistra, a ogni mezzo pixel.
                for (frame, angle, halves) in (0..4).flat_map(|frame| {
                    [0, TURN / 2]
                        .into_iter()
                        .flat_map(move |angle| (0..32).map(move |halves| (frame, angle, halves)))
                }) {
                    assert_eq!(
                        blind(&all, (one, other), frame, angle, halves),
                        0,
                        "{season} {one} {other} {frame}"
                    );
                }
            }
        }
    }

    /// Le righe senza punto mentre la coppia gira: tutti i fiori diversi di ogni stagione, ogni
    /// fotogramma, ogni grado, ogni mezzo pixel. Per il rapporto: `cargo test --release sweep --
    /// --ignored --nocapture`.
    #[test]
    #[ignore = "una misura, lunga"]
    fn turning_pairs_without_a_point() {
        let (mut poses, mut without, mut lines, mut worst) = (0_u32, 0_u32, 0_u32, 0);
        let mut by_frame = [0_u32; 6];
        let mut by_degree = [0_u32; 360];
        for season in SEASONS {
            let all = extents(season);
            for (one, other) in (0..6).flat_map(|one| (0..6).map(move |other| (one, other))) {
                if one == other {
                    continue;
                }
                for (frame, degrees, halves) in (0..6).flat_map(|frame| {
                    (0..360).flat_map(move |degrees| (0..32).map(move |halves| (frame, degrees, halves)))
                }) {
                    let blind = blind(&all, (one, other), frame, degrees * TURN / 360, halves);
                    poses += 2;
                    if blind > 0 {
                        without += 1;
                        lines += u32::from(blind);
                        worst = worst.max(blind);
                        by_frame[frame] += 1;
                        by_degree[usize::try_from(degrees).unwrap()] += 1;
                    }
                }
            }
        }
        println!("pose {poses}, con righe senza punto {without}, righe {lines}, al più {worst} in una posa");
        println!("per fotogramma {by_frame:?}");
        let tens: Vec<u32> = by_degree.chunks(10).map(|ten| ten.iter().sum()).collect();
        println!("per decine di gradi {tens:?}");
    }
}
