//! Il campo cella per cella: che cosa c'è in ogni cella, e il campo composto in memoria nostra.
//!
//! Disegnare i fiori con `BltMaskBitMapRastPort` costava più di un millisecondo a fiore sul 68030
//! della macchina di riferimento: con 8 bitplane il chipset lascia poco spazio sul bus della Chip
//! RAM, e la funzione fa più passate per piano. Così la CPU compone il campo in Fast RAM, dal
//! dipinto e dalle tavole che stanno lì, e scrive in Chip RAM solo le celle cambiate dall'ultima
//! volta che si è disegnato in quel buffer.
//!
//! Le celle sono di 20 pixel, quindi non stanno su una parola: la riga di una cella in un piano
//! sta sempre in una parola lunga che comincia su una parola, spostata di 0, 4, 8 o 12 bit
//! ([`Span`]). Il campo intero si tiene composto in una [`Image`], larga 8 parole: per scrivere
//! una cella si copiano le sue due parole per riga e per piano. I bit delle celle vicine che
//! finiscono nelle stesse parole sono quelli di adesso: se la vicina è cambiata si riscrive anche
//! lei, se no in quel buffer c'è già la stessa cosa.
//!
//! Che cosa disegnare in una cella resta astratto ([`Stack`], [`Art`]): con gli sprite
//! dell'hardware qui restano solo i fiori posati, e quelli che il vento porta via, nei colori
//! dello sboccio.

use crate::look::{CELL, FIELD, Frame, OUTLINE, Placed, Sprite};

/// Le colonne e le righe visibili del campo.
pub const COLUMNS: usize = 6;
/// Le righe visibili.
pub const ROWS: usize = 12;
/// Le celle visibili, dall'alto, riga per riga.
pub const CELLS: usize = COLUMNS * ROWS;
/// I piani.
pub const PLANES: usize = 8;
/// Il lato di una cella, in pixel.
pub const SIDE: usize = CELL as usize;
/// Le righe del campo.
pub const HEIGHT: usize = ROWS * SIDE;
/// Le parole di una riga del campo in un piano: 120 pixel stanno in 8 parole.
pub const WORDS: usize = (COLUMNS * SIDE).div_ceil(16);

/// Uno sprite in una cella: `dy` righe più in basso della cima della cella, anche negative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layer {
    /// Che cosa.
    pub sprite: Sprite,
    /// Dove, rispetto alla cima della cella: da −19 a 19.
    pub dy: i8,
}

/// Gli sprite di una cella, dal basso verso l'alto: al massimo un fiore posato o una sagoma, e
/// i due fiori della coppia che scende.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stack {
    layers: [Option<Layer>; 3],
}

impl Stack {
    /// Una cella vuota.
    pub const EMPTY: Self = Self { layers: [None; 3] };

    fn push(&mut self, layer: Layer) {
        if let Some(slot) = self.layers.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(layer);
        }
    }

    /// Gli sprite, nell'ordine in cui si disegnano.
    pub fn layers(&self) -> impl Iterator<Item = Layer> + '_ {
        self.layers.iter().flatten().copied()
    }

    /// Vero se nella cella c'è un fiore portato via dal vento, nei colori dello sboccio.
    #[must_use]
    pub fn is_blown(&self) -> bool {
        self.layers().any(|layer| matches!(layer.sprite, Sprite::Blown { .. }))
    }

    /// La stessa cella con i fiori portati via ancora fermi e nei loro colori: finché i colori
    /// dello sboccio non sono pronti.
    #[must_use]
    pub fn unblown(mut self) -> Self {
        for layer in self.layers.iter_mut().flatten() {
            layer.sprite = match layer.sprite {
                Sprite::Blown { place: Some(place) } => Sprite::Blossom { place, frame: Frame::Open },
                Sprite::Blown { place: None } => Sprite::Frost,
                sprite => sprite,
            };
        }
        self
    }
}

