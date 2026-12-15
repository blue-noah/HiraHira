//! `hirahira-assets amiga`, su dipinti e modelli sintetici: rilegge gli ILBM e i piani scritti.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use hirahira_assets::amiga::ilbm::{PAL_LORES, decode};
use hirahira_assets::amiga::palette::{BAND, PAINTING_START};
use hirahira_assets::amiga::seasons;
use image::{GrayImage, Rgb, RgbImage, Rgba, RgbaImage};

fn workspace(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("hirahira-amiga-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("art/backgrounds")).unwrap();
    std::fs::create_dir_all(root.join("art/amiga")).unwrap();
    root
}

/// Due dipinti 16:9 a due colori, i modelli dei fiori con un quadrato per tessera e i modelli del
/// font con una sbarra per lettera.
fn art(root: &Path) {
    for (name, colour) in [("garden", [40, 90, 60]), ("sea", [90, 140, 200])] {
        RgbImage::from_fn(64, 36, |x, _| if x < 32 { Rgb(colour) } else { Rgb([230, 220, 200]) })
            .save(root.join(format!("art/backgrounds/{name}.jpeg")))
            .unwrap();
    }
    std::fs::write(root.join("art/backgrounds/notes.txt"), "non è un dipinto").unwrap();
    for season in seasons() {
        RgbaImage::from_fn(480, 560, |x, y| {
            let (u, v) = (x % 80, y % 80);
            if (20..60).contains(&u) && (20..60).contains(&v) {
                Rgba([u8::try_from(x % 256).unwrap(), 120, u8::try_from(y % 256).unwrap(), 255])
            } else {
                Rgba([0; 4])
            }
        })
        .save(root.join(format!("art/amiga/blossoms-{season}.png")))
        .unwrap();
    }
    for size in [12, 18] {
        GrayImage::from_fn(16 * 4, 6 * 6, |x, _| image::Luma([if x % 4 == 1 { 255 } else { 0 }]))
            .save(root.join(format!("art/amiga/font-{size}.png")))
            .unwrap();
        let mut text = String::from("origin 1 4\n");
        for code in 32..127 {
            writeln!(text, "{code} 3.25").unwrap();
        }
        std::fs::write(root.join(format!("art/amiga/font-{size}.txt")), text).unwrap();
    }
}

fn run(root: &Path, out: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hirahira-assets"))
        .arg("amiga")
        .arg(root.join("art"))
        .arg(root.join(out))
        .output()
        .unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn the_amiga_command_writes_paintings_blossoms_and_fonts_that_read_back() {
    let root = workspace("ok");
    art(&root);
    let output = run(&root, "build");
    assert!(output.status.success(), "{}", stderr(&output));
    let build = root.join("build");
    let mut written: Vec<String> = std::fs::read_dir(&build)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    written.sort();
    assert_eq!(written.len(), 2 + 4 * 2 + 2 * 3, "{written:?}");

    for name in ["garden", "sea"] {
        let picture = decode(&std::fs::read(build.join(format!("{name}.iff"))).unwrap()).unwrap();
        assert_eq!((picture.width, picture.height, picture.depth, picture.mode), (320, 256, 8, PAL_LORES));
        assert_eq!(picture.colours.len(), 256);
        assert!(picture.pixels[..320 * 32].iter().all(|&pixel| pixel == BAND), "la banda di sopra");
        assert!(picture.pixels[320 * 224..].iter().all(|&pixel| pixel == BAND), "la banda di sotto");
        assert!(picture.pixels[320 * 32..320 * 224].iter().all(|&pixel| pixel >= PAINTING_START));
    }

    for season in seasons() {
        let (width, height) = (96_u16, 112_u16);
        let name = format!("blossoms-{season}");
        let picture = decode(&std::fs::read(build.join(format!("{name}.iff"))).unwrap()).unwrap();
        assert_eq!((picture.width, picture.height, picture.transparent), (width, height, Some(0)));
        assert_eq!(picture.colours.len(), 64, "solo i colori fissi");
        let row = usize::from(width);
        assert_ne!(picture.pixels[8 * row + 8], 0, "il centro della prima cella è pieno");
        assert_eq!(picture.pixels[0], 0, "l'angolo è trasparente");
        // Il quadrato del modello va da 4 a 11 nella cella: il contorno gli sta attorno.
        let edge = picture.pixels[3 * row + 8];
        assert!((28..33).contains(&edge), "il contorno è un tono della famiglia gialla: {edge}");
        assert_eq!(picture.pixels[3 * row + 3], 0, "non in diagonale");
        let planes = std::fs::read(build.join(format!("{name}.planes"))).unwrap();
        let stride = usize::from(width).div_ceil(16) * 2;
        assert_eq!(&planes[0..4], b"HHPL");
        assert_eq!(planes.len(), 24 + 9 * stride * usize::from(height));
        // La maschera, dopo gli 8 piani: il contorno si disegna, l'angolo no.
        let mask = &planes[24 + 8 * stride * usize::from(height)..];
        assert_eq!(mask[3 * stride + 1] & 0x80, 0x80, "il pixel 8 della riga 3");
        assert_eq!(mask[0] & 0x80, 0, "il pixel 0 della riga 0");
    }

    for size in [12, 18] {
        let picture = decode(&std::fs::read(build.join(format!("font-{size}.iff"))).unwrap()).unwrap();
        assert_eq!((picture.width, picture.height), (64, 36));
        assert_eq!(picture.pixels[1], 2, "la sbarra è d'inchiostro pieno");
        let metrics = std::fs::read(build.join(format!("font-{size}.metrics"))).unwrap();
        assert_eq!(&metrics[0..4], b"HHFM");
        assert_eq!(metrics.len(), 4 + 16 + 4 * 95);
        assert!(build.join(format!("font-{size}.planes")).exists());
    }

    // Gli stessi file in ingresso danno gli stessi byte.
    let again = run(&root, "again");
    assert!(again.status.success());
    for name in &written {
        assert_eq!(
            std::fs::read(build.join(name)).unwrap(),
            std::fs::read(root.join("again").join(name)).unwrap(),
            "{name}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

/// Rompe un ingresso e controlla che l'errore nomini il file e il problema.
fn broken(name: &str, damage: impl FnOnce(&Path), expected: &[&str]) {
    let root = workspace(name);
    art(&root);
    damage(&root);
    let output = run(&root, "build");
    assert!(!output.status.success());
    let message = stderr(&output);
    for part in expected {
        assert!(message.contains(part), "{message}");
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_missing_or_misshapen_blossom_master_is_reported() {
    broken(
        "master",
        |root| std::fs::remove_file(root.join("art/amiga/blossoms-summer.png")).unwrap(),
        &["blossoms-summer.png"],
    );
    broken(
        "shape",
        |root| RgbaImage::new(48, 48).save(root.join("art/amiga/blossoms-autumn.png")).unwrap(),
        &["blossoms-autumn.png", "6 × 7"],
    );
}

#[test]
fn a_broken_painting_or_paintings_folder_is_reported() {
    broken(
        "painting",
        |root| std::fs::write(root.join("art/backgrounds/sea.jpeg"), b"no").unwrap(),
        &["sea.jpeg"],
    );
    broken("folder", |root| std::fs::remove_dir_all(root.join("art/backgrounds")).unwrap(), &["backgrounds"]);
}

#[test]
fn a_broken_font_master_or_metrics_is_reported() {
    broken(
        "font",
        |root| std::fs::remove_file(root.join("art/amiga/font-12.png")).unwrap(),
        &["font-12.png"],
    );
    broken(
        "grid",
        |root| GrayImage::new(10, 10).save(root.join("art/amiga/font-18.png")).unwrap(),
        &["font-18.png", "griglia"],
    );
    broken(
        "text",
        |root| std::fs::remove_file(root.join("art/amiga/font-12.txt")).unwrap(),
        &["font-12.txt"],
    );
    broken(
        "metrics",
        |root| std::fs::write(root.join("art/amiga/font-18.txt"), "origin 1 1\n").unwrap(),
        &["font-18.txt", "mancano dei caratteri"],
    );
}

#[test]
fn an_output_that_cannot_be_written_is_reported() {
    broken("unwritable", |root| std::fs::write(root.join("build"), b"un file").unwrap(), &["build"]);
    broken("file", |root| std::fs::create_dir_all(root.join("build/sea.iff")).unwrap(), &["sea.iff"]);
    broken(
        "planes",
        |root| std::fs::create_dir_all(root.join("build/blossoms-spring.planes")).unwrap(),
        &["blossoms-spring.planes"],
    );
    broken(
        "metrics-out",
        |root| std::fs::create_dir_all(root.join("build/font-12.metrics")).unwrap(),
        &["font-12.metrics"],
    );
    broken(
        "font-iff",
        |root| std::fs::create_dir_all(root.join("build/font-12.iff")).unwrap(),
        &["font-12.iff"],
    );
}

#[test]
fn three_arguments_without_the_amiga_command_print_the_usage() {
    let output =
        Command::new(env!("CARGO_BIN_EXE_hirahira-assets")).args(["amica", "art", "out"]).output().unwrap();
    assert!(!output.status.success());
    assert!(stderr(&output).contains("uso: hirahira-assets [amiga]"));
}
