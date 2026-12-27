//! Programs for the tests of the division, those of the module and of the command.

/// A relocatable ELF with `sections`, each with its name, flags, size and the symbols it points to,
/// by the section they are in: one symbol for each section, called as the section without its dot,
/// or `_start` for the first.
pub fn elf(sections: &[(&str, u32, u32, &[usize])]) -> Vec<u8> {
    let mut names = b"\0.shstrtab\0".to_vec();
    let mut strings = vec![0];
    let mut symbols = vec![0; 16];
    let mut headers: Vec<[u32; 10]> = vec![[0; 10]];
    let mut out = b"\x7FELF\x01\x02\x01".to_vec();
    out.resize(52, 0);
    let long = |value: usize| u32::try_from(value).unwrap();
    for (index, (name, flags, size, _)) in sections.iter().enumerate() {
        headers.push([long(names.len()), 1, *flags, 0, 0, *size, 0, 0, 4, 0]);
        names.extend_from_slice(name.as_bytes());
        names.push(0);
        let symbol = if index == 0 { "_start" } else { &name[1..] };
        for field in [long(strings.len()), 0, 0, long(index + 1)] {
            symbols.extend_from_slice(&field.to_be_bytes());
        }
        strings.extend_from_slice(symbol.as_bytes());
        strings.push(0);
    }
    // An absolute symbol, as those of the files.
    symbols.extend_from_slice(&[0; 14]);
    symbols.extend_from_slice(&[0xFF, 0xF1]);
    for (index, (_, _, _, targets)) in sections.iter().enumerate() {
        let at = long(out.len());
        for &target in *targets {
            for field in [0, long(target + 1) << 8 | 1, 0] {
                out.extend_from_slice(&field.to_be_bytes());
            }
        }
        headers.push([1, 4, 0, 0, at, long(12 * targets.len()), 0, long(index + 1), 4, 12]);
    }
    let table = headers.len();
    for (kind, bytes, link) in [(2, &symbols, table + 1), (3, &strings, 0), (3, &names, 0)] {
        headers.push([1, kind, 0, 0, long(out.len()), long(bytes.len()), long(link), 0, 4, 16]);
        out.extend_from_slice(bytes);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    let at = long(out.len());
    for header in &headers {
        for field in header {
            out.extend_from_slice(&field.to_be_bytes());
        }
    }
    let short = |value: usize| u16::try_from(value).unwrap().to_be_bytes();
    out[16..18].copy_from_slice(&short(1));
    out[32..36].copy_from_slice(&at.to_be_bytes());
    out[48..50].copy_from_slice(&short(headers.len()));
    out[50..52].copy_from_slice(&short(headers.len() - 1));
    out
}

/// `_start` calls `show` and the gate; `show` reads a constant and data, and calls itself; the gate
/// calls `play`, which shares `show` and has cleared data; nobody calls `never`; the comment takes no
/// memory.
pub fn program() -> Vec<u8> {
    elf(&[
        (".text._start", 6, 10, &[1, 2]),
        (".text.show", 6, 100, &[3, 4, 1]),
        (".text.gate", 6, 20, &[5]),
        (".rodata.words", 2, 30, &[]),
        (".data.state", 3, 40, &[]),
        (".text.play", 6, 5000, &[1, 6]),
        (".bss.board", 3, 60, &[]),
        (".text.never", 6, 70, &[]),
        (".comment", 0, 80, &[]),
        (".text.empty", 6, 0, &[]),
    ])
}

/// The long words of a Hunk executable of `count` hunks of three long words each: every one with
/// data, and a relocation towards each hunk.
pub fn executable(count: u32) -> Vec<u8> {
    let mut longs = vec![0x3F3, 0, count, 0, count - 1];
    longs.extend((0..count).map(|_| 8));
    for hunk in 0..count {
        longs.extend([0x3EA, 8]);
        longs.extend([hunk + 1; 8]);
        longs.push(0x3EC);
        for target in 0..count {
            longs.extend([1, target, 4 * target]);
        }
        longs.extend([0, 0x3F2]);
    }
    longs.into_iter().flat_map(u32::to_be_bytes).collect()
}
