//! The Amiga executable, crunched: `hirahira-assets crunch <stub> <executable> <out>`.
//!
//! The game's Hunk executable weighs about 240 KB, nearly all of it code, and the first disk had
//! three blocks left. Crunched with the LZ of the assets ([`super::pack`]) it takes less than half,
//! and the decoder is already in the game, in assembler (`hirahira_unpack`, `unpack.s`).
//!
//! **The crunched executable** has two hunks: the stub, the code of `amiga/hirahira-amiga/src/stub.s`
//! assembled on its own and copied here as it is, and the payload, a data hunk with every hunk of
//! the executable packed and its relocations. `AmigaDOS` loads both and starts the stub, which:
//!
//! 1. allocates each hunk with its memory type, cleared, from the top of memory (`MEMF_REVERSE`),
//!    so that the payload, freed afterwards, leaves no hole below the game, and with the eight bytes
//!    of a segment's head before it, as `LoadSeg` does;
//! 2. unpacks each hunk's bytes into it, applies the relocations and clears the caches;
//! 3. takes the payload out of its own segment list and gives it back with `UnLoadSeg`;
//! 4. calls the game's first hunk with the registers `AmigaDOS` gave it, and when it returns frees
//!    the hunks and returns the game's code. From the Workbench the game answers the message inside
//!    `Forbid`, as it must, so the stub's code is still there when the game returns to it.
//!
//! **The payload**, big-endian:
//!
//! | Bytes | Content |
//! | --- | --- |
//! | 4 | the hunks, at most [`MAX_HUNKS`] |
//! | 8 per hunk | its size in long words with the memory bits of `HUNK_HEADER` (30 Chip, 31 Fast), then the bytes of its packed stream, 0 for a hunk without data |
//! | | the streams, each padded to an even length |
//! | | the relocation groups: u16 hunk to patch, u16 hunk it points to, u16 count, then `count` steps from the previous offset (0 at the start): a byte, the step in words from 1 to 255, or 0 and the step in four bytes; the group padded to an even length |
//! | 2 | `$FFFF`: the end |

use std::fmt;

use super::pack::pack;

/// The most hunks the stub takes: it keeps their addresses on its stack.
pub const MAX_HUNKS: usize = 16;

const HUNK_CODE: u32 = 0x3E9;
const HUNK_DATA: u32 = 0x3EA;
const HUNK_BSS: u32 = 0x3EB;
const HUNK_RELOC32: u32 = 0x3EC;
const HUNK_SYMBOL: u32 = 0x3F0;
const HUNK_DEBUG: u32 = 0x3F1;
const HUNK_END: u32 = 0x3F2;
const HUNK_HEADER: u32 = 0x3F3;
const HUNK_DREL32: u32 = 0x3F7;
const HUNK_RELOC32SHORT: u32 = 0x3FC;
/// The memory bits of a hunk's size, in the header and in the type word.
const MEMORY: u32 = 0xC000_0000;
/// The end of the relocation groups.
const END: u16 = 0xFFFF;

/// Why an executable cannot be crunched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// It is not a Hunk executable, or it ends early.
    NotExecutable,
    /// A block the stub does not handle, by its type.
    Unsupported(u32),
    /// More hunks than [`MAX_HUNKS`].
    TooManyHunks(usize),
    /// A hunk's bytes or relocations go beyond its size, or point to a hunk that is not there.
    Broken,
    /// The stub is empty, or not made of whole words.
    Stub,
}

impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotExecutable => write!(formatter, "not a Hunk executable"),
            Self::Unsupported(kind) => write!(formatter, "hunk block ${kind:X} is not supported"),
            Self::TooManyHunks(count) => write!(formatter, "{count} hunks, at most {MAX_HUNKS}"),
            Self::Broken => write!(formatter, "a hunk's bytes or relocations do not fit"),
            Self::Stub => write!(formatter, "the stub must be whole words"),
        }
    }
}

impl std::error::Error for Problem {}

/// A hunk of the executable: its size in long words with the memory bits, its bytes, and for each
/// hunk it points to, the offsets of the long words to patch with that hunk's address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hunk {
    /// Long words, with the memory bits 30 and 31.
    pub size: u32,
    /// The bytes it starts with; the rest is zero.
    pub bytes: Vec<u8>,
    /// The relocations: the hunk pointed to and the offsets, in the order of the file.
    pub relocations: Vec<(u32, Vec<u32>)>,
}

