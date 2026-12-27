//! The Amiga's title screen, the koi pond (ADR 0039): `pond.hhw`, the pictures of the screen that
//! opens the game.
//!
//! The screen is hires interlaced, 640 × 512, in dual playfield, with the koi as attached sprites
//! between the two playfields:
//!
//! - **the water**, the back playfield: 15 colours, from 1, since 0 would be the border's, on a grid of 320 × 256 that the game doubles,
//!   because at full size, dithered, it would not fit on the disk;
//! - **the front playfield**, 15 colours ([`FRONT`]) and transparent: the title, the lily pads, the
//!   lotus, the small petals and the four petals of the menu with their words. A petal has the
//!   three tones 2–4 ([`TONES`]), which the game moves to 1–3 to light the chosen one;
//! - **the ripple rings** round the chosen petal, one plane;
//! - **the koi**, [`POSES`] pictures of [`KOI_WIDTH`] × [`KOI_HEIGHT`] in 14 colours, all with the
//!   same palette, dimmed as if under water; the fifteenth colour is that of their shadows, which
//!   the game draws from the same pictures.
//!
//! The art is the concept's sheets (`concept/pond-*.jpeg`), on a pure blue ground.
//!
//! **The file**, big-endian: `HHPD`, u16 version [`VERSION`], u16 the sections, then for each section
//! u32 its offset, u32 its packed bytes and u32 its bytes; each packed with the LZ of the paintings
//! ([`super::pack`]). Section 0 holds the palettes, three bytes a colour: black and the water's 15, the
//! front's 15, the koi's 15; then the water, the front, the rings and the koi, plane by plane;
//! then the [`words`] of the panels, padded to [`WORDS_BYTES`]: for each of [`WORDS`] u16 width and
//! u16 height, its pixels, two bits each from the leftmost, every row from a byte: 0 clear, 1 the
//! ink, 2 and 3 its softer tones.

#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "coordinates and colours of small pictures"
)]

use std::path::Path;

use image::RgbImage;

use super::Error;
use super::colour::{Lab, Rgb, lab, linear, nearest, oklab, rgb_of};
use super::font::{render_text, weight};
use super::pack::pack;
use super::planar::to_planes;
use super::quantize::palette;
use super::resample::{Filter, Linear, Mapping, resample};

/// The format's version.
pub const VERSION: u16 = 1;
/// The screen.
pub const WIDTH: usize = 640;
pub const HEIGHT: usize = 512;
/// The planes of each playfield, and of the koi.
pub const PLANES: u8 = 4;
/// The pictures of the koi: four of the kohaku's swimming, two each of the tancho and the ogon.
pub const POSES: usize = 8;
/// The size of a koi's picture: two pairs of 64-pixel sprites side by side.
pub const KOI_WIDTH: usize = 128;
pub const KOI_HEIGHT: usize = 80;
/// The size of the rings' picture.
pub const RINGS: (usize, usize) = (224, 144);
/// The front playfield's colours, from 1: the petals' tones from the lightest, their edge and ink,
/// the paper's grey, the rings, the shadow, the greens from the lightest, the lotus's heart.
pub const FRONT: [Rgb; 15] = [
    [250, 238, 236],
    [244, 216, 220],
    [232, 190, 200],
    [214, 158, 174],
    [176, 112, 132],
    [96, 40, 58],
    [196, 206, 204],
    [92, 140, 146],
    [8, 26, 36],
    [150, 180, 112],
    [112, 150, 88],
    [82, 122, 72],
    [54, 92, 60],
    [32, 62, 46],
    [226, 196, 120],
];
/// The colours of a petal of the menu that is not chosen.
pub const TONES: [u8; 3] = [2, 3, 4];
const RING: u8 = 8;
const SHADOW: u8 = 9;
/// The petals of the menu: the word, and the corner of the petal.
pub const MENU: [(&str, usize, usize); 4] =
    [("Play", 190, 196), ("Settings", 350, 206), ("Scores", 206, 316), ("Quit", 358, 322)];
