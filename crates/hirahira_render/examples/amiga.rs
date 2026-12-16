//! Disegna i modelli da cui `hirahira-assets amiga` ricava fiori e font per l'Amiga:
//!
//! - `blossoms-<stagione>.png`: i sei fiori di ogni stagione del giardino giapponese, una colonna
//!   per posto e una riga per fotogramma (aperto, aperto per due terzi e per un terzo, bocciolo,
//!   girato di 30° e di 60°), in tessere di [`TILE`] pixel, quattro volte la cella da 40 dello
//!   schermo hires dell'Amiga, con l'alfa. L'ultima riga ha solo la prima tessera: il bocciolo con
//!   la brina (`Image::Frost`), uguale in tutte le stagioni. I fiori sono stretti di 15/16 in
//!   orizzontale: i pixel PAL sono più larghi che alti, e sullo schermo tornano tondi. Lasciano due
//!   pixel per lato al contorno, che aggiunge `hirahira-assets`: alti 36 pixel, 38 con il contorno.
//!   Le forme fini che nelle celle piccole si perdono sono semplificate in rig fatti apposta
//!   ([`small`]): il gioco non li usa.
//! - `font-<misura>.png` e `font-<misura>.txt`: le lettere dell'ASCII stampabile di EB Garamond,
//!   con l'em alto `<misura>` pixel e stretto anch'esso di 15/16, come copertura da 0 a 255 in una
//!   griglia di 16 × 6 celle; nel testo, l'origine della penna nella cella e la linea di base, poi
//!   una riga per lettera, il codice e l'avanzamento in pixel.
//!
//! `cargo run --release -p hirahira_render --example amiga -- assets/art/amiga [--catalogue]`
//!
//! Con `--catalogue` i fiori si disegnano con i rig del catalogo, per confrontarli.
//!
//! I fiori si disegnano due volte, su un dipinto nero e su uno bianco: dalla differenza esce l'alfa,
//! esatta anche ai bordi sfumati. Le lettere si riempiono qui, senza GPU, con 8 × 8 campioni per
//! pixel.

use core::future::{Future, ready};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use hirahira_core::{PairKinds, Variety};
use hirahira_game::{Background, Bloom, Image, Morph, Scene, Sprite};
use hirahira_garden::{Blossom, Fill, Palette, Rgb, Rig, Season, Shape, Whorl};
use hirahira_render::{Error, Gallery, Layout, Letters, Line, Painting, Rigs};

/// Il lato di una cella dell'Amiga, sullo schermo hires.
pub(crate) const CELL: u32 = 40;
/// I pixel del contorno che aggiunge `hirahira-assets`, a destra e sotto.
const OUTLINE: u32 = 2;
/// Il lato di una tessera del modello: quattro volte la cella dell'Amiga.
const TILE: u32 = 4 * CELL;
/// Quanto è grande un fiore nella tessera: un fiore pieno occupa 15/16 della cella, qui 36 pixel
/// su 40 invece di 37,5, così il contorno di due pixel ci sta.
#[allow(clippy::cast_precision_loss, reason = "numeri piccoli")]
pub(crate) const ROOM: f32 = (CELL - 2 * OUTLINE) as f32 / (CELL as f32 * 15.0 / 16.0);
/// Il rapporto tra altezza e larghezza di un pixel PAL hires interlacciato su uno schermo 4:3:
/// 640 × 512 pixel riempiono un 4:3, quindi un pixel è largo (4/3) / (640/512) = 16/15 della sua
/// altezza.
pub(crate) const PAL_SQUEEZE: f32 = 15.0 / 16.0;
/// La finestra: celle abbastanza grandi per le tessere da 160 pixel, con il campo che comincia su
/// un pixel intero.
const WINDOW: (u32, u32) = (2200, 2720);
/// Le misure del font, in pixel per em.
const FONT_SIZES: [u32; 2] = [12, 18];
/// Lati dei campioni per pixel delle lettere.
const SAMPLES: u32 = 8;

