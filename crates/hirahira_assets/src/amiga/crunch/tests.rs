use super::*;
use crate::amiga::pack::unpack::unpack;

/// The bases the tests give the hunks, as the stub's `AllocMem` would.
fn base(hunk: usize) -> u32 {
    0x0010_0000 * (u32::try_from(hunk).unwrap() + 1) + 8
}

/// The hunks in memory as `AmigaDOS` would load them, relocated with [`base`].
fn loaded(hunks: &[Hunk]) -> Vec<Vec<u8>> {
    hunks
        .iter()
        .map(|hunk| {
            let mut memory = hunk.bytes.clone();
            memory.resize(hunk.bytes_long(), 0);
            for (target, offsets) in &hunk.relocations {
                for &offset in offsets {
                    patch(&mut memory, offset as usize, base(*target as usize));
                }
            }
            memory
        })
        .collect()
}

fn patch(memory: &mut [u8], at: usize, add: u32) {
    let value = u32::from_be_bytes(memory[at..at + 4].try_into().unwrap()).wrapping_add(add);
    memory[at..at + 4].copy_from_slice(&value.to_be_bytes());
}

fn long(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn word(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_be_bytes([bytes[at], bytes[at + 1]]))
}

/// What the stub does with the payload, in Rust: the hunks in memory, with their sizes and memory
/// bits.
fn stub(payload: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let count = long(payload, 0) as usize;
    let mut at = 4 + 8 * count;
    let mut hunks = Vec::new();
    for hunk in 0..count {
        let (size, packed) = (long(payload, 4 + 8 * hunk), long(payload, 8 + 8 * hunk) as usize);
        let mut memory = vec![0; (size & !MEMORY) as usize * 4];
        if packed > 0 {
            assert!(unpack(&payload[at..at + packed], &mut memory).is_some(), "hunk {hunk} unpacks");
        }
        at += packed.next_multiple_of(2);
        hunks.push((size, memory));
    }
    loop {
        let source = word(payload, at);
        if source == usize::from(END) {
            break;
        }
        let (target, count) = (word(payload, at + 2), word(payload, at + 4));
        at += 6;
        let mut offset = 0;
        for _ in 0..count {
            let step = payload[at];
            at += 1;
            if step == 0 {
                offset += long(payload, at);
                at += 4;
            } else {
                offset += 2 * u32::from(step);
            }
            patch(&mut hunks[source].1, offset as usize, base(target));
        }
        at = at.next_multiple_of(2);
    }
    assert_eq!(at + 2, payload.len(), "the end comes last");
    hunks
}

/// A Hunk executable from its blocks, in long words.
fn executable(blocks: &[u32]) -> Vec<u8> {
    blocks.iter().flat_map(|long| long.to_be_bytes()).collect()
}

/// Code of `longs` long words that compresses, as code does.
fn code(longs: u32, seed: u32) -> Vec<u32> {
    (0..longs).map(|at| [0x4E75_4E71, 0x2F0E_2C79, seed, at % 7][(at % 4) as usize]).collect()
}

/// A code hunk with relocations towards itself and the data, a data hunk pointing at the code with
/// short relocations, a bss hunk with symbols and debug information around.
fn three_hunks() -> Vec<u8> {
    let mut blocks = vec![HUNK_HEADER, 0, 3, 0, 2, 600, 3 | 1 << 30, 10];
    blocks.extend([HUNK_CODE, 600]);
    blocks.extend(code(600, 0xDEAD));
    blocks.extend([HUNK_RELOC32, 3, 0, 8, 2000, 4, 1, 1, 0, 0]);
    blocks.extend([HUNK_SYMBOL, 1, 0x6162_6300, 4, 0, HUNK_DEBUG, 2, 7, 7, HUNK_END]);
    blocks.extend([HUNK_DATA | 1 << 30, 2, 0, 16]);
    blocks.extend([HUNK_RELOC32SHORT, 0x0002_0000, 0x0004_0000, 0x0001_0001, 0x0000_0000, HUNK_END]);
    blocks.extend([HUNK_BSS, 10, HUNK_END]);
    executable(&blocks)
}

