//! Il campo cella per cella: che cosa c'è in ogni cella, e la cella composta in memoria nostra.
//!
//! Disegnare i fiori con `BltMaskBitMapRastPort` costava più di un millisecondo a fiore sul 68030
//! della macchina di riferimento: con 8 bitplane il chipset lascia poco spazio sul bus della Chip
//! RAM, e la funzione fa più passate per piano. Le celle del campo invece sono allineate a 16
//! pixel, cioè a una parola per piano: la CPU compone ogni cella in Fast RAM, dal dipinto e dalle
//! tavole che stanno lì, e scrive in Chip RAM solo il risultato, 8 piani per 16 righe. E solo le
//! celle cambiate dall'ultima volta che si è disegnato in quel buffer.

use crate::look::{CELL, FIELD, Placed, Sprite};

/// Le colonne e le righe visibili del campo.
pub const COLUMNS: usize = 6;
/// Le righe visibili.
pub const ROWS: usize = 12;
/// Le celle visibili, dall'alto, riga per riga.
pub const CELLS: usize = COLUMNS * ROWS;
/// I piani.
pub const PLANES: usize = 8;
/// Una cella composta: 16 righe di una parola per piano.
pub type Words = [[u16; 16]; PLANES];

/// Uno sprite in una cella: `dy` righe più in basso della cima della cella, anche negative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layer {
    /// Che cosa.
    pub sprite: Sprite,
    /// Dove, rispetto alla cima della cella: da −15 a 15.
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
    /// La prima parola dello sprite dentro un piano.
    pub start: usize,
    /// Dove comincia la maschera, come se fosse un piano in più.
    pub mask: usize,
}

impl Source<'_> {
    fn word(&self, at: usize) -> u16 {
        self.data.get(at..at + 2).map_or(0, |pair| u16::from_be_bytes([pair[0], pair[1]]))
    }
}

/// Uno sprite pronto da comporre: la maschera e gli 8 piani, già tagliati dalla maschera, una
/// parola per riga. Le righe di un piano stanno vicine come quelle della cella.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    masks: [u16; 16],
    planes: Words,
}

impl Tile {
    /// Uno sprite vuoto.
    pub const EMPTY: Self = Self { masks: [0; 16], planes: [[0; 16]; PLANES] };

    /// Ritaglia lo sprite dalla sua tavola.
    #[must_use]
    pub fn cut(source: &Source) -> Self {
        let mut tile = Self::EMPTY;
        for row in 0..16 {
            let offset = source.start + row * source.row_stride;
            let mask = source.word(source.mask + offset);
            tile.masks[row] = mask;
            for (plane, words) in tile.planes.iter_mut().enumerate() {
                words[row] = source.word(plane * source.plane_stride + offset) & mask;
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

/// Compone una cella in `cell`: sopra lo sfondo, gli sprite della pila.
pub fn compose(stack: &Stack, background: &Words, art: &impl Art, cell: &mut Words) {
    *cell = *background;
    for layer in stack.layers() {
        let Some(tile) = art.tile(layer.sprite) else {
            continue;
        };
        // Le righe della cella toccate, e quelle dello sprite che ci cadono.
        let shift = usize::from(layer.dy.unsigned_abs()).min(16);
        let (cells, tiles) =
            if layer.dy >= 0 { (shift..16, 0..16 - shift) } else { (0..16 - shift, shift..16) };
        let masks = &tile.masks[tiles.clone()];
        for (words, bits) in cell.iter_mut().zip(&tile.planes) {
            for ((word, bits), mask) in words[cells.clone()].iter_mut().zip(&bits[tiles.clone()]).zip(masks) {
                *word = (*word & !mask) | bits;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Frame;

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
        assert_eq!(stacks[6 * COLUMNS].layers().next(), Some(Layer { sprite: OPEN, dy: -10 }));
    }

    #[test]
    fn a_blossom_cut_above_the_field_keeps_its_true_top() {
        // Dieci righe sopra il campo: se ne vedono sei nella prima cella.
        let stacks = stacks(&[at(4, FIELD.y, 10)]);
        assert_eq!(stacks[4].layers().next(), Some(Layer { sprite: OPEN, dy: -10 }));
        assert_eq!(stacks.iter().filter(|stack| **stack != Stack::EMPTY).count(), 1);
    }

    #[test]
    fn sprites_outside_the_field_do_not_count() {
        let ema = Placed { sprite: OPEN, x: 195, y: 26, skip: 0 };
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

    /// Un fiore di prova, una tavola di una cella: pieno nella metà sinistra dalla quarta
    /// riga, con i pixel accesi nei piani pari.
    fn half_blossom() -> [u8; 9 * 32] {
        let mut data = [0; 9 * 32];
        for row in 4..16 {
            for plane in (0..8).step_by(2) {
                data[plane * 32 + row * 2] = 0xFF;
                data[plane * 32 + row * 2 + 1] = 0xFF;
            }
            data[8 * 32 + row * 2] = 0xFF;
        }
        data
    }

    struct HalfBlossom(Tile);

    impl HalfBlossom {
        fn new() -> Self {
            let data = half_blossom();
            Self(Tile::cut(&Source { data: &data, plane_stride: 32, row_stride: 2, start: 0, mask: 8 * 32 }))
        }
    }

    impl Art for HalfBlossom {
        fn tile(&self, sprite: Sprite) -> Option<&Tile> {
            (sprite == OPEN).then_some(&self.0)
        }
    }

    #[test]
    fn a_tile_keeps_only_the_pixels_under_its_mask() {
        let tile = HalfBlossom::new().0;
        assert_eq!((tile.masks[3], tile.planes[0][3]), (0, 0));
        assert_eq!(tile.masks[4], 0xFF00);
        assert_eq!(tile.planes.map(|plane| plane[4]), [0xFF00, 0, 0xFF00, 0, 0xFF00, 0, 0xFF00, 0]);
        // Oltre la tavola si legge zero, cioè niente.
        let short = [0xFF_u8; 40];
        let tile =
            Tile::cut(&Source { data: &short, plane_stride: 32, row_stride: 2, start: 0, mask: 8 * 32 });
        assert_eq!(tile, Tile::EMPTY);
    }

    fn composed(stack: &Stack, background: &Words) -> Words {
        let mut cell = [[0; 16]; PLANES];
        compose(stack, background, &HalfBlossom::new(), &mut cell);
        cell
    }

    #[test]
    fn composing_cuts_the_sprite_into_the_background_through_its_mask() {
        let background = [[0x0F0F_u16; 16]; PLANES];
        assert_eq!(composed(&Stack::EMPTY, &background), background);
        let mut stack = Stack::EMPTY;
        stack.push(Layer { sprite: OPEN, dy: 2 });
        let cell = composed(&stack, &background);
        // Lo sprite comincia due righe più in basso e ha la maschera dalla sua quarta riga.
        assert_eq!(cell[0][5], 0x0F0F);
        assert_eq!(cell[0][6], 0xFF0F);
        assert_eq!(cell[1][6], 0x000F);
        let mut above = Stack::EMPTY;
        above.push(Layer { sprite: OPEN, dy: -12 });
        let cell = composed(&above, &background);
        assert_eq!(cell[0][0..4], [0xFF0F; 4]);
        assert_eq!(cell[0][4], 0x0F0F);
        let mut missing = Stack::EMPTY;
        missing.push(Layer { sprite: Sprite::Frost, dy: 0 });
        assert_eq!(composed(&missing, &background), background);
    }
}