/// Un dipinto di un solo colore per ogni stagione.
pub(crate) struct Plain(pub(crate) u8);

impl Gallery for Plain {
    type Error = Error;

    fn painting(&self, _season: Season) -> impl Future<Output = Result<Painting, Error>> {
        let pixels = vec![self.0, self.0, self.0, 255];
        ready(Ok(Painting::Pixels(hirahira_render::Image { width: 1, height: 1, pixels })))
    }
}

/// Un fotogramma: come si apre il fiore, quanto è girato e se è la riga della brina.
#[derive(Clone, Copy)]
struct Frame {
    open: f32,
    turn: f32,
    frost: bool,
}

const FRAMES: [Frame; 7] = [
    Frame { open: 1.0, turn: 0.0, frost: false },
    Frame { open: 2.0 / 3.0, turn: 0.0, frost: false },
    Frame { open: 1.0 / 3.0, turn: 0.0, frost: false },
    Frame { open: 0.0, turn: 0.0, frost: false },
    Frame { open: 1.0, turn: 30.0, frost: false },
    Frame { open: 1.0, turn: 60.0, frost: false },
    Frame { open: 1.0, turn: 0.0, frost: true },
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(arguments.first().ok_or("manca la cartella")?);
    let rigs: Rigs = if arguments.iter().any(|argument| argument == "--catalogue") {
        hirahira_render::catalogue
    } else {
        small
    };
    std::fs::create_dir_all(&out)?;
    for season in Season::all().filter(|season| season.arena_index() == 0) {
        let name = season.set().name.to_lowercase();
        let pixels = blossoms(season, rigs)?;
        let (width, height) = (TILE * 6, TILE * 7);
        save(
            &out.join(format!("blossoms-{name}.png")),
            &pixels,
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )?;
    }
    for size in FONT_SIZES {
        font(&out, size)?;
    }
    Ok(())
}

/// I fiori di una stagione, staccati dallo sfondo, in sRGB con l'alfa non premoltiplicata.
fn blossoms(season: Season, rigs: Rigs) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let (width, height) = WINDOW;
    let layout = Layout::new(width, height);
    let empty = Vec::new();
    let sprites = sprites(&layout);
    let shot = |sprites: &Vec<Sprite>, shade: u8| {
        hirahira_render::snapshot_in(
            (&Plain(shade), rigs),
            &scene(season, sprites.clone()),
            None,
            width,
            height,
        )
    };
    let (black, white) = (shot(&sprites, 0)?, shot(&sprites, 255)?);
    let (under_black, under_white) = (shot(&empty, 0)?, shot(&empty, 255)?);
    let mut sheet = vec![0_u8; (4 * TILE * 6 * TILE * 7) as usize];
    for (row, sheet_row) in (0..FRAMES.len()).zip(0_u32..) {
        for (column, sheet_column) in (0..6).zip(0_u32..) {
            let (left, top) = tile_origin(&layout, column, row);
            for y in 0..TILE {
                for x in 0..TILE {
                    let at = (((top + y) * width + left + x) * 4) as usize;
                    let rgba = unmix(
                        &black[at..at + 4],
                        &white[at..at + 4],
                        &under_black[at..at + 4],
                        &under_white[at..at + 4],
                    );
                    let sheet_x = sheet_column * TILE + x;
                    let sheet_y = sheet_row * TILE + y;
                    let to = ((sheet_y * TILE * 6 + sheet_x) * 4) as usize;
                    sheet[to..to + 4].copy_from_slice(&rgba);
                }
            }
        }
    }
    Ok(sheet)
}

