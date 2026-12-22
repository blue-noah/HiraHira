//! The pages: each template filled with the game's data and the site's notes.

use hirahira_core::{COLUMNS, Rules, VISIBLE_ROWS, Variety};
use hirahira_game::stats;
use hirahira_game::{Choice, Pace, Row, Settings};
use hirahira_garden::{ARENAS, Family, Flower, JAPANESE_GARDEN, SeasonSet};

use hirahira_assets::site::slug;

use crate::controls::{self, Control, EVERYWHERE, GAME, MENU, POND};
use crate::notes;
use crate::text::{capitalised, escape, fill, species, words};

/// The addresses of the files the pages link to, each with the fingerprint of its content.
pub trait Addresses {
    /// The address of the file at `path`, relative to the site: `/path?v=…`.
    fn address(&self, path: &str) -> String;
}

/// The stylesheets every page shares: the font and the colours.
pub(crate) const TOKENS: &str = include_str!("../templates/tokens.css");
/// The stylesheet of the content pages: the landing page, the status page and the 404.
pub(crate) const SITE: &str = include_str!("../templates/site.css");
const HEADER: &str = include_str!("../templates/header.html");
const FOOTER: &str = include_str!("../templates/footer.html");
/// The cross-document view transition, inline in every page's `<head>`.
pub(crate) const VIEW_TRANSITION: &str = include_str!("../templates/view-transition.html");

/// The stylesheet with every line indented for the `<style>` element of the page.
pub(crate) fn style(sheets: &[&str]) -> String {
    sheets
        .iter()
        .flat_map(|sheet| sheet.lines())
        .map(|line| if line.is_empty() { String::new() } else { format!("    {line}") })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The font and the colours, with the font's address.
fn tokens(addresses: &impl Addresses) -> String {
    fill(TOKENS, &[("font", &addresses.address(FONT))])
}

/// The font of the headings.
pub const FONT: &str = "fonts/eb-garamond-latin.woff2";
/// The image shared on social networks.
pub const OG_IMAGE: &str = "img/og-image.jpg";
/// The title pond, at two widths.
pub const POND_IMAGES: [&str; 2] = ["img/pond-480.webp", "img/pond.webp"];
/// The script of the anonymous statistics (ADR 0034), the same on both sites.
pub const STATS: &str = "stats.js";

/// A list of texts as a JSON array, for the script: the lists have only plain words.
fn json_list<'a>(items: impl IntoIterator<Item = &'a str>) -> String {
    let quoted: Vec<String> =
        items.into_iter().map(|item| format!("\"{}\"", item.replace('"', "\\\""))).collect();
    format!("[{}]", quoted.join(","))
}

/// The script of the anonymous statistics (ADR 0034), with the game's own lists and limits: the
/// page sends exactly what the game and the endpoint expect.
#[must_use]
pub fn stats_script() -> String {
    let number = |value: u16| value.to_string();
    fill(
        include_str!("../templates/stats.js"),
        &[
            ("schema", &stats::SCHEMA.to_string()),
            ("version", env!("CARGO_PKG_VERSION")),
            ("unknown", stats::UNKNOWN),
            ("most_minutes", &number(stats::MOST_MINUTES)),
            ("most_seasons", &number(stats::MOST_SEASONS.into())),
            ("most_major", &number(stats::MOST_MAJOR)),
            ("arch_length", &stats::ARCH_LENGTH.to_string()),
            ("score_bands", &json_list(stats::SCORE_BANDS)),
            ("fps_bands", &json_list(stats::FPS_BANDS)),
            ("screen_bands", &json_list(stats::SCREEN_BANDS)),
            ("gpu_vendors", &json_list(stats::GPU_VENDORS)),
            ("browsers", &json_list(stats::BROWSERS)),
            ("systems", &json_list(stats::SYSTEMS)),
            ("fields", &json_list(stats::FIELDS.map(|(key, _)| key))),
        ],
    )
}

