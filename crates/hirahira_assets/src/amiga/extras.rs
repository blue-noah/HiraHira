//! The extras of the optional second disk: `extras.hhx`, which goes on the disk `HiraHiraExtra`
//! as `HiraHira.ext`. The first disk plays alone; if the game finds this file, next to the
//! executable or on the volume `HiraHiraExtra:`, it reads from it, season by season, what the first
//! disk has no room for: today the sway frames of the falling pair ([`super::banks::sway`]),
//! tomorrow the animation of the flowers at rest and the stems between equal neighbours.
//!
//! **The file** is a container with a table of contents, all big-endian:
//!
//! | Byte | Content |
//! | --- | --- |
//! | 0 | `HHEX` |
//! | 4 | u16: version, [`VERSION`] |
//! | 6 | u16: the entries of the table |
//! | 8 | the entries, [`ENTRY`] bytes each: u16 season (0 spring … 3 winter), u16 kind, u32 base, u32 offset of the section from the start of the file, u32 its length |
//! | | the sections, one after the other, in the order of the table |
//!
//! **The kinds** say what a section holds; a reader skips the kinds it does not know, so a new
//! kind does not break the games already on the disks, and the version changes only if the header
//! or the entries change shape. [`SWAY`] is the first kind, [`SOUNDS`] the second.
//!
//! **The base** is the fingerprint ([`fingerprint`], 32-bit FNV-1a) of the file of the first disk
//! that the section was made for: for the sway frames, the season's `sprites-<season>.hhb`, whose
//! banks give the frames their colours. A game whose first disk has other banks does not use the
//! section; it plays without it, as without the second disk.

/// The container's version.
pub const VERSION: u16 = 1;
/// The bytes of the header, before the table.
pub const HEADER: usize = 8;
/// The bytes of an entry of the table.
pub const ENTRY: usize = 16;
/// The kind of the sway frames of the falling pair: the section of [`super::banks::sway`].
pub const SWAY: u16 = 1;
/// The kind of the sounds, `sounds.hha` whole ([`super::sounds`]): one section, in the entry of
/// spring, with base 0, as it belongs to no file of the first disk.
pub const SOUNDS: u16 = 2;

/// A section of the extras: the season, the kind, the fingerprint of the file of the first disk it
/// was made for, and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// The season, 0 spring to 3 winter.
    pub season: u16,
    /// The kind of section, such as [`SWAY`].
    pub kind: u16,
    /// The fingerprint of the file of the first disk it belongs to.
    pub base: u32,
    /// The section.
    pub bytes: Vec<u8>,
}

/// The 32-bit FNV-1a fingerprint of `bytes`: the base of a section.
#[must_use]
pub fn fingerprint(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811C_9DC5_u32, |hash, byte| (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193))
}

/// The extras file with sections `sections`, in their order.
#[must_use]
pub fn encode(sections: &[Section]) -> Vec<u8> {
    let long = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
    let mut file = b"HHEX".to_vec();
    file.extend(VERSION.to_be_bytes());
    file.extend(u16::try_from(sections.len()).unwrap_or(u16::MAX).to_be_bytes());
    let mut offset = HEADER + ENTRY * sections.len();
    for section in sections {
        file.extend(section.season.to_be_bytes());
        file.extend(section.kind.to_be_bytes());
        file.extend(section.base.to_be_bytes());
        file.extend(long(offset).to_be_bytes());
        file.extend(long(section.bytes.len()).to_be_bytes());
        offset += section.bytes.len();
    }
    for section in sections {
        file.extend(&section.bytes);
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fingerprint_is_fnv_1a() {
        assert_eq!(fingerprint(b""), 0x811C_9DC5);
        assert_eq!(fingerprint(b"a"), 0xE40C_292C);
        assert_eq!(fingerprint(b"foobar"), 0xBF9C_F968);
    }

    #[test]
    fn the_table_says_where_each_section_is() {
        let sections = [
            Section { season: 0, kind: SWAY, base: 0x0102_0304, bytes: vec![7, 8, 9] },
            Section { season: 3, kind: 9, base: 0, bytes: vec![5] },
        ];
        let file = encode(&sections);
        assert_eq!(&file[..8], b"HHEX\0\x01\0\x02");
        let table = HEADER + 2 * ENTRY;
        assert_eq!(&file[8..24], &[0, 0, 0, 1, 1, 2, 3, 4, 0, 0, 0, 40, 0, 0, 0, 3]);
        assert_eq!(&file[24..40], &[0, 3, 0, 9, 0, 0, 0, 0, 0, 0, 0, 43, 0, 0, 0, 1]);
        assert_eq!(&file[table..], &[7, 8, 9, 5]);
        assert_eq!(encode(&[]), b"HHEX\0\x01\0\0");
    }
}
