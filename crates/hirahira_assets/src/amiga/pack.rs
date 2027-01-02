//! The LZ encoder of the Amiga assets: `.hhp` paintings and `.hhs` sheets.
//!
//! The format is described with the decoder, `amiga/hirahira-amiga/src/unpack.rs`: byte and
//! nibble based like LZ4 and LZSA2, copies from 2 bytes, short distances in a nibble or a byte, the
//! repeated distance without bytes and the end written in the stream. The 68030 decodes it without
//! multiplications or bits to shift one at a time.
//!
//! The choice of sequences is optimal with respect to the copies found: the copies are searched
//! with hash chains on two bytes ([`DEPTH`] candidates per position, distance up to [`WINDOW`]),
//! then a forward dynamic programming keeps for each position the [`ARRIVALS`] cheapest arrivals,
//! in bits, with different repeated distances: so it sees when repeating a distance pays off.
//! Copies at least [`LONG`] long are taken whole, and the positions they cover do not search for
//! copies.
//!
//! The paintings have their tokens and literals in Huffman codes ([`pack_coded`]), decoded by
//! `amiga/hirahira-amiga/src/coded.rs`, which describes the stream. What a token or a literal costs
//! depends on the codes, and the codes on the choice of the sequences: so the choice is made again
//! with the costs of the codes of the one before, [`ROUNDS`] times, and the shortest stream stays.

/// The times [`pack_coded`] chooses the sequences.
const ROUNDS: usize = 4;
/// The longest code of a token or of a literal: the decoder's table has 2^11 entries.
const CODE_BITS: u8 = 11;
/// The largest distance.
pub const WINDOW: usize = 65_536;
/// The candidates looked at in each chain.
pub const DEPTH: usize = 4096;
/// The length from which a copy is taken whole.
pub const LONG: usize = 64;
/// The arrivals kept for each position.
pub const ARRIVALS: usize = 12;
/// The longest copy: the 16-bit word.
const MAX_LENGTH: usize = 65_535;
/// The shortest copy.
const MIN_LENGTH: usize = 2;
/// The longest literals of a sequence: the 16-bit word.
const MAX_LITERALS: usize = 65_535;

/// A way of arriving at a position: what it costs, the distance to repeat, the literals still to
/// write, and where it comes from (position, arrival, length of the copy; 0 for a literal).
#[derive(Clone, Copy, Debug)]
struct Arrival {
    cost: u32,
    distance: u32,
    literals: u32,
    from: u32,
    slot: u8,
    length: u32,
}

/// The extra bits for `count` literals.
const fn literal_bits(count: usize) -> u32 {
    if count < 3 {
        0
    } else if count < 18 {
        4
    } else if count < 273 {
        12
    } else {
        28
    }
}

/// The extra bits for a copy `length` long.
const fn length_bits(length: usize) -> u32 {
    if length < 9 {
        0
    } else if length < 24 {
        4
    } else if length < 279 {
        12
    } else {
        28
    }
}

/// The bits of the distance `distance`, if the repeated distance is `repeat`.
const fn distance_bits(distance: usize, repeat: usize) -> u32 {
    if distance == repeat {
        0
    } else if distance <= 32 {
        4
    } else if distance <= 512 {
        8
    } else if distance <= 8704 {
        12
    } else {
        16
    }
}

/// The distance kind of a copy from `distance`, if the repeated distance is `repeat`: the high
/// three bits of its token.
const fn distance_kind(distance: usize, repeat: usize) -> usize {
    if distance == repeat {
        0b111
    } else if distance <= 32 {
        (distance - 1) & 1
    } else if distance <= 512 {
        0b010 | (distance - 1) >> 8
    } else if distance <= 8704 {
        0b100 | ((distance - 513) >> 8 & 1)
    } else {
        0b110
    }
}

/// The token of a sequence of `literals` literals and a copy `length` long of distance kind `kind`.
/// Without a copy, `length` below [`MIN_LENGTH`], the length is always "more".
const fn token(kind: usize, literals: usize, length: usize) -> usize {
    let literals = if literals < 3 { literals } else { 3 };
    let short = if length >= MIN_LENGTH && length < 9 { length - MIN_LENGTH } else { 7 };
    kind << 5 | literals << 3 | short
}

/// The bits of each token and of each literal.
struct Costs {
    tokens: [u32; 256],
    literals: [u32; 256],
}

