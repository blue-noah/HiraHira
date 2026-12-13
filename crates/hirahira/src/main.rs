//! HiraHira per macOS e browser: la composition root collega sessione, finestra, tastiera, tocchi,
//! disegno e audio (ADR 0002).

mod app;
mod keyboard;
mod platform;
mod touch;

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
