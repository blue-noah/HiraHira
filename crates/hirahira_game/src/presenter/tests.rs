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
        garden: 0,
        rare: 0,
        pairs: 0,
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

/// Rules in which the pair falls slowly: there is time to watch the springs settle.
fn slow_rules() -> Rules {
    Rules { speed: Speed { start_ticks_per_row: 30, ..rules().speed }, ..rules() }
}

/// The season `index` of the Japanese garden: 0 is spring, 3 winter.
pub(super) fn japan(index: usize) -> Season {
    Season::new(0, index).unwrap()
}

/// The light of the season, from the catalogue.
fn season_tint(season: Season) -> [f32; 3] {
    season.set().light
}

pub(super) fn session_with(rules: Rules) -> Session {
    Session::new(rules, 7, japan(0)).unwrap()
}

pub(super) fn tick(session: &mut Session, buttons: Buttons) {
    session.advance(TICK, buttons);
}

/// Holds `buttons` down until `done` is true.
pub(super) fn until(session: &mut Session, buttons: Buttons, done: impl Fn(&Session) -> bool) {
    for _ in 0..2_000 {
        if done(session) {
            return;
        }
        tick(session, buttons);
    }
    panic!("the game does not get where it needs to");
}

fn pair(session: &Session) -> Pair {
    match session.game().phase() {
        Phase::Playing(pair) => pair,
        other => panic!("no pair in play: {other:?}"),
    }
}

fn playing(session: &Session) -> bool {
    matches!(session.game().phase(), Phase::Playing(_))
}

/// Brings the next pair to the column, turned `turns` times, and drops it.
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

/// The last two sprites: the turning blossom and the fixed one of the pair.
fn pair_sprites(scene: &Scene) -> (Sprite, Sprite) {
    let [.., satellite, pivot] = scene.sprites[..] else { panic!("the pair is not there") };
    (satellite, pivot)
}

fn expected_fall(session: &Session, alpha: f32) -> f32 {
    let progress = session.game().progress();
    (f32::from(progress.elapsed) + alpha) / f32::from(progress.total)
}

#[test]
fn the_garden_shows_the_season_the_game_started_in_moved_on_by_the_seasons_passed() {
    // It starts in winter, like the Japanese garden in December: at the first change spring comes
    // back, because the arena's year starts over.
    let mut session = Session::new(Rules { group_size: 99, ..rules() }, 7, japan(3)).unwrap();
    assert_eq!(session.season(), japan(3));
    assert_eq!(session.scene().background.season, japan(3));
    assert!(same(session.scene().background.tint, season_tint(japan(3))));
    for passed in 1..=5 {
        until(&mut session, Buttons::SOFT_DROP, |session| session.game().phase() == Phase::Sweeping);
        until(&mut session, Buttons::NONE, |session| session.events().contains(&Event::SeasonChanged));
        assert_eq!(session.game().seasons_passed(), passed);
        let shown = japan((3 + usize::from(passed)) % 4);
        assert_eq!(session.season(), shown, "after {passed} seasons");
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
    assert!(dx > 0.1 && dy > 0.1, "halfway through the turn: ({dx}, {dy})");
    for _ in 0..40 {
        tick(&mut session, Buttons::NONE);
    }
    let (satellite, pivot) = pair_sprites(&session.scene());
    assert!(close(satellite.x - pivot.x, 1.0) && close(satellite.y, pivot.y));
}

/// The resting blossom nearest to this centre: one that is squashed goes down a little.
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
    assert!(landed.scale_y < landed.scale_x, "squashed: {landed:?}");
    assert!(landed.bloom.open < 1.0 && landed.bloom.open >= 0.5, "the petals cup closed: {landed:?}");
    assert!(landed.y < 0.5, "the base stays still");
    let stem = session.scene().sprites.into_iter().find(|sprite| sprite.image == Image::Bridge).unwrap();
    assert!(close(stem.x, 2.5) && close(stem.y, 1.0) && close(stem.rotation, FRAC_PI_2));
    assert!(stem.scale_x < 0.15, "the stem starts to grow: {}", stem.scale_x);

    for _ in 0..12 {
        tick(&mut session, Buttons::NONE);
    }
    let stem = session.scene().sprites.into_iter().find(|sprite| sprite.image == Image::Bridge).unwrap();
    assert!(stem.scale_x > 1.0, "the stem overshoots its length a little: {}", stem.scale_x);

    for _ in 0..u16::try_from(BOUNCE_TICKS).unwrap() {
        tick(&mut session, Buttons::NONE);
    }
    let scene = session.scene();
    let rested = resting_at(&scene, 2.5, 0.5);
    assert!(close(rested.scale_x, rested.scale_y), "at rest it just breathes");
    assert!(close(rested.bloom.open, 1.0), "and the petals have opened again");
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
    assert!(lowest[3] > lowest[1] && lowest[1] > lowest[0], "the ripple fades going down: {lowest:?}");
    assert!(lowest[0] > 1.01, "it reaches the bottom: {lowest:?}");
}

