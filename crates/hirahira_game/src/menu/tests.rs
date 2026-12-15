#![allow(clippy::float_cmp, reason = "i valori attesi sono calcolati con le stesse operazioni")]

use super::*;

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-3
}

/// Un menu già srotolato del tutto.
fn menu(settings: Settings) -> Menu {
    let mut menu = Menu::new(settings);
    menu.advance(Duration::from_secs(1));
    menu
}

fn view(menu: &Menu) -> MenuView {
    menu.view().expect("il menu si vede")
}

/// Lascia che ogni transizione arrivi alla meta.
fn settle(menu: &mut Menu) {
    for _ in 0..120 {
        menu.advance(Duration::from_millis(50));
    }
}

fn flowers(view: &MenuView) -> [Sprite; 6] {
    view.flowers
}

fn petal(view: &MenuView) -> Sprite {
    view.petal
}

fn pair(view: &MenuView) -> [Sprite; 2] {
    view.pair
}

fn press_all(menu: &mut Menu, presses: &[Press]) -> Vec<Outcome> {
    presses.iter().map(|press| menu.press(*press)).collect()
}

#[test]
fn at_start_the_menu_is_open_on_play_and_unrolls_from_under_its_rod() {
    let mut menu = Menu::new(Settings::default());
    assert!(menu.is_open());
    assert_eq!(menu.row(), Row::Play);
    assert_eq!(menu.view(), None, "prima del primo frame è ancora arrotolato");
    menu.advance(Duration::from_secs_f32(UNROLL_SECONDS / 2.0));
    let half = view(&menu);
    assert!(close(half.unrolled, 0.5), "a metà tempo è srotolato a metà: {}", half.unrolled);
    menu.advance(Duration::from_secs(1));
    assert_eq!(view(&menu).unrolled, 1.0);
    assert_eq!(view(&menu).chosen, Row::Play.y(), "il segno è già sulla riga scelta");
    assert_eq!(view(&menu).wash, Row::Play.band(), "e anche la velatura");
    assert_eq!(view(&menu).focus, [0.0, 0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn up_and_down_choose_the_row_and_stop_at_the_ends() {
    let mut menu = menu(Settings::default());
    let rows: Vec<Row> = [Press::Up, Press::Up, Press::Up, Press::Up, Press::Up, Press::Down]
        .into_iter()
        .map(|press| {
            assert_eq!(menu.press(press), Outcome::Nothing, "cambiare riga non cambia le scelte");
            menu.row()
        })
        .collect();
    assert_eq!(rows, [Row::Sound, Row::Ambience, Row::Pace, Row::Blossoms, Row::Blossoms, Row::Pace]);
    press_all(&mut menu, &[Press::Down, Press::Down, Press::Down, Press::Down]);
    assert_eq!(menu.row(), Row::Play);
}

#[test]
fn the_rows_follow_one_another_under_the_title_and_each_has_its_line_of_words_on_top() {
    assert_eq!(Row::ALL.map(Row::index), [0, 1, 2, 3, 4]);
    assert_eq!(Row::ALL.map(Row::label), ["Blossoms", "Pace", "Ambience", "Sound", "Play"]);
    let paper = MenuView::PAPER;
    let bands = Row::ALL.map(Row::band);
    let top = |area: Area| area.y + area.half_height;
    let bottom = |area: Area| area.y - area.half_height;
    assert!(MenuView::TITLE_Y > top(bands[0]), "il titolo sta sopra la prima riga");
    assert!(MenuView::TITLE_Y + WORDS_HALF < top(paper));
    assert!(bottom(bands[4]) > bottom(paper));
    for (row, pair) in Row::ALL.into_iter().zip(bands.windows(2)) {
        assert!(close(bottom(pair[0]), top(pair[1])), "le righe si toccano: {row:?}");
    }
    for (row, band) in Row::ALL.into_iter().zip(bands) {
        assert_eq!((band.x, band.half_width), (paper.x, paper.half_width), "da un bordo all'altro");
        assert!(top(band) >= row.y() + WORDS_HALF - 0.1, "le parole stanno in cima alla riga: {row:?}");
        assert!(band.contains(0.0, row.y()));
    }
}

#[test]
fn every_row_writes_its_name_and_its_value_with_signs_where_the_value_can_change() {
    let breeze =
        menu(Settings { pace: Pace::Breeze, ambience: false, ..Settings::default() }.with_blossoms(6));
    let lines = view(&breeze).lines;
    let line = |label, value, less, more| Line { label, value, less, more };
    assert_eq!(
        lines,
        [
            line("Blossoms", Some("6"), true, false),
            line("Pace", Some("Breeze"), false, true),
            line("Ambience", Some("Off"), true, true),
            line("Sound", Some("On"), true, true),
            line("Play", None, false, false),
        ]
    );
    let lines = view(&menu(Settings::default().with_blossoms(2))).lines;
    assert_eq!((lines[0].value, lines[0].less, lines[0].more), (Some("2"), false, true));
    let storm = menu(Settings { pace: Pace::Storm, ..Settings::default() });
    assert_eq!(view(&storm).lines[1], line("Pace", Some("Storm"), true, false));
    assert_eq!(view(&menu(Settings::default())).lines[1].value, Some("Steady"));
}

#[test]
fn left_right_or_enter_switch_the_sound_on_its_row() {
    let mut menu = menu(Settings::default());
    menu.press(Press::Up);
    assert_eq!(menu.row(), Row::Sound);
    let silent = Settings { sound: false, ..Settings::default() };
    assert_eq!(menu.press(Press::Left), Outcome::Changed(silent));
    assert_eq!(view(&menu).lines[Row::Sound.index()].value, Some("Off"));
    assert_eq!(menu.press(Press::Right), Outcome::Changed(Settings::default()));
    assert_eq!(menu.press(Press::Confirm), Outcome::Changed(silent));
    assert_eq!(menu.press(Press::Back), Outcome::Close(Exit::Resume), "il suono non cambia le regole");
}

#[test]
fn the_marker_glides_to_the_chosen_row_instead_of_jumping() {
    let mut menu = menu(Settings::default());
    press_all(&mut menu, &[Press::Up, Press::Up]);
    assert_eq!(view(&menu).chosen, Row::Play.y(), "finché non passa il tempo resta dov'era");
    menu.advance(Duration::from_millis(50));
    let moving = view(&menu);
    assert!(moving.chosen > Row::Play.y() && moving.chosen < Row::Ambience.y(), "{}", moving.chosen);
    let (play, ambience) = (Row::Play.band(), Row::Ambience.band());
    assert!(moving.wash.y > play.y && moving.wash.y < ambience.y, "anche la velatura scorre");
    assert!(moving.focus[Row::Ambience.index()] > 0.0 && moving.focus[Row::Play.index()] < 1.0);
    settle(&mut menu);
    assert!(close(view(&menu).chosen, Row::Ambience.y()));
    assert!(
        close(view(&menu).wash.y, ambience.y) && close(view(&menu).wash.half_height, ambience.half_height)
    );
    assert!(close(view(&menu).focus[Row::Ambience.index()], 1.0));
}

#[test]
fn left_and_right_change_the_blossoms_in_play_from_two_to_six_and_say_so() {
    let mut menu = menu(Settings::default());
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up, Press::Up]);
    assert_eq!(menu.row(), Row::Blossoms);
    let outcomes = press_all(&mut menu, &[Press::Right, Press::Right, Press::Right]);
    let six = Settings::default().with_blossoms(6);
    assert_eq!(
        outcomes,
        [Outcome::Changed(Settings::default().with_blossoms(5)), Outcome::Changed(six), Outcome::Nothing],
        "oltre sei non si va, e non c'è niente da salvare"
    );
    let outcomes = press_all(&mut menu, &[Press::Left, Press::Left, Press::Left, Press::Left, Press::Left]);
    assert_eq!(outcomes.last(), Some(&Outcome::Nothing), "sotto due non si va");
    assert_eq!(menu.settings().blossoms, 2);
}

#[test]
fn the_blossoms_in_play_open_and_light_up_while_the_others_close_into_buds() {
    let mut menu = menu(Settings::default().with_blossoms(3));
    let row = flowers(&view(&menu));
    assert_eq!(row.len(), 6);
    let images: Vec<Image> = row.iter().map(|sprite| sprite.image).collect();
    assert_eq!(images, Variety::ALL.map(Image::Blossom), "i sei posti nell'ordine di entrata");
    assert!(row.windows(2).all(|pair| close(pair[1].x - pair[0].x, FLOWERS_STEP)), "in fila");
    let open: Vec<f32> = row.iter().map(|sprite| sprite.bloom.open).collect();
    assert_eq!(open, [1.0, 1.0, 1.0, BUD_OPEN, BUD_OPEN, BUD_OPEN]);
    assert!(row[0].scale_x > row[5].scale_x, "un bocciolo è più piccolo");
    assert!(row[0].opacity > row[5].opacity, "e più spento");
    assert!(row.iter().all(|sprite| sprite.light == 0.0), "la riga non è scelta: nessuna luce");
    assert!(row.iter().all(|sprite| sprite.bloom.flutter.is_none()), "e niente fremito");

    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up, Press::Up, Press::Right]);
    menu.advance(Duration::from_millis(60));
    let opening = flowers(&view(&menu))[3].bloom.open;
    assert!(opening > BUD_OPEN && opening < 1.0, "il quarto si apre piano: {opening}");
    settle(&mut menu);
    let row = flowers(&view(&menu));
    assert!(close(row[3].bloom.open, 1.0));
    assert!(row[..4].iter().all(|sprite| sprite.light > 0.0 && sprite.bloom.flutter.is_some()));
    assert!(row[4..].iter().all(|sprite| sprite.light < 1e-3 && sprite.bloom.flutter.is_none()));
}

