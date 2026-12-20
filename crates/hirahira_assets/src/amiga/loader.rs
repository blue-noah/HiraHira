//! The Amiga's loader, Hana-fubuki (ADR 0036): `loader.hhl`, the pictures and the tables that the
//! game draws its loading screen with.
//!
//! The screen is lores 320 × 256 in dual playfield: in front four planes with the text, the ensō
//! and the seal; behind three planes with the petals in flight, drawn by the blitter; the nearest
//! petals are 32-pixel sprites. Here are made, all deterministic:
//!
//! - **the front playfield** of each variant, the start and the four seasons' changes: the title
//!   ("HiraHira", or the season's kanji and name), ひらひら under it at the start, the vertical
//!   inscription on the right (花吹雪, 紫陽花, 紅葉, 吹雪) above the red seal with its character
//!   in the paper's colour. Colours 1–7 are the ink's tones ([`super::outline::TONES`]), 13 the
//!   seal and 14 its character ([`SEAL`], [`SEAL_MARK`]). The Latin text is EB Garamond, drawn
//!   by the fonts' rasteriser at the weight of its size ([`super::font::render_text`]), as the
//!   rest of the Amiga's text; the Japanese is Shippori Mincho, from the outlines of [`GLYPHS`];
//! - **the pieces of the status line**, "about", "seconds", "a moment" and the digits, in the same
//!   tones, which the game puts together once a second;
//! - **the ensō**: the [`SLOTS`] places where the petals settle, in the order of the brush, each
//!   with its tone and the stamp it is drawn with;
//! - **each season's shapes**: the petals in flight as 1-bit masks in [`BOB_WIDTHS`] sizes and
//!   [`BOB_FRAMES`] tumbling frames, the nearest as 2-plane sprite frames, 32 wide, in
//!   [`SPRITE_WIDTHS`] sizes and [`SPRITE_FRAMES`] frames, and the stamps of the ensō in three
//!   sizes and eight orientations: sakura petals in spring, hydrangea florets in summer, maple
//!   leaves in autumn, snowflakes in winter.
//!
//! **The file**, big-endian: `HHLD`, u16 version [`VERSION`], u16 the sections, then for each
//! section u32 its offset, u32 its packed bytes and u32 its bytes; each section is packed with the
//! LZ of the paintings ([`super::pack`]). Section 0 holds the slots, the pieces and the storm's
//! [`tables`]; sections 1–5 the front playfields of the start and of the four seasons, four planes
//! of 40 × 256 bytes from the lowest; sections 6–9 the [`palette`] and the shapes of the four
//! seasons.
//!
//! - The slots: u16 count, then for each u16 x, u16 y, u8 tone (0 the deepest), u8 stamp (size ×
//!   8 + orientation).
//! - The pieces: u16 count, then for each u16 advance in sixteenths of a pixel, u8 width, u8
//!   height, and the tones row by row, a byte each. The baseline is at [`STATUS_BASELINE`] rows.
//! - The shapes: the bob masks, class by class and frame by frame, each u8 width, u8 height and a
//!   u16 per row, from the leftmost pixel; the sprite frames, each u8 width, u8 height and per row
//!   u32 of the first plane and u32 of the second; the stamps the same as the bobs.

use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

use super::font::{self, Font, Style};
use super::outline::{self, Coverage, Face, Point, Polygon, TONES};
use super::pack::pack;

/// The outlines of the Japanese, from `scripts/loader-glyphs.py`.
pub const GLYPHS: &str = include_str!("../../../../assets/fonts/loader-glyphs.txt");
/// The format's version.
pub const VERSION: u16 = 1;
/// The screen.
pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 256;
/// The planes of the front playfield.
pub const PLANES: usize = 4;
/// The colour of the seal, and of its character.
pub const SEAL: u8 = 13;
pub const SEAL_MARK: u8 = 14;
/// The lengths of the petals in flight drawn by the blitter, smallest first.
pub const BOB_WIDTHS: [f32; 8] = [3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 14.0];
/// The tumbling frames of a bob: turned by 45° and squashed across.
pub const BOB_FRAMES: usize = 4;
/// The lengths of the nearest petals, the sprites.
pub const SPRITE_WIDTHS: [f32; 4] = [16.0, 20.0, 24.0, 30.0];
/// The frames of a sprite.
pub const SPRITE_FRAMES: usize = 8;
/// The sizes of the ensō's stamps.
pub const STAMP_WIDTHS: [f32; 3] = [6.0, 7.0, 8.0];
/// The orientations of a stamp.
pub const STAMP_TURNS: usize = 8;
/// The places of the ensō.
pub const SLOTS: usize = 262;
/// The centre of the ensō and of the storm.
pub const CENTRE: Point = (160.0, 120.0);
/// The baseline of the title.
pub const TITLE_BASELINE: f32 = 122.0;
/// The size of the title, and of the season's kanji, in pixels to the em.
pub const TITLE_SIZE: u16 = 28;
pub const KANJI_SIZE: f32 = 26.0;
/// The size of ひらひら and of the inscription.
pub const SMALL_SIZE: f32 = 13.0;
pub const INSCRIPTION_SIZE: f32 = 14.0;
/// The size of the status line, and its baseline inside a piece.
pub const STATUS_SIZE: u16 = 14;
pub const STATUS_BASELINE: usize = 13;
/// The rows of a piece of the status line.
pub const STATUS_ROWS: usize = 18;
/// The texts of the status line's pieces, in their order: the digits, then the words.
pub const PIECES: [&str; 13] =
    ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "about", "seconds", "a moment"];

/// What a season's loader says and shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Variant {
    /// The kanji before the title, if any.
    pub kanji: Option<&'static str>,
    /// The title, in EB Garamond.
    pub title: &'static str,
    /// The line under the title, if any.
    pub subtitle: Option<&'static str>,
    /// The vertical inscription, and the character of the seal.
    pub inscription: &'static str,
    pub seal: &'static str,
}