impl Costs {
    /// A byte each, as in the plain stream.
    const BYTES: Self = Self { tokens: [8; 256], literals: [8; 256] };
}

/// How far `data[at..]` and `data[at - distance..]` are equal, up to `limit`.
fn common(data: &[u8], at: usize, distance: usize, limit: usize) -> usize {
    let end = (at + limit).min(data.len());
    (at..end).take_while(|&next| data[next] == data[next - distance]).count()
}

/// The length of the copy at distance `distance` at `at`. `ends` remembers for each distance
/// where the last copy found ends: the positions go forward, and inside a copy the end is the
/// same, so a long run is measured only once.
fn repeat_length(
    data: &[u8],
    at: usize,
    distance: usize,
    ends: &mut std::collections::HashMap<usize, usize>,
) -> usize {
    let end = match ends.get(&distance) {
        Some(&end) if end > at => end,
        _ => {
            let end = at + common(data, at, distance, data.len());
            ends.insert(distance, end);
            end
        }
    };
    (end - at).min(MAX_LENGTH)
}

/// The possible copies at each position: for each new length, the shortest distance that reaches
/// it, in order of length.
fn matches(data: &[u8]) -> Vec<Vec<(usize, usize)>> {
    let mut heads = vec![usize::MAX; 1 << 16];
    let mut previous = vec![usize::MAX; data.len()];
    let mut found = vec![Vec::new(); data.len()];
    let mut skip_until = 0;
    for at in 0..data.len().saturating_sub(1) {
        let key = usize::from(data[at]) << 8 | usize::from(data[at + 1]);
        if at >= skip_until {
            let mut candidate = heads[key];
            let mut best = MIN_LENGTH - 1;
            for _ in 0..DEPTH {
                if candidate == usize::MAX || at - candidate > WINDOW {
                    break;
                }
                let length = common(data, at, at - candidate, MAX_LENGTH);
                if length > best {
                    best = length;
                    found[at].push((length, at - candidate));
                    if length >= LONG {
                        skip_until = at + length;
                        break;
                    }
                }
                candidate = previous[candidate];
            }
        }
        previous[at] = heads[key];
        heads[key] = at;
    }
    found
}

/// Puts the arrival `new` among those of a position, if it is among the cheapest: only one per
/// repeated distance, in order of cost.
fn arrive(arrivals: &mut Vec<Arrival>, new: Arrival) {
    if let Some(same) = arrivals.iter().position(|arrival| arrival.distance == new.distance) {
        if arrivals[same].cost <= new.cost {
            return;
        }
        arrivals.remove(same);
    } else if arrivals.len() == ARRIVALS {
        if arrivals[ARRIVALS - 1].cost <= new.cost {
            return;
        }
        arrivals.pop();
    }
    let place = arrivals.iter().position(|arrival| arrival.cost > new.cost).unwrap_or(arrivals.len());
    arrivals.insert(place, new);
}

/// A step of the choice: literal (`length` 0) or copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Step {
    length: usize,
    distance: usize,
}