/// Il colore e l'alfa di un pixel disegnato sopra due sfondi diversi: `f = a·c + (1 − a)·b`.
pub(crate) fn unmix(black: &[u8], white: &[u8], under_black: &[u8], under_white: &[u8]) -> [u8; 4] {
    let value = |bytes: &[u8], channel: usize| f32::from(bytes[channel]) / 255.0;
    let (mut spread, mut seen) = (0.0, 0.0);
    for channel in 0..3 {
        spread += value(white, channel) - value(black, channel);
        seen += value(under_white, channel) - value(under_black, channel);
    }
    let alpha = (1.0 - spread / seen.max(1e-3)).clamp(0.0, 1.0);
    if alpha < 1.0 / 255.0 {
        return [0; 4];
    }
    let colour =
        |channel| to_byte((value(black, channel) - (1.0 - alpha) * value(under_black, channel)) / alpha);
    [colour(0), colour(1), colour(2), to_byte(alpha)]
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "tra 0 e 255")]
fn to_byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// L'angolo in alto a sinistra della tessera del posto `column` e del fotogramma `row`, in pixel:
/// le tessere stanno al centro delle celle del campo, dal basso.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "dentro la finestra")]
fn tile_origin(layout: &Layout, column: usize, row: usize) -> (u32, u32) {
    let board = layout.board;
    let cell = layout.cell as u32;
    let left = board.x as u32 + column as u32 * cell + (cell - TILE) / 2;
    let bottom = (board.y + board.height) as u32;
    let top = bottom - (row as u32 + 1) * cell + (cell - TILE) / 2;
    (left, top)
}

/// Un fiore per tessera, grande quanto la tessera.
#[allow(clippy::cast_precision_loss, reason = "numeri piccoli")]
fn sprites(layout: &Layout) -> Vec<Sprite> {
    let scale = TILE as f32 / layout.cell * ROOM;
    let mut sprites = Vec::new();
    for (row, frame) in FRAMES.iter().enumerate() {
        for (column, variety) in Variety::ALL.into_iter().enumerate() {
            let x = column as f32 + 0.5;
            let y = row as f32 + 0.5;
            let image = match (frame.frost, column) {
                (false, _) => Image::Blossom(variety),
                (true, 0) => Image::Frost,
                (true, _) => continue,
            };
            let sprite = Sprite::new(image, x, y);
            sprites.push(Sprite {
                scale_x: scale * PAL_SQUEEZE,
                scale_y: scale,
                rotation: -frame.turn.to_radians(),
                bloom: Bloom { open: frame.open, ..Bloom::OPEN },
                ..sprite
            });
        }
    }
    sprites
}

/// La scena della stagione, con la luce bianca: sull'Amiga i fiori hanno gli stessi colori in tutte
/// le stagioni.
pub(crate) fn scene(season: Season, sprites: Vec<Sprite>) -> Scene {
    Scene {
        background: Background { season, previous: season, mix: 1.0, tint: [1.0; 3] },
        sprites,
        preview: [PairKinds { pivot: Variety::First, satellite: Variety::Second }; 2],
        preview_morph: [Morph::DONE; 2],
        score: 0,
        chain: 0,
        grey: 0.0,
    }
}

