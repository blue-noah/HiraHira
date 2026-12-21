//! Draws the menu hanging in front of a paused game, in every season and with a different row
//! chosen, and the scroll halfway through unrolling:
//!
//! - `menu-spring.png`: Blossoms, with three in play;
//! - `menu-spring-pace.png`: Pace, at storm: the › mark is barely sketched;
//! - `menu-summer.png`: Pace, at breeze;
//! - `menu-autumn.png`: Play;
//! - `menu-winter.png`: Ambience, off: the little bird is asleep;
//! - `menu-winter-sound.png`: Sound, off;
//! - `menu-unrolling.png`: the scroll halfway, with the tablet fading out;
//! - `menu-portrait.png` (Blossoms) and `menu-portrait-winter.png` (Ambience, off): on a
//!   phone held upright, 390 × 844 points at 3 pixels per point.
//!
//! And with a test catalogue of two arenas, the Japanese garden and an island in the Mediterranean,
//! the map with the Garden row and the atlas (ADR 0022):
//!
//! - `menu-atlas.png`: Garden, on Japan, in winter;
//! - `menu-atlas-sicily.png`: Garden, moved west onto the island;
//! - `menu-atlas-portrait.png`: Garden, on the phone held upright.
//!
//! And the question before quitting (ADR 0026), asked with Q:
//!
//! - `question-game.png`: during the game, in spring, on "Yes";
//! - `question-menu.png`: in front of the menu, in autumn, on "No";
//! - `question-portrait.png`: during the game, on the phone held upright, in winter.
//!
//! `cargo run --release -p hirahira_render --example menu -- <folder> [width height]`

#[allow(dead_code, reason = "only the automatic player is needed here")]
mod autoplay;

use std::path::{Path, PathBuf};
use std::time::Duration;

use autoplay::player;
use hirahira_game::{Background, Menu, Pace, Press, Question, Session, Settings, TICK};
use hirahira_garden::{ARENAS, Arena, JAPANESE_GARDEN, Place, Season};

/// The test catalogue: the Japanese garden and an island in the Mediterranean with its seasons.
const TWO: &[Arena] = &[
    JAPANESE_GARDEN,
    Arena {
        key: "test-mediterranean",
        name: "Sicily",
        place: Place { longitude: 14.0, latitude: 37.5 },
        ..JAPANESE_GARDEN
    },
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(arguments.first().ok_or("missing folder")?);
    let width = arguments.get(1).map_or(Ok(2400), |value| value.parse())?;
    let height = arguments.get(2).map_or(Ok(1600), |value| value.parse())?;
    std::fs::create_dir_all(&out)?;

    // A game played for a while, then paused: the colour has faded.
    let first = Season::new(0, 0).ok_or("missing Japanese garden")?;
    let mut session = Session::new(Settings::default().rules(), 2026, first)?;
    for tick in 1..=60 * 40 {
        session.advance(TICK, player(&session, tick));
    }
    session.set_paused(true);
    session.advance(Duration::from_secs(1), hirahira_core::Buttons::NONE);

    let blossoms = [Press::Up, Press::Up, Press::Up, Press::Up, Press::Left];
    let storm = [Press::Up, Press::Up, Press::Up, Press::Right, Press::Right];
    let breeze = [Press::Up, Press::Up, Press::Up, Press::Left, Press::Left];
    let quiet = [Press::Up, Press::Up, Press::Left];
    let silent = [Press::Up, Press::Left];
    let wide = (width, height);
    let portrait = (390 * 3, 844 * 3);
    let garden = [Press::Up, Press::Up, Press::Up];
    let west = [Press::Up, Press::Up, Press::Up, Press::Left];
    let japan = |index| Season::new(0, index).ok_or("missing season");
    let (spring, summer, autumn, winter) = (japan(0)?, japan(1)?, japan(2)?, japan(3)?);
    let shots: [Shot; 12] = [
        (spring, "spring", &blossoms, 3.4, wide, ARENAS),
        (spring, "spring-pace", &storm, 3.4, wide, ARENAS),
        (summer, "summer", &breeze, 3.4, wide, ARENAS),
        (autumn, "autumn", &[], 1.9, wide, ARENAS),
        (winter, "winter", &quiet, 3.4, wide, ARENAS),
        (winter, "winter-sound", &silent, 3.4, wide, ARENAS),
        (spring, "unrolling", &[], 0.275, wide, ARENAS),
        (spring, "portrait", &blossoms, 3.4, portrait, ARENAS),
        (winter, "portrait-winter", &quiet, 3.4, portrait, ARENAS),
        (winter, "atlas", &garden, 3.4, wide, TWO),
        (winter, "atlas-sicily", &west, 3.4, wide, TWO),
        (winter, "atlas-portrait", &garden, 3.4, portrait, TWO),
    ];
    for (season, name, presses, seconds, (width, height), arenas) in shots {
        let settings = Settings { pace: Pace::Steady, ..Settings::default() };
        let mut menu = Menu::with_arenas(settings, arenas);
        menu.advance(Duration::from_secs(1));
        for press in presses {
            menu.press(*press);
        }
        if name == "unrolling" {
            menu = Menu::with_arenas(Settings::default(), arenas);
        }
        let mut left = seconds;
        while left > 0.0 {
            menu.advance(Duration::from_secs_f32(left.min(0.05)));
            left -= 0.05;
        }
        let mut scene = session.scene();
        scene.background = Background { season, previous: season, mix: 1.0, tint: season.set().light };
        let pixels =
            hirahira_render::snapshot_with(&scene, None, (menu.view().as_ref(), None, None), width, height)?;
        save(&out.join(format!("menu-{name}.png")), &pixels, width, height)?;
    }

    let questions = [
        (spring, "game", false, &[][..], wide),
        (autumn, "menu", true, &[Press::Down][..], wide),
        (winter, "portrait", false, &[][..], portrait),
    ];
    for (season, name, over_menu, presses, (width, height)) in questions {
        let mut menu = Menu::new(Settings::default());
        menu.advance(Duration::from_secs(2));
        let mut question = Question::default();
        question.ask();
        for press in presses {
            question.press(*press);
        }
        question.advance(Duration::from_secs(1));
        let mut scene = session.scene();
        scene.background = Background { season, previous: season, mix: 1.0, tint: season.set().light };
        let menu = menu.view().filter(|_| over_menu);
        let scrolls = (menu.as_ref(), question.view());
        let pixels = hirahira_render::snapshot_with(
            &scene,
            None,
            (scrolls.0, None, scrolls.1.as_ref()),
            width,
            height,
        )?;
        save(&out.join(format!("question-{name}.png")), &pixels, width, height)?;
    }
    Ok(())
}

/// A shot: the season, the name, the keys pressed, the seconds let pass, the window and the
/// arenas of the catalogue.
type Shot<'a> = (Season, &'a str, &'a [Press], f32, (u32, u32), &'static [Arena]);

fn save(path: &Path, pixels: &[u8], width: u32, height: u32) -> Result<(), Box<dyn std::error::Error>> {
    image::save_buffer(path, pixels, width, height, image::ExtendedColorType::Rgba8)?;
    println!("{}", path.display());
    Ok(())
}