/// The start, then the four seasons.
pub const VARIANTS: [Variant; 5] = [
    Variant {
        kanji: None, title: "HiraHira", subtitle: Some("ひらひら"), inscription: "花吹雪", seal: "花"
    },
    Variant { kanji: Some("春"), title: "Spring", subtitle: None, inscription: "花吹雪", seal: "花" },
    Variant { kanji: Some("夏"), title: "Summer", subtitle: None, inscription: "紫陽花", seal: "花" },
    Variant { kanji: Some("秋"), title: "Autumn", subtitle: None, inscription: "紅葉", seal: "葉" },
    Variant { kanji: Some("冬"), title: "Winter", subtitle: None, inscription: "吹雪", seal: "雪" },
];

/// A face of the glyph file, or an empty one.
fn face<'a>(faces: &'a BTreeMap<String, Face>, name: &str) -> &'a Face {
    static EMPTY: std::sync::OnceLock<Face> = std::sync::OnceLock::new();
    faces.get(name).unwrap_or_else(|| EMPTY.get_or_init(Face::default))
}

/// Puts the tones of `polygons` into `image`, `width` wide, as colours 1 to 7 over what is there,
/// the higher tone winning; at most tone `most`.
fn ink(image: &mut [u8], width: usize, polygons: &[Polygon], most: u8) {
    let height = image.len() / width;
    let mut coverage = Coverage::new(width, height);
    coverage.fill(polygons);
    for (pixel, tone) in image.iter_mut().zip(coverage.soften().tones()) {
        let tone = tone.min(most);
        if tone > 0 && *pixel < TONES {
            *pixel = (*pixel).max(tone);
        }
    }
}

/// `text` in EB Garamond with an em of `size` pixels, at the weight of that size, through the
/// fonts' rasteriser ([`font::render_text`]) in the loader's [`TONES`]; and its advance, in pixels.
fn garamond(text: &str, size: u16) -> (font::Text, f32) {
    let font = Font::garamond(Style::new(size));
    let advance = text.chars().map(|character| font.advance(character)).sum();
    (font::render_text(text, size, font::weight(size), TONES), advance)
}

/// Puts `text` into `image`, `width` wide, with its pen at `pen` on the baseline: its tones as
/// colours `TONES − 1`, the full ink, down to 1, over what is there, the higher winning; at most
/// tone `most`. What falls outside the image is left out. How many pixels it drew.
fn write(image: &mut [u8], width: usize, text: &font::Text, pen: (usize, usize), most: u8) -> usize {
    let height = image.len() / width;
    let mut drawn = 0;
    for (index, tone) in text.pixels.iter().enumerate() {
        let Some(tone) = tone else { continue };
        let x = (pen.0 + index % text.width).checked_sub(text.origin);
        let y = (pen.1 + index / text.width).checked_sub(text.baseline);
        let (Some(x), Some(y)) = (x.filter(|&x| x < width), y.filter(|&y| y < height)) else { continue };
        let (pixel, tone) = (&mut image[y * width + x], (TONES - 1 - tone).min(most));
        if *pixel < TONES {
            *pixel = (*pixel).max(tone);
        }
        drawn += 1;
    }
    drawn
}

/// The front playfield of `variant`, a colour per pixel, 320 × 256.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "pixels"
)]
pub fn front(faces: &BTreeMap<String, Face>, variant: &Variant) -> Vec<u8> {
    let mut image = vec![0; WIDTH * HEIGHT];
    let (kanji, small, seal) = (face(faces, "kanji"), face(faces, "small"), face(faces, "seal"));
    let (title, width) = garamond(variant.title, TITLE_SIZE);
    let gap = 7.0;
    let kanji_width = variant.kanji.map_or(0.0, |text| outline::width(kanji, text, KANJI_SIZE) + gap);
    let left = (CENTRE.0 - f32::midpoint(width, kanji_width)).round();
    if let Some(text) = variant.kanji {
        let (polygons, _) = outline::line(kanji, text, KANJI_SIZE, (left, TITLE_BASELINE + 2.0));
        ink(&mut image, WIDTH, &polygons, TONES - 1);
    }
    let pen = ((left + kanji_width).round() as usize, TITLE_BASELINE as usize);
    write(&mut image, WIDTH, &title, pen, TONES - 1);
    if let Some(text) = variant.subtitle {
        let width = outline::width(small, text, SMALL_SIZE);
        let (polygons, _) =
            outline::line(small, text, SMALL_SIZE, ((CENTRE.0 - width / 2.0).round(), TITLE_BASELINE + 19.0));
        // In grey: the title stays the darkest.
        ink(&mut image, WIDTH, &polygons, 5);
    }
    // The inscription, top to bottom, each character centred on the column.
    let mut top = 22.0;
    for character in variant.inscription.chars() {
        let text = character.to_string();
        let advance = outline::width(small, &text, INSCRIPTION_SIZE);
        let (polygons, _) = outline::line(small, &text, INSCRIPTION_SIZE, (0.0, 0.0));
        let (_, glyph_top, _, glyph_bottom) = outline::bounds(&polygons);
        let (polygons, _) = outline::line(
            small,
            &text,
            INSCRIPTION_SIZE,
            ((296.0 - advance / 2.0).round(), (top - glyph_top).round()),
        );
        ink(&mut image, WIDTH, &polygons, TONES - 1);
        top += (glyph_bottom - glyph_top).ceil() + 4.0;
    }
    // The seal: a red square with its character in the paper's colour.
    let seal_top = (top + 3.0) as usize;
    let (seal_left, side) = (288, 16);
    for y in seal_top..seal_top + side {
        image[y * WIDTH + seal_left..y * WIDTH + seal_left + side].fill(SEAL);
    }
    let (polygons, _) = outline::line(seal, variant.seal, 12.0, (0.0, 0.0));
    let (l, t, r, b) = outline::bounds(&polygons);
    let offset = (
        (seal_left as f32 + (side as f32 - (r - l)) / 2.0 - l).round(),
        (seal_top as f32 + (side as f32 - (b - t)) / 2.0 - t).round(),
    );
    let (polygons, _) = outline::line(seal, variant.seal, 12.0, offset);
    let mut coverage = Coverage::new(WIDTH, HEIGHT);
    coverage.fill(&polygons);
    for (pixel, value) in image.iter_mut().zip(&coverage.values) {
        if *pixel == SEAL && *value >= 0.5 {
            *pixel = SEAL_MARK;
        }
    }
    image
}

