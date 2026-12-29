//! What the website needs from the game (issue #98): `game.json`, with the rules, the seasons and
//! their blossoms, the menu, the keys and the lists of the statistics, and a picture of every blossom
//! as SVG, drawn from its rig. Zola assembles the pages from them (`site/`): the words of the site
//! are there, here is only what the game knows.

pub mod petal;
pub mod svg;

use std::fmt::Write as _;
use std::path::Path;

use hirahira_controls::{Action, Platform, contacts, ways};
use hirahira_core::{COLUMNS, Rules, VISIBLE_ROWS, Variety};
use hirahira_game::{Choice, Pace, Row, Settings, stats};
use hirahira_garden::{ARENAS, Date, Family, Flower, JAPANESE_GARDEN, Rig};

/// The size the blossoms' SVGs declare, in pixels.
pub const BLOSSOM_SIZE: u16 = 240;

/// A JSON value: only what `game.json` needs.
enum Json {
    Number(u32),
    /// A coordinate of a drawing.
    Place(i32),
    Text(String),
    List(Vec<Self>),
    Map(Vec<(String, Self)>),
}

impl Json {
    fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    fn texts<'a>(texts: impl IntoIterator<Item = &'a str>) -> Self {
        Self::List(texts.into_iter().map(Self::text).collect())
    }

    fn map<const N: usize>(entries: [(&str, Self); N]) -> Self {
        Self::Map(entries.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
    }

    /// Whether the value fits on a line of its own: anything but a map, or a list that has one.
    fn flat(&self) -> bool {
        match self {
            Self::Number(_) | Self::Place(_) | Self::Text(_) => true,
            Self::List(items) => items.iter().all(Self::flat),
            Self::Map(_) => false,
        }
    }

    /// Writes the value, its inner lines `depth` steps in.
    fn write(&self, out: &mut String, depth: usize) {
        match self {
            Self::Number(number) => {
                let _ = write!(out, "{number}");
            }
            Self::Place(place) => {
                let _ = write!(out, "{place}");
            }
            Self::Text(text) => quote(text, out),
            Self::List(items) => {
                let mut items = items.iter().map(|item| (None, item));
                write_items(out, ['[', ']'], &mut items, self.flat(), depth);
            }
            Self::Map(entries) => {
                let mut items = entries.iter().map(|(key, value)| (Some(key.as_str()), value));
                write_items(out, ['{', '}'], &mut items, false, depth);
            }
        }
    }
}

/// Writes the items of a list or of a map between `brackets`, on one line or on a line each.
fn write_items<'a>(
    out: &mut String,
    brackets: [char; 2],
    items: &mut dyn Iterator<Item = (Option<&'a str>, &'a Json)>,
    flat: bool,
    depth: usize,
) {
    out.push(brackets[0]);
    for (index, (key, value)) in items.enumerate() {
        if index > 0 {
            out.push_str(if flat { ", " } else { "," });
        }
        if !flat {
            let _ = write!(out, "\n{:1$}", "", (depth + 1) * 2);
        }
        if let Some(key) = key {
            quote(key, out);
            out.push_str(": ");
        }
        value.write(out, depth + 1);
    }
    if !flat {
        let _ = write!(out, "\n{:1$}", "", depth * 2);
    }
    out.push(brackets[1]);
}

