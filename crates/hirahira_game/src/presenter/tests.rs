use super::*;
use crate::motion::tests::close;
use crate::scene::Tint;
use crate::session::{Session, TICK};
use core::time::Duration;
use hirahira_core::{
    AutoRepeat, Buttons, Frost, Orientation, Rules, Seasons, Speed, Timing, Varieties, Variety,
};

pub(super) fn rules() -> Rules {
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

/// Regole in cui la coppia scende piano: c'è tempo di guardare le molle assestarsi.
fn slow_rules() -> Rules {
    Rules { speed: Speed { start_ticks_per_row: 30, ..rules().speed }, ..rules() }
}

/// La stagione `index` del giardino giapponese: 0 è la primavera, 3 l'inverno.
pub(super) fn japan(index: usize) -> Season {
    Season::new(0, index).unwrap()
}

/// La luce della stagione, dal catalogo.
fn season_tint(season: Season) -> [f32; 3] {
    season.set().light
}

pub(super) fn session_with(rules: Rules) -> Session {
    Session::new(rules, 7, japan(0)).unwrap()
}

pub(super) fn tick(session: &mut Session, buttons: Buttons) {
    session.advance(TICK, buttons);
}

/// Tiene premuti `buttons` finché `done` non è vera.
pub(super) fn until(session: &mut Session, buttons: Buttons, done: impl Fn(&Session) -> bool) {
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
pub(super) fn drop_at(session: &mut Session, column: u8, turns: u8) {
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

fn same(left: [f32; 3], right: [f32; 3]) -> bool {
    left.iter().zip(right).all(|(left, right)| close(*left, right))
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
fn the_garden_shows_the_season_the_game_started_in_moved_on_by_the_seasons_passed() {
    // Comincia d'inverno, come il giardino giapponese a dicembre: al primo cambio torna la
    // primavera, perché l'anno dell'arena ricomincia.
    let mut session = Session::new(Rules { group_size: 99, ..rules() }, 7, japan(3)).unwrap();
    assert_eq!(session.season(), japan(3));
    assert_eq!(session.scene().background.season, japan(3));
    assert!(same(session.scene().background.tint, season_tint(japan(3))));
    for passed in 1..=5 {
        until(&mut session, Buttons::SOFT_DROP, |session| session.game().phase() == Phase::Sweeping);
        until(&mut session, Buttons::NONE, |session| session.events().contains(&Event::SeasonChanged));
        assert_eq!(session.game().seasons_passed(), passed);
        let shown = japan((3 + usize::from(passed)) % 4);
        assert_eq!(session.season(), shown, "dopo {passed} stagioni");
        assert_eq!(session.scene().background.season, shown);
        assert_eq!(session.scene().background.previous, japan((2 + usize::from(passed)) % 4));
    }
}

#[test]
fn a_new_session_shows_an_empty_spring_garden_and_the_next_pairs() {
    let session = session_with(rules());
    let scene = session.scene();
    let next = session.game().next_pairs();
    assert_eq!(
        scene.background,
        Background { season: japan(0), previous: japan(0), mix: 1.0, tint: season_tint(japan(0)) }
    );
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
    assert_eq!(pivot.image, Image::Blossom(Variety::First));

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
    assert!(ghosts.iter().all(|ghost| close(ghost.x, 2.5) && ghost.image == Image::Ghost(Variety::First)));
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
    let mut session = session_with(slow_rules());
    until(&mut session, Buttons::NONE, playing);
    tick(&mut session, Buttons::RIGHT);
    assert_eq!(pair(&session).pivot().column.index(), 3);
    let (_, pivot) = pair_sprites(&session.scene());
    assert!(pivot.x > 2.6 && pivot.x < 3.4, "x = {}", pivot.x);
    for _ in 0..40 {
        tick(&mut session, Buttons::NONE);
    }
    let (_, pivot) = pair_sprites(&session.scene());
    assert!(close(pivot.x, 3.5));
}

#[test]
fn a_rotation_swings_the_satellite_around_the_pivot() {
    let mut session = session_with(slow_rules());
    until(&mut session, Buttons::NONE, playing);
    tick(&mut session, Buttons::ROTATE_CLOCKWISE);
    assert_eq!(pair(&session).orientation(), Orientation::Right);
    let (satellite, pivot) = pair_sprites(&session.scene());
    let (dx, dy) = (satellite.x - pivot.x, satellite.y - pivot.y);
    assert!(close(dx.hypot(dy), 1.0));
    assert!(dx > 0.1 && dy > 0.1, "a metà del giro: ({dx}, {dy})");
    for _ in 0..40 {
        tick(&mut session, Buttons::NONE);
    }
    let (satellite, pivot) = pair_sprites(&session.scene());
    assert!(close(satellite.x - pivot.x, 1.0) && close(satellite.y, pivot.y));
}

/// Il fiore fermo più vicino a questo centro: chi è schiacciato scende un poco.
fn resting_at(scene: &Scene, x: f32, y: f32) -> Sprite {
    scene
        .sprites
        .iter()
        .copied()
        .filter(|sprite| matches!(sprite.image, Image::Blossom(..)) && close(sprite.x, x))
        .find(|sprite| (sprite.y - y).abs() < 0.1)
        .unwrap()
}

#[test]
fn a_landed_pair_squashes_bounces_and_grows_a_stem() {
    let mut session = session_with(slow_rules());
    drop_at(&mut session, 2, 0);
    session.advance(TICK / 2, Buttons::NONE);
    let landed = resting_at(&session.scene(), 2.5, 0.5);
    assert_eq!(landed.image, Image::Blossom(Variety::First));
    assert!(landed.scale_y < landed.scale_x, "schiacciato: {landed:?}");
    assert!(landed.bloom.open < 1.0 && landed.bloom.open >= 0.5, "i petali si chiudono a coppa: {landed:?}");
    assert!(landed.y < 0.5, "la base resta ferma");
    let stem = session.scene().sprites.into_iter().find(|sprite| sprite.image == Image::Bridge).unwrap();
    assert!(close(stem.x, 2.5) && close(stem.y, 1.0) && close(stem.rotation, FRAC_PI_2));
    assert!(stem.scale_x < 0.15, "lo stelo comincia a crescere: {}", stem.scale_x);

    for _ in 0..12 {
        tick(&mut session, Buttons::NONE);
    }
    let stem = session.scene().sprites.into_iter().find(|sprite| sprite.image == Image::Bridge).unwrap();
    assert!(stem.scale_x > 1.0, "lo stelo supera un poco la sua lunghezza: {}", stem.scale_x);

    for _ in 0..u16::try_from(BOUNCE_TICKS).unwrap() {
        tick(&mut session, Buttons::NONE);
    }
    let scene = session.scene();
    let rested = resting_at(&scene, 2.5, 0.5);
    assert!(close(rested.scale_x, rested.scale_y), "a riposo respira e basta");
    assert!(close(rested.bloom.open, 1.0), "e i petali si sono riaperti");
    assert!((rested.scale_x - 1.0).abs() <= 0.025 + 1e-4);
    assert!(!close(rested.rotation, 0.0) && rested.rotation.abs() < 0.1);
    let stem = scene.sprites.into_iter().find(|sprite| sprite.image == Image::Bridge).unwrap();
    assert!(close(stem.scale_x, 1.0));
}

#[test]
fn a_landing_ripples_down_to_the_blossoms_below() {
    let mut session = session_with(Rules { group_size: 99, ..slow_rules() });
    drop_at(&mut session, 2, 0);
    until(&mut session, Buttons::NONE, playing);
    for _ in 0..60 {
        tick(&mut session, Buttons::NONE);
    }
    drop_at(&mut session, 2, 0);
    let squash = |sprite: Sprite| sprite.scale_x / sprite.scale_y;
    let mut lowest = [0.0_f32; 4];
    for _ in 0..12 {
        let scene = session.scene();
        for (row, most) in lowest.iter_mut().enumerate() {
            let y = f32::from(u8::try_from(row).unwrap()) + 0.5;
            *most = most.max(squash(resting_at(&scene, 2.5, y)));
        }
        tick(&mut session, Buttons::NONE);
    }
    assert!(lowest[3] > lowest[1] && lowest[1] > lowest[0], "l'onda si smorza scendendo: {lowest:?}");
    assert!(lowest[0] > 1.01, "arriva fino in fondo: {lowest:?}");
}

#[test]
fn a_new_pair_opens_from_a_bud_with_a_flash_of_light() {
    let mut session = session_with(rules());
    until(&mut session, Buttons::NONE, playing);
    let (satellite, born) = pair_sprites(&session.scene());
    assert!(close(born.scale_x, BUD_SCALE) && close(born.opacity, 0.0));
    assert!(born.light > BIRTH_FLASH);
    assert!(close(born.bloom.open, 0.0) && close(satellite.bloom.open, 0.0), "i petali sono chiusi");
    tick(&mut session, Buttons::LEFT);
    let (_, opening) = pair_sprites(&session.scene());
    assert!(opening.bloom.open > 0.05 && opening.bloom.open < 0.2, "si aprono: {}", opening.bloom.open);
    for _ in 0..15 {
        tick(&mut session, Buttons::LEFT);
    }
    let (_, half) = pair_sprites(&session.scene());
    assert!(half.bloom.open > 0.8 && half.bloom.open < 1.0, "quasi aperti: {}", half.bloom.open);
    for _ in 0..30 {
        tick(&mut session, Buttons::LEFT);
    }
    let (satellite, grown) = pair_sprites(&session.scene());
    assert!(close(grown.scale_x, 1.0) && close(grown.opacity, 1.0));
    assert!(close(grown.bloom.open, 1.0) && close(grown.bloom.peel, 0.0) && grown.bloom.shine.is_none());
    let (pivot_phase, satellite_phase) = (grown.bloom.flutter.unwrap(), satellite.bloom.flutter.unwrap());
    assert!(close(satellite_phase - pivot_phase, SATELLITE_PHASE), "i due fiori fremono sfasati");
    assert!(grown.light >= ACTIVE_LIGHT.0 - 1e-4 && grown.light <= ACTIVE_LIGHT.1 + 1e-4);
    assert!(grown.rotation.abs() <= FALL_SWING + 1e-4);
}

#[test]
fn a_shifting_pair_leans_towards_where_it_goes() {
    let mut session = session_with(rules());
    until(&mut session, Buttons::NONE, playing);
    let still = pair_sprites(&session.scene()).1.rotation;
    tick(&mut session, Buttons::RIGHT);
    tick(&mut session, Buttons::NONE);
    let (_, leaning) = pair_sprites(&session.scene());
    assert!(leaning.rotation < still - 0.1, "si inclina a destra: {} → {}", still, leaning.rotation);
}

#[test]
fn a_turning_pair_grows_a_little_while_it_turns() {
    let mut session = session_with(rules());
    until(&mut session, Buttons::NONE, playing);
    for _ in 0..30 {
        tick(&mut session, Buttons::NONE);
    }
    let before = pair_sprites(&session.scene()).1.scale_x;
    tick(&mut session, Buttons::ROTATE_CLOCKWISE);
    let turning = pair_sprites(&session.scene()).1.scale_x;
    assert!(turning > before + 0.03, "{before} → {turning}");
}

#[test]
fn a_soft_drop_stretches_the_pair_and_leaves_a_fading_trail() {
    let mut session = session_with(slow_rules());
    until(&mut session, Buttons::NONE, playing);
    for _ in 0..30 {
        tick(&mut session, Buttons::NONE);
    }
    let blossoms = |session: &Session| count(&session.scene(), |image| matches!(image, Image::Blossom(..)));
    assert_eq!(blossoms(&session), 2);
    tick(&mut session, Buttons::SOFT_DROP);
    let scene = session.scene();
    assert_eq!(blossoms(&session), 2 + 2 * TRAIL.len());
    let (_, pivot) = pair_sprites(&scene);
    assert!(close(pivot.scale_x, DROP_STRETCH.0) && close(pivot.scale_y, DROP_STRETCH.1));
    let copies: Vec<_> = scene
        .sprites
        .iter()
        .filter(|sprite| matches!(sprite.image, Image::Blossom(..)) && close(sprite.x, pivot.x))
        .collect();
    assert!(copies.windows(2).all(|pair| pair[0].opacity <= pair[1].opacity), "dalla più chiara alla coppia");
    assert!(copies[0].opacity < copies[copies.len() - 1].opacity);
    assert!(copies.iter().all(|copy| copy.y >= pivot.y - 1e-4));
}

#[test]
fn the_ghost_breathes_gently() {
    let mut session = session_with(rules());
    until(&mut session, Buttons::NONE, playing);
    let mut seen = Vec::new();
    for _ in 0..70 {
        tick(&mut session, Buttons::NONE);
        if let Some(ghost) =
            session.scene().sprites.iter().find(|sprite| matches!(sprite.image, Image::Ghost(_)))
        {
            seen.push(ghost.opacity);
        }
    }
    let (low, high) =
        seen.iter().fold((1.0_f32, 0.0_f32), |(low, high), value| (low.min(*value), high.max(*value)));
    assert!(low < 0.75 && low >= GHOST_BREATH.0 - 1e-4 && high > 0.95, "{low}..{high}");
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
    // Due righe in 2 × 2 tick, con la gravità: la ricaduta è provata a fondo in `fall`.
    let loose = blossom_at(&session.scene(), 3.5, 2.5).unwrap();
    assert_eq!(loose.image, Image::Blossom(Variety::First));
    session.advance(TICK / 2, Buttons::NONE);
    let landed = resting_at(&session.scene(), 2.5, 2.5);
    assert!(landed.scale_y < landed.scale_x);
    assert!(blossom_at(&session.scene(), 3.5, 2.5 - crate::motion::gravity(2.0, 0.5 / 4.0)).is_some());

    until(&mut session, Buttons::NONE, |session| session.game().phase() != Phase::Settling);
    session.advance(TICK / 2, Buttons::NONE);
    let loose = resting_at(&session.scene(), 3.5, 0.5);
    assert!(loose.scale_y < loose.scale_x, "anche il fiore sciolto si schiaccia: {loose:?}");
}

/// I fiori sul campo e quelli che volano via, in disegno.
fn blossoms(scene: &Scene) -> Vec<Sprite> {
    scene.sprites.iter().copied().filter(|sprite| matches!(sprite.image, Image::Blossom(_))).collect()
}

#[test]
fn blown_blossoms_charge_then_peel_petal_after_petal_and_keep_flying_after_the_gust() {
    // Una raffica lunga come nelle regole vere: quando finisce, il rimbalzo dell'atterraggio è finito.
    let mut session = session_with(Rules { timing: Timing { clear_ticks: 40, ..rules().timing }, ..rules() });
    drop_at(&mut session, 0, 0);
    drop_at(&mut session, 0, 0);
    until(&mut session, Buttons::NONE, |session| matches!(session.game().phase(), Phase::Clearing(_)));
    until(&mut session, Buttons::NONE, |session| expected_fall(session, 0.0) > CHARGE * 0.8);
    let scene = session.scene();
    let charging: Vec<_> = scene.sprites.iter().filter(|sprite| sprite.light > 0.2).collect();
    assert_eq!(charging.len(), 4, "prima si caricano di luce");
    assert!(charging.iter().all(|sprite| close(sprite.x, 0.5) && sprite.scale_x > 1.0));
    assert!(charging.iter().all(|sprite| sprite.image == Image::Blossom(Variety::First)));
    assert!(charging.iter().all(|sprite| close(sprite.bloom.peel, 0.0) && sprite.bloom.flutter.is_some()));
    assert_eq!(count(&scene, |image| image == Image::Bridge), 0);

    until(&mut session, Buttons::NONE, |session| expected_fall(session, 0.0) > CHARGE);
    let gust = (expected_fall(&session, 0.0) - CHARGE) / (1.0 - CHARGE);
    let blown = blossoms(&session.scene());
    assert_eq!(blown.len(), 4);
    assert!(blown.iter().all(|sprite| close(sprite.x, 0.5)), "il fiore resta, volano i petali");
    assert!(blown.iter().all(|sprite| close(sprite.bloom.peel, Bloom::DETACHED * gust)));
    assert!(blown.iter().all(|sprite| sprite.light < CHARGE_LIGHT), "la luce si spegne in volo");

    // L'ultimo istante della raffica e il primo dopo sono lo stesso disegno.
    until(&mut session, Buttons::NONE, |session| {
        session.game().progress().elapsed + 1 == session.game().progress().total
    });
    let instant = Duration::from_micros(1);
    session.advance(TICK.saturating_sub(instant), Buttons::NONE);
    let before = blossoms(&session.scene());
    session.advance(instant, Buttons::NONE);
    assert_eq!(session.game().phase(), Phase::Settling);
    let after = blossoms(&session.scene());
    assert_eq!(after.len(), before.len());
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(after.image, before.image);
        assert!(close(after.x, before.x) && (after.y - before.y).abs() < 1e-3);
        assert!((after.scale_x - before.scale_x).abs() < 1e-3);
        assert!((after.rotation - before.rotation).abs() < 1e-3);
        assert!((after.bloom.peel - before.bloom.peel).abs() < 1e-3, "{before:?} → {after:?}");
        assert!(close(after.bloom.peel, Bloom::DETACHED) && close(after.light, 0.0));
    }
    let scene = session.scene();
    assert_eq!(
        count(&scene, |image| matches!(image, Image::Petal(..) | Image::Sparkle)),
        0,
        "niente atlante"
    );

    // Il volo finisce la sfoglia allo stesso ritmo della raffica: 40 × 26/36 × 0,55/0,45 tick.
    let peeling = |session: &Session| blossoms(&session.scene()).iter().any(|sprite| sprite.bloom.peel > 0.0);
    let mut flight = 0;
    while peeling(&session) {
        tick(&mut session, Buttons::NONE);
        flight += 1;
    }
    assert_eq!(flight, 36);
}

#[test]
fn every_link_of_a_chain_charges_brighter() {
    let still = Sprite::new(Image::Blossom(Variety::First), 0.5, 0.5);
    let first = blown(still, CHARGE * 0.99, 1);
    let third = blown(still, CHARGE * 0.99, 3);
    assert!(third.light > first.light * 1.4, "{} → {}", first.light, third.light);
    assert!(blown(still, CHARGE * 0.99, 9).light <= 1.0);
    assert!(close(blown(still, 1.0, 3).light, 0.0));
}

#[test]
fn a_blown_blossom_keeps_breathing_swaying_and_quivering_but_loses_its_shine() {
    let still = Sprite {
        scale_x: 1.1,
        scale_y: 0.9,
        rotation: 0.05,
        bloom: Bloom { flutter: Some(3.0), shine: Some(0.5), ..Bloom::OPEN },
        ..Sprite::new(Image::Blossom(Variety::First), 0.5, 0.5)
    };
    let charged = blown(still, CHARGE, 1);
    assert!(close(charged.scale_x, 1.1 * (1.0 + CHARGE_GROWTH)) && close(charged.scale_y, 0.9 * 1.12));
    assert!(close(charged.rotation, 0.05) && charged.bloom.flutter == Some(3.0));
    assert!(charged.bloom.shine.is_none() && close(charged.bloom.peel, 0.0));
    assert!(close(blown(still, 1.0, 1).bloom.peel, Bloom::DETACHED), "a fine raffica ogni petalo è partito");
}

#[test]
fn resting_blossoms_quiver_out_of_step_with_their_neighbours() {
    let mut session = session_with(Rules { group_size: 99, ..rules() });
    drop_at(&mut session, 2, 1);
    until(&mut session, Buttons::NONE, playing);
    let scene = session.scene();
    let (left, right) = (resting_at(&scene, 2.5, 0.5), resting_at(&scene, 3.5, 0.5));
    let (left, right) = (left.bloom.flutter.unwrap(), right.bloom.flutter.unwrap());
    assert!(close(right - left, 1.7), "la fase della cella, come il respiro: {left} {right}");
}

#[test]
fn now_and_then_a_shine_sweeps_across_one_resting_blossom() {
    let mut session = session_with(Rules { group_size: 99, ..rules() });
    drop_at(&mut session, 1, 1);
    drop_at(&mut session, 3, 1);
    until(&mut session, Buttons::NONE, |session| {
        session.presenter().ticks.is_multiple_of(SHINE_EVERY_TICKS) && playing(session)
    });
    let shining = |session: &Session| -> Vec<Sprite> {
        blossoms(&session.scene()).into_iter().filter(|sprite| sprite.bloom.shine.is_some()).collect()
    };
    let start = shining(&session);
    assert_eq!(start.len(), 1, "un fiore alla volta");
    assert!(close(start[0].y, 0.5) && close(start[0].bloom.shine.unwrap(), 0.0));
    session.advance(TICK / 2, Buttons::NONE);
    let moving = shining(&session)[0];
    assert!(close(moving.x, start[0].x));
    assert!(close(moving.bloom.shine.unwrap(), 0.5 / f32::from(SHINE_TICKS)));
    for _ in 0..SHINE_TICKS {
        tick(&mut session, Buttons::NONE);
    }
    assert!(shining(&session).is_empty(), "poi il campo torna quieto");
    let picks: Vec<f32> = (0..8)
        .map(|_| {
            until(&mut session, Buttons::NONE, |session| {
                session.presenter().ticks.is_multiple_of(SHINE_EVERY_TICKS)
            });
            let x = shining(&session).first().map_or(-1.0, |sprite| sprite.x);
            tick(&mut session, Buttons::NONE);
            x
        })
        .collect();
    assert!(picks.iter().any(|x| !close(*x, picks[0])), "ogni volta un fiore diverso: {picks:?}");
}

#[test]
fn an_empty_garden_has_nothing_to_shine_on() {
    let mut session = session_with(slow_rules());
    until(&mut session, Buttons::NONE, |session| session.presenter().ticks == SHINE_EVERY_TICKS);
    assert!(session.presenter().shine.is_none());
}

#[test]
fn a_blown_blossom_in_the_hidden_row_does_not_peel_above_the_garden() {
    let mut session = session_with(Rules { group_size: 99, ..rules() });
    drop_at(&mut session, 2, 1);
    for _ in 0..6 {
        drop_at(&mut session, 2, 0);
    }
    until(&mut session, Buttons::NONE, |session| session.game().phase() == Phase::Sweeping);
    until(&mut session, Buttons::NONE, |session| expected_fall(session, 0.0) > 0.5);
    let top = f32::from(ROWS) - 0.5;
    let scene = session.scene();
    let hidden: Vec<_> = blossoms(&scene).into_iter().filter(|sprite| (sprite.y - top).abs() < 0.1).collect();
    assert_eq!(hidden.len(), 1);
    assert!(close(hidden[0].bloom.peel, 0.0));
    assert!(blossoms(&scene).iter().filter(|sprite| sprite.bloom.peel > 0.0).count() > 10);
}

#[test]
fn frost_bursts_into_petals_and_a_sparkle_when_the_gust_ends() {
    let frost = Frost { enabled: true, every_pieces: 1, count: 6 };
    let mut session = session_with(Rules { group_size: 3, frost, ..rules() });
    drop_at(&mut session, 0, 0);
    drop_at(&mut session, 1, 0);
    until(&mut session, Buttons::NONE, |session| matches!(session.game().phase(), Phase::Clearing(_)));
    until(&mut session, Buttons::NONE, |session| session.game().phase() == Phase::Settling);
    let scene = session.scene();
    assert_eq!(count(&scene, |image| image == Image::Sparkle), 2);
    assert_eq!(count(&scene, |image| matches!(image, Image::Petal(_, Tint::Frost))), 6);
    let flying =
        scene.sprites.iter().filter(|sprite| sprite.image == Image::Frost && sprite.bloom.peel > 0.0);
    let flying: Vec<_> = flying.collect();
    assert_eq!(flying.len(), 2, "le squame di ghiaccio finiscono il volo");
    assert!(flying.iter().all(|sprite| close(sprite.bloom.peel, Bloom::DETACHED)));
}

#[test]
fn every_season_has_its_own_light() {
    let tints: Vec<_> = (0..4).map(japan).map(season_tint).collect();
    assert!(
        tints.iter().enumerate().all(|(i, tint)| tints[i + 1..].iter().all(|other| !same(*other, *tint)))
    );
    assert!(tints.iter().flatten().all(|channel| *channel > 0.75 && *channel <= 1.0));
    let winter = season_tint(japan(3));
    assert!(winter[2] > winter[0], "l'inverno è freddo");
}

#[test]
fn frost_next_to_a_blown_group_melts() {
    let frost = Frost { enabled: true, every_pieces: 1, count: 6 };
    let mut session = session_with(Rules { group_size: 3, frost, ..rules() });
    drop_at(&mut session, 0, 0);
    until(&mut session, Buttons::NONE, playing);
    let frost = |session: &Session| -> Vec<Sprite> {
        session.scene().sprites.into_iter().filter(|sprite| sprite.image == Image::Frost).collect()
    };
    assert_eq!(frost(&session).len(), 6);
    assert!(frost(&session).iter().all(|sprite| *sprite == Sprite::new(Image::Frost, sprite.x, sprite.y)));
    drop_at(&mut session, 1, 0);
    until(&mut session, Buttons::NONE, |session| matches!(session.game().phase(), Phase::Clearing(_)));
    tick(&mut session, Buttons::NONE);
    assert!(frost(&session).iter().filter(|sprite| sprite.light > 0.0).count() == 2, "si carica di luce");
    until(&mut session, Buttons::NONE, |session| frost(session).iter().any(|sprite| sprite.bloom.peel > 0.0));
    let melting = frost(&session);
    assert_eq!(melting.iter().filter(|sprite| sprite.bloom.peel > 0.0).count(), 2);
    assert_eq!(melting.iter().filter(|sprite| sprite.bloom == Bloom::OPEN).count(), 4);
}

#[test]
fn a_full_garden_is_swept_away_into_the_next_season() {
    let mut session = session_with(Rules { group_size: 99, ..rules() });
    until(&mut session, Buttons::SOFT_DROP, |session| session.game().phase() == Phase::Sweeping);
    tick(&mut session, Buttons::NONE);
    let scene = session.scene();
    assert_eq!(count(&scene, |image| image == Image::Blossom(Variety::First)), 12, "la carica");
    tick(&mut session, Buttons::NONE);
    let scene = session.scene();
    assert_eq!(blossoms(&scene).iter().filter(|sprite| sprite.bloom.peel > 0.0).count(), 12);
    assert_eq!(count(&scene, |image| image == Image::Bridge), 0);

    until(&mut session, Buttons::NONE, |session| session.events().contains(&Event::SeasonChanged));
    let scene = session.scene();
    assert_eq!(scene.background.season, japan(1));
    assert_eq!(scene.background.previous, japan(0));
    assert!(close(scene.background.mix, 0.0));
    assert!(same(scene.background.tint, season_tint(japan(0))));
    let flying = blossoms(&scene);
    assert_eq!(flying.len(), 12, "i fiori della raffica finiscono di sfogliarsi");
    assert!(flying.iter().all(|sprite| close(sprite.bloom.peel, Bloom::DETACHED)));
    let gust = f32::from(rules().timing.sweep_ticks) * (1.0 - CHARGE);
    tick(&mut session, Buttons::NONE);
    tick(&mut session, Buttons::NONE);
    let peel = blossoms(&session.scene()).iter().map(|sprite| sprite.bloom.peel).fold(0.0, f32::max);
    assert!(close(peel, Bloom::DETACHED * (1.0 + 2.0 / gust)), "allo stesso ritmo della raffica: {peel}");

    for _ in 0..SEASON_FADE_TICKS {
        tick(&mut session, Buttons::NONE);
    }
    assert!(close(session.scene().background.mix, 1.0));
    assert!(same(session.scene().background.tint, season_tint(japan(1))));
}
