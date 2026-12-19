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
