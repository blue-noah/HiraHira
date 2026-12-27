//! The Amiga executable in two parts: a small first one, which `AmigaDOS` loads and which puts the
//! loader on the screen, and the rest of the game, which the first part reads meanwhile.
//!
//! The two parts are one program, linked once: the code and the data they share are in the first,
//! and what the first does not reach is in the second. Nobody lists by hand what goes where:
//!
//! 1. `hirahira-assets reach <elf> <gate> <script>` reads the relocatable ELF of the whole program,
//!    with a section for every function and every constant, follows the relocations from
//!    `_start` without entering the function `gate`, the door of the second part, and writes
//!    the linker script that lays out the two parts, six sections, each one hunk
//!    ([`reach`], [`script`]);
//! 2. `hirahira-assets split <stub> <executable> <first> <second>` takes the Hunk executable that
//!    comes out of it, crunches its first three hunks for `AmigaDOS` as [`super::crunch`] does, and
//!    writes the others packed, with every relocation from and to them, for the first part to read
//!    ([`split`]).
//!
//! The second file is a payload of [`super::crunch`] whose first [`FIRST`] hunks are empty: they
//! are already in memory.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use super::crunch::{self, Hunk, Problem};

/// The hunks of the first part: code and constants, data, cleared data.
pub const FIRST: usize = 3;
/// The hunks of both.
pub const ALL: usize = 2 * FIRST;

/// What cannot be done with the program's ELF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// It is not a big-endian 32-bit relocatable ELF, or it is cut short.
    NotRelocatable,
    /// `_start` or the gate are not there.
    NoSymbol,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NotRelocatable => "not a relocatable ELF for the 68000",
            Self::NoSymbol => "the entry or the gate is not among the symbols",
        })
    }
}

/// A section the program occupies memory with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub size: u32,
    /// Reached before the gate.
    pub first: bool,
}

struct Elf<'a>(&'a [u8]);

impl<'a> Elf<'a> {
    fn long(&self, at: usize) -> Result<u32, Fault> {
        let bytes = self.0.get(at..at + 4).ok_or(Fault::NotRelocatable)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn word(&self, at: usize) -> Result<usize, Fault> {
        Ok((self.long(at)? >> 16) as usize)
    }

    /// The header of section `index`: name, type, flags, address, offset, size, link, info.
    fn header(&self, table: usize, index: usize) -> Result<[u32; 8], Fault> {
        let at = table + 40 * index;
        let mut fields = [0; 8];
        for (field, slot) in fields.iter_mut().enumerate() {
            *slot = self.long(at + 4 * field)?;
        }
        Ok(fields)
    }

    fn name(&self, table: u32, at: u32) -> Result<&'a str, Fault> {
        let rest = self.0.get((table + at) as usize..).ok_or(Fault::NotRelocatable)?;
        let end = rest.iter().position(|&byte| byte == 0).ok_or(Fault::NotRelocatable)?;
        std::str::from_utf8(&rest[..end]).map_err(|_| Fault::NotRelocatable)
    }
}

/// The sections of the relocatable program `elf` that take memory, in the order of the file, each
/// told whether `_start` reaches it without going through the section of the function `gate`.
///
/// # Errors
///
/// [`Fault`] if the file is not what it should be, or the two functions are not there.
pub fn reach(elf: &[u8], gate: &str) -> Result<Vec<Section>, Fault> {
    /// `SHT_SYMTAB`, `SHT_RELA`, `SHF_ALLOC` and the first of the special section numbers.
    const SYMBOLS: u32 = 2;
    const RELA: u32 = 4;
    const ALLOC: u32 = 2;
    const SPECIAL: usize = 0xFF00;
    let elf = Elf(elf);
    if elf.0.get(..6) != Some(&b"\x7FELF\x01\x02"[..]) || elf.word(16)? != 1 {
        return Err(Fault::NotRelocatable);
    }
    let table = elf.long(32)? as usize;
    let headers = (0..elf.word(48)?).map(|index| elf.header(table, index)).collect::<Result<Vec<_>, _>>()?;
    let names = headers.get(elf.word(50)?).ok_or(Fault::NotRelocatable)?[4];
    let symbols = headers.iter().find(|header| header[1] == SYMBOLS).ok_or(Fault::NotRelocatable)?;
    let strings = headers.get(symbols[6] as usize).ok_or(Fault::NotRelocatable)?[4];
    // Each symbol's section, and those of the entry and of the gate.
    let (mut homes, mut entry, mut door) = (Vec::new(), None, None);
    for symbol in 0..symbols[5] / 16 {
        let at = (symbols[4] + 16 * symbol) as usize;
        let name = elf.name(strings, elf.long(at)?)?;
        let home = Some(elf.word(at + 14)?).filter(|&home| home > 0 && home < SPECIAL);
        if name == "_start" {
            entry = home;
        } else if name == gate {
            door = home;
        }
        homes.push(home);
    }
    let (entry, door) = entry.zip(door).ok_or(Fault::NoSymbol)?;
    let mut reached = BTreeSet::from([entry]);
    let mut open = vec![entry];
    while let Some(from) = open.pop() {
        let relocations = headers.iter().filter(|header| header[1] == RELA && header[7] as usize == from);
        for header in relocations {
            for relocation in 0..header[5] / 12 {
                let symbol = elf.long((header[4] + 12 * relocation) as usize + 4)? >> 8;
                let home = homes.get(symbol as usize).ok_or(Fault::NotRelocatable)?;
                if let Some(home) = home.filter(|&home| home != door)
                    && reached.insert(home)
                {
                    open.push(home);
                }
            }
        }
    }
    let used = headers.iter().enumerate().filter(|(_, header)| header[2] & ALLOC != 0 && header[5] > 0);
    used.map(|(index, header)| {
        let name = elf.name(names, header[0])?.to_owned();
        Ok(Section { name, size: header[5], first: reached.contains(&index) })
    })
    .collect()
}