/// Che cosa c'è in ogni cella visibile, dagli sprite del fotogramma: quelli fuori dal campo,
/// come le anteprime dell'ema, non contano.
#[must_use]
pub fn stacks(sprites: &[Placed]) -> [Stack; CELLS] {
    let mut stacks = [Stack::EMPTY; CELLS];
    for placed in sprites {
        let column = placed.x - FIELD.x;
        if !(0..FIELD.width).contains(&column) || column % CELL != 0 {
            continue;
        }
        let column = usize::try_from(column / CELL).unwrap_or(0);
        // La cima vera dello sprite, prima del taglio sopra il campo.
        let top = placed.y - placed.skip - FIELD.y;
        for row in [top.div_euclid(CELL), top.div_euclid(CELL) + 1] {
            let dy = top - row * CELL;
            let Ok(row) = usize::try_from(row) else {
                continue;
            };
            if row < ROWS && dy > -CELL && dy < CELL {
                let dy = i8::try_from(dy).unwrap_or(0);
                stacks[row * COLUMNS + column].push(Layer { sprite: placed.sprite, dy });
            }
        }
    }
    stacks
}

/// Dove sta la riga di una cella nelle parole del campo: la prima parola e di quanti bit è
/// spostata la cella nella parola lunga che comincia lì.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    /// La prima parola, da sinistra.
    pub word: usize,
    /// I bit a sinistra della cella nella parola lunga.
    pub shift: u32,
}

impl Span {
    /// La colonna `column` del campo.
    #[must_use]
    pub const fn of(column: usize) -> Self {
        let x = column * SIDE;
        #[allow(clippy::cast_possible_truncation, reason = "meno di 16")]
        let shift = (x % 16) as u32;
        Self { word: x / 16, shift }
    }

    /// I bit della cella nella parola lunga.
    #[must_use]
    pub const fn mask(self) -> u32 {
        CELL_BITS >> self.shift
    }
}

/// I bit di una riga di cella, allineati a sinistra in una parola lunga.
const CELL_BITS: u32 = !(u32::MAX >> SIDE);
/// Il lato di una cella, in bit di una parola lunga.
pub const SIDE_BITS: u32 = CELL.cast_unsigned() as u32;

/// Dove stanno in Fast RAM le righe di uno sprite: piani grezzi a parole big-endian, come nei
/// file `.planes`, con la maschera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source<'a> {
    /// I byte della tavola.
    pub data: &'a [u8],
    /// Da un piano al successivo.
    pub plane_stride: usize,
    /// Da una riga alla successiva.
    pub row_stride: usize,
    /// Il primo byte della prima riga dello sprite dentro un piano.
    pub start: usize,
    /// Il primo bit dello sprite in quel byte, da sinistra.
    pub bit: u32,
    /// Dove comincia la maschera, come se fosse un piano in più.
    pub mask: usize,
    /// La larghezza e l'altezza dello sprite, al massimo una cella.
    pub size: (u32, usize),
}

impl Source<'_> {
    /// I bit di una riga a partire da `at`, allineati a sinistra; zero oltre la tavola.
    fn bits(&self, at: usize) -> u32 {
        let byte = |offset: usize| self.data.get(at + offset).copied().map_or(0, u32::from);
        let long = byte(0) << 24 | byte(1) << 16 | byte(2) << 8 | byte(3);
        (long << self.bit) & !(u32::MAX >> self.size.0.min(SIDE_BITS))
    }
}

/// Quattro bit, il primo a sinistra, sparsi in quattro byte: il bit più basso di ciascuno.
const SPREAD: [u32; 16] = {
    let mut table = [0; 16];
    let mut nibble = 0;
    while nibble < 16 {
        let mut bit = 0;
        while bit < 4 {
            if nibble >> (3 - bit) & 1 == 1 {
                table[nibble] |= 1 << (8 * (3 - bit));
            }
            bit += 1;
        }
        nibble += 1;
    }
    table
};

/// Uno sprite pronto da comporre: per ogni riga la maschera e gli 8 piani, già tagliati dalla
/// maschera, una parola lunga ciascuno allineata a sinistra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    masks: [u32; SIDE],
    rows: [[u32; PLANES]; SIDE],
}

impl Tile {
    /// Uno sprite vuoto.
    pub const EMPTY: Self = Self { masks: [0; SIDE], rows: [[0; PLANES]; SIDE] };

