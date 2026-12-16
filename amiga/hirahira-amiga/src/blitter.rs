//! Il blitter sui piani interleaved: le descrizioni dei blit, le immagini con la maschera e i blit
//! di una cella del campo. Qui non si tocca l'hardware, e tutto si prova sul Mac, anche con un
//! modello del blitter nelle prove; la coda che li manda al chip è in `blits.rs`.
//!
//! **Interleaved:** in una riga dello schermo i 6 piani stanno uno dopo l'altro, 80 byte l'uno
//! ([`Surface`]). Un blit di `rows` righe ne fa `rows × 6`, una per piano, e passa da un piano
//! al successivo con il modulo della riga di un piano: un fiore è un solo blit su tutti i piani.
//!
//! **Le immagini** ([`Cookie`]) hanno l'immagine e la maschera nello stesso ordine, riga per
//! riga e piano per piano: la maschera, uguale nei 6 piani, si ripete sei volte. Costa memoria, ma
//! è quello che fa un fiore in un blit solo. A destra c'è sempre almeno un pixel trasparente per
//! ogni pixel di spostamento: i 40 pixel di una cella in 3 parole, le cifre con una parola in
//! più. Così i bit che lo spostamento porta da una riga alla successiva sono zeri della maschera.
//!
//! **Che cosa fa un blit:** D = A·B + ¬A·C ([`COOKIE`]): dove la maschera A è 1 va l'immagine B,
//! altrove resta quello che c'era, C. Per copiare un rettangolo A non si legge: vale `0xFFFF`
//! ([`Blit::adat`]), tagliata dalle maschere della prima e dell'ultima parola, che lasciano i
//! pixel delle celle vicine. Le maschere tagliano A prima dello spostamento; i bit che entrano
//! nella prima parola di un blit vengono dal valore scritto in `BLTADAT` e `BLTBDAT` prima di
//! cominciare, zero.
//!
//! **I quadrati di atterraggio** ([`Square`]) stanno in una cella vuota, con sotto solo il
//! dipinto: il blit prende C dal dipinto a piani in Chip RAM, non dallo schermo, e scrive in un
//! colpo le due parole intere della cella, tutti i piani, quadrato e dipinto insieme. Non c'è
//! bisogno di rimettere prima il dipinto. La terza parola, a metà con la cella vicina, no: lì C
//! deve essere lo schermo, per lasciare i pixel della vicina, e la cella si rimette dal dipinto
//! prima del quadrato, come per i fiori ([`Field::cell`]).

use crate::field::{CELL_WORDS, COLUMNS, SIDE, Span, Stack};
use crate::formats::CLEAR;
use crate::look::{Sprite, outline};
use crate::planar::convert;

/// I piani dello schermo.
pub const DEPTH: usize = 6;
/// Il minterm D = A·B + ¬A·C.
pub const COOKIE: u16 = 0xCA;
/// Il minterm D = A.
const COPY: u16 = 0xF0;
const USE_A: u16 = 1 << 11;
const USE_B: u16 = 1 << 10;
const USE_C: u16 = 1 << 9;
const USE_D: u16 = 1 << 8;

/// Un blit, nell'ordine in cui `hirahira_blit_next` (`call.s`) ne scrive i registri: 40 byte.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Blit {
    /// `BLTCON0`: lo spostamento di A, i canali e il minterm.
    pub con0: u16,
    /// `BLTCON1`: lo spostamento di B.
    pub con1: u16,
    /// `BLTAFWM`: la maschera della prima parola di ogni riga, su A.
    pub fwm: u16,
    /// `BLTALWM`: la maschera dell'ultima.
    pub lwm: u16,
    /// `BLTCPT`, `BLTBPT`, `BLTAPT`, `BLTDPT`.
    pub c: u32,
    /// La sorgente B.
    pub b: u32,
    /// La sorgente A.
    pub a: u32,
    /// La destinazione.
    pub d: u32,
    /// `BLTCMOD`, `BLTBMOD`, `BLTAMOD`, `BLTDMOD`: i byte saltati alla fine di ogni riga.
    pub cmod: i16,
    /// Il modulo di B.
    pub bmod: i16,
    /// Il modulo di A.
    pub amod: i16,
    /// Il modulo di D.
    pub dmod: i16,
    /// `BLTADAT` e `BLTBDAT` prima di cominciare: A quando non si legge, e i bit che entrano
    /// nella prima parola.
    pub adat: u16,
    /// `BLTBDAT`.
    pub bdat: u16,
    /// `BLTSIZV` e `BLTSIZH`: le righe, una per piano, e le parole di ogni riga.
    pub lines: u16,
    /// Le parole.
    pub words: u16,
}

const _: () = assert!(size_of::<Blit>() == 40);

/// Una memoria a piani interleaved, dall'indirizzo `base`: ogni riga ha i 6 piani, uno dopo
/// l'altro, lunghi `row_bytes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surface {
    /// L'indirizzo della prima riga.
    pub base: u32,
    /// I byte di un piano in una riga.
    pub row_bytes: u16,
}