/// The words of the panels, Play, Settings and Scores, with their sizes: the digits first.
pub const WORDS: [(&str, u16); 28] = [
    ("0", 24),
    ("1", 24),
    ("2", 24),
    ("3", 24),
    ("4", 24),
    ("5", 24),
    ("6", 24),
    ("7", 24),
    ("8", 24),
    ("9", 24),
    ("Settings", 32),
    ("Best seasons", 32),
    ("Sound", 24),
    ("Pace", 24),
    ("Back", 24),
    ("On", 24),
    ("Off", 24),
    ("Breeze", 24),
    ("Gentle", 24),
    ("Steady", 24),
    ("Brisk", 24),
    ("Storm", 24),
    ("No season yet", 24),
    ("Endless", 24),
    ("Today", 24),
    ("Day", 24),
    ("Month", 24),
    ("Year", 24),
];
/// The bytes of the words' section.
pub const WORDS_BYTES: usize = 16 * 1024;
/// The width of a petal of the menu.
const PETAL: f32 = 132.0;

/// A picture in linear light with premultiplied alpha.
#[derive(Clone, Debug, PartialEq)]
struct Picture {
    width: usize,
    pixels: Vec<Linear>,
}

impl Picture {
    fn height(&self) -> usize {
        self.pixels.len() / self.width.max(1)
    }

    /// The pixel at `x`, `y` between the pixels, clear outside.
    fn at(&self, x: f32, y: f32) -> Linear {
        let (left, top) = ((x - 0.5).floor(), (y - 0.5).floor());
        let (fx, fy) = (x - 0.5 - left, y - 0.5 - top);
        let mut sum = [0.0; 4];
        for (dx, dy, share) in [
            (0, 0, (1.0 - fx) * (1.0 - fy)),
            (1, 0, fx * (1.0 - fy)),
            (0, 1, (1.0 - fx) * fy),
            (1, 1, fx * fy),
        ] {
            let place = (usize::try_from(left as i64 + dx), usize::try_from(top as i64 + dy));
            if let (Ok(x), Ok(y)) = place
                && x < self.width
                && y < self.height()
            {
                for (total, value) in sum.iter_mut().zip(self.pixels[y * self.width + x]) {
                    *total += value * share;
                }
            }
        }
        sum
    }

    /// The picture `width` wide, turned by `degrees` anticlockwise and mirrored if `mirrored`, in
    /// the box that holds it.
    fn placed(&self, width: f32, degrees: f32, mirrored: bool) -> Self {
        let step = self.width as f32 / width;
        let size = (width.ceil() as usize, (self.height() as f32 / step).ceil() as usize);
        let mapping = Mapping { step: [step; 2], shift: [0.0; 2] };
        let small =
            Self { width: size.0, pixels: resample(&self.pixels, self.width, size, mapping, Filter::Area) };
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (w, h) = (size.0 as f32, size.1 as f32);
        let out_w = (w * cos.abs() + h * sin.abs()).ceil() as usize;
        let out_h = (w * sin.abs() + h * cos.abs()).ceil() as usize;
        let mut pixels = Vec::with_capacity(out_w * out_h);
        for y in 0..out_h {
            for x in 0..out_w {
                let (dx, dy) = (x as f32 + 0.5 - out_w as f32 / 2.0, y as f32 + 0.5 - out_h as f32 / 2.0);
                let across = dx * cos - dy * sin;
                let across = if mirrored { -across } else { across };
                pixels.push(small.at(across + w / 2.0, dx * sin + dy * cos + h / 2.0));
            }
        }
        Self { width: out_w, pixels }
    }
}

/// The colour of a pixel, without its alpha, if it is more than half there.
fn solid([r, g, b, a]: Linear) -> Option<Lab> {
    (a > 0.5).then(|| oklab([r / a, g / a, b / a]))
}

/// Cell `index` of `sheet`, `columns` × `rows` cells on pure blue, cut to its figure.
fn cell(sheet: &RgbImage, (columns, rows): (u32, u32), index: u32) -> Picture {
    let size = (sheet.width() / columns, sheet.height() / rows);
    let corner = (index % columns * size.0, index / columns * size.1);
    let blue = |x: u32, y: u32| {
        let [r, g, b] = sheet.get_pixel(corner.0 + x, corner.1 + y).0;
        b.saturating_sub(r.max(g)) >= 70
    };
    // The rim, tinted by the blue behind it, goes: two pixels.
    let inside = |x: u32, y: u32| {
        (x.saturating_sub(2)..(x + 3).min(size.0))
            .all(|x| (y.saturating_sub(2)..(y + 3).min(size.1)).all(|y| !blue(x, y)))
    };
    let mut kept = vec![[0.0; 4]; (size.0 * size.1) as usize];
    let (mut left, mut top, mut right, mut bottom) = (size.0, size.1, 0, 0);
    for y in 0..size.1 {
        for x in 0..size.0 {
            if !blue(x, y) && inside(x, y) {
                let [r, g, b] = linear(sheet.get_pixel(corner.0 + x, corner.1 + y).0);
                kept[(y * size.0 + x) as usize] = [r, g, b, 1.0];
                (left, top) = (left.min(x), top.min(y));
                (right, bottom) = (right.max(x + 1), bottom.max(y + 1));
            }
        }
    }
    let width = right.saturating_sub(left) as usize;
    let pixels = (top..bottom)
        .flat_map(|y| (left..right).map(move |x| (y * size.0 + x) as usize))
        .map(|at| kept[at])
        .collect();
    Picture { width, pixels }
}

