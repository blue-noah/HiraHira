//! The second part of the program, in `HiraHira.gme`: read by the first, which shows the loader
//! meanwhile, unpacked into memory of its own and joined to the first by the relocations. The two
//! parts are linked as one program, which `hirahira_assets::amiga::split` divides.
//!
//! **`HiraHira.gme`** holds what the start reads, in the order it reads it, so that the disk opens
//! one file and its head goes forward only: [`HEAD`] bytes, `HHGM` and the length of each of the
//! three pieces, then the sounds, right after them, the second part and the title screen's pictures.
//! The last two, and the end, are at a multiple of [`BLOCK`]: the disk reads whole blocks straight to
//! their place, in one go.
//!
//! **The second part** is a payload of `hirahira_assets::amiga::crunch`, big-endian: the number of
//! hunks; for each its size in long words, with the memory bits 30, Chip, and 31, Fast, and the
//! bytes of its packed stream; the streams; the relocations. The first [`FIRST`] hunks are those of
//! the first part, already in memory, and are empty here. Here it is read, tested on the Mac.

use core::ops::Range;

/// The hunks of the first part, and of both.
pub const FIRST: usize = 3;
pub const ALL: usize = 2 * FIRST;
/// The head of `HiraHira.gme`.
pub const HEAD: usize = 16;

/// The block of the disk.
pub const BLOCK: usize = 512;

/// Where the pieces of `HiraHira.gme` are and how long they are: the sounds, the second part, the
/// title screen.
#[must_use]
#[cfg_attr(target_arch = "m68k", optimize(size))]
pub fn pieces(head: &[u8]) -> Option<[Range<usize>; 3]> {
    let mut at = HEAD;
    head.starts_with(b"HHGM").then(|| {
        core::array::from_fn(|piece| {
            let start = at;
            let end = start + long(head, 4 + 4 * piece) as usize;
            at = end.next_multiple_of(BLOCK);
            start..end
        })
    })
}

fn long(bytes: &[u8], at: usize) -> u32 {
    bytes.get(at..at + 4).map_or(0, |long| u32::from_be_bytes([long[0], long[1], long[2], long[3]]))
}

/// A hunk to load: its bytes in memory, the kind of memory, and where its stream is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hunk {
    pub size: usize,
    pub chip: bool,
    pub stream: Range<usize>,
}

/// The hunks of the second part `payload`, and where its relocations start: none if it is not one.
#[must_use]
#[cfg_attr(target_arch = "m68k", optimize(size))]
pub fn hunks(payload: &[u8]) -> Option<([Hunk; FIRST], usize)> {
    if long(payload, 0) as usize != ALL {
        return None;
    }
    let mut at = 4 + 8 * ALL;
    let hunks = core::array::from_fn(|index| {
        let entry = 4 + 8 * (FIRST + index);
        let (size, length) = (long(payload, entry), long(payload, entry + 4) as usize);
        let stream = at..at + length;
        at += length.next_multiple_of(2);
        Hunk { size: (size & 0x3FFF_FFFF) as usize * 4, chip: size >> 30 & 1 == 1, stream }
    });
    (at < payload.len()).then_some((hunks, at))
}

/// Tells `patch` every long word to relocate: the hunk it is in, its offset and the hunk whose
/// address it takes. `groups` are the relocations of the payload, until their end: false if they do
/// not end.
#[cfg_attr(target_arch = "m68k", optimize(size))]
pub fn relocate(groups: &[u8], mut patch: impl FnMut(usize, usize, usize)) -> bool {
    let word =
        |at: usize| groups.get(at..at + 2).map(|word| usize::from(word[0]) << 8 | usize::from(word[1]));
    let mut at = 0;
    loop {
        let Some(source) = word(at) else { return false };
        if source == 0xFFFF {
            return true;
        }
        let (Some(target), Some(count)) = (word(at + 2), word(at + 4)) else { return false };
        if source >= ALL || target >= ALL {
            return false;
        }
        at += 6;
        let mut offset = 0;
        for _ in 0..count {
            match groups.get(at) {
                Some(0) if at + 5 <= groups.len() => {
                    offset += long(groups, at + 1) as usize;
                    at += 5;
                }
                Some(&words) if words > 0 => {
                    offset += 2 * usize::from(words);
                    at += 1;
                }
                _ => return false,
            }
            patch(source, offset, target);
        }
        at = at.next_multiple_of(2);
    }
}

#[cfg(target_arch = "m68k")]
pub use self::machine::Part;

#[cfg(target_arch = "m68k")]
mod machine {
    use super::{ALL, FIRST, hunks, relocate};
    use crate::memory::Memory;
    use crate::sys::exec;
    use crate::unpack::unpack_slices;

    unsafe extern "C" {
        // Where the hunks of the first part start: the linker script of split.rs.
        static hirahira_text: u8;
        static hirahira_data: u8;
        static hirahira_bss: u8;
    }

    /// How much is unpacked between two steps of the loader: about 15 ms on the stock A1200.
    const SLICE: usize = 4096;

    /// The second part in memory: its hunks, which must stay as long as anything in them can run.
    #[derive(Debug)]
    pub struct Part {
        #[expect(dead_code, reason = "kept, not read: the program's code and data")]
        hunks: [Memory; FIRST],
    }