#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "misure di uno schermo")]
impl Surface {
    /// I byte di una riga, tutti i piani.
    #[must_use]
    pub const fn line(&self) -> u32 {
        self.row_bytes as u32 * DEPTH as u32
    }

    /// L'indirizzo della parola `word` della riga `y`, nel primo piano.
    #[must_use]
    pub const fn at(&self, word: usize, y: usize) -> u32 {
        self.base + y as u32 * self.line() + 2 * word as u32
    }

    /// Il modulo di un blit largo `words` parole.
    #[must_use]
    pub const fn modulo(&self, words: usize) -> i16 {
        self.row_bytes as i16 - 2 * words as i16
    }
}

/// Un punto di una [`Surface`]: la parola e la riga.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    /// La memoria.
    pub surface: Surface,
    /// La parola da sinistra.
    pub word: usize,
    /// La riga.
    pub y: usize,
}

impl Spot {
    const fn address(&self) -> u32 {
        self.surface.at(self.word, self.y)
    }
}

/// Un'immagine con la sua maschera, a piani interleaved, larga `words` parole e alta `rows`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cookie {
    /// L'immagine: per ogni riga i 6 piani.
    pub image: u32,
    /// La maschera, nello stesso ordine.
    pub mask: u32,
    /// Le parole di una riga di un piano.
    pub words: u16,
    /// Le righe.
    pub rows: u16,
}

impl Cookie {
    /// I byte dell'immagine, e altrettanti della maschera.
    #[must_use]
    pub const fn bytes(words: usize, rows: usize) -> usize {
        words * 2 * DEPTH * rows
    }

    /// Scrive in `image` e `mask` i pixel chunky `pixels`, con righe lunghe `stride`, larghi
    /// `width` e alti `rows`, in `words` parole: [`CLEAR`] è trasparente, gli altri colori passano
    /// da `map` se c'è.
    pub fn build(
        image: &mut [u8],
        mask: &mut [u8],
        (pixels, stride): (&[u8], usize),
        (width, rows): (usize, usize),
        words: usize,
        map: Option<&[u8; 256]>,
    ) {
        for row in 0..rows {
            for group in 0..words {
                let mut chunky = [0_u8; 16];
                let mut bits = 0_u16;
                for (at, pixel) in chunky.iter_mut().enumerate() {
                    let x = group * 16 + at;
                    let colour = if x < width {
                        pixels.get(row * stride + x).copied().unwrap_or(CLEAR)
                    } else {
                        CLEAR
                    };
                    if colour != CLEAR {
                        *pixel = map.map_or(colour, |map| map[usize::from(colour)]);
                        bits |= 0x8000 >> at;
                    }
                }
                let planes = convert(&chunky);
                for (plane, word) in planes.iter().take(DEPTH).enumerate() {
                    let at = ((row * DEPTH + plane) * words + group) * 2;
                    if let (Some(image), Some(mask)) = (image.get_mut(at..at + 2), mask.get_mut(at..at + 2)) {
                        image.copy_from_slice(&word.to_be_bytes());
                        mask.copy_from_slice(&bits.to_be_bytes());
                    }
                }
            }
        }
    }
}

/// Le parole di una riga di un piano del colore pieno di un quadrato: quante le parole intere di
/// una cella.
pub const SOLID_WORDS: usize = CELL_WORDS - 1;

/// Il quadrato di dove atterrerà un fiore ([`outline`]) in Chip RAM, a piani interleaved: la
/// maschera per le colonne pari e quella per le dispari, con la cella spostata di 8 pixel, larghe
/// [`CELL_WORDS`] parole; e il colore pieno, largo [`SOLID_WORDS`]. La forma la dà la maschera: il
/// colore non ha bisogno di una variante per colonna.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Square {
    /// Le maschere, per le colonne pari e dispari.
    pub masks: [u32; 2],
    /// Il colore pieno.
    pub solid: u32,
}

impl Square {
    /// I byte di una maschera.
    pub const MASK_BYTES: usize = Cookie::bytes(CELL_WORDS, SIDE);
    /// I byte del colore pieno.
    pub const SOLID_BYTES: usize = Cookie::bytes(SOLID_WORDS, SIDE);

    /// Scrive in `mask` la maschera del quadrato con la cella spostata a destra di `shift` pixel,
    /// uguale nei 6 piani.
    pub fn mask(mask: &mut [u8], shift: usize) {
        for row in 0..SIDE {
            for group in 0..CELL_WORDS {
                let mut bits = 0_u16;
                for at in 0..16 {
                    let x = (group * 16 + at).wrapping_sub(shift);
                    if x < SIDE && outline(x, row) {
                        bits |= 0x8000 >> at;
                    }
                }
                for plane in 0..DEPTH {
                    let at = ((row * DEPTH + plane) * CELL_WORDS + group) * 2;
                    if let Some(word) = mask.get_mut(at..at + 2) {
                        word.copy_from_slice(&bits.to_be_bytes());
                    }
                }
            }
        }
    }

