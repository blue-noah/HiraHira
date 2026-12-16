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
//! **I fiori** arrivano da una sola funzione, [`flowers`], a piena profondità di colore, 40 × 40
//! con la maschera e il contorno: è il confine con la riduzione dei modelli, che può cambiare
//! senza toccare la scelta dei colori.
//!
//! **Il file** `sprites-<stagione>.hhb` ([`encode`]): `HHBK`, la versione, il lato di una cella,
//! i fiori, i fotogrammi per fiore e le parole per piano di una riga, a 16 bit big-endian; poi i 15
//! colori RGB di ogni banco; poi, fiore dopo fiore e fotogramma dopo fotogramma, la lunghezza a 16
//! bit e il flusso LZ ([`pack`]) del fotogramma a piani: per ogni riga i quattro piani, ognuno di
//! [`WORDS`] parole. Il piano 0 e l'1 vanno allo sprite pari della coppia unita, il 2 e il 3 al
//! dispari. Un flusso per fotogramma perché il gioco decomprime solo il fotogramma che mostra: tutti
//! i fiori insieme non stanno nella Chip RAM di un A1200 di serie, e un fiore intero alla volta
//! salta semiquadri sul 68030.

use super::blossoms::{BUD, OUTLINE, OUTLINE_SHARE, ROWS, SHOWN, SLOTS, Shrunk};
use super::colour::{Lab, Rgb, lab, nearest, oklab, rgb_of};
use super::pack::pack;
use super::quantize;

/// I colori di un banco, oltre al trasparente.
pub const COLOURS: usize = 15;
/// I fiori di una stagione: i sei posti e la brina.
pub const FLOWERS: usize = SLOTS as usize + 1;
/// I fotogrammi di un fiore: aperto, aperto per 2/3 e per 1/3, bocciolo, girato di 30° e di 60°.
/// La brina ha solo il bocciolo; gli altri suoi fotogrammi sono vuoti.
pub const FRAMES: usize = ROWS as usize;
/// Le parole di un piano in una riga di un fotogramma.
pub const WORDS: usize = 3;
/// I piani degli sprite uniti.
pub const PLANES: usize = 4;
/// I giri del k-means dopo il median cut.
pub const ROUNDS: usize = 12;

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

/// I fiori della stagione di `cells`, a piena profondità di colore, con la brina `frost` per
/// ultima: i pixel coperti almeno a metà, poi il contorno di [`OUTLINE`] pixel a destra e sotto,
/// nel colore più scuro tra quelli del fiore (il [`OUTLINE_SHARE`] dei pixel più scuri).
#[must_use]
pub fn flowers(cells: &Shrunk, frost: &[Option<Lab>]) -> Vec<Flower> {
    let side = usize::from(cells.cell);
    let mut flowers: Vec<Flower> = (0..SLOTS)
        .map(|slot| {
            let frames = (0..ROWS)
                .map(|frame| {
                    cells
                        .cell(slot, frame)
                        .into_iter()
                        .map(|pixel| (pixel[3] >= SHOWN).then(|| unpremultiplied(pixel)))
                        .collect()
                })
                .collect();
            Flower { side, frames }
        })
        .collect();
    let mut frosted = vec![vec![None; side * side]; FRAMES];
    frosted[usize::from(BUD)] = frost.to_vec();
    flowers.push(Flower { side, frames: frosted });
    for flower in &mut flowers {
        outline(flower);
    }
    flowers
}

/// Il colore di un pixel premoltiplicato in luce lineare, senza l'alfa, in Oklab.
fn unpremultiplied([r, g, b, alpha]: [f32; 4]) -> Lab {
    oklab([r, g, b].map(|channel| (channel / alpha.max(f32::EPSILON)).clamp(0.0, 1.0)))
}

/// Il contorno del fiore: in [`OUTLINE`] passate, ogni pixel vuoto con un pixel pieno a sinistra
/// o sopra prende il colore del contorno.
fn outline(flower: &mut Flower) {
    let side = flower.side;
    let mut shown: Vec<Lab> = flower.frames.iter().flatten().flatten().copied().collect();
    if shown.is_empty() {
        return;
    }
    shown.sort_by(|first, second| first[0].total_cmp(&second[0]));
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "una parte di pochi pixel"
    )]
    let tone = shown[((shown.len() as f32 * OUTLINE_SHARE) as usize).min(shown.len() - 1)];
    for frame in &mut flower.frames {
        for _ in 0..OUTLINE {
            let filled: Vec<bool> = frame.iter().map(Option::is_some).collect();
            for at in (0..frame.len()).filter(|&at| !filled[at]) {
                let (x, y) = (at % side, at / side);
                if (x > 0 && filled[at - 1]) || (y > 0 && filled[at - side]) {
                    frame[at] = Some(tone);
                }
            }
        }
    }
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

