//! The Amiga 1200 site, `web/amiga`, published at amiga.hirahira.keepcalm.fun: the landing page of
//! the Amiga version, the page that plays it in Copperline in the browser, and the 404. It shares
//! the main site's font, colours, stylesheet and accessibility floor, and the game's data: the
//! seasons and their blossoms come from the catalogue, the field and the rules from the core, the
//! keys from [`crate::controls::AMIGA`].
//!
//! The disks are built by the CI from the very commit that is published, and `sha256sum` writes
//! their checksums in `disks/SHA256SUMS` next to them: when the generator is given them
//! (`--disks`), the download table carries their sizes and the checksums of that file. The
//! committed pages, written without them, point to that file instead.

use hirahira_core::{COLUMNS, Rules, VISIBLE_ROWS};
use hirahira_garden::{JAPANESE_GARDEN, SeasonSet};

use crate::controls::{AMIGA, ways_html};
use crate::notes;
use crate::pages::{Addresses, FONT};
use crate::text::{capitalised, escape, fill, words};

/// The address of the Amiga site.
pub const ORIGIN: &str = "https://amiga.hirahira.keepcalm.fun";
/// The image shared on social networks.
pub const OG_IMAGE: &str = "img/og-amiga.jpg";
/// The folder of the disks on the published site.
pub const DISKS: &str = "disks";
/// The checksums of the disks, in the format of `sha256sum`, in [`DISKS`].
pub const SUMS: &str = "SHA256SUMS";
/// The player: Copperline's single-file web page with the disks inside, written by the CI.
pub const PLAYER: &str = "/player/hirahira.html";
/// The size of an 880 KiB double-density ADF: 80 cylinders, 2 heads, 11 sectors of 512 bytes.
pub const ADF_BYTES: u64 = 80 * 2 * 11 * 512;

/// What the Amiga game does today, where the pages could go out of date when it changes: the one
/// place to flip when a branch of the Amiga game lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Game {
    /// Paula plays music and effects.
    pub sound: bool,
    /// The game takes the whole machine while playing, and gives it back to the system to read
    /// from disk, at the season change and on exit (ADR 0030); otherwise it plays through the
    /// system, with multitasking on.
    pub bare: bool,
}

/// The Amiga game as the pages describe it.
pub const GAME: Game = Game { sound: true, bare: true };

/// The card about how the game uses the system.
#[must_use]
pub const fn system_card(game: Game) -> &'static str {
    if game.bare {
        "        <div class=\"rise\"><h3>The whole machine</h3><p>While you play, the system stands still and the game \
         drives the copper and the blitter by itself. It gives the machine back to read from disk, at each \
         season change and whenever you quit, so it still starts from the Workbench and leaves cleanly, on \
         Kickstart 3.1 and on AROS alike. <code>HiraHira SYSTEM</code>, from a Shell, keeps the system \
         running all the time.</p></div>"
    } else {
        "        <div class=\"rise\"><h3>The blitter, the friendly way</h3><p>The blitter redraws only the cells that \
         changed, through the system: multitasking stays on, the game exits cleanly, and it runs on Kickstart 3.1 \
         and on AROS alike.</p></div>"
    }
}

/// The card about sound, and what is still to come.
#[must_use]
pub const fn sound_card(game: Game) -> &'static str {
    if game.sound {
        "        <div class=\"rise\"><h3>Paula sound</h3><p>The desktop's music, effects and ambience on Paula's four \
         channels, from disk 1: a theme of its own plays while the game loads, then the season's music takes over. \
         Still to come: the menu; the game starts straight into the season of the Amiga's clock.</p></div>"
    } else {
        "        <div class=\"rise\"><h3>Still to come</h3><p>This first Amiga version has no sound and no menu yet: it \
         starts straight into the season of the Amiga's clock.</p></div>"
    }
}

/// One of the two disks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Disk {
    /// The file name.
    pub file: &'static str,
    /// The `AmigaDOS` volume name.
    pub volume: &'static str,
    /// Its name on the page.
    pub title: &'static str,
    /// What it holds and does, in HTML.
    pub about: &'static str,
}

/// The two disks, as `amiga/Makefile` writes them (ADR 0024).
pub const DISK_SET: [Disk; 2] = [
    Disk {
        file: "hirahira.adf",
        volume: "HiraHira",
        title: "Disk 1, the game",
        about: "Bootable. The game, its sounds and the four seasons' paintings and flowers: it plays alone. Keep it in \
                <code>DF0:</code> while you play, because the game reads the next season from it.",
    },
    Disk {
        file: "hirahira-extra.adf",
        volume: "HiraHiraExtra",
        title: "Disk 2, the extras",
        about: "Optional. Extra animation frames: the falling pair sways and leans as it drifts down, as on the \
                desktop. The game finds it in any drive, <code>DF1:</code> for example, without asking for it; \
                without it, the pair falls straight.",
    },
];