#[test]
fn left_and_right_change_the_pace_one_level_at_a_time_from_breeze_to_storm() {
    let mut menu = menu(Settings::default());
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up]);
    assert_eq!(menu.row(), Row::Pace);
    let outcomes = press_all(&mut menu, &[Press::Right, Press::Right, Press::Right]);
    let at = |pace| Outcome::Changed(Settings { pace, ..Settings::default() });
    assert_eq!(outcomes, [at(Pace::Brisk), at(Pace::Storm), Outcome::Nothing]);
    let outcomes = press_all(&mut menu, &[Press::Left, Press::Left, Press::Left, Press::Left, Press::Left]);
    assert_eq!(outcomes[3], at(Pace::Breeze));
    assert_eq!(outcomes[4], Outcome::Nothing, "sotto la brezza non si va");
}

#[test]
fn the_leaves_light_up_as_many_as_the_level_of_the_pace() {
    let mut menu = menu(Settings { pace: Pace::Gentle, ..Settings::default() });
    let leaves = view(&menu).leaves;
    assert_eq!(leaves.map(|leaf| leaf.lit), [1.0, 1.0, 0.0, 0.0, 0.0]);
    assert!(leaves.windows(2).all(|pair| close(pair[1].x - pair[0].x, LEAVES_STEP)));
    assert!(leaves.windows(2).all(|pair| pair[0].angle * pair[1].angle < 0.0), "alternate sopra e sotto");
    assert!(leaves.iter().all(|leaf| leaf.y == PACE_Y), "attaccate al rametto");
    assert!(leaves.iter().all(|leaf| leaf.y < Row::Pace.y()), "sotto il nome della velocità");
    assert!(leaves.iter().all(|leaf| close(leaf.angle.abs(), LEAF_ANGLE)), "ferme: la riga non è scelta");
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up, Press::Right, Press::Right, Press::Right]);
    settle(&mut menu);
    let lit: Vec<bool> = view(&menu).leaves.iter().map(|leaf| close(leaf.lit, 1.0)).collect();
    assert_eq!(lit, [true; 5], "la tempesta ha cinque foglie");
    menu.advance(Duration::from_millis(700));
    assert!(view(&menu).leaves.iter().any(|leaf| !close(leaf.angle.abs(), LEAF_ANGLE)), "ondeggiano");
}

