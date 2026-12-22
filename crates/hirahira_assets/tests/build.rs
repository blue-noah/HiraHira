//! The command-line tool, on synthetic backgrounds.

use std::path::{Path, PathBuf};
use std::process::Command;

use hirahira_assets::{BACKGROUND_HEIGHT, BACKGROUND_WIDTH, backgrounds};
use image::{Rgb, RgbImage};

fn workspace(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("hirahira-assets-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("art/backgrounds")).unwrap();
    root
}

fn art(root: &Path) {
    for name in backgrounds() {
        RgbImage::from_pixel(32, 18, Rgb([80, 160, 90]))
            .save(root.join(format!("art/backgrounds/{name}.jpeg")))
            .unwrap();
    }
}

fn run(arguments: &[&Path]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_hirahira-assets")).args(arguments).output().unwrap()
}

#[test]
fn the_tool_writes_only_the_backgrounds() {
    let root = workspace("ok");
    art(&root);
    let output = run(&[&root.join("art"), &root.join("build")]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));

    let written = std::fs::read_dir(root.join("build")).unwrap().count();
    assert_eq!(written, backgrounds().count(), "no atlas: the rest is vector");
    for name in backgrounds() {
        let background = image::open(root.join(format!("build/{name}.qoi"))).unwrap();
        assert_eq!((background.width(), background.height()), (BACKGROUND_WIDTH, BACKGROUND_HEIGHT));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_unwritable_output_is_reported() {
    let root = workspace("unwritable");
    art(&root);
    std::fs::write(root.join("build"), b"a file, not a folder").unwrap();
    let output = run(&[&root.join("art"), &root.join("build")]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("build"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_missing_background_is_reported() {
    let root = workspace("background");
    art(&root);
    std::fs::remove_file(root.join("art/backgrounds/garden-winter.jpeg")).unwrap();
    let output = run(&[&root.join("art"), &root.join("build")]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("garden-winter.jpeg"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn wrong_arguments_print_the_usage() {
    let output = run(&[]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("usage:"));
}

#[test]
fn a_background_that_cannot_be_written_is_reported() {
    let root = workspace("written");
    art(&root);
    std::fs::create_dir_all(root.join("build/garden-summer.qoi")).unwrap();
    let output = run(&[&root.join("art"), &root.join("build")]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("garden-summer.qoi"));
    std::fs::remove_dir_all(root).unwrap();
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
