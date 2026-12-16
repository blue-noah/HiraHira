//! `hirahira-assets amiga`, su dipinti e modelli sintetici: rilegge i dipinti `.hhp`, le tavole
//! `.hhs` e i piani scritti, con il decodificatore del gioco.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use hirahira_assets::amiga::copper::row;
use hirahira_assets::amiga::layout::{EMA, FIELD, LABEL};
use hirahira_assets::amiga::seasons;
use image::{GrayImage, ImageBuffer, Rgb, RgbImage, Rgba, RgbaImage};

#[path = "../../../amiga/hirahira-amiga/src/unpack.rs"]
#[allow(dead_code, reason = "qui basta unpack: unpack_rows serve al gioco e si prova in pack.rs")]
mod unpack;

fn workspace(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("hirahira-amiga-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("art/backgrounds")).unwrap();
    std::fs::create_dir_all(root.join("art/amiga")).unwrap();
    root
}

/// Il lato delle tessere dei modelli finti: due pixel della tessera per riga della cella.
const TILE: u32 = 80;

/// Una tessera finta, in PNG RGBA a 16 bit in luce lineare premoltiplicata: un rettangolo pieno
/// che nella cella va dalla colonna 5 alla 34 e dalla riga 10 alla 29 (i pixel sono larghi 16/15:
/// 30 colonne della cella sono 64 pixel della tessera), con il rosso che cresce verso destra.
fn master_tile(path: &Path, blue: u16) {
    let image = ImageBuffer::<Rgba<u16>, Vec<u16>>::from_fn(TILE, TILE, |x, y| {
        if (8..72).contains(&x) && (20..60).contains(&y) {
            Rgba([u16::try_from(x * 800).unwrap(), 12_000, blue, u16::MAX])
        } else {
            Rgba([0; 4])
        }
    });
    image.save(path).unwrap();
}

/// I modelli finti dei fiori in `<art>/amiga/masters`, con l'intestazione.
fn masters(root: &Path) {
    let folder = root.join("art/amiga/masters");
    for (index, season) in seasons().iter().enumerate() {
        std::fs::create_dir_all(folder.join(season)).unwrap();
        for frame in 0..6 {
            for slot in 0..6 {
                let blue = u16::try_from(index * 10_000 + slot * 1_000 + frame * 300).unwrap();
                master_tile(&folder.join(season).join(format!("{frame}-{slot}.png")), blue);
            }
        }
    }
    master_tile(&folder.join("frost.png"), 40_000);
    master_tile(&folder.join("frost-simple.png"), 50_000);
    std::fs::write(
        folder.join("masters.txt"),
        format!("format hirahira-amiga-masters 1\ntile {TILE}\nsupersampling 1\npixels png rgba16 linear premultiplied\n"),
    )
    .unwrap();
}

/// Due dipinti 16:9, verdi o azzurri nei primi 40 pixel su 64 e chiari a destra (uno è dell'inverno del
/// giardino, l'altro non è nel catalogo), i modelli dei fiori con un rettangolo per tessera e i
/// modelli del font con una sbarra per lettera.
fn art(root: &Path) {
    for (name, colour) in [("garden-winter", [40, 90, 60]), ("sea", [90, 140, 200])] {
        RgbImage::from_fn(64, 36, |x, _| if x < 40 { Rgb(colour) } else { Rgb([230, 220, 200]) })
            .save(root.join(format!("art/backgrounds/{name}.jpeg")))
            .unwrap();
    }
    std::fs::write(root.join("art/backgrounds/notes.txt"), "non è un dipinto").unwrap();
    masters(root);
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
    run_with(root, out, &[])
}

fn run_with(root: &Path, out: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hirahira-assets"))
        .arg("amiga")
        .arg(root.join("art"))
        .arg(root.join(out))
        .args(options)
        .output()
        .unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn word(file: &[u8], at: usize) -> usize {
    usize::from(u16::from_be_bytes([file[at], file[at + 1]]))
}

fn long(file: &[u8], at: usize) -> usize {
    usize::try_from(u32::from_be_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]])).unwrap()
}

/// Un dipinto riletto: il file e gli indici decodificati.
struct Painting {
    file: Vec<u8>,
    pixels: Vec<u8>,
}

impl Painting {
    fn read(build: &Path, name: &str) -> Self {
        let file = std::fs::read(build.join(format!("{name}.hhp"))).unwrap();
        assert_eq!(&file[..4], b"HHPN");
        let header: Vec<usize> = (0..8).map(|at| word(&file, 4 + 2 * at)).collect();
        assert_eq!(header, [1, 640, 512, 32, 4, 17, 32, 16]);
        assert_eq!(file.len(), 912 + long(&file, 20));
        let mut pixels = vec![0; 640 * 512];
        assert_eq!(unpack::unpack(&file[912..], &mut pixels), Some(pixels.len()));
        Self { file, pixels }
    }

