//! The colour banks per flower: for each flower of a season, the six places and the frost, 15
//! 24-bit colours chosen for it alone, and its frames already planar for the attached sprites.
//!
//! The game loads them at the season change: the 7 banks in colours 64–175 of the copper list,
//! 16 colours each with the transparent one, and the images unpacked in memory. While playing it
//! chooses no colours and converts nothing: a new pair changes only the image pointers and the
//! bank that `BPLCON4` gives the sprites, line by line.
//!
//! **The colours** are chosen with k-means in Oklab ([`quantize::palette`]) over all the pixels
//! drawn in the flower's six frames, outline included, weighted by how often they appear: a
//! colour that covers many pixels pulls a centre towards itself. Each colour is rounded to 24
//! bits, like the AGA registers, and each pixel takes the nearest colour of the bank, in the sway
//! frames too: they are the open flower turned a little, with its colours, and so they change
//! neither the bank nor the six frames.
//!
//! **The flowers** come from a single function, [`flowers`], from the season's full-colour cells
//! ([`Cells`], the intermediate file `cells/blossoms-<season>.png`): 40 × 40, with the mask, the
//! halftones of the rim and the outline already decided. It is the boundary with the reduction of
//! the masters, which can change without touching the choice of colours.
//!
//! **The file** `sprites-<season>.hhb` ([`encode`]): `HHBK`, the version, [`VERSION`], the side
//! of a cell, the flowers, the frames per flower ([`FRAMES`]) and the words per plane of a row, as
//! 16-bit big-endian; then the 15 RGB colours of each bank; then, flower after flower and frame
//! after frame, the 16-bit length and the LZ stream ([`pack`]) of the frame: planar, for each row
//! the four planes, each of [`WORDS`] words, and after the planes the extents of each row
//! ([`extents`]). Planes 0 and 1 go to the even sprite of the attached pair, 2 and 3 to the odd
//! one. One stream per frame, so that the game can unpack each frame on its own.
//!
//! **The sway frames** of the falling pair are not in this file: they are the open flower turned a
//! little, and they go into the extras of the optional second disk ([`sway`],
//! [`super::extras`]), with the same bank and the same streams as here.
//!
//! **The extents** of a row are the first and the last pixel drawn, outline included: with them
//! the game chooses, line by line, where the copper switches the sprite bank between the two
//! flowers of the pair that sit on the same lines. An empty row has the first after the last,
//! [`EMPTY_ROW`].

use super::blossoms::{COLUMNS, Cells, Pixel, ROWS};
use super::colour::{Lab, Rgb, lab, nearest, rgb_of};
use super::pack::pack;
use super::quantize;

/// The colours of a bank, besides the transparent one.
pub const COLOURS: usize = 15;
/// The flowers of a season: the six places and the frost.
pub const FLOWERS: usize = COLUMNS as usize;
/// The frames of a flower before the sway frames: open, open by 2/3 and by 1/3, bud, turned by
/// 30° and by 60°. The frost has only the bud; its other frames are empty.
pub const FRAMES: usize = ROWS as usize;
/// The words of a plane in a row of a frame.
pub const WORDS: usize = 3;
/// The planes of the attached sprites.
pub const PLANES: usize = 4;
/// The k-means rounds after the median cut.
pub const ROUNDS: usize = 12;
/// The file version: 2 has the row extents in the streams.
pub const VERSION: u16 = 2;
/// The extents of an empty row: the first after the last.
pub const EMPTY_ROW: [u8; 2] = [0xFF, 0];

/// A flower at full colour depth: [`FRAMES`] frames of `side` × `side` pixels, row by row,
/// `None` where nothing is drawn, and then the sway frames, if the cells have them.
#[derive(Clone, Debug, PartialEq)]
pub struct Flower {
    /// The side of a frame.
    pub side: usize,
    /// The frames.
    pub frames: Vec<Vec<Option<Lab>>>,
}

/// A flower in its bank: the colours and the frames with the slot in the bank, 0 the transparent one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Banked {
    /// The colours, darkest first; fewer than [`COLOURS`] if the flower has fewer.
    pub colours: Vec<Rgb>,
    /// The frames: for each pixel the slot in the bank, from 1 to 15, or 0.
    pub frames: Vec<Vec<u8>>,
}

