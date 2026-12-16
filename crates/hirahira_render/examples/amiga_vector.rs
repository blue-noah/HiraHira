//! I fiori dell'Amiga nella loro versione vettoriale, per le tavole di confronto della qualità
//! (`docs/plans/qualita-amiga.md`), e una brina più semplice da provare accanto a quella del gioco.
//!
//! Per ogni fiore delle quattro stagioni del giardino giapponese, per la brina e per la brina
//! semplice ([`amiga::FROST_SIMPLE`]), in tutti i fotogrammi dei modelli (aperto, aperto per 2/3 e per 1/3,
//! bocciolo, girato di 30° e di 60°), scrive in `<uscita>`:
//!
//! - `svg/<gruppo>/<fiore>/<fotogramma>.svg`: i petali del rig come curve di Bézier, nelle pose del
//!   renderer, con la sfumatura base, corpo e punta dello shader, il bordo da acquerello e la luce da
//!   in alto a sinistra. **Le pennellate dello shader del desktop non ci sono**: sono una texture,
//!   e un SVG non la porta. La luce è un bianco trasparente che si somma con `mix-blend-mode:
//!   plus-lighter`, come nello shader; chi non conosce il modo lo stende sopra, appena più tenue.
//! - `png-1024/<gruppo>/<fiore>/<fotogramma>.png`: lo stesso fiore disegnato dal renderer, con le
//!   pennellate, in una tessera di 1024 pixel con l'alfa: il vettoriale reso grande.
//! - `brina-160.png` e `brina-semplice-160.png`: le due brine come i vecchi modelli da 160 pixel
//!   di `assets/art/amiga`, in tessere di 160 pixel con l'alfa, aperte.
//! - `index.json`: una voce per fiore e fotogramma, con la stagione, il posto, il nome, il rig
//!   (`catalogo`, `amiga` o `brina`) e i percorsi.
//!
//! La geometria è quella dei vecchi modelli di 160 pixel dell'esempio `amiga`, che ora disegna
//! modelli tondi da 1280 e stringe riducendo: la tessera è di 160 unità,
//! il fiore sta al centro, stretto di 15/16 in orizzontale nelle sue unità, prima di girare, e
//! lascia il posto al contorno. Per i fiori che l'Amiga semplifica ([`amiga::small`]) ci sono
//! tutti e due i rig: quello del catalogo, del desktop, e quello dell'Amiga.
//!
//! `cargo run --release -p hirahira_render --example amiga_vector -- <uscita>`

#[path = "amiga_masters.rs"]
#[allow(dead_code, reason = "dei modelli serve solo il disegno delle tessere")]
mod masters;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use hirahira_core::Variety;
use hirahira_game::{Bloom, Image};
use hirahira_garden::{Blossom, Fill, Palette, Rgb, Rig, Season, Segment};
use hirahira_render::{Affine, Look, Rigs};

use masters::{FRAMES, Frame, Tile, amiga};

/// Il lato della tessera, in unità dell'SVG: quello dei modelli di `assets/art/amiga`.
const TILE: f32 = 160.0;
/// Il lato della tessera disegnata dal renderer per riferimento.
const LARGE: u32 = 1024;
/// Il raggio del fiore nella tessera: `FLOWER_RADIUS` del renderer per la tessera, con il posto
/// per il contorno.
const RADIUS: f32 = 0.47 * TILE * amiga::ROOM;
/// I nomi dei fotogrammi, nell'ordine di [`FRAMES`].
const FRAME_NAMES: [&str; 6] = ["aperto", "aperto-2-3", "aperto-1-3", "bocciolo", "girato-30", "girato-60"];

/// Dallo shader dei petali (`petal.wgsl`): dove la sfumatura passa dalla base al corpo, la luce da
/// in alto a sinistra e il bordo da acquerello.
const MIDDLE: f32 = 0.45;
const HIGHLIGHT: f32 = 0.16;
/// Il bordo che si scurisce verso la base, in tre fasce dall'esterno: metà larghezza in unità del
/// petalo e opacità. Approssimano la fascia tenue (0,28 che si spegne in 0,08) e la riga scura
/// (0,65 fino a 0,014, spenta a 0,035): mescolate una sull'altra danno 0,24 a 0,02 e 0,65 sull'orlo.
const RIM: [(f32, f32); 3] = [(0.08, 0.044), (0.04, 0.2), (0.0245, 0.542)];

