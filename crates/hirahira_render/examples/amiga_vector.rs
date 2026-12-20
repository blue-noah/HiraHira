//! The Amiga's flowers in their vector version, for the quality comparison boards
//! (`docs/plans/amiga-quality.md`), and a simpler frost to try next to the game's.
//!
//! For every flower of the four seasons of the Japanese garden, for the frost and for the simple
//! frost ([`amiga::FROST_SIMPLE`]), in all the masters' frames (open, open by 2/3 and by 1/3, bud,
//! turned by 30° and by 60°), writes into `<out>`:
//!
//! - `svg/<group>/<flower>/<frame>.svg`: the rig's petals as Bézier curves, in the renderer's
//!   poses, with the shader's base, body and tip gradient, the watercolour edge and the light from
//!   the top left. **The brush strokes of the desktop shader are not there**: they are a texture,
//!   and an SVG does not carry it. The light is a transparent white added with `mix-blend-mode:
//!   plus-lighter`, as in the shader; a viewer that does not know the mode lays it on top, a
//!   little fainter.
//! - `png-1024/<group>/<flower>/<frame>.png`: the same flower drawn by the renderer, with the
//!   brush strokes, in a 1024-pixel tile with alpha: the vector version made large.
//! - `frost-160.png` and `frost-simple-160.png`: the two frosts like the old 160-pixel masters of
//!   `assets/art/amiga`, in 160-pixel tiles with alpha, open.
//! - `index.json`: one entry per flower and frame, with the season, the place, the name, the rig
//!   (`catalogue`, `amiga` or `frost`) and the paths.
//!
//! The geometry is that of the old 160-pixel masters of the `amiga` example, which now draws round
//! masters at 1280 and squeezes while reducing: the tile is 160 units, the flower sits in the
//! centre, squeezed by 15/16 horizontally in its own units, before turning, and leaves room for
//! the outline. For the flowers the Amiga simplifies ([`amiga::small`]) there are both rigs: the
//! catalogue's, the desktop's, and the Amiga's.
//!
//! `cargo run --release -p hirahira_render --example amiga_vector -- <out>`

#[path = "amiga_masters.rs"]
#[allow(dead_code, reason = "of the masters only the drawing of the tiles is needed")]
mod masters;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use hirahira_core::Variety;
use hirahira_game::{Bloom, Image};
use hirahira_garden::{Blossom, Fill, Palette, Rgb, Rig, Season, Segment};
use hirahira_render::{Affine, Look, Rigs};

use masters::{FRAMES, Frame, Tile, amiga};

/// The side of the tile, in SVG units: that of the masters in `assets/art/amiga`.
const TILE: f32 = 160.0;
/// The side of the tile drawn by the renderer for reference.
const LARGE: u32 = 1024;
/// The radius of the flower in the tile: the renderer's `FLOWER_RADIUS` for the tile, with room
/// for the outline.
const RADIUS: f32 = 0.47 * TILE * amiga::ROOM;
/// The names of the frames, in the order of [`FRAMES`].
const FRAME_NAMES: [&str; 6] = ["open", "open-2-3", "open-1-3", "bud", "turned-30", "turned-60"];

/// From the petal shader (`petal.wgsl`): where the gradient passes from the base to the body, the
/// light from the top left and the watercolour edge.
const MIDDLE: f32 = 0.45;
const HIGHLIGHT: f32 = 0.16;
/// The edge that darkens towards the base, in three bands from the outside: half width in petal
/// units and opacity. They approximate the faint band (0.28 fading out by 0.08) and the dark line
/// (0.65 up to 0.014, gone by 0.035): blended one over the other they give 0.24 at 0.02 and 0.65
/// on the rim.
const RIM: [(f32, f32); 3] = [(0.08, 0.044), (0.04, 0.2), (0.0245, 0.542)];