#[test]
fn the_petal_falls_along_its_column_faster_at_a_faster_pace() {
    let column = MenuView::PACE_COLUMN;
    let fallen = |pace| {
        let mut menu = Menu::new(Settings { pace, ..Settings::default() });
        menu.advance(Duration::from_millis(400));
        petal(&view(&menu))
    };
    let (breeze, storm) = (fallen(Pace::Breeze), fallen(Pace::Storm));
    let top = column.y + column.half_height;
    assert!(storm.y < breeze.y, "la tempesta lo porta più in basso nello stesso tempo");
    assert!(breeze.y < top && storm.y > column.y - column.half_height);
    assert!((breeze.x - column.x).abs() <= PETAL_SWING + 1e-3, "ondeggia senza uscire dalla colonna");
    assert_eq!(breeze.image, Image::Petal(0, Tint::Blossom(PETAL_TINT)));
    assert!(close(fall_seconds(Pace::Steady), 2.0), "alla velocità di sempre ci mette due secondi");

    let mut menu = Menu::new(Settings::default());
    menu.advance(Duration::from_millis(1));
    assert!(petal(&view(&menu)).opacity < 0.01, "entra trasparente");
    menu.advance(Duration::from_secs(1));
    assert!(close(petal(&view(&menu)).opacity, 1.0), "a metà caduta si vede tutto");
    menu.advance(Duration::from_millis(1100));
    assert!(petal(&view(&menu)).y > column.y, "poi ricomincia dall'alto");
}