/// A picture of colour numbers.
struct Canvas {
    pixels: Vec<u8>,
}

impl Canvas {
    fn set(&mut self, x: i32, y: i32, colour: u8) {
        if let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y))
            && x < WIDTH
            && y < HEIGHT
        {
            self.pixels[y * WIDTH + x] = colour;
        }
    }

    /// `picture` with its corner at `x`, `y`, each pixel in the nearest of the `allowed` colours;
    /// under it, if `shadow`, a shadow of every other pixel.
    fn put(&mut self, picture: &Picture, (x, y): (i32, i32), allowed: &[u8], shadow: bool) {
        let colours: Vec<Lab> = allowed.iter().map(|&colour| lab(FRONT[usize::from(colour) - 1])).collect();
        for pass in [true, false] {
            for ((column, row), &pixel) in places(picture.width).zip(&picture.pixels) {
                let Some(colour) = solid(pixel) else { continue };
                let (px, py) = (x + column, y + row);
                if !pass {
                    self.set(px, py, allowed[nearest(&colours, colour)]);
                } else if shadow && (column + row) % 2 == 0 {
                    self.set(px + 7, py + 9, SHADOW);
                }
            }
        }
    }

    /// `text` with its middle at `x` and its baseline at `y`, its tones from the full ink in `inks`.
    fn write(&mut self, text: &str, size: u16, (x, y): (i32, i32), inks: &[u8]) {
        let text = render_text(text, size, weight(size), inks.len() as u8);
        let corner = (x - text.width as i32 / 2, y - text.baseline as i32);
        for ((column, row), pixel) in places(text.width).zip(&text.pixels) {
            if let Some(tone) = pixel {
                self.set(corner.0 + column, corner.1 + row, inks[usize::from(*tone)]);
            }
        }
    }

    /// An ellipse one pixel thick with its middle at `x`, `y`, which fits in 48 × 48 pixels.
    fn ring(&mut self, (x, y): (i32, i32), radii: (f32, f32)) {
        for ((column, row), on) in places(48).zip(ellipse(48, 48, (24, 24), radii)) {
            if on {
                self.set(x - 24 + column, y - 24 + row, RING);
            }
        }
    }
}

/// The columns and rows of the pixels of a picture `width` wide.
fn places(width: usize) -> impl Iterator<Item = (i32, i32)> {
    (0..).map(move |index: usize| ((index % width) as i32, (index / width) as i32))
}

/// For each pixel of a picture, whether an ellipse one pixel thick passes through it.
fn ellipse(
    width: usize,
    height: usize,
    (x, y): (i32, i32),
    (across, down): (f32, f32),
) -> impl Iterator<Item = bool> {
    places(width).take(width * height).map(move |(column, row)| {
        let (dx, dy) = ((column - x) as f32 / across, (row - y) as f32 / down);
        let far = dx.hypot(dy);
        // How far the pixel is from the line, by the slope of the distance there.
        let slope = (dx / across).hypot(dy / down) / far.max(0.001);
        (far - 1.0).abs() < 0.5 * slope
    })
}

