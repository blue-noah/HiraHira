//! The decoder of the assets' LZ format: `.hhp` paintings and `.hhs` sheets.
//!
//! The encoder is `pack.rs` of `hirahira_assets`, which includes this file in its tests with
//! `#[path]` to test the round trip: that is why it uses only `core`, does not allocate, and has
//! no `unsafe` code outside the Amiga.
//!
//! On the Amiga the sequences are decoded by the assembler of `unpack.s` (`hirahira_unpack`), which
//! does the same as [`Decoder::step`] below. On the stock A1200 the code sits in Chip RAM, and the
//! 68020 reads only tight loops from its 256-byte cache: the Rust decoder, with all its checks,
//! cost about 3000 cycles per sequence, and a painting 11 seconds.
//!
//! The format works on bytes and nibbles, like LZ4 and LZSA2. The stream is a series of
//! sequences; each has literals, copied as they are, and then a copy of bytes already written:
//!
//! 1. the **token**, a byte `OOO LL MMM`: the distance kind (`OOO`), the literals from 0 to 2 or 3
//!    for "more" (`LL`), the copy length minus 2, from 0 to 6, or 7 for "more" (`MMM`);
//! 2. if `LL` is 3, the literals are 3 plus a nibble; if the nibble is 15, 18 plus a byte; if the
//!    byte is 255, a 16-bit word;
//! 3. the literals;
//! 4. if `MMM` is 7, the length is 9 plus a nibble; if the nibble is 15, 24 plus a byte; if the
//!    byte is 255, a 16-bit word. Word 0 is the **end** of the stream, word 1 says that the
//!    sequence has no copy (needed after 65 535 literals in a row);
//! 5. the backward distance, by `OOO` (`Z` is the low bit of `OOO`):
//!    - `00Z`: a nibble, `((nibble << 1) | Z) + 1`, from 1 to 32;
//!    - `01Z`: a byte, `((Z << 8) | byte) + 1`, from 1 to 512;
//!    - `10Z`: a nibble and a byte, `((nibble << 9) | (Z << 8) | byte) + 513`, from 513 to 8704;
//!    - `110`: a word, `word + 1`, from 1 to 65 536;
//!    - `111`: the same distance as the previous copy.
//!
//! Words are big-endian. Nibbles go in pairs in a byte, high one first: the first nibble of a pair
//! takes the next byte of the stream, the second uses the low half of the same byte, wherever it
//! is. A copy may overlap what it writes (distance shorter than the length): it copies one byte at
//! a time, forwards, and repeats the last bytes.

/// The stream to read: the position and the low nibble left over from a byte already read.
#[derive(Clone, Copy)]
struct Input<'a> {
    bytes: &'a [u8],
    at: usize,
    held: Option<u8>,
}

#[cfg(not(target_arch = "m68k"))]
impl<'a> Input<'a> {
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
        let high = self.byte()?;
        let low = self.byte()?;
        Some(usize::from(u16::from_be_bytes([high, low])))
    }

    /// An extended number: `base` plus a nibble; if the nibble is 15, `base + 15` plus a byte; if
    /// the byte is 255, a word.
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

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let slice = self.bytes[self.at..].get(..count)?;
        self.at += count;
        Some(slice)
    }
}

/// How a round of [`Decoder::step`] ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// The next sequence does not fit in the output: the stream stopped before it.
    Full,
    /// The stream has ended.
    End,
    /// The stream is broken: it stops before its end, copies from before the start of the output
    /// or repeats a distance that does not exist.
    Broken,
}

/// The state between one round and the next: the stream and the last distance.
struct Decoder<'a> {
    input: Input<'a>,
    distance: usize,
}

impl<'a> Decoder<'a> {
    const fn new(packed: &'a [u8]) -> Self {
        Self { input: Input { bytes: packed, at: 0, held: None }, distance: 0 }
    }

    /// Decodes whole sequences into `out` from `*written` onwards, until the stream ends or the
    /// next one does not fit; then it leaves it as it was, for the next round.
    #[cfg(not(target_arch = "m68k"))]
    fn step(&mut self, out: &mut [u8], written: &mut usize) -> Step {
        loop {
            let (input, distance) = (self.input, self.distance);
            match self.sequence(out, written) {
                Ok(()) => {}
                Err(Step::Full) => {
                    (self.input, self.distance) = (input, distance);
                    return Step::Full;
                }
                Err(stop) => return stop,
            }
        }
    }

