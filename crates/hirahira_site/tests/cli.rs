//! The command-line tool, on a copy of the site's linked files in a temporary folder.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use hirahira_site::pages::linked_files;

/// A folder with the files the pages link to, filled with stand-ins.
fn site(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("hirahira-site-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for path in linked_files() {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, b"stand-in").unwrap();
    }
    root
}

fn run(arguments: &[&str], site: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hirahira-site")).args(arguments).arg(site).output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn the_tool_writes_the_site_then_finds_it_up_to_date() {
    let root = site("write");
    let written = run(&[], &root);
    assert!(written.status.success(), "{}", text(&written.stderr));
    let listed = text(&written.stdout);
    assert!(listed.contains("index.html") && listed.contains("img/flowers/sakura.svg"), "{listed}");

    let again = run(&[], &root);
    assert!(again.status.success() && again.stdout.is_empty(), "nothing changes the second time");

    let checked = run(&["--check"], &root);
    assert!(checked.status.success(), "{}", text(&checked.stderr));
    let index = std::fs::read_to_string(root.join("index.html")).unwrap();
    assert!(index.contains("/img/flowers/sakura.svg?v="), "fingerprinted addresses");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_check_lists_what_differs_is_missing_or_is_left_over() {
    let root = site("check");
    assert!(run(&[], &root).status.success());
    std::fs::write(root.join("index.html"), "edited by hand").unwrap();
    std::fs::remove_file(root.join("play.html")).unwrap();
    std::fs::write(root.join("img/flowers/tulip.webp"), "old").unwrap();

    let checked = run(&["--check"], &root);
    assert!(!checked.status.success());
    let report = text(&checked.stderr);
    assert!(report.contains("index.html differs"), "{report}");
    assert!(report.contains("play.html is missing"), "{report}");
    assert!(report.contains("img/flowers/tulip.webp is not written by the generator"), "{report}");

    let written = run(&[], &root);
    assert!(written.status.success());
    assert!(!root.join("img/flowers/tulip.webp").exists(), "leftovers go");
    assert!(run(&["--check"], &root).status.success());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_missing_linked_file_is_reported() {
    let root = site("missing");
    std::fs::remove_file(root.join("fonts/eb-garamond-latin.woff2")).unwrap();
    for arguments in [&[][..], &["--check"][..]] {
        let output = run(arguments, &root);
        assert!(!output.status.success());
        assert!(text(&output.stderr).contains("eb-garamond-latin.woff2"), "{}", text(&output.stderr));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn files_that_cannot_be_written_or_removed_are_reported() {
    // The blossoms' folder is a file.
    let root = site("folder");
    std::fs::write(root.join("img/flowers"), "a file, not a folder").unwrap();
    let output = run(&[], &root);
    assert!(!output.status.success() && text(&output.stderr).contains("img/flowers"));
    std::fs::remove_dir_all(root).unwrap();

    // A page is a folder.
    let root = site("page");
    std::fs::create_dir_all(root.join("index.html")).unwrap();
    let output = run(&[], &root);
    assert!(!output.status.success() && text(&output.stderr).contains("index.html"));
    std::fs::remove_dir_all(root).unwrap();

    // A leftover in the blossoms' folder is a folder.
    let root = site("leftover");
    std::fs::create_dir_all(root.join("img/flowers/old")).unwrap();
    let output = run(&[], &root);
    assert!(!output.status.success() && text(&output.stderr).contains("img/flowers/old"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn wrong_arguments_print_the_usage() {
    for arguments in [&[][..], &["--write"][..], &["a", "b", "c"][..]] {
        let output = Command::new(env!("CARGO_BIN_EXE_hirahira-site")).args(arguments).output().unwrap();
        assert!(!output.status.success());
        assert!(text(&output.stderr).contains("usage: hirahira-site [--check] <site folder>"));
    }
}

#[test]
fn the_committed_site_is_what_the_generator_writes() {
    let site = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/site");
    let differences = hirahira_site::check(&site).unwrap();
    assert!(
        differences.is_empty(),
        "run  cargo run -p hirahira_site -- web/site:\n{}",
        differences.join("\n")
    );
}

#[test]
fn a_site_never_written_misses_every_page_and_picture() {
    let root = site("fresh");
    let checked = run(&["--check"], &root);
    assert!(!checked.status.success());
    let report = text(&checked.stderr);
    assert!(
        report.contains("img/flowers/sakura.svg is missing") && report.contains("index.html is missing"),
        "{report}"
    );
    assert!(report.contains("cargo run -p hirahira_site --"), "{report}");
    std::fs::remove_dir_all(root).unwrap();
}

/// The main site's linked files, and an Amiga site's captures and own icon, filled with stand-ins.
fn sites(name: &str) -> (PathBuf, PathBuf) {
    let root = site(name);
    let amiga = root.join("amiga");
    std::fs::create_dir_all(&amiga).unwrap();
    std::fs::write(amiga.join("favicon.svg"), b"<svg>amiga</svg>").unwrap();
    for path in hirahira_site::amiga::linked_files().into_iter().filter(|path| !path.starts_with("fonts/")) {
        let file = amiga.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, b"stand-in").unwrap();
    }
    (root, amiga)
}

fn run_with(arguments: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hirahira-site")).args(arguments).output().unwrap()
}

#[test]
fn the_tool_writes_and_checks_the_amiga_site_too() {
    let (root, amiga) = sites("amiga");
    let written = run_with(&[&root, &amiga]);
    assert!(written.status.success(), "{}", text(&written.stderr));
    let listed = text(&written.stdout);
    for page in ["index.html", "play.html", "404.html", "fonts/eb-garamond-latin.woff2"] {
        assert!(listed.contains(&format!("{}/{page}", amiga.display())), "{page}: {listed}");
    }
    assert!(!listed.contains("favicon.svg"), "the icons are not the generator's: {listed}");
    assert_eq!(
        std::fs::read(amiga.join("favicon.svg")).unwrap(),
        b"<svg>amiga</svg>",
        "the Amiga site's own icon"
    );
    let index = std::fs::read_to_string(amiga.join("index.html")).unwrap();
    assert!(index.contains("/img/amiga-spring.webp?v="), "fingerprinted addresses");
    assert!(index.contains("/fonts/eb-garamond-latin.woff2?v="), "the main site's font");

    let check = Path::new("--check");
    assert!(run_with(&[check, &root, &amiga]).status.success());
    std::fs::write(amiga.join("play.html"), "edited by hand").unwrap();
    let checked = run_with(&[check, &root, &amiga]);
    assert!(!checked.status.success());
    let report = text(&checked.stderr);
    assert!(report.contains(&format!("{}/play.html differs", amiga.display())), "{report}");
    assert!(report.contains(&format!("-- {} {}", root.display(), amiga.display())), "{report}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn with_the_disks_the_amiga_site_carries_their_checksums() {
    let (root, amiga) = sites("disks");
    let disks = root.join("disks");
    std::fs::create_dir_all(&disks).unwrap();
    std::fs::write(disks.join("hirahira.adf"), b"abc").unwrap();
    std::fs::write(disks.join("hirahira-extra.adf"), b"").unwrap();
    // As `sha256sum hirahira.adf hirahira-extra.adf` writes it.
    let sums = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  hirahira.adf\n\
                e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  hirahira-extra.adf\n";
    std::fs::write(disks.join("SHA256SUMS"), sums).unwrap();
    let written = run_with(&[Path::new("--disks"), &disks, &root, &amiga]);
    assert!(written.status.success(), "{}", text(&written.stderr));
    let index = std::fs::read_to_string(amiga.join("index.html")).unwrap();
    assert!(index.contains("<code class=\"sum\">ba7816bf"), "the checksum on the page");
    assert!(index.contains("<code class=\"sum\">e3b0c442"), "the second disk's");
    assert!(index.contains("<dd>3 bytes (880 KiB)</dd>"), "the size of the file");
    assert!(!amiga.join("disks/SHA256SUMS").exists(), "the sums stay the build's");

    let only_the_first = sums.lines().next().unwrap();
    std::fs::write(disks.join("SHA256SUMS"), format!("{only_the_first}\n")).unwrap();
    let unlisted = run_with(&[Path::new("--disks"), &disks, &root, &amiga]);
    assert!(
        !unlisted.status.success() && text(&unlisted.stderr).contains("no checksum of hirahira-extra.adf")
    );
    std::fs::remove_file(disks.join("SHA256SUMS")).unwrap();
    let unsummed = run_with(&[Path::new("--disks"), &disks, &root, &amiga]);
    assert!(!unsummed.status.success() && text(&unsummed.stderr).contains("SHA256SUMS"));
    std::fs::write(disks.join("SHA256SUMS"), sums).unwrap();

    std::fs::remove_file(disks.join("hirahira-extra.adf")).unwrap();
    let missing = run_with(&[Path::new("--disks"), &disks, &root, &amiga]);
    assert!(!missing.status.success() && text(&missing.stderr).contains("hirahira-extra.adf"));
    std::fs::rename(disks.join("hirahira.adf"), disks.join("hirahira-extra.adf")).unwrap();
    let missing = run_with(&[Path::new("--disks"), &disks, &root, &amiga]);
    assert!(!missing.status.success() && text(&missing.stderr).contains("hirahira.adf"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_missing_file_of_the_amiga_site_is_reported() {
    let (root, amiga) = sites("amiga-missing");
    std::fs::remove_file(amiga.join("img/amiga-winter.webp")).unwrap();
    let output = run_with(&[&root, &amiga]);
    assert!(!output.status.success() && text(&output.stderr).contains("amiga-winter.webp"));
    std::fs::remove_dir_all(root).unwrap();

    let (root, amiga) = sites("amiga-font");
    std::fs::remove_file(root.join("fonts/eb-garamond-latin.woff2")).unwrap();
    let output = run_with(&[&root, &amiga]);
    assert!(!output.status.success() && text(&output.stderr).contains("eb-garamond-latin.woff2"));
    std::fs::remove_dir_all(root).unwrap();

    // A page of the Amiga site is a folder.
    let (root, amiga) = sites("amiga-page");
    std::fs::create_dir_all(amiga.join("index.html")).unwrap();
    let output = run_with(&[&root, &amiga]);
    assert!(!output.status.success() && text(&output.stderr).contains("index.html"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn flags_in_the_wrong_place_print_the_usage() {
    for arguments in [
        &["--check"][..],
        &["--check", "--check", "a"][..],
        &["--check", "--disks", "d", "a", "b"][..],
        &["--disks", "d", "a"][..],
        &["--disks", "--d", "a", "b"][..],
        &["--disks", "d", "--a", "b"][..],
        &["--disks", "d", "a", "--b"][..],
        &["a", "--b"][..],
        &["--a", "b"][..],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_hirahira-site")).args(arguments).output().unwrap();
        assert!(!output.status.success(), "{arguments:?}");
        assert!(text(&output.stderr).contains("hirahira-site --disks <adf folder>"), "{arguments:?}");
    }
}

#[test]
fn the_committed_amiga_site_is_what_the_generator_writes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = hirahira_site::generate_amiga(&root.join("web/site"), &root.join("web/amiga"), None).unwrap();
    let differences = hirahira_site::check_files(&root.join("web/amiga"), &files);
    assert!(differences.is_empty(), "run  make site:\n{}", differences.join("\n"));
}