    /// Ritaglia lo sprite dalla sua tavola.
    #[must_use]
    pub fn cut(source: &Source) -> Self {
        let mut tile = Self::EMPTY;
        let rows = tile.masks.iter_mut().zip(&mut tile.rows).take(source.size.1);
        for (row, (mask, planes)) in rows.enumerate() {
            let offset = source.start + row * source.row_stride;
            *mask = source.bits(source.mask + offset);
            for (plane, bits) in planes.iter_mut().enumerate() {
                *bits = source.bits(plane * source.plane_stride + offset) & *mask;
            }
        }
        tile
    }

    /// I colori dei pixel, riga per riga; 0 dove non si vede. Quattro pixel alla volta, piano
    /// per piano, con [`SPREAD`]: pixel per pixel costava 200 ms sul 68030 a ogni stagione.
    #[must_use]
    pub fn colours(&self) -> [[u8; SIDE]; SIDE] {
        let mut colours = [[0; SIDE]; SIDE];
        for ((pixels, &mask), planes) in colours.iter_mut().zip(&self.masks).zip(&self.rows) {
            let mut quads = [0_u32; SIDE / 4];
            for (plane, &bits) in planes.iter().enumerate() {
                let mut bits = bits & mask;
                for quad in &mut quads {
                    bits = bits.rotate_left(4);
                    *quad |= SPREAD[(bits & 15) as usize] << plane;
                }
            }
            for (four, quad) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(quads) {
                *four = quad.to_be_bytes();
            }
        }
        colours
    }

    /// Il quadrato di dove atterrerà un fiore ([`OUTLINE`]), nel colore `colour`.
    #[must_use]
    pub fn outline(colour: u8) -> Self {
        let mut tile = Self { masks: OUTLINE, rows: [[0; PLANES]; SIDE] };
        for (planes, row) in tile.rows.iter_mut().zip(OUTLINE) {
            for (plane, bits) in planes.iter_mut().enumerate() {
                if colour >> plane & 1 == 1 {
                    *bits = row;
                }
            }
        }
        tile
    }

    /// Lo stesso sprite con i colori cambiati, da e a, per tutti i pixel di un colore insieme,
    /// piano per piano: i colori che non ci sono diventano 0. Pixel per pixel, come
    /// [`Tile::recoloured`], costava qualche millisecondo a fiore sul 68030, e lo sboccio lo fa nel
    /// fotogramma in cui comincia.
    #[must_use]
    pub fn mapped(&self, pairs: &[(u8, u8)]) -> Self {
        let mut tile = Self { masks: self.masks, rows: [[0; PLANES]; SIDE] };
        for ((planes, &mask), source) in tile.rows.iter_mut().zip(&self.masks).zip(&self.rows) {
            if mask == 0 {
                continue;
            }
            for &(from, to) in pairs {
                let mut hit = mask;
                for (plane, &bits) in source.iter().enumerate() {
                    hit &= if from >> plane & 1 == 1 { bits } else { !bits };
                }
                if hit == 0 {
                    continue;
                }
                for (plane, bits) in planes.iter_mut().enumerate() {
                    if to >> plane & 1 == 1 {
                        *bits |= hit;
                    }
                }
            }
        }
        tile
    }

    /// Lo stesso sprite con i colori cambiati da `recolour`, pixel per pixel.
    #[must_use]
    pub fn recoloured(&self, recolour: impl Fn(u8) -> u8) -> Self {
        let mut tile = Self { masks: self.masks, rows: [[0; PLANES]; SIDE] };
        for (row, planes) in tile.rows.iter_mut().enumerate() {
            for bit in (0..SIDE).map(|x| 1_u32 << (31 - x)).filter(|bit| self.masks[row] & bit != 0) {
                let colour = (0..PLANES)
                    .filter(|&plane| self.rows[row][plane] & bit != 0)
                    .fold(0_u8, |colour, plane| colour | 1 << plane);
                let colour = recolour(colour);
                for (plane, bits) in planes.iter_mut().enumerate() {
                    if colour >> plane & 1 == 1 {
                        *bits |= bit;
                    }
                }
            }
        }
        tile
    }
}

/// Le tavole degli sprite.
pub trait Art {
    /// Lo sprite pronto, se c'è.
    fn tile(&self, sprite: Sprite) -> Option<&Tile>;
}

