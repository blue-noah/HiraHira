//! The loader's pictures, `loader.hhl` ([`crate::fubuki`]), where the first part of the program
//! carries them ([`crate::start`], ADR 0044): all but the fronts of the season changes, which the
//! start does not show and stay on the disk, at the start of `HiraHira.dat`.

use crate::fubuki;

const LOADER: &[u8] = include_bytes!("../../../assets/build/amiga/loader.hhl");
/// The part of [`LOADER`] left on the disk: from the end of the start's front to the first season's
/// colours, as `hirahira_assets::amiga::loader::changes` cuts it.
const CHANGES: [usize; 2] = [entry(fubuki::FRONTS + 1), entry(fubuki::SEASONS)];
/// Its bytes.
pub const CHANGES_BYTES: usize = CHANGES[1] - CHANGES[0];

/// Where section `index` of [`LOADER`] starts.
const fn entry(index: usize) -> usize {
    let at = 8 + 12 * index;
    (LOADER[at] as usize) << 24
        | (LOADER[at + 1] as usize) << 16
        | (LOADER[at + 2] as usize) << 8
        | LOADER[at + 3] as usize
}

/// The rest, one part after the other.
static PICTURES: [u8; LOADER.len() - CHANGES_BYTES] = {
    let mut pictures = [0; LOADER.len() - CHANGES_BYTES];
    let mut at = 0;
    while at < pictures.len() {
        pictures[at] = LOADER[if at < CHANGES[0] { at } else { at + CHANGES_BYTES }];
        at += 1;
    }
    pictures
};

/// Where byte `offset` of `loader.hhl` is on the disk, if it is there.
#[must_use]
pub fn on_disk(offset: u32) -> Option<u32> {
    let offset = offset as usize;
    #[allow(clippy::cast_possible_truncation, reason = "a few KB")]
    (CHANGES[0]..CHANGES[1]).contains(&offset).then(|| (offset - CHANGES[0]) as u32)
}

/// Copies each piece of `pieces`, from its byte of `loader.hhl`, into its buffer: false if one is not
/// here.
#[cfg_attr(target_arch = "m68k", optimize(size))]
pub fn read(pieces: &mut [(u32, &mut [u8])]) -> bool {
    pieces.iter_mut().all(|(offset, buffer)| {
        let here = on_disk(*offset).is_none();
        let offset = *offset as usize;
        let at = if offset < CHANGES[0] { offset } else { offset.saturating_sub(CHANGES_BYTES) };
        PICTURES.get(at..at + buffer.len()).filter(|_| here).is_some_and(|piece| {
            buffer.copy_from_slice(piece);
            true
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_section_is_in_the_program_or_on_the_disk() {
        for index in 0..fubuki::SECTIONS {
            let (at, length, _) = fubuki::entry(LOADER, index).unwrap();
            let mut buffer = vec![0; length];
            let here = read(&mut [(u32::try_from(at).unwrap(), &mut buffer)]);
            let change = (fubuki::FRONTS + 1..fubuki::SEASONS).contains(&index);
            assert_eq!(here, !change, "section {index}");
            if here {
                assert!(buffer == LOADER[at..at + length], "section {index}");
            } else {
                assert_eq!(
                    on_disk(u32::try_from(at).unwrap()),
                    Some(u32::try_from(at - CHANGES[0]).unwrap())
                );
            }
        }
    }
}
