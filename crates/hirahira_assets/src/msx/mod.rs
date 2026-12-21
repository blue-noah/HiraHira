//! The assets of the MSX2++ proof of concept on the V9968 (plan `docs/plans/msx-port.md`, ADR
//! 0038): `hirahira-assets msx <painting> <blossom cells> <out>`.
//!
//! The same screen is made for two screens of the V9968, to compare them:
//!
//! - **SCREEN 11**: the painting in YJK, the rims of the blossoms and the letters in the
//!   16-colour palette (YAE, [`yjk`]); a blossom is drawn with a mask and a colour ([`sheet`]);
//! - **SCREEN 8 with the extended palette**: 256 colours from 32 768, of which the painting has
//!   [`PAINTING_COLOURS`] and the sprites the rest; a blossom is drawn with one `TIMP` copy
//!   ([`epal`]).
//!
//! Both have the falling pair and the petals as sprites of mode 3, 15 colours a dot
//! ([`sprites`]). The tool writes in `<out>`:
//!
//! - `data11.bin` and `data8.bin`: the ROM's data banks for SCREEN 11 and SCREEN 8, from bank 1
//!   of the ASCII16 `MegaROM`, 16 KB each: the painting with the kakejiku and the ema, 256 × 212
//!   bytes for page 0 of the VRAM ([`scene`]), then the sheet, 256 × 44 bytes for the last rows
//!   of page 1, with the blossoms and the texts for the command engine;
//! - `assets.h`: for the C code, where each thing is, the layout, the palettes, the sprites'
//!   patterns; what differs between the screens is under `#ifdef SCREEN8` ([`header`]);
//! - `expected11.png` and `expected8.png`: the screens the proof must show without its sprites,
//!   decoded as openMSX does, to compare with its screenshots;
//! - `quality.txt`: how far each screen is from the painting, in ΔE ([`measure`], [`quality`]).
//!
//! `<blossom cells>` is a full-colour sheet of the Amiga (`assets/build/amiga/cells/`), whose
//! first row has the six open blossoms of the season in cells of [`AMIGA_CELL`] pixels; the season
//! is in its name, as in the paintings (`blossoms-autumn.png` → autumn).
//!
//! Everything is deterministic: the same input files give the same bytes.

pub mod epal;
pub mod measure;
pub mod scene;
pub mod sheet;
pub mod sprites;
pub mod yjk;

use std::fmt::Write as _;
use std::path::Path;

use hirahira_garden::Season;

use self::measure::{afar, difference};
use self::scene::{CELL, EMA, FIELD, HEIGHT, WIDTH};
use self::sheet::{BLOSSOMS, Stamp};
use self::sprites::Sprites;
use self::yjk::{Mode, Rgb5, Table};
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
/// Where the masks are in the sheet of SCREEN 11: the blossoms' at this x in the first row of
/// cells, the texts' at this x in their rows.
pub const MASK_X: [usize; 2] = [BLOSSOMS * CELL, 128];
/// The texts' rows in the sheet and their height at most.
pub const TEXT_ROWS: [(usize, usize); 2] = [(16, 16), (32, 12)];
/// The title and its em.
pub const TITLE: (&str, u16) = ("HiraHira", 16);
/// The second text, the machine and the screen, on SCREEN 11 and on SCREEN 8, and its em.
pub const MACHINE: ([&str; 2], u16) = (["V9968 SCREEN 11", "V9968 SCREEN 8"], 10);
/// How strongly the painting's error is carried to the next pixels.
pub const DITHER: f32 = 0.5;
/// The entries of the SCREEN 8 palette below the sprites' sets: entry 0, the inks and the
/// painting's colours.
pub const PAINTING_COLOURS: usize = sprites::FIRST_SET * 16;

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
pub const NEXT: (usize, usize, [u8; 2]) = (EMA.x + 32, EMA.y + 44, [1, 4]);
/// The falling pair, sprites: its column in the field and its places.
pub const FALLING: (u8, [u8; 2]) = (2, [3, 0]);
/// The rows of the texts on the ema.
pub const TEXT_Y: [usize; 2] = [EMA.y + 8, EMA.y + 28];

/// One screen's bytes and what is drawn on it.
#[derive(Debug)]
pub struct Screen {
    /// The painting, one byte a pixel.
    pub painting: Vec<u8>,
    /// The sheet for page 1.
    pub sheet: Vec<u8>,
    /// The palette: 16 colours on SCREEN 11, [`PAINTING_COLOURS`] on SCREEN 8.
    pub palette: Vec<Rgb5>,
    /// The blossoms and the texts.
    pub stamps: Vec<Stamp>,
    pub texts: Vec<Stamp>,
}

