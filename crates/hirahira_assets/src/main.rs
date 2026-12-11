//! `hirahira-assets <cartella art> <cartella di uscita>`: rigenera atlante e sfondi.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [art, out] = arguments.as_slice() else {
        eprintln!("uso: hirahira-assets <cartella art> <cartella di uscita>");
        return ExitCode::FAILURE;
    };
    match hirahira_assets::build(Path::new(art), Path::new(out)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("hirahira-assets: {error}");
            ExitCode::FAILURE
        }
    }
}