    /// One sequence, or why decoding stops before the next.
    #[cfg(not(target_arch = "m68k"))]
    fn sequence(&mut self, out: &mut [u8], written: &mut usize) -> Result<(), Step> {
        let input = &mut self.input;
        let token = input.byte().ok_or(Step::Broken)?;
        let mut literals = usize::from(token >> 3 & 3);
        if literals == 3 {
            literals = input.extended(3).ok_or(Step::Broken)?;
        }
        let end = *written + literals;
        if end > out.len() {
            return Err(Step::Full);
        }
        out[*written..end].copy_from_slice(input.take(literals).ok_or(Step::Broken)?);
        let mut length = usize::from(token & 7) + 2;
        if length == 9 {
            length = input.extended(9).ok_or(Step::Broken)?;
            if length < 2 {
                // Word 0 is the end; word 1, a sequence without a copy.
                *written = end;
                return if length == 0 { Err(Step::End) } else { Ok(()) };
            }
        }
        let kind = token >> 5;
        let z = usize::from(kind & 1);
        let distance = match kind >> 1 {
            0 => input.nibble().map(|nibble| (usize::from(nibble) << 1 | z) + 1),
            1 => input.byte().map(|byte| (z << 8 | usize::from(byte)) + 1),
            2 => input
                .nibble()
                .zip(input.byte())
                .map(|(nibble, byte)| (usize::from(nibble) << 9 | z << 8 | usize::from(byte)) + 513),
            _ if kind == 6 => input.word().map(|word| word + 1),
            _ => (self.distance > 0).then_some(self.distance),
        }
        .ok_or(Step::Broken)?;
        let from = end.checked_sub(distance).ok_or(Step::Broken)?;
        let finish = end + length;
        if finish > out.len() {
            return Err(Step::Full);
        }
        self.distance = distance;
        if distance >= length {
            out.copy_within(from..from + length, end);
        } else {
            // The copy overlaps what it writes: forwards, one byte at a time, it repeats.
            let window = &mut out[from..finish];
            for at in distance..window.len() {
                window[at] = window[at - distance];
            }
        }
        *written = finish;
        Ok(())
    }

    /// The same round, with the assembler of `unpack.s`.
    #[cfg(target_arch = "m68k")]
    fn step(&mut self, out: &mut [u8], written: &mut usize) -> Step {
        let range = out.as_mut_ptr_range();
        let mut state = State {
            input: self.input.bytes[self.input.at.min(self.input.bytes.len())..].as_ptr(),
            input_end: self.input.bytes.as_ptr_range().end,
            out: range.start.wrapping_add(*written),
            out_start: range.start,
            out_end: range.end,
            distance: u32::try_from(self.distance).unwrap_or(0),
            held: self.input.held.map_or(-1, i32::from),
        };
        // SAFETY: the pointers come from `packed` and `out`, valid and as long as they say; the
        // assembler reads only the stream up to the end of the sequence and writes only to `out`.
        let result = unsafe { hirahira_unpack(&raw mut state) };
        self.input.at = (state.input as usize).wrapping_sub(self.input.bytes.as_ptr() as usize);
        self.input.held = u8::try_from(state.held).ok();
        self.distance = state.distance as usize;
        *written = (state.out as usize).wrapping_sub(range.start as usize);
        match result {
            0 => Step::Full,
            1 => Step::End,
            _ => Step::Broken,
        }
    }
}

/// The state of the assembler decoder, in this order (`unpack.s`).
#[cfg(target_arch = "m68k")]
#[repr(C)]
struct State {
    input: *const u8,
    input_end: *const u8,
    out: *mut u8,
    out_start: *mut u8,
    out_end: *mut u8,
    distance: u32,
    held: i32,
}

#[cfg(target_arch = "m68k")]
unsafe extern "C" {
    /// Decodes whole sequences up to the end of the stream or of the output: 0 if the next one
    /// does not fit, 1 at the end, 2 if the stream is broken.
    fn hirahira_unpack(state: *mut State) -> u32;
}

/// Decodes `packed` into `out` and says how many bytes it wrote. None if the stream is broken: it
/// stops before its end, copies from before the start, repeats a distance that does not exist or
/// does not fit in `out`.
#[must_use]
pub fn unpack(packed: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut written = 0;
    match Decoder::new(packed).step(out, &mut written) {
        Step::End => Some(written),
        Step::Full | Step::Broken => None,
    }
}

/// Decodes `packed` into `out` like [`unpack`], calling `pulse` after every `slice` bytes or so: for
/// what is unpacked while the loader moves.
#[must_use]
pub fn unpack_slices(packed: &[u8], out: &mut [u8], slice: usize, mut pulse: impl FnMut()) -> Option<usize> {
    let mut decoder = Decoder::new(packed);
    let (mut written, mut limit) = (0, 0);
    loop {
        limit = out.len().min(limit + slice.max(1));
        match decoder.step(&mut out[..limit], &mut written) {
            Step::End => return Some(written),
            Step::Broken => return None,
            Step::Full if limit == out.len() => return None,
            Step::Full => pulse(),
        }
    }
}

/// The format's longest distance: how much of the output must stay behind the sequence.
const WINDOW: usize = 65_536;

/// Decodes `packed` like [`unpack`], but without keeping the whole output: it writes it into
/// `buffer`, and passes to `emit` each row of `row` bytes as soon as it is complete, with its
/// number; at the end also the last half row, if there is one. When `buffer` is full, the last
/// 64 KB, the longest distance, go back to the start, and decoding carries on after them. `buffer`
/// must hold 64 KB plus the longest sequence, at most another 128 KB; with a 240 KB buffer a
/// 320 KB painting moves only once. Says how many bytes it wrote; none if the stream is broken or
/// the buffer is short.
pub fn unpack_rows(
    packed: &[u8],
    buffer: &mut [u8],
    row: usize,
    mut emit: impl FnMut(usize, &[u8]),
) -> Option<usize> {
    if row == 0 {
        return None;
    }
    let mut decoder = Decoder::new(packed);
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
