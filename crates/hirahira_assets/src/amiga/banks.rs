//! I banchi di colore per fiore: per ogni fiore di una stagione, i sei posti e la brina, 15
//! colori a 24 bit scelti solo per lui, e i suoi fotogrammi già a piani per gli sprite uniti.
//!
//! Il gioco li carica al cambio di stagione: i 7 banchi nei colori 64–175 della lista del copper,
//! 16 colori l'uno con il trasparente, e le immagini decompresse in memoria. Mentre si gioca non
//! sceglie colori e non converte niente: una coppia nuova cambia solo i puntatori delle immagini e
//! il banco che `BPLCON4` dà agli sprite, riga per riga.
//!
//! **I colori** si scelgono con il k-means in Oklab ([`quantize::palette`]) su tutti i pixel che
//! si disegnano nei sei fotogrammi del fiore, contorno compreso, pesati per quante volte compaiono:
//! un colore che copre molti pixel tira a sé un centro. Ogni colore si arrotonda a 24 bit, come i
//! registri AGA, e ogni pixel prende il colore del banco più vicino.
//!
//! **I fiori** arrivano da una sola funzione, [`flowers`], dalle celle a pieno colore della
//! stagione ([`Cells`], il file intermedio `cells/blossoms-<stagione>.png`): 40 × 40, con la
//! maschera, le mezzetinte dell'orlo e il contorno già decisi. È il confine con la riduzione dei
//! modelli, che può cambiare senza toccare la scelta dei colori.
//!
//! **Il file** `sprites-<stagione>.hhb` ([`encode`]): `HHBK`, la versione, 2, il lato di una
//! cella, i fiori, i fotogrammi per fiore e le parole per piano di una riga, a 16 bit big-endian;
//! poi i 15 colori RGB di ogni banco; poi, fiore dopo fiore e fotogramma dopo fotogramma, la
//! lunghezza a 16 bit e il flusso LZ ([`pack`]) del fotogramma: a piani, per ogni riga i quattro
//! piani, ognuno di [`WORDS`] parole, e dopo i piani gli estremi di ogni riga ([`extents`]). Il
//! piano 0 e l'1 vanno allo sprite pari della coppia unita, il 2 e il 3 al dispari. Un flusso per
//! fotogramma perché il gioco decomprime solo il fotogramma che mostra: tutti i fiori insieme non
//! stanno nella Chip RAM di un A1200 di serie, e un fiore intero alla volta salta semiquadri sul
//! 68030.
//!
//! **Gli estremi** di una riga sono il primo e l'ultimo pixel che si disegnano, contorno compreso:
//! con loro il gioco sceglie, riga per riga, dove il copper cambia il banco degli sprite tra i due
//! fiori della coppia che stanno sulle stesse righe. Una riga vuota ha il primo dopo l'ultimo,
//! [`EMPTY_ROW`].

use super::blossoms::{COLUMNS, Cells, Pixel, ROWS};
use super::colour::{Lab, Rgb, lab, nearest, rgb_of};
use super::pack::pack;
use super::quantize;

/// I colori di un banco, oltre al trasparente.
pub const COLOURS: usize = 15;
/// I fiori di una stagione: i sei posti e la brina.
pub const FLOWERS: usize = COLUMNS as usize;
/// I fotogrammi di un fiore: aperto, aperto per 2/3 e per 1/3, bocciolo, girato di 30° e di 60°.
/// La brina ha solo il bocciolo; gli altri suoi fotogrammi sono vuoti.
pub const FRAMES: usize = ROWS as usize;
/// Le parole di un piano in una riga di un fotogramma.
pub const WORDS: usize = 3;
/// I piani degli sprite uniti.
pub const PLANES: usize = 4;
/// I giri del k-means dopo il median cut.
pub const ROUNDS: usize = 12;
/// La versione del file: la 2 ha gli estremi delle righe nei flussi.
pub const VERSION: u16 = 2;
/// Gli estremi di una riga vuota: il primo dopo l'ultimo.
pub const EMPTY_ROW: [u8; 2] = [0xFF, 0];

