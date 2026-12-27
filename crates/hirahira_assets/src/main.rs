//! `hirahira-assets <art folder> <output folder>`: regenerates the backgrounds.
//!
//! `hirahira-assets amiga <art folder> <output folder>`: regenerates the Amiga assets.
//!
//! `hirahira-assets msx <paintings folder> <blossom cells folder> <output folder>`: the assets of the
//! MSX2++ game and proof of concept on the V9968 (`hirahira_assets::msx`).
//!
//! `hirahira-assets site <output folder>`: the game's data and the blossoms' pictures for the website
//! (`hirahira_assets::site`).
//!
//! `hirahira-assets reach <elf> <gate> <script>` and `hirahira-assets split <stub> <executable>
//! <first> <second>`: divide it into the part that shows the loader and the rest
//! (`hirahira_assets::amiga::split`); `hirahira-assets join <out> <sounds> <second> <title>` puts the
//! rest with what the start reads around it, `hirahira-assets changes <loader.hhl> <out>` cuts the
//! pictures the start does not show.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.as_slice() {
        [command, art, out] if command == "amiga" => {
            hirahira_assets::amiga::build(Path::new(art), Path::new(out)).map_err(|error| error.to_string())
        }
        [command, paintings, cells, out] if command == "msx" => {
            hirahira_assets::msx::build(Path::new(paintings), Path::new(cells), Path::new(out))
                .map_err(|error| error.to_string())
        }
        [command, out] if command == "site" => hirahira_assets::site::build(Path::new(out)),
        [command, elf, gate, script] if command == "reach" => reach(elf, gate, script),
        [command, stub, executable, first, second] if command == "split" => {
            split(stub, executable, first, second)
        }
        [command, loader, out] if command == "changes" => read(loader).and_then(|file| {
            write(out, hirahira_assets::amiga::loader::changes(&file).ok_or("not a loader.hhl")?)
        }),
        [command, out, sounds, part, title] if command == "join" => {
            read(sounds).and_then(|sounds| Ok([sounds, read(part)?, read(title)?])).and_then(|pieces| {
                write(out, &hirahira_assets::amiga::split::join(pieces.each_ref().map(Vec::as_slice)))
            })
        }
        [art, out] => {
            hirahira_assets::build(Path::new(art), Path::new(out)).map_err(|error| error.to_string())
        }
        _ => {
            eprintln!(
                "usage: hirahira-assets [amiga] <art folder> <output folder>\n       \
                 hirahira-assets msx <paintings folder> <blossom cells folder> <output folder>\n       \
                 hirahira-assets site <output folder>\n       \
                 hirahira-assets reach <elf> <gate> <script>\n       \
                 hirahira-assets split <stub> <executable> <first> <second>\n       \
                 hirahira-assets changes <loader.hhl> <out>\n       \
                 hirahira-assets join <out> <sounds> <second part> <title screen>"
            );
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("hirahira-assets: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The bytes of the file `path`.
fn read(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("{path}: {error}"))
}

/// Writes `bytes` in the file `path`.
fn write(path: &str, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|error| format!("{path}: {error}"))
}

/// Writes in `script` the linker script of the two parts of the program `elf`, divided at the
/// function `gate`, and says what is in the first, the biggest pieces first.
fn reach(elf: &str, gate: &str, script: &str) -> Result<(), String> {
    use hirahira_assets::amiga::split;
    let mut sections = split::reach(&read(elf)?, gate).map_err(|error| format!("{elf}: {error}"))?;
    write(script, split::script(&sections).as_bytes())?;
    sections.sort_by_key(|section| std::cmp::Reverse(section.size));
    let size =
        |first| sections.iter().filter(move |section| section.first == first).map(|section| section.size);
    println!("first part {} bytes, second {} bytes", size(true).sum::<u32>(), size(false).sum::<u32>());
    for section in sections.iter().filter(|section| section.first) {
        println!("{:8} {}", section.size, section.name);
    }
    Ok(())
}

/// Writes the two parts of `executable`: the first, crunched with the stub `stub`, in `first`, the
/// second in `second`; and says the sizes.
fn split(stub: &str, executable: &str, first: &str, second: &str) -> Result<(), String> {
    let (start, rest) = hirahira_assets::amiga::split::split(&read(stub)?, &read(executable)?)
        .map_err(|error| format!("{executable}: {error}"))?;
    write(first, &start)?;
    write(second, &rest)?;
    println!("{first}: {} bytes, {second}: {} bytes", start.len(), rest.len());
    Ok(())
}
