//! HiraHira for macOS and the browser: the composition root wires together session, window, keyboard,
//! touches, drawing and audio (ADR 0002).

mod app;
mod keyboard;
mod platform;
mod quit;
mod statistics;
mod telemetry;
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