#[test]
fn the_ambience_switches_with_left_right_or_enter_and_the_bird_falls_asleep_slowly() {
    let mut menu = menu(Settings::default());
    assert_eq!(view(&menu).bird.awake, 1.0);
    press_all(&mut menu, &[Press::Up, Press::Up]);
    assert_eq!(menu.row(), Row::Ambience);
    let off = Settings { ambience: false, ..Settings::default() };
    assert_eq!(menu.press(Press::Left), Outcome::Changed(off));
    assert_eq!(menu.press(Press::Right), Outcome::Changed(Settings::default()));
    assert_eq!(menu.press(Press::Confirm), Outcome::Changed(off));
    menu.advance(Duration::from_millis(200));
    let dozing = view(&menu).bird;
    assert!(dozing.awake > 0.3 && dozing.awake < 1.0, "si addormenta piano: {}", dozing.awake);
    settle(&mut menu);
    let asleep = view(&menu).bird;
    assert!(asleep.awake < 1e-3);
    assert!(asleep.song < 1e-3, "chi dorme non canta");
    assert!(close(asleep.y, BIRD_Y), "poggia sul ramo della sua riga");
    assert!(Row::Ambience.band().contains(asleep.x, asleep.y) && asleep.y < Row::Ambience.y() - 0.5);
}

#[test]
fn an_awake_bird_breathes_and_sings_now_and_then() {
    let mut menu = menu(Settings::default());
    let mut songs = Vec::new();
    let mut breaths = Vec::new();
    for _ in 0..40 {
        menu.advance(Duration::from_millis(50));
        let bird = view(&menu).bird;
        songs.push(bird.song);
        breaths.push(bird.breath);
    }
    assert!(songs.iter().any(|song| *song > 0.9) && songs.iter().any(|song| *song < 0.1));
    assert!(breaths.iter().all(|breath| (breath - 1.0).abs() < 0.05));
    assert!(breaths.iter().any(|breath| *breath > 1.01) && breaths.iter().any(|breath| *breath < 0.99));
}

#[test]
fn the_pair_on_play_drops_into_its_column_lands_and_comes_back_with_other_blossoms() {
    let mut menu = Menu::new(Settings::default().with_blossoms(2));
    menu.advance(Duration::from_millis(100));
    let [satellite, pivot] = pair(&view(&menu));
    assert!(close(satellite.y - pivot.y, PAIR_SCALE), "il satellite sta sopra il perno");
    assert_eq!(
        (satellite.image, pivot.image),
        (Image::Blossom(Variety::Second), Image::Blossom(Variety::First))
    );
    assert!(satellite.y > pivot.y && pivot.opacity > 0.0, "entra dall'alto della colonna");
    let column = MenuView::PLAY_COLUMN;
    let mut entering = Menu::new(Settings::default());
    entering.advance(Duration::from_millis(1));
    let [_, first] = pair(&view(&entering));
    assert!(first.y > column.y + column.half_height && first.opacity < 0.1, "da fuori, trasparente");
    menu.advance(Duration::from_secs_f32(DROP_SECONDS * DROP_FALL));
    let [_, landed] = pair(&view(&menu));
    assert!(close(landed.y, column.y - column.half_height + PAIR_SCALE * 0.5), "si posa sul fondo");
    assert!(close(landed.opacity, 1.0));
    menu.advance(Duration::from_secs_f32(DROP_SECONDS * (1.0 - DROP_FALL)));
    let [satellite, pivot] = pair(&view(&menu));
    assert!(pivot.y > landed.y, "la coppia dopo ricomincia dall'alto");
    assert_eq!(
        (satellite.image, pivot.image),
        (Image::Blossom(Variety::First), Image::Blossom(Variety::Second))
    );
}

