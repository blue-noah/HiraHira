//! `hirahira-site <site folder> [<amiga site folder>]`: writes the website's pages and blossom
//! pictures, and removes the pictures no blossom uses any more; with a second folder, also the
//! Amiga 1200 site's pages, with the main site's font and icon.
//!
//! `hirahira-site --check <site folder> [<amiga site folder>]`: changes nothing, and lists the files
//! that differ from what the generator writes; exits with 1 if there are any.
//!
//! `hirahira-site --disks <adf folder> <site folder> <amiga site folder>`: writes both sites, the
//! Amiga one with the sizes and checksums of the two disks in the ADF folder, and
//! `disks/SHA256SUMS`: what the CI publishes, in a copy of the Amiga site.

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: hirahira-site [--check] <site folder> [<amiga site folder>]\n       \
                     hirahira-site --disks <adf folder> <site folder> <amiga site folder>";

/// What the command line asks for.
struct Request<'a> {
    checking: bool,
    site: &'a Path,
    amiga: Option<&'a Path>,
    disks: Option<&'a Path>,
}

/// A folder named on the command line: anything but a flag.
fn folder(argument: &str) -> Option<&Path> {
    (!argument.starts_with("--")).then(|| Path::new(argument))
}

fn request(arguments: &[String]) -> Option<Request<'_>> {
    match arguments {
        [flag, disks, site, amiga] if flag == "--disks" => Some(Request {
            checking: false,
            site: folder(site)?,
            amiga: Some(folder(amiga)?),
            disks: Some(folder(disks)?),
        }),
        [flag, rest @ ..] if flag == "--check" => {
            let inner = request(rest)?;
            (!inner.checking && inner.disks.is_none()).then_some(Request { checking: true, ..inner })
        }
        [site] => Some(Request { checking: false, site: folder(site)?, amiga: None, disks: None }),
        [site, amiga] => {
            Some(Request { checking: false, site: folder(site)?, amiga: Some(folder(amiga)?), disks: None })
        }
        _ => None,
    }
}

/// The paths that changed or differ, for one folder, with the folder before those of the Amiga site.
fn run(request: &Request<'_>) -> Result<Vec<String>, hirahira_site::Error> {
    let mut paths = if request.checking {
        hirahira_site::check(request.site)?
    } else {
        hirahira_site::write(request.site)?
    };
    if let Some(amiga) = request.amiga {
        let files = hirahira_site::generate_amiga(request.site, amiga, request.disks)?;
        let found = if request.checking {
            hirahira_site::check_files(amiga, &files)
        } else {
            hirahira_site::write_files(amiga, &files)?
        };
        paths.extend(found.into_iter().map(|path| format!("{}/{path}", amiga.display())));
    }
    Ok(paths)
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some(request) = request(&arguments) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    match run(&request) {
        Ok(paths) if request.checking && !paths.is_empty() => {
            for path in &paths {
                eprintln!("{path}");
            }
            let folders = arguments[1..].join(" ");
            eprintln!("the site is out of date: run  cargo run -p hirahira_site -- {folders}");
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
