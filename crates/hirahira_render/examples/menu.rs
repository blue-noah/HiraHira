//! Disegna il menu appeso davanti a una partita in pausa, in ogni stagione e con una riga scelta
//! diversa, e il rotolo a metà mentre si srotola:
//!
//! - `menu-spring.png`: Blossoms, con tre in gioco;
//! - `menu-spring-pace.png`: Pace, alla tempesta: il segno › è appena accennato;
//! - `menu-summer.png`: Pace, alla brezza;
//! - `menu-autumn.png`: Play;
//! - `menu-winter.png`: Ambience, spenti: l'uccellino dorme;
//! - `menu-winter-sound.png`: Sound, spento;
//! - `menu-unrolling.png`: il rotolo a metà, con la tavoletta che sta svanendo;
//! - `menu-portrait.png` (Blossoms) e `menu-portrait-winter.png` (Ambience, spenti): su un
//!   telefono in verticale, 390 × 844 punti a 3 pixel per punto.
//!
//! E con un catalogo di prova di due arene, il giardino giapponese e un'isola nel Mediterraneo,
//! la carta con la riga Garden e l'atlante (ADR 0022):
//!
//! - `menu-atlas.png`: Garden, sul Giappone, d'inverno;
//! - `menu-atlas-sicily.png`: Garden, spostato a ovest sull'isola;
//! - `menu-atlas-portrait.png`: Garden, sul telefono in verticale.
//!
//! `cargo run --release -p hirahira_render --example menu -- <cartella> [larghezza altezza]`

#[allow(dead_code, reason = "qui serve solo il giocatore automatico")]
mod autoplay;

use std::path::{Path, PathBuf};
use std::time::Duration;

use autoplay::player;
use hirahira_game::{Background, Menu, Pace, Press, Session, Settings, TICK};
use hirahira_garden::{ARENAS, Arena, JAPANESE_GARDEN, Place, Season};

/// Il catalogo di prova: il giardino giapponese e un'isola nel Mediterraneo con le sue stagioni.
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
    let out = PathBuf::from(arguments.first().ok_or("manca la cartella")?);
    let width = arguments.get(1).map_or(Ok(2400), |value| value.parse())?;
    let height = arguments.get(2).map_or(Ok(1600), |value| value.parse())?;
    std::fs::create_dir_all(&out)?;

    // Una partita giocata per un po', poi in pausa: il colore si è spento.
    let first = Season::new(0, 0).ok_or("manca il giardino giapponese")?;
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
    let japan = |index| Season::new(0, index).ok_or("manca la stagione");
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
        let pixels = hirahira_render::snapshot_with(&scene, menu.view().as_ref(), width, height)?;
        save(&out.join(format!("menu-{name}.png")), &pixels, width, height)?;
    }
    Ok(())
}

/// Una foto: la stagione, il nome, i tasti premuti, i secondi lasciati passare, la finestra e le
/// arene del catalogo.
type Shot<'a> = (Season, &'a str, &'a [Press], f32, (u32, u32), &'static [Arena]);

fn save(path: &Path, pixels: &[u8], width: u32, height: u32) -> Result<(), Box<dyn std::error::Error>> {
    image::save_buffer(path, pixels, width, height, image::ExtendedColorType::Rgba8)?;
    println!("{}", path.display());
    Ok(())
}