#[test]
fn a_new_pair_opens_from_a_bud_with_a_flash_of_light() {
    let mut session = session_with(rules());
    until(&mut session, Buttons::NONE, playing);
    let (satellite, born) = pair_sprites(&session.scene());
    assert!(close(born.scale_x, BUD_SCALE) && close(born.opacity, 0.0));
    assert!(born.light > BIRTH_FLASH);
    assert!(close(born.bloom.open, 0.0) && close(satellite.bloom.open, 0.0), "the petals are closed");
    tick(&mut session, Buttons::LEFT);
    let (_, opening) = pair_sprites(&session.scene());
    assert!(opening.bloom.open > 0.05 && opening.bloom.open < 0.2, "they open: {}", opening.bloom.open);
    for _ in 0..15 {
        tick(&mut session, Buttons::LEFT);
    }
    let (_, half) = pair_sprites(&session.scene());
    assert!(half.bloom.open > 0.8 && half.bloom.open < 1.0, "almost open: {}", half.bloom.open);
    for _ in 0..30 {
        tick(&mut session, Buttons::LEFT);
    }
    let (satellite, grown) = pair_sprites(&session.scene());
    assert!(close(grown.scale_x, 1.0) && close(grown.opacity, 1.0));
    assert!(close(grown.bloom.open, 1.0) && close(grown.bloom.peel, 0.0) && grown.bloom.shine.is_none());
    let (pivot_phase, satellite_phase) = (grown.bloom.flutter.unwrap(), satellite.bloom.flutter.unwrap());
    assert!(close(satellite_phase - pivot_phase, SATELLITE_PHASE), "the two blossoms flutter out of phase");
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
    assert!(leaning.rotation < still - 0.1, "it leans to the right: {} → {}", still, leaning.rotation);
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
    assert!(copies.windows(2).all(|pair| pair[0].opacity <= pair[1].opacity), "faintest first, pair last");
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
    // Two rows in 2 × 2 ticks, with gravity: settling is tested thoroughly in `fall`.
    let loose = blossom_at(&session.scene(), 3.5, 2.5).unwrap();
    assert_eq!(loose.image, Image::Blossom(Variety::First));
    session.advance(TICK / 2, Buttons::NONE);
    let landed = resting_at(&session.scene(), 2.5, 2.5);
    assert!(landed.scale_y < landed.scale_x);
    assert!(blossom_at(&session.scene(), 3.5, 2.5 - crate::motion::gravity(2.0, 0.5 / 4.0)).is_some());

    until(&mut session, Buttons::NONE, |session| session.game().phase() != Phase::Settling);
    session.advance(TICK / 2, Buttons::NONE);
    let loose = resting_at(&session.scene(), 3.5, 0.5);
    assert!(loose.scale_y < loose.scale_x, "the loose blossom squashes too: {loose:?}");
}

/// The blossoms on the field and those flying away, as drawn.
fn blossoms(scene: &Scene) -> Vec<Sprite> {
    scene.sprites.iter().copied().filter(|sprite| matches!(sprite.image, Image::Blossom(_))).collect()
}