    /// Scrive in `solid` il colore `colour` su tutti i pixel: in ogni piano tutti uno o tutti zero.
    pub fn solid(solid: &mut [u8], colour: u8) {
        for (at, byte) in solid.iter_mut().enumerate() {
            let plane = at / (2 * SOLID_WORDS) % DEPTH;
            *byte = if colour >> plane & 1 == 1 { 0xFF } else { 0 };
        }
    }
}

/// L'immagine di uno sprite nel campo: un fiore con la sua maschera, o un quadrato.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Image {
    /// Un'immagine con la maschera, sopra quello che c'è.
    Cookie(Cookie),
    /// Un quadrato di atterraggio, che si disegna con il dipinto sotto.
    Square(Square),
}

impl Blit {
    /// Copia `rows` righe di `words` parole da `from` a `to`, tutti i piani: della prima e
    /// dell'ultima parola solo i bit di `masks`. Con le parole intere legge solo A.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "righe e parole di uno schermo")]
    pub const fn copy(from: Spot, to: Spot, words: usize, rows: usize, masks: (u16, u16)) -> Self {
        if masks.0 == 0xFFFF && masks.1 == 0xFFFF {
            // Parole intere: basta A in D, due cicli per parola invece di quattro.
            return Self {
                con0: USE_A | USE_D | COPY,
                con1: 0,
                fwm: 0xFFFF,
                lwm: 0xFFFF,
                c: 0,
                b: 0,
                a: from.address(),
                d: to.address(),
                cmod: 0,
                bmod: 0,
                amod: from.surface.modulo(words),
                dmod: to.surface.modulo(words),
                adat: 0,
                bdat: 0,
                lines: (rows * DEPTH) as u16,
                words: words as u16,
            };
        }
        Self {
            con0: USE_B | USE_C | USE_D | COOKIE,
            con1: 0,
            fwm: masks.0,
            lwm: masks.1,
            c: to.address(),
            b: from.address(),
            a: 0,
            d: to.address(),
            cmod: to.surface.modulo(words),
            bmod: from.surface.modulo(words),
            amod: 0,
            dmod: to.surface.modulo(words),
            adat: 0xFFFF,
            bdat: 0,
            lines: (rows * DEPTH) as u16,
            words: words as u16,
        }
    }

    /// Le righe da `first` a `first + rows` dell'immagine `cookie` in `to`, spostate a destra di
    /// `shift` pixel, da 0 a 15: solo dove la maschera è 1.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, reason = "righe e parole di uno schermo")]
    pub const fn cookie(cookie: &Cookie, first: usize, rows: usize, to: Spot, shift: u16) -> Self {
        let words = cookie.words as usize;
        let skip = (first * Cookie::bytes(words, 1)) as u32;
        Self {
            con0: (shift & 15) << 12 | USE_A | USE_B | USE_C | USE_D | COOKIE,
            con1: (shift & 15) << 12,
            fwm: 0xFFFF,
            lwm: 0xFFFF,
            c: to.address(),
            b: cookie.image + skip,
            a: cookie.mask + skip,
            d: to.address(),
            cmod: to.surface.modulo(words),
            bmod: 0,
            amod: 0,
            dmod: to.surface.modulo(words),
            adat: 0,
            bdat: 0,
            lines: (rows * DEPTH) as u16,
            words: words as u16,
        }
    }
}

/// Dove sta il campo: lo schermo e la sua parola e riga d'angolo, e il dipinto sotto il campo,
/// solo il campo, a piani.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    /// Il buffer mostrato e quello su cui si disegna.
    pub front: Surface,
    /// Il buffer nascosto.
    pub back: Surface,
    /// Il dipinto sotto il campo, dall'angolo del campo.
    pub under: Surface,
    /// La parola e la riga dell'angolo del campo sullo schermo.
    pub corner: (usize, usize),
}

/// Le maschere della prima e dell'ultima parola di una cella della colonna `column`: le colonne
/// pari cominciano su una parola e finiscono a metà della terza, le dispari il contrario.
#[must_use]
pub const fn cell_masks(column: usize) -> (u16, u16) {
    if column % 2 == 0 { (0xFFFF, 0xFF00) } else { (0x00FF, 0xFFFF) }
}

/// Di quanti pixel si sposta un fiore nella colonna `column`.
#[must_use]
pub const fn cell_shift(column: usize) -> u16 {
    if column % 2 == 0 { 0 } else { 8 }
}

