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
//! `cargo run --release -p hirahira_render --example menu -- <cartella> [larghezza altezza]`

#[allow(dead_code, reason = "qui serve solo il giocatore automatico")]
mod autoplay;

use std::path::{Path, PathBuf};
use std::time::Duration;

use autoplay::player;
use hirahira_core::Season;
use hirahira_game::{Background, Menu, Pace, Press, Session, Settings, TICK};
use hirahira_garden::JAPANESE_GARDEN;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(arguments.first().ok_or("manca la cartella")?);
    let width = arguments.get(1).map_or(Ok(2400), |value| value.parse())?;
    let height = arguments.get(2).map_or(Ok(1600), |value| value.parse())?;
    std::fs::create_dir_all(&out)?;

    // Una partita giocata per un po', poi in pausa: il colore si è spento.
    let mut session = Session::new(Settings::default().rules(), 2026)?;
    for tick in 1..=60 * 40 {
        session.advance(TICK, player(&session, tick));
    }
    session.set_paused(true);
    session.advance(Duration::from_secs(1), hirahira_core::Buttons::NONE);

    let spring = [Press::Up, Press::Up, Press::Up, Press::Up, Press::Left];
    let storm = [Press::Up, Press::Up, Press::Up, Press::Right, Press::Right];
    let breeze = [Press::Up, Press::Up, Press::Up, Press::Left, Press::Left];
    let winter = [Press::Up, Press::Up, Press::Left];
    let silent = [Press::Up, Press::Left];
    let wide = (width, height);
    let portrait = (390 * 3, 844 * 3);
    let shots: [Shot; 9] = [
        (Season::Spring, "spring", &spring, 3.4, wide),
        (Season::Spring, "spring-pace", &storm, 3.4, wide),
        (Season::Summer, "summer", &breeze, 3.4, wide),
        (Season::Autumn, "autumn", &[], 1.9, wide),
        (Season::Winter, "winter", &winter, 3.4, wide),
        (Season::Winter, "winter-sound", &silent, 3.4, wide),
        (Season::Spring, "unrolling", &[], 0.275, wide),
        (Season::Spring, "portrait", &spring, 3.4, portrait),
        (Season::Winter, "portrait-winter", &winter, 3.4, portrait),
    ];
    for (season, name, presses, seconds, (width, height)) in shots {
        let mut menu = Menu::new(Settings { pace: Pace::Steady, ..Settings::default() });
        menu.advance(Duration::from_secs(1));
        for press in presses {
            menu.press(*press);
        }
        if name == "unrolling" {
            menu = Menu::new(Settings::default());
        }
        let mut left = seconds;
        while left > 0.0 {
            menu.advance(Duration::from_secs_f32(left.min(0.05)));
            left -= 0.05;
        }
        let mut scene = session.scene();
        scene.background =
            Background { season, previous: season, mix: 1.0, tint: JAPANESE_GARDEN.season(season).light };
        let pixels = hirahira_render::snapshot_with(&scene, menu.view().as_ref(), width, height)?;
        save(&out.join(format!("menu-{name}.png")), &pixels, width, height)?;
    }
    Ok(())
}

/// Una foto: la stagione, il nome, i tasti premuti, i secondi lasciati passare e la finestra.
type Shot<'a> = (Season, &'a str, &'a [Press], f32, (u32, u32));

fn save(path: &Path, pixels: &[u8], width: u32, height: u32) -> Result<(), Box<dyn std::error::Error>> {
    image::save_buffer(path, pixels, width, height, image::ExtendedColorType::Rgba8)?;
    println!("{}", path.display());
    Ok(())
}