/// The flowers of the season of `cells`, at full colour depth: the six places and the frost, one
/// column each, flower and outline as they are in the cells, with all their rows, the sway frames
/// too.
#[must_use]
pub fn flowers(cells: &Cells) -> Vec<Flower> {
    let side = usize::from(cells.cell);
    (0..COLUMNS)
        .map(|column| {
            let frames = (0..cells.rows())
                .map(|row| cells.cell(column, row).into_iter().map(Pixel::colour).collect())
                .collect();
            Flower { side, frames }
        })
        .collect()
}

/// The bank of `flower`: at most [`COLOURS`] 24-bit colours, chosen on its first [`FRAMES`]
/// frames, and each pixel of every frame in the nearest one.
#[must_use]
pub fn bank(flower: &Flower) -> Banked {
    let shown: Vec<Lab> = flower.frames.iter().take(FRAMES).flatten().flatten().copied().collect();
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

/// The planes of a frame of side `side`, for the attached sprites: for each row the [`PLANES`]
/// planes, each of [`WORDS`] big-endian words, the leftmost pixel in the high bit.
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

/// The extents of each row of a frame of side `side`: the first and the last pixel drawn, or
/// [`EMPTY_ROW`].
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

/// The `.hhb` file of the flowers `banked`, of side `side`: their banks and their first
/// [`FRAMES`] frames, empty if a flower lacks them.
#[must_use]
pub fn encode(banked: &[Banked], side: usize) -> Vec<u8> {
    let mut file = b"HHBK".to_vec();
    for value in [VERSION, count(side), count(banked.len()), count(FRAMES), count(WORDS)] {
        file.extend_from_slice(&value.to_be_bytes());
    }
    for flower in banked {
        for slot in 0..COLOURS {
            file.extend_from_slice(&flower.colours.get(slot).copied().unwrap_or_default());
        }
    }
    let empty = vec![0; side * side];
    for flower in banked {
        for index in 0..FRAMES {
            push_frame(&mut file, flower.frames.get(index).unwrap_or(&empty), side);
        }
    }
    file
}

/// The sway frames of the flowers `banked`, of side `side`, turned by `angles`, in degrees: the
/// section of the extras file ([`super::extras`]). The side, the flowers, the words per plane of
/// a row and the number of angles, as 16-bit big-endian; the angles as signed 16-bit words,
/// positive clockwise on the screen like frames 4 and 5; then flower after flower and angle after
/// angle the stream of the frame, as in the `.hhb`: those after the first [`FRAMES`] of each
/// flower, empty if it lacks them, as the frost does.
#[must_use]
pub fn sway(banked: &[Banked], side: usize, angles: &[i16]) -> Vec<u8> {
    let mut section = Vec::new();
    for value in [count(side), count(banked.len()), count(WORDS), count(angles.len())] {
        section.extend_from_slice(&value.to_be_bytes());
    }
    for angle in angles {
        section.extend(angle.to_be_bytes());
    }
    let empty = vec![0; side * side];
    for flower in banked {
        for index in FRAMES..FRAMES + angles.len() {
            push_frame(&mut section, flower.frames.get(index).unwrap_or(&empty), side);
        }
    }
    section
}

/// A count as a 16-bit word, saturated.
fn count(value: usize) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}

/// Adds to `file` the stream of frame `frame`, of side `side`: its 16-bit length, then the
/// planes and the row extents, packed.
fn push_frame(file: &mut Vec<u8>, frame: &[u8], side: usize) {
    let mut raw = planes(frame, side);
    raw.extend(extents(frame, side));
    let stream = pack(&raw);
    file.extend(u16::try_from(stream.len()).unwrap_or(u16::MAX).to_be_bytes());
    file.extend(stream);
}

#[cfg(test)]
mod tests {
    use super::super::blossoms::BUD;
    use super::super::colour::distance;
    use super::super::pack::unpack::unpack;
    use super::*;