/// Everything the proof needs, built from the painting and the cells.
#[derive(Debug)]
pub struct Assets {
    /// The screen in full colour before it is encoded: what the measures compare with.
    pub reference: Vec<[u8; 3]>,
    /// SCREEN 11 and SCREEN 8.
    pub yae: Screen,
    pub epal: Screen,
    /// The sprites of mode 3, the same on both.
    pub sprites: Sprites,
    /// The colours the SCREEN 8 palette is chosen for: the painting's and the blossoms'.
    pub colours: Vec<Lab>,
}

/// An 8-bit channel from 0–1.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped")]
pub fn eight(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The season of the Japanese garden whose name ends the file name `name`; the first if none
/// does.
///
/// # Panics
///
/// Never: the garden is the catalogue's first arena, and its seasons are those named.
#[must_use]
pub fn season_of(name: &str) -> Season {
    let names = super::amiga::seasons();
    let index = names.iter().position(|season| name.ends_with(&format!("-{season}"))).unwrap_or(0);
    Season::new(0, index).expect("the garden's seasons are in the catalogue")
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
    let titles = [TITLE.0, MACHINE.0[0]].into_iter().zip([TITLE.1, MACHINE.1]);
    let texts: Vec<Stamp> = titles.map(|(text, size)| sheet::text(text, size)).collect();

    let table = Table::new();
    let palette = sheet::palette(&sheet::rims(&blossoms, backing));
    let stamps: Vec<Stamp> =
        blossoms.iter().map(|cell| sheet::stamp(&table, cell, backing, &palette)).collect();
    let mut page = vec![0u8; WIDTH * SHEET_ROWS];
    for (place, stamp) in stamps.iter().enumerate() {
        put(&mut page, place * CELL, 0, stamp, &stamp.colour);
        put(&mut page, MASK_X[0] + place * CELL, 0, stamp, &stamp.mask);
    }
    for (text, (row, _)) in texts.iter().zip(TEXT_ROWS) {
        put(&mut page, 0, row, text, &text.colour);
        put(&mut page, MASK_X[1], row, text, &text.mask);
    }
    let yae = Screen {
        painting: yjk::encode(&table, Mode::Yae, &screen, WIDTH, DITHER),
        sheet: page,
        palette: palette.to_vec(),
        stamps,
        texts,
    };

    let mut colours: Vec<Lab> = screen.iter().map(|&pixel| lab(pixel)).collect();
    for cell in &blossoms {
        let covered = cell.iter().filter(|dot| dot[3] >= sheet::COVERED);
        colours.extend(covered.map(|&dot| lab(sheet::over(dot, backing))));
    }
    let palette = epal::palette(&colours, PAINTING_COLOURS);
    let stamps: Vec<Stamp> = blossoms.iter().map(|cell| epal::stamp(cell, backing, &palette)).collect();
    let texts: Vec<Stamp> = [sheet::text(TITLE.0, TITLE.1), sheet::text(MACHINE.0[1], MACHINE.1)]
        .iter()
        .map(epal::text)
        .collect();
    let mut page = vec![0u8; WIDTH * SHEET_ROWS];
    for (place, stamp) in stamps.iter().enumerate() {
        put(&mut page, place * CELL, 0, stamp, &stamp.colour);
    }
    for (text, (row, _)) in texts.iter().zip(TEXT_ROWS) {
        put(&mut page, 0, row, text, &text.colour);
    }
    let epal = Screen {
        painting: epal::encode(&screen, WIDTH, &palette, DITHER),
        sheet: page,
        palette,
        stamps,
        texts,
    };

    Assets { sprites: sprites::sprites(&blossoms, backing), reference: screen, yae, epal, colours }
}

/// Copies the bytes `bytes` of `stamp`'s size into the 256-wide `page` at `(x, y)`, clipped.
fn put(page: &mut [u8], x: usize, y: usize, stamp: &Stamp, bytes: &[u8]) {
    let rows = page.len() / WIDTH;
    for row in 0..stamp.height.min(rows.saturating_sub(y)) {
        for column in 0..stamp.width.min(WIDTH.saturating_sub(x)) {
            page[(y + row) * WIDTH + x + column] = bytes[row * stamp.width + column];
        }
    }
}

/// Draws `stamp` into the SCREEN 11 bytes `screen` at `(x, y)` as the command engine does: `AND`
/// the mask, then `OR` the colour.
pub fn draw(screen: &mut [u8], x: usize, y: usize, stamp: &Stamp) {
    for row in 0..stamp.height {
        for column in 0..stamp.width {
            let (at, from) = ((y + row) * WIDTH + x + column, row * stamp.width + column);
            screen[at] = (screen[at] & stamp.mask[from]) | stamp.colour[from];
        }
    }
}

/// The x of each text, centred on the ema.
#[must_use]
pub fn text_x(texts: &[Stamp]) -> Vec<usize> {
    texts.iter().map(|text| EMA.x + EMA.width.saturating_sub(text.width) / 2).collect()
}

/// The screen the proof shows, without its sprites, in 8-bit colours: SCREEN 11 if `yae`, else
/// SCREEN 8.
#[must_use]
pub fn expected(assets: &Assets, yae: bool) -> Vec<[u8; 3]> {
    let screen = if yae { &assets.yae } else { &assets.epal };
    let paint = if yae { draw } else { epal::draw };
    let mut bytes = screen.painting.clone();
    for &(column, row, place) in &FIELD_BLOSSOMS {
        let (x, y) = (FIELD.x + usize::from(column) * CELL, FIELD.y + usize::from(row) * CELL);
        paint(&mut bytes, x, y, &screen.stamps[usize::from(place)]);
    }
    for (at, place) in NEXT.2.iter().enumerate() {
        paint(&mut bytes, NEXT.0, NEXT.1 + at * CELL, &screen.stamps[usize::from(*place)]);
    }
    for ((text, x), y) in screen.texts.iter().zip(text_x(&screen.texts)).zip(TEXT_Y) {
        paint(&mut bytes, x, y, text);
    }
    if yae {
        yjk::decode_image(Mode::Yae, &bytes, &screen.palette)
    } else {
        epal::decode_image(&bytes, &screen.palette)
    }
}

/// How far each screen's painting is from the painting in full colour, in ΔE, up close and from
/// afar, over the whole screen and over the field alone; SCREEN 8 also with all 256 colours for
/// the painting, as if there were no sprites.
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
        ("SCREEN 11, YJK and YAE", yjk::decode_image(Mode::Yae, &assets.yae.painting, &assets.yae.palette)),
        ("SCREEN 8, 141 colours + inks", epal::decode_image(&assets.epal.painting, &assets.epal.palette)),
        (
            "SCREEN 8, 253 colours + inks",
            epal::decode_image(&epal::encode(reference, WIDTH, &all, DITHER), &all),
        ),
    ];
    let mut text = String::from(
        "ΔE of the painting from the painting in full colour (Oklab × 100): mean / 95th percentile\n\n\
         screen                          whole, up close   whole, from afar  field, up close   field, from afar\n",
    );
    for (name, shown) in screens {
        let far = afar(&shown, WIDTH);
        let cells = [
            difference(&shown, reference),
            difference(&far, &far_reference),
            difference(&field(&shown), &field(reference)),
            difference(&field(&far), &field(&far_reference)),
        ];
        let _ = write!(text, "{name:<32}");
        for cell in cells {
            let _ = write!(text, "{:>17}", format!("{:.2} / {:.2}", cell.mean, cell.p95));
        }
        text.push('\n');
    }
    text
}