/// Copia una cella della colonna `column` da `from` a `to`: le due parole intere con A soltanto,
/// la mezza parola con la maschera. Costa 8 cicli del blitter per riga di un piano invece di 12.
fn copy_cell(from: Spot, to: Spot, column: usize, push: &mut impl FnMut(Blit)) {
    let whole = (0xFFFF, 0xFFFF);
    let (half, full) = if column % 2 == 0 { (2, 0) } else { (0, 1) };
    let mask = cell_masks(column);
    let mask = mask.0 & mask.1;
    let shift = |spot: Spot, by: usize| Spot { word: spot.word + by, ..spot };
    push(Blit::copy(shift(from, full), shift(to, full), CELL_WORDS - 1, SIDE, whole));
    push(Blit::copy(shift(from, half), shift(to, half), 1, SIDE, (mask, mask)));
}

/// Il quadrato `square` in una cella vuota della colonna `column`, in `to`, con il dipinto da
/// `under`: le due parole intere in un blit solo con C dal dipinto, tutta la cella e tutti i
/// piani; la mezza parola dal dipinto, poi il quadrato sopra con C dallo schermo, che lascia i
/// pixel della cella vicina. Il blitter lavora 3600 cicli per cella invece dei 4560 di un fiore.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "misure di una cella")]
fn square_cell(square: Square, under: Spot, to: Spot, column: usize, push: &mut impl FnMut(Blit)) {
    let (half, full) = if column % 2 == 0 { (2, 0) } else { (0, 1) };
    let mask = square.masks[column % 2];
    let shift = |spot: Spot, by: usize| Spot { word: spot.word + by, ..spot };
    let cookie = |a: u32, amod: usize, b: u32, bmod: usize, c: Spot, d: Spot, words: usize| Blit {
        con0: USE_A | USE_B | USE_C | USE_D | COOKIE,
        con1: 0,
        fwm: 0xFFFF,
        lwm: 0xFFFF,
        c: c.address(),
        b,
        a,
        d: d.address(),
        cmod: c.surface.modulo(words),
        bmod: (2 * bmod) as i16,
        amod: (2 * amod) as i16,
        dmod: d.surface.modulo(words),
        adat: 0,
        bdat: 0,
        lines: (SIDE * DEPTH) as u16,
        words: words as u16,
    };
    let whole = CELL_WORDS - 1;
    push(cookie(
        mask + 2 * full as u32,
        CELL_WORDS - whole,
        square.solid,
        SOLID_WORDS - whole,
        shift(under, full),
        shift(to, full),
        whole,
    ));
    let bits = cell_masks(column);
    let bits = bits.0 & bits.1;
    push(Blit::copy(shift(under, half), shift(to, half), 1, SIDE, (bits, bits)));
    push(cookie(
        mask + 2 * half as u32,
        CELL_WORDS - 1,
        square.solid,
        SOLID_WORDS - 1,
        shift(to, half),
        shift(to, half),
        1,
    ));
}

/// Da dove prendere una cella.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Il buffer mostrato ha già la cella com'è: si copia.
    Front,
    /// Si rifà: il dipinto, poi i fiori.
    Under,
}

/// Che cosa c'è sopra il dipinto nei due buffer, posto per posto (le celle del campo, le parti
/// dell'ema): da qui ogni disegno sa se il posto è già giusto, se l'altro buffer lo ha già da
/// copiare, o se va rifatto dal dipinto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Buffers<T: Copy + PartialEq, const N: usize> {
    /// Per buffer, che cosa c'è in ogni posto; `None` se c'è solo il dipinto o non si sa.
    pub shown: [[Option<T>; N]; 2],
}

impl<T: Copy + PartialEq, const N: usize> Buffers<T, N> {
    /// Due buffer di cui non si sa niente.
    pub const UNKNOWN: Self = Self { shown: [[None; N]; 2] };

    /// Un dipinto nuovo, scritto da capo in tutti e due i buffer: sopra non c'è più niente in
    /// nessuno dei due. Dimenticare solo il buffer che si ridisegna per primo non basta: l'altro
    /// direbbe di avere ancora le celle di prima, e il primo le copierebbe da lì, cioè il solo
    /// dipinto.
    pub fn repaint(&mut self) {
        self.shown = [[None; N]; 2];
    }

    /// Porta il posto `at` del buffer `back` a `want`: niente se c'è già, altrimenti da dove
    /// prenderlo, e lo segna.
    pub fn bring(&mut self, back: usize, at: usize, want: T) -> Option<Source> {
        let (back, front) = (back & 1, 1 - (back & 1));
        if self.shown[back].get(at).copied().flatten() == Some(want) {
            return None;
        }
        let source = if self.shown[front].get(at).copied().flatten() == Some(want) {
            Source::Front
        } else {
            Source::Under
        };
        if let Some(place) = self.shown[back].get_mut(at) {
            *place = Some(want);
        }
        Some(source)
    }
}