/// Un rettangolo dello schermo a piani, largo `W` parole e alto `H` righe: riga per riga, gli 8
/// piani uno dopo l'altro. Le righe dei piani di una stessa riga stanno vicine: chi compone le
/// legge di fila.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Image<const W: usize, const H: usize> {
    /// Le parole, riga per riga e piano per piano.
    pub rows: [[[u16; W]; PLANES]; H],
}

/// Il campo: 8 parole per 240 righe.
pub type Field = Image<WORDS, HEIGHT>;

/// Due parole vicine come una parola lunga.
#[must_use]
pub fn long<const W: usize>(words: &[u16; W], word: usize) -> u32 {
    u32::from(words[word]) << 16 | u32::from(words[word + 1])
}

/// Scrive una parola lunga in due parole vicine.
#[allow(clippy::cast_possible_truncation, reason = "le due metà della parola lunga")]
fn set_long<const W: usize>(words: &mut [u16; W], word: usize, value: u32) {
    words[word] = (value >> 16) as u16;
    words[word + 1] = value as u16;
}

impl<const W: usize, const H: usize> Image<W, H> {
    /// La parola lunga che comincia alla parola `word` della riga `y` del piano `plane`.
    #[must_use]
    pub fn long(&self, plane: usize, y: usize, word: usize) -> u32 {
        long(&self.rows[y][plane], word)
    }

    /// Conta i pixel di ogni colore nei primi `width` pixel di una riga ogni `step`, sommandoli a
    /// `counts`.
    pub fn histogram(&self, step: usize, width: usize, counts: &mut [u32; 256]) {
        for planes in self.rows.iter().step_by(step.max(1)) {
            for x in 0..width.min(W * 16) {
                let (word, shift) = (x / 16, 15 - x % 16);
                let colour = planes.iter().enumerate().fold(0, |colour, (plane, words)| {
                    colour | usize::from(words[word] >> shift & 1) << plane
                });
                counts[colour] += 1;
            }
        }
    }

    /// Mette lo sprite con l'angolo in (`x`, `y`). La riga dello sprite deve stare in una parola
    /// lunga: `x % 16` più la sua larghezza al massimo 32. Le righe sotto l'immagine si perdono.
    pub fn place(&mut self, tile: &Tile, x: usize, y: usize) {
        let (word, shift) = (x / 16, u32::try_from(x % 16).unwrap_or(0));
        let rows = self.rows.iter_mut().skip(y).zip(tile.masks.iter().zip(&tile.rows));
        for (planes, (mask, bits)) in rows {
            let over = mask >> shift;
            for (words, bits) in planes.iter_mut().zip(bits) {
                set_long(words, word, (long(words, word) & !over) | (bits >> shift));
            }
        }
    }
}