/// The data banks of `screen`: the painting and then the sheet, padded to whole banks.
#[must_use]
pub fn banks(screen: &Screen) -> Vec<u8> {
    let mut data = screen.painting.clone();
    data.extend_from_slice(&screen.sheet);
    data.resize(data.len().div_ceil(BANK) * BANK, 0xFF);
    data
}

/// Where `offset` of the data is: the bank (from 1) and the address in page 2.
#[must_use]
pub const fn place(offset: usize) -> (usize, usize) {
    (1 + offset / BANK, 0x8000 + offset % BANK)
}

/// `assets.h`.
#[must_use]
pub fn header(assets: &Assets) -> String {
    let mut text = String::from(
        "/* The assets of the MSX proof of concept: written by `hirahira-assets msx`, do not edit. */\n\n",
    );
    let (painting_bank, painting_at) = place(0);
    let (sheet_bank, sheet_at) = place(assets.yae.painting.len());
    for (name, value) in [
        ("PAINTING_BANK", painting_bank),
        ("PAINTING_ADDRESS", painting_at),
        ("PAINTING_LENGTH", assets.yae.painting.len()),
        ("SHEET_BANK", sheet_bank),
        ("SHEET_ADDRESS", sheet_at),
        ("SHEET_LENGTH", assets.yae.sheet.len()),
        ("SHEET_Y", SHEET_Y),
        ("SCREEN_HEIGHT", HEIGHT),
        ("CELL", CELL),
        ("FIELD_X", FIELD.x),
        ("FIELD_Y", FIELD.y),
        ("FIELD_HEIGHT", FIELD.height),
        ("BLOSSOM_MASK_X", MASK_X[0]),
        ("TEXT_MASK_X", MASK_X[1]),
        ("NEXT_X", NEXT.0),
        ("NEXT_Y", NEXT.1),
        ("FALLING_X", FIELD.x + usize::from(FALLING.0) * CELL),
        ("FIELD_BLOSSOMS", FIELD_BLOSSOMS.len()),
        ("TEXTS", assets.yae.texts.len()),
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
    array(&mut text, "sprite_sheet", &assets.sprites.sheet);
    array(&mut text, "sprite_palette", &assets.sprites.palette.concat());
    for (condition, screen) in [("#ifdef SCREEN8", &assets.epal), ("#else", &assets.yae)] {
        let _ = writeln!(text, "\n{condition}");
        array(&mut text, "palette_bytes", &screen.palette.concat());
        let mut texts = Vec::new();
        for ((stamp, x), (row, height)) in screen.texts.iter().zip(text_x(&screen.texts)).zip(TEXT_ROWS) {
            let y = TEXT_Y[texts.len() / 5];
            for value in [x, y, stamp.width, stamp.height.min(height), row] {
                texts.push(u8::try_from(value).unwrap_or(u8::MAX));
            }
        }
        array(&mut text, "texts", &texts);
    }
    text.push_str("#endif\n");
    text
}

/// Reads the painting and the cells and writes the files in `out`.
///
/// # Errors
///
/// An image cannot be read, or a file cannot be written.
pub fn build(painting: &Path, cells: &Path, out: &Path) -> Result<(), Error> {
    let read = |path: &Path| image::open(path).map_err(|source| Error::Image(path.into(), source));
    let picture = read(painting)?.into_rgb8();
    let sheet = read(cells)?.into_rgba8();
    if sheet.width() < AMIGA_CELL * 6 || sheet.height() < AMIGA_CELL {
        return Err(Error::Data(cells.into(), "not a sheet of six 40-pixel blossom cells"));
    }
    let name = cells.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    let assets = assets(&picture, &sheet, season_of(&name));
    std::fs::create_dir_all(out).map_err(|source| Error::Io(out.into(), source))?;
    let write = |file: &str, bytes: &[u8]| {
        let path = out.join(file);
        std::fs::write(&path, bytes).map_err(|source| Error::Io(path, source))
    };
    write("data11.bin", &banks(&assets.yae))?;
    write("data8.bin", &banks(&assets.epal))?;
    write("assets.h", header(&assets).as_bytes())?;
    write("quality.txt", quality(&assets).as_bytes())?;
    for (file, yae) in [("expected11.png", true), ("expected8.png", false)] {
        let pixels: Vec<u8> = expected(&assets, yae).concat();
        let size = (u32::try_from(WIDTH).unwrap_or(0), u32::try_from(HEIGHT).unwrap_or(0));
        let image = image::RgbImage::from_raw(size.0, size.1, pixels).unwrap_or_default();
        let path = out.join(file);
        image.save(&path).map_err(|source| Error::Image(path, source))?;
    }
    Ok(())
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
    fn the_season_comes_from_the_name() {
        assert_eq!(season_of("blossoms-autumn").set().backdrop.file, "garden-autumn");
        assert_eq!(season_of("cells").set().backdrop.file, "garden-spring");
    }

    #[test]
    fn drawing_ands_the_mask_and_ors_the_colour_and_put_clips() {
        let stamp = Stamp { width: 2, height: 1, mask: vec![0x07, 0xFF], colour: vec![0x58, 0x00] };
        let mut screen = vec![0xF3; WIDTH * 2];
        draw(&mut screen, 4, 1, &stamp);
        assert_eq!(&screen[WIDTH + 4..WIDTH + 6], &[0x5B, 0xF3]);
        let mut page = vec![0; WIDTH * 2];
        put(&mut page, WIDTH - 1, 1, &stamp, &[1, 2]);
        assert_eq!(page[2 * WIDTH - 1], 1, "the second column is outside");
        put(&mut page, 0, 5, &stamp, &[1, 2]);
        assert_eq!(page.iter().filter(|&&byte| byte != 0).count(), 1, "rows outside are left out");
    }
}