#[test]
fn enter_or_back_close_the_menu_and_the_game_resumes_when_the_rules_have_not_changed() {
    let mut menu = menu(Settings::default());
    assert_eq!(menu.press(Press::Confirm), Outcome::Close(Exit::Resume));
    assert!(!menu.is_open());
    assert_eq!(menu.press(Press::Up), Outcome::Nothing, "a menu chiuso i tasti non contano");
    assert_eq!(menu.row(), Row::Play);
    menu.open();
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Left]);
    assert_eq!(menu.press(Press::Back), Outcome::Close(Exit::Resume), "l'ambiente non cambia le regole");
    assert!(!menu.settings().ambience);
}

#[test]
fn a_new_game_begins_when_the_choices_change_the_rules_but_not_when_they_change_back() {
    let mut menu = menu(Settings::default());
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up, Press::Up, Press::Right]);
    assert_eq!(menu.press(Press::Back), Outcome::Close(Exit::NewGame));
    menu.open();
    assert_eq!(
        menu.press(Press::Confirm),
        Outcome::Close(Exit::Resume),
        "la partita nuova ha già cinque fiori"
    );
    menu.open();
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up, Press::Right, Press::Left]);
    assert_eq!(
        menu.press(Press::Back),
        Outcome::Close(Exit::Resume),
        "avanti e indietro: le regole sono le stesse"
    );
}

#[test]
fn enter_or_arrows_outside_their_rows_change_nothing() {
    let mut menu = menu(Settings::default());
    assert_eq!(press_all(&mut menu, &[Press::Left, Press::Right]), [Outcome::Nothing, Outcome::Nothing]);
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up]);
    assert_eq!(menu.press(Press::Confirm), Outcome::Nothing, "invio sulla velocità non avvia");
    press_all(&mut menu, &[Press::Up]);
    assert_eq!(menu.press(Press::Confirm), Outcome::Nothing, "né sui fiori");
    assert!(menu.is_open());
    assert_eq!(menu.settings(), Settings::default());
}

#[test]
fn a_closed_menu_rolls_up_and_reopens_on_play_with_nothing_halfway() {
    let mut menu = menu(Settings::default());
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up, Press::Up, Press::Left]);
    menu.press(Press::Back);
    menu.advance(Duration::from_secs_f32(UNROLL_SECONDS / 2.0));
    assert!(close(view(&menu).unrolled, 0.5), "si arrotola");
    menu.advance(Duration::from_secs(1));
    assert_eq!(menu.view(), None, "arrotolato non si disegna");
    menu.open();
    menu.open();
    assert_eq!(menu.row(), Row::Play);
    menu.advance(Duration::from_secs(1));
    let view = view(&menu);
    assert_eq!(view.chosen, Row::Play.y());
    assert_eq!(
        flowers(&view).iter().map(|sprite| sprite.bloom.open).collect::<Vec<_>>(),
        [1.0, 1.0, 1.0, BUD_OPEN, BUD_OPEN, BUD_OPEN]
    );
}

#[test]
fn the_sound_shortcut_works_with_the_menu_open_or_closed_without_touching_the_rules() {
    let mut menu = menu(Settings::default());
    assert!(!menu.toggle_sound().sound);
    menu.press(Press::Confirm);
    assert!(menu.toggle_sound().sound);
    assert!(menu.settings().sound);
    menu.open();
    menu.toggle_sound();
    assert_eq!(menu.press(Press::Confirm), Outcome::Close(Exit::Resume));
}

#[test]
fn the_time_of_the_animations_starts_again_after_a_minute() {
    let mut menu = menu(Settings::default());
    for _ in 0..70 {
        menu.advance(Duration::from_secs(1));
    }
    assert!(view(&menu).time < TIME_WRAP);
    assert!(menu.drop < 1.0 && menu.fall < 1.0);
}