#[test]
fn the_hunks_come_back_from_the_payload_with_their_relocations() {
    let hunks = parse(&three_hunks()).unwrap();
    assert_eq!(hunks.len(), 3);
    assert_eq!(hunks[1].size, 3 | 1 << 30, "the memory bits stay with the size");
    assert_eq!(hunks[1].bytes_long(), 12);
    assert_eq!(hunks[0].relocations, vec![(0, vec![8, 2000, 4]), (1, vec![0])]);
    assert_eq!(hunks[1].relocations, vec![(0, vec![4, 0]), (1, vec![0])]);
    assert!(hunks[2].bytes.is_empty() && hunks[2].relocations.is_empty());
    let expected = loaded(&hunks);
    let back = stub(&payload(&hunks));
    assert_eq!(back.iter().map(|(size, _)| *size).collect::<Vec<_>>(), [600, 3 | 1 << 30, 10]);
    assert_eq!(back.into_iter().map(|(_, memory)| memory).collect::<Vec<_>>(), expected);
}

#[test]
fn the_crunched_executable_is_the_stub_and_the_payload() {
    let stub_code = [0x4E, 0x71, 0x4E, 0x75];
    let file = three_hunks();
    let crunched = crunch(&stub_code, &file).unwrap();
    let hunks = parse(&crunched).unwrap();
    assert_eq!(hunks.len(), 2);
    assert_eq!(hunks[0].bytes, stub_code);
    assert!(hunks.iter().all(|hunk| hunk.relocations.is_empty() && hunk.size & MEMORY == 0));
    let mut payload = payload(&parse(&file).unwrap());
    assert_eq!(hunks[1].bytes[..payload.len()], payload, "padded to long words");
    payload.resize(hunks[1].bytes.len(), 0);
    assert_eq!(hunks[1].bytes, payload);
    assert_eq!(crunch(&[], &file), Err(Problem::Stub));
    assert_eq!(crunch(&[0x4E, 0x75], &file), Err(Problem::Stub));
    assert_eq!(crunch(&stub_code, &[]), Err(Problem::NotExecutable));
}

#[test]
fn long_steps_odd_offsets_and_many_relocations_are_kept() {
    // 70 000 relocations towards the same hunk, in two groups, with steps of every size.
    let longs = 140_100;
    let mut offsets: Vec<u32> = (0..70_000).map(|at| at * 4).collect();
    offsets.extend([280_001, 560_000 - 4]);
    let mut blocks = vec![HUNK_HEADER, 0, 1, 0, 0, longs, HUNK_CODE, longs];
    blocks.extend(code(longs, 5));
    blocks.extend([HUNK_RELOC32, u32::try_from(offsets.len()).unwrap(), 0]);
    blocks.extend(offsets.iter().rev());
    blocks.extend([0, HUNK_END]);
    let hunks = parse(&executable(&blocks)).unwrap();
    let packed = payload(&hunks);
    assert_eq!(stub(&packed).into_iter().map(|(_, memory)| memory).collect::<Vec<_>>(), loaded(&hunks));
    assert!(packed.len() < hunks[0].bytes.len() / 4, "the code packs: {}", packed.len());
}

#[test]
fn groups_towards_the_same_hunk_merge_and_short_blocks_end_on_a_long_word() {
    // Two groups of long relocations towards the code, and a block of short ones of five words,
    // which ends with a word of padding.
    let mut blocks = vec![HUNK_HEADER, 0, 1, 0, 0, 8, HUNK_CODE, 8];
    blocks.extend(code(8, 9));
    blocks.extend([HUNK_RELOC32, 1, 0, 12, 1, 0, 4, 0]);
    blocks.extend([HUNK_RELOC32SHORT, 0x0002_0000, 0x0008_0010, 0x0000_0000, HUNK_END]);
    let hunks = parse(&executable(&blocks)).unwrap();
    assert_eq!(hunks[0].relocations, vec![(0, vec![12]), (0, vec![4]), (0, vec![8, 16])]);
    let back = stub(&payload(&hunks));
    assert_eq!(back.into_iter().map(|(_, memory)| memory).collect::<Vec<_>>(), loaded(&hunks));
}

