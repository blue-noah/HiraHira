//! `hirahira-site <site folder>`: writes the website's pages and blossom pictures, and removes the
//! pictures no blossom uses any more.
//!
//! `hirahira-site --check <site folder>`: changes nothing, and lists the files that differ from
//! what the generator writes; exits with 1 if there are any.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (checking, site) = match arguments.as_slice() {
        [flag, site] if flag == "--check" => (true, site),
        [site] if !site.starts_with("--") => (false, site),
        _ => {
            eprintln!("usage: hirahira-site [--check] <site folder>");
            return ExitCode::FAILURE;
        }
    };
    let site = Path::new(site);
    let result = if checking { hirahira_site::check(site) } else { hirahira_site::write(site) };
    match result {
        Ok(paths) if checking && !paths.is_empty() => {
            for path in &paths {
                eprintln!("{path}");
            }
            eprintln!("the site is out of date: run  cargo run -p hirahira_site -- {}", site.display());
            ExitCode::FAILURE
        }
        Ok(paths) => {
            for path in &paths {
                println!("{path}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("hirahira-site: {error}");
            ExitCode::FAILURE
        }
    }
}
