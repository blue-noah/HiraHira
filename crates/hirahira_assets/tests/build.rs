//! Lo strumento da riga di comando, su tavole e sfondi sintetici.

use std::path::{Path, PathBuf};
use std::process::Command;

use hirahira_assets::{BACKGROUND_HEIGHT, BACKGROUND_WIDTH, BACKGROUNDS, COLUMNS, ROWS, SHEETS, TILE};
use image::{Rgb, RgbImage};

fn workspace(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("hirahira-assets-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("art/sprites")).unwrap();
    std::fs::create_dir_all(root.join("art/backgrounds")).unwrap();
    root
}

fn art(root: &Path) {
    let mut sheet = RgbImage::from_pixel(100, 40, Rgb([10, 5, 240]));
    for y in 5..15 {
        for x in 5..15 {
            sheet.put_pixel(x, y, Rgb([244, 166, 192]));
        }
    }
    for name in SHEETS {
        sheet.save(root.join(format!("art/sprites/{name}.jpeg"))).unwrap();
    }
    for name in BACKGROUNDS {
        RgbImage::from_pixel(32, 18, Rgb([80, 160, 90]))
            .save(root.join(format!("art/backgrounds/{name}.jpeg")))
            .unwrap();
    }
}

fn run(arguments: &[&Path]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_hirahira-assets")).args(arguments).output().unwrap()
}

#[test]
fn the_tool_writes_the_atlas_and_the_backgrounds() {
    let root = workspace("ok");
    art(&root);
    let output = run(&[&root.join("art"), &root.join("build")]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));

    let atlas = image::open(root.join("build/atlas.qoi")).unwrap().into_rgba8();
    let rows = u32::try_from(SHEETS.len()).unwrap() * ROWS;
    assert_eq!(atlas.dimensions(), (COLUMNS * TILE, rows * TILE));
    assert_eq!(atlas.get_pixel(TILE / 2, TILE / 2).0[3], 255);
    assert_eq!(atlas.get_pixel(TILE + TILE / 2, TILE / 2).0[3], 0);
    for name in BACKGROUNDS {
        let background = image::open(root.join(format!("build/{name}.qoi"))).unwrap();
        assert_eq!((background.width(), background.height()), (BACKGROUND_WIDTH, BACKGROUND_HEIGHT));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_missing_sheet_is_reported() {
    let root = workspace("missing");
    let output = run(&[&root.join("art"), &root.join("build")]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("blossom-sakura.jpeg"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_unwritable_output_is_reported() {
    let root = workspace("unwritable");
    art(&root);
    std::fs::write(root.join("build"), b"un file, non una cartella").unwrap();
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
    assert!(String::from_utf8_lossy(&output.stderr).contains("uso:"));
}

#[test]
fn an_atlas_that_cannot_be_written_is_reported() {
    let root = workspace("atlas");
    art(&root);
    std::fs::create_dir_all(root.join("build/atlas.qoi")).unwrap();
    let output = run(&[&root.join("art"), &root.join("build")]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("atlas.qoi"));
    std::fs::remove_dir_all(root).unwrap();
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
