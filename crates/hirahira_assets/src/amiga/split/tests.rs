#[path = "program.rs"]
mod program;

use super::*;
use program::{executable, program};

#[test]
fn the_first_part_is_what_the_entry_reaches_without_the_gate() {
    let sections = reach(&program(), "text.gate").unwrap();
    let names = |first| -> Vec<&str> {
        let part = sections.iter().filter(move |section| section.first == first);
        part.map(|section| section.name.as_str()).collect()
    };
    assert_eq!(names(true), [".text._start", ".text.show", ".rodata.words", ".data.state"]);
    assert_eq!(names(false), [".text.gate", ".text.play", ".bss.board", ".text.never"]);
    assert_eq!(sections[1].size, 100);
}

#[test]
fn the_script_has_six_sections_with_the_entry_first_and_none_empty() {
    let mut sections = reach(&program(), "text.gate").unwrap();
    sections.push(sections[1].clone());
    let script = script(&sections);
    let places: Vec<usize> = [
        ".text1 : {\n    hirahira_text = .;",
        "*(.text._start)",
        "*(.rodata.words)",
        "*(.text._start)\n    *(.text.show)\n    LONG(0)",
        ".data1 : {",
        "*(.data.state)",
        ".bss1 : {\n    hirahira_bss = .;\n    . = . + 4;",
        ".text2 : {",
        "*(.text.gate)",
        ".data2 : {\n    LONG(0)",
        ".bss2 : {",
        "*(.bss.board)",
    ]
    .iter()
    .map(|text| script.find(text).unwrap_or_else(|| panic!("{text} in {script}")))
    .collect();
    assert!(places.is_sorted(), "{places:?}");
    assert_eq!(script.matches("*(.text.show)").count(), 1, "a name shared by two sections once");
}

#[test]
fn what_is_not_the_program_is_refused() {
    let whole = program();
    assert_eq!(reach(b"HiraHira", "text.gate"), Err(Fault::NotRelocatable));
    assert_eq!(reach(&whole, "play"), Err(Fault::NoSymbol));
    for length in (6..whole.len() - 8).step_by(3) {
        assert!(reach(&whole[..length], "text.gate").is_err(), "cut at {length}");
    }
    // Sections, none, and the file ends anywhere before saying which has the names.
    let mut empty = whole.clone();
    empty[48..50].fill(0);
    for length in 6..=52 {
        assert_eq!(reach(&empty[..length], "text.gate"), Err(Fault::NotRelocatable), "{length} bytes");
    }
    // One word at a time that leads out of the file, or to its end, where a name does not finish.
    let mut faults = 0;
    for at in (16..whole.len() - 4).step_by(2) {
        for value in (whole.len() - 40..=whole.len()).chain([1 << 20]) {
            let mut broken = [&whole[..], b"?"].concat();
            broken[at..at + 4].copy_from_slice(&u32::try_from(value).unwrap().to_be_bytes());
            faults += usize::from(reach(&broken, "text.gate") == Err(Fault::NotRelocatable));
        }
    }
    assert!(faults > 1000, "{faults}");
    assert!(Fault::NotRelocatable.to_string().contains("ELF"));
    assert!(Fault::NoSymbol.to_string().contains("gate"));
}

#[test]
fn the_two_files_hold_every_hunk_and_every_relocation_once() {
    let (first, second) = split(&[0x4E, 0x71, 0x4E, 0x75], &executable(6)).unwrap();
    // The first: a stub and a payload of three hunks, whose relocations stay among them.
    let payload = &crunch::parse(&first).unwrap()[1].bytes;
    assert_eq!(payload[..8], [0, 0, 0, 3, 0, 0, 0, 8]);
    assert!(second.len().is_multiple_of(4));
    assert_eq!(second[..4], [0, 0, 0, 6]);
    assert!(second[4..28].iter().all(|&byte| byte == 0), "the first hunks are already in memory");
    assert_eq!(second[28..32], [0, 0, 0, 8]);
    let groups = |payload: &[u8]| -> BTreeSet<(u8, u8)> {
        let hunks = usize::from(payload[3]);
        let streams: usize =
            (0..hunks).map(|hunk| usize::from(payload[4 + 8 * hunk + 7]).next_multiple_of(2)).sum();
        let mut at = 4 + 8 * hunks + streams;
        let mut groups = BTreeSet::new();
        while payload[at] != 0xFF {
            groups.insert((payload[at + 1], payload[at + 3]));
            // One step: a byte, or 0 and four; padded.
            at += 6 + if payload[at + 6] == 0 { 6 } else { 2 };
        }
        groups
    };
    let mut all = groups(payload);
    assert_eq!(all.len(), 9);
    all.extend(groups(&second));
    assert_eq!(all.len(), 36);
}

#[test]
fn an_executable_of_another_shape_is_refused() {
    assert_eq!(split(&[0; 4], &executable(4)), Err(Problem::Broken));
    assert_eq!(split(&[0; 3], &executable(6)), Err(Problem::Stub));
    assert_eq!(split(&[0; 4], b""), Err(Problem::NotExecutable));
}

#[test]
fn the_three_pieces_go_one_after_the_other_each_to_the_end_of_a_block() {
    let file = join([&[1; 496], b"", &[3; 513]]);
    assert!(file.starts_with(b"HHGM\0\0\x01\xF0\0\0\0\0\0\0\x02\x01\x01"));
    assert_eq!((file.len(), file[511], file[512], file[1024], file[1025]), (1536, 1, 3, 3, 0));
}