/// Rules with the gusts of the real game.
fn real_gusts() -> Rules {
    let real = Rules::default().timing;
    Rules {
        timing: Timing { clear_ticks: real.clear_ticks, sweep_ticks: real.sweep_ticks, ..rules().timing },
        ..rules()
    }
}

/// The blossom drawn in the cell (0, `row`), resting or blown.
fn in_column_zero(session: &Session, row: u8) -> Sprite {
    let y = f32::from(row) + 0.5;
    blossoms(&session.scene())
        .into_iter()
        .find(|sprite| close(sprite.x, 0.5) && (sprite.y - y).abs() < 0.2)
        .unwrap()
}

/// Until `ticks` ticks of the gust in progress have gone by.
fn into_gust(session: &mut Session, ticks: u16) {
    until(session, Buttons::NONE, |session| session.game().progress().elapsed == ticks);
}

#[test]
fn a_group_lights_up_together_then_bursts_one_blossom_after_the_other_from_the_last_to_land() {
    // Given four blossoms in a column, the top two landed last,
    let mut session = session_with(real_gusts());
    drop_at(&mut session, 0, 0);
    drop_at(&mut session, 0, 0);
    until(&mut session, Buttons::NONE, |session| matches!(session.game().phase(), Phase::Clearing(_)));
    // when the wind comes, at first they all charge with light and swell together,
    into_gust(&mut session, 5);
    let scene = session.scene();
    let charging: Vec<_> = scene.sprites.iter().filter(|sprite| sprite.light > 0.2).collect();
    assert_eq!(charging.len(), 4, "first they charge with light");
    assert!(charging.iter().all(|sprite| close(sprite.x, 0.5) && sprite.scale_x > 1.0));
    assert!(charging.iter().all(|sprite| sprite.image == Image::Blossom(Variety::First)));
    assert!(charging.iter().all(|sprite| close(sprite.bloom.peel, 0.0) && sprite.bloom.flutter.is_some()));
    assert_eq!(count(&scene, |image| image == Image::Bridge), 0);

    // then they burst one after the other: first the lower of the last pair, where the group was
    // completed, then its neighbours, the lower first, and the farthest last, 4 ticks apart, each
    // letting go of its petals in 18 ticks.
    let pace = GustPace::of(36);
    into_gust(&mut session, 12);
    let peel = |session: &Session, row| in_column_zero(session, row).bloom.peel;
    let expected = |start: f32| (Bloom::DETACHED * (12.0 - start) / f32::from(pace.burst)).max(0.0);
    for (row, start) in [(2, 6.0), (1, 10.0), (3, 14.0), (0, 18.0)] {
        assert!(close(peel(&session, row), expected(start)), "row {row}: {}", peel(&session, row));
    }
    assert!(
        in_column_zero(&session, 2).light < in_column_zero(&session, 3).light,
        "the light fades in flight"
    );
    assert!(in_column_zero(&session, 2).x > 0.4, "the blossom stays, the petals fly");

    // The last instant of the gust and the first one after are the same drawing.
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
        assert!(after.bloom.peel >= Bloom::DETACHED - 1e-4, "every petal has come off as the gust ends");
        assert!(close(after.light, 0.0) && close(before.light, 0.0));
    }
    let scene = session.scene();
    assert_eq!(count(&scene, |image| matches!(image, Image::Petal(..) | Image::Sparkle)), 0, "no atlas");

    // The flights finish at the same pace: the last blossom in 18 × 0.55/0.45 = 22 ticks, and one
    // more for the tick it reaches the end; before the cascade it took 32, so the clear is over
    // sooner too.
    let peeling = |session: &Session| blossoms(&session.scene()).iter().any(|sprite| sprite.bloom.peel > 0.0);
    let mut flight = 0;
    while peeling(&session) {
        tick(&mut session, Buttons::NONE);
        flight += 1;
    }
    assert_eq!(flight, 23);
}

