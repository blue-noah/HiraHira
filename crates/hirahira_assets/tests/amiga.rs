//! `hirahira-assets amiga`, on synthetic paintings and masters: reads back the written `.hhp`
//! paintings, `.hhs` sheets, `.hhc` cells and planes, with the game's decoder.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use hirahira_assets::amiga::blossoms::Backing;
use hirahira_assets::amiga::copper::row;
use hirahira_assets::amiga::layout::{EMA, FIELD, LABEL};
use hirahira_assets::amiga::masters::Masters;
use hirahira_assets::amiga::{extras, plants, seasons};
use image::{ImageBuffer, Rgb, RgbImage, Rgba, RgbaImage};

#[path = "../../../amiga/hirahira-amiga/src/coded.rs"]
#[allow(dead_code, reason = "unpack_all is enough here")]
mod coded;
#[path = "../src/amiga/split/program.rs"]
mod program;
#[path = "../../../amiga/hirahira-amiga/src/unpack.rs"]
#[allow(dead_code, reason = "unpack is enough here: unpack_slices serves the game and is tested in pack.rs")]
mod unpack;

fn workspace(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("hirahira-amiga-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("art/backgrounds")).unwrap();
    std::fs::create_dir_all(root.join("art/amiga")).unwrap();
    root
}

/// The side of the fake masters' tiles: two tile pixels per cell row.
const TILE: u32 = 80;

/// A fake tile, in 16-bit RGBA PNG in premultiplied linear light: a full rectangle that in the
/// cell goes from column 5 to 34 and from row 10 to 29 (the pixels are 16/15 wide: 30 columns of
/// the cell are 64 pixels of the tile), with the red growing towards the right.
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

/// The fake flower masters in `<art>/amiga/masters`, with the header: the six frames of the sheet
/// and two sway frames.
fn masters(root: &Path) {
    let folder = root.join("art/amiga/masters");
    for (index, season) in seasons().iter().enumerate() {
        std::fs::create_dir_all(folder.join(season)).unwrap();
        for frame in 0..8 {
            for slot in 0..6 {
                let blue = u16::try_from(index * 10_000 + slot * 1_000 + frame * 300).unwrap();
                master_tile(&folder.join(season).join(format!("{frame}-{slot}.png")), blue);
            }
        }
    }
    master_tile(&folder.join("frost.png"), 40_000);
    for frame in 0..3 {
        master_tile(&folder.join(format!("rare-{frame}.png")), 20_000 + 5_000 * frame);
    }
    std::fs::write(
        folder.join("masters.txt"),
        format!(
            "format hirahira-amiga-masters 4\ntile {TILE}\nsupersampling 1\n\
             pixels png rgba16 linear premultiplied\nsway -3 3\n"
        ),
    )
    .unwrap();
}

/// Two 16:9 paintings, green or light blue in the first 40 pixels of 64 and light on the right (one
/// is the garden's winter, the other is not in the catalogue) and the flower masters with one
/// rectangle per tile. The fonts come from the EB Garamond the tool carries.
fn art(root: &Path) {
    concept(root);
    for (name, colour) in [("garden-winter", [40, 90, 60]), ("sea", [90, 140, 200])] {
        RgbImage::from_fn(64, 36, |x, _| if x < 40 { Rgb(colour) } else { Rgb([230, 220, 200]) })
            .save(root.join(format!("art/backgrounds/{name}.jpeg")))
            .unwrap();
    }
    std::fs::write(root.join("art/backgrounds/notes.txt"), "not a painting").unwrap();
    masters(root);
}

fn run(root: &Path, out: &str) -> Output {
    run_with(root, out, &[])
}

fn run_with(root: &Path, out: &str, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hirahira-assets"))
        .arg("amiga")
        .arg(root.join("art"))
        .arg(root.join(out))
        .args(extra)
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

/// A painting read back: the file and the decoded indices.
struct Painting {
    file: Vec<u8>,
    pixels: Vec<u8>,
}

impl Painting {
    fn read(build: &Path, name: &str) -> Self {
        let file = std::fs::read(build.join(format!("{name}.hhp"))).unwrap();
        assert_eq!(&file[..4], b"HHPN");
        let header: Vec<usize> = (0..8).map(|at| word(&file, 4 + 2 * at)).collect();
        assert_eq!(header, [2, 640, 512, 32, 4, 17, 32, 16]);
        assert_eq!(file.len(), 912 + long(&file, 20));
        let pixels = coded::unpack_all(&file[912..]).unwrap();
        assert_eq!(pixels.len(), 640 * 512);
        Self { file, pixels }
    }

    fn index(&self, x: i16, y: i16) -> u8 {
        self.pixels[usize::try_from(y).unwrap() * 640 + usize::try_from(x).unwrap()]
    }

    /// The colour of pixel (`x`, `y`), from the fixed colours or from the set of its row.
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

/// A sheet read back: cell, columns, rows and indices.
fn sheet(build: &Path, name: &str) -> ((usize, usize), (usize, usize), Vec<u8>) {
    let file = std::fs::read(build.join(format!("{name}.hhs"))).unwrap();
    assert_eq!((&file[..4], word(&file, 4), word(&file, 14)), (&b"HHSH"[..], 1, 0));
    let (cell, grid) = ((word(&file, 6), word(&file, 8)), (word(&file, 10), word(&file, 12)));
    assert_eq!(file.len(), 20 + long(&file, 16));
    let mut pixels = vec![0; cell.0 * grid.0 * cell.1 * grid.1];
    assert_eq!(unpack::unpack(&file[20..], &mut pixels), Some(pixels.len()));
    (cell, grid, pixels)
}

/// Checks that the `.hhc` of `name` holds the 40 cells the game draws of the sheet `pixels`, 320
/// wide: the places column by column, the frost and the rare blossom, each on its palette of 16, two pixels a byte.
fn cells_read_back(build: &Path, name: &str, pixels: &[u8]) {
    let file = std::fs::read(build.join(format!("{name}.hhc"))).unwrap();
    assert_eq!((&file[..4], word(&file, 4), word(&file, 14)), (&b"HHCL"[..], 1, 0));
    let (cell, cells, colours) = ((word(&file, 6), word(&file, 8)), word(&file, 10), word(&file, 12));
    assert_eq!((cell, cells, colours), ((40, 40), 40, 16));
    assert_eq!(file.len(), 20 + long(&file, 16));
    let mut bytes = vec![0; cells * (colours + 20 * 40)];
    assert_eq!(unpack::unpack(&file[20..], &mut bytes), Some(bytes.len()));
    let order = (0..6).flat_map(|column| (0..6).map(move |row| (column, row))).chain([
        (6, 3),
        (7, 0),
        (7, 2),
        (7, 3),
    ]);
    for ((column, row), packed) in order.zip(bytes.chunks(colours + 20 * 40)) {
        let (palette, nibbles) = packed.split_at(colours);
        for at in 0..40 * 40 {
            let byte = nibbles[at / 2];
            let slot = if at % 2 == 0 { byte >> 4 } else { byte & 15 };
            let expected = pixels[(row * 40 + at / 40) * 320 + column * 40 + at % 40];
            assert_eq!(palette[usize::from(slot)], expected, "cell ({column}, {row}), pixel {at}");
        }
    }
}

/// A point of the painting between the kakejiku and the ema, below the ema: light with the crop
/// in the centre, the left colour with the crop all the way to the left.
const BETWEEN: (i16, i16) = (440, 300);

/// The flowers for the sprites of each season: the header, one stream per frame, and row 20 of
/// the first frame of the first flower in the bank's colours; then the sway frames in the extras.
fn sprites_read_back(build: &Path) {
    let extras = std::fs::read(build.join("extras.hhx")).unwrap();
    assert_eq!(&extras[..8], b"HHEX\0\x01\0\x04", "one section per season: the sounds are on disk 1");
    // The sounds and the loader, files of their own on the first disk (ADR 0036).
    let sounds = std::fs::read(build.join("sounds.hha")).unwrap();
    let size = long(&sounds, 0);
    let mut bank = vec![0; size];
    assert_eq!(unpack::unpack(&sounds[4..], &mut bank), Some(size));
    assert_eq!(&bank[..6], b"HHAU\0\x03", "the version with the loader's theme");
    let loader = std::fs::read(build.join("loader.hhl")).unwrap();
    assert_eq!(&loader[..8], b"HHLD\0\x01\0\x0A", "common, five fronts and four seasons");
    let pond = std::fs::read(build.join("pond.hhw")).unwrap();
    assert_eq!(&pond[..8], b"HHPD\0\x01\0\x06", "colours, water, front, rings, koi and words");
    let pond_long = |at: usize| u32::from_be_bytes(pond[at..at + 4].try_into().unwrap()) as usize;
    assert_eq!(
        (0..6).map(|section| pond_long(16 + 12 * section)).collect::<Vec<_>>(),
        [138, 40_960, 163_840, 4032, 40_960, 16_384]
    );
    assert_eq!(pond_long(8 + 12 * 5) + pond_long(12 + 12 * 5), pond.len());
    for (index, season) in seasons().iter().enumerate() {
        let file = std::fs::read(build.join(format!("sprites-{season}.hhb"))).unwrap();
        let header: Vec<usize> = (4..14).step_by(2).map(|at| word(&file, at)).collect();
        assert_eq!((&file[..4], header.as_slice()), (&b"HHBK"[..], &[2, 40, 7, 6, 3][..]));
        let colours = 14 + 7 * 15 * 3;
        let mut planes = vec![0; 40 * 4 * 3 * 2 + 40 * 2];
        let first = word(&file, colours);
        assert_eq!(unpack::unpack(&file[colours + 2..colours + 2 + first], &mut planes), Some(planes.len()));
        let end = (0..7 * 6).fold(colours, |at, _| at + 2 + word(&file, at));
        assert_eq!(file.len(), end, "one stream per frame, and no sway frames");
        // The season's entry in the extras: the sway kind, made for this very `.hhb`.
        let entry = &extras[8 + 16 * index..8 + 16 * (index + 1)];
        assert_eq!((word(entry, 0), word(entry, 2)), (index, 1));
        assert_eq!(u32::try_from(long(entry, 4)).unwrap(), extras::fingerprint(&file), "{season}");
        let (offset, length) = (long(entry, 8), long(entry, 12));
        let sway = &extras[offset..offset + length];
        let header: Vec<usize> = (0..12).step_by(2).map(|at| word(sway, at)).collect();
        assert_eq!(header, [40, 7, 3, 2, 0xFFFD, 3], "two sway frames, -3° and 3°");
        let mut turned = vec![0; planes.len()];
        let at = (0..7 * 2).fold(12, |at, frame| {
            let stream = &sway[at + 2..at + 2 + word(sway, at)];
            assert_eq!(unpack::unpack(stream, &mut turned), Some(turned.len()));
            // The fake masters are not turned: the sway frames of the places have the rows of the
            // open flower; the frost does not sway, its rows are empty.
            let rows = &turned[40 * 4 * 3 * 2..];
            if frame < 6 * 2 {
                assert_eq!(rows, &planes[40 * 4 * 3 * 2..], "flower {}, sway frame {}", frame / 2, frame % 2);
            } else {
                assert!(rows.chunks(2).all(|ends| ends == [0xFF, 0]), "the frost's sway frame {}", frame % 2);
            }
            at + 2 + stream.len()
        });
        assert_eq!(sway.len(), at, "one stream per frame");
        if index == 3 {
            assert_eq!(extras.len(), offset + length, "the sections end the file");
        }
        // The master's rectangle goes from 5 to 34: row 20 of the first frame has pixels 5–36,
        // outline included, in a colour of the bank, never the transparent one, like the cells of `finished/`.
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
        // And after the planes the ends of the rows: row 20 goes from 5 to 36.
        assert_eq!(planes[40 * 4 * 3 * 2 + 2 * 20..][..2], [5, 36]);
    }
}

/// The concept's sheets of the title screen: an oval on blue in each cell, and a plain water.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "small pictures")]
fn concept(root: &Path) {
    let folder = root.join("art/concept");
    std::fs::create_dir_all(&folder).unwrap();
    for (name, columns) in [("lily-pads", 5), ("petals", 5), ("koi", 4), ("koi-swim", 4)] {
        RgbImage::from_fn(columns * 60, 80, |x, y| {
            let (dx, dy) = ((x % 60) as f32 - 30.0, (y % 40) as f32 - 20.0);
            if (dx / 26.0).hypot(dy / 14.0) < 1.0 {
                Rgb([200, 120 + (x % 60) as u8, 90])
            } else {
                Rgb([0, 0, 255])
            }
        })
        .save(folder.join(format!("pond-{name}.jpeg")))
        .unwrap();
    }
    RgbImage::from_fn(96, 54, |x, y| Rgb([10, 40 + x as u8 / 2, 60 + y as u8]))
        .save(folder.join("pond-water.jpeg"))
        .unwrap();
}

#[test]
fn a_missing_sheet_of_the_title_screen_is_reported() {
    broken(
        "pond",
        |root| std::fs::remove_file(root.join("art/concept/pond-koi.jpeg")).unwrap(),
        &["pond-koi.jpeg"],
    );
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
        .filter(|name| name != "cells" && name != "finished")
        .collect();
    written.sort();
    assert_eq!(written.len(), 2 + 4 + 4 + 4 + 4 + 2 + 1 + 1 + 1 + 1 + 1 + 1, "{written:?}");
    let service = std::fs::read(build.join("service.hhe")).unwrap();
    let mut words = vec![0; u32::from_be_bytes(service[..4].try_into().unwrap()) as usize];
    assert_eq!(unpack::unpack(&service[4..], &mut words), Some(words.len()));
    assert_eq!(&words[..6], b"HHSE\0\x01", "the words of the service ema");
    let cells: Vec<String> = ["cells", "finished"]
        .iter()
        .flat_map(|folder| seasons().into_iter().map(move |season| format!("{folder}/blossoms-{season}.png")))
        .collect();

    for name in ["garden-winter", "sea"] {
        let painting = Painting::read(&build, name);
        // No bands: the painting goes from the first to the last row, at the sides of the kakejiku.
        assert!(
            painting.index(10, 0) >= 32 && painting.index(10, 511) >= 32 && painting.index(630, 256) >= 32
        );
        assert!(painting.pixels.iter().all(|pixel| !(3..32).contains(pixel)), "only paper and ink below 32");
        // The field is painted, veiled; the ema's paper is colour 2.
        assert!(painting.index(FIELD.x + 60, FIELD.y + 200) >= 32);
        let paper = (LABEL.y + 4..LABEL.bottom() - 4)
            .flat_map(|y| (LABEL.x + 4..LABEL.right() - 4).map(move |x| (x, y)))
            .filter(|&(x, y)| painting.index(x, y) == 2)
            .count();
        assert!(paper > 1000, "{paper}");
        assert!(painting.index(EMA.x + EMA.width / 2, EMA.y + EMA.height - 6) >= 32, "the wood");
        // Right of the centre the painting is light.
        assert!(
            painting.colour(BETWEEN.0, BETWEEN.1)[0] > 150,
            "{:?}",
            painting.colour(BETWEEN.0, BETWEEN.1)
        );
    }
    // Ink, paper and ice are the same in all paintings.
    let (winter, sea) = (Painting::read(&build, "garden-winter"), Painting::read(&build, "sea"));
    assert_eq!(winter.file[24..33], sea.file[24..33]);
    assert_eq!(winter.file[24 + 63..96], sea.file[24 + 63..96]);

    for season in seasons() {
        let (cell, grid, pixels) = sheet(&build, &format!("blossoms-{season}"));
        assert_eq!((cell, grid), ((40, 40), (8, 6)));
        cells_read_back(&build, &format!("blossoms-{season}"), &pixels);
        let row = 320;
        assert!(pixels[20 * row + 20] < 24, "the centre of the first cell is full, on colours 0–23");
        assert_eq!(pixels[0], 0xFF, "the corner is transparent");
        // The master's rectangle goes from 5 to 34 in the cell: the outline lies to its right and below.
        assert!(pixels[20 * row + 35] < 24 && pixels[20 * row + 36] < 24, "two pixels of outline");
        assert_eq!(pixels[20 * row + 37], 0xFF);
        assert_eq!(pixels[20 * row + 4], 0xFF, "not on the left");
        assert!(pixels[31 * row + 20] < 24 && pixels[32 * row + 20] == 0xFF, "and below");
        // The full-colour cells: the flower full, the outline at half, the rest empty.
        let cells = |folder: &str| {
            image::open(build.join(format!("{folder}/blossoms-{season}.png"))).unwrap().into_rgba8()
        };
        let (plain, image) = (cells("cells"), cells("finished"));
        assert!(plain.pixels().zip(image.pixels()).all(|(one, other)| one.0[3] == other.0[3]), "one mask");
        assert_ne!(plain, image, "the finish changes the colours");
        assert_eq!(image.dimensions(), (320, 320), "the sheet's six frames and the two sway frames");
        assert_eq!(
            [image.get_pixel(20, 20).0[3], image.get_pixel(35, 20).0[3], image.get_pixel(0, 0).0[3]],
            [255, 128, 0]
        );
        let frost = pixels[(3 * 40 + 20) * row + 6 * 40 + 20];
        assert!((21..24).contains(&frost), "the frost is made of ice: {frost}");
        assert_eq!(pixels[20 * row + 6 * 40 + 20], 0xFF, "the frost column has only the bud");
    }

    sprites_read_back(&build);

    let (cell, grid, digits) = sheet(&build, "digits");
    assert_eq!(grid, (10, 1));
    assert_eq!(cell.1, 32);
    assert!(digits.contains(&0), "the digits are made of ink");
    assert!(digits.iter().all(|&pixel| pixel < 3 || pixel == 0xFF));
    let metrics = std::fs::read(build.join("digits.metrics")).unwrap();
    assert_eq!((&metrics[0..4], metrics.len()), (&b"HHFM"[..], 4 + 16 + 4 * 10));

    let card = std::fs::read(build.join("question.hhq")).unwrap();
    assert_eq!(
        card.len(),
        4 * 160 * 72 / 4,
        "the cards of the question and of the pause, four pixels to a byte"
    );

    // The same input files give the same bytes.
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

/// Breaks an input and checks that the error names the file and the problem.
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
fn an_argument_after_the_folders_prints_the_usage() {
    let root = workspace("extra");
    let output = run_with(&root, "build", &["--frost", "simple"]);
    assert!(!output.status.success() && stderr(&output).contains("usage: hirahira-assets amiga"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_plant_without_its_master_is_reported() {
    let root = workspace("plant");
    masters(&root);
    let folder = root.join("art/amiga/masters");
    let encode = || {
        let masters = Masters::open(&folder).unwrap();
        plants::encode(&masters, "summer", &Backing::plain([0; 3]), &[[0; 3], [255; 3]])
    };
    assert!(encode().is_ok());
    std::fs::remove_file(folder.join("summer/2-4.png")).unwrap();
    assert!(encode().unwrap_err().to_string().contains("summer/2-4.png"));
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
            let text = std::fs::read_to_string(&path).unwrap().replace("masters 4", "masters 9");
            std::fs::write(path, text).unwrap();
        },
        &["masters.txt", "version 4"],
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
        "sway",
        |root| std::fs::remove_file(root.join("art/amiga/masters/winter/7-5.png")).unwrap(),
        &["winter/7-5.png"],
    );
    broken(
        "rare",
        |root| std::fs::remove_file(root.join("art/amiga/masters/rare-1.png")).unwrap(),
        &["rare-1.png"],
    );
    broken(
        "depth",
        |root| RgbaImage::new(80, 80).save(root.join("art/amiga/masters/autumn/0-0.png")).unwrap(),
        &["autumn/0-0.png", "16-bit"],
    );
    broken(
        "side",
        |root| {
            ImageBuffer::<Rgba<u16>, Vec<u16>>::new(64, 80)
                .save(root.join("art/amiga/masters/frost.png"))
                .unwrap();
        },
        &["frost.png", "side"],
    );
}

#[test]
fn a_painting_of_its_own_and_a_shifted_crop_change_what_the_amiga_shows() {
    let root = workspace("own");
    art(&root);
    // A painting already in 4:3, all red, in place of the sea, and the garden cropped further left.
    RgbImage::from_pixel(40, 30, Rgb([200, 30, 30])).save(root.join("art/amiga/sea.png")).unwrap();
    std::fs::write(root.join("art/amiga/crop.txt"), "# shifts\n\ngarden-winter -1\n").unwrap();
    let output = run(&root, "build");
    assert!(output.status.success(), "{}", stderr(&output));
    let build = root.join("build");
    let sea = Painting::read(&build, "sea").colour(BETWEEN.0, BETWEEN.1);
    assert!(sea[0] > 100 && sea[1] < 60, "red: {sea:?}");
    let garden = Painting::read(&build, "garden-winter").colour(BETWEEN.0, BETWEEN.1);
    assert!(garden[0] < 100, "green: {garden:?}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_broken_crop_list_or_painting_of_its_own_is_reported() {
    broken(
        "crop",
        |root| std::fs::write(root.join("art/amiga/crop.txt"), "garden-winter\n").unwrap(),
        &["crop.txt", "invalid line"],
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
fn an_output_that_cannot_be_written_is_reported() {
    broken("unwritable", |root| std::fs::write(root.join("build"), b"a file").unwrap(), &["build"]);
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
        "finished",
        |root| std::fs::create_dir_all(root.join("build/finished/blossoms-summer.png")).unwrap(),
        &["finished/blossoms-summer.png"],
    );
    broken(
        "cells-folder",
        |root| {
            std::fs::create_dir_all(root.join("build")).unwrap();
            std::fs::write(root.join("build/cells"), b"a file").unwrap();
        },
        &["build"],
    );
}

#[test]
fn a_sound_or_a_picture_that_cannot_be_written_is_reported() {
    broken("extras", |root| std::fs::create_dir_all(root.join("build/extras.hhx")).unwrap(), &["extras.hhx"]);
    broken("sounds", |root| std::fs::create_dir_all(root.join("build/sounds.hha")).unwrap(), &["sounds.hha"]);
    broken("loader", |root| std::fs::create_dir_all(root.join("build/loader.hhl")).unwrap(), &["loader.hhl"]);
    broken("pond-out", |root| std::fs::create_dir_all(root.join("build/pond.hhw")).unwrap(), &["pond.hhw"]);
}

#[test]
fn a_word_or_a_digit_that_cannot_be_written_is_reported() {
    broken(
        "service",
        |root| std::fs::create_dir_all(root.join("build/service.hhe")).unwrap(),
        &["service.hhe"],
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
        "question",
        |root| std::fs::create_dir_all(root.join("build/question.hhq")).unwrap(),
        &["question.hhq"],
    );
}

#[test]
fn three_arguments_without_the_amiga_command_print_the_usage() {
    let output =
        Command::new(env!("CARGO_BIN_EXE_hirahira-assets")).args(["amica", "art", "out"]).output().unwrap();
    assert!(!output.status.success());
    assert!(stderr(&output).contains("usage: hirahira-assets amiga"));
}

#[test]
fn the_program_is_divided_in_two_and_its_files_put_together() {
    let root = std::env::temp_dir().join(format!("hirahira-amiga-parts-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = |name: &str| root.join(name).to_str().unwrap().to_owned();
    let run = |arguments: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_hirahira-assets"));
        command.arg(arguments[0]).args(
            arguments[1..]
                .iter()
                .map(|name| name.strip_prefix('=').map_or_else(|| path(name), str::to_owned)),
        );
        command.output().unwrap()
    };
    let fails = |arguments: &[&str], says: &str| {
        let output = run(arguments);
        !output.status.success() && stderr(&output).contains(says)
    };
    std::fs::write(path("stub"), [0x4E, 0x71, 0x4E, 0x75]).unwrap();
    std::fs::write(path("elf"), program::program()).unwrap();
    std::fs::write(path("game"), program::executable(6)).unwrap();

    let output = run(&["reach", "elf", "=text.gate", "script"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let said = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(said.starts_with("first part 180 bytes, second 5150 bytes\n     100 .text.show\n"), "{said}");
    assert!(std::fs::read_to_string(path("script")).unwrap().contains(".text2"));
    assert!(fails(&["reach", "none", "=text.gate", "script"], "none"));
    assert!(fails(&["reach", "elf", "=never.here", "script"], "elf"));
    assert!(fails(&["reach", "elf", "=text.gate", "no/script"], "no/script"));

    let output = run(&["split", "stub", "game", "first", "second"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(String::from_utf8_lossy(&output.stdout).contains("second"));
    assert_eq!(std::fs::read(path("second")).unwrap()[..4], [0, 0, 0, 6]);
    assert!(fails(&["split", "stub", "stub", "first", "second"], "stub"));
    assert!(fails(&["split", "none", "game", "first", "second"], "none"));
    assert!(fails(&["split", "stub", "none", "first", "second"], "none"));
    assert!(fails(&["split", "stub", "game", "no/first", "second"], "no/first"));
    assert!(fails(&["split", "stub", "game", "first", "no/second"], "no/second"));

    assert!(run(&["join", "gme", "stub", "second", "stub"]).status.success());
    assert!(std::fs::read(path("gme")).unwrap().starts_with(b"HHGM\0\0\0\x04"));
    for wrong in [["none", "stub", "stub"], ["stub", "none", "stub"], ["stub", "stub", "none"]] {
        assert!(fails(&["join", "gme", wrong[0], wrong[1], wrong[2]], "none"));
    }

    let loader = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/build/amiga/loader.hhl");
    assert!(run(&["changes", &format!("={loader}"), "dat"]).status.success());
    let (whole, changes) = (std::fs::read(loader).unwrap(), std::fs::read(path("dat")).unwrap());
    let offset = |section: usize| long(&whole, 8 + 12 * section);
    assert_eq!(changes, whole[offset(2)..offset(6)]);
    assert!(fails(&["changes", "stub", "dat"], "not a loader.hhl"));
    assert!(fails(&["changes", "none", "dat"], "none"));
    std::fs::remove_dir_all(&root).unwrap();
}