/// Le lettere dell'ASCII stampabile con un em di `size` pixel: la copertura e gli avanzamenti.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "numeri piccoli"
)]
fn font(out: &Path, size: u32) -> Result<(), Box<dyn std::error::Error>> {
    let letters = Letters::new();
    let em = size as f32;
    let (cell_width, cell_height) = (size + size / 3 + 3, (em * 1.3).ceil() as u32);
    let baseline = (em * 0.95).round();
    let pad = 3.0;
    let (width, height) = (16 * cell_width, 6 * cell_height);
    let mut coverage = vec![0_u8; (width * height) as usize];
    let mut metrics = format!("origin {pad} {baseline}\n");
    for code in 0x20_u8..0x7F {
        let character = char::from(code);
        let line = Line::new(&character.to_string(), 0.0);
        writeln!(metrics, "{code} {:.3}", line.width * em * PAL_SQUEEZE)?;
        let Some(&(glyph, _)) = line.letters.first() else { continue };
        let index = u32::from(code - 0x20);
        let (left, top) = ((index % 16) * cell_width, (index / 16) * cell_height);
        // I triangoli del pieno: quelli con tutti i vertici sul lato interno della frangia.
        let range = letters.ranges[glyph].clone();
        let triangles: Vec<[[f32; 2]; 3]> = letters.indices[range.start as usize..range.end as usize]
            .chunks(3)
            .filter(|corners| corners.iter().all(|&corner| letters.vertices[corner as usize].coverage >= 1.0))
            .map(|corners| {
                corners
                    .iter()
                    .map(|&corner| {
                        let [x, y] = letters.vertices[corner as usize].position;
                        [pad + x * em * PAL_SQUEEZE, baseline - y * em]
                    })
                    .collect::<Vec<_>>()
                    .try_into()
                    .unwrap_or([[0.0; 2]; 3])
            })
            .collect();
        for y in 0..cell_height {
            for x in 0..cell_width {
                let mut inside = 0;
                for sample in 0..SAMPLES * SAMPLES {
                    let point = [
                        x as f32 + ((sample % SAMPLES) as f32 + 0.5) / SAMPLES as f32,
                        y as f32 + ((sample / SAMPLES) as f32 + 0.5) / SAMPLES as f32,
                    ];
                    if triangles.iter().any(|triangle| contains(triangle, point)) {
                        inside += 1;
                    }
                }
                let value = (inside * 255 + (SAMPLES * SAMPLES) / 2) / (SAMPLES * SAMPLES);
                if inside > 0 && (x == 0 || x == cell_width - 1 || y == 0 || y == cell_height - 1) {
                    return Err(format!(
                        "la lettera {character} esce dalla cella a {x},{y} di {cell_width}x{cell_height}"
                    )
                    .into());
                }
                coverage[((top + y) * width + left + x) as usize] = value as u8;
            }
        }
    }
    save(&out.join(format!("font-{size}.png")), &coverage, width, height, image::ExtendedColorType::L8)?;
    std::fs::write(out.join(format!("font-{size}.txt")), metrics)?;
    Ok(())
}

/// Vero se il punto sta nel triangolo, comunque giri.
fn contains([a, b, c]: &[[f32; 2]; 3], point: [f32; 2]) -> bool {
    let side = |from: [f32; 2], to: [f32; 2]| {
        (to[0] - from[0]) * (point[1] - from[1]) - (to[1] - from[1]) * (point[0] - from[0])
    };
    let (first, second, third) = (side(*a, *b), side(*b, *c), side(*c, *a));
    (first >= 0.0 && second >= 0.0 && third >= 0.0) || (first <= 0.0 && second <= 0.0 && third <= 0.0)
}

fn save(
    path: &Path,
    pixels: &[u8],
    width: u32,
    height: u32,
    colour: image::ExtendedColorType,
) -> Result<(), Box<dyn std::error::Error>> {
    image::save_buffer(path, pixels, width, height, colour)?;
    println!("{}", path.display());
    Ok(())
}

/// I rig dei fiori per le celle piccole dell'Amiga: quelli del catalogo, tranne i fiori con forme fini
/// che a quella misura si perdono, semplificati con gli stessi colori.
pub(crate) fn small(blossom: Blossom) -> &'static Rig {
    match blossom.flower().name {
        "asebi" => &ASEBI,
        "fuji" => &FUJI,
        "higanbana" => &HIGANBANA,
        "hagi" => &HAGI,
        "ryū no tama" => &RYU_NO_TAMA,
        _ => &blossom.flower().rig,
    }
}

/// Il fiore del catalogo nella stagione e nel posto dati.
const fn flower(season: usize, slot: usize) -> &'static Rig {
    &hirahira_garden::JAPANESE_GARDEN.seasons[season].flowers[slot].rig
}

