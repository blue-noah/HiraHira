use super::*;
use crate::motion::tests::close;
use crate::scene::{Scene, Tint};
use crate::session::{Session, TICK};
use core::time::Duration;
use hirahira_core::{
    AutoRepeat, Buttons, Event, Frost, Rules, Season, Seasons, Speed, Timing, Varieties, Variety,
};

/// Un fiore solo, tempi brevi, e la stagione che cambia alla prima catena.
fn rules() -> Rules {
    let defaults = Rules::default();
    Rules {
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
            clear_ticks: 4,
            sweep_ticks: 4,
            ..defaults.timing
        },
        auto_repeat: AutoRepeat { delay_ticks: 2, interval_ticks: 1 },
        seasons: Seasons { chains_per_season: 1 },
        frost: Frost { enabled: false, ..defaults.frost },
        ..defaults
    }
}

fn tick(session: &mut Session, buttons: Buttons) {
    session.advance(TICK, buttons);
}

fn until(session: &mut Session, buttons: Buttons, done: impl Fn(&Session) -> bool) {
    for _ in 0..2_000 {
        if done(session) {
            return;
        }
        tick(session, buttons);
    }
    panic!("la partita non arriva dove serve");
}

fn playing(session: &Session) -> bool {
    matches!(session.game().phase(), Phase::Playing(_))
}

fn season_changed(session: &Session) -> bool {
    session.events().iter().any(|event| matches!(event, Event::SeasonChanged { .. }))
}

fn pivot_column(session: &Session) -> u8 {
    match session.game().phase() {
        Phase::Playing(pair) => pair.pivot().column.index(),
        other => panic!("nessuna coppia in gioco: {other:?}"),
    }
}

/// Porta la prossima coppia, dritta, nella colonna e la lascia cadere.
fn drop_at(session: &mut Session, column: u8) {
    until(session, Buttons::NONE, playing);
    while pivot_column(session) != column {
        let towards = if pivot_column(session) < column { Buttons::RIGHT } else { Buttons::LEFT };
        tick(session, towards);
        tick(session, Buttons::NONE);
    }
    until(session, Buttons::SOFT_DROP, |session| session.events().contains(&Event::PairLocked));
}

/// La primavera finisce con la prima catena, nella colonna 2; restano due fiori nella colonna 0 e
/// due nella 5. La sessione è al tick del cambio di stagione.
fn changing() -> Session {
    changing_with(rules())
}

/// Come [`changing`], con altre regole: nella colonna 2 cadono abbastanza coppie per un gruppo.
fn changing_with(rules: Rules) -> Session {
    let pairs = rules.group_size.div_ceil(2);
    let mut session = Session::new(rules, 7).unwrap();
    drop_at(&mut session, 0);
    drop_at(&mut session, 5);
    for _ in 0..pairs {
        drop_at(&mut session, 2);
    }
    until(&mut session, Buttons::NONE, season_changed);
    session
}

/// I fiori fermi del campo nella colonna, dal basso.
fn column(scene: &Scene, column: u8) -> Vec<Sprite> {
    let x = f32::from(column) + 0.5;
    scene
        .sprites
        .iter()
        .copied()
        .filter(|sprite| matches!(sprite.image, Image::Blossom(_)) && close(sprite.x, x) && sprite.y < 2.0)
        .collect()
}

fn resting(session: &Session) -> Vec<Sprite> {
    let scene = session.scene();
    [0, 5].iter().flat_map(|index| column(&scene, *index)).collect()
}

/// La coppia in gioco: gli ultimi due fiori prima dei petali.
fn pair_blossoms(scene: &Scene) -> Vec<Sprite> {
    scene
        .sprites
        .iter()
        .copied()
        .filter(|sprite| matches!(sprite.image, Image::Blossom(_)) && sprite.y > 2.0)
        .collect()
}

fn old_petals(scene: &Scene) -> usize {
    scene.sprites.iter().filter(|sprite| matches!(sprite.image, Image::Petal(..)) && sprite.previous).count()
}

#[test]
fn the_wave_starts_with_the_fade_of_the_background_and_the_music() {
    let session = changing();
    assert_eq!(session.game().season(), Season::Summer);
    assert!(session.events().contains(&Event::SeasonChanged { season: Season::Summer }));
    let scene = session.scene();
    assert!(close(scene.background.mix, 0.0), "lo sfondo comincia a sfumare adesso");
    let flowers = resting(&session);
    assert_eq!(flowers.len(), 4);
    for flower in flowers {
        assert!(flower.previous, "il vento non è ancora arrivato");
        assert!(close(flower.bloom.open, 1.0) && flower.scale_x > 0.95);
    }
    assert_eq!(scene.preview_morph, [Morph { previous: true, ..Morph::DONE }; 2]);
}