#[test]
fn the_images_stay_on_the_paper_right_of_the_marker_and_under_the_words_of_their_row() {
    let paper = MenuView::PAPER;
    let view = view(&menu(Settings::default().with_blossoms(6)));
    let inside = |x: f32, y: f32, margin: f32| {
        (x - paper.x).abs() + margin <= paper.half_width
            && (y - paper.y).abs() + margin <= paper.half_height
            && x - margin > MenuView::MARKER_X
    };
    let under = |row: Row, y: f32, margin: f32| {
        let band = row.band();
        y + margin < row.y() - WORDS_HALF + 0.2 && y - margin >= band.y - band.half_height - 0.1
    };
    for sprite in view.flowers {
        assert!(inside(sprite.x, sprite.y, 0.47 * sprite.scale_x), "{sprite:?}");
        assert!(under(Row::Blossoms, sprite.y, 0.47 * sprite.scale_x), "{sprite:?}");
    }
    assert!(inside(view.petal.x, view.petal.y, 0.47 * view.petal.scale_x));
    for leaf in view.leaves {
        assert!(inside(leaf.x, leaf.y, 0.6), "{leaf:?}");
        assert!(under(Row::Pace, leaf.y, 0.45), "{leaf:?}");
    }
    assert!(inside(view.bird.x, view.bird.y, 0.6));
    let column = MenuView::PACE_COLUMN;
    assert!(inside(column.x, column.y, column.half_width.max(column.half_height)));
    assert!(under(Row::Pace, column.y, column.half_height));
    let column = MenuView::PLAY_COLUMN;
    assert!(inside(column.x, column.y, column.half_width.max(column.half_height)));
    assert!(close(column.x, MenuView::VALUE_X), "la coppia scende dove le altre righe hanno il valore");
}

#[test]
fn the_signs_and_the_values_have_room_between_the_names_and_the_edge_of_the_paper() {
    let (less, more, value) = (MenuView::LESS_X, MenuView::MORE_X, MenuView::VALUE_X);
    assert!(close(value - less, more - value), "il valore sta a metà tra i segni");
    assert!(less + ARROW_HALF <= value - VALUE_HALF + 1e-3, "le aree da toccare non si coprono");
    assert!(value + VALUE_HALF <= more - ARROW_HALF + 1e-3);
    assert!(more + ARROW_HALF <= MenuView::PAPER.half_width);
    const { assert!(MenuView::MARKER_X < MenuView::LABEL_X) };
}

#[test]
fn an_area_contains_the_points_up_to_its_edges() {
    let area = Area { x: 1.0, y: -1.0, half_width: 0.5, half_height: 0.25 };
    assert!(area.contains(1.0, -1.0));
    assert!(area.contains(1.5, -0.75), "il bordo è dentro");
    assert!(!area.contains(1.6, -1.0));
    assert!(!area.contains(1.0, -0.7));
}

#[test]
fn tapping_a_flower_makes_it_the_last_in_play_but_never_fewer_than_two() {
    let mut menu = menu(Settings::default().with_blossoms(6));
    assert_eq!(view(&menu).flowers[2].y, FLOWERS_Y);
    let flower = |menu: &Menu, index: usize| view(menu).flowers[index];
    let third = flower(&menu, 2);
    assert_eq!(
        menu.tap(third.x + 0.2, third.y - 0.3),
        Outcome::Changed(Settings::default().with_blossoms(3))
    );
    assert_eq!(menu.row(), Row::Blossoms, "il tocco sceglie anche la riga");
    let sixth = flower(&menu, 5);
    assert_eq!(menu.tap(sixth.x, sixth.y), Outcome::Changed(Settings::default().with_blossoms(6)));
    let first = flower(&menu, 0);
    assert_eq!(menu.tap(first.x, first.y), Outcome::Changed(Settings::default().with_blossoms(2)));
    assert_eq!(menu.tap(first.x, first.y), Outcome::Nothing, "già due: non cambia niente");
    let second = flower(&menu, 1);
    assert_eq!(menu.tap(second.x, second.y), Outcome::Nothing, "il secondo dà due fiori, come il primo");
    assert_eq!(menu.settings().blossoms, 2);
}

#[test]
fn tapping_a_leaf_gives_its_pace_from_breeze_to_storm() {
    let mut menu = menu(Settings::default());
    for (level, leaf) in (1..=5).zip(view(&menu).leaves).rev() {
        // A metà della foglia, dove la tocca un dito.
        let (x, y) = (leaf.x + 0.2, leaf.y + 0.1 * leaf.angle.signum());
        let outcome = menu.tap(x, y);
        let Outcome::Changed(settings) = outcome else {
            panic!("ogni foglia cambia la velocità: {outcome:?}")
        };
        assert_eq!(settings.pace.level(), level);
        assert_eq!(menu.row(), Row::Pace);
    }
    assert_eq!(menu.settings().pace, Pace::from_level(1).unwrap(), "l'ultima toccata è la prima foglia");
    let leaves = view(&menu).leaves;
    let fourth = leaves[3];
    let Outcome::Changed(settings) = menu.tap(fourth.x + 0.2, fourth.y) else { panic!("la quarta foglia") };
    assert_eq!(settings.pace.level(), 4);
}