impl Hunk {
    /// Its size in bytes.
    #[must_use]
    pub const fn bytes_long(&self) -> usize {
        (self.size & !MEMORY) as usize * 4
    }
}

/// Reads the long words of a file.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn long(&mut self) -> Result<u32, Problem> {
        let word = self.bytes.get(self.at..self.at + 4).ok_or(Problem::NotExecutable)?;
        self.at += 4;
        Ok(u32::from_be_bytes([word[0], word[1], word[2], word[3]]))
    }

    fn word(&mut self) -> Result<u16, Problem> {
        let word = self.bytes.get(self.at..self.at + 2).ok_or(Problem::NotExecutable)?;
        self.at += 2;
        Ok(u16::from_be_bytes([word[0], word[1]]))
    }

    fn take(&mut self, count: usize) -> Result<&[u8], Problem> {
        let bytes = self.bytes.get(self.at..self.at + count).ok_or(Problem::NotExecutable)?;
        self.at += count;
        Ok(bytes)
    }

    const fn done(&self) -> bool {
        self.at >= self.bytes.len()
    }
}

/// The hunks of the Hunk executable `file`, with their relocations.
///
/// # Errors
///
/// [`Problem`] if it is not an executable, or has blocks the stub does not handle: overlays,
/// libraries, extended memory types.
pub fn parse(file: &[u8]) -> Result<Vec<Hunk>, Problem> {
    let mut reader = Reader { bytes: file, at: 0 };
    if reader.long()? != HUNK_HEADER || reader.long()? != 0 {
        return Err(Problem::NotExecutable);
    }
    let count = reader.long()? as usize;
    let (first, last) = (reader.long()?, reader.long()?);
    if first != 0 || last.checked_add(1) != u32::try_from(count).ok() {
        return Err(Problem::NotExecutable);
    }
    if count > MAX_HUNKS {
        return Err(Problem::TooManyHunks(count));
    }
    let mut hunks = Vec::with_capacity(count);
    for _ in 0..count {
        let size = reader.long()?;
        if size & MEMORY == MEMORY {
            return Err(Problem::Unsupported(HUNK_HEADER));
        }
        hunks.push(Hunk { size, ..Hunk::default() });
    }
    let mut current = 0;
    while !reader.done() {
        let kind = reader.long()? & !MEMORY;
        let hunk = hunks.get_mut(current).ok_or(Problem::Broken)?;
        match kind {
            HUNK_CODE | HUNK_DATA => {
                let longs = reader.long()? as usize;
                hunk.bytes = reader.take(longs * 4)?.to_vec();
            }
            HUNK_BSS => {
                reader.long()?;
            }
            HUNK_RELOC32 => loop {
                let offsets = reader.long()? as usize;
                if offsets == 0 {
                    break;
                }
                let target = reader.long()?;
                let offsets = (0..offsets).map(|_| reader.long()).collect::<Result<_, _>>()?;
                hunk.relocations.push((target, offsets));
            },
            HUNK_RELOC32SHORT | HUNK_DREL32 => {
                loop {
                    let offsets = usize::from(reader.word()?);
                    if offsets == 0 {
                        break;
                    }
                    let target = u32::from(reader.word()?);
                    let offsets =
                        (0..offsets).map(|_| reader.word().map(u32::from)).collect::<Result<_, _>>()?;
                    hunk.relocations.push((target, offsets));
                }
                if !reader.at.is_multiple_of(4) {
                    reader.word()?;
                }
            }
            HUNK_SYMBOL => loop {
                let longs = reader.long()? as usize;
                if longs == 0 {
                    break;
                }
                reader.take(longs * 4 + 4)?;
            },
            HUNK_DEBUG => {
                let longs = reader.long()? as usize;
                reader.take(longs * 4)?;
            }
            HUNK_END => current += 1,
            other => return Err(Problem::Unsupported(other)),
        }
    }
    // Every hunk ends: a file cut short is not loaded.
    if current != hunks.len() {
        return Err(Problem::Broken);
    }
    check(&hunks)?;
    Ok(hunks)
}

/// Every hunk's bytes inside its size, every relocation inside its hunk and towards a hunk there is.
fn check(hunks: &[Hunk]) -> Result<(), Problem> {
    let fits = hunks.iter().all(|hunk| {
        hunk.bytes.len() <= hunk.bytes_long()
            && hunk.relocations.iter().all(|(target, offsets)| {
                (*target as usize) < hunks.len()
                    && offsets.iter().all(|&offset| offset as usize + 4 <= hunk.bytes.len())
            })
    });
    if fits { Ok(()) } else { Err(Problem::Broken) }
}

