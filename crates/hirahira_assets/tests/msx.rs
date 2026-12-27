//! The `msx` command of the tool, on a synthetic painting and synthetic blossom cells.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use hirahira_assets::msx::scene::{HEIGHT, WIDTH};
use hirahira_assets::msx::{BANK, PAINTING_COLOURS, SEASONS, SHEET_ROWS};
use image::{Rgb, RgbImage, Rgba, RgbaImage};

fn workspace(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("hirahira-assets-msx-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

/// For each season a 16:9 painting, green on the left and light on the right, and a sheet of 40-pixel cells with a
/// square blossom of its own colour in each of the six places of the first row, and a white frosted
/// bud in the seventh of the fourth.
fn art(root: &Path) {
    for season in ["spring", "summer", "autumn", "winter"] {
        season_art(root, season);
    }
}

fn season_art(root: &Path, season: &str) {
    RgbImage::from_fn(64, 36, |x, _| if x < 40 { Rgb([40, 90, 60]) } else { Rgb([230, 220, 200]) })
        .save(root.join(format!("garden-{season}.jpeg")))
        .unwrap();
    RgbaImage::from_fn(280, 720, |x, y| {
        let (place, cx) = (x / 40, x % 40);
        if y < 40 && (8..32).contains(&cx) && (8..32).contains(&y) {
            let shade = u8::try_from(place * 40).unwrap();
            Rgba([220, shade, 255 - shade, 255])
        } else if (248..272).contains(&x) && (128..152).contains(&y) {
            Rgba([255, 255, 255, 255])
        } else {
            Rgba([0, 0, 0, 0])
        }
    })
    .save(root.join(format!("blossoms-{season}.png")))
    .unwrap();
}

fn run(root: &Path, paintings: &str, cells: &str, out: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hirahira-assets"))
        .arg("msx")
        .args([root.join(paintings), root.join(cells), root.join(out)])
        .output()
        .unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn the_msx_command_writes_the_data_banks_the_header_the_expected_screen_and_the_measures() {
    let root = workspace("ok");
    art(&root);
    let output = run(&root, "", "", "build");
    assert!(output.status.success(), "{}", stderr(&output));

    let data = std::fs::read(root.join("build/data.bin")).unwrap();
    assert_eq!(data.len() % BANK, 0);
    assert_eq!(WIDTH * (HEIGHT + SHEET_ROWS), 4 * BANK, "the painting and the sheet fill four banks");
    assert_eq!(
        data.len(),
        (4 * SEASONS + 22) * BANK,
        "then the palettes, the menu, the sounds and the living colours, 80 KB, the sprites, a bank a season, the air, two, Hana-fubuki and the lists"
    );
    let fade = &data[4 * SEASONS * BANK..][..8 * 768];
    let last = &fade[7 * 768..];
    assert_eq!((&fade[..3], &last[..3]), (&[0, 0, 0][..], &[0, 0, 0][..]), "the border stays black");
    assert!(last[3..].chunks(3).all(|colour| colour == &last[3..6]), "all paper at the end");
    assert_ne!(fade[3..6], last[3..6]);
    let frost = data[WIDTH * (HEIGHT + 8) + 6 * 16 + 8];
    let digit = &data[WIDTH * (HEIGHT + 16)..][128..208];
    let rare = data[WIDTH * (HEIGHT + 8) + 13 * 16 + 8];
    assert!(
        rare != 0 && frost != 0 && digit.iter().all(|&byte| byte < 3),
        "the frosted bud, the digits in ink"
    );
    let painting = &data[..WIDTH * HEIGHT];
    assert!(
        painting.iter().all(|&byte| byte != 0 && usize::from(byte) < PAINTING_COLOURS),
        "below the sprites"
    );

    let header = std::fs::read_to_string(root.join("build/assets.h")).unwrap();
    for line in [
        "#define PAINTING_BANK 1u",
        "#define SHEET_BANK 4u",
        "#define SHEET_Y 468u",
        "#define SPRITE_ENTRY 144u",
        "sprite_sheet[2048]",
        "sprite_palette[336]",
        "palette_bytes[432]",
        "texts[10]",
    ] {
        assert!(header.contains(line), "{line} is not in assets.h");
    }

    let constants = std::fs::read_to_string(root.join("build/assets.rs")).unwrap();
    for line in [
        "PAGES: Part = Part { bank: 2, address: 32768, length: 256 };",
        "FADES: Part = Part { bank: 18, address: 32768, length: 768 };",
        "MENU: Part = Part { bank: 19, address: 40960, length: 9216 };",
        "PLAY: Text = Text { x: ",
        "SOUNDS: Part = Part { bank: 20, address: 33792, length: 8192 };",
        "LIVING: Part = Part { bank: 20, address: 41984, length: 6144 };",
        "SPRITES: Part = Part { bank: 23, address: 32768, length: 16384 };",
        "AIR: Part = Part { bank: 27, address: 32768, length: 16384 };",
        "SPLASH: Part = Part { bank: 35, address: 32768, length: 54272 };",
        "LISTS: Part = Part { bank: 38, address: 45312, length: 7936 };",
        "DAYS: Part = Part { bank: 39, address: 36864, length: 5376 };",
        "FIRST_FRAME: u16 = 30;",
        "FRAMES: u16 = 11;",
        "FIELD_X: u16 = 32;",
    ] {
        assert!(constants.contains(line), "{line} is not in assets.rs: {constants}");
    }

    let keys = std::fs::read_to_string(root.join("build/keys.txt")).unwrap();
    assert!(keys.contains("Game Pause 0 KeyP 4 5\n") && keys.contains("Game Move 1 KeyD 3 1\n"), "{keys}");

    let expected = image::open(root.join("build/expected.png")).unwrap();
    assert_eq!((expected.width(), expected.height()), (256, 212));
    let quality = std::fs::read_to_string(root.join("build/quality.txt")).unwrap();
    for line in ["139 colours + inks", "251 colours + inks", "blossoms, up close", "winter"] {
        assert!(quality.contains(line), "{quality}");
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn missing_or_wrong_inputs_and_unwritable_outputs_are_reported() {
    let root = workspace("broken");
    art(&root);
    let output = run(&root, "nothing", "", "build");
    assert!(!output.status.success());
    assert!(stderr(&output).contains("garden-spring.jpeg"));

    let output = run(&root, "", "no-cells", "build");
    assert!(stderr(&output).contains("blossoms-spring.png"));

    std::fs::create_dir_all(root.join("small")).unwrap();
    RgbaImage::new(40, 40).save(root.join("small/blossoms-spring.png")).unwrap();
    let output = run(&root, "", "small", "build");
    assert!(stderr(&output).contains("not a sheet of 40-pixel"), "{}", stderr(&output));

    std::fs::write(root.join("file"), b"not a folder").unwrap();
    let output = run(&root, "", "", "file");
    assert!(stderr(&output).contains("file"));

    for blocked in
        ["data.bin", "assets.h", "assets.rs", "keys.txt", "score.txt", "quality.txt", "expected.png"]
    {
        let out = format!("blocked-{blocked}");
        std::fs::create_dir_all(root.join(&out).join(blocked)).unwrap();
        let output = run(&root, "", "", &out);
        assert!(stderr(&output).contains(blocked), "{}", stderr(&output));
    }
    std::fs::remove_dir_all(root).unwrap();
}