#[test]
fn the_cascade_looks_the_same_at_any_frame_rate() {
    let start = || {
        let mut session = session_with(real_gusts());
        drop_at(&mut session, 0, 0);
        drop_at(&mut session, 0, 0);
        until(&mut session, Buttons::NONE, |session| matches!(session.game().phase(), Phase::Clearing(_)));
        session
    };
    // Given the same gust drawn at 144 frames per second and at 60,
    let (mut fast, mut slow) = (start(), start());
    let frame = Duration::from_nanos(1_000_000_000 / 144);
    for _ in 0..36 {
        fast.advance(frame, Buttons::NONE);
    }
    for _ in 0..15 {
        tick(&mut slow, Buttons::NONE);
    }
    // a quarter of a second later the blossoms are the same, petal by petal.
    let (fast, slow) = (blossoms(&fast.scene()), blossoms(&slow.scene()));
    assert_eq!(fast.len(), slow.len());
    assert!(fast.iter().any(|sprite| sprite.bloom.peel > 0.0));
    for (fast, slow) in fast.iter().zip(&slow) {
        assert!((fast.bloom.peel - slow.bloom.peel).abs() < 1e-4, "{fast:?} {slow:?}");
        assert!((fast.light - slow.light).abs() < 1e-4);
    }
}

#[test]
fn the_sweep_bursts_as_a_wave_of_wind_with_few_blossoms_at_a_time() {
    // Given a column filled to the top and the sweep of the real game,
    let mut session = session_with(Rules { group_size: 99, ..real_gusts() });
    until(&mut session, Buttons::SOFT_DROP, |session| session.game().phase() == Phase::Sweeping);
    let visible = |sprite: &Sprite| sprite.y < f32::from(hirahira_core::VISIBLE_ROWS);
    let field = blossoms(&session.scene()).into_iter().filter(visible).count();
    assert_eq!(field, 12);
    // when the wind crosses it,
    let mut burst: Vec<u32> = Vec::new();
    let mut most_in_a_tick = 0;
    for tick_of_sweep in 0..90 {
        let scene = session.scene();
        let mut new = 0;
        for sprite in blossoms(&scene).into_iter().filter(|sprite| visible(sprite) && sprite.bloom.peel > 0.0)
        {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "rows of the field")]
            let row = sprite.y as u32;
            if !burst.contains(&row) {
                burst.push(row);
                new += 1;
            }
        }
        most_in_a_tick = most_in_a_tick.max(new);
        if tick_of_sweep < 89 {
            tick(&mut session, Buttons::NONE);
        }
    }
    // every blossom bursts, exactly once, from the top down,
    assert_eq!(burst, (0..12).rev().collect::<Vec<_>>());
    // and never two in the same tick: before the cascade the twelve burst together.
    assert_eq!(most_in_a_tick, 1);
    // In the middle of the field the wind passes early: when the sweep ends, every petal of
    // the column has already flown away, and nothing is left to fly on.
    until(&mut session, Buttons::NONE, |session| session.events().contains(&Event::SeasonChanged));
    assert!(blossoms(&session.scene()).iter().all(|sprite| close(sprite.bloom.peel, 0.0)));
}

#[test]
fn every_link_of_a_chain_charges_brighter() {
    let still = Sprite::new(Image::Blossom(Variety::First), 0.5, 0.5);
    let pace = GustPace::of(36);
    let burst = (Burst { light: 0, start: 6 }, pace);
    let first = blown(still, 5.9, burst, 1);
    let third = blown(still, 5.9, burst, 3);
    assert!(third.light > first.light * 1.4, "{} → {}", first.light, third.light);
    assert!(blown(still, 5.9, burst, 9).light <= 1.0);
    assert!(close(blown(still, 24.0, burst, 3).light, 0.0));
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
    let burst = (Burst { light: 0, start: 6 }, GustPace::of(36));
    let charged = blown(still, 6.0, burst, 1);
    assert!(close(charged.scale_x, 1.1 * (1.0 + CHARGE_GROWTH)) && close(charged.scale_y, 0.9 * 1.12));
    assert!(close(charged.rotation, 0.05) && charged.bloom.flutter == Some(3.0));
    assert!(charged.bloom.shine.is_none() && close(charged.bloom.peel, 0.0));
    assert!(
        close(blown(still, 24.0, burst, 1).bloom.peel, Bloom::DETACHED),
        "every petal gone after its burst"
    );
    assert!(close(blown(still, 200.0, burst, 1).bloom.peel, 1.0), "and never beyond");
}

