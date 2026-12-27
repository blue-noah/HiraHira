//! The plants of the garden (ADR 0041) for the Amiga: the six flowers of a season in four stages,
//! from the bud to the open flower, small, on the lower rod of the kakejiku.
//!
//! They are reduced straight from the masters, not from the cells of the field, on the season's
//! fixed colours. The `plants-<season>.hhg` file is a stream of [`super::pack`] and nothing else;
//! unpacked it has the images place by place, stage by stage, row by row: the word of the mask, then
//! those of the first [`PLANES`] planes. The colours are the fixed ones, below 24: the sixth plane
//! has nothing.

use super::blossoms::{Backing, COVERED, SLOTS, composite};
use super::colour::{Lab, Rgb, lab, nearest, oklab};
use super::layout::{PLANT, PLANTS};
use super::masters::{Masters, shrink_tile};
use super::pack::pack;
use super::resample::Linear;
use super::{BLOSSOM_FILTER, Error};

/// The stages of a plant: the masters' frames from the bud, their last, to the open flower.
pub const STAGES: u16 = 4;
/// The planes with something in them.
pub const PLANES: usize = 5;
/// The side of an image.
const SIDE: u16 = PLANT.cast_unsigned();
const _: () = assert!(SIDE == 16 && PLANTS == SLOTS as usize);

/// The plants of season `season`, over the background `backing`, on the fixed colours `statics`: the
/// bytes of its file.
///
/// # Errors
///
/// A master is missing or is not as it should be.
pub fn encode(masters: &Masters, season: &str, backing: &Backing, statics: &[Rgb]) -> Result<Vec<u8>, Error> {
    let colours: Vec<Lab> = statics.iter().map(|colour| lab(*colour)).collect();
    let mut bytes = Vec::new();
    for place in 0..SLOTS {
        for stage in 0..STAGES {
            let tile = masters.tile(&masters.blossom_path(season, STAGES - 1 - stage, place))?;
            let cell = shrink_tile(&tile, masters.manifest.tile, SIDE, BLOSSOM_FILTER);
            bytes.extend(image(&cell, backing, &colours));
        }
    }
    Ok(pack(&bytes))
}

/// The words of an image, big-endian: for each row the mask and the planes.
fn image(cell: &[Linear], backing: &Backing, colours: &[Lab]) -> Vec<u8> {
    cell.chunks(usize::from(SIDE))
        .flat_map(|row| {
            let mut words = [0_u16; 1 + PLANES];
            for (x, pixel) in row.iter().enumerate().filter(|(_, pixel)| pixel[3] >= COVERED) {
                let index = nearest(colours, oklab(composite(*pixel, backing.colour)));
                let bit = 0x8000 >> x;
                words[0] |= bit;
                for (plane, word) in words[1..].iter_mut().enumerate() {
                    *word |= if index >> plane & 1 == 1 { bit } else { 0 };
                }
            }
            words.into_iter().flat_map(u16::to_be_bytes)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_covered_pixel_has_its_mask_and_the_planes_of_its_colour() {
        let mut cell = vec![[0.0; 4]; 256];
        cell[0] = [1.0; 4];
        cell[17] = [0.0, 0.0, 0.0, 1.0];
        cell[18] = [0.1, 0.1, 0.1, COVERED / 2.0];
        let colours = [lab([0, 0, 0]), lab([128, 0, 0]), lab([0, 128, 0]), lab([255, 255, 255])];
        let bytes = image(&cell, &Backing::plain([0, 0, 0]), &colours);
        assert_eq!(bytes.len(), 16 * 2 * (1 + PLANES));
        assert_eq!(bytes[..6], [0x80, 0, 0x80, 0, 0x80, 0], "white is colour 3, planes 0 and 1");
        assert_eq!(bytes[12..16], [0x40, 0, 0, 0], "black is colour 0, and too thin a pixel is not there");
        assert!(bytes[16..].iter().all(|byte| *byte == 0));
    }
}
