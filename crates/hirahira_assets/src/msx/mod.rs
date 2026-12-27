//! The assets of the MSX2++ game and proof of concept on the V9968 (plan `docs/plans/msx-port.md`,
//! ADR 0038): `hirahira-assets msx <paintings folder> <blossom cells folder> <out>`.
//!
//! The screen is SCREEN 8 with the V9968's extended palette: 256 colours from 32 768, of which
//! the painting has [`PAINTING_COLOURS`] and the sprites the rest ([`epal`]). The blossoms and
//! the texts are drawn by the command engine, one `TIMP` copy each ([`sheet`]); the falling pair
//! and the petals are sprites of mode 3, 15 colours a dot ([`sprites`]). The tool writes in
//! `<out>`:
//!
//! - `data.bin`: the ROM's data banks, from bank 1 of the ASCII16 `MegaROM`, 16 KB each. For each
//!   of the four [`SEASONS`], four banks: the painting with the kakejiku and the ema, 256 × 212 bytes
//!   ([`scene`]), then the sheet, 256 × 44 bytes, with the blossoms, the frosted bud, the rare blossom ([`rare`]), the texts and
//!   the digits: together a page of the VRAM. Then the palettes of the seasons, each in
//!   [`FADE_STEPS`] steps from its colours to the paper's, the patterns of their sprites, the
//!   menu's texts ([`menu`]), the sounds ([`sounds`]) and the living colours ([`living`]), and Hana-fubuki ([`splash`]).
//!   Nothing is packed: a `MegaROM` has the room, and the Z80 only has to copy;
//! - `assets.rs`: for the game in Rust, where each thing is and the layout ([`constants`]);
//! - `assets.h`: for the C code of the proof, spring alone: where each thing is, the layout, the
//!   palettes, the sprites' patterns ([`header`]);
//! - `expected.png`: the screen the proof must show without its sprites, to compare with
//!   openMSX's screenshots;
//! - `score.txt`: the music's notes, to compare with a recording ([`sounds::score`]);
//! - `keys.txt`: the keys, to press them all in openMSX ([`keys`]);
//! - `quality.txt`: how far the paintings and the blossoms are from the full colour, in ΔE
//!   ([`measure`], [`quality`]).
//!
//! The paintings are `<backdrop>.jpeg`; the cells `blossoms-<season>.png`, full-colour sheets of the
//! Amiga (`assets/build/amiga/cells/`), whose first row has the six open blossoms of the season in
//! cells of [`AMIGA_CELL`] pixels.
//!
//! Everything is deterministic: the same input files give the same bytes.

pub mod air;
pub mod epal;
pub mod living;
pub mod measure;
pub mod menu;
pub mod mount;
pub mod rare;
pub mod scene;
pub mod sheet;
pub mod sounds;
pub mod splash;
pub mod sprites;

use std::fmt::Write as _;
use std::path::Path;

use hirahira_controls::{Action, Platform, ways};
use hirahira_garden::Season;

use self::epal::Rgb5;
use self::measure::{Difference, afar, difference};
use self::scene::{CELL, EMA, FIELD, HEIGHT, WIDTH};
use self::sheet::{Cell, Stamp};
use self::sprites::Sprites;
use super::amiga::Error;
use super::amiga::colour::{Lab, lab};