/// The pieces of the status line, in the order of [`PIECES`]: advance in sixteenths of a pixel,
/// width and tones.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "pixels"
)]
pub fn pieces() -> Vec<(u16, usize, Vec<u8>)> {
    PIECES
        .iter()
        .map(|text| {
            let (line, advance) = garamond(text, STATUS_SIZE);
            let width = (advance + 3.0).ceil() as usize;
            let mut tones = vec![0; width * STATUS_ROWS];
            write(&mut tones, width, &line, (1, STATUS_BASELINE), TONES - 1);
            ((advance * 16.0).round() as u16, width, tones)
        })
        .collect()
}

/// A small generator of numbers, the same everywhere: xorshift.
#[derive(Clone, Debug)]
pub struct Random(u32);

impl Random {
    /// From seed `seed`.
    #[must_use]
    pub const fn new(seed: u32) -> Self {
        Self(seed | 1)
    }

    /// A number from 0 to 1.
    #[allow(clippy::cast_precision_loss, reason = "a share")]
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    /// A number with a normal distribution, mean 0, deviation `deviation`.
    pub fn normal(&mut self, deviation: f32) -> f32 {
        let (a, b) = (self.unit().max(1e-6), self.unit());
        (-2.0 * a.ln()).sqrt() * (TAU * b).cos() * deviation
    }
}

/// A place of the ensō: where, its tone (0 the deepest) and its stamp (size × 8 + orientation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub x: u16,
    pub y: u16,
    pub tone: u8,
    pub stamp: u8,
}

/// The places of the ensō, in the order of the brush: from the bottom left, clockwise for 326°,
/// thick at the start and thinner, dry towards the end (kasure); exactly [`SLOTS`].
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "pixels"
)]
pub fn slots() -> Vec<Slot> {
    let mut random = Random::new(7);
    let mut slots = Vec::new();
    let steps = 150;
    for step in 0..steps {
        let s = step as f32 / (steps - 1) as f32;
        let phi = 118_f32.to_radians() + 326_f32.to_radians() * s;
        let radius = 83.0 + 3.5 * (TAU * s + 0.4).sin() - 4.0 * s;
        let (x0, y0) = (CENTRE.0 + 1.05 * radius * phi.cos(), CENTRE.1 + radius * phi.sin());
        let width = if s < 0.05 { 7.0 + 110.0 * s } else { 12.5 - 8.5 * ((s - 0.05) / 0.95).powf(1.2) };
        let across = (width / 3.7).round().max(1.0) as usize;
        let tangent = phi + PI / 2.0;
        for lane in 0..across {
            let offset = ((lane as f32 + 0.5) / across as f32 - 0.5) * width + random.normal(0.6);
            let (dry, skip) = (random.unit(), random.unit());
            if (s > 0.72 && dry < (s - 0.72) * 2.2) || (step % 2 == 1 && s < 0.72 && skip < 0.45) {
                continue;
            }
            let along = random.unit() * 3.2 - 1.6;
            let x = x0 + phi.cos() * offset * 1.05 + tangent.cos() * along;
            let y = y0 + phi.sin() * offset + tangent.sin() * along;
            let tone = (s * 3.0 + random.unit() * 1.3 - 0.35).clamp(0.0, 3.0) as u8;
            let turn =
                (((tangent.rem_euclid(PI)) / PI * 8.0 + random.normal(0.7)).round() as i32).rem_euclid(8);
            // The small stamps where the stroke is light, the large ones where it is heavy.
            let size = u8::from(s < 0.35) + u8::from(s < 0.75);
            slots.push(Slot { x: x.round() as u16, y: y.round() as u16, tone, stamp: size * 8 + turn as u8 });
        }
    }
    // Exactly as many as the game expects: the brush's own count, trimmed or padded evenly.
    let count = slots.len();
    (0..SLOTS).map(|index| slots[index * count / SLOTS]).collect()
}

/// The kinds of shape, by season: sakura, hydrangea, maple, snow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Sakura,
    Hydrangea,
    Maple,
    Snow,
}

/// The shapes of the seasons, spring to winter.
pub const SHAPES: [Shape; 4] = [Shape::Sakura, Shape::Hydrangea, Shape::Maple, Shape::Snow];