/// Un fiore a piena profondità di colore: [`FRAMES`] fotogrammi di `side` × `side` pixel, riga
/// per riga, `None` dove non si disegna.
#[derive(Clone, Debug, PartialEq)]
pub struct Flower {
    /// Il lato di un fotogramma.
    pub side: usize,
    /// I fotogrammi.
    pub frames: Vec<Vec<Option<Lab>>>,
}

/// Un fiore nel suo banco: i colori e i fotogrammi con il posto nel banco, 0 il trasparente.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Banked {
    /// I colori, dal più scuro; meno di [`COLOURS`] se il fiore ne ha meno.
    pub colours: Vec<Rgb>,
    /// I fotogrammi: per ogni pixel il posto nel banco, da 1 a 15, o 0.
    pub frames: Vec<Vec<u8>>,
}

/// I fiori della stagione di `cells`, a piena profondità di colore: i sei posti e la brina, una
/// colonna l'uno, fiore e contorno come sono nelle celle.
#[must_use]
pub fn flowers(cells: &Cells) -> Vec<Flower> {
    let side = usize::from(cells.cell);
    (0..COLUMNS)
        .map(|column| {
            let frames = (0..ROWS)
                .map(|row| cells.cell(column, row).into_iter().map(Pixel::colour).collect())
                .collect();
            Flower { side, frames }
        })
        .collect()
}

/// Il banco di `flower`: al più [`COLOURS`] colori a 24 bit, e ogni pixel nel più vicino.
#[must_use]
pub fn bank(flower: &Flower) -> Banked {
    let shown: Vec<Lab> = flower.frames.iter().flatten().flatten().copied().collect();
    let mut colours: Vec<Rgb> = quantize::palette(&shown, COLOURS, ROUNDS).into_iter().map(rgb_of).collect();
    colours.dedup();
    let labs: Vec<Lab> = colours.iter().map(|colour| lab(*colour)).collect();
    let frames = flower
        .frames
        .iter()
        .map(|frame| {
            frame
                .iter()
                .map(|pixel| pixel.map_or(0, |colour| u8::try_from(nearest(&labs, colour) + 1).unwrap_or(0)))
                .collect()
        })
        .collect();
    Banked { colours, frames }
}

/// I piani di un fotogramma di lato `side`, per gli sprite uniti: per ogni riga i [`PLANES`]
/// piani, ognuno di [`WORDS`] parole big-endian, il pixel più a sinistra nel bit alto.
#[must_use]
pub fn planes(frame: &[u8], side: usize) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(side * PLANES * WORDS * 2);
    for row in frame.chunks(side.max(1)) {
        for plane in 0..PLANES {
            for word in 0..WORDS {
                let mut value = 0_u16;
                for bit in 0..16 {
                    let pixel = row.get(word * 16 + bit).copied().unwrap_or(0);
                    value |= u16::from(pixel >> plane & 1) << (15 - bit);
                }
                bytes.extend_from_slice(&value.to_be_bytes());
            }
        }
    }
    bytes
}

/// Gli estremi di ogni riga di un fotogramma di lato `side`: il primo e l'ultimo pixel che si
/// disegnano, o [`EMPTY_ROW`].
#[must_use]
pub fn extents(frame: &[u8], side: usize) -> Vec<u8> {
    frame
        .chunks(side.max(1))
        .flat_map(|row| {
            let first = row.iter().position(|slot| *slot != 0);
            let last = row.iter().rposition(|slot| *slot != 0);
            match (first, last) {
                (Some(first), Some(last)) => {
                    [u8::try_from(first).unwrap_or(u8::MAX), u8::try_from(last).unwrap_or(u8::MAX)]
                }
                _ => EMPTY_ROW,
            }
        })
        .collect()
}