/// The cheapest steps for `data`, if tokens and literals cost `costs`.
#[allow(clippy::cast_possible_truncation, reason = "positions and lengths fit in u32")]
fn parse(data: &[u8], found: &[Vec<(usize, usize)>], costs: &Costs) -> Vec<Step> {
    let mut ends = std::collections::HashMap::new();
    let mut arrivals: Vec<Vec<Arrival>> = vec![Vec::with_capacity(ARRIVALS); data.len() + 1];
    arrivals[0].push(Arrival { cost: 0, distance: 0, literals: 0, from: 0, slot: 0, length: 0 });
    for at in 0..data.len() {
        let here = core::mem::take(&mut arrivals[at]);
        for (slot, arrival) in here.iter().enumerate() {
            let literals = arrival.literals as usize;
            let mut literal = *arrival;
            literal.cost +=
                costs.literals[usize::from(data[at])] + literal_bits(literals + 1) - literal_bits(literals);
            literal.literals += 1;
            literal.from = at as u32;
            literal.slot = slot as u8;
            literal.length = 0;
            arrive(&mut arrivals[at + 1], literal);
            let base = arrival.cost + literal_bits(literals);
            let repeat = arrival.distance as usize;
            let copy = |length: usize, distance: usize, arrivals: &mut [Vec<Arrival>]| {
                let token = token(distance_kind(distance, repeat), literals, length);
                let cost = base + costs.tokens[token] + length_bits(length) + distance_bits(distance, repeat);
                let new = Arrival {
                    cost,
                    distance: distance as u32,
                    literals: 0,
                    from: at as u32,
                    slot: slot as u8,
                    length: length as u32,
                };
                arrive(&mut arrivals[at + length], new);
            };
            if repeat != 0 && repeat <= at {
                let longest = repeat_length(data, at, repeat, &mut ends);
                let shortest = if longest >= LONG { longest } else { MIN_LENGTH };
                for length in shortest..=longest {
                    copy(length, repeat, &mut arrivals);
                }
            }
            let mut shortest = MIN_LENGTH;
            for &(longest, distance) in &found[at] {
                let first = if longest >= LONG { longest } else { shortest };
                for length in first..=longest {
                    copy(length, distance, &mut arrivals);
                }
                shortest = longest + 1;
            }
        }
        arrivals[at] = here;
    }
    let last = &arrivals[data.len()];
    let (mut at, mut slot) = (
        data.len(),
        (0..last.len())
            .min_by_key(|&slot| last[slot].cost + literal_bits(last[slot].literals as usize))
            .unwrap_or(0),
    );
    let mut steps = Vec::new();
    while at > 0 {
        let arrival = arrivals[at][slot];
        steps.push(Step { length: arrival.length as usize, distance: arrival.distance as usize });
        (at, slot) = (arrival.from as usize, usize::from(arrival.slot));
    }
    steps.reverse();
    steps
}

/// The output stream, with the place of the nibble waiting for its low half. If `coded`, tokens and
/// literals stay out of the bytes, in the order in which they are read, each with its alphabet: 0
/// for the tokens, 1 for the literals.
struct Output {
    bytes: Vec<u8>,
    held: Option<usize>,
    coded: bool,
    symbols: Vec<(usize, u8)>,
}

impl Output {
    /// The sequences of `data` that `steps` choose.
    fn of(data: &[u8], steps: &[Step], coded: bool) -> Self {
        let mut output = Self { bytes: Vec::new(), held: None, coded, symbols: Vec::new() };
        let (mut at, mut start, mut repeat) = (0, 0, 0);
        for step in steps {
            if step.length == 0 {
                at += 1;
                if at - start == MAX_LITERALS {
                    output.sequence(&data[start..at], 1, 0, repeat);
                    start = at;
                }
                continue;
            }
            output.sequence(&data[start..at], step.length, step.distance, repeat);
            repeat = step.distance;
            at += step.length;
            start = at;
        }
        output.sequence(&data[start..at], 0, 0, repeat);
        output
    }

    /// Symbols of the alphabet `alphabet`.
    fn symbols(&mut self, alphabet: usize, symbols: &[u8]) {
        if self.coded {
            self.symbols.extend(symbols.iter().map(|&symbol| (alphabet, symbol)));
        } else {
            self.bytes.extend_from_slice(symbols);
        }
    }

    fn nibble(&mut self, value: usize) {
        let value = u8::try_from(value).unwrap_or(15) & 15;
        if let Some(at) = self.held.take() {
            self.bytes[at] |= value;
        } else {
            self.held = Some(self.bytes.len());
            self.bytes.push(value << 4);
        }
    }

    fn byte(&mut self, value: usize) {
        self.bytes.push(u8::try_from(value).unwrap_or(u8::MAX));
    }

    fn word(&mut self, value: usize) {
        self.bytes.extend(u16::try_from(value).unwrap_or(u16::MAX).to_be_bytes());
    }

    /// A number extended starting from `base`: nibble, byte or word.
    fn extended(&mut self, value: usize, base: usize) {
        if value < base + 15 {
            self.nibble(value - base);
        } else {
            self.nibble(15);
            if value < base + 15 + 255 {
                self.byte(value - base - 15);
            } else {
                self.byte(255);
                self.word(value);
            }
        }
    }