    fn index(&self, x: i16, y: i16) -> u8 {
        self.pixels[usize::try_from(y).unwrap() * 640 + usize::try_from(x).unwrap()]
    }

    /// Il colore del pixel (`x`, `y`), dai colori fissi o dall'insieme della sua riga.
    fn colour(&self, x: i16, y: i16) -> [u8; 3] {
        let index = usize::from(self.index(x, y));
        let at = if index < 24 {
            24 + 3 * index
        } else {
            let set = row(usize::try_from(y).unwrap()).0[(index - 32) / 16];
            96 + 3 * (16 * set + index % 16)
        };
        [self.file[at], self.file[at + 1], self.file[at + 2]]
    }
}

/// Una tavola riletta: cella, colonne, righe e indici.
fn sheet(build: &Path, name: &str) -> ((usize, usize), (usize, usize), Vec<u8>) {
    let file = std::fs::read(build.join(format!("{name}.hhs"))).unwrap();
    assert_eq!((&file[..4], word(&file, 4), word(&file, 14)), (&b"HHSH"[..], 1, 0));
    let (cell, grid) = ((word(&file, 6), word(&file, 8)), (word(&file, 10), word(&file, 12)));
    assert_eq!(file.len(), 20 + long(&file, 16));
    let mut pixels = vec![0; cell.0 * grid.0 * cell.1 * grid.1];
    assert_eq!(unpack::unpack(&file[20..], &mut pixels), Some(pixels.len()));
    (cell, grid, pixels)
}

/// Un punto del dipinto tra il kakejiku e l'ema, sotto l'ema: chiaro con il taglio al centro, il
/// colore di sinistra con il taglio tutto a sinistra.
const BETWEEN: (i16, i16) = (440, 300);

/// I fiori per gli sprite di ogni stagione: l'intestazione, un flusso per fotogramma, e la riga
/// 20 del primo fotogramma del primo fiore nei colori del banco.
fn sprites_read_back(build: &Path) {
    for season in seasons() {
        let file = std::fs::read(build.join(format!("sprites-{season}.hhb"))).unwrap();
        let header: Vec<usize> = (4..14).step_by(2).map(|at| word(&file, at)).collect();
        assert_eq!((&file[..4], header.as_slice()), (&b"HHBK"[..], &[2, 40, 7, 6, 3][..]));
        let colours = 14 + 7 * 15 * 3;
        let mut planes = vec![0; 40 * 4 * 3 * 2 + 40 * 2];
        let first = word(&file, colours);
        assert_eq!(unpack::unpack(&file[colours + 2..colours + 2 + first], &mut planes), Some(planes.len()));
        let at = (0..7 * 6).fold(colours, |at, _| at + 2 + word(&file, at));
        assert_eq!(file.len(), at, "un flusso per fotogramma");
        // Il rettangolo del modello va da 5 a 34: la riga 20 del primo fotogramma ha i pixel 5–36,
        // contorno compreso, in un colore del banco, mai il trasparente, come le celle di `cells/`.
        let pixel = |x: usize| -> u8 {
            (0..4)
                .map(|plane| {
                    let at = ((20 * 4 + plane) * 3 + x / 16) * 2;
                    let word = u16::from_be_bytes([planes[at], planes[at + 1]]);
                    u8::from(word >> (15 - x % 16) & 1 == 1) << plane
                })
                .sum()
        };
        assert!((5..37).all(|x| pixel(x) != 0) && pixel(4) == 0 && pixel(37) == 0);
        // E dopo i piani gli estremi delle righe: la 20 va da 5 a 36.
        assert_eq!(planes[40 * 4 * 3 * 2 + 2 * 20..][..2], [5, 36]);
    }
}