impl Field {
    /// La cella `index` nel buffer nascosto, con i blit che aggiunge `push`: copiata dal buffer
    /// mostrato, o rifatta dal dipinto con le immagini della pila `stack`, prese da `image`. Un
    /// quadrato in fondo alla pila si disegna insieme al dipinto.
    pub fn cell(
        &self,
        index: usize,
        stack: &Stack,
        source: Source,
        image: impl Fn(Sprite) -> Option<Image>,
        mut push: impl FnMut(Blit),
    ) {
        let (row, column) = (index / COLUMNS, index % COLUMNS);
        let word = Span::of(column).word;
        let at =
            |surface: Surface, (x, y): (usize, usize)| Spot { surface, word: x + word, y: y + row * SIDE };
        let target = at(self.back, self.corner);
        if source == Source::Front {
            copy_cell(at(self.front, self.corner), target, column, &mut push);
            return;
        }
        let mut layers = stack.layers().peekable();
        let square =
            layers.peek().filter(|layer| layer.dy == 0).and_then(|layer| match image(layer.sprite) {
                Some(Image::Square(square)) => Some(square),
                _ => None,
            });
        if let Some(square) = square {
            layers.next();
            square_cell(square, at(self.under, (0, 0)), target, column, &mut push);
        } else {
            copy_cell(at(self.under, (0, 0)), target, column, &mut push);
        }
        for layer in layers {
            let Some(Image::Cookie(image)) = image(layer.sprite) else {
                continue;
            };
            // Le righe della cella che lo sprite copre, e la prima delle sue.
            let dy = isize::from(layer.dy);
            let top = dy.max(0).cast_unsigned();
            let bottom = (SIDE.cast_signed() + dy).min(SIDE.cast_signed()).max(0).cast_unsigned();
            if bottom <= top {
                continue;
            }
            let first = (top.cast_signed() - dy).cast_unsigned();
            let to = Spot { y: target.y + top, ..target };
            push(Blit::cookie(&image, first, bottom - top, to, cell_shift(column)));
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::items_after_statements,
    clippy::large_stack_arrays,
    clippy::needless_range_loop,
    reason = "prove su misure piccole e note"
)]
pub mod model {
    //! Il blitter come lo descrive l'Hardware Reference Manual, quanto basta alle prove: le
    //! maschere su A prima dello spostamento, i bit spostati dalla parola prima dello stesso
    //! canale, i moduli alla fine di ogni riga.

    use super::{Blit, DEPTH, Surface, USE_A, USE_B, USE_C};

    fn read(memory: &[u8], at: u32) -> u16 {
        let at = at as usize;
        u16::from_be_bytes([memory[at], memory[at + 1]])
    }

    /// Fa il blit `blit` nella memoria `memory`, con gli indirizzi come indici.
    pub fn run(blit: &Blit, memory: &mut [u8]) {
        let (ash, bsh) = (u32::from(blit.con0 >> 12), u32::from(blit.con1 >> 12));
        let (mut a, mut b, mut c, mut d) = (blit.a, blit.b, blit.c, blit.d);
        let (mut a_old, mut b_old) = (u32::from(blit.adat), u32::from(blit.bdat));
        let step = |pointer: &mut u32, modulo: i16| *pointer = pointer.wrapping_add_signed(i32::from(modulo));
        for _ in 0..blit.lines {
            for word in 0..blit.words {
                let mut a_new = if blit.con0 & USE_A != 0 { read(memory, a) } else { blit.adat };
                if word == 0 {
                    a_new &= blit.fwm;
                }
                if word + 1 == blit.words {
                    a_new &= blit.lwm;
                }
                let a_word = ((a_old << 16 | u32::from(a_new)) >> ash) as u16;
                a_old = u32::from(a_new);
                let b_new = if blit.con0 & USE_B != 0 { read(memory, b) } else { blit.bdat };
                let b_word = ((b_old << 16 | u32::from(b_new)) >> bsh) as u16;
                b_old = u32::from(b_new);
                let c_word = if blit.con0 & USE_C != 0 { read(memory, c) } else { 0 };
                let minterm = blit.con0 & 0xFF;
                let mut out = 0_u16;
                for bit in 0..16 {
                    let index = (a_word >> bit & 1) << 2 | (b_word >> bit & 1) << 1 | c_word >> bit & 1;
                    out |= (minterm >> index & 1) << bit;
                }
                memory[d as usize..d as usize + 2].copy_from_slice(&out.to_be_bytes());
                for pointer in [&mut a, &mut b, &mut c, &mut d] {
                    *pointer += 2;
                }
            }
            step(&mut a, blit.amod);
            step(&mut b, blit.bmod);
            step(&mut c, blit.cmod);
            step(&mut d, blit.dmod);
        }
    }

    /// Il colore del pixel (`x`, `y`) di `surface`.
    #[must_use]
    pub fn pixel(memory: &[u8], surface: Surface, x: usize, y: usize) -> u8 {
        (0..DEPTH).fold(0, |colour, plane| {
            let at = surface.at(x / 16, y) + plane as u32 * u32::from(surface.row_bytes);
            colour | u8::from(read(memory, at) >> (15 - x % 16) & 1 == 1) << plane
        })
    }