#[test]
fn trailing_zeros_are_left_to_the_cleared_memory() {
    let blocks = [HUNK_HEADER, 0, 2, 0, 1, 4, 2, HUNK_DATA, 4, 7, 0, 0, 0, HUNK_END, HUNK_DATA, 2, 0, 0];
    let mut file = executable(&blocks);
    file.extend(executable(&[HUNK_END]));
    let hunks = parse(&file).unwrap();
    let packed = payload(&hunks);
    assert_eq!(long(&packed, 16), 0, "a hunk of zeros has no stream");
    assert_eq!(stub(&packed)[0].1, [0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn an_executable_cut_short_anywhere_is_refused() {
    let mut short = vec![HUNK_HEADER, 0, 1, 0, 0, 4, HUNK_CODE, 4];
    short.extend(code(4, 3));
    short.extend([HUNK_RELOC32SHORT, 0x0002_0000, 0x0004_0008, 0x0000_0000, HUNK_END]);
    for file in [three_hunks(), executable(&short)] {
        assert!(parse(&file).is_ok());
        for cut in 0..file.len() {
            assert!(parse(&file[..cut]).is_err(), "cut at {cut} of {}", file.len());
        }
    }
}

#[test]
fn what_the_stub_cannot_load_is_refused() {
    let header = |count: u32, last: u32| vec![HUNK_HEADER, 0, count, 0, last];
    assert_eq!(parse(&executable(&[0x3F3])), Err(Problem::NotExecutable), "short");
    assert_eq!(parse(&executable(&[0x3E7, 0, 1, 0, 0, 1])), Err(Problem::NotExecutable), "an object");
    assert_eq!(parse(&executable(&[HUNK_HEADER, 4, 0])), Err(Problem::NotExecutable), "a library name");
    assert_eq!(parse(&executable(&header(1, 1))), Err(Problem::NotExecutable), "the hunks do not add up");
    let mut overlay = header(1, 0);
    overlay.extend([1, 0x3F5]);
    assert_eq!(parse(&executable(&overlay)), Err(Problem::Unsupported(0x3F5)));
    let mut extended = header(1, 0);
    extended.push(MEMORY | 1);
    assert_eq!(parse(&executable(&extended)), Err(Problem::Unsupported(HUNK_HEADER)));
    let mut many = header(17, 16);
    many.extend([0; 17]);
    assert_eq!(parse(&executable(&many)), Err(Problem::TooManyHunks(17)));
    let mut overflowing = header(1, 0);
    overflowing.extend([1, HUNK_DATA, 2, 0, 0, HUNK_END]);
    assert_eq!(parse(&executable(&overflowing)), Err(Problem::Broken), "bytes beyond the size");
    let mut astray = header(1, 0);
    astray.extend([1, HUNK_DATA, 1, 0, HUNK_RELOC32, 1, 3, 0, 0, HUNK_END]);
    assert_eq!(parse(&executable(&astray)), Err(Problem::Broken), "towards a hunk not there");
    let mut outside = header(1, 0);
    outside.extend([1, HUNK_DATA, 1, 0, HUNK_RELOC32, 1, 0, 2, 0, HUNK_END]);
    assert_eq!(parse(&executable(&outside)), Err(Problem::Broken), "beyond the bytes");
    let mut extra = header(1, 0);
    extra.extend([1, HUNK_BSS, 1, HUNK_END, HUNK_BSS, 1]);
    assert_eq!(parse(&executable(&extra)), Err(Problem::Broken), "more hunks than the header");
    let mut odd = header(1, 0);
    odd.extend([1, HUNK_DATA, 1, 0, HUNK_RELOC32SHORT]);
    let mut file = executable(&odd);
    file.extend([0, 1]);
    assert_eq!(parse(&file), Err(Problem::NotExecutable), "a short group cut short");
    let mut debug = header(1, 0);
    debug.extend([1, HUNK_DEBUG, 9]);
    assert_eq!(parse(&executable(&debug)), Err(Problem::NotExecutable), "debug cut short");
}

#[test]
fn the_problems_say_what_is_wrong() {
    let all = [
        (Problem::NotExecutable, "not a Hunk executable"),
        (Problem::Unsupported(0x3F5), "hunk block $3F5 is not supported"),
        (Problem::TooManyHunks(20), "20 hunks, at most 16"),
        (Problem::Broken, "a hunk's bytes or relocations do not fit"),
        (Problem::Stub, "the stub must be whole words"),
    ];
    for (problem, text) in all {
        assert_eq!(problem.to_string(), text);
    }
}
