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
//! `hirahira-assets crunch <stub> <executable> <out>`: crunches the Amiga executable
//! (`hirahira_assets::amiga::crunch`).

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
        [command, stub, executable, out] if command == "crunch" => crunch(stub, executable, out),
        [art, out] => {
            hirahira_assets::build(Path::new(art), Path::new(out)).map_err(|error| error.to_string())
        }
        _ => {
            eprintln!(
                "usage: hirahira-assets [amiga] <art folder> <output folder>\n       \
                 hirahira-assets msx <paintings folder> <blossom cells folder> <output folder>\n       \
                 hirahira-assets site <output folder>\n       \
                 hirahira-assets crunch <stub> <executable> <out>"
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

/// Writes in `out` the executable `executable` crunched with the stub `stub`, and says the sizes.
fn crunch(stub: &str, executable: &str, out: &str) -> Result<(), String> {
    let read = |path: &str| std::fs::read(path).map_err(|error| format!("{path}: {error}"));
    let file = read(executable)?;
    let crunched =
        hirahira_assets::amiga::crunch::crunch(&read(stub)?, &file).map_err(|error| error.to_string())?;
    std::fs::write(out, &crunched).map_err(|error| format!("{out}: {error}"))?;
    println!("{executable}: {} bytes, crunched {} bytes", file.len(), crunched.len());
    Ok(())
}
