//! `hirahira-assets <art folder> <output folder>`: regenerates the backgrounds.
//!
//! `hirahira-assets amiga <art folder> <output folder> [--frost retouched|simple]`: regenerates
//! the Amiga assets.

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
        [art, out] => {
            hirahira_assets::build(Path::new(art), Path::new(out)).map_err(|error| error.to_string())
        }
        _ => {
            eprintln!(
                "usage: hirahira-assets [amiga] <art folder> <output folder> [--frost retouched|simple]"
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
