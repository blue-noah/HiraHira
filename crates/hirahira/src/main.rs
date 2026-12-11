//! HiraHira per macOS: la composition root collega sessione, finestra e disegno (ADR 0002).

mod app;
mod keyboard;

use std::process::ExitCode;

fn main() -> ExitCode {
    match app::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("HiraHira: {error}");
            ExitCode::FAILURE
        }
    }
}