/// Il file `.hhb` dei fiori `banked`, di lato `side`.
#[must_use]
pub fn encode(banked: &[Banked], side: usize) -> Vec<u8> {
    let mut file = b"HHBK".to_vec();
    let count = |value: usize| u16::try_from(value).unwrap_or(u16::MAX);
    for value in [1, count(side), count(banked.len()), count(FRAMES), count(WORDS)] {
        file.extend_from_slice(&value.to_be_bytes());
    }
    for flower in banked {
        for slot in 0..COLOURS {
            file.extend_from_slice(&flower.colours.get(slot).copied().unwrap_or_default());
        }
    }
    for frame in banked.iter().flat_map(|flower| &flower.frames) {
        let stream = pack(&planes(frame, side));
        file.extend(u16::try_from(stream.len()).unwrap_or(u16::MAX).to_be_bytes());
        file.extend(stream);
    }
    file
}

#[cfg(test)]
mod tests {
    use super::super::blossoms::FRAMES as MODEL_FRAMES;
    use super::super::colour::distance;
    use super::super::pack::unpack::unpack;
    use super::*;

    fn shrunk(side: u16) -> Shrunk {
        let width = usize::from(side * SLOTS);
        let height = usize::from(side * MODEL_FRAMES);
        let pixels = (0..width * height)
            .map(|at| {
                let (x, y) = (at % width, at / width);
                let (cell, inside) = (x / usize::from(side), (x % usize::from(side), y % usize::from(side)));
                if inside.0 < 2
                    || inside.1 < 2
                    || inside.0 >= usize::from(side) - 3
                    || inside.1 >= usize::from(side) - 3
                {
                    return [0.0; 4];
                }
                #[allow(clippy::cast_precision_loss, reason = "piccoli indici")]
                let shade = (cell as f32 + 1.0) / 8.0 + (inside.0 % 3) as f32 / 40.0;
                [shade, shade * 0.5, 0.2, 1.0]
            })
            .collect();
        Shrunk { cell: side, pixels }
    }

    #[test]
    fn a_season_has_six_flowers_and_the_frost_with_six_frames_and_an_outline() {
        let side = 8;
        let frost = vec![Some([0.9, 0.0, -0.02]); 64];
        let flowers = flowers(&shrunk(side), &frost);
        assert_eq!(flowers.len(), FLOWERS);
        assert!(flowers.iter().all(|flower| flower.frames.len() == FRAMES && flower.side == 8));
        let frame = &flowers[0].frames[0];
        assert!(frame[2 * 8 + 1].is_none(), "a sinistra del fiore niente contorno");
        let edge = frame[2 * 8 + 5].expect("il contorno a destra");
        assert_eq!(frame[2 * 8 + 6], Some(edge), "due pixel");
        assert!(frame[7 * 8 + 7].is_none(), "fuori dai due pixel");
        let frosted = &flowers[FLOWERS - 1];
        assert_eq!(frosted.frames[usize::from(BUD)], frost, "la brina piena non ha posto per il contorno");
        assert!(frosted.frames[0].iter().all(Option::is_none), "la brina ha solo il bocciolo");
    }

    #[test]
    fn a_flower_without_pixels_has_no_outline_and_an_empty_bank() {
        let mut flower = Flower { side: 4, frames: vec![vec![None; 16]; FRAMES] };
        outline(&mut flower);
        let banked = bank(&flower);
        assert!(banked.colours.is_empty());
        assert!(banked.frames.iter().flatten().all(|slot| *slot == 0));
    }

    #[test]
    fn each_pixel_takes_the_nearest_of_at_most_fifteen_colours_of_its_own() {
        let side = 8;
        let flowers = flowers(&shrunk(side), &[]);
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
    fn the_file_has_the_header_the_banks_and_the_packed_planes() {
        let banked = vec![
            Banked { colours: vec![[1, 2, 3], [4, 5, 6]], frames: vec![vec![1, 2, 0, 1]; FRAMES] },
            Banked { colours: vec![], frames: vec![vec![0; 4]; FRAMES] },
        ];
        let file = encode(&banked, 2);
        assert_eq!(&file[..4], b"HHBK");
        let words: Vec<u16> =
            file[4..14].chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
        assert_eq!(words, [1, 2, 2, 6, 3]);
        assert_eq!(&file[14..20], &[1, 2, 3, 4, 5, 6]);
        assert!(file[20..14 + 2 * 45].iter().all(|byte| *byte == 0), "i posti liberi sono neri");
        let mut at = 14 + 2 * 45;
        for frame in banked.iter().flat_map(|flower| &flower.frames) {
            let length = usize::from(u16::from_be_bytes([file[at], file[at + 1]]));
            let mut raw = vec![0xAA; 2 * PLANES * WORDS * 2];
            assert_eq!(
                unpack(&file[at + 2..at + 2 + length], &mut raw),
                Some(raw.len()),
                "un flusso per fotogramma"
            );
            assert_eq!(raw, planes(frame, 2));
            at += 2 + length;
        }
        assert_eq!(file.len(), at);
    }
}
