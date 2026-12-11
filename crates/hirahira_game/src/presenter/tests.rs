use super::*;
use crate::motion::tests::close;
use crate::session::{Session, TICK};
use hirahira_core::{
    AutoRepeat, Blossom, Buttons, Frost, Orientation, Rules, Seasons, Speed, Timing, Varieties,
};

fn rules() -> Rules {
    Rules {
        group_size: 4,
        varieties: Varieties { initial: 1, max: 1, add_one_every_seasons: 0 },
        speed: Speed {
            start_ticks_per_row: 4,
            fastest_ticks_per_row: 1,
            faster_by_ticks: 0,
            every_pieces: 0,
        },
        timing: Timing {
            soft_drop_ticks_per_row: 1,
            lock_delay_ticks: 2,
            max_lock_resets: 2,
            settle_ticks_per_row: 2,
            clear_ticks: 4,
            sweep_ticks: 4,
        },
        auto_repeat: AutoRepeat { delay_ticks: 2, interval_ticks: 1 },
        seasons: Seasons { chains_per_season: 0 },
        frost: Frost { enabled: false, every_pieces: 1, count: 6 },
        scoring: Rules::default().scoring,
    }
}

fn session_with(rules: Rules) -> Session {
    Session::new(rules, 7).unwrap()
}

fn tick(session: &mut Session, buttons: Buttons) {
    session.advance(TICK, buttons);
}

/// Tiene premuti `buttons` finché `done` non è vera.
fn until(session: &mut Session, buttons: Buttons, done: impl Fn(&Session) -> bool) {
    for _ in 0..2_000 {
        if done(session) {
            return;
        }
        tick(session, buttons);
    }
    panic!("la partita non arriva dove serve");
}

fn pair(session: &Session) -> Pair {
    match session.game().phase() {
        Phase::Playing(pair) => pair,
        other => panic!("nessuna coppia in gioco: {other:?}"),
    }
}

fn playing(session: &Session) -> bool {
    matches!(session.game().phase(), Phase::Playing(_))
}

/// Porta la prossima coppia nella colonna, girata `turns` volte, e la lascia cadere.
fn drop_at(session: &mut Session, column: u8, turns: u8) {
    until(session, Buttons::NONE, playing);
    for _ in 0..turns {
        tick(session, Buttons::ROTATE_CLOCKWISE);
        tick(session, Buttons::NONE);
    }
    while pair(session).pivot().column.index() > column {
        tick(session, Buttons::LEFT);
        tick(session, Buttons::NONE);
    }
    until(session, Buttons::SOFT_DROP, |session| session.events().contains(&Event::PairLocked));
}

fn blossom_at(scene: &Scene, x: f32, y: f32) -> Option<Sprite> {
    scene
        .sprites
        .iter()
        .copied()
        .find(|sprite| matches!(sprite.image, Image::Blossom(..)) && close(sprite.x, x) && close(sprite.y, y))
}

fn count(scene: &Scene, image: impl Fn(Image) -> bool) -> usize {
    scene.sprites.iter().filter(|sprite| image(sprite.image)).count()
}

/// Gli ultimi due sprite: il fiore che ruota e quello fisso della coppia.
fn pair_sprites(scene: &Scene) -> (Sprite, Sprite) {
    let [.., satellite, pivot] = scene.sprites[..] else { panic!("la coppia non c'è") };
    (satellite, pivot)
}

fn expected_fall(session: &Session, alpha: f32) -> f32 {
    let progress = session.game().progress();
    (f32::from(progress.elapsed) + alpha) / f32::from(progress.total)
}

#[test]
fn a_new_session_shows_an_empty_spring_garden_and_the_next_pairs() {
    let session = session_with(rules());
    let scene = session.scene();
    let next = session.game().next_pairs();
    assert_eq!(scene.background, Background { season: Season::Spring, previous: Season::Spring, mix: 1.0 });
    assert!(scene.sprites.is_empty());
    assert_eq!(scene.preview, [next[0], next[1]]);
    assert_eq!((scene.score, scene.chain), (0, 0));
}