#[test]
fn tapping_the_column_of_the_petal_or_beyond_the_leaves_only_chooses_the_row() {
    let mut menu = menu(Settings::default());
    let column = MenuView::PACE_COLUMN;
    assert_eq!(menu.tap(column.x, column.y), Outcome::Nothing);
    assert_eq!(menu.row(), Row::Pace);
    let last = view(&menu).leaves[4];
    assert_eq!(menu.tap(last.x + 0.2 + LEAVES_STEP, last.y), Outcome::Nothing);
    assert_eq!(menu.settings(), Settings::default());
}

#[test]
fn tapping_the_bird_wakes_it_or_puts_it_to_sleep() {
    let mut menu = menu(Settings::default());
    let bird = view(&menu).bird;
    let asleep = Settings { ambience: false, ..Settings::default() };
    assert_eq!(menu.tap(bird.x, bird.y + 0.3), Outcome::Changed(asleep));
    assert_eq!(menu.row(), Row::Ambience);
    assert_eq!(menu.tap(bird.x + 0.5, bird.y), Outcome::Changed(Settings::default()));
    assert_eq!(
        menu.tap(MenuView::PAPER.half_width - 0.1, bird.y),
        Outcome::Nothing,
        "lontano dall'uccellino"
    );
}

#[test]
fn tapping_the_pair_of_play_closes_the_menu_and_the_rest_of_its_row_does_not() {
    let mut menu = menu(Settings::default());
    menu.press(Press::Up);
    let column = MenuView::PLAY_COLUMN;
    let below = column.y - column.half_height - 0.2;
    assert_eq!(menu.tap(column.x - 1.5, below), Outcome::Nothing, "sotto il nome, lontano dalla coppia");
    assert_eq!(menu.row(), Row::Play);
    assert!(menu.is_open());
    assert_eq!(menu.tap(column.x, column.y - column.half_height), Outcome::Close(Exit::Resume));
    assert!(!menu.is_open());
}

#[test]
fn a_new_game_begins_when_taps_change_the_rules() {
    let mut menu = menu(Settings::default());
    let third = view(&menu).flowers[2];
    menu.tap(third.x, third.y);
    let column = MenuView::PLAY_COLUMN;
    assert_eq!(menu.tap(column.x, column.y), Outcome::Close(Exit::NewGame));
}

#[test]
fn taps_off_the_paper_or_with_the_menu_closed_do_nothing() {
    let mut menu = menu(Settings::default());
    let paper = MenuView::PAPER;
    assert_eq!(menu.tap(paper.half_width + 0.1, 0.0), Outcome::Nothing);
    assert_eq!(menu.tap(0.0, paper.half_height + 0.1), Outcome::Nothing);
    assert_eq!(menu.row(), Row::Play, "fuori dalla carta non si sceglie niente");
    // Il titolo non è una riga.
    assert_eq!(menu.tap(0.0, MenuView::TITLE_Y), Outcome::Nothing);
    assert_eq!(menu.row(), Row::Play);
    menu.press(Press::Back);
    let first = view(&menu).flowers[0];
    assert_eq!(menu.tap(first.x, first.y), Outcome::Nothing);
    assert_eq!(menu.settings(), Settings::default());
}

#[test]
fn tapping_the_signs_lowers_or_raises_the_value_of_their_row() {
    let mut menu = menu(Settings::default());
    let less = |row: Row| (MenuView::LESS_X, row.y());
    let more = |row: Row| (MenuView::MORE_X, row.y());
    let tap = |menu: &mut Menu, (x, y): (f32, f32)| menu.tap(x, y);
    assert_eq!(tap(&mut menu, more(Row::Blossoms)), Outcome::Changed(Settings::default().with_blossoms(5)));
    assert_eq!(menu.row(), Row::Blossoms, "il tocco sceglie la riga");
    assert_eq!(tap(&mut menu, less(Row::Blossoms)), Outcome::Changed(Settings::default()));
    let slower = Settings { pace: Pace::Gentle, ..Settings::default() };
    assert_eq!(tap(&mut menu, less(Row::Pace)), Outcome::Changed(slower));
    assert_eq!(menu.row(), Row::Pace);
    assert_eq!(tap(&mut menu, more(Row::Pace)), Outcome::Changed(Settings::default()));
    let quiet = Settings { ambience: false, ..Settings::default() };
    assert_eq!(tap(&mut menu, more(Row::Ambience)), Outcome::Changed(quiet));
    assert_eq!(tap(&mut menu, less(Row::Ambience)), Outcome::Changed(Settings::default()));
    let silent = Settings { sound: false, ..Settings::default() };
    assert_eq!(tap(&mut menu, less(Row::Sound)), Outcome::Changed(silent));
    assert_eq!(menu.row(), Row::Sound);
    // Un dito non è preciso: il segno si prende anche un po' accanto e un po' sopra.
    let (x, y) = more(Row::Sound);
    assert_eq!(menu.tap(x + 0.25, y + 0.25), Outcome::Changed(Settings::default()));
}

