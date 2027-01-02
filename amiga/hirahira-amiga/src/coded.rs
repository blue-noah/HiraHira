//! The decoder of the paintings' stream: the LZ of [`crate::unpack`] with its tokens and its
//! literals in Huffman codes.
//!
//! The encoder is `pack_coded` in `pack.rs` of `hirahira_assets`, which includes this file in its
//! tests with `#[path]`: that is why it uses only `core` on the Amiga and nothing of the crate.
//!
//! In a painting a token is 43 % of the stream and takes 6.3 bits on average, a literal 5: in codes
//! of their own the four gardens are 12 % smaller. Distances and lengths stay as they are, because
//! their bytes are nearly random and a code would not pay for its table. A code is at most
//! [`BITS`] long, so one look at a table gives the symbol and the length of its code: that is what
//! the 68020 can afford.
//!
//! The stream, numbers big-endian:
//!
//! | byte | content |
//! |------|---------|
//! | 0    | u32: the bytes of the codes |
//! | 4    | the length of the code of each token, from 0 to 255: a nibble each, the even one high, 0 if it is never used |
//! | 132  | the same for the literals |
//! | 260  | the codes of tokens and literals, in the order in which they are read, from the highest bit of each byte |
//! | then | the rest of the sequences, as in [`crate::unpack`]: nibbles, bytes and words |
//!
//! The codes are canonical: in order of length, and of symbol within a length, they count up from
//! zero. They must be complete: every [`BITS`] bits begin with one of them, so the decoder never
//! meets a code that does not exist.
//!
//! On the Amiga the sequences are decoded by the assembler of `coded.s` (`hirahira_coded`), which
//! does the same as [`Decoder::step`] below.

#[cfg(not(target_arch = "m68k"))]
use core::ops::ControlFlow;

/// The longest code.
pub const BITS: usize = 11;
/// The entries of a table: one for every value of [`BITS`] bits.
pub const TABLE: usize = 1 << BITS;
/// The tables of the tokens and then of the literals: in each entry the symbol in the high byte
/// and the length of its code in the low one.
pub type Tables = [u16; 2 * TABLE];

/// The bytes of the lengths of an alphabet.
const LENGTHS: usize = 128;
/// Where the codes begin.
const CODES: usize = 4 + 2 * LENGTHS;
/// The longest distance: how much of the output must stay behind the sequence.
const WINDOW: usize = 65_536;

/// Fills `table` from the lengths `lengths` of the codes. False if they are not those of a
/// complete code.
fn fill(lengths: &[u8], table: &mut [u16]) -> bool {
    let length = |symbol: usize| {
        let pair = lengths.get(symbol / 2).copied().unwrap_or(0);
        usize::from(if symbol % 2 == 0 { pair >> 4 } else { pair & 15 })
    };
    let mut counts = [0_usize; 16];
    for symbol in 0..256 {
        counts[length(symbol)] += 1;
    }
    // Where the codes of each length begin in the table.
    let mut next = [0_usize; BITS + 1];
    let mut end = 0;
    for bits in 1..=BITS {
        next[bits] = end;
        end += counts[bits] << (BITS - bits);
    }
    if end != TABLE || table.len() != TABLE || counts[BITS + 1..].iter().any(|&count| count > 0) {
        return false;
    }
    for symbol in 0..=255_u8 {
        let bits = length(usize::from(symbol));
        if bits > 0 {
            let span = 1 << (BITS - bits);
            #[allow(clippy::cast_possible_truncation, reason = "at most 11")]
            let entry = u16::from(symbol) << 8 | bits as u16;
            table[next[bits]..next[bits] + span].fill(entry);
            next[bits] += span;
        }
    }
    true
}

/// How a round of [`Decoder::step`] ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// What comes next does not fit in the output: it is in [`Decoder::waiting`].
    Full,
    /// The stream has ended.
    End,
    /// The stream is broken: it stops before its end, copies from before the start of the output
    /// or repeats a distance that does not exist.
    Broken,
}

/// What a round begins with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Waiting {
    /// A new sequence.
    Sequence,
    /// The literals of the sequence of this token, this many, which did not fit.
    Literals(u8, usize),
    /// A copy of this length from this distance, which did not fit.
    Copy(usize, usize),
}

/// The state between one round and the next. Nothing is read twice: what did not fit in the
/// output waits for the next round, so the loop has no state to save at every sequence.
struct Decoder<'a> {
    codes: &'a [u8],
    bytes: &'a [u8],
    tables: &'a Tables,
    /// The next bit of the codes and the next byte of the rest.
    bit: usize,
    at: usize,
    /// The low nibble left over from a byte already read.
    held: Option<u8>,
    distance: usize,
    waiting: Waiting,
}