    /// A sequence: the literals `literals`, then the copy `length` at distance `distance`, with the
    /// repeated distance `repeat`. If `length` is 0 it is the end of the stream, if it is 1 there is
    /// no copy.
    fn sequence(&mut self, literals: &[u8], length: usize, distance: usize, repeat: usize) {
        let kind = if length < MIN_LENGTH { 0b111 } else { distance_kind(distance, repeat) };
        let count = literals.len();
        self.symbols(0, &[u8::try_from(token(kind, count, length)).unwrap_or(u8::MAX)]);
        if count >= 3 {
            self.extended(count, 3);
        }
        self.symbols(1, literals);
        if length < MIN_LENGTH {
            self.nibble(15);
            self.byte(255);
            self.word(length);
            return;
        }
        if length >= 9 {
            self.extended(length, 9);
        }
        match kind >> 1 {
            0 => self.nibble((distance - 1) >> 1),
            1 => self.byte((distance - 1) & 255),
            2 => {
                self.nibble((distance - 513) >> 9);
                self.byte((distance - 513) & 255);
            }
            _ if kind == 0b110 => self.word(distance - 1),
            _ => {}
        }
    }
}

/// `data` packed: the stream that `unpack` brings back to `data`.
#[must_use]
pub fn pack(data: &[u8]) -> Vec<u8> {
    Output::of(data, &parse(data, &matches(data), &Costs::BYTES), false).bytes
}

/// The lengths of the codes of symbols that appear `counts` times, 0 for those that never do: the
/// shortest codes of at most [`CODE_BITS`] bits (package-merge). Always a complete code: with fewer
/// than two symbols, others that never appear take the place.
fn code_lengths(counts: &[usize; 256]) -> [u8; 256] {
    let mut used: Vec<usize> = (0..256).filter(|&symbol| counts[symbol] > 0).collect();
    let spare = (0..256).filter(|&symbol| counts[symbol] == 0);
    used.extend(spare.take(2_usize.saturating_sub(used.len())));
    let single = |&symbol: &usize| (counts[symbol], vec![symbol]);
    let mut packages: Vec<(usize, Vec<usize>)> = Vec::new();
    for _ in 0..CODE_BITS {
        let pairs = packages
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[one, two]| (one.0 + two.0, [&one.1[..], &two.1].concat()));
        let mut next: Vec<_> = used.iter().map(single).chain(pairs).collect();
        next.sort_by_key(|&(count, _)| count);
        packages = next;
    }
    let mut lengths = [0; 256];
    for (_, symbols) in packages.iter().take(2 * used.len() - 2) {
        for &symbol in symbols {
            lengths[symbol] += 1;
        }
    }
    lengths
}

/// The canonical codes of `lengths`: in order of length and then of symbol, counting up.
fn codes(lengths: &[u8; 256]) -> [u32; 256] {
    let mut codes = [0; 256];
    let mut next = 0;
    for length in 1..=CODE_BITS {
        next <<= 1;
        for symbol in (0..256).filter(|&symbol| lengths[symbol] == length) {
            codes[symbol] = next;
            next += 1;
        }
    }
    codes
}

/// `data` packed with its tokens and literals in Huffman codes: the stream that `unpack_rows` of
/// `coded.rs` brings back to `data`.
#[must_use]
pub fn pack_coded(data: &[u8]) -> Vec<u8> {
    let found = matches(data);
    let mut costs = Costs::BYTES;
    let mut best: Option<Vec<u8>> = None;
    for _ in 0..ROUNDS {
        let output = Output::of(data, &parse(data, &found, &costs), true);
        let mut counts = [[0; 256]; 2];
        for &(alphabet, symbol) in &output.symbols {
            counts[alphabet][usize::from(symbol)] += 1;
        }
        let lengths = counts.each_ref().map(code_lengths);
        let stream = join(&output, &lengths);
        if best.as_ref().is_none_or(|best| stream.len() < best.len()) {
            best = Some(stream);
        }
        // A symbol without a code costs more than any that has one.
        let cost = |length: u8| if length == 0 { u32::from(CODE_BITS) + 1 } else { u32::from(length) };
        costs = Costs { tokens: lengths[0].map(cost), literals: lengths[1].map(cost) };
    }
    best.unwrap_or_default()
}