/// The fields of the statistics, as the items of a list: each with what it says.
fn statistics_fields() -> String {
    stats::FIELDS
        .iter()
        .skip(1)
        .map(|(key, what)| format!("          <li><code>{key}</code>: {}</li>", escape(what)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The seasons on the site: those of the Japanese garden, the arena the site presents.
fn seasons() -> &'static [SeasonSet] {
    JAPANESE_GARDEN.seasons
}

/// The capture of a season, at 480 and at 960 pixels wide.
#[must_use]
pub fn season_images(season: &SeasonSet) -> [String; 2] {
    let name = season.name.to_ascii_lowercase();
    [format!("img/{name}-480.webp"), format!("img/{name}.webp")]
}

/// Every raster file the pages link to, with a fingerprint in its address.
#[must_use]
pub fn linked_files() -> Vec<String> {
    let mut files = vec![FONT.to_owned(), OG_IMAGE.to_owned()];
    files.extend(POND_IMAGES.map(str::to_owned));
    files.extend(seasons().iter().flat_map(season_images));
    files
}

/// The file of a blossom's picture.
#[must_use]
pub fn blossom_file(flower: &Flower) -> String {
    format!("img/flowers/{}.svg", slug(flower.name))
}

/// The blossoms of the site, each with its season.
pub fn blossoms() -> impl Iterator<Item = (&'static SeasonSet, &'static Flower)> {
    seasons().iter().flat_map(|season| season.flowers.iter().map(move |flower| (season, flower)))
}

/// The rows of a table of controls: the action, the keys, then what `other` says, if anything.
fn control_rows(controls: &[Control], other: impl Fn(&Control) -> String) -> String {
    controls
        .iter()
        .map(|control| {
            format!(
                "            <tr><th scope=\"row\">{}</th><td>{}</td><td>{}</td></tr>",
                escape(control.action),
                controls::keys_html(control),
                other(control)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The mouse and the touch screen together, for the pond's table: "Click it, or tap it".
fn pointer(control: &Control) -> String {
    match (control.mouse, control.touch) {
        ("", touch) => touch.to_owned(),
        (mouse, "") => mouse.to_owned(),
        (mouse, touch) => format!("{mouse}, or {}", touch.to_lowercase()),
    }
}

/// What a row of the menu is, what it shows and what a touch on it does.
#[must_use]
pub fn row_cells(row: Row) -> [String; 3] {
    let label = format!("<strong>{}</strong>", row.label());
    let paces = Pace::ALL.len();
    match row {
        Row::Blossoms => [
            format!("{label} in play, from {} (gentle) to {} (demanding)", Settings::FEWEST, Settings::MOST),
            format!(
                "the {} flowers of the season, open if in play, closed buds if not",
                words(u16::from(Settings::MOST))
            ),
            "Tap a flower: it becomes the last in play".into(),
        ],
        Row::Pace => [
            format!(
                "{label}, {} levels from <em>{}</em> to <em>{}</em>",
                words(u16::try_from(paces).unwrap_or(u16::MAX)),
                Pace::ALL[0].name(),
                Pace::ALL[paces - 1].name()
            ),
            format!(
                "a petal falling down a column, and one to {} leaves",
                words(u16::try_from(paces).unwrap_or(u16::MAX))
            ),
            "Tap a leaf".into(),
        ],
        Row::Garden => [
            format!("{label}: the place in the world"),
            "a dotted atlas, with a little flower on the chosen place".into(),
            "Tap a point on the atlas".into(),
        ],
        Row::Ambience => [
            format!("{label} on / off"),
            "a little bird on a branch, asleep when the ambience is off".into(),
            "Tap the bird or the value".into(),
        ],
        Row::Sound => [format!("{label} on / off, like <kbd>M</kbd>"), String::new(), "Tap the value".into()],
        Row::Statistics => [
            format!("{label} on / off, only in the Mac app: off until you turn it on"),
            String::new(),
            "Tap the value".into(),
        ],
        Row::Play => [label, "a pair of blossoms dropping".into(), "Tap the word or the pair".into()],
    }
}

/// The rows of the menu the browser game shows: the Garden row only when there is more than one
/// arena, and never the Statistics row, which is the desktop app's.
#[must_use]
pub fn menu_rows(arenas: usize) -> Vec<Row> {
    Row::ALL
        .into_iter()
        .filter(|row| (*row != Row::Garden || arenas > 1) && *row != Row::Statistics)
        .collect()
}

/// What a choice of the title pond does.
#[must_use]
pub const fn choice_text(choice: Choice) -> &'static str {
    match choice {
        Choice::Play => "starts the game",
        Choice::Settings => "unrolls the menu in front of the pond",
        Choice::Scores => "unrolls the best seasons, one table for each number of blossoms",
        Choice::Quit => "asks before leaving",
    }
}

/// A list in prose: "a, b and c".
fn prose(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The captures of the seasons, with their captions.
fn season_figures(addresses: &impl Addresses) -> String {
    seasons()
        .iter()
        .map(|season| {
            let note = notes::season(season.name).expect("every season has its note");
            let [small, large] = season_images(season).map(|path| addresses.address(&path));
            format!(
                "        <figure class=\"rise\"><img src=\"{large}\" srcset=\"{small} 480w, {large} 960w\" sizes=\"(max-width: 600px) calc(100vw - 2.5rem), (max-width: 1160px) calc(50vw - 2rem), 270px\" width=\"960\" height=\"640\" loading=\"lazy\" alt=\"{}\"><figcaption><strong>{} · <span lang=\"ja\">{}</span> {}</strong>{}</figcaption></figure>",
                escape(note.picture),
                season.name,
                note.kanji,
                note.reading,
                note.caption
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The blossoms of every season: a button for each, which opens its card as a native popover.
fn season_blossoms(addresses: &impl Addresses) -> String {
    seasons()
        .iter()
        .map(|season| {
            let note = notes::season(season.name).expect("every season has its note");
            let cards = season
                .flowers
                .iter()
                .map(|flower| {
                    let about = notes::flower(flower.name).expect("every blossom has its note");
                    let id = format!("blossom-{}", slug(flower.name));
                    let picture = addresses.address(&blossom_file(flower));
                    let name = capitalised(flower.name);
                    format!(
                        "          <li class=\"rise\">
            <button type=\"button\" class=\"blossom\" popovertarget=\"{id}\">
              <img src=\"{picture}\" width=\"88\" height=\"88\" loading=\"lazy\" alt=\"\">
              <span class=\"name\">{name}</span>
              <span class=\"kanji\" lang=\"ja\">{kanji}</span>
            </button>
            <article id=\"{id}\" class=\"blossom-card\" popover aria-labelledby=\"{id}-name\">
              <div class=\"card\">
                <img src=\"{picture}\" width=\"120\" height=\"120\" loading=\"lazy\" alt=\"{alt}\">
                <div>
                  <h4 id=\"{id}-name\">{name} <span class=\"kanji\" lang=\"ja\">{kanji}</span></h4>
                  <p class=\"en\">{common} · {species}</p>
                  <span class=\"bloom\">{months}</span>
                  <p>{about}</p>
                </div>
              </div>
              <button type=\"button\" class=\"close\" popovertarget=\"{id}\" popovertargetaction=\"hide\" aria-label=\"Close {name}\">×</button>
            </article>
          </li>",
                        kanji = about.kanji,
                        alt = escape(about.picture),
                        common = escape(&capitalised(flower.common)),
                        species = species(flower.species),
                        months = about.months,
                        about = about.about
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            format!(
                "      <div class=\"season\" style=\"--tone: var(--color-season-{})\">
        <div class=\"season-head\">
          <h3>{}</h3><span class=\"jp\" lang=\"ja\">{}</span>
          <p>{}</p>
        </div>
        <ul class=\"blossoms\">
{cards}
        </ul>
      </div>",
                season.name.to_ascii_lowercase(),
                season.name,
                note.kanji,
                note.span
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The landing page.
#[must_use]
pub fn index(addresses: &impl Addresses) -> String {
    let rules = Rules::default();
    let per_season = seasons()[0].flowers.len();
    let count = |value: usize| words(u16::try_from(value).unwrap_or(u16::MAX));
    let [hero_small, hero] = season_images(&seasons()[0]).map(|path| addresses.address(&path));
    let [pond_small, pond] = POND_IMAGES.map(|path| addresses.address(path));
    let menu = menu_rows(ARENAS.len())
        .into_iter()
        .map(|row| {
            let [what, shows, touch] = row_cells(row);
            format!("            <tr><th scope=\"row\">{what}</th><td>{shows}</td><td>{touch}</td></tr>")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let menu_keys = MENU
        .iter()
        .map(|control| {
            let action = control.action;
            let lower = action[..1].to_ascii_lowercase() + &action[1..];
            format!("{}: {}", controls::keys_html(control), escape(&lower))
        })
        .collect::<Vec<_>>()
        .join("; ");
    let choices: Vec<String> = Choice::ALL
        .iter()
        .map(|choice| format!("<strong>{}</strong> {}", choice.label(), choice_text(*choice)))
        .collect();
    let families: Vec<String> = Variety::ALL
        .iter()
        .map(|variety| format!("{:?}", Family::of(*variety)).to_ascii_lowercase())
        .collect();
    let screenshots = seasons()
        .iter()
        .map(|season| format!("\"https://hirahira.keepcalm.fun/{}\"", season_images(season)[1]))
        .collect::<Vec<_>>()
        .join(", ");
    let css = style(&[&tokens(addresses), SITE, include_str!("../templates/landing.css")]);
    fill(
        include_str!("../templates/index.html"),
        &[
            ("css", &css),
            ("view_transition", VIEW_TRANSITION),
            ("header", HEADER.trim_end()),
            ("footer", FOOTER.trim_end()),
            ("og_image", &addresses.address(OG_IMAGE)),
            ("font", &addresses.address(FONT)),
            ("hero", &hero),
            ("hero_srcset", &format!("{hero_small} 480w, {hero} 960w")),
            ("hero_sizes", "(max-width: 880px) calc(100vw - 2.5rem), 600px"),
            ("pond", &pond),
            ("pond_srcset", &format!("{pond_small} 480w, {pond} 960w")),
            ("screenshots", &screenshots),
            ("group", &words(u16::from(rules.group_size))),
            ("season_count", &count(seasons().len())),
            ("season_count_title", &capitalised(&count(seasons().len()))),
            ("flower_count", &blossoms().count().to_string()),
            ("per_season", &count(per_season)),
            ("columns", &words(u16::from(COLUMNS))),
            ("rows", &words(u16::from(VISIBLE_ROWS))),
            ("frost_every", &words(rules.frost.every_pieces)),
            ("chains", &words(rules.seasons.chains_per_season)),
            ("points", &rules.scoring.points_per_blossom.to_string()),
            ("game_rows", &control_rows(&[GAME, EVERYWHERE].concat(), |control| control.touch.to_owned())),
            ("pond_rows", &control_rows(&[POND, EVERYWHERE].concat(), pointer)),
            ("menu_rows", &menu),
            ("menu_keys", &format!("In the menu, {menu_keys}.")),
            ("choice_count", &capitalised(&count(Choice::ALL.len()))),
            ("choices", &prose(&choices)),
            ("families", &prose(&families)),
            ("season_figures", &season_figures(addresses)),
            ("season_blossoms", &season_blossoms(addresses)),
            ("statistics_fields", &statistics_fields()),
            ("most_minutes", &stats::MOST_MINUTES.to_string()),
        ],
    )
}

/// The Web Platform Status page.
#[must_use]
pub fn status(addresses: &impl Addresses) -> String {
    let css = style(&[&tokens(addresses), SITE, include_str!("../templates/status.css")]);
    fill(
        include_str!("../templates/status.html"),
        &[
            ("css", &css),
            ("view_transition", VIEW_TRANSITION),
            ("header", HEADER.trim_end()),
            ("footer", FOOTER.trim_end()),
            ("rows", &crate::status::rows()),
        ],
    )
}

/// The page for any path that leads nowhere, served with status 404.
#[must_use]
pub fn not_found(addresses: &impl Addresses) -> String {
    let css = style(&[&tokens(addresses), SITE, include_str!("../templates/404.css")]);
    fill(
        include_str!("../templates/404.html"),
        &[
            ("css", &css),
            ("view_transition", VIEW_TRANSITION),
            ("header", HEADER.trim_end()),
            ("footer", FOOTER.trim_end()),
        ],
    )
}

/// The game page.
#[must_use]
pub fn play(addresses: &impl Addresses) -> String {
    let (gestures, label) = controls::gestures(GAME);
    let hint = format!(
        "Pond: {} · Game: {} · {}",
        controls::hint(POND),
        controls::hint(GAME),
        controls::hint(EVERYWHERE)
    );
    let css = style(&[&tokens(addresses), include_str!("../templates/play.css")]);
    fill(
        include_str!("../templates/play.html"),
        &[
            ("css", &css),
            ("view_transition", VIEW_TRANSITION),
            ("hint", &hint),
            ("gestures", &gestures),
            ("gestures_label", &label),
            ("stats", &addresses.address(STATS)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Addresses without fingerprints, to read the pages in the tests.
    struct Plain;

    impl Addresses for Plain {
        fn address(&self, path: &str) -> String {
            format!("/{path}")
        }
    }

    #[test]
    fn the_landing_page_lists_every_blossom_with_its_picture_and_words() {
        let page = index(&Plain);
        for (_, flower) in blossoms() {
            let note = notes::flower(flower.name).unwrap();
            assert!(page.contains(&format!("src=\"/{}\"", blossom_file(flower))), "{}", flower.name);
            assert!(page.contains(note.kanji) && page.contains(&capitalised(flower.name)), "{}", flower.name);
        }
        assert_eq!(page.matches("class=\"blossom\" popovertarget=").count(), 24);
        assert_eq!(page.matches("class=\"blossom-card\" popover ").count(), 24);
    }

    #[test]
    fn the_landing_page_takes_its_numbers_from_the_rules() {
        let page = index(&Plain);
        assert!(page.contains("a field six columns wide and twelve rows tall"));
        assert!(page.contains("After ten clears"));
        assert!(page.contains("Each blossom you clear is worth 10 points"));
        assert!(page.contains("24 real plants seen in Japan, six for each season"));
        assert!(page.contains("yellow, blue, crimson, white, pink and violet"));
        assert!(page.contains("<strong>Play</strong> starts the game, <strong>Settings</strong>"));
        assert!(page.contains("five levels from <em>Breeze</em> to <em>Storm</em>"));
        assert!(page.contains("Four seasons in a Japanese garden"));
    }

    #[test]
    fn the_menu_table_has_the_garden_row_only_with_several_arenas() {
        assert!(!menu_rows(1).contains(&Row::Garden));
        assert!(menu_rows(2).contains(&Row::Garden));
        assert!(row_cells(Row::Garden)[0].contains("<strong>Garden</strong>"));
        assert!(!index(&Plain).contains("<strong>Garden</strong>"), "one arena today");
    }

    #[test]
    fn the_statistics_script_and_the_endpoint_share_the_games_lists() {
        let script = stats_script();
        let endpoint = include_str!("../../../web/cloudflare/functions/api/stats.js");
        let lists = [
            ("SCORE_BANDS", json_list(stats::SCORE_BANDS)),
            ("FPS_BANDS", json_list(stats::FPS_BANDS)),
            ("SCREEN_BANDS", json_list(stats::SCREEN_BANDS)),
            ("GPU_VENDORS", json_list(stats::GPU_VENDORS)),
            ("BROWSERS", json_list(stats::BROWSERS)),
            ("SYSTEMS", json_list(stats::SYSTEMS)),
            ("FIELDS", json_list(stats::FIELDS.map(|(key, _)| key))),
            ("SCHEMA", stats::SCHEMA.to_string()),
            ("MOST_MINUTES", stats::MOST_MINUTES.to_string()),
            ("MOST_SEASONS", stats::MOST_SEASONS.to_string()),
            ("MOST_MAJOR", stats::MOST_MAJOR.to_string()),
            ("UNKNOWN", format!("\"{}\"", stats::UNKNOWN)),
        ];
        for (name, value) in lists {
            let line = format!("export const {name} = {value};");
            assert!(script.contains(&line), "the script: {line}");
            assert!(endpoint.contains(&line), "the endpoint: {line}");
        }
        assert!(script.contains(&format!("export const VERSION = \"{}\";", env!("CARGO_PKG_VERSION"))));
        assert!(
            endpoint.contains(&format!("{{0,{}}}", stats::ARCH_LENGTH - 1)),
            "the same architecture length"
        );
        assert_eq!(json_list(["a\"b"]), "[\"a\\\"b\"]");
    }

    #[test]
    fn the_landing_page_says_what_the_statistics_send_and_what_they_never_do() {
        let page = index(&Plain);
        for (key, what) in stats::FIELDS.iter().skip(1) {
            assert!(page.contains(&format!("<li><code>{key}</code>: {}</li>", escape(what))), "{key}");
        }
        assert!(page.contains("<section id=\"statistics\">"));
        assert!(page.contains("Do Not Track</em> or <em>Global Privacy Control</em>, nothing is sent"));
        assert!(page.contains("Games longer than 600 minutes count as 600"));
        assert!(page.contains("Your IP address"));
        assert!(page.contains("href=\"/#statistics\""), "the footer leads there");
    }

    #[test]
    fn the_browser_menu_has_no_statistics_row_and_the_game_page_loads_the_script() {
        assert!(!menu_rows(1).contains(&Row::Statistics) && !menu_rows(2).contains(&Row::Statistics));
        assert!(row_cells(Row::Statistics)[0].contains("only in the Mac app"));
        assert!(!index(&Plain).contains("<strong>Statistics</strong> on / off"));
        let page = play(&Plain);
        assert!(page.contains("(await import(\"/stats.js\")).watchGames(window, gpuInfo);"), "{page}");
        assert!(page.contains("gpuInfo = adapter?.info ?? null;"));
    }

    #[test]
    fn every_image_has_its_size_and_its_description() {
        for page in [index(&Plain), play(&Plain), status(&Plain), not_found(&Plain)] {
            for image in page.split("<img ").skip(1) {
                let tag = &image[..image.find('>').unwrap()];
                assert!(tag.contains(" width=\"") && tag.contains(" height=\""), "{tag}");
                assert!(tag.contains(" alt=\""), "{tag}");
            }
        }
    }

    #[test]
    fn the_game_page_tells_the_keys_and_the_gestures() {
        let page = play(&Plain);
        assert!(page.contains("Pond: ↑ ↓ choose · Enter confirm · Game: ← → move"), "{page}");
        assert!(page.contains("M sound · Q quit</div>"));
        assert_eq!(page.matches("<span><svg").count(), 5);
    }

    #[test]
    fn without_webgpu_iphone_and_ipad_players_are_told_to_update_not_to_switch_browser() {
        let page = play(&Plain);
        assert!(page.contains("navigator.maxTouchPoints > 1"));
        assert!(page.contains("which offers WebGPU from iOS and iPadOS 26"));
        assert!(status(&Plain).contains("update to iOS or iPadOS 26 and play in Safari"));
    }

    #[test]
    fn every_page_but_the_game_has_a_skip_link_landmarks_and_one_heading() {
        for page in [index(&Plain), status(&Plain), not_found(&Plain)] {
            assert!(page.contains("<a class=\"skip-link\" href=\"#main\">"));
            assert!(
                page.contains("<header class=\"top\">")
                    && page.contains("<main id=\"main\"")
                    && page.contains("<footer>")
            );
            assert_eq!(page.matches("<h1").count(), 1);
            assert!(page.contains("@view-transition { navigation: auto; }"));
        }
        assert!(status(&Plain).contains("data-check=\"webgpu\""));
        assert!(not_found(&Plain).contains("This path leads to an empty pond"));
    }

    #[test]
    fn lists_in_prose_end_with_and() {
        assert_eq!(prose(&[]), "");
        assert_eq!(prose(&["a".into()]), "a");
        assert_eq!(prose(&["a".into(), "b".into(), "c".into()]), "a, b and c");
    }

    #[test]
    fn every_choice_of_the_pond_says_what_it_does() {
        for choice in Choice::ALL {
            assert!(!choice_text(choice).is_empty());
        }
    }

    #[test]
    fn the_pointer_column_joins_mouse_and_touch() {
        assert_eq!(pointer(&POND[0]), "Point at it");
        assert_eq!(pointer(&POND[1]), "Click it, or tap it");
        assert_eq!(pointer(&POND[2]), "Click the \u{2039} \u{203a}, or tap them, or swipe sideways");
        assert_eq!(pointer(&POND[3]), "");
        assert_eq!(pointer(&GAME[0]), GAME[0].touch);
    }
}