#[test]
fn the_amiga_command_writes_paintings_blossoms_sprites_digits_and_fonts_that_read_back() {
    let root = workspace("ok");
    art(&root);
    let output = run(&root, "build");
    assert!(output.status.success(), "{}", stderr(&output));
    let build = root.join("build");
    let mut written: Vec<String> = std::fs::read_dir(&build)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name != "cells")
        .collect();
    written.sort();
    assert_eq!(written.len(), 2 + 4 + 4 + 2 + 2 * 2, "{written:?}");
    let cells: Vec<String> = seasons().iter().map(|season| format!("cells/blossoms-{season}.png")).collect();

    for name in ["garden-winter", "sea"] {
        let painting = Painting::read(&build, name);
        // Niente bande: il dipinto va dalla prima all'ultima riga, ai lati del kakejiku.
        assert!(
            painting.index(10, 0) >= 32 && painting.index(10, 511) >= 32 && painting.index(630, 256) >= 32
        );
        assert!(
            painting.pixels.iter().all(|pixel| !(3..32).contains(pixel)),
            "solo carta e inchiostro sotto 32"
        );
        // Il campo è dipinto, velato; la carta dell'ema è il colore 2.
        assert!(painting.index(FIELD.x + 60, FIELD.y + 200) >= 32);
        let paper = (LABEL.y + 4..LABEL.bottom() - 4)
            .flat_map(|y| (LABEL.x + 4..LABEL.right() - 4).map(move |x| (x, y)))
            .filter(|&(x, y)| painting.index(x, y) == 2)
            .count();
        assert!(paper > 1000, "{paper}");
        assert!(painting.index(EMA.x + EMA.width / 2, EMA.y + EMA.height - 6) >= 32, "il legno");
        // A destra del centro il dipinto è chiaro.
        assert!(
            painting.colour(BETWEEN.0, BETWEEN.1)[0] > 150,
            "{:?}",
            painting.colour(BETWEEN.0, BETWEEN.1)
        );
    }
    // Inchiostro, carta e ghiaccio sono uguali in tutti i dipinti.
    let (winter, sea) = (Painting::read(&build, "garden-winter"), Painting::read(&build, "sea"));
    assert_eq!(winter.file[24..33], sea.file[24..33]);
    assert_eq!(winter.file[24 + 63..96], sea.file[24 + 63..96]);

    for season in seasons() {
        let (cell, grid, pixels) = sheet(&build, &format!("blossoms-{season}"));
        assert_eq!((cell, grid), ((40, 40), (7, 6)));
        let row = 280;
        assert!(pixels[20 * row + 20] < 24, "il centro della prima cella è pieno, sui colori 0–23");
        assert_eq!(pixels[0], 0xFF, "l'angolo è trasparente");
        // Il rettangolo del modello va da 5 a 34 nella cella: il contorno gli sta a destra e sotto.
        assert!(pixels[20 * row + 35] < 24 && pixels[20 * row + 36] < 24, "due pixel di contorno");
        assert_eq!(pixels[20 * row + 37], 0xFF);
        assert_eq!(pixels[20 * row + 4], 0xFF, "non a sinistra");
        assert!(pixels[31 * row + 20] < 24 && pixels[32 * row + 20] == 0xFF, "e sotto");
        // Le celle a pieno colore: il fiore pieno, il contorno a metà, il resto vuoto.
        let image = image::open(build.join(format!("cells/blossoms-{season}.png"))).unwrap().into_rgba8();
        assert_eq!(image.dimensions(), (280, 240));
        assert_eq!(
            [image.get_pixel(20, 20).0[3], image.get_pixel(35, 20).0[3], image.get_pixel(0, 0).0[3]],
            [255, 128, 0]
        );
        let frost = pixels[(3 * 40 + 20) * row + 6 * 40 + 20];
        assert!((21..24).contains(&frost), "la brina è di ghiaccio: {frost}");
        assert_eq!(pixels[20 * row + 6 * 40 + 20], 0xFF, "la colonna della brina ha solo il bocciolo");
    }

    sprites_read_back(&build);

    let (cell, grid, digits) = sheet(&build, "digits");
    assert_eq!(grid, (10, 1));
    assert_eq!(cell.1, 32);
    assert!(digits.contains(&0), "le cifre sono d'inchiostro");
    assert!(digits.iter().all(|&pixel| pixel < 3 || pixel == 0xFF));
    let metrics = std::fs::read(build.join("digits.metrics")).unwrap();
    assert_eq!((&metrics[0..4], metrics.len()), (&b"HHFM"[..], 4 + 16 + 4 * 10));

    for size in [12, 18] {
        let planes = std::fs::read(build.join(format!("font-{size}.planes"))).unwrap();
        assert_eq!(&planes[0..4], b"HHPL");
        let plane = word(&planes, 10) * 36;
        assert_eq!(planes.len(), 24 + 9 * plane);
        assert_eq!(planes[24] & 0x40, 0, "la sbarra è d'inchiostro pieno, il colore 0");
        assert_eq!(planes[24 + 8 * plane] & 0x40, 0x40, "e si disegna");
        let metrics = std::fs::read(build.join(format!("font-{size}.metrics"))).unwrap();
        assert_eq!(&metrics[0..4], b"HHFM");
        assert_eq!(metrics.len(), 4 + 16 + 4 * 95);
    }

    // Gli stessi file in ingresso danno gli stessi byte.
    let again = run(&root, "again");
    assert!(again.status.success());
    for name in written.iter().chain(&cells) {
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
fn the_simple_frost_takes_the_place_of_the_retouched_one_only_when_chosen() {
    let root = workspace("simple");
    art(&root);
    let output = run_with(&root, "simple", &["--frost", "simple"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let output = run_with(&root, "retouched", &["--frost", "retouched"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let (_, _, simple) = sheet(&root.join("simple"), "blossoms-spring");
    let (_, _, retouched) = sheet(&root.join("retouched"), "blossoms-spring");
    let frost = |pixels: &[u8]| pixels[(3 * 40 + 20) * 280 + 6 * 40 + 20];
    assert!((21..24).contains(&frost(&simple)) && (21..24).contains(&frost(&retouched)));
    assert_eq!(simple[20 * 280 + 20], retouched[20 * 280 + 20], "i fiori non cambiano");
    let wrong = run_with(&root, "wrong", &["--frost", "fine"]);
    assert!(!wrong.status.success() && stderr(&wrong).contains("--frost vuole retouched o simple"));
    let unknown = run_with(&root, "wrong", &["--other"]);
    assert!(!unknown.status.success() && stderr(&unknown).contains("l'unica scelta è --frost"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_missing_or_misshapen_blossom_master_is_reported() {
    broken(
        "manifest",
        |root| std::fs::remove_file(root.join("art/amiga/masters/masters.txt")).unwrap(),
        &["masters.txt", "make masters"],
    );
    broken(
        "version",
        |root| {
            let path = root.join("art/amiga/masters/masters.txt");
            let text = std::fs::read_to_string(&path).unwrap().replace("masters 1", "masters 9");
            std::fs::write(path, text).unwrap();
        },
        &["masters.txt", "versione 1"],
    );
    broken(
        "unreadable-manifest",
        |root| {
            let path = root.join("art/amiga/masters/masters.txt");
            std::fs::remove_file(&path).unwrap();
            std::fs::create_dir_all(path).unwrap();
        },
        &["masters.txt"],
    );
    broken(
        "master",
        |root| std::fs::remove_file(root.join("art/amiga/masters/summer/2-4.png")).unwrap(),
        &["summer/2-4.png"],
    );
    broken(
        "depth",
        |root| RgbaImage::new(80, 80).save(root.join("art/amiga/masters/autumn/0-0.png")).unwrap(),
        &["autumn/0-0.png", "16 bit"],
    );
    broken(
        "side",
        |root| {
            ImageBuffer::<Rgba<u16>, Vec<u16>>::new(64, 80)
                .save(root.join("art/amiga/masters/frost.png"))
                .unwrap();
        },
        &["frost.png", "lato"],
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
    let sea = Painting::read(&build, "sea").colour(BETWEEN.0, BETWEEN.1);
    assert!(sea[0] > 100 && sea[1] < 60, "rosso: {sea:?}");
    let garden = Painting::read(&build, "garden-winter").colour(BETWEEN.0, BETWEEN.1);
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
    broken("file", |root| std::fs::create_dir_all(root.join("build/sea.hhp")).unwrap(), &["sea.hhp"]);
    broken(
        "blossoms",
        |root| std::fs::create_dir_all(root.join("build/blossoms-spring.hhs")).unwrap(),
        &["blossoms-spring.hhs"],
    );
    broken(
        "cells",
        |root| std::fs::create_dir_all(root.join("build/cells/blossoms-summer.png")).unwrap(),
        &["cells/blossoms-summer.png"],
    );
    broken(
        "cells-folder",
        |root| {
            std::fs::create_dir_all(root.join("build")).unwrap();
            std::fs::write(root.join("build/cells"), b"un file").unwrap();
        },
        &["build"],
    );
    broken(
        "digits-sheet",
        |root| std::fs::create_dir_all(root.join("build/digits.hhs")).unwrap(),
        &["digits.hhs"],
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
        "font-planes",
        |root| std::fs::create_dir_all(root.join("build/font-12.planes")).unwrap(),
        &["font-12.planes"],
    );
}

#[test]
fn three_arguments_without_the_amiga_command_print_the_usage() {
    let output =
        Command::new(env!("CARGO_BIN_EXE_hirahira-assets")).args(["amica", "art", "out"]).output().unwrap();
    assert!(!output.status.success());
    assert!(stderr(&output).contains("uso: hirahira-assets [amiga]"));
}