impl<'a> Decoder<'a> {
    /// The decoder of `packed`, with its tables in `tables`; none if its head is broken.
    fn new(packed: &'a [u8], tables: &'a mut Tables) -> Option<Self> {
        let (head, rest) = packed.split_at_checked(CODES)?;
        let size = usize::try_from(u32::from_be_bytes(*head.first_chunk()?)).ok()?;
        let (codes, bytes) = rest.split_at_checked(size)?;
        let (tokens, literals) = tables.split_at_mut(TABLE);
        if !fill(&head[4..4 + LENGTHS], tokens) || !fill(&head[4 + LENGTHS..], literals) {
            return None;
        }
        Some(Self {
            codes,
            bytes,
            tables,
            bit: 0,
            at: 0,
            held: None,
            distance: 0,
            waiting: Waiting::Sequence,
        })
    }
}

#[cfg(not(target_arch = "m68k"))]
impl Decoder<'_> {
    /// The next symbol of the alphabet whose table begins at `table`.
    fn symbol(&mut self, table: usize) -> Option<u8> {
        let byte = |at: usize| u32::from(self.codes.get(at).copied().unwrap_or(0));
        let first = self.bit / 8;
        if first >= self.codes.len() {
            return None;
        }
        let bits = byte(first) << 16 | byte(first + 1) << 8 | byte(first + 2);
        let index = (bits >> (24 - BITS - self.bit % 8)) as usize % TABLE;
        let [symbol, length] = self.tables[table + index].to_be_bytes();
        self.bit += usize::from(length);
        Some(symbol)
    }

    fn byte(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(byte)
    }

    fn nibble(&mut self) -> Option<u8> {
        if let Some(low) = self.held.take() {
            return Some(low);
        }
        let byte = self.byte()?;
        self.held = Some(byte & 15);
        Some(byte >> 4)
    }

    fn word(&mut self) -> Option<usize> {
        Some(usize::from(u16::from_be_bytes([self.byte()?, self.byte()?])))
    }

    /// An extended number, as in [`crate::unpack`].
    fn extended(&mut self, base: usize) -> Option<usize> {
        let nibble = self.nibble()?;
        if nibble < 15 {
            return Some(base + usize::from(nibble));
        }
        let byte = self.byte()?;
        if byte < 255 {
            return Some(base + 15 + usize::from(byte));
        }
        self.word()
    }

    /// Decodes into `out` from `*written` onwards, until the stream ends or something does not fit.
    fn step(&mut self, out: &mut [u8], written: &mut usize) -> Step {
        loop {
            match self.sequence(out, written) {
                Some(ControlFlow::Continue(())) => {}
                Some(ControlFlow::Break(stop)) => return stop,
                None => return Step::Broken,
            }
        }
    }

    /// A sequence, or what is left of it: why decoding stops after it, if it does; none if the
    /// stream is broken.
    fn sequence(&mut self, out: &mut [u8], written: &mut usize) -> Option<ControlFlow<Step>> {
        let (length, distance) = match core::mem::replace(&mut self.waiting, Waiting::Sequence) {
            Waiting::Copy(length, distance) => (length, distance),
            begun => {
                let (token, literals) = if let Waiting::Literals(token, literals) = begun {
                    (token, literals)
                } else {
                    let token = self.symbol(0)?;
                    let literals = usize::from(token >> 3 & 3);
                    (token, if literals == 3 { self.extended(3)? } else { literals })
                };
                let Some(room) = out.get_mut(*written..*written + literals) else {
                    self.waiting = Waiting::Literals(token, literals);
                    return Some(ControlFlow::Break(Step::Full));
                };
                for literal in room {
                    *literal = self.symbol(TABLE)?;
                }
                *written += literals;
                let mut length = usize::from(token & 7) + 2;
                if length == 9 {
                    length = self.extended(9)?;
                    if length < 2 {
                        // Word 0 is the end; word 1, a sequence without a copy.
                        let end = length == 0;
                        return Some(if end {
                            ControlFlow::Break(Step::End)
                        } else {
                            ControlFlow::Continue(())
                        });
                    }
                }
                (length, self.far(token >> 5)?)
            }
        };
        let from = written.checked_sub(distance)?;
        let end = *written + length;
        if end > out.len() {
            self.waiting = Waiting::Copy(length, distance);
            return Some(ControlFlow::Break(Step::Full));
        }
        self.distance = distance;
        // Forwards, one byte at a time: a copy that overlaps what it writes repeats.
        for at in 0..length {
            out[*written + at] = out[from + at];
        }
        *written = end;
        Some(ControlFlow::Continue(()))
    }

    /// The distance of kind `kind`.
    fn far(&mut self, kind: u8) -> Option<usize> {
        let z = usize::from(kind & 1);
        match kind >> 1 {
            0 => Some((usize::from(self.nibble()?) << 1 | z) + 1),
            1 => Some((z << 8 | usize::from(self.byte()?)) + 1),
            2 => Some((usize::from(self.nibble()?) << 9 | z << 8 | usize::from(self.byte()?)) + 513),
            _ if kind == 6 => Some(self.word()? + 1),
            _ => (self.distance > 0).then_some(self.distance),
        }
    }
}