#[test]
fn tapping_the_value_switches_the_ambience_or_the_sound_and_only_chooses_the_other_rows() {
    let mut menu = menu(Settings::default());
    let value = |row: Row| (MenuView::VALUE_X, row.y());
    let tap = |menu: &mut Menu, (x, y): (f32, f32)| menu.tap(x, y);
    let quiet = Settings { ambience: false, ..Settings::default() };
    assert_eq!(tap(&mut menu, value(Row::Ambience)), Outcome::Changed(quiet));
    assert_eq!(tap(&mut menu, value(Row::Sound)), Outcome::Changed(Settings { sound: false, ..quiet }));
    assert_eq!(tap(&mut menu, value(Row::Blossoms)), Outcome::Nothing, "il numero ha i segni ai lati");
    assert_eq!(menu.row(), Row::Blossoms);
    assert_eq!(tap(&mut menu, value(Row::Pace)), Outcome::Nothing);
    assert_eq!(menu.row(), Row::Pace);
}

#[test]
fn tapping_a_name_chooses_its_row_and_the_name_of_play_starts_the_game() {
    let mut menu = menu(Settings::default());
    for row in [Row::Blossoms, Row::Pace, Row::Ambience, Row::Sound] {
        assert_eq!(menu.tap(MenuView::LABEL_X + 0.5, row.y()), Outcome::Nothing);
        assert_eq!(menu.row(), row);
    }
    // Tra il nome e il segno ‹ non c'è niente da cambiare.
    assert_eq!(menu.tap(MenuView::LESS_X - ARROW_HALF - 0.05, Row::Pace.y()), Outcome::Nothing);
    assert_eq!(menu.settings(), Settings::default());
    assert_eq!(menu.tap(MenuView::LABEL_X + 0.5, Row::Play.y()), Outcome::Close(Exit::Resume));
    assert!(!menu.is_open());
}

#[test]
fn the_mouse_chooses_the_row_it_passes_over() {
    let mut menu = menu(Settings::default());
    menu.hover(MenuView::LABEL_X, Row::Pace.y());
    assert_eq!(menu.row(), Row::Pace);
    let bird = view(&menu).bird;
    menu.hover(bird.x, bird.y);
    assert_eq!(menu.row(), Row::Ambience, "anche sopra l'immagine della riga");
    menu.hover(0.0, MenuView::TITLE_Y);
    assert_eq!(menu.row(), Row::Ambience, "sopra il titolo resta la riga di prima");
    menu.hover(MenuView::PAPER.half_width + 0.5, Row::Sound.y());
    assert_eq!(menu.row(), Row::Ambience, "fuori dalla carta anche");
    assert_eq!(menu.settings(), Settings::default(), "passare sopra non cambia niente");
    menu.press(Press::Back);
    menu.hover(MenuView::LABEL_X, Row::Sound.y());
    assert_eq!(menu.row(), Row::Ambience, "a menu chiuso il mouse non conta");
}

#[test]
fn between_two_rows_the_values_are_on_the_way_from_one_to_the_other() {
    assert_eq!(between_rows(0.0, Row::y), Row::Blossoms.y());
    assert!(close(between_rows(3.5, Row::y), f32::midpoint(Row::Sound.y(), Row::Play.y())));
    assert_eq!(between_rows(4.0, Row::y), Row::Play.y());
    assert_eq!(between_rows(-1.0, Row::y), Row::Blossoms.y(), "oltre la prima resta sulla prima");
    assert_eq!(between_rows(9.0, Row::y), Row::Play.y(), "oltre l'ultima sull'ultima");
}