/// The outline of `shape`, about two units long along x, centred.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "a few points")]
pub fn outline_of(shape: Shape) -> Polygon {
    let points = 64;
    (0..points)
        .map(|index| {
            let a = index as f32 / points as f32 * TAU;
            match shape {
                Shape::Sakura => {
                    // Obovate: narrow at the base, wide near the tip, notched at the tip.
                    let mut x = a.cos();
                    let y = a.sin() * (0.36 + 0.13 * (x + 1.0)) * (1.0 - 0.15 * (1.0 - a.sin().abs()));
                    if x > 0.8 && a.sin().abs() < 0.3 {
                        x -= (0.3 - a.sin().abs()) * 1.1;
                    }
                    (x, y)
                }
                Shape::Hydrangea => {
                    // Four round petals in a cross.
                    let r = 0.45 + 0.55 * (2.0 * a).cos().abs().powf(0.7);
                    (r * a.cos(), r * a.sin())
                }
                Shape::Maple => {
                    // Seven lobes, the lowest two small, the stem below.
                    let rel = (a + PI / 2.0).rem_euclid(TAU);
                    let lobe = (rel * 3.5).cos().abs().powf(2.2);
                    let mut r = 0.42 + 0.58 * lobe;
                    if !(0.55..=TAU - 0.55).contains(&rel) {
                        r *= 0.45;
                    }
                    (r * a.cos(), r * a.sin())
                }
                Shape::Snow => {
                    // Six arms.
                    let r = 0.28 + 0.72 * (3.0 * a).cos().abs().powi(6);
                    (r * a.cos(), r * a.sin())
                }
            }
        })
        .collect()
}

/// A 1-bit silhouette of `shape`, `length` pixels long, turned by `angle` and squashed across by
/// `squash`: rows of bits from the left, and the width.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "pixels")]
pub fn mask(shape: Shape, length: f32, angle: f32, squash: f32) -> (usize, Vec<Vec<bool>>) {
    let side = (length * 1.05).ceil() as usize + 2;
    let (cos, sin) = (angle.cos(), angle.sin());
    let scale = length / 2.0;
    #[allow(clippy::cast_precision_loss, reason = "a small side")]
    let middle = side as f32 / 2.0;
    let polygon: Polygon = outline_of(shape)
        .iter()
        .map(|(x, y)| {
            let y = y * squash;
            (middle + (x * cos - y * sin) * scale, middle + (x * sin + y * cos) * scale)
        })
        .collect();
    let mut coverage = Coverage::new(side, side);
    coverage.fill(&[polygon]);
    let rows: Vec<Vec<bool>> =
        (0..side).map(|y| (0..side).map(|x| coverage.at(x, y) > 0.41).collect()).collect();
    crop(&rows)
}

/// `rows` cropped to the pixels set, at least one: the width and the rows.
fn crop(rows: &[Vec<bool>]) -> (usize, Vec<Vec<bool>>) {
    let set: Vec<(usize, usize)> = rows
        .iter()
        .enumerate()
        .flat_map(|(y, row)| row.iter().enumerate().filter(|(_, bit)| **bit).map(move |(x, _)| (x, y)))
        .collect();
    let Some(&first) = set.first() else {
        return (1, vec![vec![true]]);
    };
    let (left, right) = set.iter().fold((first.0, first.0), |(l, r), (x, _)| (l.min(*x), r.max(*x)));
    let (top, bottom) = (first.1, set.last().map_or(first.1, |last| last.1));
    let rows = rows[top..=bottom].iter().map(|row| row[left..=right].to_vec()).collect();
    (right - left + 1, rows)
}

/// A sprite frame of `shape`, `length` pixels long, frame `frame` of [`SPRITE_FRAMES`]: two bits a
/// pixel, 1 the side in the light, 2 the side in shadow, 3 the dark rim at the bottom right.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "a few pixels")]
pub fn sprite(shape: Shape, length: f32, frame: usize) -> (usize, Vec<Vec<u8>>) {
    let angle = frame as f32 * PI / 8.0 + 0.3;
    let phase = frame as f32 / SPRITE_FRAMES as f32 * TAU;
    let (width, rows) = mask(shape, length, angle, 0.35 + 0.65 * phase.cos().abs());
    let height = rows.len();
    let at = |x: usize, y: usize| rows.get(y).and_then(|row| row.get(x)).copied().unwrap_or(false);
    let tones = (0..height)
        .map(|y| {
            (0..width)
                .map(|x| {
                    if !at(x, y) {
                        return 0;
                    }
                    let u = x as f32 / (width.max(2) - 1) as f32 * angle.cos()
                        + y as f32 / (height.max(2) - 1) as f32 * angle.sin();
                    if !at(x + 1, y + 1) {
                        3
                    } else if phase.cos() < 0.0 {
                        if u > 0.7 { 2 } else { 3 }
                    } else if u > 0.55 {
                        1
                    } else {
                        2
                    }
                })
                .collect()
        })
        .collect();
    (width, tones)
}

/// The shapes of season `shape` in the file's form ([`self`]).
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "small shapes")]
pub fn shapes(shape: Shape) -> Vec<u8> {
    let mut bytes = Vec::new();
    let masks = |bytes: &mut Vec<u8>, (width, rows): (usize, Vec<Vec<bool>>)| {
        bytes.extend([width as u8, rows.len() as u8]);
        for row in rows {
            let word =
                row.iter().enumerate().fold(0_u16, |word, (x, bit)| word | u16::from(*bit) << (15 - x));
            bytes.extend(word.to_be_bytes());
        }
    };
    for length in BOB_WIDTHS {
        for frame in 0..BOB_FRAMES {
            let squash = [1.0, 0.72, 0.45, 0.72][frame];
            masks(&mut bytes, mask(shape, length, frame as f32 * PI / 4.0 + 0.2, squash));
        }
    }
    for length in SPRITE_WIDTHS {
        for frame in 0..SPRITE_FRAMES {
            let (width, rows) = sprite(shape, length, frame);
            bytes.extend([width as u8, rows.len() as u8]);
            for row in rows {
                let plane = |bit: u8| {
                    row.iter()
                        .enumerate()
                        .fold(0_u32, |long, (x, tone)| long | u32::from(tone >> bit & 1) << (31 - x))
                };
                bytes.extend(plane(0).to_be_bytes());
                bytes.extend(plane(1).to_be_bytes());
            }
        }
    }
    for length in STAMP_WIDTHS {
        for turn in 0..STAMP_TURNS {
            masks(&mut bytes, mask(shape, length, turn as f32 * PI / 8.0, 0.85));
        }
    }
    bytes
}