/// Il file `.hhb` dei fiori `banked`, di lato `side`.
#[must_use]
pub fn encode(banked: &[Banked], side: usize) -> Vec<u8> {
    let mut file = b"HHBK".to_vec();
    let count = |value: usize| u16::try_from(value).unwrap_or(u16::MAX);
    for value in [VERSION, count(side), count(banked.len()), count(FRAMES), count(WORDS)] {
        file.extend_from_slice(&value.to_be_bytes());
    }
    for flower in banked {
        for slot in 0..COLOURS {
            file.extend_from_slice(&flower.colours.get(slot).copied().unwrap_or_default());
        }
    }
    for frame in banked.iter().flat_map(|flower| &flower.frames) {
        let mut raw = planes(frame, side);
        raw.extend(extents(frame, side));
        let stream = pack(&raw);
        file.extend(u16::try_from(stream.len()).unwrap_or(u16::MAX).to_be_bytes());
        file.extend(stream);
    }
    file
}

#[cfg(test)]
mod tests {
    use super::super::blossoms::BUD;
    use super::super::colour::distance;
    use super::super::pack::unpack::unpack;
    use super::*;

    /// Celle di lato `side`: in ogni cella dei posti un quadrato nel colore della colonna, con il
    /// contorno a destra; nella colonna della brina solo il bocciolo.
    fn cells(side: u16) -> Cells {
        let mut cells = Cells::new(side);
        let (cell, width) = (usize::from(side), cells.width());
        for (at, pixel) in cells.pixels.iter_mut().enumerate() {
            let (x, y) = (at % width, at / width);
            let (column, inside) = (x / cell, (x % cell, y % cell));
            if column == usize::from(COLUMNS) - 1 && y / cell != usize::from(BUD) {
                continue;
            }
            #[allow(clippy::cast_precision_loss, reason = "piccoli indici")]
            let shade = (column as f32 + 1.0) / 8.0 + (inside.0 % 3) as f32 / 40.0;
            if (2..cell - 3).contains(&inside.1) {
                if (2..cell - 3).contains(&inside.0) {
                    *pixel = Pixel::Flower([shade, 0.1, -0.05]);
                } else if inside.0 == cell - 3 {
                    *pixel = Pixel::Outline([0.1, 0.0, 0.0]);
                }
            }
        }
        cells
    }

    #[test]
    fn a_season_has_six_flowers_and_the_frost_with_six_frames_as_the_cells_have_them() {
        let flowers = flowers(&cells(8));
        assert_eq!(flowers.len(), FLOWERS);
        assert!(flowers.iter().all(|flower| flower.frames.len() == FRAMES && flower.side == 8));
        let frame = &flowers[0].frames[0];
        assert!(frame[2 * 8 + 1].is_none(), "fuori dal fiore");
        assert_eq!(frame[2 * 8 + 2], Some([0.175, 0.1, -0.05]), "il fiore");
        assert_eq!(frame[2 * 8 + 5], Some([0.1, 0.0, 0.0]), "il contorno");
        let frosted = &flowers[FLOWERS - 1];
        assert!(frosted.frames[usize::from(BUD)].iter().any(Option::is_some), "il bocciolo della brina");
        assert!(frosted.frames[0].iter().all(Option::is_none), "la brina ha solo il bocciolo");
    }

    #[test]
    fn a_flower_without_pixels_has_an_empty_bank() {
        let banked = bank(&Flower { side: 4, frames: vec![vec![None; 16]; FRAMES] });
        assert!(banked.colours.is_empty());
        assert!(banked.frames.iter().flatten().all(|slot| *slot == 0));
    }