/// The side of the Amiga's full-colour cells.
pub const AMIGA_CELL: u32 = 40;
/// A bank of the ASCII16 `MegaROM`.
pub const BANK: usize = 16 * 1024;
/// The sheet's rows, at the bottom of page 1.
pub const SHEET_ROWS: usize = 44;
/// The sheet's first row in the VRAM, counting page 0's 256 rows.
pub const SHEET_Y: usize = 512 - SHEET_ROWS;
/// The texts' rows in the sheet and their height at most.
pub const TEXT_ROWS: [(usize, usize); 2] = [(16, 16), (32, 12)];
/// The title and its em.
pub const TITLE: (&str, u16) = ("HiraHira", 16);
/// The second text, the machine and the screen, and its em.
pub const MACHINE: (&str, u16) = ("V9968 SCREEN 8", 10);
/// The frosted bud in the Amiga's sheet, column and row; in ours it follows the blossoms.
pub const FROST: (u32, u32) = (6, 3);
/// The first of the six buds in the sheet, after the frosted one.
pub const BUDS: usize = sheet::BLOSSOMS + 1;
/// The rare blossom in the sheet, after the buds.
pub const RARE: usize = BUDS + sheet::BLOSSOMS;
/// The six blossoms bent by the wind, in the places of the sheet that the rest leaves free: their x and row.
pub const BENT: [(usize, usize); sheet::BLOSSOMS] =
    [(224, 0), (240, 0), (208, 16), (224, 16), (240, 16), (96, 16)];
/// The digits of the score: their em, their cell, and the x and row of the first in the sheet.
pub const DIGIT_EM: u16 = 16;
pub const DIGIT: (usize, usize) = (8, 12);
pub const DIGITS_AT: (usize, usize) = (128, 16);
/// What the game says before it starts, its em, and its x and row in the sheet.
pub const START: (&str, u16) = ("Press space", 11);
pub const START_AT: (usize, usize) = (128, 32);
/// The first data bank of the game's ROM, after the two of its code.
pub const GAME_BANK: usize = 2;
/// How strongly the painting's error is carried to the next pixels.
pub const DITHER: f32 = 0.5;
/// The entries of the palette below the sprites' sets: entry 0, the inks and the painting's
/// colours.
pub const PAINTING_COLOURS: usize = sprites::FIRST_SET * 16;
/// How many times each blossom pixel counts when the palette is chosen. The six blossoms have
/// about 750 pixels against the painting's 54 272: counted once, k-means gives them few colours
/// of their own, and they come out paler, a ΔE of about 3; counted 16 times, about 1.9, for
/// 0.1 more on the painting.
pub const BLOSSOM_WEIGHT: usize = 16;

/// The blossoms the proof lays in the field: column, row and place, as if a game were going on.
pub const FIELD_BLOSSOMS: [(u8, u8, u8); 10] = [
    (0, 11, 0),
    (1, 11, 1),
    (2, 11, 2),
    (3, 11, 3),
    (4, 11, 4),
    (5, 11, 5),
    (0, 10, 3),
    (1, 10, 5),
    (4, 10, 0),
    (5, 9, 2),
];
/// The next pair, in the ema: its x and the y of its upper blossom, and the places.
pub const NEXT: (usize, usize, [u8; 2]) = (EMA.x + 20, EMA.y + 50, [1, 4]);
/// The falling pair, sprites: its column in the field and its places.
pub const FALLING: (u8, [u8; 2]) = (2, [3, 0]);
/// The rows of the texts on the ema.
pub const TEXT_Y: [usize; 2] = [EMA.y + 8, EMA.y + 28];

/// The seasons of the game: the first arena's, from spring.
pub const SEASONS: usize = 4;
/// The steps of a season's palette from its own colours, the first, to the paper's, the last.
pub const FADE_STEPS: usize = 8;
/// The bytes of a step: the whole palette.
const FADE_BYTES: usize = 256 * 3;

/// Everything the proof needs, built from the painting and the cells.
#[derive(Debug)]
pub struct Assets {
    /// The screen in full colour before it is encoded: what the measures compare with.
    pub reference: Vec<[u8; 3]>,
    /// The six blossoms in full colour.
    pub cells: Vec<Cell>,
    /// The painting, one byte a pixel.
    pub painting: Vec<u8>,
    /// The sheet for page 1.
    pub sheet: Vec<u8>,
    /// The painting's [`PAINTING_COLOURS`] entries of the palette.
    pub palette: Vec<Rgb5>,
    /// The blossoms and the texts.
    pub stamps: Vec<Stamp>,
    pub texts: Vec<Stamp>,
    /// [`START`].
    pub start: Stamp,
    /// The sprites of mode 3.
    pub sprites: Sprites,
    /// The texts of the menu, and those of its lists.
    pub menu: menu::Menu,
    pub lists: menu::Menu,
    pub day: menu::Menu,
    /// The colours the palette is chosen for: the painting's, and the blossoms'
    /// [`BLOSSOM_WEIGHT`] times.
    pub colours: Vec<Lab>,
}