impl Field {
    /// Compone la cella `index`: sopra il dipinto `background`, gli sprite della pila. Tocca solo
    /// i bit della cella.
    pub fn compose(&mut self, index: usize, stack: &Stack, background: &Self, art: &impl Art) {
        let (row, column) = (index / COLUMNS, index % COLUMNS);
        let Span { word, shift } = Span::of(column);
        let cell = Span::of(column).mask();
        // Prima gli sprite fusi in uno, già spostati sui bit della cella.
        let mut masks = [0_u32; SIDE];
        let mut sprites = [[0_u32; PLANES]; SIDE];
        for layer in stack.layers() {
            let Some(tile) = art.tile(layer.sprite) else {
                continue;
            };
            let skip = usize::try_from(-i32::from(layer.dy)).unwrap_or(0);
            let start = usize::try_from(layer.dy).unwrap_or(0);
            let lines = masks[start..].iter_mut().zip(&mut sprites[start..]);
            for ((mask, bits), (source, planes)) in
                lines.zip(tile.masks[skip..].iter().zip(&tile.rows[skip..]))
            {
                let over = source >> shift;
                *mask |= over;
                for (bits, plane) in bits.iter_mut().zip(planes) {
                    *bits = (*bits & !over) | (plane >> shift);
                }
            }
        }
        // Poi riga per riga: fuori dalla cella quello che c'era, dentro il dipinto dove gli sprite
        // non coprono, e gli sprite.
        let lines = row * SIDE..(row + 1) * SIDE;
        let rows = self.rows[lines.clone()].iter_mut().zip(&background.rows[lines]);
        for ((planes, under), (mask, bits)) in rows.zip(masks.iter().zip(&sprites)) {
            let shown = cell & !mask;
            for ((words, under), bits) in planes.iter_mut().zip(under).zip(bits) {
                set_long(words, word, (long(words, word) & !cell) | (long(under, word) & shown) | bits);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN: Sprite = Sprite::Blossom { place: 1, frame: Frame::Open };

    fn at(column: i16, y: i16, skip: i16) -> Placed {
        Placed { sprite: OPEN, x: FIELD.x + column * CELL, y, skip }
    }

    #[test]
    fn a_settled_blossom_fills_its_cell() {
        let stacks = stacks(&[at(2, FIELD.y + 3 * CELL, 0)]);
        assert_eq!(stacks[3 * COLUMNS + 2].layers().collect::<Vec<_>>(), [Layer { sprite: OPEN, dy: 0 }]);
        assert_eq!(stacks.iter().filter(|stack| **stack != Stack::EMPTY).count(), 1);
    }

    #[test]
    fn a_falling_blossom_touches_two_cells() {
        let stacks = stacks(&[at(0, FIELD.y + 5 * CELL + 6, 0)]);
        assert_eq!(stacks[5 * COLUMNS].layers().next(), Some(Layer { sprite: OPEN, dy: 6 }));
        assert_eq!(stacks[6 * COLUMNS].layers().next(), Some(Layer { sprite: OPEN, dy: -14 }));
    }

    #[test]
    fn a_blossom_cut_above_the_field_keeps_its_true_top() {
        // Dodici righe sopra il campo: se ne vedono otto nella prima cella.
        let stacks = stacks(&[at(4, FIELD.y, 12)]);
        assert_eq!(stacks[4].layers().next(), Some(Layer { sprite: OPEN, dy: -12 }));
        assert_eq!(stacks.iter().filter(|stack| **stack != Stack::EMPTY).count(), 1);
    }

    #[test]
    fn sprites_outside_the_field_do_not_count() {
        let ema = Placed { sprite: OPEN, x: 205, y: 26, skip: 0 };
        let between = Placed { sprite: OPEN, x: FIELD.x + 3, y: FIELD.y, skip: 0 };
        let below = at(0, FIELD.y + FIELD.height, 0);
        assert!(stacks(&[ema, between, below]).iter().all(|stack| *stack == Stack::EMPTY));
    }

    #[test]
    fn a_cell_takes_at_most_three_layers() {
        let mut stack = Stack::EMPTY;
        for dy in 0..5 {
            stack.push(Layer { sprite: OPEN, dy });
        }
        assert_eq!(stack.layers().count(), 3);
    }

    #[test]
    fn every_cell_row_fits_in_a_long_word_starting_on_a_word() {
        assert_eq!(WORDS, 8);
        let spans: Vec<(usize, u32)> =
            (0..COLUMNS).map(|column| (Span::of(column).word, Span::of(column).shift)).collect();
        assert_eq!(spans, [(0, 0), (1, 4), (2, 8), (3, 12), (5, 0), (6, 4)]);
        assert_eq!(Span::of(0).mask(), 0xFFFF_F000);
        assert_eq!(Span::of(3).mask(), 0x000F_FFFF);
        assert!(spans.iter().all(|(word, _)| word + 1 < WORDS));
    }

    /// Una tavola di prova di due celle, larga 40 pixel: nella seconda cella un fiore pieno nella
    /// metà sinistra dalla quarta riga, con i pixel accesi nei piani pari.
    const STRIDE: usize = 6;
    const PLANE: usize = STRIDE * SIDE;

    fn half_blossom() -> [u8; 9 * PLANE] {
        let mut data = [0; 9 * PLANE];
        for row in 4..SIDE {
            // I pixel da 20 a 29: dal quarto bit del byte 2 al byte 3 intero.
            for plane in (0..8).step_by(2).chain([8]) {
                data[plane * PLANE + row * STRIDE + 2] = 0x0F;
                data[plane * PLANE + row * STRIDE + 3] = 0xFC;
            }
        }
        data
    }

    fn tile() -> Tile {
        let data = half_blossom();
        Tile::cut(&Source {
            data: &data,
            plane_stride: PLANE,
            row_stride: STRIDE,
            start: 2,
            bit: 4,
            mask: 8 * PLANE,
            size: (20, SIDE),
        })
    }

    struct HalfBlossom(Tile);

    impl Art for HalfBlossom {
        fn tile(&self, sprite: Sprite) -> Option<&Tile> {
            (sprite == OPEN).then_some(&self.0)
        }
    }

    #[test]
    fn a_tile_keeps_only_the_pixels_under_its_mask_aligned_left() {
        let tile = tile();
        assert_eq!((tile.masks[3], tile.rows[3][0]), (0, 0));
        assert_eq!(tile.masks[4], 0xFFC0_0000);
        assert_eq!(tile.rows[4], [0xFFC0_0000, 0, 0xFFC0_0000, 0, 0xFFC0_0000, 0, 0xFFC0_0000, 0]);
        // Oltre la tavola si legge zero, cioè niente.
        let short = [0xFF_u8; 40];
        let tile = Tile::cut(&Source {
            data: &short,
            plane_stride: PLANE,
            row_stride: STRIDE,
            start: 0,
            bit: 0,
            mask: 8 * PLANE,
            size: (20, SIDE),
        });
        assert_eq!(tile, Tile::EMPTY);
    }

    #[test]
    fn a_smaller_sprite_keeps_only_its_width_and_its_rows() {
        let data = half_blossom();
        let small = Tile::cut(&Source {
            data: &data,
            plane_stride: PLANE,
            row_stride: STRIDE,
            start: 2,
            bit: 4,
            mask: 8 * PLANE,
            size: (6, 5),
        });
        assert_eq!(small.masks[4], 0xFC00_0000);
        assert_eq!(small.rows[4][0], 0xFC00_0000);
        assert_eq!((small.masks[5], small.rows[5][0]), (0, 0), "solo cinque righe");
    }

    #[test]
    fn a_placed_sprite_covers_only_its_mask() {
        let mut image = Image::<3, 30> { rows: [[[0x5555; 3]; PLANES]; 30] };
        // Dal pixel 22: parola 1, spostato di 6 bit; dieci pixel pieni. Le righe dello sprite dalla
        // quarta.
        image.place(&tile(), 22, 20);
        assert_eq!(image.long(0, 23, 1), 0x5555_5555, "sopra la maschera niente");
        assert_eq!(image.long(0, 24, 1), 0x57FF_5555);
        assert_eq!(image.long(1, 24, 1), 0x5400_5555);
        assert_eq!(image.rows[24][0][0], 0x5555, "la parola prima resta");
        // Le righe oltre l'immagine si perdono.
        assert_eq!(image.long(0, 29, 1), 0x57FF_5555);
    }

    #[test]
    fn a_tile_changes_colour_pixel_by_pixel() {
        let grey = tile().recoloured(|colour| if colour == 0b0101_0101 { 0b1000_0011 } else { colour });
        assert_eq!(grey.masks, tile().masks);
        assert_eq!(grey.rows[4][0], 0xFFC0_0000);
        assert_eq!(grey.rows[4][1], 0xFFC0_0000);
        assert_eq!(grey.rows[4][2], 0);
        assert_eq!(grey.rows[4][7], 0xFFC0_0000);
        assert_eq!(grey.rows[3][7], 0, "fuori dalla maschera niente");
        assert_eq!(grey.colours()[4][0], 0b1000_0011);
        assert_eq!(tile().colours()[4][0], 0b0101_0101);
        assert_eq!(tile().colours()[3][0], 0, "dove non si vede");
        let colours = grey.colours();
        assert_eq!(colours[4][..10], [0b1000_0011; 10], "tutta la riga, a gruppi di quattro");
        assert_eq!(colours[4][10..], [0; 10]);
    }

    #[test]
    fn a_tile_changes_colour_all_pixels_of_a_colour_at_once() {
        let mapped = tile().mapped(&[(0b0101_0101, 230), (7, 9)]);
        assert_eq!(mapped.masks, tile().masks);
        assert_eq!(mapped.colours()[4][..10], [230; 10]);
        assert_eq!(mapped.colours()[4][10..], [0; 10]);
        let fast = tile().mapped(&[(0b0101_0101, 0b1000_0011)]);
        let slow = tile().recoloured(|colour| if colour == 0b0101_0101 { 0b1000_0011 } else { colour });
        assert_eq!(fast, slow, "come pixel per pixel");
        assert_eq!(tile().mapped(&[]).colours()[4][0], 0, "un colore senza posto diventa 0");
    }

    #[test]
    fn the_colours_of_an_image_are_counted_row_by_row() {
        let mut image = Image::<1, 4> { rows: [[[0; 1]; PLANES]; 4] };
        image.rows[0][0][0] = 0x8000;
        image.rows[0][7][0] = 0x8001;
        image.rows[1][1][0] = 0xFFFF;
        let mut counts = [0; 256];
        image.histogram(2, 15, &mut counts);
        assert_eq!((counts[129], counts[0], counts[128]), (1, 29, 0), "il pixel 15 è fuori");
        let mut all = [0; 256];
        image.histogram(1, 16, &mut all);
        assert_eq!((all[2], all[129], all[128], all[0]), (16, 1, 1, 46));
    }

    #[test]
    fn the_landing_outline_is_a_tile_of_one_colour() {
        let outline = Tile::outline(13);
        let colours = outline.colours();
        assert_eq!(colours[1][3], 13);
        assert_eq!(colours[1][2], 0, "senza angoli");
        assert_eq!(colours[9][2], 13);
        assert_eq!(colours[9][10], 0, "vuoto dentro");
    }

    #[test]
    fn a_blown_cell_waits_open_in_its_colours_until_the_bloom_is_ready() {
        let mut stack = Stack::EMPTY;
        stack.push(Layer { sprite: Sprite::Blown { place: Some(2) }, dy: 0 });
        stack.push(Layer { sprite: Sprite::Blown { place: None }, dy: 0 });
        assert!(stack.is_blown());
        let unblown = stack.unblown();
        assert!(!unblown.is_blown());
        let sprites: Vec<Sprite> = unblown.layers().map(|layer| layer.sprite).collect();
        assert_eq!(sprites, [Sprite::Blossom { place: 2, frame: Frame::Open }, Sprite::Frost]);
        assert!(!Stack::EMPTY.is_blown());
    }

    #[allow(clippy::large_stack_arrays, reason = "30 KB, sul Mac")]
    fn painted(value: u16) -> Field {
        Field { rows: [[[value; WORDS]; PLANES]; HEIGHT] }
    }

    #[test]
    fn composing_cuts_the_sprite_into_its_cell_and_leaves_the_neighbours_alone() {
        let background = painted(0x0F0F);
        let mut image = painted(0x5555);
        let art = HalfBlossom(tile());
        // La colonna 1: dal bit 4 della parola 1. Prima il dipinto, senza sprite.
        image.compose(1, &Stack::EMPTY, &background, &art);
        assert_eq!(image.long(0, 0, 1), 0x5F0F_0F55, "solo i 20 bit della cella");
        assert_eq!(image.rows[0][0][0], 0x5555, "la parola prima resta");
        let mut stack = Stack::EMPTY;
        stack.push(Layer { sprite: OPEN, dy: 2 });
        image.compose(COLUMNS + 1, &stack, &background, &art);
        let y = SIDE;
        // Lo sprite comincia due righe più in basso e ha la maschera dalla sua quarta riga.
        assert_eq!(image.long(0, y + 5, 1), 0x5F0F_0F55);
        assert_eq!(image.long(0, y + 6, 1), 0x5FFF_0F55, "dieci pixel dal bit 4");
        assert_eq!(image.long(1, y + 6, 1), 0x5003_0F55, "nei piani dispari lo sprite è vuoto");
        let mut above = Stack::EMPTY;
        above.push(Layer { sprite: OPEN, dy: -16 });
        image.compose(2 * COLUMNS + 3, &above, &background, &art);
        // La colonna 3: dal bit 12 della parola 3. Restano quattro righe dello sprite.
        let y = 2 * SIDE;
        assert_eq!(image.long(0, y, 3), 0x555F_FF0F);
        assert_eq!(image.long(0, y + 4, 3), 0x555F_0F0F);
        let mut missing = Stack::EMPTY;
        missing.push(Layer { sprite: Sprite::Frost, dy: 0 });
        image.compose(0, &missing, &background, &art);
        assert_eq!(image.long(0, 0, 0), 0x0F0F_0F0F, "solo il dipinto");
    }
}
