//! Writes HiraHira's website (`web/site`, plan `docs/plans/site.md`) from templates and from the
//! game's own data, so that the pages cannot drift from the game:
//!
//! - the blossoms, their names, species and colours, and the seasons come from the catalogue
//!   (`hirahira_garden`), and every blossom's picture is drawn as SVG from its rig;
//! - the menu's rows, the paces and the title pond's choices come from `hirahira_game`, the size of
//!   the field and the rules from `hirahira_core`;
//! - the controls are described once, in [`controls`];
//! - the site's own words, kanji, flowering months and descriptions, are in [`notes`], keyed by the
//!   catalogue's names, and the tests check that they cover it exactly.
//!
//! The files the pages link to carry a fingerprint of their content in their address (`?v=…`), so
//! they can be cached for a year (`web/_headers`).
//!
//! The same generator writes the Amiga 1200 site, `web/amiga` ([`amiga`]), with the main site's
//! font, colours and stylesheet.
//!
//! Both sites get the script of the anonymous statistics, `stats.js` ([`pages::stats_script`]),
//! written with the game's own lists (ADR 0034).

pub mod amiga;
pub mod controls;
pub mod notes;
pub mod pages;
pub mod status;
pub mod svg;
pub mod text;

use std::fmt;
use std::path::{Path, PathBuf};

use pages::Addresses;

/// The folder whose files all come from the generator: a file in it that the generator does not
/// write is left over, and goes.
pub const OWNED: &str = "img/flowers";

/// The size the blossoms' SVGs declare, in pixels.
const BLOSSOM_SIZE: u16 = 240;

/// A file of the site: its path, relative to the site's folder, and its content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// The path, with `/` between folders.
    pub path: String,
    /// The content.
    pub bytes: Vec<u8>,
}

/// An error reading or writing the site.
#[derive(Debug)]
pub struct Error {
    path: PathBuf,
    source: std::io::Error,
}

impl Error {
    fn at(path: &Path) -> impl FnOnce(std::io::Error) -> Self + '_ {
        move |source| Self { path: path.to_owned(), source }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path.display(), self.source)
    }
}

impl std::error::Error for Error {}

/// The fingerprints of the files the pages link to.
struct Fingerprints(Vec<(String, String)>);

impl Addresses for Fingerprints {
    fn address(&self, path: &str) -> String {
        match self.0.iter().find(|(known, _)| known == path) {
            Some((_, fingerprint)) => format!("/{path}?v={fingerprint}"),
            None => panic!("{path} is linked but not fingerprinted"),
        }
    }
}

/// Every file the generator writes into the site's folder `site`: the pages and the blossoms'
/// pictures. It reads the fonts and the images the pages link to, for their fingerprints.
///
/// # Errors
///
/// A file the pages link to cannot be read.
pub fn generate(site: &Path) -> Result<Vec<File>, Error> {
    let mut fingerprints = Vec::new();
    for path in pages::linked_files() {
        let full = site.join(&path);
        let bytes = std::fs::read(&full).map_err(Error::at(&full))?;
        fingerprints.push((path, text::fingerprint(&bytes)));
    }
    let mut files = Vec::new();
    let script = pages::stats_script().into_bytes();
    fingerprints.push((pages::STATS.to_owned(), text::fingerprint(&script)));
    files.push(File { path: pages::STATS.into(), bytes: script });
    for (season, flower) in pages::blossoms() {
        let svg = svg::blossom(&flower.rig, season.light, BLOSSOM_SIZE).into_bytes();
        let path = pages::blossom_file(flower);
        fingerprints.push((path.clone(), text::fingerprint(&svg)));
        files.push(File { path, bytes: svg });
    }
    let addresses = Fingerprints(fingerprints);
    files.push(File { path: "index.html".into(), bytes: pages::index(&addresses).into_bytes() });
    files.push(File { path: "play.html".into(), bytes: pages::play(&addresses).into_bytes() });
    files.push(File { path: "status.html".into(), bytes: pages::status(&addresses).into_bytes() });
    files.push(File { path: "404.html".into(), bytes: pages::not_found(&addresses).into_bytes() });
    Ok(files)
}

/// The Amiga site's files the pages link to, from the Amiga site's folder `amiga`, except the font,
/// which is the main site's, from `site`; with the font's bytes, which the Amiga site gets a copy of.
fn amiga_fingerprints(site: &Path, amiga: &Path) -> Result<(Fingerprints, Vec<u8>), Error> {
    let mut fingerprints = Vec::new();
    let mut font = Vec::new();
    for path in amiga::linked_files() {
        let full = if path == pages::FONT { site.join(&path) } else { amiga.join(&path) };
        let bytes = std::fs::read(&full).map_err(Error::at(&full))?;
        fingerprints.push((path.clone(), text::fingerprint(&bytes)));
        if path == pages::FONT {
            font = bytes;
        }
    }
    Ok((Fingerprints(fingerprints), font))
}