/// I colori dell'elemento `index` di un rig del catalogo, se non sono quelli dei petali.
const fn colours(rig: &Rig, index: usize) -> Palette {
    match rig.whorls[index].fill {
        Fill::Painted(palette) | Fill::Plain(palette) => palette,
        Fill::Petal => panic!("l'elemento ha i colori dei petali"),
    }
}

const fn one(shape: Shape, at: [f32; 2], turn: f32, length: f32, width: f32) -> Whorl {
    Whorl::single(shape, at, turn, length, width, Fill::Petal)
}

const fn painted(shape: Shape, at: [f32; 2], turn: f32, length: f32, width: f32, palette: Palette) -> Whorl {
    Whorl::single(shape, at, turn, length, width, Fill::Painted(palette))
}

const fn plain(shape: Shape, at: [f32; 2], turn: f32, length: f32, width: f32, palette: Palette) -> Whorl {
    Whorl::single(shape, at, turn, length, width, Fill::Plain(palette))
}

const fn dot(at: [f32; 2], radius: f32, palette: Palette) -> Whorl {
    plain(Shape::Dot, at, 0.0, radius, 1.0, palette)
}

const ASEBI_CATALOGUE: &Rig = flower(0, 3);
const ASEBI_LEAF: Palette = colours(ASEBI_CATALOGUE, 0);
const ASEBI_STEM: Palette = colours(ASEBI_CATALOGUE, 3);

/// L'asebi: tre campanelle grandi in fila invece di sette, appese a un ramo spesso sotto due
/// foglie.
static ASEBI: Rig = Rig {
    palette: ASEBI_CATALOGUE.palette,
    whorls: &[
        painted(Shape::Leaf, [0.0, 0.46], -0.18, 0.56, 0.7, ASEBI_LEAF),
        painted(Shape::Leaf, [0.0, 0.46], 0.18, 0.56, 0.7, ASEBI_LEAF),
        plain(Shape::Filament, [-0.88, 0.4], 0.25, 1.76, 0.1, ASEBI_STEM),
        one(Shape::Urn, [-0.64, 0.4], 0.5, 1.04, 0.48),
        one(Shape::Urn, [0.64, 0.4], 0.5, 1.04, 0.48),
        one(Shape::Urn, [0.0, 0.3], 0.5, 1.1, 0.48),
        dot([-0.64, 0.4], 0.13, ASEBI_STEM),
        dot([0.64, 0.4], 0.13, ASEBI_STEM),
        dot([0.0, 0.3], 0.13, ASEBI_STEM),
    ],
};

const FUJI_CATALOGUE: &Rig = flower(0, 5);
const FUJI_STEM: Palette = colours(FUJI_CATALOGUE, 0);

/// Il glicine: un grappolo corto e largo, con cinque nodi di fiorellini grandi invece di otto.
static FUJI: Rig = Rig {
    palette: FUJI_CATALOGUE.palette,
    whorls: &[
        plain(Shape::Filament, [0.0, 1.0], 0.5, 0.3, 0.2, FUJI_STEM),
        one(Shape::Fan, [0.0, -0.58], 0.5, 0.3, 0.95),
        one(Shape::Fan, [-0.16, -0.32], 0.56, 0.36, 0.95),
        one(Shape::Fan, [0.16, -0.32], 0.44, 0.36, 0.95),
        one(Shape::Fan, [0.0, -0.36], 0.5, 0.36, 0.95),
        one(Shape::Fan, [-0.24, 0.0], 0.56, 0.42, 0.95),
        one(Shape::Fan, [0.24, 0.0], 0.44, 0.42, 0.95),
        one(Shape::Fan, [0.0, -0.04], 0.5, 0.42, 0.95),
        one(Shape::Fan, [-0.3, 0.32], 0.56, 0.48, 0.95),
        one(Shape::Fan, [0.3, 0.32], 0.44, 0.48, 0.95),
        one(Shape::Fan, [0.0, 0.28], 0.5, 0.48, 0.95),
        one(Shape::Fan, [-0.34, 0.66], 0.56, 0.52, 0.95),
        one(Shape::Fan, [0.34, 0.66], 0.44, 0.52, 0.95),
        one(Shape::Fan, [0.0, 0.7], 0.5, 0.56, 0.95),
    ],
};