/// A disk as built: its size in bytes and its SHA-256.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    /// The size in bytes.
    pub bytes: u64,
    /// The SHA-256, in hexadecimal.
    pub sha256: String,
}

/// The seasons on the site: those of the Japanese garden, the arena the Amiga version plays in.
fn seasons() -> &'static [SeasonSet] {
    JAPANESE_GARDEN.seasons
}

/// The capture of a season in Copperline, at 480 pixels and at the emulator's 716 × 540.
#[must_use]
pub fn season_images(season: &SeasonSet) -> [String; 2] {
    let name = season.name.to_ascii_lowercase();
    [format!("img/amiga-{name}-480.webp"), format!("img/amiga-{name}.webp")]
}

/// Every raster file the pages link to, with a fingerprint in its address.
#[must_use]
pub fn linked_files() -> Vec<String> {
    let mut files = vec![FONT.to_owned(), OG_IMAGE.to_owned()];
    files.extend(seasons().iter().flat_map(season_images));
    files
}

/// A number with thin groups of three digits: 901 120.
fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(digit);
    }
    out
}

/// The blossoms of a season, in prose: "rengyō (forsythia), …".
fn season_blossoms(season: &SeasonSet) -> String {
    let names: Vec<String> = season
        .flowers
        .iter()
        .map(|flower| format!("{} ({})", capitalised(flower.name), flower.common))
        .collect();
    let (last, rest) = names.split_last().expect("every season has its blossoms");
    format!("{} and {last}", rest.join(", "))
}