    impl Part {
        /// Loads the second part from `payload`, calling `pulse` between a slice and the next: none
        /// if there is no memory for it or it is broken, and then nothing is touched.
        ///
        /// # Safety
        ///
        /// `payload` was made with this very program, and is loaded once.
        #[optimize(size)]
        pub unsafe fn load(payload: &[u8], mut pulse: impl FnMut()) -> Option<Self> {
            let (table, groups) = hunks(payload)?;
            // From the top, so that the memory of the start, given back, leaves no hole below.
            let memory = |index: usize| {
                let kind = if table[index].chip { exec::MEMF_CHIP } else { exec::MEMF_PUBLIC };
                Memory::if_free(table[index].size, kind | exec::MEMF_CLEAR | exec::MEMF_REVERSE)
            };
            let mut hunks = [memory(0)?, memory(1)?, memory(2)?];
            for (hunk, entry) in hunks.iter_mut().zip(&table) {
                if !entry.stream.is_empty() {
                    unpack_slices(payload.get(entry.stream.clone())?, hunk.bytes_mut(), SLICE, &mut pulse)?;
                }
            }
            let bases: [u32; ALL] = [
                &raw const hirahira_text as u32,
                &raw const hirahira_data as u32,
                &raw const hirahira_bss as u32,
                hunks[0].start() as u32,
                hunks[1].start() as u32,
                hunks[2].start() as u32,
            ];
            let bases = core::hint::black_box(bases);
            let whole = relocate(&payload[groups..], |source, offset, target| {
                let at = (bases[source] + offset as u32) as *mut u32;
                // SAFETY: a long word of the program, at an even address, that waits for the
                // address of its hunk.
                unsafe { at.write_volatile(at.read_volatile().wrapping_add(bases[target])) };
            });
            exec::cache_clear();
            whole.then_some(Self { hunks })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_tells_where_the_three_pieces_are() {
        let mut head = *b"HHGM\0\0\x1F\xAB\0\x01\0\0\0\0\xDF\x0D";
        assert_eq!(pieces(&head), Some([16..8123, 8192..73_728, 73_728..130_829]));
        head[0] = b'X';
        assert_eq!(pieces(&head), None);
        assert_eq!(pieces(b"HH"), None);
    }

    /// A payload whose first three hunks are empty, as the first part's are.
    fn payload(hunks: [(u32, &[u8]); FIRST], relocations: &[u8]) -> Vec<u8> {
        let mut table = vec![0, 0, 0, 6];
        let mut streams = Vec::new();
        for (size, stream) in [(0, &b""[..]); FIRST].into_iter().chain(hunks) {
            table.extend_from_slice(&size.to_be_bytes());
            table.extend_from_slice(&u32::try_from(stream.len()).unwrap().to_be_bytes());
            streams.extend_from_slice(stream);
            streams.resize(streams.len().next_multiple_of(2), 0);
        }
        [table, streams, relocations.to_vec()].concat()
    }

    #[test]
    fn the_hunks_have_their_size_their_memory_and_their_stream() {
        let payload = payload([(3, b"abc"), (0x4000_0002, b"de"), (5, b"")], &[0xFF, 0xFF]);
        let (hunks, groups) = hunks(&payload).unwrap();
        let read: Vec<(usize, bool, &[u8])> =
            hunks.iter().map(|hunk| (hunk.size, hunk.chip, &payload[hunk.stream.clone()])).collect();
        assert_eq!(read, [(12, false, &b"abc"[..]), (8, true, b"de"), (20, false, b"")]);
        assert_eq!(payload[groups..], [0xFF, 0xFF]);
        assert_eq!(super::hunks(&payload[..groups]), None, "without relocations it is cut short");
        assert_eq!(super::hunks(&[0, 0, 0, 2]), None);
    }

    fn patches(groups: &[u8]) -> Option<Vec<(usize, usize, usize)>> {
        let mut patches = Vec::new();
        relocate(groups, |source, offset, target| patches.push((source, offset, target))).then_some(patches)
    }

    #[test]
    fn the_relocations_go_by_steps_short_and_long() {
        let groups = [
            &[0, 3, 0, 1, 0, 3, 1, 0, 0, 1, 0, 1, 255][..],
            &[0], // The first group, of an odd length, is padded.
            &[0, 0, 0, 5, 0, 1, 0, 0, 0, 0, 0, 0xEE],
            &[0xFF, 0xFF],
        ]
        .concat();
        // The second group has nine bytes after its head, so its last byte is the padding.
        assert_eq!(patches(&groups), Some(vec![(3, 2, 1), (3, 2 + 65_537, 1), (3, 66_049, 1), (0, 0, 5)]));
        for length in 0..groups.len() - 1 {
            assert_eq!(patches(&groups[..length]), None, "cut at {length}");
        }
    }

    #[test]
    fn a_hunk_that_is_not_there_is_refused() {
        assert_eq!(patches(&[0, 6, 0, 0, 0, 0, 0xFF, 0xFF]), None);
        assert_eq!(patches(&[0, 0, 0, 6, 0, 0, 0xFF, 0xFF]), None);
    }
}