const HIGANBANA_CATALOGUE: &Rig = flower(2, 2);
const HIGANBANA_STAMEN: Palette = colours(HIGANBANA_CATALOGUE, 2);
const HIGANBANA_ANTHER: Palette = colours(HIGANBANA_CATALOGUE, 4);

/// L'higanbana: petali più corti e sei stami spessi che escono ben oltre la corona.
static HIGANBANA: Rig = Rig {
    palette: HIGANBANA_CATALOGUE.palette,
    whorls: &[
        Whorl::petals(Shape::Ribbon, 6, 0.5, 0.6, 0.3),
        Whorl::petals(Shape::Ribbon, 6, 0.0, 0.68, 0.3),
        Whorl { offset: 0.25, ..Whorl::centre(Shape::Filament, 6, 0.0, 1.0, 0.14, HIGANBANA_STAMEN) },
        Whorl { offset: 0.25, ..Whorl::centre(Shape::Dot, 6, 1.0, 0.1, 1.0, HIGANBANA_ANTHER) },
    ],
};

const HAGI_CATALOGUE: &Rig = flower(2, 5);
const HAGI_STEM: Palette = colours(HAGI_CATALOGUE, 0);
const HAGI_LEAF: Palette = colours(HAGI_CATALOGUE, 5);

/// Il hagi: un ramo corto con due foglie e, in cima, un grappolo fitto di fiorellini grandi.
static HAGI: Rig = Rig {
    palette: HAGI_CATALOGUE.palette,
    whorls: &[
        plain(Shape::Filament, [-0.7, -0.9], 0.08, 0.8, 0.12, HAGI_STEM),
        plain(Shape::Filament, [-0.58, -0.12], 0.16, 0.5, 0.18, HAGI_STEM),
        painted(Shape::Round, [-0.66, -0.55], 0.3, 0.56, 0.75, HAGI_LEAF),
        painted(Shape::Round, [-0.56, -0.3], -0.15, 0.52, 0.75, HAGI_LEAF),
        one(Shape::Pointed, [-0.44, 0.24], -0.05, 0.5, 0.7),
        one(Shape::Pointed, [-0.44, 0.24], 0.25, 0.5, 0.7),
        one(Shape::Pointed, [-0.2, 0.36], 0.0, 0.52, 0.7),
        one(Shape::Pointed, [-0.2, 0.36], 0.3, 0.52, 0.7),
        one(Shape::Pointed, [0.06, 0.4], 0.08, 0.5, 0.7),
        one(Shape::Pointed, [0.06, 0.4], 0.38, 0.5, 0.7),
        one(Shape::Pointed, [0.32, 0.36], 0.18, 0.46, 0.7),
        one(Shape::Pointed, [0.32, 0.36], 0.46, 0.46, 0.7),
        one(Shape::Pointed, [0.56, 0.26], 0.26, 0.42, 0.7),
        one(Shape::Pointed, [0.56, 0.26], 0.52, 0.42, 0.7),
        one(Shape::Pointed, [-0.2, 0.2], 0.62, 0.42, 0.7),
        one(Shape::Pointed, [0.1, 0.22], 0.58, 0.4, 0.7),
    ],
};

const RYU_CATALOGUE: &Rig = flower(3, 1);
const RYU_LEAF: Palette = colours(RYU_CATALOGUE, 0);
const RYU_GLINT: Palette = colours(RYU_CATALOGUE, 10);