    /// Scrive il pixel (`x`, `y`) di `surface`.
    pub fn put(memory: &mut [u8], surface: Surface, (x, y): (usize, usize), colour: u8) {
        for plane in 0..DEPTH {
            let at = (surface.at(x / 16, y) + plane as u32 * u32::from(surface.row_bytes)) as usize;
            let mut word = u16::from_be_bytes([memory[at], memory[at + 1]]);
            let bit = 0x8000 >> (x % 16);
            if colour >> plane & 1 == 1 {
                word |= bit;
            } else {
                word &= !bit;
            }
            memory[at..at + 2].copy_from_slice(&word.to_be_bytes());
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::items_after_statements,
    clippy::large_stack_arrays,
    clippy::needless_range_loop,
    reason = "prove su misure piccole e note"
)]
mod tests {
    use super::model::{pixel, put, run};
    use super::*;
    use crate::field::{self, ROWS};
    use crate::look::{CELL, FIELD, Frame, Placed};

    const SCREEN: Surface = Surface { base: 0, row_bytes: 80 };
    const OTHER: Surface = Surface { base: 80 * 6 * 512, row_bytes: 80 };
    const UNDER: Surface = Surface { base: 2 * 80 * 6 * 512, row_bytes: 30 };
    const COOKIES: u32 = 2 * 80 * 6 * 512 + 30 * 6 * 480;

    fn memory() -> Vec<u8> {
        vec![0; COOKIES as usize + 64 * 1024]
    }

    /// Un fiore di prova: un disco con i colori che cambiano, trasparente fuori.
    fn flower(seed: u8) -> Vec<u8> {
        (0..SIDE * SIDE)
            .map(|at| {
                let (x, y) = ((at % SIDE) as i32 - 20, (at / SIDE) as i32 - 21);
                if x * x + y * y < 18 * 18 { (seed + (at % 7) as u8) % 64 } else { CLEAR }
            })
            .collect()
    }

    fn cookie_at(memory: &mut [u8], at: u32, pixels: &[u8], map: Option<&[u8; 256]>) -> Cookie {
        let bytes = Cookie::bytes(CELL_WORDS, SIDE);
        let (image, mask) = memory[at as usize..at as usize + 2 * bytes].split_at_mut(bytes);
        Cookie::build(image, mask, (pixels, SIDE), (SIDE, SIDE), CELL_WORDS, map);
        Cookie { image: at, mask: at + bytes as u32, words: CELL_WORDS as u16, rows: SIDE as u16 }
    }

    fn painting(x: usize, y: usize) -> u8 {
        ((x * 7 + y * 13) % 64) as u8
    }

    /// Il tono chiaro del fiore del posto `place`, tra i colori dei fiori.
    fn tone(place: u8) -> u8 {
        3 + place * 3
    }

    /// I quadrati dei sei posti in `memory` da `at`: le due maschere, poi i colori pieni.
    fn squares_at(memory: &mut [u8], at: u32) -> Vec<Square> {
        let (mask, solid) = (Square::MASK_BYTES as u32, Square::SOLID_BYTES as u32);
        for (index, shift) in [0, 8].into_iter().enumerate() {
            let from = (at + index as u32 * mask) as usize;
            Square::mask(&mut memory[from..from + mask as usize], shift);
        }
        (0..6_u8)
            .map(|place| {
                let from = at + 2 * mask + u32::from(place) * solid;
                Square::solid(&mut memory[from as usize..(from + solid) as usize], tone(place));
                Square { masks: [at, at + mask], solid: from }
            })
            .collect()
    }

    fn field() -> Field {
        Field { front: OTHER, back: SCREEN, under: UNDER, corner: (8, 16) }
    }