/// A flower to export: where it goes, with which rig and with which petal colours.
struct Entry {
    group: String,
    slug: String,
    season: String,
    slot: Option<usize>,
    name: String,
    kind: &'static str,
    rig: &'static Rig,
    petals: Palette,
    /// How the renderer draws it: the image and the rigs that give it its shape.
    image: Image,
    rigs: Rigs,
    season_value: Season,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("missing folder")?);
    std::fs::create_dir_all(&out)?;
    let entries = entries();
    let mut index = String::from(
        "{\n  \"note\": \"The renderer's rigs as SVG, in the geometry of the 160-pixel masters (squeezed by \
         15/16, with room for the outline). They have the base/body/tip gradient, the watercolour edge \
         and the light from the top left (mix-blend-mode plus-lighter). They do not have the brush strokes \
         of the desktop shader, which are a texture: only png_1024, drawn by the renderer, has them.\",\n  \
         \"entries\": [\n",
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
                "    {{\"season\": \"{}\", \"place\": {slot}, \"flower\": \"{}\", \"rig\": \"{}\", \
                 \"frame\": \"{frame_name}\", \"svg\": \"{svg_path}\", \"png_1024\": \"{png_path}\"}}",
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

/// The flowers to export: for every season the six of the catalogue, then those the Amiga
/// simplifies, then the frost and the simple frost.
fn entries() -> Vec<Entry> {
    let mut entries = Vec::new();
    let seasons: Vec<Season> = Season::all().filter(|season| season.arena_index() == 0).collect();
    for season in &seasons {
        let season_name = season.set().name.to_lowercase();
        for (slot, variety) in Variety::ALL.into_iter().enumerate() {
            let blossom = Blossom::new(*season, variety);
            let name = blossom.flower().name.to_owned();
            let kinds: [(&'static str, Rigs); 2] =
                [("catalogue", hirahira_render::catalogue), ("amiga", amiga::small)];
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
        unreachable!("the frost is a rig");
    };
    entries.push(Entry {
        group: "frost".to_owned(),
        slug: "frost".to_owned(),
        season: "all".to_owned(),
        slot: None,
        name: "frost".to_owned(),
        kind: "frost",
        rig: frost,
        petals: palette,
        image: Image::Frost,
        rigs: hirahira_render::catalogue,
        season_value: first,
    });
    entries.push(Entry {
        group: "frost".to_owned(),
        slug: "frost-simple".to_owned(),
        season: "all".to_owned(),
        slot: None,
        name: "simple frost".to_owned(),
        kind: "frost",
        rig: &amiga::FROST_SIMPLE,
        petals: amiga::FROST_SIMPLE.palette,
        image: Image::Blossom(Variety::First),
        rigs: amiga::frost_simple,
        season_value: first,
    });
    entries
}

/// The name without accents and without spaces, for the paths.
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

/// From the flower's units to the tile's, for the frame: squeezed by 15/16, turned, then
/// [`RADIUS`] large with y down, in the centre of the tile. Like the sprite of the `amiga`
/// example: the squeeze comes before the rotation.
fn tile_transform(frame: Frame) -> Affine {
    Affine::translation(TILE / 2.0, TILE / 2.0)
        .then(Affine::scale(RADIUS, -RADIUS))
        .then(Affine::rotation(-frame.turn.to_radians()))
        .then(Affine::scale(masters::PAL_SQUEEZE, 1.0))
}

/// The SVG of a flower in a frame.
fn svg(entry: &Entry, frame: Frame, frame_name: &str) -> String {
    let tile = tile_transform(frame);
    let mut defs = String::new();
    let mut body = String::new();
    // The light from the top left, in tile units: 0 where `toward` is -0.99, the maximum where it
    // is 1.41, along the diagonal. It is a transparent white: added with `plus-lighter` it adds
    // exactly the shader's light to the colour; a viewer that does not know the mode lays it on
    // top, and the flower lightens a little less.
    let at = |toward: f32| TILE / 2.0 - RADIUS * toward / core::f32::consts::SQRT_2;
    let _ = writeln!(
        defs,
        "<linearGradient id=\"light\" gradientUnits=\"userSpaceOnUse\" x1=\"{0:.3}\" y1=\"{0:.3}\" \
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
             height=\"{TILE}\" fill=\"url(#light)\"/></g>\n</g>"
        );
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{TILE}\" height=\"{TILE}\" viewBox=\"0 0 {TILE} {TILE}\">\n\
         <title>{} ({}), {frame_name}</title>\n\
         <desc>HiraHira's renderer rig in the geometry of the 160-pixel Amiga masters. Without the brush \
         strokes of the desktop shader: they are a texture and do not fit in an SVG.</desc>\n\
         <defs>\n{defs}</defs>\n{body}</svg>\n",
        entry.name, entry.kind
    )
}

/// The outline as SVG path data, in petal units.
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

/// Every flower in every frame, drawn by the renderer in tiles of [`LARGE`] pixels.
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

/// The two open frosts like the old masters of `assets/art/amiga`: 160-pixel tiles, drawn at
/// that size.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "160")]
fn render_small(out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let side = TILE as u32;
    let window = masters::window(side);
    let season = Season::all().next().ok_or("no season")?;
    let open = [Tile { image: Image::Frost, frame: FRAMES[0], column: 0, row: 0 }];
    let frost = masters::draw_at(season, hirahira_render::catalogue, &open, window, (side, 1))?;
    save(&out.join("frost-160.png"), &frost[0], side)?;
    let open = [Tile { image: Image::Blossom(Variety::First), frame: FRAMES[0], column: 0, row: 0 }];
    let simple = masters::draw_at(season, amiga::frost_simple, &open, window, (side, 1))?;
    save(&out.join("frost-simple-160.png"), &simple[0], side)?;
    Ok(())
}

fn save(path: &Path, pixels: &[u8], side: u32) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    image::save_buffer(path, pixels, side, side, image::ExtendedColorType::Rgba8)?;
    Ok(())
}