#[test]
fn the_pair_falls_smoothly_above_its_ghost() {
    let mut session = session_with(rules());
    until(&mut session, Buttons::NONE, playing);
    tick(&mut session, Buttons::NONE);
    let fall = expected_fall(&session, 0.0);
    let (satellite, pivot) = pair_sprites(&session.scene());
    assert!(close(pivot.x, 2.5) && close(pivot.y, 11.5 - fall));
    assert!(close(satellite.x, 2.5) && close(satellite.y, 12.5 - fall));
    assert_eq!(pivot.image, Image::Blossom(Blossom::Sakura, Pose::Idle));

    session.advance(TICK / 2, Buttons::NONE);
    let (_, halfway) = pair_sprites(&session.scene());
    assert!((halfway.y - (11.5 - expected_fall(&session, 0.5))).abs() < 0.01);

    let ghosts: Vec<_> = session
        .scene()
        .sprites
        .into_iter()
        .filter(|sprite| matches!(sprite.image, Image::Ghost(_)))
        .collect();
    assert_eq!(ghosts.len(), 2);
    assert!(close(ghosts[0].y, 0.5) && close(ghosts[1].y, 1.5));
    assert!(ghosts.iter().all(|ghost| close(ghost.x, 2.5) && ghost.image == Image::Ghost(Blossom::Sakura)));
}

#[test]
fn a_ghost_in_the_hidden_row_is_not_drawn() {
    let mut session = session_with(Rules { group_size: 99, ..rules() });
    for _ in 0..5 {
        drop_at(&mut session, 2, 0);
    }
    drop_at(&mut session, 2, 1);
    until(&mut session, Buttons::NONE, playing);
    assert_eq!(count(&session.scene(), |image| matches!(image, Image::Ghost(_))), 1);
}

#[test]
fn a_shift_glides_instead_of_jumping() {
    let mut session = session_with(rules());
    until(&mut session, Buttons::NONE, playing);
    tick(&mut session, Buttons::RIGHT);
    assert_eq!(pair(&session).pivot().column.index(), 3);
    let (_, pivot) = pair_sprites(&session.scene());
    assert!(pivot.x > 2.6 && pivot.x < 3.4, "x = {}", pivot.x);
    for _ in 0..20 {
        tick(&mut session, Buttons::NONE);
    }
    let (_, pivot) = pair_sprites(&session.scene());
    assert!(close(pivot.x, 3.5));
}

#[test]
fn a_rotation_swings_the_satellite_around_the_pivot() {
    let mut session = session_with(rules());
    until(&mut session, Buttons::NONE, playing);
    tick(&mut session, Buttons::ROTATE_CLOCKWISE);
    assert_eq!(pair(&session).orientation(), Orientation::Right);
    let (satellite, pivot) = pair_sprites(&session.scene());
    let (dx, dy) = (satellite.x - pivot.x, satellite.y - pivot.y);
    assert!(close(dx.hypot(dy), 1.0));
    assert!(dx > 0.1 && dy > 0.1, "a metà del giro: ({dx}, {dy})");
    for _ in 0..20 {
        tick(&mut session, Buttons::NONE);
    }
    let (satellite, pivot) = pair_sprites(&session.scene());
    assert!(close(satellite.x - pivot.x, 1.0) && close(satellite.y, pivot.y));
}

#[test]
fn a_landed_pair_bounces_and_grows_a_stem() {
    let mut session = session_with(rules());
    drop_at(&mut session, 2, 0);
    let scene = session.scene();
    for y in [0.5, 1.5] {
        assert_eq!(
            blossom_at(&scene, 2.5, y).unwrap().image,
            Image::Blossom(Blossom::Sakura, Pose::Landing(0))
        );
    }
    let bridge = scene.sprites.iter().find(|sprite| sprite.image == Image::Bridge).unwrap();
    assert!(close(bridge.x, 2.5) && close(bridge.y, 1.0) && close(bridge.rotation, FRAC_PI_2));

    for _ in 0..LANDING_TICKS {
        tick(&mut session, Buttons::NONE);
    }
    let rested = blossom_at(&session.scene(), 2.5, 0.5).unwrap();
    assert_eq!(rested.image, Image::Blossom(Blossom::Sakura, Pose::Idle));
    assert!(!close(rested.rotation, 0.0) && rested.rotation.abs() < 0.1);
}

#[test]
fn side_by_side_blossoms_get_a_horizontal_stem() {
    let mut session = session_with(rules());
    drop_at(&mut session, 2, 1);
    let bridge = session.scene().sprites.into_iter().find(|sprite| sprite.image == Image::Bridge).unwrap();
    assert!(close(bridge.x, 3.0) && close(bridge.y, 0.5) && close(bridge.rotation, 0.0));
}