/// The bytes of `hunk` that matter: without the zeros at the end, which the stub's cleared memory
/// already has.
fn trimmed(hunk: &Hunk) -> &[u8] {
    let end = hunk.bytes.iter().rposition(|&byte| byte != 0).map_or(0, |last| last + 1);
    &hunk.bytes[..end]
}

/// The payload of the hunks `hunks` ([`parse`]), as the module describes it.
#[must_use]
pub fn payload(hunks: &[Hunk]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&u32::try_from(hunks.len()).unwrap_or(0).to_be_bytes());
    let streams: Vec<Vec<u8>> = hunks
        .iter()
        .map(|hunk| {
            let bytes = trimmed(hunk);
            if bytes.is_empty() { Vec::new() } else { pack(bytes) }
        })
        .collect();
    for (hunk, stream) in hunks.iter().zip(&streams) {
        out.extend_from_slice(&hunk.size.to_be_bytes());
        out.extend_from_slice(&u32::try_from(stream.len()).unwrap_or(0).to_be_bytes());
    }
    for stream in &streams {
        out.extend_from_slice(stream);
        pad(&mut out);
    }
    for (source, hunk) in hunks.iter().enumerate() {
        let mut by_target: Vec<(u32, Vec<u32>)> = Vec::new();
        for (target, offsets) in &hunk.relocations {
            match by_target.iter_mut().find(|(known, _)| known == target) {
                Some((_, known)) => known.extend_from_slice(offsets),
                None => by_target.push((*target, offsets.clone())),
            }
        }
        for (target, mut offsets) in by_target {
            offsets.sort_unstable();
            for group in offsets.chunks(usize::from(u16::MAX)) {
                group_into(&mut out, source, target, group);
            }
        }
    }
    out.extend_from_slice(&END.to_be_bytes());
    out
}

/// A relocation group, as the module describes it.
fn group_into(out: &mut Vec<u8>, source: usize, target: u32, offsets: &[u32]) {
    for value in [source, target as usize, offsets.len()] {
        out.extend_from_slice(&u16::try_from(value).unwrap_or(0).to_be_bytes());
    }
    let mut previous = 0;
    for &offset in offsets {
        let step = offset - previous;
        match u8::try_from(step / 2) {
            Ok(words) if step % 2 == 0 && words > 0 => out.push(words),
            _ => {
                out.push(0);
                out.extend_from_slice(&step.to_be_bytes());
            }
        }
        previous = offset;
    }
    pad(out);
}

fn pad(out: &mut Vec<u8>) {
    if !out.len().is_multiple_of(2) {
        out.push(0);
    }
}

/// The crunched executable: the stub `stub`, raw 68020 code that runs from where it is loaded,
/// and the payload of the executable `file`.
///
/// # Errors
///
/// [`Problem`] if `file` cannot be crunched ([`parse`]) or the stub is not whole long words.
pub fn crunch(stub: &[u8], file: &[u8]) -> Result<Vec<u8>, Problem> {
    with_stub(stub, &parse(file)?)
}

/// The same for the hunks `hunks` of an executable.
///
/// # Errors
///
/// [`Problem::Stub`] if the stub is not whole long words.
pub fn with_stub(stub: &[u8], hunks: &[Hunk]) -> Result<Vec<u8>, Problem> {
    if stub.is_empty() || !stub.len().is_multiple_of(4) {
        return Err(Problem::Stub);
    }
    let mut payload = payload(hunks);
    while !payload.len().is_multiple_of(4) {
        payload.push(0);
    }
    let longs = |bytes: &[u8]| u32::try_from(bytes.len() / 4).unwrap_or(0);
    let mut out = Vec::with_capacity(stub.len() + payload.len() + 64);
    for long in [HUNK_HEADER, 0, 2, 0, 1, longs(stub), longs(&payload), HUNK_CODE, longs(stub)] {
        out.extend_from_slice(&long.to_be_bytes());
    }
    out.extend_from_slice(stub);
    for long in [HUNK_END, HUNK_DATA, longs(&payload)] {
        out.extend_from_slice(&long.to_be_bytes());
    }
    out.extend_from_slice(&payload);
    out.extend_from_slice(&HUNK_END.to_be_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests;