#[test]
fn halfway_the_blossoms_on_the_left_have_changed_and_those_on_the_right_still_wait() {
    let mut session = changing();
    for _ in 0..24 {
        tick(&mut session, Buttons::NONE);
    }
    let scene = session.scene();
    let left = column(&scene, 0);
    let right = column(&scene, 5);
    assert!(left.iter().all(|flower| !flower.previous), "a sinistra il vento è passato");
    assert!(
        left.iter().all(|flower| flower.bloom.open < 0.9 && flower.scale_x < 1.0),
        "e si stanno riaprendo"
    );
    assert!(
        right.iter().all(|flower| flower.previous && close(flower.bloom.open, 1.0)),
        "a destra non ancora"
    );
    assert!(scene.preview_morph.iter().all(|morph| *morph == Morph { previous: true, ..Morph::DONE }));
}

#[test]
fn every_column_waits_for_the_wind_a_little_longer_than_the_one_on_its_left() {
    let mut session = changing();
    let mut changed_at = [None; 2];
    for at in 0..120_u16 {
        let scene = session.scene();
        for (slot, index) in [0, 5].into_iter().enumerate() {
            if changed_at[slot].is_none() && column(&scene, index).iter().all(|flower| !flower.previous) {
                changed_at[slot] = Some(at);
            }
        }
        tick(&mut session, Buttons::NONE);
    }
    let [Some(left), Some(right)] = changed_at else { panic!("il vento non è passato: {changed_at:?}") };
    let expected = CROSSING_TICKS * 5.0 / f32::from(COLUMNS);
    assert!((f32::from(right - left) - expected).abs() <= 1.0, "{left} e {right}");
    assert!(close(f32::from(left), (arrival(0.5) + 14.0).ceil()), "il fiore cambia quando è chiuso");
}

#[test]
fn a_blossom_closes_to_a_bud_but_keeps_its_place_and_its_size_never_drops_below_the_bud() {
    let mut session = changing();
    let mut smallest = f32::MAX;
    for _ in 0..END {
        for flower in resting(&session) {
            assert_eq!(
                flower.image,
                Image::Blossom(Variety::First),
                "il posto, e il suo colore, non cambiano"
            );
            smallest = smallest.min(flower.scale_x);
        }
        tick(&mut session, Buttons::NONE);
    }
    assert!(smallest > 0.65 && smallest < 0.75, "il bocciolo: {smallest}");
}

#[test]
fn when_the_wave_has_passed_everything_is_of_the_new_season_and_open() {
    let mut session = changing();
    for _ in 0..END {
        tick(&mut session, Buttons::NONE);
    }
    let scene = session.scene();
    assert!(scene.sprites.iter().all(|sprite| !sprite.previous || matches!(sprite.image, Image::Petal(..))));
    assert!(resting(&session).iter().all(|flower| close(flower.bloom.open, 1.0)));
    assert_eq!(scene.preview_morph, [Morph::DONE; 2]);
    assert!(
        f32::from(END) < f32::from(super::super::SEASON_FADE_TICKS),
        "l'onda finisce prima della sfumatura dello sfondo"
    );
}

#[test]
fn the_ema_changes_after_the_garden_the_nearer_niche_first() {
    let mut session = changing();
    until(&mut session, Buttons::NONE, |session| !session.scene().preview_morph[0].previous);
    let scene = session.scene();
    assert!(scene.preview_morph[1].previous, "la seconda sede è più lontana");
    assert!(resting(&session).iter().all(|flower| !flower.previous), "il campo è già cambiato");
    assert!(scene.preview_morph[0].scale < 0.75 && scene.preview_morph[0].open < 0.1, "si riapre adesso");
    until(&mut session, Buttons::NONE, |session| !session.scene().preview_morph[1].previous);
}

#[test]
fn the_wave_stands_still_while_the_game_is_paused() {
    let mut session = changing();
    for _ in 0..20 {
        tick(&mut session, Buttons::NONE);
    }
    session.advance(TICK / 3, Buttons::NONE);
    let look = |session: &Session| {
        let scene = session.scene();
        let flowers: Vec<_> =
            resting(session).iter().map(|flower| (flower.previous, flower.bloom.open)).collect();
        (
            scene.preview_morph,
            flowers,
            pair_blossoms(&scene).iter().map(|flower| flower.previous).collect::<Vec<_>>(),
        )
    };
    let before = look(&session);
    session.set_paused(true);
    for _ in 0..10 {
        session.advance(Duration::from_millis(500), Buttons::NONE);
    }
    assert_eq!(look(&session), before, "in pausa l'onda si ferma con il resto");
    session.set_paused(false);
    tick(&mut session, Buttons::NONE);
    assert_ne!(look(&session), before, "e riparte con la partita");
}

