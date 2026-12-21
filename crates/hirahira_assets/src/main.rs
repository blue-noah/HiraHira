//! `hirahira-assets <art folder> <output folder>`: regenerates the backgrounds.
//!
//! `hirahira-assets amiga <art folder> <output folder> [--frost retouched|simple]`: regenerates
//! the Amiga assets.
//!
//! `hirahira-assets msx <painting> <blossom cells> <output folder>`: the assets of the MSX2++ proof
//! of concept on the V9968 (`hirahira_assets::msx`).
//!
//! `hirahira-assets crunch <stub> <executable> <out>`: crunches the Amiga executable
//! (`hirahira_assets::amiga::crunch`).

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.as_slice() {
        [command, art, out, options @ ..] if command == "amiga" => {
            hirahira_assets::amiga::Options::parse(options).map_err(str::to_owned).and_then(|options| {
                hirahira_assets::amiga::build(Path::new(art), Path::new(out), options)
                    .map_err(|error| error.to_string())
            })
        }
        [command, painting, cells, out] if command == "msx" => {
            hirahira_assets::msx::build(Path::new(painting), Path::new(cells), Path::new(out))
                .map_err(|error| error.to_string())
        }
        [command, stub, executable, out] if command == "crunch" => crunch(stub, executable, out),
        [art, out] => {
            hirahira_assets::build(Path::new(art), Path::new(out)).map_err(|error| error.to_string())
        }
        _ => {
            eprintln!(
                "usage: hirahira-assets [amiga] <art folder> <output folder> [--frost retouched|simple]\n       \
                 hirahira-assets msx <painting> <blossom cells> <output folder>\n       \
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