/// The kind of a section by its name: 0 code and constants, 1 data, 2 cleared data.
fn kind(name: &str) -> usize {
    if name.starts_with(".data") {
        1
    } else if name.starts_with(".bss") {
        2
    } else {
        0
    }
}

/// The linker script of the two parts: six sections, in the order of the hunks, `_start` first; the
/// first three begin with the symbols the first part knows its own hunks by. A long word in each, so
/// that none is empty: vlink would leave it out, and the others would change number.
#[must_use]
pub fn script(sections: &[Section]) -> String {
    let mut script = String::from("SECTIONS {\n");
    for (part, first) in [(1, true), (2, false)] {
        for (index, name) in ["text", "data", "bss"].into_iter().enumerate() {
            let _ = writeln!(script, "  .{name}{part} : {{");
            if first {
                let _ = writeln!(script, "    hirahira_{name} = .;");
            }
            if first && index == 0 {
                script.push_str("    *(.text._start)\n");
            }
            let mut names: Vec<&str> = sections
                .iter()
                .filter(|section| section.first == first && kind(&section.name) == index)
                .map(|section| section.name.as_str())
                .collect();
            names.sort_unstable();
            names.dedup();
            for name in names {
                let _ = writeln!(script, "    *({name})");
            }
            script.push_str(if index == 2 { "    . = . + 4;\n" } else { "    LONG(0)\n" });
            script.push_str("  }\n");
        }
    }
    script.push_str("  /DISCARD/ : { *(.comment) *(.note*) *(.llvmbc) *(.llvmcmd) }\n}\n");
    script
}

/// The two files of the Hunk executable `file`: the first part, crunched with the stub `stub`, and
/// the second, packed.
///
/// # Errors
///
/// [`Problem`] if `file` is not an executable of [`ALL`] hunks, or the stub is not whole.
pub fn split(stub: &[u8], file: &[u8]) -> Result<(Vec<u8>, Vec<u8>), Problem> {
    let hunks = crunch::parse(file)?;
    if hunks.len() != ALL {
        return Err(Problem::Broken);
    }
    // vlink puts together the hunks of a kind, code, data and cleared data: each kind's first is the
    // first part's.
    let place = |hunk: usize| hunk / 2 + FIRST * (hunk % 2);
    let mut ordered = vec![Hunk::default(); ALL];
    for (at, mut hunk) in hunks.into_iter().enumerate() {
        for (target, _) in &mut hunk.relocations {
            *target = u32::try_from(place(*target as usize)).unwrap_or(0);
        }
        ordered[place(at)] = hunk;
    }
    let hunks = ordered;
    // The relocations of the first part towards the second wait for it.
    let towards = |hunk: &Hunk, second: bool| -> Vec<(u32, Vec<u32>)> {
        let there = |target: u32| target as usize >= FIRST;
        hunk.relocations.iter().filter(|(target, _)| there(*target) == second).cloned().collect()
    };
    let first: Vec<Hunk> = hunks[..FIRST]
        .iter()
        .map(|hunk| Hunk { relocations: towards(hunk, false), ..hunk.clone() })
        .collect();
    let second: Vec<Hunk> = hunks[..FIRST]
        .iter()
        .map(|hunk| Hunk { relocations: towards(hunk, true), ..Hunk::default() })
        .chain(hunks[FIRST..].iter().cloned())
        .collect();
    let mut rest = crunch::payload(&second);
    while !rest.len().is_multiple_of(4) {
        rest.push(0);
    }
    Ok((crunch::with_stub(stub, &first)?, rest))
}

/// `HiraHira.gme`: its head, `HHGM` and the length of each of the three `pieces`, then the pieces, in
/// the order in which the start reads them, the sounds, the second part and the title screen: each
/// ends where a block of the disk does, so that the next is read straight to its place.
#[must_use]
pub fn join(pieces: [&[u8]; 3]) -> Vec<u8> {
    let mut file = b"HHGM".to_vec();
    for piece in pieces {
        file.extend_from_slice(&u32::try_from(piece.len()).unwrap_or(0).to_be_bytes());
    }
    for piece in pieces {
        file.extend_from_slice(piece);
        file.resize(file.len().next_multiple_of(512), 0);
    }
    file
}

#[cfg(test)]
mod tests;