/// The storm's depths: from [`Z_FAR`] to [`Z_NEAR`], in world units, as the mockup.
pub const Z_FAR: f32 = 12.0;
pub const Z_NEAR: f32 = 0.95;
/// A depth's units: 1/1024. The tables are by depth / 64.
pub const Z_UNIT: f32 = 1024.0;
/// The entries of the depth tables.
pub const DEPTHS: usize = 256;
/// The entries of the sine, a turn.
pub const SINES: usize = 1024;
/// A petal's size on the screen: `F / z + 2` pixels.
pub const F: f32 = 26.0;
/// The fog of each class of bob, 1 (far) to 7 (near), and its alpha towards the fog colour.
pub const FOG_OF_CLASS: [u8; 8] = [1, 1, 2, 3, 4, 5, 6, 7];
pub const FOG_ALPHA: [f32; 8] = [0.0, 0.26, 0.38, 0.51, 0.64, 0.77, 0.89, 1.0];
/// The bands of 8 lines, each with its own ink and fog colours.
pub const BANDS: usize = 32;

/// The depth `index` × 64 stands for, at the middle of its step, in world units.
#[allow(clippy::cast_precision_loss, reason = "a small index")]
fn depth(index: usize) -> f32 {
    ((index as f32 + 0.5) * 64.0 / Z_UNIT).max(0.5)
}

/// The class of a petal at depth `z`: 0 to 7 a bob of [`BOB_WIDTHS`], 8 to 11 a sprite of
/// [`SPRITE_WIDTHS`].
#[must_use]
#[allow(clippy::cast_possible_truncation, reason = "a few classes")]
pub fn class(z: f32) -> u8 {
    let size = F / z + 2.0;
    if size >= 15.0 {
        8 + SPRITE_WIDTHS.iter().filter(|width| **width <= size).count().saturating_sub(1).min(3) as u8
    } else {
        BOB_WIDTHS.iter().filter(|width| **width <= size).count().saturating_sub(1) as u8
    }
}

/// The tables of the storm, big-endian: the sine of a turn in [`SINES`] i16 of amplitude 16 384;
/// then by depth / 64, [`DEPTHS`] each: u16 the scale, `120 / z` in 1/256; u16 the step towards
/// the viewer per field, `(0.55 + 0.26 z) / 50` in depth units; u16 the turn per field, `(0.42 +
/// 0.9 / z) / 50` radians in 1/65 536 of a turn; u8 the class; and [`DEPTHS`] u16, the radii a
/// new petal takes, `0.75 + 3.1 √u` in 1/256, for `u` from 0 to 1.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "tables"
)]
pub fn tables() -> Vec<u8> {
    let mut bytes = Vec::new();
    for index in 0..SINES {
        let angle = index as f32 / SINES as f32 * TAU;
        bytes.extend(((angle.sin() * 16384.0).round() as i16).to_be_bytes());
    }
    for index in 0..DEPTHS {
        let z = depth(index);
        bytes.extend(((120.0 / z * 256.0).round().min(65_535.0) as u16).to_be_bytes());
    }
    for index in 0..DEPTHS {
        let z = depth(index);
        bytes.extend((((0.55 + 0.26 * z) / 50.0 * Z_UNIT).round() as u16).to_be_bytes());
    }
    for index in 0..DEPTHS {
        let z = depth(index);
        bytes.extend((((0.42 + 0.9 / z) / 50.0 / TAU * 65_536.0).round() as u16).to_be_bytes());
    }
    bytes.extend((0..DEPTHS).map(|index| class(depth(index))));
    for index in 0..DEPTHS {
        let u = index as f32 / (DEPTHS - 1) as f32;
        bytes.extend((((0.75 + 3.1 * u.sqrt()) * 256.0).round() as u16).to_be_bytes());
    }
    bytes
}

/// An RGB colour.
pub type Rgb = [u8; 3];

/// The colours of a season's loader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours {
    /// The paper's gradient, at the top, at line 140 and at the bottom.
    pub paper: [Rgb; 3],
    /// The ink of the text, and the fog the far petals melt into.
    pub ink: Rgb,
    pub fog: Rgb,
    /// The ensō's four tones, deepest first.
    pub enso: [Rgb; 4],
    /// The near petals, the sprites: two groups, each lit side, shaded side and rim.
    pub sprites: [[Rgb; 3]; 2],
}

/// The seal's red and its character.
pub const SEAL_RED: Rgb = [0xB3, 0x30, 0x2F];
pub const SEAL_PAPER: Rgb = [0xF1, 0xE3, 0xD2];