/// An 8-bit channel from 0–1.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped")]
pub fn eight(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The assets from the painting and the full-colour cells of its season.
#[must_use]
pub fn assets(painting: &image::RgbImage, cells: &image::RgbaImage, season: Season) -> Assets {
    let screen = scene::dress(&scene::reduce(painting), &season.set().dress);
    let field: Vec<[u8; 3]> = screen
        .iter()
        .enumerate()
        .filter(|(at, _)| FIELD.contains(at % WIDTH, at / WIDTH))
        .map(|(_, p)| *p)
        .collect();
    let mean = |channel: usize| {
        let total: usize = field.iter().map(|pixel| usize::from(pixel[channel])).sum();
        u8::try_from(total / field.len().max(1)).unwrap_or(u8::MAX)
    };
    let backing = [mean(0), mean(1), mean(2)];
    let blossoms = sheet::blossoms(cells, AMIGA_CELL);
    let rare = rare::cell();

    let mut colours: Vec<Lab> = screen.iter().map(|&pixel| lab(pixel)).collect();
    let covered: Vec<Lab> = blossoms
        .iter()
        .flatten()
        .chain(&rare)
        .filter(|dot| dot[3] >= sheet::COVERED)
        .map(|&dot| lab(sheet::over(dot, backing)))
        .collect();
    for _ in 0..BLOSSOM_WEIGHT {
        colours.extend(&covered);
    }
    let palette = epal::palette(&colours, PAINTING_COLOURS);
    let stamps: Vec<Stamp> = blossoms.iter().map(|cell| sheet::stamp(cell, backing, &palette)).collect();
    let texts: Vec<Stamp> = [TITLE, MACHINE].map(|(text, size)| sheet::text(text, size)).to_vec();
    let mut page = vec![0u8; WIDTH * SHEET_ROWS];
    for (place, stamp) in stamps.iter().enumerate() {
        put(&mut page, place * CELL, 0, stamp);
    }
    for (text, (row, _)) in texts.iter().zip(TEXT_ROWS) {
        put(&mut page, 0, row, text);
    }
    let frost = sheet::cell(cells, AMIGA_CELL, FROST);
    let frames: Vec<Vec<Cell>> = (0..6)
        .map(|place| sprites::FRAME_ROWS.map(|row| sheet::cell(cells, AMIGA_CELL, (place, row))).to_vec())
        .collect();
    let blooms: Vec<Cell> =
        (0..6).map(|place| sheet::reduced(cells, AMIGA_CELL, (place, 0), sprites::BLOOM)).collect();
    put(&mut page, sheet::BLOSSOMS * CELL, 0, &sheet::stamp(&frost, backing, &palette));
    for (place, frames) in frames.iter().enumerate() {
        put(&mut page, (BUDS + place) * CELL, 0, &sheet::stamp(&frames[0], backing, &palette));
        let bent = sheet::stamp(&frames[sprites::BENT], backing, &palette);
        put(&mut page, BENT[place].0, BENT[place].1, &bent);
    }
    put(&mut page, RARE * CELL, 0, &sheet::stamp(&rare, backing, &palette));
    put(&mut page, DIGITS_AT.0, DIGITS_AT.1, &sheet::digits(|stamp| stamp));
    let start = sheet::text(START.0, START.1);
    put(&mut page, START_AT.0, START_AT.1, &start);
    Assets {
        start,
        painting: epal::encode(&screen, WIDTH, &palette, DITHER),
        sheet: page,
        sprites: sprites::sprites(&blossoms, &frames, &blooms, [&frost, &rare], backing),
        menu: menu::menu(),
        lists: menu::lists(),
        day: menu::day(),
        reference: screen,
        cells: blossoms,
        palette,
        stamps,
        texts,
        colours,
    }
}

/// Copies `stamp` into the 256-wide `page` at `(x, y)`, clipped.
fn put(page: &mut [u8], x: usize, y: usize, stamp: &Stamp) {
    let rows = page.len() / WIDTH;
    for row in 0..stamp.height.min(rows.saturating_sub(y)) {
        for column in 0..stamp.width.min(WIDTH.saturating_sub(x)) {
            page[(y + row) * WIDTH + x + column] = stamp.bytes[row * stamp.width + column];
        }
    }
}

/// The x of each text, centred on the ema.
#[must_use]
pub fn text_x(texts: &[Stamp]) -> Vec<usize> {
    texts.iter().map(|text| EMA.x + EMA.width.saturating_sub(text.width) / 2).collect()
}

/// Where the proof draws the blossoms: x, y and place, in the field and then in the ema.
#[must_use]
pub fn placed() -> Vec<(usize, usize, u8)> {
    let field = FIELD_BLOSSOMS.iter().map(|&(column, row, place)| {
        (FIELD.x + usize::from(column) * CELL, FIELD.y + usize::from(row) * CELL, place)
    });
    let next = NEXT.2.iter().enumerate().map(|(at, &place)| (NEXT.0, NEXT.1 + at * CELL, place));
    field.chain(next).collect()
}

/// The screen the proof shows, without its sprites, in 8-bit colours.
#[must_use]
pub fn expected(assets: &Assets) -> Vec<[u8; 3]> {
    let mut bytes = assets.painting.clone();
    for (x, y, place) in placed() {
        sheet::draw(&mut bytes, x, y, &assets.stamps[usize::from(place)]);
    }
    for ((text, x), y) in assets.texts.iter().zip(text_x(&assets.texts)).zip(TEXT_Y) {
        sheet::draw(&mut bytes, x, y, text);
    }
    epal::decode_image(&bytes, &assets.palette)
}

/// How far the blossoms on `shown` are from the cells in full colour over the screen in full
/// colour, over the pixels they cover.
#[must_use]
pub fn blossoms_difference(assets: &Assets, shown: &[[u8; 3]]) -> Difference {
    let mut pixels = (Vec::new(), Vec::new());
    for (x, y, place) in placed() {
        for (at, &dot) in assets.cells[usize::from(place)].iter().enumerate() {
            if dot[3] >= sheet::COVERED {
                let on = (y + at / CELL) * WIDTH + x + at % CELL;
                pixels.0.push(shown[on]);
                pixels.1.push(sheet::over(dot, assets.reference[on]));
            }
        }
    }
    difference(&pixels.0, &pixels.1)
}

/// How far the painting is from the painting in full colour, in ΔE, up close and from afar, over
/// the whole screen and over the field alone, also with all 256 colours for the painting, as if
/// there were no sprites; and how far the blossoms are.
#[must_use]
pub fn quality(assets: &Assets) -> String {
    let field = |pixels: &[[u8; 3]]| -> Vec<[u8; 3]> {
        pixels
            .iter()
            .enumerate()
            .filter(|(at, _)| FIELD.contains(at % WIDTH, at / WIDTH))
            .map(|(_, &p)| p)
            .collect()
    };
    let reference = &assets.reference;
    let far_reference = afar(reference, WIDTH);
    let all = epal::palette(&assets.colours, 256);
    let screens = [
        (
            format!("{} colours + inks", PAINTING_COLOURS - epal::FIRST_COLOUR),
            epal::decode_image(&assets.painting, &assets.palette),
        ),
        (
            "251 colours + inks".to_owned(),
            epal::decode_image(&epal::encode(reference, WIDTH, &all, DITHER), &all),
        ),
    ];
    let mut text = String::from(
        "ΔE on SCREEN 8 from the full colour (Oklab × 100): mean / 95th percentile\n\n\
         painting                        whole, up close   whole, from afar  field, up close   field, from afar\n",
    );
    let cell =
        |difference: Difference| format!("{:>17}", format!("{:.2} / {:.2}", difference.mean, difference.p95));
    for (name, shown) in screens {
        let far = afar(&shown, WIDTH);
        let _ = write!(text, "{name:<32}");
        for difference in [
            difference(&shown, reference),
            difference(&far, &far_reference),
            difference(&field(&shown), &field(reference)),
            difference(&field(&far), &field(&far_reference)),
        ] {
            text.push_str(&cell(difference));
        }
        text.push('\n');
    }
    let blossoms = blossoms_difference(assets, &expected(assets));
    let _ = writeln!(text, "\n{:<32}{}", "blossoms, up close", cell(blossoms));
    text
}

/// The palette of a season in [`FADE_STEPS`] steps, 256 entries of three bytes each: from its own
/// colours to the paper's. Entry 0, no colour, stays black.
#[must_use]
pub fn fades(assets: &Assets) -> Vec<u8> {
    let colours: Vec<Rgb5> = assets.palette.iter().chain(&assets.sprites.palette).copied().collect();
    to_paper(&colours)
}

/// The 256 `colours` in [`FADE_STEPS`] steps to the paper's.
fn to_paper(colours: &[Rgb5]) -> Vec<u8> {
    let paper = epal::five(scene::PAPER);
    let last = FADE_STEPS - 1;
    let mix = |from: u8, to: u8, step: usize| {
        let sum = usize::from(from) * (last - step) + usize::from(to) * step;
        u8::try_from((sum + last / 2) / last).unwrap_or(0)
    };
    let mut bytes = Vec::new();
    for step in 0..FADE_STEPS {
        bytes.extend([0; 3]);
        for colour in colours.iter().skip(1) {
            bytes.extend((0..3).map(|channel| mix(colour[channel], paper[channel], step)));
        }
    }
    bytes
}

/// The data for the ROM: for each season its painting and its sheet, four banks; then the
/// palettes, the menu's texts, the sounds and the living colours; then, from a new bank, the sprites' patterns, a bank a
/// season, and twice as many for what crosses the air, what shows while the game loads, and the texts of the lists.
#[must_use]
pub fn banks(seasons: &[Assets]) -> Vec<u8> {
    let mut data = Vec::new();
    for assets in seasons {
        data.extend_from_slice(&assets.painting);
        data.extend_from_slice(&assets.sheet);
    }
    for assets in seasons {
        data.extend(fades(assets));
    }
    data.extend(seasons.iter().take(1).flat_map(|assets| &assets.menu.sheet));
    data.extend(sounds::sounds());
    for (assets, season) in seasons.iter().zip(sounds::SEASONS) {
        data.extend(living::tape(&assets.painting, &assets.stamps, &assets.palette, season));
    }
    data.resize(data.len().div_ceil(BANK) * BANK, 0xFF);
    for assets in seasons {
        data.extend_from_slice(&assets.sprites.sheet);
    }
    data.extend((0..seasons.len()).flat_map(air::flights));
    data.extend((0..seasons.len()).flat_map(air::entrance));
    let splash = splash::splash();
    data.extend(splash.picture);
    data.extend(to_paper(&splash.palette));
    data.extend(splash.path);
    data.extend(seasons.iter().take(1).flat_map(|assets| assets.lists.sheet.iter().chain(&assets.day.sheet)));
    data.resize(data.len().div_ceil(BANK) * BANK, 0xFF);
    data
}

/// The keys of the MSX, a line each, for the emulator's script that presses them all: the scope, the action,
/// the place in its group, the key's name, and its row and its bit in the matrix.
#[must_use]
pub fn keys() -> String {
    let mut text = String::new();
    for action in Action::ALL {
        let keys = ways(Platform::Msx, action).iter().flat_map(|way| way.iter().enumerate());
        let known = keys.filter_map(|(place, key)| key.msx().map(|at| (place, key.code(), at)));
        for (place, name, (row, bit)) in known {
            let _ = writeln!(text, "{:?} {action:?} {place} {name} {row} {bit}", action.scope());
        }
    }
    text
}

/// Where `offset` of the data is: the bank (from 1) and the address in page 2.
#[must_use]
pub const fn place(offset: usize) -> (usize, usize) {
    (1 + offset / BANK, 0x8000 + offset % BANK)
}

/// `assets.rs`, for the game in Rust: where the [`parts`] are, and the layout of screen and sheet.
#[must_use]
pub fn constants(seasons: &[Assets]) -> String {
    let mut text =
        String::from("// The assets of the MSX game: written by `hirahira-assets msx`, do not edit.\n\n");
    let assets = &seasons[0];
    let count = seasons.len();
    let (page, fades) = (4 * BANK, FADE_STEPS * FADE_BYTES);
    let first = count * (page + fades);
    let sounds = first + assets.menu.sheet.len();
    let living = sounds + sounds::sounds().len();
    let sprites = (living + count * living::TAPE).div_ceil(BANK) * BANK;
    let air = sprites + count * BANK;
    let splash = air + 2 * count * air::BYTES;
    let lists = splash + WIDTH * HEIGHT + fades + splash::PATH;
    for (name, offset, length) in [
        ("PAGES", 0, 256),
        ("FADES", count * page, FADE_BYTES),
        ("MENU", first, assets.menu.sheet.len()),
        ("SOUNDS", sounds, sounds::sounds().len()),
        ("LIVING", living, living::TAPE),
        ("SPRITES", sprites, assets.sprites.sheet.len()),
        ("AIR", air, air::BYTES),
        ("SPLASH", splash, WIDTH * HEIGHT),
        ("SPLASH_FADES", splash + WIDTH * HEIGHT, fades),
        ("SPLASH_PATH", splash + WIDTH * HEIGHT + fades, splash::PATH),
        ("LISTS", lists, assets.lists.sheet.len()),
        ("DAYS", lists + assets.lists.sheet.len(), assets.day.sheet.len()),
    ] {
        let (bank, address) = place(offset);
        let bank = bank - 1 + GAME_BANK;
        let _ = writeln!(
            text,
            "pub const {name}: Part = Part {{ bank: {bank}, address: {address}, length: {length} }};"
        );
    }
    let title = &assets.texts[0];
    for (name, value) in [
        ("SHEET_Y", SHEET_Y),
        ("BORDER", usize::from(epal::BORDER)),
        ("FIELD_X", FIELD.x),
        ("FIELD_Y", FIELD.y),
        ("EMA_X", EMA.x),
        ("EMA_Y", EMA.y),
        ("EMA_WIDTH", EMA.width),
        ("TITLE_WIDTH", title.width),
        ("TITLE_HEIGHT", title.height),
        ("TITLE_ROW", TEXT_ROWS[0].0),
        ("DIGIT_WIDTH", DIGIT.0),
        ("DIGIT_HEIGHT", DIGIT.1),
        ("DIGITS_X", DIGITS_AT.0),
        ("DIGITS_ROW", DIGITS_AT.1),
        ("START_X", START_AT.0),
        ("START_ROW", START_AT.1),
        ("START_WIDTH", assets.start.width),
        ("START_HEIGHT", assets.start.height),
        ("FIRST_SET", sprites::FIRST_SET),
        ("SEASON_SOUNDS", sounds::SEASON),
        ("TAPE", sounds::TAPE),
        ("BEATS", sounds::BEATS),
        ("SEASONS", count),
        ("FADE_STEPS", FADE_STEPS),
        ("BUDS", BUDS),
        ("RARE", RARE),
        ("RARE_TILE", sprites::RARE_TILE),
        ("POLLEN_TILE", sprites::POLLEN_TILE),
        ("FROST_TILE", sprites::FROST_TILE),
        ("BENT_FRAME", sprites::BENT),
        ("FROST_PETAL", sprites::FROST_PETAL),
        ("FLYING", air::FLYING),
        ("AIR_STEPS", air::STEPS),
        ("SQUARE_TILE", sprites::SQUARE_TILE),
        ("FIRST_BLOOM", sprites::FIRST_BLOOM),
        ("FIRST_PETAL", sprites::FIRST_PETAL),
        ("FIRST_FRAME", sprites::FIRST_FRAME),
        ("FRAMES", sprites::FRAMES),
        ("SPLASH_FRAMES", splash::FRAMES),
        ("SPLASH_FLIGHT", splash::FLIGHT),
        ("SPLASH_STAMP", splash::STAMP),
        ("SPLASH_X", splash::CENTRE.0),
        ("SPLASH_Y", splash::CENTRE.1),
    ] {
        let _ = writeln!(text, "pub const {name}: u16 = {value};");
    }
    let _ = writeln!(text, "pub const SPLASH_TEXTS: [Text; {}] = [", splash::TEXTS.len());
    for [x, y, width, height] in splash::TEXTS {
        let _ = writeln!(text, "    Text {{ x: {x}, y: {y}, width: {width}, height: {height} }},");
    }
    text.push_str("];\n");
    let _ = writeln!(text, "pub const BENT: [(u16, u16); {}] = {BENT:?};", BENT.len());
    text.push_str(&menu::constants(&[&assets.menu, &assets.lists, &assets.day]));
    text
}

/// `assets.h`.
#[must_use]
pub fn header(assets: &Assets) -> String {
    let mut text = String::from(
        "/* The assets of the MSX proof of concept: written by `hirahira-assets msx`, do not edit. */\n\n",
    );
    let (painting_bank, painting_at) = place(0);
    let (sheet_bank, sheet_at) = place(assets.painting.len());
    for (name, value) in [
        ("PAINTING_BANK", painting_bank),
        ("PAINTING_ADDRESS", painting_at),
        ("PAINTING_LENGTH", assets.painting.len()),
        ("SHEET_BANK", sheet_bank),
        ("SHEET_ADDRESS", sheet_at),
        ("SHEET_LENGTH", assets.sheet.len()),
        ("SHEET_Y", SHEET_Y),
        ("SCREEN_HEIGHT", HEIGHT),
        ("CELL", CELL),
        ("FIELD_X", FIELD.x),
        ("FIELD_Y", FIELD.y),
        ("FIELD_HEIGHT", FIELD.height),
        ("NEXT_X", NEXT.0),
        ("NEXT_Y", NEXT.1),
        ("FALLING_X", FIELD.x + usize::from(FALLING.0) * CELL),
        ("FIELD_BLOSSOMS", FIELD_BLOSSOMS.len()),
        ("TEXTS", assets.texts.len()),
        ("PETAL_TILE", sprites::PETAL_TILE),
        ("PETAL_FRAMES", sprites::PETAL_FRAMES),
        ("FIRST_SET", sprites::FIRST_SET),
        ("PETAL_SET", sprites::PETAL_SET),
        ("SPRITE_ENTRY", PAINTING_COLOURS),
    ] {
        let _ = writeln!(text, "#define {name} {value}u");
    }
    let array = |text: &mut String, name: &str, bytes: &[u8]| {
        let list: Vec<String> = bytes.iter().map(|byte| format!("0x{byte:02X}")).collect();
        let _ = writeln!(text, "\nstatic const unsigned char {name}[{}] = {{", bytes.len());
        for chunk in list.chunks(16) {
            let _ = writeln!(text, "    {},", chunk.join(", "));
        }
        text.push_str("};\n");
    };
    let field: Vec<u8> =
        FIELD_BLOSSOMS.iter().flat_map(|&(column, row, place)| [column, row, place]).collect();
    array(&mut text, "field_blossoms", &field);
    array(&mut text, "next_places", &NEXT.2);
    array(&mut text, "falling_places", &FALLING.1);
    array(&mut text, "sprite_sheet", &assets.sprites.proof);
    array(&mut text, "sprite_palette", &assets.sprites.proof_palette.concat());
    array(&mut text, "palette_bytes", &assets.palette.concat());
    let mut texts = Vec::new();
    for (((stamp, x), (row, height)), y) in
        assets.texts.iter().zip(text_x(&assets.texts)).zip(TEXT_ROWS).zip(TEXT_Y)
    {
        for value in [x, y, stamp.width, stamp.height.min(height), row] {
            texts.push(u8::try_from(value).unwrap_or(u8::MAX));
        }
    }
    array(&mut text, "texts", &texts);
    text
}

/// The tool's `msx` command: writes the files above in `out`.
///
/// # Errors
///
/// [`Error`] if an image cannot be read, the cells are not a sheet of the Amiga's, or a file cannot
/// be written.
///
/// # Panics
///
/// Never: the garden's seasons are in the catalogue.
pub fn build(paintings: &Path, cells: &Path, out: &Path) -> Result<(), Error> {
    let read = |path: &Path| image::open(path).map_err(|source| Error::Image(path.into(), source));
    let mut seasons = Vec::new();
    let mut report = String::new();
    for (index, name) in (0..SEASONS).zip(super::amiga::seasons()) {
        let season = Season::new(0, index).expect("the garden's seasons are in the catalogue");
        let picture = read(&paintings.join(format!("{}.jpeg", season.set().backdrop.file)))?.into_rgb8();
        let path = cells.join(format!("blossoms-{name}.png"));
        let sheet = read(&path)?.into_rgba8();
        if sheet.width() < AMIGA_CELL * 7 || sheet.height() < AMIGA_CELL * 16 {
            return Err(Error::Data(
                path,
                "not a sheet of 40-pixel blossom cells with the frosted bud and the frames that lean",
            ));
        }
        let assets = assets(&picture, &sheet, season);
        let _ = writeln!(report, "{name}\n\n{}", quality(&assets));
        seasons.push(assets);
    }
    std::fs::create_dir_all(out).map_err(|source| Error::Io(out.into(), source))?;
    let write = |file: &str, bytes: &[u8]| {
        let path = out.join(file);
        std::fs::write(&path, bytes).map_err(|source| Error::Io(path, source))
    };
    write("data.bin", &banks(&seasons))?;
    write("assets.h", header(&seasons[0]).as_bytes())?;
    write("assets.rs", constants(&seasons).as_bytes())?;
    write("keys.txt", keys().as_bytes())?;
    write("score.txt", sounds::score().as_bytes())?;
    write("quality.txt", report.as_bytes())?;
    let size = (u32::try_from(WIDTH).unwrap_or(0), u32::try_from(HEIGHT).unwrap_or(0));
    let image = image::RgbImage::from_raw(size.0, size.1, expected(&seasons[0]).concat()).unwrap_or_default();
    let path = out.join("expected.png");
    image.save(&path).map_err(|source| Error::Image(path, source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_starts_in_bank_1_in_page_2() {
        assert_eq!(place(0), (1, 0x8000));
        assert_eq!(place(BANK + 5), (2, 0x8005));
        assert_eq!(SHEET_Y + SHEET_ROWS, 512);
    }

    #[test]
    fn a_stamp_is_put_clipped_and_the_blossoms_are_placed_in_the_field_and_the_ema() {
        let stamp = Stamp { width: 2, height: 1, bytes: vec![1, 2] };
        let mut page = vec![0; WIDTH * 2];
        put(&mut page, WIDTH - 1, 1, &stamp);
        assert_eq!(page[2 * WIDTH - 1], 1, "the second column is outside");
        put(&mut page, 0, 5, &stamp);
        assert_eq!(page.iter().filter(|&&byte| byte != 0).count(), 1, "rows outside are left out");
        let places = placed();
        assert_eq!(places.len(), FIELD_BLOSSOMS.len() + 2);
        assert_eq!(places[0], (FIELD.x, FIELD.y + 11 * CELL, 0));
        assert_eq!(places[FIELD_BLOSSOMS.len()], (NEXT.0, NEXT.1, NEXT.2[0]));
    }
}