#[test]
fn a_split_pair_drops_its_loose_blossom_which_bounces_on_landing() {
    let mut session = session_with(Rules { group_size: 5, ..rules() });
    drop_at(&mut session, 2, 0);
    drop_at(&mut session, 2, 1);
    assert_eq!(session.game().phase(), Phase::Settling);
    let loose = blossom_at(&session.scene(), 3.5, 2.5 - expected_fall(&session, 0.0)).unwrap();
    assert_eq!(loose.image, Image::Blossom(Blossom::Sakura, Pose::Idle));
    assert_eq!(
        blossom_at(&session.scene(), 2.5, 2.5).unwrap().image,
        Image::Blossom(Blossom::Sakura, Pose::Landing(0))
    );
    session.advance(TICK / 2, Buttons::NONE);
    assert!(blossom_at(&session.scene(), 3.5, 2.5 - expected_fall(&session, 0.5)).is_some());

    until(&mut session, Buttons::NONE, |session| session.game().phase() != Phase::Settling);
    assert!(matches!(
        blossom_at(&session.scene(), 3.5, 0.5).unwrap().image,
        Image::Blossom(_, Pose::Landing(_))
    ));
}

#[test]
fn blown_blossoms_lean_into_the_wind_and_turn_into_petals() {
    let mut session = session_with(rules());
    drop_at(&mut session, 0, 0);
    drop_at(&mut session, 0, 0);
    until(&mut session, Buttons::NONE, |session| matches!(session.game().phase(), Phase::Clearing(_)));
    tick(&mut session, Buttons::NONE);
    let scene = session.scene();
    let step = expected_fall(&session, 0.0);
    let blown: Vec<_> = scene
        .sprites
        .iter()
        .filter(|sprite| matches!(sprite.image, Image::Blossom(_, Pose::Wind(_))))
        .collect();
    assert_eq!(blown.len(), 4);
    assert!(blown.iter().all(|sprite| close(sprite.x, 0.5 + WIND_DRIFT * step)));
    assert_eq!(count(&scene, |image| image == Image::Bridge), 0);

    until(&mut session, Buttons::NONE, |session| session.game().phase() == Phase::Settling);
    let scene = session.scene();
    assert_eq!(count(&scene, |image| image == Image::Sparkle), 4);
    assert_eq!(count(&scene, |image| matches!(image, Image::Petal(..))), 12);
    assert_eq!(count(&scene, |image| matches!(image, Image::Blossom(..))), 0);
}

#[test]
fn frost_next_to_a_blown_group_melts() {
    let frost = Frost { enabled: true, every_pieces: 1, count: 6 };
    let mut session = session_with(Rules { group_size: 3, frost, ..rules() });
    drop_at(&mut session, 0, 0);
    until(&mut session, Buttons::NONE, playing);
    assert_eq!(count(&session.scene(), |image| image == Image::Frost(FrostPose::Idle)), 6);
    drop_at(&mut session, 1, 0);
    until(&mut session, Buttons::NONE, |session| matches!(session.game().phase(), Phase::Clearing(_)));
    let scene = session.scene();
    assert_eq!(count(&scene, |image| matches!(image, Image::Frost(FrostPose::Melting(_)))), 2);
    assert_eq!(count(&scene, |image| image == Image::Frost(FrostPose::Idle)), 4);
}

#[test]
fn a_full_garden_is_swept_away_into_the_next_season() {
    let mut session = session_with(Rules { group_size: 99, ..rules() });
    until(&mut session, Buttons::SOFT_DROP, |session| session.game().phase() == Phase::Sweeping);
    tick(&mut session, Buttons::NONE);
    let scene = session.scene();
    assert_eq!(count(&scene, |image| matches!(image, Image::Blossom(_, Pose::Wind(_)))), 12);
    assert_eq!(count(&scene, |image| image == Image::Bridge), 0);

    until(&mut session, Buttons::NONE, |session| {
        session.events().iter().any(|event| matches!(event, Event::SeasonChanged { .. }))
    });
    let scene = session.scene();
    assert_eq!(scene.background.season, Season::Summer);
    assert_eq!(scene.background.previous, Season::Spring);
    assert!(close(scene.background.mix, 0.0));
    assert_eq!(count(&scene, |image| image == Image::Sparkle), 12);

    for _ in 0..SEASON_FADE_TICKS {
        tick(&mut session, Buttons::NONE);
    }
    assert!(close(session.scene().background.mix, 1.0));
}