/// The front playfield.
fn front(pads: &RgbImage, petals: &RgbImage) -> Vec<u8> {
    const GREENS: [u8; 5] = [10, 11, 12, 13, 14];
    const LOTUS: [u8; 9] = [1, 2, 3, 4, 5, 10, 11, 12, 15];
    const PINKS: [u8; 5] = [1, 2, 3, 4, 5];
    let mut canvas = Canvas { pixels: vec![0; WIDTH * HEIGHT] };
    let grid = (5, 2);
    for (index, width, turn, at) in [
        (0, 128.0, 20.0, (-34, 214)),
        (1, 138.0, -10.0, (-22, 330)),
        (1, 126.0, 150.0, (548, 52)),
        (3, 96.0, 60.0, (574, 176)),
    ] {
        canvas.put(&cell(pads, grid, index).placed(width, turn, false), at, &GREENS, true);
    }
    canvas.put(&cell(pads, grid, 6).placed(54.0, 0.0, false), (52, 350), &LOTUS, true);
    for (index, x, y) in [(6, 66, 70), (7, 118, 112), (8, 560, 330), (9, 86, 164)] {
        canvas.ring((x + 13, y + 10), (23.0, 18.0));
        canvas.put(&cell(petals, grid, index).placed(24.0, 0.0, false), (x, y), &PINKS, false);
    }
    for (index, (word, x, y)) in (0..).zip(MENU) {
        let at = (x as i32, y as i32);
        let petal = cell(petals, grid, u32::from(index == 0)).placed(PETAL, 0.0, false);
        canvas.put(&petal, at, &TONES, true);
        canvas.write(word, 24, (at.0 + 68, at.1 + 48), &[6, 5]);
    }
    canvas.write("HiraHira", 78, (320, 98), &[1, 7, 8]);
    canvas.write("a falling-blossom puzzle", 21, (320, 132), &[7, 8]);
    canvas.write("Arrows to choose · Enter to play · Q to quit", 17, (320, 494), &[7, 8]);
    canvas.pixels
}

/// The rings of the chosen petal, a picture of 0 and 1.
fn rings() -> Vec<u8> {
    let (width, height) = RINGS;
    let middle = (width as i32 / 2, height as i32 / 2);
    ellipse(width, height, middle, (92.0, 57.0))
        .zip(ellipse(width, height, middle, (108.0, 67.0)))
        .map(|(inner, outer)| u8::from(inner || outer))
        .collect()
}

/// The words of the panels, each cut to its columns with ink.
fn words() -> Vec<u8> {
    let mut out = Vec::new();
    for (word, size) in WORDS {
        let text = render_text(word, size, weight(size), 3);
        let inked = |x: usize| (0..text.height).any(|y| text.pixels[y * text.width + x].is_some());
        let columns: Vec<usize> = (0..text.width).filter(|&x| inked(x)).collect();
        let (left, right) = (columns[0], columns[columns.len() - 1] + 1);
        for value in [right - left, text.height] {
            out.extend((value as u16).to_be_bytes());
        }
        for row in text.pixels.chunks_exact(text.width) {
            out.extend(row[left..right].chunks(4).map(|four| {
                (0..4).fold(0, |byte, at| {
                    byte << 2 | four.get(at).copied().flatten().map_or(0, |tone| tone + 1)
                })
            }));
        }
    }
    assert!(out.len() <= WORDS_BYTES, "the words do not fit in their section");
    out.resize(WORDS_BYTES, 0);
    out
}

/// The water on the grid of 320 × 256, and black with its 15 colours: with the error spread to the pixels to
/// come, row by row.
fn water(master: &RgbImage) -> (Vec<u8>, Vec<Rgb>) {
    let size = (WIDTH / 2, HEIGHT / 2);
    let pixels: Vec<Linear> = master
        .pixels()
        .map(|pixel| {
            let [r, g, b] = linear(pixel.0);
            [r, g, b, 1.0]
        })
        .collect();
    let step = master.height() as f32 / size.1 as f32;
    let mapping = Mapping { step: [step; 2], shift: [0.0; 2] };
    let small = resample(&pixels, master.width() as usize, size, mapping, Filter::Area);
    let mut labs: Vec<Lab> = small.iter().map(|&[r, g, b, _]| oklab([r, g, b])).collect();
    // One pixel in four is enough for the colours.
    let sample: Vec<Lab> = labs.iter().copied().step_by(4).collect();
    let colours = palette(&sample, 15, 12);
    let mut out = Vec::with_capacity(labs.len());
    for at in 0..labs.len() {
        let chosen = nearest(&colours, labs[at]);
        let error: Lab = core::array::from_fn(|axis| labs[at][axis] - colours[chosen][axis]);
        let column = at % size.0;
        for (ahead, share, fits) in [
            (1, 7.0, column + 1 < size.0),
            (size.0 - 1, 3.0, column > 0),
            (size.0, 5.0, true),
            (size.0 + 1, 1.0, column + 1 < size.0),
        ] {
            if fits && let Some(next) = labs.get_mut(at + ahead) {
                for (value, error) in next.iter_mut().zip(error) {
                    *value += error * share / 16.0;
                }
            }
        }
        out.push(chosen as u8 + 1);
    }
    (out, std::iter::once([0; 3]).chain(colours.into_iter().map(rgb_of)).collect())
}