#[test]
fn a_blossom_the_wind_has_not_reached_yet_rests() {
    let still = Sprite::new(Image::Blossom(Variety::First), 0.5, 0.5);
    let waiting = (Burst { light: 20, start: 26 }, GustPace::of(36));
    assert_eq!(blown(still, 19.5, waiting, 1), still);
    assert!(blown(still, 20.5, waiting, 1).light > 0.0);
    let instant = (Burst { light: 0, start: 0 }, GustPace::of(4));
    assert!(close(blown(still, 0.0, instant, 1).light, CHARGE_LIGHT), "with no charge, at once");
}

#[test]
fn the_reference_game_is_the_same_with_the_cascade() {
    // The reference game of ADR 0025: seed 2026, 20 000 ticks, buttons from a xorshift with seed
    // 11, played here by a session with all its animations. The cascade is only drawing: the core
    // leaves the fingerprint 8007f19c, the same as on the Amiga.
    let mut session = Session::new(Rules::default(), 2026, japan(0)).unwrap();
    let mut state: u32 = 11;
    let mut fingerprint = Fingerprint(0x811C_9DC5);
    for _ in 0..20_000 {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        session.advance(TICK, Buttons::from_bits(state.to_le_bytes()[0]));
        for event in session.events() {
            core::hash::Hash::hash(event, &mut fingerprint);
        }
    }
    // The field column by column, then score and pieces, as `seal` does.
    for column in 0..COLUMNS {
        for row in 0..ROWS {
            let position = Position::new(Column::new(column).unwrap(), Row::new(row).unwrap());
            core::hash::Hash::hash(&session.game().board().cell(position), &mut fingerprint);
        }
    }
    core::hash::Hasher::write_u32(&mut fingerprint, session.game().score());
    core::hash::Hasher::write_u32(&mut fingerprint, session.game().pieces());
    assert_eq!(core::hash::Hasher::finish(&fingerprint), 0x8007_F19C);
}

#[test]
fn the_fingerprint_takes_bytes_like_any_other_integer() {
    let (mut bytes, mut integer) = (Fingerprint(1), Fingerprint(1));
    core::hash::Hasher::write(&mut bytes, &[7, 9]);
    core::hash::Hasher::write_u8(&mut integer, 7);
    core::hash::Hasher::write_u64(&mut integer, 9);
    assert_eq!(bytes.0, integer.0);
}

/// 32-bit FNV-1a, every integer as 8 little-endian bytes, as in `amiga/rust-core`.
struct Fingerprint(u32);