#[test]
fn the_new_pair_is_born_old_changes_when_the_wind_reaches_it_and_never_turns_back() {
    let slow = Speed { start_ticks_per_row: 12, ..rules().speed };
    let mut session = changing_with(Rules { speed: slow, ..rules() });
    until(&mut session, Buttons::NONE, playing);
    let born = session.scene();
    let pair = pair_blossoms(&born);
    assert_eq!(pair.len(), 2);
    assert!(pair.iter().all(|flower| flower.previous), "il vento non è ancora alla colonna 2");
    let ghosts: Vec<_> =
        born.sprites.iter().filter(|sprite| matches!(sprite.image, Image::Ghost(_))).collect();
    assert!(
        !ghosts.is_empty() && ghosts.iter().all(|ghost| ghost.previous),
        "la sagoma è quella della coppia"
    );

    until(&mut session, Buttons::NONE, |session| {
        pair_blossoms(&session.scene()).iter().all(|flower| !flower.previous)
    });
    let ghost =
        session.scene().sprites.iter().copied().find(|sprite| matches!(sprite.image, Image::Ghost(_)));
    assert!(!ghost.unwrap().previous);
    // La coppia corre a destra, più veloce del vento: resta della stagione nuova.
    for _ in 0..12 {
        tick(&mut session, Buttons::RIGHT);
        assert!(pair_blossoms(&session.scene()).iter().all(|flower| !flower.previous));
    }
    assert_eq!(pivot_column(&session), 5);
}

#[test]
fn a_pair_born_after_the_wind_has_passed_its_column_is_already_of_the_new_season() {
    let mut session = changing();
    until(&mut session, Buttons::NONE, playing);
    let mut wave = session.presenter().wave.clone();
    wave.ticks = 40;
    wave.follow(
        session.game().board(),
        session.game().phase(),
        session.game(),
        true,
        &mut Particles::default(),
    );
    assert!(!wave.at(wave.pair, 0.0).previous);
    assert!(close(wave.pair, arrival(2.5)));
}

#[test]
fn the_wind_takes_a_few_petals_of_the_old_season_with_it() {
    let mut session = changing();
    let mut most = 0;
    for _ in 0..END {
        tick(&mut session, Buttons::NONE);
        most = most.max(old_petals(&session.scene()));
    }
    assert!(most >= 1 && most < resting(&session).len(), "un soffio, non una raffica: {most}");
    let petal = session.scene().sprites.into_iter().find(|sprite| matches!(sprite.image, Image::Petal(..)));
    assert!(matches!(petal.unwrap().image, Image::Petal(_, Tint::Blossom(Variety::First))));
}

#[test]
fn blossoms_still_flying_away_when_the_season_changes_stay_of_the_old_season() {
    let mut session = Session::new(Rules { group_size: 99, ..rules() }, 7).unwrap();
    until(&mut session, Buttons::SOFT_DROP, |session| session.game().phase() == Phase::Sweeping);
    until(&mut session, Buttons::NONE, season_changed);
    let scene = session.scene();
    let flying: Vec<_> = scene.sprites.iter().filter(|sprite| sprite.bloom.peel > 0.0).collect();
    assert!(!flying.is_empty() && flying.iter().all(|sprite| sprite.previous));
}

#[test]
fn without_a_season_change_there_is_no_wave() {
    let mut session = Session::new(rules(), 7).unwrap();
    drop_at(&mut session, 0);
    let scene = session.scene();
    assert!(scene.sprites.iter().all(|sprite| !sprite.previous));
    assert_eq!(scene.preview_morph, [Morph::DONE; 2]);
    assert_eq!(session.presenter().wave.ticks, END);
}

/// Il fiore fermo nella cella.
fn resting_at(session: &Session, column: u8, row: u8) -> Option<Sprite> {
    let (x, y) = (f32::from(column) + 0.5, f32::from(row) + 0.5);
    let scene = session.scene();
    scene.sprites.iter().copied().find(|sprite| {
        matches!(sprite.image, Image::Blossom(_)) && close(sprite.x, x) && (sprite.y - y).abs() < 0.3
    })
}

#[test]
fn a_pair_that_lands_or_falls_during_the_wave_stays_of_the_new_season() {
    // Gruppi da 5: la coppia divisa accanto ai due fiori della colonna 5 non si scioglie.
    let slow = Speed { start_ticks_per_row: 12, ..rules().speed };
    let mut session = changing_with(Rules { group_size: 5, speed: slow, ..rules() });
    until(&mut session, Buttons::NONE, playing);
    // A sinistra il vento la tocca quasi subito; poi va a destra, dove il vento non è ancora passato.
    until(&mut session, Buttons::LEFT, |session| pivot_column(session) == 0);
    tick(&mut session, Buttons::ROTATE_CLOCKWISE);
    until(&mut session, Buttons::NONE, |session| {
        pair_blossoms(&session.scene()).iter().all(|flower| !flower.previous)
    });
    until(&mut session, Buttons::RIGHT, |session| pivot_column(session) == 4);
    until(&mut session, Buttons::SOFT_DROP, |session| session.events().contains(&Event::PairLocked));
    assert!(resting_at(&session, 5, 2).is_some_and(|flower| !flower.previous), "si posa già cambiato");
    until(&mut session, Buttons::NONE, |session| resting_at(session, 4, 0).is_some());
    let landed = session.presenter().wave.ticks;
    assert!(f32::from(landed) < arrival(4.5) + 14.0, "la colonna 4 non sarebbe ancora cambiata: {landed}");
    for _ in landed..END {
        for (column, row) in [(4, 0), (5, 2)] {
            assert!(
                !resting_at(&session, column, row).unwrap().previous,
                "({column}, {row}) non torna indietro"
            );
        }
        tick(&mut session, Buttons::NONE);
    }
}