/// The captures of the seasons, with their captions.
fn season_figures(addresses: &impl Addresses) -> String {
    seasons()
        .iter()
        .map(|season| {
            let note = notes::season(season.name).expect("every season has its note");
            let [small, large] = season_images(season).map(|path| addresses.address(&path));
            format!(
                "        <figure class=\"rise\"><img src=\"{large}\" srcset=\"{small} 480w, {large} 716w\" sizes=\"(max-width: 600px) calc(100vw - 2.5rem), (max-width: 1160px) calc(50vw - 2rem), 545px\" width=\"716\" height=\"540\" loading=\"lazy\" alt=\"{alt}\"><figcaption><strong>{name} · <span lang=\"ja\">{kanji}</span> {reading}</strong>{blossoms}.</figcaption></figure>",
                alt = escape(&format!(
                    "HiraHira on the Amiga 1200 in {}, captured in Copperline: the field of blossoms on the \
                     season's painting, between the hanging scroll and the wooden ema with the next pairs and \
                     the score.",
                    season.name.to_ascii_lowercase()
                )),
                name = season.name,
                kanji = note.kanji,
                reading = note.reading,
                blossoms = capitalised(&season_blossoms(season)),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The rows of the download table: each disk, its size and, once built, its SHA-256.
fn disk_rows(built: Option<&[Built; 2]>) -> String {
    DISK_SET
        .iter()
        .enumerate()
        .map(|(index, disk)| {
            let (bytes, checksum) = match built {
                Some(built) => {
                    (built[index].bytes, format!("<code class=\"sum\">{}</code>", built[index].sha256))
                }
                None => (ADF_BYTES, format!("in <a href=\"/{DISKS}/{SUMS}\">{SUMS}</a>")),
            };
            format!(
                "        <article class=\"disk rise\">
          <h3>{title}</h3>
          <p>{about}</p>
          <dl>
            <div><dt>File</dt><dd><code>{file}</code></dd></div>
            <div><dt>Volume</dt><dd><code>{volume}:</code></dd></div>
            <div><dt>Size</dt><dd>{size} bytes (880 KiB)</dd></div>
            <div><dt>SHA-256</dt><dd>{checksum}</dd></div>
          </dl>
          <p><a class=\"button small\" href=\"/{DISKS}/{file}\" download>Download {file}</a></p>
        </article>",
                title = disk.title,
                about = disk.about,
                file = disk.file,
                volume = disk.volume,
                size = grouped(bytes),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The SHA-256 of `file` in `sums`, a `SHA256SUMS` file as `sha256sum` writes it: one line per
/// file, the checksum in hexadecimal, two spaces and the name. None if `file` is not there.
#[must_use]
pub fn checksum(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (sum, name) = line.split_once("  ")?;
        let valid = sum.len() == 64 && sum.bytes().all(|digit| digit.is_ascii_hexdigit());
        (name == file && valid).then(|| sum.to_owned())
    })
}

/// The rows of the table of the Amiga's controls.
fn control_rows() -> String {
    AMIGA
        .iter()
        .map(|control| {
            format!(
                "            <tr><th scope=\"row\">{}</th><td>{}</td><td>{}</td></tr>",
                escape(control.action),
                ways_html(control.keys),
                control.joystick
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The stylesheets of the Amiga site's content pages.
fn css(addresses: &impl Addresses, own: &str) -> String {
    crate::pages::style(&[
        &fill(crate::pages::TOKENS, &[("font", &addresses.address(FONT))]),
        crate::pages::SITE,
        include_str!("../templates/amiga/amiga.css"),
        own,
    ])
}

const HEADER: &str = include_str!("../templates/amiga/header.html");
const FOOTER: &str = include_str!("../templates/amiga/footer.html");

/// The landing page of the Amiga version; `built` are the disks, when the generator has them.
#[must_use]
pub fn index(addresses: &impl Addresses, built: Option<&[Built; 2]>) -> String {
    let rules = Rules::default();
    let [hero_small, hero] = season_images(&seasons()[0]).map(|path| addresses.address(&path));
    let screenshots = seasons()
        .iter()
        .map(|season| format!("\"{ORIGIN}/{}\"", season_images(season)[1]))
        .collect::<Vec<_>>()
        .join(", ");
    let blossom_count = seasons().iter().map(|season| season.flowers.len()).sum::<usize>();
    fill(
        include_str!("../templates/amiga/index.html"),
        &[
            ("css", &css(addresses, include_str!("../templates/amiga/landing.css"))),
            ("view_transition", crate::pages::VIEW_TRANSITION),
            ("header", HEADER.trim_end()),
            ("footer", FOOTER.trim_end()),
            ("og_image", &addresses.address(OG_IMAGE)),
            ("font", &addresses.address(FONT)),
            ("hero", &hero),
            ("hero_srcset", &format!("{hero_small} 480w, {hero} 716w")),
            ("hero_sizes", "(max-width: 880px) calc(100vw - 2.5rem), 600px"),
            ("screenshots", &screenshots),
            ("group", &words(u16::from(rules.group_size))),
            ("columns", &words(u16::from(COLUMNS))),
            ("rows", &words(u16::from(VISIBLE_ROWS))),
            ("season_count", &words(u16::try_from(seasons().len()).unwrap_or(u16::MAX))),
            ("blossom_count", &blossom_count.to_string()),
            ("season_figures", &season_figures(addresses)),
            ("disks", &disk_rows(built)),
            ("sums", &format!("/{DISKS}/{SUMS}")),
            ("control_rows", &control_rows()),
            ("system_card", system_card(GAME)),
            ("sound_card", sound_card(GAME)),
        ],
    )
}

/// The page that plays the game in Copperline, in the browser.
#[must_use]
pub fn play(addresses: &impl Addresses) -> String {
    fill(
        include_str!("../templates/amiga/play.html"),
        &[
            ("css", &css(addresses, include_str!("../templates/amiga/play.css"))),
            ("view_transition", crate::pages::VIEW_TRANSITION),
            ("header", HEADER.trim_end()),
            ("footer", FOOTER.trim_end()),
            ("player", PLAYER),
            ("control_rows", &control_rows()),
            ("stats", &addresses.address(crate::pages::STATS)),
        ],
    )
}

/// The page for any path that leads nowhere, served with status 404.
#[must_use]
pub fn not_found(addresses: &impl Addresses) -> String {
    fill(
        include_str!("../templates/amiga/404.html"),
        &[
            ("css", &css(addresses, include_str!("../templates/amiga/404.css"))),
            ("view_transition", crate::pages::VIEW_TRANSITION),
            ("header", HEADER.trim_end()),
            ("footer", FOOTER.trim_end()),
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

    fn built() -> [Built; 2] {
        [
            Built { bytes: ADF_BYTES, sha256: "a".repeat(64) },
            Built { bytes: ADF_BYTES, sha256: "b".repeat(64) },
        ]
    }

    #[test]
    fn the_cards_follow_what_the_game_does() {
        let today = index(&Plain, None);
        assert!(today.contains(system_card(GAME)) && today.contains(sound_card(GAME)));
        let plain = Game { sound: false, bare: false };
        let full = Game { sound: true, bare: true };
        assert!(system_card(plain).contains("multitasking stays on"));
        assert!(
            system_card(full).contains("the system stands still")
                && !system_card(full).contains("multitasking")
        );
        assert!(sound_card(plain).contains("no sound"));
        assert!(sound_card(full).contains("Paula") && !sound_card(full).contains("no sound"));
    }

    #[test]
    fn an_adf_is_880_kib() {
        assert_eq!(ADF_BYTES, 880 * 1024);
        assert_eq!(grouped(ADF_BYTES), "901\u{202f}120");
        assert_eq!(grouped(12), "12");
        assert_eq!(grouped(1_000), "1\u{202f}000");
    }

    #[test]
    fn the_landing_page_offers_both_disks_with_their_checksums_once_built() {
        let page = index(&Plain, Some(&built()));
        for disk in DISK_SET {
            assert!(page.contains(&format!("href=\"/disks/{}\" download", disk.file)), "{}", disk.file);
            assert!(page.contains(&format!("<code>{}:</code>", disk.volume)), "{}", disk.volume);
        }
        assert!(page.contains(&format!("<code class=\"sum\">{}</code>", "a".repeat(64))));
        assert!(page.contains(&format!("<code class=\"sum\">{}</code>", "b".repeat(64))));
        assert_eq!(page.matches("901\u{202f}120 bytes").count(), 2);
    }

    #[test]
    fn without_the_disks_the_checksums_are_in_their_file() {
        let page = index(&Plain, None);
        assert_eq!(page.matches("<dd>in <a href=\"/disks/SHA256SUMS\">SHA256SUMS</a></dd>").count(), 2);
        assert!(!page.contains("class=\"sum\""));
    }

    #[test]
    fn the_checksums_are_read_from_what_sha256sum_writes() {
        let sums = format!("{}  hirahira.adf\n{}  hirahira-extra.adf\n", "a".repeat(64), "B".repeat(64));
        assert_eq!(checksum(&sums, "hirahira.adf"), Some("a".repeat(64)));
        assert_eq!(checksum(&sums, "hirahira-extra.adf"), Some("B".repeat(64)));
        assert_eq!(checksum(&sums, "other.adf"), None);
        assert_eq!(checksum("abc  hirahira.adf\n", "hirahira.adf"), None, "too short");
        assert_eq!(
            checksum(&format!("{}  hirahira.adf", "g".repeat(64)), "hirahira.adf"),
            None,
            "not hexadecimal"
        );
        assert_eq!(checksum("no separator", "hirahira.adf"), None);
    }

    #[test]
    fn the_landing_page_takes_its_words_from_the_game() {
        let page = index(&Plain, None);
        assert!(page.contains("a field six columns wide and twelve rows tall"), "the core's field");
        assert!(page.contains("Rengyō (forsythia), "), "the catalogue's blossoms");
        assert!(page.contains("24 blossoms"));
        assert!(page.contains("<kbd>←</kbd> <kbd>→</kbd>"), "the Amiga's keys");
        assert!(page.contains("The blue button of a CD32 pad"));
        assert!(page.contains("href=\"https://hirahira.keepcalm.fun/\""), "the way back to the main site");
        assert_eq!(page.matches("<figure class=\"rise\"><img").count(), 4, "one capture per season");
    }

    #[test]
    fn kickstart_is_pointed_to_only_at_its_legal_sources() {
        let page = index(&Plain, None);
        let links: Vec<&str> =
            page.split("href=\"").skip(1).map(|rest| &rest[..rest.find('"').unwrap()]).collect();
        for link in links.iter().filter(|link| link.starts_with("http")) {
            assert!(
                [
                    "https://hirahira.keepcalm.fun/",
                    "https://hirahira.keepcalm.fun/#statistics",
                    "https://amiga.hirahira.keepcalm.fun/",
                    "https://www.amigaforever.com/",
                    "https://www.hyperion-entertainment.com/",
                    "https://github.com/CopperlineHQ/Copperline",
                    "https://www.winuae.net/",
                    "https://fs-uae.net/",
                    "https://amiberry.com/",
                    "https://aros.sourceforge.io/",
                ]
                .contains(link),
                "{link}"
            );
        }
        assert!(
            page.contains("https://www.amigaforever.com/")
                && page.contains("https://www.hyperion-entertainment.com/")
        );
    }

    #[test]
    fn every_page_has_a_skip_link_landmarks_one_heading_and_sized_images() {
        for page in [index(&Plain, None), play(&Plain), not_found(&Plain)] {
            assert!(page.contains("<a class=\"skip-link\" href=\"#main\">"));
            assert!(
                page.contains("<header class=\"top\">")
                    && page.contains("<main id=\"main\"")
                    && page.contains("<footer>")
            );
            assert_eq!(page.matches("<h1").count(), 1);
            assert!(page.contains("@view-transition { navigation: auto; }"));
            for image in page.split("<img ").skip(1) {
                let tag = &image[..image.find('>').unwrap()];
                assert!(
                    tag.contains(" width=\"") && tag.contains(" height=\"") && tag.contains(" alt=\""),
                    "{tag}"
                );
            }
        }
    }

    #[test]
    fn the_play_page_frames_the_player_and_tells_the_keys() {
        let page = play(&Plain);
        assert!(page.contains("src=\"/player/hirahira.html\""), "{page}");
        assert!(page.contains("<iframe") && page.contains(" title=\""));
        assert!(page.contains("<kbd>Z</kbd>"));
        assert!(not_found(&Plain).contains("Please insert volume"));
    }
}