impl core::hash::Hasher for Fingerprint {
    fn finish(&self) -> u64 {
        u64::from(self.0)
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u64(u64::from(*byte));
        }
    }

    fn write_u64(&mut self, value: u64) {
        for byte in value.to_le_bytes() {
            self.0 = (self.0 ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.write_u64(u64::from(value));
    }

    fn write_u32(&mut self, value: u32) {
        self.write_u64(u64::from(value));
    }

    fn write_isize(&mut self, value: isize) {
        self.write_u64(i64::try_from(value).unwrap().cast_unsigned());
    }
}

#[test]
fn resting_blossoms_quiver_out_of_step_with_their_neighbours() {
    let mut session = session_with(Rules { group_size: 99, ..rules() });
    drop_at(&mut session, 2, 1);
    until(&mut session, Buttons::NONE, playing);
    let scene = session.scene();
    let (left, right) = (resting_at(&scene, 2.5, 0.5), resting_at(&scene, 3.5, 0.5));
    let (left, right) = (left.bloom.flutter.unwrap(), right.bloom.flutter.unwrap());
    assert!(close(right - left, 1.7), "the phase of the cell, like the breath: {left} {right}");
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
    assert_eq!(start.len(), 1, "one blossom at a time");
    assert!(close(start[0].y, 0.5) && close(start[0].bloom.shine.unwrap(), 0.0));
    session.advance(TICK / 2, Buttons::NONE);
    let moving = shining(&session)[0];
    assert!(close(moving.x, start[0].x));
    assert!(close(moving.bloom.shine.unwrap(), 0.5 / f32::from(SHINE_TICKS)));
    for _ in 0..SHINE_TICKS {
        tick(&mut session, Buttons::NONE);
    }
    assert!(shining(&session).is_empty(), "then the field is quiet again");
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
    assert!(picks.iter().any(|x| !close(*x, picks[0])), "a different blossom each time: {picks:?}");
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
fn frost_bursts_into_petals_and_a_sparkle_at_its_turn_in_the_cascade() {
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
    assert_eq!(flying.len(), 2, "the ice scales finish their flight");
    assert!(flying.iter().all(|sprite| sprite.bloom.peel >= Bloom::DETACHED - 1e-4));
}

#[test]
fn every_season_has_its_own_light() {
    let tints: Vec<_> = (0..4).map(japan).map(season_tint).collect();
    assert!(
        tints.iter().enumerate().all(|(i, tint)| tints[i + 1..].iter().all(|other| !same(*other, *tint)))
    );
    assert!(tints.iter().flatten().all(|channel| *channel > 0.75 && *channel <= 1.0));
    let winter = season_tint(japan(3));
    assert!(winter[2] > winter[0], "winter is cold");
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
    assert!(frost(&session).iter().filter(|sprite| sprite.light > 0.0).count() == 2, "it charges with light");
    let melting = |session: &Session| frost(session).iter().filter(|sprite| sprite.bloom.peel > 0.0).count();
    until(&mut session, Buttons::NONE, |session| melting(session) == 2);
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
    assert_eq!(count(&scene, |image| image == Image::Blossom(Variety::First)), 12, "the charge");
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
    assert_eq!(flying.len(), 12, "the blossoms of the gust finish peeling");
    assert!(flying.iter().all(|sprite| sprite.bloom.peel >= Bloom::DETACHED - 1e-4));
    let most = |session: &Session| {
        blossoms(&session.scene()).iter().map(|sprite| sprite.bloom.peel).fold(0.0, f32::max)
    };
    let before = most(&session);
    tick(&mut session, Buttons::NONE);
    let burst = f32::from(GustPace::of(rules().timing.clear_ticks).burst);
    let peel = most(&session);
    assert!(close(peel, before + Bloom::DETACHED / burst), "at the same pace as the gust: {peel}");

    for _ in 0..SEASON_FADE_TICKS {
        tick(&mut session, Buttons::NONE);
    }
    assert!(close(session.scene().background.mix, 1.0));
    assert!(same(session.scene().background.tint, season_tint(japan(1))));
}

#[test]
fn the_plants_do_not_jump_when_the_time_starts_again_every_minute() {
    for x in [0.5, 1.5, 2.5, 5.5] {
        let (before, after) = (plant_sway(60.0, x), plant_sway(0.0, x));
        assert!((before - after).abs() < 1e-4, "at {x}: from {before} to {after}");
    }
}

#[test]
fn a_game_without_a_garden_shows_no_plants() {
    assert_eq!(session_with(slow_rules()).scene().garden, [None; PLANTS]);
}

#[test]
fn the_plants_flower_from_the_left_and_fly_away_when_the_season_changes() {
    // Given a garden that needs eight blossoms, all still buds
    let seasons = Seasons { chains_per_season: 0 };
    let mut session = session_with(Rules { garden: 8, seasons, ..slow_rules() });
    let open = |session: &Session| session.scene().garden.map(|plant| plant.unwrap().bloom.open);
    assert!(open(&session).iter().all(|open| close(*open, 0.0)));
    // When four are carried away
    until(&mut session, Buttons::SOFT_DROP, |session| session.game().grown() == 4);
    for _ in 0..20 {
        tick(&mut session, Buttons::NONE);
    }
    // Then the plants on the left flower, and those on the right are still buds
    let half = open(&session);
    assert!(half[0] > 0.9 && close(half[PLANTS - 1], 0.0), "{half:?}");
    // And when the season changes they start again, and their petals fly at the foot of the field
    until(&mut session, Buttons::SOFT_DROP, |session| session.events().contains(&Event::SeasonChanged));
    let scene = session.scene();
    let bursts = scene.sprites.iter().filter(|sprite| sprite.image == Image::Sparkle && sprite.y < 0.0);
    assert_eq!(bursts.count(), PLANTS);
    assert!(open(&session).iter().all(|open| close(*open, 0.0)));
}

#[test]
fn a_resting_blossom_leans_away_from_the_pair_that_passes_and_comes_back() {
    // Given a blossom at rest in the first column
    let mut session = session_with(Rules { group_size: 99, ..slow_rules() });
    drop_at(&mut session, 0, 0);
    let lean = |session: &Session| session.presenter().leans[0];
    // When the next pair falls beside it, in the second column
    let mut most = 0.0_f32;
    until(&mut session, Buttons::NONE, playing);
    tick(&mut session, Buttons::LEFT);
    while playing(&session) {
        tick(&mut session, Buttons::SOFT_DROP);
        most = most.max(lean(&session));
    }
    // Then it leaned to the left, and after a while it stands again
    assert!(most > 0.05, "{most}");
    for _ in 0..60 {
        tick(&mut session, Buttons::NONE);
    }
    assert!(lean(&session).abs() < 0.01, "{}", lean(&session));
}

/// Plays two varieties at random until `event` happens, with rare blossoms.
fn play_until(session: &mut Session, event: impl Fn(&Event) -> bool) {
    let mut random = hirahira_core::Random::new(3);
    for _ in 0..50_000 {
        let sideways = [Buttons::LEFT, Buttons::RIGHT, Buttons::NONE, Buttons::ROTATE_CLOCKWISE];
        tick(session, sideways[usize::from(random.below(4))]);
        if session.events().iter().any(&event) {
            return;
        }
    }
    panic!("it never happened");
}

fn rare_session() -> Session {
    let varieties = Varieties { initial: 3, max: 3, add_one_every_seasons: 0 };
    session_with(Rules { rare: 6, garden: 1000, varieties, ..rules() })
}

fn rares(scene: &Scene) -> Vec<Sprite> {
    scene.sprites.iter().copied().filter(|sprite| sprite.image == Image::Rare).collect()
}

#[test]
fn a_rare_blossom_opens_from_a_bud_among_golden_petals() {
    let mut session = rare_session();
    play_until(&mut session, |event| *event == Event::RareBorn);
    // Newborn it is a small bud, with a sparkle and golden petals around it
    let scene = session.scene();
    let bud = rares(&scene).into_iter().map(|sprite| sprite.scale_x).fold(f32::MAX, f32::min);
    assert!(bud < 0.7, "{bud}");
    assert!(count(&scene, |image| matches!(image, Image::Petal(_, Tint::Rare))) > 0);
    // Then, falling or still, it opens
    for _ in 0..40 {
        tick(&mut session, Buttons::NONE);
    }
    assert!(rares(&session.scene()).iter().all(|sprite| sprite.scale_x > 0.9 || sprite.bloom.peel > 0.0));
}

#[test]
fn a_gathered_rare_blossom_bursts_like_the_others() {
    let mut session = rare_session();
    play_until(&mut session, |event| matches!(event, Event::RareGathered { .. }));
    until(&mut session, Buttons::NONE, |session| !matches!(session.game().phase(), Phase::Clearing(_)));
    let scene = session.scene();
    assert!(rares(&scene).iter().any(|sprite| sprite.bloom.peel > 0.0), "its petals come off");
    assert!(count(&scene, |image| matches!(image, Image::Petal(_, Tint::Rare))) > 0);
}