    #[test]
    fn a_cookie_keeps_its_pixels_and_masks_the_clear_ones() {
        let mut memory = memory();
        let pixels = flower(5);
        let image = cookie_at(&mut memory, COOKIES, &pixels, None);
        let surface = Surface { base: image.image, row_bytes: 6 };
        let masks = Surface { base: image.mask, row_bytes: 6 };
        for y in 0..SIDE {
            for x in 0..48 {
                let want = if x < SIDE { pixels[y * SIDE + x] } else { CLEAR };
                let (colour, masked) = (pixel(&memory, surface, x, y), pixel(&memory, masks, x, y));
                if want == CLEAR {
                    assert_eq!(masked, 0, "({x}, {y})");
                } else {
                    assert_eq!((colour, masked), (want, 63), "({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn a_copy_moves_every_plane_and_leaves_the_neighbours() {
        let mut memory = memory();
        for y in 0..60 {
            for x in 0..96 {
                put(&mut memory, OTHER, (x, y), painting(x, y));
                put(&mut memory, SCREEN, (x, y), 63 - painting(x, y));
            }
        }
        let blit = Blit::copy(
            Spot { surface: OTHER, word: 2, y: 3 },
            Spot { surface: SCREEN, word: 2, y: 3 },
            3,
            40,
            cell_masks(1),
        );
        run(&blit, &mut memory);
        for y in 0..60 {
            for x in 0..96 {
                let inside = (40..80).contains(&x) && (3..43).contains(&y);
                let want = if inside { painting(x, y) } else { 63 - painting(x, y) };
                assert_eq!(pixel(&memory, SCREEN, x, y), want, "({x}, {y})");
            }
        }
    }

    #[test]
    fn a_copy_of_whole_words_reads_only_a_and_moves_the_rectangle() {
        let mut memory = memory();
        for y in 0..60 {
            for x in 0..96 {
                put(&mut memory, OTHER, (x, y), painting(x, y));
                put(&mut memory, SCREEN, (x, y), 63 - painting(x, y));
            }
        }
        let blit = Blit::copy(
            Spot { surface: OTHER, word: 1, y: 0 },
            Spot { surface: SCREEN, word: 2, y: 5 },
            3,
            20,
            (0xFFFF, 0xFFFF),
        );
        assert_eq!(blit.con0 & (USE_B | USE_C), 0, "né B né C");
        run(&blit, &mut memory);
        for y in 0..60 {
            for x in 0..96 {
                let inside = (32..80).contains(&x) && (5..25).contains(&y);
                let want = if inside { painting(x - 16, y - 5) } else { 63 - painting(x, y) };
                assert_eq!(pixel(&memory, SCREEN, x, y), want, "({x}, {y})");
            }
        }
    }

    /// Il campo com'era composto in chunky prima del blitter: il dipinto, poi i fiori.
    fn reference(stacks: &[Stack; field::CELLS], images: &[Vec<u8>]) -> Vec<u8> {
        let background: Vec<u8> = (0..field::WIDTH * field::HEIGHT)
            .map(|at| painting(at % field::WIDTH, at / field::WIDTH))
            .collect();
        let mut composed = field::Field { pixels: [0; field::WIDTH * field::HEIGHT] };
        struct Images<'a>(&'a [Vec<u8>]);
        impl field::Art for Images<'_> {
            fn tile(&self, sprite: Sprite) -> Option<field::Tile<'_>> {
                match sprite {
                    Sprite::Blossom { place, .. } => Some(field::Tile::Pixels {
                        pixels: &self.0[usize::from(place)],
                        stride: SIDE,
                        map: None,
                    }),
                    Sprite::Outline { place } => Some(field::Tile::Outline(tone(place))),
                    _ => None,
                }
            }
        }
        for (index, stack) in stacks.iter().enumerate() {
            composed.compose(index, stack, &background, field::WIDTH, &Images(images));
        }
        composed.pixels.to_vec()
    }

    #[test]
    fn after_a_new_painting_a_cell_that_was_in_both_buffers_is_redrawn_not_copied() {
        // Il fiore in fondo al campo c'era nei due buffer prima del cambio di stagione.
        let mut buffers = Buffers::<u8, 4>::UNKNOWN;
        assert_eq!(buffers.bring(0, 3, 7), Some(Source::Under));
        assert_eq!(buffers.bring(1, 3, 7), Some(Source::Front));
        assert_eq!(buffers.bring(1, 3, 7), None, "già giusto");
        // Il dipinto nuovo è scritto in tutti e due i buffer: il primo che si ridisegna non può
        // copiare dall'altro, che ha solo il dipinto.
        buffers.repaint();
        assert_eq!(buffers.bring(0, 3, 7), Some(Source::Under));
        assert_eq!(buffers.bring(1, 3, 7), Some(Source::Front), "l'altro copia il buffer rifatto");
        assert_eq!(buffers.bring(5, 9, 7), Some(Source::Under), "fuori dai posti non si segna");
    }

    #[test]
    fn cells_drawn_by_the_blitter_match_the_chunky_field() {
        let mut memory = memory();
        let field = field();
        for y in 0..field::HEIGHT {
            for x in 0..field::WIDTH {
                put(&mut memory, UNDER, (x, y), painting(x, y));
            }
        }
        // Lo schermo sporco, anche fuori dal campo: fuori deve restare com'è.
        for y in 0..512 {
            for x in 0..640 {
                put(&mut memory, SCREEN, (x, y), ((x + y) % 61) as u8);
            }
        }
        let images: Vec<Vec<u8>> = (0..6).map(|seed| flower(seed * 9)).collect();
        let bytes = 2 * Cookie::bytes(CELL_WORDS, SIDE) as u32;
        let cookies: Vec<Cookie> = images
            .iter()
            .enumerate()
            .map(|(at, pixels)| cookie_at(&mut memory, COOKIES + at as u32 * bytes, pixels, None))
            .collect();
        let squares = squares_at(&mut memory, COOKIES + 6 * bytes);
        // Fiori posati, fiori a metà tra due celle e due fiori nella stessa cella, in ogni colonna;
        // un quadrato tra due fiori posati, e uno sotto un fiore che cade.
        let mut placed = Vec::new();
        for column in 0..COLUMNS as i16 {
            let place = (column % 6) as u8;
            let sprite = Sprite::Blossom { place, frame: Frame::Open };
            let x = FIELD.x + column * CELL;
            placed.push(Placed { sprite, x, y: FIELD.y + 11 * CELL, skip: 0 });
            let square = Sprite::Outline { place: (place + 2) % 6 };
            placed.push(Placed { sprite: square, x, y: FIELD.y + 10 * CELL, skip: 0 });
            placed.push(Placed { sprite: square, x, y: FIELD.y + 7 * CELL, skip: 0 });
            // Quadrati e fiori alternati nella stessa riga: la mezza parola in comune resta giusta.
            let neighbour = if column % 2 == 0 { square } else { sprite };
            placed.push(Placed { sprite: neighbour, x, y: FIELD.y + 5 * CELL, skip: 0 });
            placed.push(Placed { sprite, x, y: FIELD.y + 6 * CELL + 9, skip: 0 });
            placed.push(Placed { sprite, x, y: FIELD.y + 3 * CELL + 7 + column, skip: 0 });
            let other = Sprite::Blossom { place: (place + 1) % 6, frame: Frame::Open };
            placed.push(Placed { sprite: other, x, y: FIELD.y + 3 * CELL + 30, skip: 0 });
            placed.push(Placed { sprite: other, x, y: FIELD.y - 25, skip: 0 });
        }
        let stacks = field::stacks(&placed);
        let cookie = |sprite: Sprite| match sprite {
            Sprite::Blossom { place, .. } => Some(Image::Cookie(cookies[usize::from(place)])),
            Sprite::Outline { place } => Some(Image::Square(squares[usize::from(place)])),
            _ => None,
        };
        for (index, stack) in stacks.iter().enumerate() {
            field.cell(index, stack, Source::Under, cookie, |blit| run(&blit, &mut memory));
        }
        let want = reference(&stacks, &images);
        for y in 0..512 {
            for x in 0..640 {
                let inside = (128..128 + field::WIDTH).contains(&x) && (16..16 + field::HEIGHT).contains(&y);
                let expected =
                    if inside { want[(y - 16) * field::WIDTH + x - 128] } else { ((x + y) % 61) as u8 };
                assert_eq!(pixel(&memory, SCREEN, x, y), expected, "({x}, {y})");
            }
        }
        // E copiate dall'altro buffer, uguali.
        let copied = Field { front: SCREEN, back: OTHER, ..field };
        for index in 0..ROWS * COLUMNS {
            copied.cell(index, &stacks[index], Source::Front, cookie, |blit| run(&blit, &mut memory));
        }
        for y in 16..16 + field::HEIGHT {
            for x in 128..128 + field::WIDTH {
                assert_eq!(
                    pixel(&memory, OTHER, x, y),
                    want[(y - 16) * field::WIDTH + x - 128],
                    "({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn a_map_recolours_a_cookie() {
        let mut memory = memory();
        let mut map = [0_u8; 256];
        for (index, slot) in map.iter_mut().enumerate() {
            *slot = (63 - index % 64) as u8;
        }
        let pixels = flower(3);
        let image = cookie_at(&mut memory, COOKIES, &pixels, Some(&map));
        let surface = Surface { base: image.image, row_bytes: 6 };
        assert_eq!(pixel(&memory, surface, 20, 21), 63 - pixels[21 * SIDE + 20]);
    }

    #[test]
    fn a_square_takes_three_blits_and_the_whole_words_read_the_painting() {
        let field = field();
        let square = Square { masks: [0x1000, 0x2000], solid: 0x3000 };
        let stack = field::stacks(&[Placed {
            sprite: Sprite::Outline { place: 1 },
            x: FIELD.x + CELL,
            y: FIELD.y,
            skip: 0,
        }]);
        let mut blits = Vec::new();
        field.cell(1, &stack[1], Source::Under, |_| Some(Image::Square(square)), |blit| blits.push(blit));
        assert_eq!(blits.len(), 3);
        assert_eq!((blits[0].c, blits[0].words), (UNDER.at(3, 0), 2), "C dal dipinto, parole 1 e 2");
        assert_eq!((blits[0].a, blits[0].b), (0x2002, 0x3000), "la maschera delle colonne dispari");
        assert_eq!((blits[2].c, blits[2].d, blits[2].words), (blits[2].d, SCREEN.at(10, 16), 1));
    }

    #[test]
    fn a_sprite_without_an_image_leaves_the_painting() {
        let field = field();
        let stack = field::stacks(&[Placed { sprite: Sprite::Frost, x: FIELD.x, y: FIELD.y, skip: 0 }]);
        let mut blits = Vec::new();
        field.cell(0, &stack[0], Source::Under, |_| None, |blit| blits.push(blit));
        assert_eq!(blits.len(), 2, "solo il dipinto, parole intere e mezza parola");
        assert!(blits.iter().all(|blit| blit.con0 & 0xFF == COPY || blit.a == 0));
    }
}