    #[test]
    fn each_pixel_takes_the_nearest_of_at_most_fifteen_colours_of_its_own() {
        let side = 8;
        let flowers = flowers(&cells(side));
        let banked = bank(&flowers[2]);
        assert!(!banked.colours.is_empty() && banked.colours.len() <= COLOURS);
        let labs: Vec<Lab> = banked.colours.iter().map(|colour| lab(*colour)).collect();
        for (frame, slots) in flowers[2].frames.iter().zip(&banked.frames) {
            for (pixel, &slot) in frame.iter().zip(slots) {
                match pixel {
                    None => assert_eq!(slot, 0),
                    Some(colour) => {
                        let chosen = labs[usize::from(slot) - 1];
                        assert!(
                            labs.iter().all(|other| distance(chosen, *colour) <= distance(*other, *colour))
                        );
                    }
                }
            }
        }
        let other = bank(&flowers[5]);
        assert_ne!(banked.colours, other.colours, "ogni fiore ha i suoi colori");
    }

    #[test]
    fn many_colours_are_reduced_to_fifteen() {
        #[allow(clippy::cast_precision_loss, reason = "piccoli indici")]
        let frame: Vec<Option<Lab>> = (0..64).map(|at| Some([at as f32 / 64.0, 0.05, -0.05])).collect();
        let banked = bank(&Flower { side: 8, frames: vec![frame; FRAMES] });
        assert_eq!(banked.colours.len(), COLOURS);
        assert!(banked.frames[0].iter().all(|slot| (1..=15).contains(slot)));
    }

    #[test]
    fn a_frame_becomes_four_planes_of_three_words_per_row() {
        let mut frame = vec![0_u8; 40 * 2];
        frame[0] = 0b0101;
        frame[17] = 0b1010;
        frame[40 + 39] = 0b1111;
        let bytes = planes(&frame, 40);
        assert_eq!(bytes.len(), 2 * PLANES * WORDS * 2);
        let word = |row: usize, plane: usize, word: usize| {
            let at = ((row * PLANES + plane) * WORDS + word) * 2;
            u16::from_be_bytes([bytes[at], bytes[at + 1]])
        };
        assert_eq!((word(0, 0, 0), word(0, 2, 0)), (0x8000, 0x8000));
        assert_eq!((word(0, 1, 1), word(0, 3, 1)), (0x4000, 0x4000));
        assert_eq!((word(0, 1, 0), word(0, 0, 1)), (0, 0));
        assert!((0..PLANES).all(|plane| word(1, plane, 2) == 0x0100));
    }

    #[test]
    fn the_extents_of_a_row_are_its_first_and_last_drawn_pixels() {
        let frame = [0, 3, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0];
        assert_eq!(extents(&frame, 4), [1, 3, 0xFF, 0, 0xFF, 0, 0, 0]);
    }

    #[test]
    fn the_file_has_the_header_the_banks_and_the_packed_planes_with_the_extents() {
        let banked = vec![
            Banked { colours: vec![[1, 2, 3], [4, 5, 6]], frames: vec![vec![1, 2, 0, 1]; FRAMES] },
            Banked { colours: vec![], frames: vec![vec![0; 4]; FRAMES] },
        ];
        let file = encode(&banked, 2);
        assert_eq!(&file[..4], b"HHBK");
        let words: Vec<u16> =
            file[4..14].chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
        assert_eq!(words, [2, 2, 2, 6, 3]);
        assert_eq!(&file[14..20], &[1, 2, 3, 4, 5, 6]);
        assert!(file[20..14 + 2 * 45].iter().all(|byte| *byte == 0), "i posti liberi sono neri");
        let mut at = 14 + 2 * 45;
        for frame in banked.iter().flat_map(|flower| &flower.frames) {
            let length = usize::from(u16::from_be_bytes([file[at], file[at + 1]]));
            let mut raw = vec![0xAA; 2 * PLANES * WORDS * 2 + 2 * 2];
            assert_eq!(
                unpack(&file[at + 2..at + 2 + length], &mut raw),
                Some(raw.len()),
                "un flusso per fotogramma"
            );
            let (planes_of, ends) = raw.split_at(2 * PLANES * WORDS * 2);
            assert_eq!(planes_of, planes(frame, 2));
            assert_eq!(ends, extents(frame, 2));
            at += 2 + length;
        }
        assert_eq!(file.len(), at);
    }
}