/// The colours of the seasons, spring to winter: spring and autumn as the mockup, summer's
/// hydrangea blue-violet on a cooler paper, winter's snow on a grey-blue one.
pub const COLOURS: [Colours; 4] = [
    Colours {
        paper: [[0xDC, 0xDC, 0xD8], [0xE9, 0xE4, 0xDC], [0xF1, 0xE6, 0xD6]],
        ink: [0x2A, 0x23, 0x26],
        fog: [0xDE, 0x8A, 0xA4],
        enso: [[0xA8, 0x40, 0x5F], [0xC4, 0x5F, 0x7E], [0xDC, 0x86, 0xA0], [0xEC, 0xB0, 0xC0]],
        sprites: [
            [[0xF7, 0xD6, 0xDE], [0xE9, 0xA5, 0xB8], [0xC9, 0x6F, 0x8C]],
            [[0xFC, 0xF1, 0xF2], [0xF0, 0xCA, 0xD4], [0xD8, 0x98, 0xAB]],
        ],
    },
    Colours {
        paper: [[0xD6, 0xDB, 0xD8], [0xE3, 0xE7, 0xE0], [0xEB, 0xEE, 0xE4]],
        ink: [0x23, 0x26, 0x2E],
        fog: [0x7F, 0x8F, 0xD6],
        enso: [[0x3F, 0x47, 0x96], [0x5A, 0x64, 0xB8], [0x7F, 0x8A, 0xD0], [0xAA, 0xB2, 0xE4]],
        sprites: [
            [[0xC9, 0xCF, 0xF2], [0x9A, 0xA4, 0xE2], [0x5F, 0x68, 0xB0]],
            [[0xE6, 0xD6, 0xF2], [0xC4, 0xA6, 0xE2], [0x8A, 0x62, 0xB4]],
        ],
    },
    Colours {
        paper: [[0xD9, 0xD4, 0xCA], [0xE8, 0xDF, 0xCF], [0xEF, 0xE1, 0xC8]],
        ink: [0x2B, 0x22, 0x20],
        fog: [0xC9, 0x57, 0x3A],
        enso: [[0x8E, 0x2A, 0x22], [0xB2, 0x3D, 0x2A], [0xCF, 0x63, 0x34], [0xE0, 0x91, 0x3F]],
        sprites: [
            [[0xE8, 0x78, 0x4A], [0xC8, 0x46, 0x2F], [0x8F, 0x2A, 0x22]],
            [[0xF0, 0xC2, 0x5A], [0xDC, 0x9A, 0x3A], [0xA8, 0x64, 0x2A]],
        ],
    },
    Colours {
        paper: [[0xC6, 0xCE, 0xD8], [0xD4, 0xDA, 0xE2], [0xDF, 0xE4, 0xEB]],
        ink: [0x1F, 0x2A, 0x38],
        fog: [0xFF, 0xFF, 0xFF],
        enso: [[0x3D, 0x4F, 0x74], [0x5A, 0x6E, 0x96], [0x81, 0x93, 0xB6], [0xAA, 0xB8, 0xD2]],
        sprites: [
            [[0xFF, 0xFF, 0xFF], [0xE6, 0xEC, 0xF4], [0x9F, 0xB0, 0xC8]],
            [[0xEA, 0xF3, 0xFF], [0xC4, 0xD6, 0xEC], [0x86, 0x9E, 0xBE]],
        ],
    },
];

/// From `from` to `to` by `share`, in sRGB.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a colour")]
pub fn mix(from: Rgb, to: Rgb, share: f32) -> Rgb {
    core::array::from_fn(|k| {
        (f32::from(from[k]) + (f32::from(to[k]) - f32::from(from[k])) * share).round() as u8
    })
}

/// From `from` to `to` by `share` of the light: the tones of the text, whose coverage is a share
/// of the light.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a colour")]
pub fn mix_light(from: Rgb, to: Rgb, share: f32) -> Rgb {
    let linear = |value: u8| {
        let value = f32::from(value) / 255.0;
        if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
    };
    let srgb = |value: f32| {
        let value = if value <= 0.003_130_8 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 };
        (value * 255.0).round().clamp(0.0, 255.0) as u8
    };
    core::array::from_fn(|k| srgb(linear(from[k]) + (linear(to[k]) - linear(from[k])) * share))
}

/// The paper of `colours` at line `line`.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "a line")]
pub fn paper(colours: &Colours, line: usize) -> Rgb {
    let (stop, top) = (140.0, (HEIGHT - 1) as f32);
    let y = line as f32;
    if y < stop {
        mix(colours.paper[0], colours.paper[1], y / stop)
    } else {
        mix(colours.paper[1], colours.paper[2], (y - stop) / (top - stop))
    }
}

/// The palette of `colours` in the file's form: the paper of each line, [`HEIGHT`] RGB; for each
/// band, the ink's tones 1 to 7 over its paper; for each band, the fog's levels 1 to 7; the ensō's
/// four tones, its rim, the seal and its character; the two groups of sprites, three each.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "a few tones")]
pub fn palette(colours: &Colours) -> Vec<u8> {
    let mut bytes = Vec::new();
    for line in 0..HEIGHT {
        bytes.extend(paper(colours, line));
    }
    for band in 0..BANDS {
        let under = paper(colours, band * 8 + 4);
        for tone in 1..TONES {
            bytes.extend(mix_light(under, colours.ink, f32::from(tone) / f32::from(TONES - 1)));
        }
    }
    for band in 0..BANDS {
        let under = paper(colours, band * 8 + 4);
        for alpha in &FOG_ALPHA[1..] {
            bytes.extend(mix(under, colours.fog, *alpha));
        }
    }
    for tone in colours.enso {
        bytes.extend(tone);
    }
    bytes.extend(mix(colours.enso[0], colours.ink, 0.35));
    bytes.extend(SEAL_RED);
    bytes.extend(SEAL_PAPER);
    for group in colours.sprites {
        for tone in group {
            bytes.extend(tone);
        }
    }
    bytes
}

/// The bytes of a palette.
pub const PALETTE: usize = 3 * (HEIGHT + 2 * BANDS * 7 + 4 + 3 + 6);

