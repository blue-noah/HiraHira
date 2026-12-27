//! The command-line tool, from the outside.

use std::path::{Path, PathBuf};
use std::process::Command;

/// An empty folder of the test's own.
fn workspace(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("hirahira-assets-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn run(arguments: &[&Path]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_hirahira-assets")).args(arguments).output().unwrap()
}

#[test]
fn wrong_arguments_print_the_usage() {
    let output = run(&[]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("usage:"));
}

#[test]
fn the_site_gets_the_game_s_data_and_a_picture_for_every_blossom() {
    let root = workspace("site");
    let output = run(&[Path::new("site"), &root]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(std::fs::read_to_string(root.join("game.json")).unwrap(), hirahira_assets::site::game());
    assert_eq!(std::fs::read_dir(root.join("flowers")).unwrap().count(), 24);
    // A folder in the place of a file, and a file in the place of the folder.
    std::fs::remove_file(root.join("game.json")).unwrap();
    std::fs::create_dir(root.join("game.json")).unwrap();
    assert!(String::from_utf8_lossy(&run(&[Path::new("site"), &root]).stderr).contains("game.json"));
    std::fs::remove_dir_all(root.join("flowers")).unwrap();
    std::fs::write(root.join("flowers"), "").unwrap();
    assert!(String::from_utf8_lossy(&run(&[Path::new("site"), &root]).stderr).contains("flowers"));
    std::fs::remove_dir_all(root).unwrap();
}