/// The koi's pictures one under the other, their 14 colours and the shadow's.
fn koi(sheet: &RgbImage, swim: &RgbImage) -> (Vec<u8>, Vec<Rgb>) {
    // The kohaku swims to the left, the others to the right, all a little downwards.
    let poses: [(&RgbImage, u32, bool); POSES] = [
        (swim, 0, true),
        (swim, 1, true),
        (swim, 4, true),
        (swim, 5, true),
        (sheet, 1, false),
        (sheet, 5, false),
        (sheet, 2, false),
        (sheet, 6, false),
    ];
    let deep = linear([24, 70, 78]);
    let mut pictures: Vec<Option<Lab>> = Vec::new();
    for (sheet, index, mirrored) in poses {
        let degrees = if mirrored { 4.5 } else { -4.5 };
        let picture = cell(sheet, (4, 2), index).placed(118.0, degrees, mirrored);
        let corner = (
            (picture.width as f32 - KOI_WIDTH as f32) / 2.0,
            (picture.height() as f32 - KOI_HEIGHT as f32) / 2.0,
        );
        pictures.extend(places(KOI_WIDTH).take(KOI_WIDTH * KOI_HEIGHT).map(|(x, y)| {
            let [r, g, b, a] =
                picture.at(x as f32 + 0.5 + corner.0.floor(), y as f32 + 0.5 + corner.1.floor());
            solid([
                r * 0.82 + deep[0] * 0.18 * a,
                g * 0.82 + deep[1] * 0.18 * a,
                b * 0.82 + deep[2] * 0.18 * a,
                a,
            ])
        }));
    }
    let labs: Vec<Lab> = pictures.iter().copied().flatten().collect();
    let colours = palette(&labs, 14, 12);
    let pixels =
        pictures.iter().map(|pixel| pixel.map_or(0, |lab| nearest(&colours, lab) as u8 + 1)).collect();
    let mut colours: Vec<Rgb> = colours.into_iter().map(rgb_of).collect();
    colours.resize(14, [0; 3]);
    colours.push(FRONT[usize::from(SHADOW) - 1]);
    (pixels, colours)
}

/// `pond.hhw` from the concept's sheets in `<art>/concept`.
///
/// # Errors
///
/// A sheet is missing or does not decode.
pub fn file(art: &Path) -> Result<Vec<u8>, Error> {
    let names = ["pond-water", "pond-lily-pads", "pond-petals", "pond-koi", "pond-koi-swim"];
    let sheets: Result<Vec<RgbImage>, Error> = names
        .iter()
        .map(|name| {
            let path = art.join("concept").join(format!("{name}.jpeg"));
            image::open(&path)
                .map(image::DynamicImage::into_rgb8)
                .map_err(|source| Error::Image(path, source))
        })
        .collect();
    let sheets = sheets?;
    let (water, water_colours) = water(&sheets[0]);
    let front = front(&sheets[1], &sheets[2]);
    let (koi, koi_colours) = koi(&sheets[3], &sheets[4]);
    let mut colours: Vec<u8> = Vec::new();
    for (list, count) in [(&water_colours[..], 16), (&FRONT, 15), (&koi_colours, 15)] {
        colours.extend(list.iter().copied().chain(std::iter::repeat([0; 3])).take(count).flatten());
    }
    Ok(encode(&[
        colours,
        to_planes(&water, WIDTH / 2, HEIGHT / 2, PLANES),
        to_planes(&front, WIDTH, HEIGHT, PLANES),
        to_planes(&rings(), RINGS.0, RINGS.1, 1),
        to_planes(&koi, KOI_WIDTH, KOI_HEIGHT * POSES, PLANES),
        words(),
    ]))
}

/// The file of `sections`.
fn encode(sections: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"HHPD".to_vec();
    out.extend(VERSION.to_be_bytes());
    out.extend((sections.len() as u16).to_be_bytes());
    let packed: Vec<Vec<u8>> = sections.iter().map(|section| pack(section)).collect();
    let mut offset = out.len() + 12 * sections.len();
    for (section, packed) in sections.iter().zip(&packed) {
        for value in [offset, packed.len(), section.len()] {
            out.extend((value as u32).to_be_bytes());
        }
        offset += packed.len();
    }
    out.extend(packed.concat());
    out
}