/// Colours a pixel per byte, `width` wide, as `planes` planes of `width / 8` bytes a row, the
/// lowest first.
#[must_use]
pub fn planar(pixels: &[u8], width: usize, planes: usize) -> Vec<u8> {
    let rows = pixels.len() / width;
    let row_bytes = width / 8;
    let mut out = vec![0; planes * rows * row_bytes];
    for (index, pixel) in pixels.iter().enumerate() {
        let (x, y) = (index % width, index / width);
        for plane in 0..planes {
            if pixel >> plane & 1 == 1 {
                out[plane * rows * row_bytes + y * row_bytes + x / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    out
}

/// The common section: the slots and the pieces.
#[must_use]
#[allow(clippy::cast_possible_truncation, reason = "small counts")]
pub fn common() -> Vec<u8> {
    let slots = slots();
    let mut bytes = (slots.len() as u16).to_be_bytes().to_vec();
    for slot in &slots {
        bytes.extend(slot.x.to_be_bytes());
        bytes.extend(slot.y.to_be_bytes());
        bytes.extend([slot.tone, slot.stamp]);
    }
    let pieces = pieces();
    bytes.extend((pieces.len() as u16).to_be_bytes());
    for (advance, width, tones) in pieces {
        bytes.extend(advance.to_be_bytes());
        bytes.extend([width as u8, STATUS_ROWS as u8]);
        bytes.extend(tones);
    }
    bytes.extend(tables());
    bytes
}

/// The file, from the outlines of the Japanese `glyphs` (`assets/fonts/loader-glyphs.txt`).
///
/// # Errors
///
/// The glyphs cannot be read.
#[allow(clippy::cast_possible_truncation, reason = "a file of tens of kilobytes")]
pub fn file(glyphs: &str) -> Result<Vec<u8>, &'static str> {
    let faces = outline::faces(glyphs)?;
    let mut sections = vec![common()];
    sections.extend(VARIANTS.iter().map(|variant| planar(&front(&faces, variant), WIDTH, PLANES)));
    sections.extend(SHAPES.iter().zip(&COLOURS).map(|(shape, colours)| {
        let mut section = palette(colours);
        section.extend(shapes(*shape));
        section
    }));
    let mut file = b"HHLD".to_vec();
    file.extend(VERSION.to_be_bytes());
    file.extend((sections.len() as u16).to_be_bytes());
    let packed: Vec<Vec<u8>> = sections.iter().map(|section| pack(section)).collect();
    let mut offset = 8 + 12 * sections.len();
    for (section, packed) in sections.iter().zip(&packed) {
        for value in [offset, packed.len(), section.len()] {
            file.extend((value as u32).to_be_bytes());
        }
        offset += packed.len();
    }
    for packed in packed {
        file.extend(packed);
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::super::pack::unpack::unpack;
    use super::*;

    fn glyphs() -> String {
        GLYPHS.to_owned()
    }

    #[test]
    fn the_ensō_has_its_slots_around_the_centre_deep_first() {
        let slots = slots();
        assert_eq!(slots.len(), SLOTS);
        for slot in &slots {
            let (dx, dy) = (f32::from(slot.x) - CENTRE.0, f32::from(slot.y) - CENTRE.1);
            let distance = (dx * dx / 1.1 + dy * dy).sqrt();
            assert!((65.0..100.0).contains(&distance), "{slot:?}");
            assert!(slot.tone < 4 && slot.stamp < 24);
        }
        assert_eq!(slots[0].tone, 0);
        assert!(slots[0].x < 160 && slots[0].y > 120);
        assert!(slots[SLOTS - 1].stamp < 8);
    }

    #[test]
    fn the_random_numbers_are_the_same_everywhere() {
        let mut random = Random::new(2);
        let first = random.unit();
        assert!((0.0..1.0).contains(&first));
        assert_eq!(Random::new(2).unit().to_bits(), first.to_bits());
        let normals: Vec<f32> = (0..2000).map(|_| random.normal(1.0)).collect();
        #[allow(clippy::cast_precision_loss, reason = "a test")]
        let mean = normals.iter().sum::<f32>() / normals.len() as f32;
        assert!(mean.abs() < 0.1);
    }

    #[test]
    fn every_shape_gives_masks_that_grow_with_their_length() {
        for shape in SHAPES {
            let (small, rows) = mask(shape, 4.0, 0.2, 1.0);
            let (large, big) = mask(shape, 14.0, 0.2, 1.0);
            assert!(small < large && rows.len() < big.len(), "{shape:?}");
            assert!(large <= 16);
            let (width, frame) = sprite(shape, 30.0, 5);
            assert!(width <= 32 && frame.iter().flatten().any(|tone| *tone == 3));
            assert!(sprite(shape, 30.0, 1).1.iter().flatten().any(|tone| *tone == 1));
        }
        // A shape too small to cover half a pixel still has one.
        assert_eq!(crop(&vec![vec![false; 3]; 3]), (1, vec![vec![true]]));
    }

    #[test]
    fn the_shapes_section_holds_every_frame_in_order() {
        let bytes = shapes(Shape::Sakura);
        let mut at = 0;
        for _ in 0..BOB_WIDTHS.len() * BOB_FRAMES {
            assert!(bytes[at] <= 16);
            at += 2 + 2 * usize::from(bytes[at + 1]);
        }
        for _ in 0..SPRITE_WIDTHS.len() * SPRITE_FRAMES {
            assert!(bytes[at] <= 32);
            at += 2 + 8 * usize::from(bytes[at + 1]);
        }
        for _ in 0..STAMP_WIDTHS.len() * STAMP_TURNS {
            at += 2 + 2 * usize::from(bytes[at + 1]);
        }
        assert_eq!(at, bytes.len());
    }

    #[test]
    fn planes_hold_the_bits_of_each_colour() {
        let planes = planar(&[1, 0, 0, 0, 0, 0, 0, 2, 3, 0, 0, 0, 0, 0, 0, 0], 8, 2);
        assert_eq!(planes, vec![0x80, 0x80, 0x01, 0x80]);
    }

    #[test]
    fn the_latin_text_keeps_all_its_ink() {
        for ((advance, width, tones), text) in pieces().into_iter().zip(PIECES) {
            let (line, pixels) = garamond(text, STATUS_SIZE);
            assert!((f32::from(advance) / 16.0 - pixels).abs() <= 1.0 / 32.0, "{text}");
            let ink = line.pixels.iter().flatten().count();
            let mut again = vec![0; width * STATUS_ROWS];
            assert_eq!(write(&mut again, width, &line, (1, STATUS_BASELINE), TONES - 1), ink, "{text}");
            assert_eq!(again, tones, "{text}");
            assert!(tones.iter().any(|&tone| tone >= TONES - 2), "{text}: dark enough");
        }
        for variant in &VARIANTS {
            let (title, width) = garamond(variant.title, TITLE_SIZE);
            assert!(width > 50.0 && width < 140.0, "{variant:?}: {width}");
            let mut image = vec![0; WIDTH * HEIGHT];
            let ink = title.pixels.iter().flatten().count();
            assert_eq!(write(&mut image, WIDTH, &title, (100, 122), 4), ink);
            assert_eq!(image.iter().max(), Some(&4), "at most the tone asked");
        }
    }

    #[test]
    fn text_outside_the_image_or_on_the_seal_is_left_out() {
        let (line, _) = garamond("a moment", STATUS_SIZE);
        let ink = line.pixels.iter().flatten().count();
        let mut image = vec![0; 40 * 10];
        assert!(write(&mut image, 40, &line, (0, 0), TONES - 1) < ink, "cut on every side");
        let mut seal = vec![SEAL; 80 * 20];
        assert_eq!(write(&mut seal, 80, &line, (1, STATUS_BASELINE), TONES - 1), ink);
        assert!(seal.iter().all(|&pixel| pixel == SEAL), "the seal's colours stay");
    }

    #[test]
    fn the_front_playfield_has_title_inscription_and_seal() {
        let faces = outline::faces(&glyphs()).unwrap();
        for variant in &VARIANTS {
            let image = front(&faces, variant);
            let title = &image[100 * WIDTH..126 * WIDTH];
            assert!(title.contains(&(TONES - 1)), "{variant:?}");
            assert!(image.contains(&SEAL_MARK) && image.contains(&SEAL));
            let right = (20..80).any(|y| (288..304).any(|x| (1..TONES).contains(&image[y * WIDTH + x])));
            assert!(right);
        }
        // Without the faces the seal is still there, empty.
        let bare = front(&BTreeMap::new(), &VARIANTS[0]);
        assert!(bare.contains(&SEAL) && !bare.contains(&SEAL_MARK));
    }

    #[test]
    fn the_tables_follow_the_storm_of_the_mockup() {
        let tables = tables();
        assert_eq!(tables.len(), 2 * SINES + 7 * DEPTHS + 2 * DEPTHS);
        let word = |at: usize| i32::from(i16::from_be_bytes([tables[at], tables[at + 1]]));
        assert_eq!((word(0), word(2 * 256), word(2 * 512)), (0, 16384, 0));
        let depths = 2 * SINES;
        let unsigned = |table: usize, index: usize| {
            u32::from(u16::from_be_bytes([
                tables[depths + table * 2 * DEPTHS + 2 * index],
                tables[depths + table * 2 * DEPTHS + 2 * index + 1],
            ]))
        };
        // Far petals are small, slow to turn and quick to come; near ones the other way round.
        assert!(unsigned(0, 10) > unsigned(0, 190));
        assert!(unsigned(1, 190) > unsigned(1, 10) && unsigned(2, 10) > unsigned(2, 190));
        let classes = &tables[depths + 6 * DEPTHS..depths + 7 * DEPTHS];
        assert_eq!((classes[200], classes[16], classes[10]), (1, 10, 11));
        assert!(classes.windows(2).all(|pair| pair[0] >= pair[1]));
        assert_eq!(class(2.0), 8);
        assert_eq!(class(4.0), 4);
        let radius = |index: usize| {
            u32::from(u16::from_be_bytes([
                tables[2 * SINES + 7 * DEPTHS + 2 * index],
                tables[2 * SINES + 7 * DEPTHS + 2 * index + 1],
            ]))
        };
        assert_eq!((radius(0), radius(DEPTHS - 1)), (192, 986));
    }

    #[test]
    fn the_palettes_mix_ink_and_fog_with_the_paper_of_each_band() {
        for colours in &COLOURS {
            let bytes = palette(colours);
            assert_eq!(bytes.len(), PALETTE);
            assert_eq!(bytes[..3], colours.paper[0]);
            assert_eq!(bytes[3 * 140..3 * 141], colours.paper[1]);
            assert_eq!(bytes[3 * 255..3 * 256], colours.paper[2]);
            let ink = 3 * HEIGHT;
            assert_eq!(bytes[ink + 3 * 6..ink + 3 * 7], colours.ink);
            let fog = ink + 3 * 7 * BANDS;
            assert_eq!(bytes[fog + 3 * 6..fog + 3 * 7], colours.fog);
            assert_eq!(bytes[PALETTE - 3..], colours.sprites[1][2]);
        }
        // In light, half the coverage is lighter than half the way in sRGB.
        assert!(mix_light([0; 3], [255; 3], 0.5)[0] > 128);
        assert_eq!(mix_light([0; 3], [255; 3], 0.001)[0], 3);
    }

    #[test]
    fn the_file_unpacks_into_its_sections() {
        let file = file(&glyphs()).unwrap();
        assert_eq!(&file[..8], b"HHLD\0\x01\0\x0a");
        let long =
            |at: usize| u32::from_be_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]) as usize;
        let (offset, packed, size) = (long(8), long(12), long(16));
        let mut common = vec![0; size];
        assert_eq!(unpack(&file[offset..offset + packed], &mut common), Some(size));
        assert_eq!(u16::from_be_bytes([common[0], common[1]]) as usize, SLOTS);
        let pieces_at = 2 + 6 * SLOTS;
        assert_eq!(u16::from_be_bytes([common[pieces_at], common[pieces_at + 1]]) as usize, PIECES.len());
        assert_eq!(long(8 + 12 + 8), WIDTH * HEIGHT / 8 * PLANES);
        assert_eq!(super::file("face"), Err("invalid line"));
    }
}