    /// Cells of side `side`: in each cell of the places a square in the column's colour, with the
    /// outline on the right; in the frost column only the bud.
    fn cells(side: u16) -> Cells {
        let mut cells = Cells::new(side);
        let (cell, width) = (usize::from(side), cells.width());
        for (at, pixel) in cells.pixels.iter_mut().enumerate() {
            let (x, y) = (at % width, at / width);
            let (column, inside) = (x / cell, (x % cell, y % cell));
            if column == usize::from(COLUMNS) - 1 && y / cell != usize::from(BUD) {
                continue;
            }
            #[allow(clippy::cast_precision_loss, reason = "small indices")]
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
        assert!(frame[2 * 8 + 1].is_none(), "outside the flower");
        assert_eq!(frame[2 * 8 + 2], Some([0.175, 0.1, -0.05]), "the flower");
        assert_eq!(frame[2 * 8 + 5], Some([0.1, 0.0, 0.0]), "the outline");
        let frosted = &flowers[FLOWERS - 1];
        assert!(frosted.frames[usize::from(BUD)].iter().any(Option::is_some), "the frost's bud");
        assert!(frosted.frames[0].iter().all(Option::is_none), "the frost has only the bud");
        let swaying = super::flowers(&Cells::with_rows(8, ROWS + 2));
        assert!(swaying.iter().all(|flower| flower.frames.len() == FRAMES + 2), "and the sway frames");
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
        assert_ne!(banked.colours, other.colours, "each flower has its own colours");
    }

    #[test]
    fn many_colours_are_reduced_to_fifteen() {
        #[allow(clippy::cast_precision_loss, reason = "small indices")]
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

    /// The stream at `at` in `file`, unpacked for a frame of side 2: the planes and the extents,
    /// and where the next stream starts.
    fn stream(file: &[u8], at: usize) -> (Vec<u8>, usize) {
        let length = usize::from(u16::from_be_bytes([file[at], file[at + 1]]));
        let mut raw = vec![0xAA; 2 * PLANES * WORDS * 2 + 2 * 2];
        assert_eq!(unpack(&file[at + 2..at + 2 + length], &mut raw), Some(raw.len()), "one stream per frame");
        (raw, at + 2 + length)
    }

    #[test]
    fn the_file_has_the_header_the_banks_and_the_packed_planes_with_the_extents() {
        let turned = |pixel: u8| vec![pixel, 0, 0, pixel];
        let mut sheet_and_sway = vec![vec![1, 2, 0, 1]; FRAMES];
        sheet_and_sway.extend([turned(1), turned(2)]);
        let banked = vec![
            Banked { colours: vec![[1, 2, 3], [4, 5, 6]], frames: sheet_and_sway },
            Banked { colours: vec![], frames: vec![vec![0; 4]; FRAMES] },
        ];
        let file = encode(&banked, 2);
        assert_eq!(&file[..4], b"HHBK");
        let words: Vec<u16> =
            file[4..14].chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
        assert_eq!(words, [2, 2, 2, 6, 3]);
        assert_eq!(&file[14..20], &[1, 2, 3, 4, 5, 6]);
        assert!(file[20..14 + 2 * 45].iter().all(|byte| *byte == 0), "the free slots are black");
        let mut at = 14 + 2 * 45;
        for frame in banked.iter().flat_map(|flower| &flower.frames[..FRAMES]) {
            let (raw, next) = stream(&file, at);
            let (planes_of, ends) = raw.split_at(2 * PLANES * WORDS * 2);
            assert_eq!(planes_of, planes(frame, 2));
            assert_eq!(ends, extents(frame, 2));
            at = next;
        }
        assert_eq!(file.len(), at, "the sway frames are not in the file");
        // The sway section: side, flowers, words and angles, the angles, then flower after flower;
        // the frames the flower lacks are empty.
        let section = sway(&banked, 2, &[-3, 6]);
        assert_eq!(&section[..12], &[0, 2, 0, 2, 0, 3, 0, 2, 0xFF, 0xFD, 0, 6]);
        let mut at = 12;
        for frame in [turned(1), turned(2), vec![0; 4], vec![0; 4]] {
            let (raw, next) = stream(&section, at);
            assert_eq!(raw, [planes(&frame, 2), extents(&frame, 2)].concat());
            at = next;
        }
        assert_eq!(section.len(), at);
    }

    #[test]
    fn the_bank_is_chosen_on_the_sheets_frames_and_the_sway_frames_take_it() {
        let red = Some([0.6, 0.2, 0.1]);
        let flower = Flower { side: 2, frames: vec![vec![red, None, None, red]; FRAMES] };
        let mut swaying = flower.clone();
        swaying.frames.push(vec![None, Some([0.62, 0.19, 0.1]), Some([0.3, -0.1, 0.0]), None]);
        let (banked, swayed) = (bank(&flower), bank(&swaying));
        assert_eq!(banked.colours, swayed.colours, "the sway frames do not change the bank");
        assert_eq!(swayed.frames[..FRAMES], banked.frames[..]);
        assert_eq!(swayed.frames[FRAMES], [0, 1, 1, 0], "they take the nearest of its colours");
    }
}