/// Un fiore da esportare: dove va, con che rig e con quali colori dei petali.
struct Entry {
    group: String,
    slug: String,
    season: String,
    slot: Option<usize>,
    name: String,
    kind: &'static str,
    rig: &'static Rig,
    petals: Palette,
    /// Come lo disegna il renderer: l'immagine e i rig che le danno forma.
    image: Image,
    rigs: Rigs,
    season_value: Season,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("manca la cartella")?);
    std::fs::create_dir_all(&out)?;
    let entries = entries();
    let mut index = String::from(
        "{\n  \"nota\": \"Rig del renderer in SVG, nella geometria dei modelli di 160 pixel (stretti di \
         15/16, col posto per il contorno). Ci sono la sfumatura base/corpo/punta, il bordo da acquerello \
         e la luce da in alto a sinistra (mix-blend-mode plus-lighter). Non ci sono le pennellate dello \
         shader del desktop, che sono una texture: le ha solo png_1024, disegnato dal renderer.\",\n  \
         \"voci\": [\n",
    );
    let mut first = true;
    for entry in &entries {
        for (frame, frame_name) in FRAMES.iter().zip(FRAME_NAMES) {
            let svg_path = format!("svg/{}/{}/{frame_name}.svg", entry.group, entry.slug);
            let png_path = format!("png-1024/{}/{}/{frame_name}.png", entry.group, entry.slug);
            write_file(&out.join(&svg_path), svg(entry, *frame, frame_name).as_bytes())?;
            if !first {
                index.push_str(",\n");
            }
            first = false;
            let slot = entry.slot.map_or_else(|| "null".to_owned(), |slot| slot.to_string());
            write!(
                index,
                "    {{\"stagione\": \"{}\", \"posto\": {slot}, \"fiore\": \"{}\", \"rig\": \"{}\", \
                 \"fotogramma\": \"{frame_name}\", \"svg\": \"{svg_path}\", \"png_1024\": \"{png_path}\"}}",
                entry.season, entry.name, entry.kind
            )?;
        }
    }
    index.push_str("\n  ]\n}\n");
    write_file(&out.join("index.json"), index.as_bytes())?;
    render_large(&out, &entries)?;
    render_small(&out)?;
    Ok(())
}

