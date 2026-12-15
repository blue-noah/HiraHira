//! `hirahira-assets amiga`, su dipinti e modelli sintetici: rilegge gli ILBM e i piani scritti.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use hirahira_assets::amiga::ilbm::{PAL_LORES, Picture, decode};
use hirahira_assets::amiga::layout::{EMA, FIELD};
use hirahira_assets::amiga::palette::PAINTING_START;
use hirahira_assets::amiga::seasons;
use image::{GrayImage, Rgb, RgbImage, Rgba, RgbaImage};

fn workspace(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("hirahira-amiga-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("art/backgrounds")).unwrap();
    std::fs::create_dir_all(root.join("art/amiga")).unwrap();
    root
}

/// Due dipinti 16:9, verdi o azzurri a sinistra e chiari a destra (uno è dell'inverno del
/// giardino, l'altro non è nel catalogo), i modelli dei fiori con un quadrato per tessera e i
/// modelli del font con una sbarra per lettera.
fn art(root: &Path) {
    for (name, colour) in [("garden-winter", [40, 90, 60]), ("sea", [90, 140, 200])] {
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

fn picture(build: &Path, name: &str) -> Picture {
    decode(&std::fs::read(build.join(format!("{name}.iff"))).unwrap()).unwrap()
}

/// Il colore del pixel (`x`, `y`) di un dipinto.
fn colour(picture: &Picture, x: usize, y: usize) -> [u8; 3] {
    picture.colours[usize::from(picture.pixels[y * usize::from(picture.width) + x])]
}

/// Un punto del dipinto tra il kakejiku e l'ema, sotto l'ema: a destra del centro del 16:9.
const BETWEEN: (usize, usize) = (193, 150);

#[test]
fn the_amiga_command_writes_paintings_blossoms_digits_and_fonts_that_read_back() {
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
    assert_eq!(written.len(), 2 + 4 * 2 + 3 + 2 * 3, "{written:?}");

    for name in ["garden-winter", "sea"] {
        let picture = picture(&build, name);
        assert_eq!((picture.width, picture.height, picture.depth, picture.mode), (320, 256, 8, PAL_LORES));
        assert_eq!(picture.colours.len(), 256);
        let at =
            |x: i16, y: i16| picture.pixels[usize::try_from(y).unwrap() * 320 + usize::try_from(x).unwrap()];
        // Niente bande: il dipinto va dalla prima all'ultima riga, ai lati del kakejiku.
        assert!(
            at(10, 0) >= PAINTING_START && at(10, 255) >= PAINTING_START && at(310, 128) >= PAINTING_START
        );
        // Il campo è dipinto, velato; kakejiku ed ema sono nei colori fissi.
        assert!(at(FIELD.x + 30, FIELD.y + 100) >= PAINTING_START);
        assert!(at(FIELD.x - 4, FIELD.y + 100) < PAINTING_START, "la seta");
        assert!(at(EMA.x + EMA.width / 2, EMA.y + EMA.height - 6) < PAINTING_START, "l'ema");
        // A destra del centro il dipinto è chiaro.
        assert!(colour(&picture, BETWEEN.0, BETWEEN.1)[0] > 150);
    }
    // I colori della stagione vengono dal catalogo per il giardino, dal primo vestito per gli
    // altri; quelli dell'ema e della carta sono gli stessi.
    let (winter, sea) = (picture(&build, "garden-winter"), picture(&build, "sea"));
    assert_ne!(winter.colours[20..24], sea.colours[20..24]);
    assert_eq!(winter.colours[..16], sea.colours[..16]);

    for season in seasons() {
        let (width, height) = (120_u16, 140_u16);
        let name = format!("blossoms-{season}");
        let picture = picture(&build, &name);
        assert_eq!((picture.width, picture.height, picture.transparent), (width, height, Some(0)));
        assert_eq!(picture.colours.len(), 64, "solo i colori fissi");
        let row = usize::from(width);
        assert_ne!(picture.pixels[10 * row + 10], 0, "il centro della prima cella è pieno");
        assert_eq!(picture.pixels[0], 0, "l'angolo è trasparente");
        // Il quadrato del modello va da 5 a 14 nella cella: il contorno gli sta a destra e sotto.
        let edge = picture.pixels[10 * row + 15];
        assert!((28..33).contains(&edge), "il contorno è un tono della famiglia gialla: {edge}");
        assert_eq!(picture.pixels[10 * row + 4], 0, "non a sinistra");
        let planes = std::fs::read(build.join(format!("{name}.planes"))).unwrap();
        let stride = usize::from(width).div_ceil(16) * 2;
        assert_eq!(&planes[0..4], b"HHPL");
        assert_eq!(planes.len(), 24 + 9 * stride * usize::from(height));
        // La maschera, dopo gli 8 piani: il contorno si disegna, l'angolo no.
        let mask = &planes[24 + 8 * stride * usize::from(height)..];
        assert_eq!(mask[10 * stride + 1] & 0x10, 0x10, "il pixel 15 della riga 10");
        assert_eq!(mask[0] & 0x80, 0, "il pixel 0 della riga 0");
    }

    let digits = picture(&build, "digits");
    assert_eq!(digits.width % 10, 0, "dieci celle in fila");
    assert!(digits.pixels.iter().any(|&pixel| (1..5).contains(&pixel)), "le cifre sono d'inchiostro");
    let metrics = std::fs::read(build.join("digits.metrics")).unwrap();
    assert_eq!((&metrics[0..4], metrics.len()), (&b"HHFM"[..], 4 + 16 + 4 * 10));
    assert!(build.join("digits.planes").exists());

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
fn a_painting_of_its_own_and_a_shifted_crop_change_what_the_amiga_shows() {
    let root = workspace("own");
    art(&root);
    // Un dipinto già in 4:3 tutto rosso al posto del mare, e il giardino tagliato più a sinistra.
    RgbImage::from_pixel(40, 30, Rgb([200, 30, 30])).save(root.join("art/amiga/sea.png")).unwrap();
    std::fs::write(root.join("art/amiga/crop.txt"), "# spostamenti\n\ngarden-winter -1\n").unwrap();
    let output = run(&root, "build");
    assert!(output.status.success(), "{}", stderr(&output));
    let build = root.join("build");
    let sea = colour(&picture(&build, "sea"), BETWEEN.0, BETWEEN.1);
    assert!(sea[0] > 100 && sea[1] < 60, "rosso: {sea:?}");
    let garden = colour(&picture(&build, "garden-winter"), BETWEEN.0, BETWEEN.1);
    assert!(garden[0] < 100, "verde: {garden:?}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_broken_crop_list_or_painting_of_its_own_is_reported() {
    broken(
        "crop",
        |root| std::fs::write(root.join("art/amiga/crop.txt"), "garden-winter\n").unwrap(),
        &["crop.txt", "riga non valida"],
    );
    broken(
        "crop-folder",
        |root| std::fs::create_dir_all(root.join("art/amiga/crop.txt")).unwrap(),
        &["crop.txt"],
    );
    broken(
        "own-broken",
        |root| std::fs::write(root.join("art/amiga/sea.jpeg"), b"no").unwrap(),
        &["amiga/sea.jpeg"],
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
        "digits-iff",
        |root| std::fs::create_dir_all(root.join("build/digits.iff")).unwrap(),
        &["digits.iff"],
    );
    broken(
        "digits-out",
        |root| std::fs::create_dir_all(root.join("build/digits.metrics")).unwrap(),
        &["digits.metrics"],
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