/// The stream of `output`, with codes of the lengths `lengths`.
fn join(output: &Output, lengths: &[[u8; 256]; 2]) -> Vec<u8> {
    let codes = lengths.each_ref().map(codes);
    let mut packed = Vec::new();
    let (mut bits, mut held) = (0_u32, 0);
    for &(alphabet, symbol) in &output.symbols {
        let symbol = usize::from(symbol);
        bits = bits << lengths[alphabet][symbol] | codes[alphabet][symbol];
        held += u32::from(lengths[alphabet][symbol]);
        while held >= 8 {
            held -= 8;
            packed.push((bits >> held & 255) as u8);
        }
    }
    if held > 0 {
        packed.push((bits << (8 - held) & 255) as u8);
    }
    let mut stream = u32::try_from(packed.len()).unwrap_or(u32::MAX).to_be_bytes().to_vec();
    for lengths in lengths {
        stream.extend(lengths.as_chunks::<2>().0.iter().map(|[high, low]| high << 4 | low));
    }
    stream.extend(packed);
    stream.extend(&output.bytes);
    stream
}

#[cfg(test)]
#[path = "../../../../amiga/hirahira-amiga/src/coded.rs"]
pub(crate) mod coded;
#[cfg(test)]
#[path = "../../../../amiga/hirahira-amiga/src/unpack.rs"]
pub(crate) mod unpack;

#[cfg(test)]
mod tests {
    use super::coded::{TABLE, unpack_all, unpack_rows};
    use super::unpack::unpack;
    use super::*;

    /// Encodes, decodes and checks that it comes back the same; says how many bytes it weighs.
    fn round_trip(data: &[u8]) -> usize {
        let packed = pack(data);
        let mut out = vec![0xAA; data.len()];
        assert_eq!(unpack(&packed, &mut out), Some(data.len()));
        assert_eq!(out, data);
        assert_eq!(by_rows(&pack_coded(data), 64, ROWS_BUFFER), Some(data.to_vec()), "coded, row by row");
        packed.len()
    }

    /// A buffer for [`unpack_rows`] that is always enough: 64 KB of window, the longest sequence,
    /// 65 535 literals and a copy of 65 535 bytes, and a few rows.
    const ROWS_BUFFER: usize = 3 * 65_536 + 64 * 4;

    /// Decodes row by row with a buffer of `buffer` bytes and rows of `row`: the rows in order,
    /// joined, or nothing.
    #[test]
    fn a_stream_unpacked_in_slices_is_the_same_with_a_pause_between_them() {
        let data: Vec<u8> = (0..20_000_u32).map(|at| u8::try_from(at * at / 977 % 251).unwrap()).collect();
        let packed = pack(&data);
        let slices = |packed: &[u8], out: &mut [u8], slice: usize| {
            let mut pauses = 0;
            (unpack::unpack_slices(packed, out, slice, || pauses += 1), pauses)
        };
        for slice in [0, 700, 4096, 50_000] {
            let mut out = vec![0; data.len()];
            let (written, pauses) = slices(&packed, &mut out, slice);
            assert_eq!(written, Some(data.len()));
            assert!(out == data && (pauses > 0) == (slice < data.len()), "slices of {slice}: {pauses}");
        }
        assert_eq!(slices(&packed, &mut [0; 100], 64).0, None, "no room");
        assert_eq!(slices(&packed[..50], &mut vec![0; 20_000], 64).0, None, "cut short");
    }

    fn by_rows(packed: &[u8], row: usize, buffer: usize) -> Option<Vec<u8>> {
        let mut buffer = vec![0x55; buffer];
        let mut out = Vec::new();
        let mut next = 0;
        let written = unpack_rows(packed, &mut [0; 2 * TABLE], &mut buffer, row, |index, bytes| {
            assert_eq!(index, next, "the rows arrive in order");
            next += 1;
            out.extend_from_slice(bytes);
        })?;
        assert_eq!(written, out.len());
        Some(out)
    }

    #[test]
    fn rows_need_a_buffer_longer_than_the_window_and_every_sequence() {
        let data = [noise(300, 256, 1), noise(300, 256, 1)].concat();
        let packed = pack_coded(&data);
        assert_eq!(by_rows(&packed, 0, 4), None, "empty rows");
        assert_eq!(by_rows(&packed, 16, 0), None, "empty buffer");
        assert_eq!(by_rows(&packed, 7, 7 * 99).map(|out| out == data), Some(true), "all in the buffer");
        assert_eq!(by_rows(&packed, 16, 30), None, "the buffer does not hold a sequence");
        assert_eq!(by_rows(&packed, 16, 16 * 8), None, "the copy comes from further back than the buffer");
        assert_eq!(by_rows(&packed[..packed.len() - 1], 64, ROWS_BUFFER), None, "the stream ends early");
    }