/// I fiori da esportare: per ogni stagione i sei del catalogo, poi quelli che l'Amiga semplifica,
/// poi la brina e la brina semplice.
fn entries() -> Vec<Entry> {
    let mut entries = Vec::new();
    let seasons: Vec<Season> = Season::all().filter(|season| season.arena_index() == 0).collect();
    for season in &seasons {
        let season_name = season.set().name.to_lowercase();
        for (slot, variety) in Variety::ALL.into_iter().enumerate() {
            let blossom = Blossom::new(*season, variety);
            let name = blossom.flower().name.to_owned();
            let kinds: [(&'static str, Rigs); 2] =
                [("catalogo", hirahira_render::catalogue), ("amiga", amiga::small)];
            for (kind, rigs) in kinds {
                let rig = rigs(blossom);
                if kind == "amiga" && core::ptr::eq::<Rig>(rig, hirahira_render::catalogue(blossom)) {
                    continue;
                }
                let suffix = if kind == "amiga" { "-amiga" } else { "" };
                entries.push(Entry {
                    group: season_name.clone(),
                    slug: format!("{slot}-{}{suffix}", slug(&name)),
                    season: season_name.clone(),
                    slot: Some(slot),
                    name: name.clone(),
                    kind,
                    rig,
                    petals: rig.palette,
                    image: Image::Blossom(variety),
                    rigs,
                    season_value: *season,
                });
            }
        }
    }
    let first = seasons[0];
    let Look::Rig(frost, palette) = hirahira_render::look(Image::Frost, first, hirahira_render::catalogue)
    else {
        unreachable!("la brina è un rig");
    };
    entries.push(Entry {
        group: "brina".to_owned(),
        slug: "brina".to_owned(),
        season: "tutte".to_owned(),
        slot: None,
        name: "brina".to_owned(),
        kind: "brina",
        rig: frost,
        petals: palette,
        image: Image::Frost,
        rigs: hirahira_render::catalogue,
        season_value: first,
    });
    entries.push(Entry {
        group: "brina".to_owned(),
        slug: "brina-semplice".to_owned(),
        season: "tutte".to_owned(),
        slot: None,
        name: "brina semplice".to_owned(),
        kind: "brina",
        rig: &amiga::FROST_SIMPLE,
        petals: amiga::FROST_SIMPLE.palette,
        image: Image::Blossom(Variety::First),
        rigs: amiga::frost_simple,
        season_value: first,
    });
    entries
}

/// Il nome senza accenti e senza spazi, per i percorsi.
fn slug(name: &str) -> String {
    name.chars()
        .map(|letter| match letter {
            'ā' => 'a',
            'ē' => 'e',
            'ī' => 'i',
            'ō' => 'o',
            'ū' => 'u',
            ' ' => '-',
            other => other,
        })
        .collect()
}

/// Dalle unità del fiore a quelle della tessera, per il fotogramma: stretto di 15/16, girato, poi
/// grande [`RADIUS`] con y verso il basso, al centro della tessera. Come lo sprite dell'esempio
/// `amiga`: la stretta viene prima della rotazione.
fn tile_transform(frame: Frame) -> Affine {
    Affine::translation(TILE / 2.0, TILE / 2.0)
        .then(Affine::scale(RADIUS, -RADIUS))
        .then(Affine::rotation(-frame.turn.to_radians()))
        .then(Affine::scale(amiga::PAL_SQUEEZE, 1.0))
}

/// L'SVG di un fiore in un fotogramma.
fn svg(entry: &Entry, frame: Frame, frame_name: &str) -> String {
    let tile = tile_transform(frame);
    let mut defs = String::new();
    let mut body = String::new();
    // La luce da in alto a sinistra, nelle unità della tessera: 0 dove `toward` vale -0,99, il
    // massimo dove vale 1,41, lungo la diagonale. È un bianco trasparente: sommato con
    // `plus-lighter` aggiunge al colore proprio la luce dello shader; chi non conosce il modo lo
    // stende sopra, e il fiore schiarisce appena meno.
    let at = |toward: f32| TILE / 2.0 - RADIUS * toward / core::f32::consts::SQRT_2;
    let _ = writeln!(
        defs,
        "<linearGradient id=\"luce\" gradientUnits=\"userSpaceOnUse\" x1=\"{0:.3}\" y1=\"{0:.3}\" \
         x2=\"{1:.3}\" y2=\"{1:.3}\"><stop offset=\"0\" stop-color=\"#fff\" stop-opacity=\"0\"/>\
         <stop offset=\"1\" stop-color=\"#fff\" stop-opacity=\"{HIGHLIGHT}\"/></linearGradient>",
        at(-0.99),
        at(1.41)
    );
    let bloom = Bloom { open: frame.open, ..Bloom::OPEN };
    for (number, placed) in hirahira_render::petals(entry.rig, bloom).enumerate() {
        if placed.opacity <= 0.0 {
            continue;
        }
        let (palette, rim) = match placed.fill {
            Fill::Petal => (entry.petals, true),
            Fill::Painted(palette) => (palette, true),
            Fill::Plain(palette) => (palette, false),
        };
        let outline = placed.shape.outline();
        let transform = tile.then(placed.transform);
        let matrix = format!(
            "matrix({:.5} {:.5} {:.5} {:.5} {:.4} {:.4})",
            transform.x_axis[0],
            transform.x_axis[1],
            transform.y_axis[0],
            transform.y_axis[1],
            transform.origin[0],
            transform.origin[1]
        );
        let path = path(outline.start, outline.segments);
        let (low, high) = outline.gradient;
        let _ = write!(
            defs,
            "<linearGradient id=\"g{number}\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"{low}\" x2=\"0\" \
             y2=\"{high}\"><stop offset=\"0\" stop-color=\"{}\"/><stop offset=\"{MIDDLE}\" stop-color=\"{}\"/>\
             <stop offset=\"1\" stop-color=\"{}\"/></linearGradient>\n\
             <clipPath id=\"c{number}\"><path d=\"{path}\" transform=\"{matrix}\"/></clipPath>\n",
            hex(palette.base),
            hex(palette.middle),
            hex(palette.tip),
        );
        let opacity =
            if placed.opacity < 1.0 { format!(" opacity=\"{:.3}\"", placed.opacity) } else { String::new() };
        let _ = writeln!(body, "<g{opacity}>");
        let _ = writeln!(body, "  <path d=\"{path}\" transform=\"{matrix}\" fill=\"url(#g{number})\"/>");
        if rim {
            let _ = write!(
                body,
                "  <g clip-path=\"url(#c{number})\" fill=\"none\" stroke=\"{}\">",
                hex(palette.base)
            );
            for (half, alpha) in RIM {
                let _ = write!(
                    body,
                    "<path d=\"{path}\" transform=\"{matrix}\" stroke-width=\"{}\" stroke-opacity=\"{alpha}\"/>",
                    2.0 * half
                );
            }
            body.push_str("</g>\n");
        }
        let _ = writeln!(
            body,
            "  <g clip-path=\"url(#c{number})\" style=\"mix-blend-mode:plus-lighter\"><rect width=\"{TILE}\" \
             height=\"{TILE}\" fill=\"url(#luce)\"/></g>\n</g>"
        );
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{TILE}\" height=\"{TILE}\" viewBox=\"0 0 {TILE} {TILE}\">\n\
         <title>{} ({}), {frame_name}</title>\n\
         <desc>Rig del renderer di HiraHira nella geometria dei modelli Amiga da 160 pixel. Senza le pennellate \
         dello shader del desktop: sono una texture e non stanno in un SVG.</desc>\n\
         <defs>\n{defs}</defs>\n{body}</svg>\n",
        entry.name, entry.kind
    )
}

/// Il contorno come dati di un percorso SVG, in unità del petalo.
fn path(start: [f32; 2], segments: &[Segment]) -> String {
    let mut data = format!("M{:.4} {:.4}", start[0], start[1]);
    for segment in segments {
        match *segment {
            Segment::Line(end) => {
                let _ = write!(data, "L{:.4} {:.4}", end[0], end[1]);
            }
            Segment::Cubic(first, second, end) => {
                let _ = write!(
                    data,
                    "C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}",
                    first[0], first[1], second[0], second[1], end[0], end[1]
                );
            }
        }
    }
    data.push('Z');
    data
}

fn hex([red, green, blue]: Rgb) -> String {
    format!("#{red:02x}{green:02x}{blue:02x}")
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)?;
    Ok(())
}

/// Ogni fiore in ogni fotogramma, disegnato dal renderer in tessere di [`LARGE`] pixel.
fn render_large(out: &Path, entries: &[Entry]) -> Result<(), Box<dyn std::error::Error>> {
    let window = masters::window(LARGE);
    for entry in entries {
        let tiles: Vec<Tile> = FRAMES
            .iter()
            .map(|frame| Tile { image: entry.image, frame: *frame, column: 0, row: 0 })
            .collect();
        let drawn = masters::draw_at(entry.season_value, entry.rigs, &tiles, window, (LARGE, 1))?;
        for (pixels, frame_name) in drawn.iter().zip(FRAME_NAMES) {
            let path = out.join(format!("png-1024/{}/{}/{frame_name}.png", entry.group, entry.slug));
            save(&path, pixels, LARGE)?;
        }
    }
    Ok(())
}

/// Le due brine aperte come i vecchi modelli di `assets/art/amiga`: tessere di 160 pixel,
/// disegnate a quella misura.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "160")]
fn render_small(out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let side = TILE as u32;
    let window = masters::window(side);
    let season = Season::all().next().ok_or("nessuna stagione")?;
    let open = [Tile { image: Image::Frost, frame: FRAMES[0], column: 0, row: 0 }];
    let frost = masters::draw_at(season, hirahira_render::catalogue, &open, window, (side, 1))?;
    save(&out.join("brina-160.png"), &frost[0], side)?;
    let open = [Tile { image: Image::Blossom(Variety::First), frame: FRAMES[0], column: 0, row: 0 }];
    let simple = masters::draw_at(season, amiga::frost_simple, &open, window, (side, 1))?;
    save(&out.join("brina-semplice-160.png"), &simple[0], side)?;
    Ok(())
}

fn save(path: &Path, pixels: &[u8], side: u32) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    image::save_buffer(path, pixels, side, side, image::ExtendedColorType::Rgba8)?;
    Ok(())
}