/// Le bacche di ofiopogon: tre fili d'erba larghi e tre bacche grandi invece di cinque.
static RYU_NO_TAMA: Rig = Rig {
    palette: RYU_CATALOGUE.palette,
    whorls: &[
        painted(Shape::Leaf, [0.0, -0.95], -0.12, 1.6, 0.24, RYU_LEAF),
        painted(Shape::Leaf, [0.0, -0.95], 0.0, 1.85, 0.24, RYU_LEAF),
        painted(Shape::Leaf, [0.0, -0.95], 0.12, 1.6, 0.24, RYU_LEAF),
        one(Shape::Dot, [-0.3, 0.26], 0.0, 0.36, 1.0),
        one(Shape::Dot, [0.32, 0.1], 0.0, 0.38, 1.0),
        one(Shape::Dot, [-0.02, -0.32], 0.0, 0.38, 1.0),
        dot([-0.42, 0.38], 0.1, RYU_GLINT),
        dot([0.2, 0.22], 0.1, RYU_GLINT),
        dot([-0.14, -0.2], 0.1, RYU_GLINT),
    ],
};

/// I toni del ghiaccio dell'Amiga (`hirahira_assets::amiga::palette::ICE`), dal più chiaro.
const ICE: [Rgb; 3] = [[236, 244, 250], [176, 204, 228], [88, 112, 140]];
/// Il bianco dei cristalli.
const SNOW: Rgb = [255, 255, 255];
const fn flat(colour: Rgb) -> Palette {
    Palette { base: colour, middle: colour, tip: colour }
}

/// Una brina più semplice, che si riduca bene a una cella di 40 pixel: un bocciolo chiuso che
/// punta in alto tra due petali, quello a sinistra nella luce e bianco di brina, quello a destra
/// in ombra con la palla di ghiaccio, e un cristallo grande. Quattro toni piatti, i tre del ghiaccio dell'Amiga e il bianco, senza pennellate né
/// bordo: tutte le parti sono lisce (`Fill::Plain`). A parte le punte del cristallo, nessuna parte è
/// più stretta di 0,22 unità del fiore, cioè 4 pixel nella cella. Non la usa il gioco: è una proposta da confrontare con `FROST`.
#[allow(dead_code, reason = "una proposta: la disegnano amiga_masters e amiga_vector, non il gioco")]
pub(crate) const FROST_SIMPLE: Rig = Rig {
    palette: Palette { base: ICE[2], middle: ICE[1], tip: ICE[0] },
    whorls: &[
        // La palla di ghiaccio alla base, in ombra.
        Whorl::single(Shape::Dot, [0.0, -0.5], 0.0, 0.6, 1.0, Fill::Plain(flat(ICE[2]))),
        // Il bocciolo chiuso, nel tono medio: se ne vede la punta tra i due petali.
        Whorl::single(Shape::Pointed, [0.0, -0.5], 0.0, 1.46, 0.66, Fill::Plain(flat(ICE[1]))),
        // Il petalo a destra, in ombra.
        Whorl::single(Shape::Scale, [0.12, -0.86], 0.06, 1.3, 0.66, Fill::Plain(flat(ICE[2]))),
        // Il petalo a sinistra, nella luce, bianco di brina.
        Whorl::single(Shape::Scale, [-0.12, -0.86], -0.06, 1.3, 0.66, Fill::Plain(flat(ICE[0]))),
        // Un cristallo solo, grande, sul petalo in ombra.
        Whorl::single(Shape::Star, [0.4, -0.32], 0.0, 0.4, 1.0, Fill::Plain(flat(SNOW))),
    ],
};

/// Il rig della brina semplice al posto di ogni fiore: così il renderer la disegna come un fiore.
#[allow(dead_code, reason = "una proposta: la disegnano amiga_masters e amiga_vector, non il gioco")]
pub(crate) const fn frost_simple(_: Blossom) -> &'static Rig {
    &FROST_SIMPLE
}