/// Writes the text in quotes. The game's texts have no control characters.
fn quote(text: &str, out: &mut String) {
    let _ = write!(out, "\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
}

/// The name of a variant as a key: `RotateClockwise` becomes `rotate_clockwise`.
fn key(variant: impl std::fmt::Debug) -> String {
    let mut out = String::new();
    for character in format!("{variant:?}").chars() {
        if character.is_ascii_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.push(character.to_ascii_lowercase());
    }
    out
}

/// The parts of a botanical name, each with whether it is written in italics: all but the ranks, the
/// hybrid signs, the cultivar names in quotes and the cultivar groups in brackets.
fn species(name: &str) -> Vec<(bool, String)> {
    let rank = |word: &str| matches!(word, "×" | "var." | "subsp." | "f." | "cv.");
    let mut parts: Vec<(bool, String)> = Vec::new();
    // Inside a cultivar name, ‘Somei-yoshino’, or a cultivar group, (Acephala Group).
    let mut cultivar = false;
    for word in name.split(' ') {
        cultivar = cultivar || word.starts_with(['‘', '(']);
        let italic = !cultivar && !rank(word);
        match parts.last_mut() {
            Some((same, text)) if *same == italic => {
                text.push(' ');
                text.push_str(word);
            }
            _ => parts.push((italic, word.to_owned())),
        }
        cultivar = cultivar && !word.ends_with(['’', ')']);
    }
    parts
}

fn flower(flower: &Flower, light: [f32; 3]) -> Json {
    let parts = species(flower.species).into_iter().map(|(italic, text)| {
        Json::List(vec![Json::text(if italic { "italic" } else { "plain" }), Json::Text(text)])
    });
    Json::map([
        ("name", Json::text(flower.name)),
        ("slug", Json::text(slug(flower.name))),
        ("common", Json::text(flower.common)),
        ("species", Json::List(parts.collect())),
        ("drawing", drawing(&flower.rig, light)),
    ])
}

/// How the blossom is drawn: how many pieces from how many outlines, the colours of its petals under
/// the season's light and the outline it uses most, for its page of the atlas (ADR 0051).
fn drawing(rig: &Rig, light: [f32; 3]) -> Json {
    let number = |count: usize| Json::Number(u32::try_from(count).unwrap_or(u32::MAX));
    let shapes = petal::shapes(rig);
    let mut entries = vec![
        ("pieces", number(rig.elements())),
        ("outlines", number(shapes.len())),
        ("curves", number(shapes.iter().map(|shape| petal::curves(shape.outline())).sum())),
    ];
    entries.extend(petal::most_used(rig).into_iter().flat_map(|petal| {
        let places = |points: &[i32]| Json::List(points.iter().copied().map(Json::Place).collect());
        let points = |points: &[[i32; 2]]| Json::List(points.iter().map(|point| places(point)).collect());
        let colours = [rig.palette.base, rig.palette.middle, rig.palette.tip];
        [
            ("used", number(petal.used)),
            ("path", Json::Text(petal.path)),
            ("arms", Json::Text(petal.arms)),
            ("knots", points(&petal.knots)),
            ("handles", points(&petal.handles)),
            ("frame", places(&petal.frame)),
            ("colours", Json::List(colours.map(|colour| Json::Text(svg::lit(colour, light))).into())),
        ]
    }));
    Json::Map(entries.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
}

/// The keys of every action on a platform: each way is a list of keys, by their labels. A way that
/// reads like another, as the keypad's Enter does, is left out, and so is an action without keys.
fn keys(platform: Platform) -> Json {
    let actions = Action::ALL.into_iter().filter_map(|action| {
        let mut labels: Vec<Vec<&str>> = Vec::new();
        for way in ways(platform, action) {
            let way = way.iter().map(|key| key.label()).collect();
            if !labels.contains(&way) {
                labels.push(way);
            }
        }
        (!labels.is_empty()).then(|| (key(action), Json::List(labels.into_iter().map(Json::texts).collect())))
    });
    Json::Map(actions.collect())
}

/// What the joystick does on a platform, in the shape of [`keys`].
fn joystick(platform: Platform) -> Json {
    let actions = Action::ALL.into_iter().filter_map(|action| {
        let ways = contacts(platform, action);
        let labels = ways.iter().map(|way| Json::texts(way.iter().map(|contact| contact.label())));
        (!ways.is_empty()).then(|| (key(action), Json::List(labels.collect())))
    });
    Json::Map(actions.collect())
}

fn rules() -> Json {
    let rules = Rules::default();
    Json::map([
        ("columns", Json::Number(u32::from(COLUMNS))),
        ("rows", Json::Number(u32::from(VISIBLE_ROWS))),
        ("group", Json::Number(u32::from(rules.group_size))),
        ("frost_every", Json::Number(u32::from(rules.frost.every_pieces))),
        ("chains_per_season", Json::Number(u32::from(rules.seasons.chains_per_season))),
        ("points", Json::Number(u32::from(rules.scoring.points_per_blossom))),
        ("fewest_blossoms", Json::Number(u32::from(Settings::FEWEST))),
        ("most_blossoms", Json::Number(u32::from(Settings::MOST))),
    ])
}

fn statistics() -> Json {
    let list = |fields: &[(&str, &str)]| {
        Json::List(fields.iter().map(|(name, what)| Json::texts([*name, *what])).collect())
    };
    Json::map([
        ("schema", Json::Number(u32::from(stats::SCHEMA))),
        ("unknown", Json::text(stats::UNKNOWN)),
        ("most_minutes", Json::Number(u32::from(stats::MOST_MINUTES))),
        ("most_seasons", Json::Number(u32::from(stats::MOST_SEASONS))),
        ("most_major", Json::Number(u32::from(stats::MOST_MAJOR))),
        ("arch_length", Json::Number(u32::try_from(stats::ARCH_LENGTH).unwrap_or(u32::MAX))),
        ("score_bands", Json::texts(stats::SCORE_BANDS)),
        ("fps_bands", Json::texts(stats::FPS_BANDS)),
        ("screen_bands", Json::texts(stats::SCREEN_BANDS)),
        ("gpu_vendors", Json::texts(stats::GPU_VENDORS)),
        ("browsers", Json::texts(stats::BROWSERS)),
        ("systems", Json::texts(stats::SYSTEMS)),
        ("webgpu", Json::texts(stats::WEBGPU)),
        ("fields", list(&stats::FIELDS)),
        ("opening_fields", list(&stats::OPENING_FIELDS)),
    ])
}

/// What the game knows and the site shows, as JSON.
#[must_use]
pub fn game() -> String {
    let labelled =
        |name: String, label: &str| Json::map([("id", Json::Text(name)), ("label", Json::text(label))]);
    let seasons = JAPANESE_GARDEN.seasons.iter().enumerate().map(|(index, season)| {
        let months = (1..=12)
            .filter(|&month| JAPANESE_GARDEN.season_on(Date { year: 2026, month, day: 1 }) == index)
            .map(|month| Json::Number(u32::from(month)));
        Json::map([
            ("name", Json::text(season.name)),
            ("slug", Json::text(slug(season.name))),
            ("months", Json::List(months.collect())),
            ("flowers", Json::List(season.flowers.iter().map(|one| flower(one, season.light)).collect())),
        ])
    });
    let platforms = Platform::ALL.into_iter().map(|platform| (key(platform), keys(platform)));
    let joysticks = [Platform::Amiga, Platform::Msx].map(|platform| (key(platform), joystick(platform)));
    let families = Variety::ALL.iter().map(|variety| Json::Text(key(Family::of(*variety))));
    let game = Json::map([
        ("version", Json::text(env!("CARGO_PKG_VERSION"))),
        ("rules", rules()),
        ("arenas", Json::Number(u32::try_from(ARENAS.len()).unwrap_or(u32::MAX))),
        ("families", Json::List(families.collect())),
        ("seasons", Json::List(seasons.collect())),
        ("paces", Json::texts(Pace::ALL.iter().map(|pace| pace.name()))),
        ("choices", Json::List(Choice::ALL.iter().map(|one| labelled(key(one), one.label())).collect())),
        ("menu", Json::List(Row::ALL.iter().map(|row| labelled(key(row), row.label())).collect())),
        ("keys", Json::Map(platforms.collect())),
        ("joystick", Json::Map(joysticks.into())),
        ("statistics", statistics()),
    ]);
    let mut out = String::new();
    game.write(&mut out, 0);
    out.push('\n');
    out
}

/// Writes `game.json` and `flowers/*.svg` in `out`.
///
/// # Errors
///
/// A file cannot be written.
pub fn build(out: &Path) -> Result<(), String> {
    let folder = out.join("flowers");
    let failed = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    std::fs::create_dir_all(&folder).map_err(|error| failed(&folder, error))?;
    let pictures = JAPANESE_GARDEN.seasons.iter().flat_map(|season| {
        season.flowers.iter().map(|flower| {
            let picture = svg::blossom(&flower.rig, season.light, BLOSSOM_SIZE);
            (folder.join(format!("{}.svg", slug(flower.name))), picture)
        })
    });
    for (path, text) in pictures.chain([(out.join("game.json"), game())]) {
        std::fs::write(&path, text).map_err(|error| failed(&path, error))?;
    }
    Ok(())
}

/// The name as a file name: lower case, without accents, words joined by hyphens. "Ryū no tama"
/// becomes "ryu-no-tama".
#[must_use]
pub fn slug(name: &str) -> String {
    name.chars()
        .map(|character| match character {
            'ā' | 'Ā' => 'a',
            'ē' | 'Ē' => 'e',
            'ī' | 'Ī' => 'i',
            'ō' | 'Ō' => 'o',
            'ū' | 'Ū' => 'u',
            ' ' => '-',
            other => other.to_ascii_lowercase(),
        })
        .collect()
}

/// A number with at most three decimals and no trailing zeros: the coordinates of the SVGs. A
/// negative zero is written as zero.
#[must_use]
pub fn decimal(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    let mut out = String::new();
    let _ = write!(out, "{:.3}", if rounded == 0.0 { 0.0 } else { rounded });
    let trimmed = out.trim_end_matches('0').trim_end_matches('.');
    trimmed.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_escapes_texts_and_keeps_flat_lists_on_a_line() {
        let value = Json::map([
            ("quote", Json::text("a \"b\" \\")),
            ("flat", Json::List(vec![Json::texts(["x", "y"]), Json::Number(3)])),
            ("maps", Json::List(vec![Json::map([("one", Json::Number(1))])])),
        ]);
        let mut out = String::new();
        value.write(&mut out, 0);
        let expected = r#"{
  "quote": "a \"b\" \\",
  "flat": [["x", "y"], 3],
  "maps": [
    {
      "one": 1
    }
  ]
}"#;
        assert_eq!(out, expected);
    }

    #[test]
    fn the_game_has_its_seasons_blossoms_and_keys() {
        let game = game();
        for season in JAPANESE_GARDEN.seasons {
            assert!(game.contains(&format!("\"name\": \"{}\"", season.name)));
            for flower in &season.flowers {
                assert!(game.contains(&format!("\"slug\": \"{}\"", slug(flower.name))));
            }
        }
        assert!(game.contains("\"months\": [1, 2, 12]"), "winter");
        for platform in Platform::ALL {
            assert!(game.contains(&format!("\"{}\": {{", key(platform))));
        }
        assert!(game.contains("\"rotate_clockwise\": [["));
        assert!(game.contains("\"open_menu\": [[\"Both buttons together\"], [\"Play on a CD32 pad\"]]"));
    }

    #[test]
    fn species_are_in_italics_except_ranks_hybrid_signs_and_cultivars() {
        let written = |name| {
            species(name)
                .into_iter()
                .map(|(italic, text)| if italic { format!("<{text}>") } else { text })
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(written("Prunus × yedoensis ‘Somei-yoshino’"), "<Prunus> × <yedoensis> ‘Somei-yoshino’");
        assert_eq!(written("Narcissus tazetta var. chinensis"), "<Narcissus tazetta> var. <chinensis>");
        assert_eq!(written("Brassica oleracea (Acephala Group)"), "<Brassica oleracea> (Acephala Group)");
    }

    #[test]
    fn names_become_file_names() {
        assert_eq!(slug("ryū no tama"), "ryu-no-tama");
        assert_eq!(slug("Hanashōbu"), "hanashobu");
        assert_eq!(slug("Āē Ī"), "ae-i");
    }

    #[test]
    fn decimals_are_short_and_never_negative_zero() {
        assert_eq!(decimal(1.0), "1");
        assert_eq!(decimal(-0.0001), "0");
        assert_eq!(decimal(0.12345), "0.123");
        assert_eq!(decimal(-2.5), "-2.5");
    }
}