/// Every file the generator writes into the Amiga site's folder `amiga`: the pages, and the main
/// site's font, copied from `site`; the icons are the Amiga site's own, its blossom in pixel art.
/// With `disks`, the folder of the two ADFs built by `amiga/Makefile` and of their `SHA256SUMS`,
/// the pages carry their sizes and checksums.
///
/// # Errors
///
/// A file the pages link to, a disk or the checksums cannot be read, or the checksums do not
/// list a disk.
pub fn generate_amiga(site: &Path, amiga: &Path, disks: Option<&Path>) -> Result<Vec<File>, Error> {
    let (mut addresses, font) = amiga_fingerprints(site, amiga)?;
    let script = pages::stats_script().into_bytes();
    addresses.0.push((pages::STATS.to_owned(), text::fingerprint(&script)));
    let mut files = vec![
        File { path: pages::STATS.into(), bytes: script },
        File { path: pages::FONT.into(), bytes: font },
    ];
    let built = disks.map(built_disks).transpose()?;
    files.push(File {
        path: "index.html".into(),
        bytes: amiga::index(&addresses, built.as_ref()).into_bytes(),
    });
    files.push(File { path: "play.html".into(), bytes: amiga::play(&addresses).into_bytes() });
    files.push(File { path: "404.html".into(), bytes: amiga::not_found(&addresses).into_bytes() });
    Ok(files)
}

/// The two disks in `folder` as built: their sizes, and their checksums from the `SHA256SUMS` the
/// build wrote next to them.
fn built_disks(folder: &Path) -> Result<[amiga::Built; 2], Error> {
    let path = folder.join(amiga::SUMS);
    let sums = std::fs::read_to_string(&path).map_err(Error::at(&path))?;
    let [first, second] = amiga::DISK_SET.map(|disk| {
        let full = folder.join(disk.file);
        let bytes = std::fs::metadata(&full).map_err(Error::at(&full))?.len();
        let sha256 = amiga::checksum(&sums, disk.file).ok_or_else(|| Error {
            path: path.clone(),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("no checksum of {}", disk.file),
            ),
        })?;
        Ok::<_, Error>(amiga::Built { bytes, sha256 })
    });
    Ok([first?, second?])
}

/// The files in the owned folder that the generator does not write.
fn leftovers(site: &Path, files: &[File]) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(site.join(OWNED)) else { return Vec::new() };
    let mut found: Vec<String> = entries
        .flatten()
        .map(|entry| format!("{OWNED}/{}", entry.file_name().to_string_lossy()))
        .filter(|path| !files.iter().any(|file| file.path == *path))
        .collect();
    found.sort();
    found
}

/// Writes the site into `site` and removes what is left over in the owned folder. Returns the
/// paths of the files that changed, were written or were removed.
///
/// # Errors
///
/// A file cannot be read, written or removed.
pub fn write(site: &Path) -> Result<Vec<String>, Error> {
    write_files(site, &generate(site)?)
}

/// Writes `files` into `folder` and removes what is left over in its owned folder, if it has one.
/// Returns the paths of the files that changed, were written or were removed.
///
/// # Errors
///
/// A file cannot be written or removed.
pub fn write_files(site: &Path, files: &[File]) -> Result<Vec<String>, Error> {
    let mut changed = Vec::new();
    for file in files {
        let path = site.join(&file.path);
        if std::fs::read(&path).ok().as_deref() != Some(file.bytes.as_slice()) {
            let folder = path.parent().unwrap_or(site);
            std::fs::create_dir_all(folder).map_err(Error::at(folder))?;
            std::fs::write(&path, &file.bytes).map_err(Error::at(&path))?;
            changed.push(file.path.clone());
        }
    }
    for leftover in leftovers(site, files) {
        let path = site.join(&leftover);
        std::fs::remove_file(&path).map_err(Error::at(&path))?;
        changed.push(leftover);
    }
    Ok(changed)
}

/// The differences between the site in `site` and what the generator writes: files that differ,
/// are missing or are left over. Empty when the site is up to date.
///
/// # Errors
///
/// A file the pages link to cannot be read.
pub fn check(site: &Path) -> Result<Vec<String>, Error> {
    Ok(check_files(site, &generate(site)?))
}

/// The differences between the files in `site` and `files`: files that differ, are missing or are
/// left over in the owned folder. Empty when the folder is up to date.
#[must_use]
pub fn check_files(site: &Path, files: &[File]) -> Vec<String> {
    let mut differences = Vec::new();
    for file in files {
        match std::fs::read(site.join(&file.path)) {
            Ok(bytes) if bytes == file.bytes => {}
            Ok(_) => differences.push(format!("{} differs from what the generator writes", file.path)),
            Err(_) => differences.push(format!("{} is missing", file.path)),
        }
    }
    for leftover in leftovers(site, files) {
        differences.push(format!("{leftover} is not written by the generator"));
    }
    differences
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "img/x.webp is linked but not fingerprinted")]
    fn a_page_cannot_link_a_file_without_its_fingerprint() {
        let fingerprints = Fingerprints(vec![("img/y.webp".into(), "0123".into())]);
        assert_eq!(fingerprints.address("img/y.webp"), "/img/y.webp?v=0123");
        let _ = fingerprints.address("img/x.webp");
    }
}