    #[test]
    fn rows_longer_than_the_buffer_move_the_window_back_and_go_on() {
        // 300 KB of low-variety noise, with copies at every distance up to 64 KB, in odd rows:
        // the buffer of a little more than two windows moves several times.
        let mut data = noise(300_000, 6, 3);
        for at in (70_000..300_000).step_by(9_001) {
            let back = at - 65_536 + at % 7;
            data.copy_within(back..back + 500, at);
        }
        let packed = pack_coded(&data);
        assert_eq!(by_rows(&packed, 641, ROWS_BUFFER).map(|out| out == data), Some(true));
        assert_eq!(
            by_rows(&packed, 641, 65_536 + 10_000).map(|out| out == data),
            Some(true),
            "little more than the window"
        );
        assert_eq!(by_rows(&packed, 641, 65_536), None, "the buffer holds only the window");
    }

    /// Pseudo-random bytes from `0` to `range - 1`, always the same.
    fn noise(length: usize, range: u32, seed: u32) -> Vec<u8> {
        let mut state = seed.wrapping_mul(2_654_435_761) | 1;
        (0..length)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                u8::try_from(state % range).unwrap()
            })
            .collect()
    }

    #[test]
    fn nothing_packs_to_the_end_marker_alone() {
        let packed = pack(&[]);
        assert_eq!(packed, [0b1110_0111, 0xF0, 0xFF, 0, 0]);
        assert_eq!(unpack(&packed, &mut []), Some(0));
    }

    #[test]
    fn short_and_random_data_comes_back_as_literals() {
        for length in [1, 2, 3, 17, 18, 272, 273, 300, 1000] {
            let data = noise(length, 256, u32::try_from(length).unwrap());
            let size = round_trip(&data);
            assert!(size <= length + 8, "{length}: {size}");
        }
    }

    #[test]
    fn more_than_a_word_of_literals_is_split_into_sequences_without_copies() {
        // A de Bruijn sequence: each pair of bytes appears only once, no copies.
        let mut data = Vec::new();
        let byte = |value: u16| u8::try_from(value).unwrap();
        for first in 0..256_u16 {
            data.push(byte(first));
            for second in first + 1..256 {
                data.extend([byte(first), byte(second)]);
            }
        }
        data.push(0);
        assert_eq!(data.len(), 65_537);
        let size = round_trip(&data);
        assert!(size < data.len() + 16, "{size}");
    }

    #[test]
    fn a_run_packs_to_a_few_bytes_with_an_overlapping_copy() {
        // The longest does not fit in the buffer of the rows: a copy waits for the window to move.
        for length in [2, 9, 24, 279, 5000, 70_000, 300_000] {
            let size = round_trip(&vec![7; length]);
            assert!(size < 16 + length / 10_000, "{length}: {size}");
        }
        assert!(round_trip(&b"abababababababababababab".repeat(40)) < 20, "a copy at distance 2");
    }

    #[test]
    fn every_kind_of_distance_and_the_repeated_one_come_back() {
        // A random block repeated at every distance: short, medium, long and beyond 8704.
        for gap in [5, 31, 32, 33, 200, 511, 512, 513, 700, 8704, 8705, 30_000, 65_536] {
            let block = noise(40, 256, u32::try_from(gap).unwrap());
            let mut data = block.clone();
            data.extend(noise(gap - 40.min(gap), 256, 99));
            data.extend(&block);
            data.truncate(gap + 40);
            round_trip(&data);
        }
        // The same distance twice with a different literal in between: the second is repeated.
        let mut data = noise(300, 256, 5);
        let copy: Vec<u8> = data[..300].to_vec();
        data.extend(&copy[..100]);
        data.push(!copy[100]);
        data.extend(&copy[101..]);
        let size = round_trip(&data);
        assert!(size < 300 + 16, "{size}");
    }

    #[test]
    fn codes_are_complete_and_never_longer_than_the_table() {
        // Counts that double: without a limit the codes of the rarest would have 39 bits.
        let mut counts = [0; 256];
        for (symbol, count) in counts.iter_mut().enumerate().take(40) {
            *count = 1 << symbol;
        }
        for counts in [counts, [0; 256], [1; 256], core::array::from_fn(|symbol| usize::from(symbol == 9))] {
            let lengths = code_lengths(&counts);
            let filled: usize =
                lengths.iter().filter(|&&length| length > 0).map(|length| TABLE >> length).sum();
            assert_eq!((filled, lengths.iter().all(|&length| length <= CODE_BITS)), (TABLE, true));
            assert!((0..256).all(|symbol| counts[symbol] == 0 || lengths[symbol] > 0));
        }
    }

    #[test]
    fn a_coded_stream_with_a_broken_head_or_cut_short_is_refused() {
        let data = noise(5000, 40, 7);
        let packed = pack_coded(&data);
        assert!(unpack_all(&packed).unwrap() == data);
        for length in [0, 3, 259, 260, 300, packed.len() - 1] {
            assert_eq!(unpack_all(&packed[..length]), None, "{length} bytes");
        }
        let broken = |at: usize, byte: u8| {
            let mut packed = packed.clone();
            packed[at] = byte;
            unpack_all(&packed)
        };
        assert_eq!(broken(0, 1), None, "more codes than bytes");
        assert_eq!(broken(4, 0xFF), None, "a code longer than the table");
        assert_eq!(broken(4 + 127, 0x11), None, "codes that are too many");
        assert_eq!(broken(4 + 128, 0), None, "codes that leave a hole");
    }

    /// A coded stream from its parts: the tokens and the literals in the order of the sequences, and
    /// the rest.
    fn by_hand(symbols: &[(usize, u8)], rest: &[u8]) -> Vec<u8> {
        let mut counts = [[0; 256]; 2];
        for &(alphabet, symbol) in symbols {
            counts[alphabet][usize::from(symbol)] += 1;
        }
        let output = Output { bytes: rest.to_vec(), held: None, coded: true, symbols: symbols.to_vec() };
        join(&output, &counts.each_ref().map(code_lengths))
    }

    /// The symbol of a token: the kind of its distance, its literals and its length.
    const fn parts(distance: u8, literals: u8, length: u8) -> (usize, u8) {
        (0, distance << 5 | literals << 3 | length)
    }

    /// What a stream lacks, its symbols and its rest.
    type Broken<'a> = (&'a str, &'a [(usize, u8)], &'a [u8]);

    #[test]
    fn a_coded_stream_that_stops_anywhere_is_refused() {
        // Each stream ends in the middle of something: the rest has a byte too few for it.
        let literal = (1, 7);
        let streams: [Broken; 12] = [
            ("the number of literals", &[parts(7, 3, 0)], &[]),
            ("its byte", &[parts(7, 3, 0)], &[0xF0]),
            ("the high byte of its word", &[parts(7, 3, 0)], &[0xF0, 255]),
            ("the low byte of its word", &[parts(7, 3, 0)], &[0xF0, 255, 1]),
            ("a literal", &[parts(0, 1, 0)], &[]),
            ("the length", &[parts(0, 1, 7), literal], &[]),
            ("the nibble of a near distance", &[parts(0, 1, 0), literal], &[]),
            ("the byte of a distance", &[parts(2, 1, 0), literal], &[]),
            ("the nibble of a far distance", &[parts(4, 1, 0), literal], &[]),
            ("the byte of a far distance", &[parts(4, 1, 0), literal], &[0]),
            ("the word of a distance", &[parts(6, 1, 0), literal], &[0]),
            ("the next token", &[parts(0, 1, 0), literal], &[0]),
        ];
        for (what, symbols, rest) in streams {
            assert_eq!(unpack_all(&by_hand(symbols, rest)), None, "{what}");
        }
        // Two tokens and a literal have codes of one bit: eight of them fill the byte of the codes.
        let (one, two) = (parts(7, 1, 7), parts(7, 2, 7));
        let none = [0xFF, 255, 0, 1, 255, 0, 1].repeat(2);
        let token = by_hand(&[one, literal, one, literal, one, literal, two, literal], &none);
        assert_eq!(unpack_all(&token), None, "the codes end at a literal");
        let literals = by_hand(&[one, literal, one, literal, two, literal, literal, two], &none);
        assert_eq!(unpack_all(&literals), None, "the codes end at the first of two literals");
        let tokens = by_hand(&[one, literal, two, literal, literal, two, literal, literal], &none);
        assert_eq!(unpack_all(&tokens), None, "the codes end at a token");
        let end = parts(7, 0, 7);
        let copied = by_hand(&[parts(0, 1, 0), literal, end], &[0x0F, 255, 0, 0]);
        assert_eq!(unpack_all(&copied), Some(vec![7; 3]), "whole");
        let before = by_hand(&[parts(0, 1, 0), literal, end], &[0x1F, 255, 0, 0]);
        assert_eq!(unpack_all(&before), None, "a copy from before the start");
        let repeated = by_hand(&[parts(7, 1, 0), literal, end], &[0xF0, 255, 0, 0]);
        assert_eq!(unpack_all(&repeated), None, "the distance before the first");
    }

    #[test]
    fn dithered_pixels_pack_well() {
        // Four colours dithered at random in rows of 640 that look alike: like a painting.
        let row = noise(640, 4, 11);
        let mut data = Vec::new();
        for line in 0..64 {
            let mut next = row.clone();
            for (at, byte) in noise(640, 16, line).into_iter().enumerate() {
                if byte == 0 {
                    next[at] = (next[at] + 1) % 4;
                }
            }
            data.extend(next);
        }
        let (size, length) = (round_trip(&data), data.len());
        assert!(size < length / 3, "{size} of {length}");
        let coded = pack_coded(&data).len();
        assert!(coded < size * 19 / 20, "{coded} against {size}");
    }

    #[test]
    fn a_broken_stream_is_refused() {
        let data = b"hirahira hirahira hirahira".repeat(4);
        let packed = pack(&data);
        let mut out = vec![0; data.len()];
        for cut in 0..packed.len() {
            assert_eq!(unpack(&packed[..cut], &mut out), None, "cut at {cut}");
            assert_eq!(by_rows(&packed[..cut], 8, 8 * 64), None, "row by row, cut at {cut}");
        }
        assert_eq!(unpack(&packed, &mut out[..data.len() - 1]), None, "does not fit");
        assert_eq!(unpack(&pack(b"abc"), &mut [0; 2]), None, "the literals do not fit");
        // A copy before the start: no literals, copy of 2 at distance 1.
        assert_eq!(unpack(&[0b0000_0000, 0x00], &mut [0; 4]), None);
        assert_eq!(by_rows(&[0b0000_0000, 0x00], 4, 16), None);
        // A repeated distance before any copy.
        assert_eq!(unpack(&[0b1110_1000, b'a', 0x00], &mut [0; 4]), None);
        assert_eq!(by_rows(&[0b1110_1000, b'a', 0x00], 4, 16), None);
        // The stream ends where the distance is needed, of every kind.
        for stream in
            [&[0b0000_0000][..], &[0b0100_0000], &[0b1000_0000], &[0b1000_0000, 0], &[0b1100_0000, 0]]
        {
            assert_eq!(unpack(stream, &mut [0; 4]), None, "{stream:?}");
            assert_eq!(by_rows(stream, 4, 16), None, "row by row, {stream:?}");
        }
    }

    #[test]
    fn the_costs_follow_the_format() {
        assert_eq!([0, 2, 3, 17, 18, 272, 273].map(literal_bits), [0, 0, 4, 4, 12, 12, 28]);
        assert_eq!([2, 8, 9, 23, 24, 278, 279].map(length_bits), [0, 0, 4, 4, 12, 12, 28]);
        assert_eq!(
            [(5, 5), (32, 0), (33, 0), (512, 0), (513, 0), (8704, 0), (8705, 0)]
                .map(|(distance, repeat)| distance_bits(distance, repeat)),
            [0, 4, 8, 8, 12, 12, 16]
        );
    }

    #[test]
    fn only_the_cheapest_arrivals_are_kept_one_per_repeated_distance() {
        let arrival = |cost, distance| Arrival { cost, distance, literals: 0, from: 0, slot: 0, length: 0 };
        let mut arrivals = Vec::new();
        for distance in 1..=12 {
            arrive(&mut arrivals, arrival(50 + distance, distance));
        }
        // A cheaper way to a distance takes its place; one as dear as the last does not come in.
        for (cost, distance) in [(30, 7), (35, 7), (40, 13), (90, 14)] {
            arrive(&mut arrivals, arrival(cost, distance));
        }
        let kept: Vec<(u32, u32)> = arrivals.iter().map(|arrival| (arrival.cost, arrival.distance)).collect();
        assert_eq!(kept.len(), ARRIVALS);
        assert_eq!(kept[..3], [(30, 7), (40, 13), (51, 1)]);
        assert_eq!(kept[ARRIVALS - 1], (61, 11));
    }
}