/// The state of the assembler decoder, in this order (`coded.s`).
#[cfg(target_arch = "m68k")]
#[repr(C)]
struct State {
    bytes: *const u8,
    out: *mut u8,
    out_start: *mut u8,
    out_end: *mut u8,
    codes: *const u8,
    bit: u32,
    bits: u32,
    tables: *const u16,
    distance: u32,
    held: i32,
    waiting: u32,
    token: u32,
    length: u32,
    far: u32,
}

#[cfg(target_arch = "m68k")]
unsafe extern "C" {
    /// Decodes up to the end of the stream or of the output: 0 if what comes next does not fit, 1
    /// at the end, 2 if the stream is broken.
    fn hirahira_coded(state: *mut State) -> u32;
}

#[cfg(target_arch = "m68k")]
impl Decoder<'_> {
    /// The same round, with the assembler of `coded.s`.
    #[allow(clippy::cast_possible_truncation, reason = "sizes of 32 bits; a token is a byte")]
    fn step(&mut self, out: &mut [u8], written: &mut usize) -> Step {
        let range = out.as_mut_ptr_range();
        let (waiting, token, length, far) = match self.waiting {
            Waiting::Sequence => (0, 0, 0, 0),
            Waiting::Literals(token, count) => (1, u32::from(token), count as u32, 0),
            Waiting::Copy(length, distance) => (2, 0, length as u32, distance as u32),
        };
        let mut state = State {
            bytes: self.bytes.as_ptr().wrapping_add(self.at),
            out: range.start.wrapping_add(*written),
            out_start: range.start,
            out_end: range.end,
            codes: self.codes.as_ptr(),
            bit: self.bit as u32,
            bits: self.codes.len() as u32 * 8,
            tables: self.tables.as_ptr(),
            distance: self.distance as u32,
            held: self.held.map_or(-1, i32::from),
            waiting,
            token,
            length,
            far,
        };
        // SAFETY: the pointers come from the stream, the tables and `out`, valid and as long as
        // they say; the assembler writes only to `out`. In a broken stream it can read past the
        // ends of the codes and of the rest, at most what fills `out`: memory like any other on the
        // Amiga, which has no protection, and the round is refused below.
        let result = unsafe { hirahira_coded(&raw mut state) };
        self.at = (state.bytes as usize).wrapping_sub(self.bytes.as_ptr() as usize);
        self.bit = state.bit as usize;
        self.held = u8::try_from(state.held).ok();
        self.distance = state.distance as usize;
        self.waiting = match state.waiting {
            1 => Waiting::Literals(state.token as u8, state.length as usize),
            2 => Waiting::Copy(state.length as usize, state.far as usize),
            _ => Waiting::Sequence,
        };
        *written = (state.out as usize).wrapping_sub(range.start as usize);
        if self.at > self.bytes.len() || self.bit > self.codes.len() * 8 {
            return Step::Broken;
        }
        match result {
            0 => Step::Full,
            1 => Step::End,
            _ => Step::Broken,
        }
    }
}

/// Decodes `packed` without keeping the whole output: it writes it into `buffer`, and passes to
/// `emit` each row of `row` bytes as soon as it is complete, with its number; at the end also the
/// last half row, if there is one. When `buffer` is full, the last 64 KB, the longest distance, go
/// back to the start, and decoding carries on after them. `buffer` must hold 64 KB plus the longest
/// run of literals or copy, at most 64 KB more; with a 237 KB buffer a 320 KB painting moves only
/// once. The tables of the codes go into `tables`. Says how many bytes it wrote; none if the stream
/// is broken or the buffer is short.
pub fn unpack_rows(
    packed: &[u8],
    tables: &mut Tables,
    buffer: &mut [u8],
    row: usize,
    mut emit: impl FnMut(usize, &[u8]),
) -> Option<usize> {
    if row == 0 {
        return None;
    }
    let mut decoder = Decoder::new(packed, tables)?;
    let (mut written, mut emitted, mut rows, mut moved) = (0, 0, 0, 0);
    loop {
        let step = decoder.step(buffer, &mut written);
        while emitted + row <= written {
            emit(rows, &buffer[emitted..emitted + row]);
            emitted += row;
            rows += 1;
        }
        match step {
            Step::End => {
                if emitted < written {
                    emit(rows, &buffer[emitted..written]);
                }
                return Some(moved + written);
            }
            Step::Broken => return None,
            Step::Full => {
                let keep = written.saturating_sub(WINDOW).min(emitted);
                if keep == 0 {
                    return None;
                }
                buffer.copy_within(keep..written, 0);
                (written, emitted, moved) = (written - keep, emitted - keep, moved + keep);
            }
        }
    }
}

/// The whole output of `packed`, for the tools and the tests; none if the stream is broken.
#[cfg(not(target_arch = "m68k"))]
#[must_use]
pub fn unpack_all(packed: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer = vec![0; 4 * WINDOW];
    unpack_rows(packed, &mut [0; 2 * TABLE], &mut buffer, 4096, |_, bytes| out.extend_from_slice(bytes))?;
    Some(out)
}
