#![allow(clippy::float_cmp, reason = "the expected values are computed with the same operations")]

use super::*;

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-3
}

/// A menu already fully unrolled.
fn menu(settings: Settings) -> Menu {
    let mut menu = Menu::new(settings);
    menu.advance(Duration::from_secs(1));
    menu
}

fn view(menu: &Menu) -> MenuView {
    menu.view().expect("the menu is visible")
}

/// Lets every transition reach its target.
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
    assert_eq!(menu.view(), None, "before the first frame it is still rolled up");
    menu.advance(Duration::from_secs_f32(UNROLL_SECONDS / 2.0));
    let half = view(&menu);
    assert!(close(half.unrolled, 0.5), "at half time it is half unrolled: {}", half.unrolled);
    menu.advance(Duration::from_secs(1));
    assert_eq!(view(&menu).unrolled, 1.0);
    assert_eq!(view(&menu).chosen, Sheet::PLAIN.y(Row::Play), "the marker is already on the chosen row");
    assert_eq!(view(&menu).wash, Sheet::PLAIN.band(Row::Play), "and so is the wash");
    assert_eq!(view(&menu).focus, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn up_and_down_choose_the_row_and_stop_at_the_ends() {
    let mut menu = menu(Settings::default());
    let rows: Vec<Row> = [Press::Up, Press::Up, Press::Up, Press::Up, Press::Up, Press::Down]
        .into_iter()
        .map(|press| {
            assert_eq!(menu.press(press), Outcome::Nothing, "changing row does not change the choices");
            menu.row()
        })
        .collect();
    assert_eq!(rows, [Row::Sound, Row::Ambience, Row::Pace, Row::Blossoms, Row::Blossoms, Row::Pace]);
    press_all(&mut menu, &[Press::Down, Press::Down, Press::Down, Press::Down]);
    assert_eq!(menu.row(), Row::Play);
}

#[test]
fn the_rows_follow_one_another_under_the_title_and_each_has_its_line_of_words_on_top() {
    assert_eq!(Row::ALL.map(Row::index), [0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(
        Row::ALL.map(Row::label),
        ["Blossoms", "Pace", "Garden", "Ambience", "Sound", "Statistics", "Play"]
    );
    assert_eq!(Sheet::PLAIN.rows(), [Row::Blossoms, Row::Pace, Row::Ambience, Row::Sound, Row::Play]);
    assert_eq!(
        Sheet::ATLAS.rows(),
        [Row::Blossoms, Row::Pace, Row::Garden, Row::Ambience, Row::Sound, Row::Play],
        "with the atlas the arena row is below the speed"
    );
    assert_eq!(
        Sheet::PLAIN.with_statistics().rows(),
        [Row::Blossoms, Row::Pace, Row::Ambience, Row::Sound, Row::Statistics, Row::Play],
        "the desktop app's statistics are above Play"
    );
    assert_eq!(Sheet::ATLAS.with_statistics().rows(), Row::ALL);
    for sheet in [Sheet::PLAIN, Sheet::ATLAS, Sheet::PLAIN.with_statistics(), Sheet::ATLAS.with_statistics()]
    {
        let paper = sheet.paper();
        let bands: Vec<Area> = sheet.rows().iter().map(|row| sheet.band(*row)).collect();
        let top = |area: Area| area.y + area.half_height;
        let bottom = |area: Area| area.y - area.half_height;
        assert!(sheet.title_y() > top(bands[0]), "the title is above the first row");
        assert!(sheet.title_y() + WORDS_HALF < top(paper));
        assert!(bottom(bands[bands.len() - 1]) > bottom(paper));
        for (row, pair) in sheet.rows().iter().zip(bands.windows(2)) {
            assert!(close(bottom(pair[0]), top(pair[1])), "the rows touch: {row:?}");
        }
        for (row, band) in sheet.rows().iter().zip(bands) {
            let y = sheet.y(*row);
            assert_eq!((band.x, band.half_width), (paper.x, paper.half_width), "from one edge to the other");
            assert!(top(band) >= y + WORDS_HALF - 0.1, "the words are at the top of the row: {row:?}");
            assert!(band.contains(0.0, y));
        }
    }
}

#[test]
fn the_atlas_lengthens_the_paper_and_moves_the_other_rows_apart_by_the_same_amount() {
    let (plain, atlas) = (Sheet::PLAIN, Sheet::ATLAS);
    let lift = atlas.paper().half_height - plain.paper().half_height;
    assert!(lift > 0.0);
    assert!(close(atlas.title_y() - plain.title_y(), lift), "the title moves up");
    for row in [Row::Blossoms, Row::Pace] {
        assert!(close(atlas.y(row) - plain.y(row), lift), "{row:?} moves up");
    }
    for row in [Row::Ambience, Row::Sound, Row::Play] {
        assert!(close(plain.y(row) - atlas.y(row), lift), "{row:?} moves down");
    }
    assert!(close(atlas.pace_column().y - plain.pace_column().y, lift));
    assert!(close(plain.play_column().y - atlas.play_column().y, lift));
    let band = atlas.band(Row::Garden);
    let map = atlas.atlas();
    assert!(
        map.y + map.half_height < atlas.y(Row::Garden) - WORDS_HALF + 0.1,
        "the atlas is below the words"
    );
    assert!(map.y - map.half_height > band.y - band.half_height, "and inside its row");
    assert!(map.half_width < atlas.paper().half_width, "and inside the paper");
    assert!(close(map.half_width / map.half_height, 360.0 / 135.0), "without distorting the world");
    assert!(!plain.has_atlas() && atlas.has_atlas());
    assert_eq!(Sheet::for_arenas(1), plain);
    assert_eq!(Sheet::for_arenas(2), atlas);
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
            line("Garden", Some("Japan"), false, false),
            line("Ambience", Some("Off"), true, true),
            line("Sound", Some("On"), true, true),
            line("Statistics", Some("Off"), true, true),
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
fn the_statistics_row_lengthens_the_paper_and_moves_the_other_rows_apart_by_the_same_amount() {
    // Given the paper without and with the statistics, with and without the atlas
    for plain in [Sheet::PLAIN, Sheet::ATLAS] {
        let more = plain.with_statistics();
        assert!(!plain.has_statistics() && more.has_statistics());
        assert_eq!(more.has_atlas(), plain.has_atlas());
        let lift = more.paper().half_height - plain.paper().half_height;
        // Then the paper grows by the height of a row of words, half above and half below
        assert!(close(lift, STATISTICS_HALF));
        assert!(close(more.title_y() - plain.title_y(), lift), "the title moves up");
        for row in [Row::Blossoms, Row::Pace, Row::Garden, Row::Ambience, Row::Sound] {
            assert!(close(more.y(row) - plain.y(row), lift), "{row:?} moves up");
        }
        assert!(close(plain.y(Row::Play) - more.y(Row::Play), lift), "Play moves down");
        assert!(close(more.pace_column().y - plain.pace_column().y, lift));
        assert!(close(plain.play_column().y - more.play_column().y, lift));
        assert!(close(more.atlas().y - plain.atlas().y, lift), "the atlas moves up with its row");
        // And the statistics row is as tall as the sound's, between it and Play
        let (sound, statistics) = (more.band(Row::Sound), more.band(Row::Statistics));
        assert!(close(statistics.half_height, sound.half_height));
        assert!(close(more.band(Row::Sound).y - sound.y, 0.0));
        assert!(close(
            sound.y - more.band(Row::Play).y,
            sound.half_height + more.band(Row::Play).half_height + 2.0 * STATISTICS_HALF
        ));
    }
}

#[test]
fn the_desktop_menu_turns_the_statistics_on_and_off_from_its_row() {
    // Given the desktop app's menu, opened on the statistics row
    let mut menu = Menu::closed(Settings::default()).with_statistics();
    assert!(menu.sheet().has_statistics());
    menu.open_on(Row::Statistics);
    menu.advance(Duration::from_secs(1));
    assert_eq!(menu.row(), Row::Statistics);
    assert_eq!(view(&menu).chosen, menu.sheet().y(Row::Statistics), "the marker is already there");
    // When the player presses right, left or Enter
    let on = Settings { statistics: true, ..Settings::default() };
    assert_eq!(menu.press(Press::Right), Outcome::Changed(on));
    assert_eq!(view(&menu).lines[Row::Statistics.index()].value, Some("On"));
    assert_eq!(menu.press(Press::Left), Outcome::Changed(Settings::default()));
    assert_eq!(menu.press(Press::Confirm), Outcome::Changed(on));
    // Then the statistics switch, without changing the rules
    assert_eq!(menu.press(Press::Back), Outcome::Close(Exit::Resume));
    // And on the paper of the browser the row is not there
    let mut browser = Menu::closed(Settings::default());
    browser.open_on(Row::Statistics);
    assert_eq!(browser.row(), Row::Play);
    browser.press(Press::Up);
    assert_eq!(browser.row(), Row::Sound, "from Play up to the sound");
}

#[test]
fn a_tap_on_the_value_of_the_statistics_switches_them() {
    let mut menu = Menu::new(Settings::default()).with_statistics();
    menu.advance(Duration::from_secs(1));
    let sheet = menu.sheet();
    let y = sheet.y(Row::Statistics);
    assert_eq!(
        menu.tap(MenuView::VALUE_X, y),
        Outcome::Changed(Settings { statistics: true, ..Settings::default() })
    );
    assert_eq!(menu.row(), Row::Statistics);
    assert_eq!(menu.tap(MenuView::LABEL_X, y), Outcome::Nothing, "the name only chooses the row");
    let band = sheet.band(Row::Statistics);
    assert_eq!(
        menu.tap(0.0, band.y - band.half_height + 0.05),
        Outcome::Nothing,
        "below the words there is no picture"
    );
    // The pictures of the other rows are where they are drawn.
    let play = sheet.play_column();
    assert!(matches!(menu.tap(play.x, play.y), Outcome::Close(_)), "the Play pair moved down with its row");
}

#[test]
fn with_the_atlas_and_the_statistics_a_dot_is_touched_where_it_is_drawn() {
    // Given a menu with two arenas and the statistics row
    let mut menu = Menu::with_arenas(Settings::default(), TWO).with_statistics();
    menu.advance(Duration::from_secs(1));
    let atlas = view(&menu).atlas.expect("two arenas");
    // When the dot of the second arena is touched where it is drawn
    let dot = atlas.dots[1];
    let outcome = menu.tap(dot.x, dot.y);
    // Then the second arena is chosen
    assert_eq!(outcome, Outcome::Changed(Settings { arena: 1, ..Settings::default() }));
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
    assert_eq!(menu.press(Press::Back), Outcome::Close(Exit::Resume), "the sound does not change the rules");
}

#[test]
fn the_marker_glides_to_the_chosen_row_instead_of_jumping() {
    let mut menu = menu(Settings::default());
    press_all(&mut menu, &[Press::Up, Press::Up]);
    assert_eq!(view(&menu).chosen, Sheet::PLAIN.y(Row::Play), "until time passes it stays where it was");
    menu.advance(Duration::from_millis(50));
    let moving = view(&menu);
    assert!(
        moving.chosen > Sheet::PLAIN.y(Row::Play) && moving.chosen < Sheet::PLAIN.y(Row::Ambience),
        "{}",
        moving.chosen
    );
    let (play, ambience) = (Sheet::PLAIN.band(Row::Play), Sheet::PLAIN.band(Row::Ambience));
    assert!(moving.wash.y > play.y && moving.wash.y < ambience.y, "the wash slides too");
    assert!(moving.focus[Row::Ambience.index()] > 0.0 && moving.focus[Row::Play.index()] < 1.0);
    settle(&mut menu);
    assert!(close(view(&menu).chosen, Sheet::PLAIN.y(Row::Ambience)));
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
        "it does not go beyond six, and there is nothing to save"
    );
    let outcomes = press_all(&mut menu, &[Press::Left, Press::Left, Press::Left, Press::Left, Press::Left]);
    assert_eq!(outcomes.last(), Some(&Outcome::Nothing), "it does not go below two");
    assert_eq!(menu.settings().blossoms, 2);
}

#[test]
fn the_blossoms_in_play_open_and_light_up_while_the_others_close_into_buds() {
    let mut menu = menu(Settings::default().with_blossoms(3));
    let row = flowers(&view(&menu));
    assert_eq!(row.len(), 6);
    let images: Vec<Image> = row.iter().map(|sprite| sprite.image).collect();
    assert_eq!(images, Variety::ALL.map(Image::Blossom), "the six slots in order of entry");
    assert!(row.windows(2).all(|pair| close(pair[1].x - pair[0].x, FLOWERS_STEP)), "in a line");
    let open: Vec<f32> = row.iter().map(|sprite| sprite.bloom.open).collect();
    assert_eq!(open, [1.0, 1.0, 1.0, BUD_OPEN, BUD_OPEN, BUD_OPEN]);
    assert!(row[0].scale_x > row[5].scale_x, "a bud is smaller");
    assert!(row[0].opacity > row[5].opacity, "and duller");
    assert!(row.iter().all(|sprite| sprite.light == 0.0), "the row is not chosen: no light");
    assert!(row.iter().all(|sprite| sprite.bloom.flutter.is_none()), "and no flutter");

    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up, Press::Up, Press::Right]);
    menu.advance(Duration::from_millis(60));
    let opening = flowers(&view(&menu))[3].bloom.open;
    assert!(opening > BUD_OPEN && opening < 1.0, "the fourth opens slowly: {opening}");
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
    assert_eq!(outcomes[4], Outcome::Nothing, "it does not go below the breeze");
}

#[test]
fn the_leaves_light_up_as_many_as_the_level_of_the_pace() {
    let mut menu = menu(Settings { pace: Pace::Gentle, ..Settings::default() });
    let leaves = view(&menu).leaves;
    assert_eq!(leaves.map(|leaf| leaf.lit), [1.0, 1.0, 0.0, 0.0, 0.0]);
    assert!(leaves.windows(2).all(|pair| close(pair[1].x - pair[0].x, LEAVES_STEP)));
    assert!(leaves.windows(2).all(|pair| pair[0].angle * pair[1].angle < 0.0), "alternating above and below");
    assert!(leaves.iter().all(|leaf| leaf.y == PACE_Y), "attached to the twig");
    assert!(leaves.iter().all(|leaf| leaf.y < Sheet::PLAIN.y(Row::Pace)), "below the name of the speed");
    assert!(leaves.iter().all(|leaf| close(leaf.angle.abs(), LEAF_ANGLE)), "still: the row is not chosen");
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up, Press::Right, Press::Right, Press::Right]);
    settle(&mut menu);
    let lit: Vec<bool> = view(&menu).leaves.iter().map(|leaf| close(leaf.lit, 1.0)).collect();
    assert_eq!(lit, [true; 5], "the storm has five leaves");
    menu.advance(Duration::from_millis(700));
    assert!(view(&menu).leaves.iter().any(|leaf| !close(leaf.angle.abs(), LEAF_ANGLE)), "they sway");
}

#[test]
fn the_petal_falls_along_its_column_faster_at_a_faster_pace() {
    let column = Sheet::PLAIN.pace_column();
    let fallen = |pace| {
        let mut menu = Menu::new(Settings { pace, ..Settings::default() });
        menu.advance(Duration::from_millis(400));
        petal(&view(&menu))
    };
    let (breeze, storm) = (fallen(Pace::Breeze), fallen(Pace::Storm));
    let top = column.y + column.half_height;
    assert!(storm.y < breeze.y, "the storm takes it lower in the same time");
    assert!(breeze.y < top && storm.y > column.y - column.half_height);
    assert!((breeze.x - column.x).abs() <= PETAL_SWING + 1e-3, "it sways without leaving the column");
    assert_eq!(breeze.image, Image::Petal(0, Tint::Blossom(PETAL_TINT)));
    assert!(close(fall_seconds(Pace::Steady), 2.0), "at the usual speed it takes two seconds");

    let mut menu = Menu::new(Settings::default());
    menu.advance(Duration::from_millis(1));
    assert!(petal(&view(&menu)).opacity < 0.01, "it enters transparent");
    menu.advance(Duration::from_secs(1));
    assert!(close(petal(&view(&menu)).opacity, 1.0), "halfway through the fall it is fully visible");
    menu.advance(Duration::from_millis(1100));
    assert!(petal(&view(&menu)).y > column.y, "then it starts again from the top");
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
    assert!(dozing.awake > 0.3 && dozing.awake < 1.0, "it falls asleep slowly: {}", dozing.awake);
    settle(&mut menu);
    let asleep = view(&menu).bird;
    assert!(asleep.awake < 1e-3);
    assert!(asleep.song < 1e-3, "who sleeps does not sing");
    assert!(close(asleep.y, BIRD_Y), "it rests on the branch of its row");
    assert!(
        Sheet::PLAIN.band(Row::Ambience).contains(asleep.x, asleep.y)
            && asleep.y < Sheet::PLAIN.y(Row::Ambience) - 0.5
    );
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
    assert!(close(satellite.y - pivot.y, PAIR_SCALE), "the satellite is above the pivot");
    assert_eq!(
        (satellite.image, pivot.image),
        (Image::Blossom(Variety::Second), Image::Blossom(Variety::First))
    );
    assert!(satellite.y > pivot.y && pivot.opacity > 0.0, "it enters from the top of the column");
    let column = Sheet::PLAIN.play_column();
    let mut entering = Menu::new(Settings::default());
    entering.advance(Duration::from_millis(1));
    let [_, first] = pair(&view(&entering));
    assert!(first.y > column.y + column.half_height && first.opacity < 0.1, "from outside, transparent");
    menu.advance(Duration::from_secs_f32(DROP_SECONDS * DROP_FALL));
    let [_, landed] = pair(&view(&menu));
    assert!(close(landed.y, column.y - column.half_height + PAIR_SCALE * 0.5), "it lands at the bottom");
    assert!(close(landed.opacity, 1.0));
    menu.advance(Duration::from_secs_f32(DROP_SECONDS * (1.0 - DROP_FALL)));
    let [satellite, pivot] = pair(&view(&menu));
    assert!(pivot.y > landed.y, "the next pair starts again from the top");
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
    assert_eq!(menu.press(Press::Up), Outcome::Nothing, "with the menu closed the keys do not count");
    assert_eq!(menu.row(), Row::Play);
    menu.open();
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Left]);
    assert_eq!(menu.press(Press::Back), Outcome::Close(Exit::Resume), "ambience does not change the rules");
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
        "the new game already has five blossoms"
    );
    menu.open();
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up, Press::Right, Press::Left]);
    assert_eq!(
        menu.press(Press::Back),
        Outcome::Close(Exit::Resume),
        "there and back: the rules are the same"
    );
}

#[test]
fn enter_or_arrows_outside_their_rows_change_nothing() {
    let mut menu = menu(Settings::default());
    assert_eq!(press_all(&mut menu, &[Press::Left, Press::Right]), [Outcome::Nothing, Outcome::Nothing]);
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up]);
    assert_eq!(menu.press(Press::Confirm), Outcome::Nothing, "enter on the speed does not start");
    press_all(&mut menu, &[Press::Up]);
    assert_eq!(menu.press(Press::Confirm), Outcome::Nothing, "nor on the blossoms");
    assert!(menu.is_open());
    assert_eq!(menu.settings(), Settings::default());
}

#[test]
fn a_closed_menu_rolls_up_and_reopens_on_play_with_nothing_halfway() {
    let mut menu = menu(Settings::default());
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up, Press::Up, Press::Left]);
    menu.press(Press::Back);
    menu.advance(Duration::from_secs_f32(UNROLL_SECONDS / 2.0));
    assert!(close(view(&menu).unrolled, 0.5), "it rolls up");
    menu.advance(Duration::from_secs(1));
    assert_eq!(menu.view(), None, "rolled up it is not drawn");
    menu.open();
    menu.open();
    assert_eq!(menu.row(), Row::Play);
    menu.advance(Duration::from_secs(1));
    let view = view(&menu);
    assert_eq!(view.chosen, Sheet::PLAIN.y(Row::Play));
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
    let paper = Sheet::PLAIN.paper();
    let view = view(&menu(Settings::default().with_blossoms(6)));
    let inside = |x: f32, y: f32, margin: f32| {
        (x - paper.x).abs() + margin <= paper.half_width
            && (y - paper.y).abs() + margin <= paper.half_height
            && x - margin > MenuView::MARKER_X
    };
    let under = |row: Row, y: f32, margin: f32| {
        let band = Sheet::PLAIN.band(row);
        y + margin < Sheet::PLAIN.y(row) - WORDS_HALF + 0.2 && y - margin >= band.y - band.half_height - 0.1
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
    let column = Sheet::PLAIN.pace_column();
    assert!(inside(column.x, column.y, column.half_width.max(column.half_height)));
    assert!(under(Row::Pace, column.y, column.half_height));
    let column = Sheet::PLAIN.play_column();
    assert!(inside(column.x, column.y, column.half_width.max(column.half_height)));
    assert!(close(column.x, MenuView::VALUE_X), "the pair comes down where the other rows have the value");
}

#[test]
fn the_signs_and_the_values_have_room_between_the_names_and_the_edge_of_the_paper() {
    let (less, more, value) = (MenuView::LESS_X, MenuView::MORE_X, MenuView::VALUE_X);
    assert!(close(value - less, more - value), "the value is halfway between the signs");
    assert!(less + ARROW_HALF <= value - VALUE_HALF + 1e-3, "the areas to touch do not overlap");
    assert!(value + VALUE_HALF <= more - ARROW_HALF + 1e-3);
    assert!(more + ARROW_HALF <= Sheet::PLAIN.paper().half_width);
    const { assert!(MenuView::MARKER_X < MenuView::LABEL_X) };
}

#[test]
fn an_area_contains_the_points_up_to_its_edges() {
    let area = Area { x: 1.0, y: -1.0, half_width: 0.5, half_height: 0.25 };
    assert!(area.contains(1.0, -1.0));
    assert!(area.contains(1.5, -0.75), "the edge is inside");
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
    assert_eq!(menu.row(), Row::Blossoms, "the tap also chooses the row");
    let sixth = flower(&menu, 5);
    assert_eq!(menu.tap(sixth.x, sixth.y), Outcome::Changed(Settings::default().with_blossoms(6)));
    let first = flower(&menu, 0);
    assert_eq!(menu.tap(first.x, first.y), Outcome::Changed(Settings::default().with_blossoms(2)));
    assert_eq!(menu.tap(first.x, first.y), Outcome::Nothing, "already two: nothing changes");
    let second = flower(&menu, 1);
    assert_eq!(menu.tap(second.x, second.y), Outcome::Nothing, "the second gives two, like the first");
    assert_eq!(menu.settings().blossoms, 2);
}

#[test]
fn tapping_a_leaf_gives_its_pace_from_breeze_to_storm() {
    let mut menu = menu(Settings::default());
    for (level, leaf) in (1..=5).zip(view(&menu).leaves).rev() {
        // Halfway along the leaf, where a finger touches it.
        let (x, y) = (leaf.x + 0.2, leaf.y + 0.1 * leaf.angle.signum());
        let outcome = menu.tap(x, y);
        let Outcome::Changed(settings) = outcome else { panic!("every leaf changes the speed: {outcome:?}") };
        assert_eq!(settings.pace.level(), level);
        assert_eq!(menu.row(), Row::Pace);
    }
    assert_eq!(menu.settings().pace, Pace::from_level(1).unwrap(), "the last one tapped is the first leaf");
    let leaves = view(&menu).leaves;
    let fourth = leaves[3];
    let Outcome::Changed(settings) = menu.tap(fourth.x + 0.2, fourth.y) else { panic!("the fourth leaf") };
    assert_eq!(settings.pace.level(), 4);
}

#[test]
fn tapping_the_column_of_the_petal_or_beyond_the_leaves_only_chooses_the_row() {
    let mut menu = menu(Settings::default());
    let column = Sheet::PLAIN.pace_column();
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
        menu.tap(Sheet::PLAIN.paper().half_width - 0.1, bird.y),
        Outcome::Nothing,
        "far from the little bird"
    );
}

#[test]
fn tapping_the_pair_of_play_closes_the_menu_and_the_rest_of_its_row_does_not() {
    let mut menu = menu(Settings::default());
    menu.press(Press::Up);
    let column = Sheet::PLAIN.play_column();
    let below = column.y - column.half_height - 0.2;
    assert_eq!(menu.tap(column.x - 1.5, below), Outcome::Nothing, "below the name, far from the pair");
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
    let column = Sheet::PLAIN.play_column();
    assert_eq!(menu.tap(column.x, column.y), Outcome::Close(Exit::NewGame));
}

#[test]
fn taps_off_the_paper_or_with_the_menu_closed_do_nothing() {
    let mut menu = menu(Settings::default());
    let paper = Sheet::PLAIN.paper();
    assert_eq!(menu.tap(paper.half_width + 0.1, 0.0), Outcome::Nothing);
    assert_eq!(menu.tap(0.0, paper.half_height + 0.1), Outcome::Nothing);
    assert_eq!(menu.row(), Row::Play, "outside the paper nothing is chosen");
    // The title is not a row.
    assert_eq!(menu.tap(0.0, Sheet::PLAIN.title_y()), Outcome::Nothing);
    assert_eq!(menu.row(), Row::Play);
    menu.press(Press::Back);
    let first = view(&menu).flowers[0];
    assert_eq!(menu.tap(first.x, first.y), Outcome::Nothing);
    assert_eq!(menu.settings(), Settings::default());
}

#[test]
fn tapping_the_signs_lowers_or_raises_the_value_of_their_row() {
    let mut menu = menu(Settings::default());
    let less = |row: Row| (MenuView::LESS_X, Sheet::PLAIN.y(row));
    let more = |row: Row| (MenuView::MORE_X, Sheet::PLAIN.y(row));
    let tap = |menu: &mut Menu, (x, y): (f32, f32)| menu.tap(x, y);
    assert_eq!(tap(&mut menu, more(Row::Blossoms)), Outcome::Changed(Settings::default().with_blossoms(5)));
    assert_eq!(menu.row(), Row::Blossoms, "the tap chooses the row");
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
    // A finger is not precise: the sign is also hit a little beside it and a little above it.
    let (x, y) = more(Row::Sound);
    assert_eq!(menu.tap(x + 0.25, y + 0.25), Outcome::Changed(Settings::default()));
}

#[test]
fn tapping_the_value_switches_the_ambience_or_the_sound_and_only_chooses_the_other_rows() {
    let mut menu = menu(Settings::default());
    let value = |row: Row| (MenuView::VALUE_X, Sheet::PLAIN.y(row));
    let tap = |menu: &mut Menu, (x, y): (f32, f32)| menu.tap(x, y);
    let quiet = Settings { ambience: false, ..Settings::default() };
    assert_eq!(tap(&mut menu, value(Row::Ambience)), Outcome::Changed(quiet));
    assert_eq!(tap(&mut menu, value(Row::Sound)), Outcome::Changed(Settings { sound: false, ..quiet }));
    assert_eq!(tap(&mut menu, value(Row::Blossoms)), Outcome::Nothing, "the number has signs on both sides");
    assert_eq!(menu.row(), Row::Blossoms);
    assert_eq!(tap(&mut menu, value(Row::Pace)), Outcome::Nothing);
    assert_eq!(menu.row(), Row::Pace);
}

#[test]
fn tapping_a_name_chooses_its_row_and_the_name_of_play_starts_the_game() {
    let mut menu = menu(Settings::default());
    for row in [Row::Blossoms, Row::Pace, Row::Ambience, Row::Sound] {
        assert_eq!(menu.tap(MenuView::LABEL_X + 0.5, Sheet::PLAIN.y(row)), Outcome::Nothing);
        assert_eq!(menu.row(), row);
    }
    // Between the name and the ‹ sign there is nothing to change.
    assert_eq!(menu.tap(MenuView::LESS_X - ARROW_HALF - 0.05, Sheet::PLAIN.y(Row::Pace)), Outcome::Nothing);
    assert_eq!(menu.settings(), Settings::default());
    assert_eq!(menu.tap(MenuView::LABEL_X + 0.5, Sheet::PLAIN.y(Row::Play)), Outcome::Close(Exit::Resume));
    assert!(!menu.is_open());
}

#[test]
fn the_mouse_chooses_the_row_it_passes_over() {
    let mut menu = menu(Settings::default());
    menu.hover(MenuView::LABEL_X, Sheet::PLAIN.y(Row::Pace));
    assert_eq!(menu.row(), Row::Pace);
    let bird = view(&menu).bird;
    menu.hover(bird.x, bird.y);
    assert_eq!(menu.row(), Row::Ambience, "also over the picture of the row");
    menu.hover(0.0, Sheet::PLAIN.title_y());
    assert_eq!(menu.row(), Row::Ambience, "over the title the previous row stays");
    menu.hover(Sheet::PLAIN.paper().half_width + 0.5, Sheet::PLAIN.y(Row::Sound));
    assert_eq!(menu.row(), Row::Ambience, "outside the paper too");
    assert_eq!(menu.settings(), Settings::default(), "passing over changes nothing");
    menu.press(Press::Back);
    menu.hover(MenuView::LABEL_X, Sheet::PLAIN.y(Row::Sound));
    assert_eq!(menu.row(), Row::Ambience, "with the menu closed the mouse does not count");
}

#[test]
fn between_two_rows_the_values_are_on_the_way_from_one_to_the_other() {
    let sheet = Sheet::PLAIN;
    let rows = sheet.rows();
    let y = |row| sheet.y(row);
    assert_eq!(between_rows(rows, 0.0, y), sheet.y(Row::Blossoms));
    assert!(close(between_rows(rows, 3.5, y), f32::midpoint(sheet.y(Row::Sound), sheet.y(Row::Play))));
    assert_eq!(between_rows(rows, 4.0, y), sheet.y(Row::Play));
    assert_eq!(between_rows(rows, -1.0, y), sheet.y(Row::Blossoms), "beyond the first it stays on the first");
    assert_eq!(between_rows(rows, 9.0, y), sheet.y(Row::Play), "beyond the last on the last");
    let atlas = Sheet::ATLAS;
    let between_pace_and_garden = between_rows(atlas.rows(), 1.5, |row| atlas.y(row));
    assert!(close(between_pace_and_garden, f32::midpoint(atlas.y(Row::Pace), atlas.y(Row::Garden))));
}

// --- The arena and the atlas, with a test catalogue of two arenas -------------------------------

/// A test arena to the west of Japan, which borrows its seasons.
const MEDITERRANEAN: Arena = Arena {
    key: "test-mediterranean",
    name: "Sicily",
    place: hirahira_garden::Place { longitude: 14.0, latitude: 37.5 },
    ..hirahira_garden::JAPANESE_GARDEN
};
/// The test catalogue: the Japanese garden, the first, and the Mediterranean.
const TWO: &[Arena] = &[hirahira_garden::JAPANESE_GARDEN, MEDITERRANEAN];

/// A menu among two arenas, already unrolled.
fn atlas_menu(settings: Settings) -> Menu {
    let mut menu = Menu::with_arenas(settings, TWO);
    menu.advance(Duration::from_secs(1));
    menu
}

#[test]
fn with_a_single_arena_the_menu_has_no_garden_row_and_no_atlas() {
    let mut menu = menu(Settings::default());
    assert_eq!(menu.sheet(), Sheet::PLAIN);
    assert_eq!(view(&menu).sheet, Sheet::PLAIN);
    assert_eq!(view(&menu).atlas, None);
    let rows: Vec<Row> = (0..5)
        .map(|_| {
            menu.press(Press::Up);
            menu.row()
        })
        .collect();
    assert!(!rows.contains(&Row::Garden), "up and down do not meet it: {rows:?}");
    assert_eq!(Menu::with_arenas(Settings::default(), ARENAS), Menu::new(Settings::default()));
}

#[test]
fn with_two_arenas_the_garden_row_comes_between_the_pace_and_the_ambience() {
    let mut menu = atlas_menu(Settings::default());
    assert_eq!(menu.sheet(), Sheet::ATLAS);
    let rows: Vec<Row> = (0..6)
        .map(|_| {
            menu.press(Press::Up);
            menu.row()
        })
        .collect();
    assert_eq!(rows, [Row::Sound, Row::Ambience, Row::Garden, Row::Pace, Row::Blossoms, Row::Blossoms]);
    press_all(&mut menu, &[Press::Down, Press::Down]);
    assert_eq!(menu.row(), Row::Garden);
    settle(&mut menu);
    let view = view(&menu);
    assert!(close(view.chosen, Sheet::ATLAS.y(Row::Garden)), "the marker slides onto the arena row");
    assert!(close(view.focus[Row::Garden.index()], 1.0));
    assert_eq!(
        view.lines[Row::Garden.index()],
        Line { label: "Garden", value: Some("Japan"), less: true, more: false },
        "Japan is the easternmost arena: on the left there is the Mediterranean"
    );
}

#[test]
fn left_and_right_choose_the_arena_to_the_west_or_the_east_and_stop_at_the_ends() {
    let mut menu = atlas_menu(Settings::default());
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up]);
    assert_eq!(menu.row(), Row::Garden);
    assert_eq!(menu.press(Press::Right), Outcome::Nothing, "east of Japan there is nothing else");
    let west = Settings { arena: 1, ..Settings::default() };
    assert_eq!(menu.press(Press::Left), Outcome::Changed(west));
    assert_eq!(menu.press(Press::Left), Outcome::Nothing, "nor west of the Mediterranean");
    assert_eq!(menu.press(Press::Confirm), Outcome::Nothing, "enter does not change the arena");
    let line = view(&menu).lines[Row::Garden.index()];
    assert_eq!((line.value, line.less, line.more), (Some("Sicily"), false, true));
    assert_eq!(menu.press(Press::Right), Outcome::Changed(Settings::default()));
}

#[test]
fn arenas_at_the_same_longitude_follow_the_order_of_the_catalogue() {
    const TWIN: Arena = Arena { key: "test-twin", name: "Twin", ..hirahira_garden::JAPANESE_GARDEN };
    const SAME: &[Arena] = &[hirahira_garden::JAPANESE_GARDEN, TWIN, MEDITERRANEAN];
    let mut menu = Menu::with_arenas(Settings::default(), SAME);
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up]);
    assert_eq!(menu.press(Press::Right), Outcome::Changed(Settings { arena: 1, ..Settings::default() }));
    assert_eq!(menu.press(Press::Right), Outcome::Nothing);
    assert_eq!(menu.press(Press::Left), Outcome::Changed(Settings::default()));
    assert_eq!(menu.press(Press::Left), Outcome::Changed(Settings { arena: 2, ..Settings::default() }));
}

#[test]
fn the_atlas_has_a_dot_for_every_arena_and_lights_the_chosen_one_slowly() {
    let mut menu = atlas_menu(Settings::default());
    let atlas = view(&menu).atlas.expect("with two arenas there is the atlas");
    assert_eq!(atlas.area, Sheet::ATLAS.atlas());
    let lit: Vec<f32> = atlas.dots.iter().map(|dot| dot.lit).collect();
    assert_eq!(lit, [1.0, 0.0], "the menu opens with the chosen arena already lit");
    for (dot, arena) in atlas.dots.iter().zip(TWO) {
        assert_eq!((dot.x, dot.y), Atlas::at(atlas.area, arena.place.longitude, arena.place.latitude));
        assert!(atlas.area.contains(dot.x, dot.y));
    }
    assert!(atlas.dots[1].x < atlas.dots[0].x, "the Mediterranean is west of Japan");
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up, Press::Left]);
    menu.advance(Duration::from_millis(50));
    let dots = view(&menu).atlas.unwrap().dots;
    assert!(dots[0].lit < 1.0 && dots[0].lit > 0.5, "Japan dims slowly: {dots:?}");
    assert!(dots[1].lit > 0.0 && dots[1].lit < 0.5, "the Mediterranean lights up slowly");
    settle(&mut menu);
    let dots = view(&menu).atlas.unwrap().dots;
    assert!(close(dots[0].lit, 0.0) && close(dots[1].lit, 1.0));
}

#[test]
fn the_atlas_maps_longitude_and_latitude_onto_its_area() {
    let area = Area { x: 1.0, y: -2.0, half_width: 2.0, half_height: 0.75 };
    assert_eq!(Atlas::at(area, Atlas::WEST, Atlas::SOUTH), (-1.0, -2.75));
    assert_eq!(Atlas::at(area, Atlas::EAST, Atlas::NORTH), (3.0, -1.25));
    let (x, y) = Atlas::at(area, 0.0, f32::midpoint(Atlas::NORTH, Atlas::SOUTH));
    assert!(close(x, 1.0) && close(y, -2.0), "the Greenwich meridian is halfway");
}

#[test]
fn tapping_a_dot_of_the_atlas_chooses_its_arena_and_the_sea_far_from_them_only_the_row() {
    let mut menu = atlas_menu(Settings::default());
    let dots = view(&menu).atlas.unwrap().dots;
    let west = Settings { arena: 1, ..Settings::default() };
    assert_eq!(menu.tap(dots[1].x + 0.2, dots[1].y - 0.2), Outcome::Changed(west), "a finger is not precise");
    assert_eq!(menu.row(), Row::Garden);
    assert_eq!(menu.tap(dots[1].x, dots[1].y), Outcome::Nothing, "it is already chosen");
    let area = Sheet::ATLAS.atlas();
    let (pacific_x, pacific_y) = Atlas::at(area, -140.0, -20.0);
    assert_eq!(menu.tap(pacific_x, pacific_y), Outcome::Nothing, "no arena in the middle of the Pacific");
    assert_eq!(menu.tap(dots[0].x, dots[0].y), Outcome::Changed(Settings::default()));
    let less = (MenuView::LESS_X, Sheet::ATLAS.y(Row::Garden));
    assert_eq!(menu.tap(less.0, less.1), Outcome::Changed(west), "the ‹ › signs choose the arena too");
    assert_eq!(menu.tap(MenuView::VALUE_X, Sheet::ATLAS.y(Row::Garden)), Outcome::Nothing, "not the name");
}

#[test]
fn with_the_atlas_the_taps_and_the_mouse_find_the_rows_that_moved() {
    let mut menu = atlas_menu(Settings::default());
    let sheet = Sheet::ATLAS;
    menu.hover(MenuView::LABEL_X, sheet.y(Row::Garden));
    assert_eq!(menu.row(), Row::Garden);
    let bird = view(&menu).bird;
    assert!(close(bird.y, BIRD_Y + sheet.y(Row::Ambience) - Sheet::PLAIN.y(Row::Ambience)));
    let quiet = Settings { ambience: false, ..Settings::default() };
    assert_eq!(
        menu.tap(bird.x, bird.y + 0.3),
        Outcome::Changed(quiet),
        "the little bird moved down with its row"
    );
    let flowers = view(&menu).flowers;
    assert_eq!(menu.tap(flowers[2].x, flowers[2].y), Outcome::Changed(Settings { blossoms: 3, ..quiet }));
    let column = sheet.play_column();
    assert_eq!(menu.tap(column.x, column.y), Outcome::Close(Exit::NewGame), "the Play pair moved down");
}

#[test]
fn with_the_atlas_the_images_stay_on_the_paper_and_under_the_words_of_their_row() {
    let sheet = Sheet::ATLAS;
    let paper = sheet.paper();
    let view = view(&atlas_menu(Settings::default().with_blossoms(6)));
    let under = |row: Row, y: f32, margin: f32| {
        let band = sheet.band(row);
        y + margin < sheet.y(row) - WORDS_HALF + 0.2 && y - margin >= band.y - band.half_height - 0.1
    };
    for sprite in view.flowers {
        assert!(under(Row::Blossoms, sprite.y, 0.47 * sprite.scale_x), "{sprite:?}");
    }
    for leaf in view.leaves {
        assert!(under(Row::Pace, leaf.y, 0.45), "{leaf:?}");
    }
    assert!(under(Row::Pace, sheet.pace_column().y, sheet.pace_column().half_height));
    let atlas = view.atlas.unwrap().area;
    assert!(under(Row::Garden, atlas.y, atlas.half_height));
    assert!(sheet.band(Row::Ambience).contains(view.bird.x, view.bird.y));
    assert!(sheet.band(Row::Play).contains(sheet.play_column().x, sheet.play_column().y));
    assert!((view.petal.y - paper.y).abs() < paper.half_height);
}

#[test]
fn choosing_another_arena_begins_a_new_game_and_choosing_it_back_does_not() {
    let mut menu = atlas_menu(Settings::default());
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up, Press::Left]);
    assert_eq!(menu.press(Press::Back), Outcome::Close(Exit::NewGame), "another arena, another game");
    menu.open();
    assert_eq!(menu.press(Press::Back), Outcome::Close(Exit::Resume));
    menu.open();
    press_all(&mut menu, &[Press::Up, Press::Up, Press::Up, Press::Right, Press::Left]);
    assert_eq!(menu.press(Press::Back), Outcome::Close(Exit::Resume), "there and back: the same game");
}

#[test]
fn an_arena_the_catalogue_does_not_have_becomes_the_first() {
    let lost = Settings { arena: 7, ..Settings::default() };
    assert_eq!(Menu::with_arenas(lost, TWO).settings(), Settings::default());
    assert_eq!(Menu::new(lost).settings(), Settings::default());
    let chosen = Settings { arena: 1, ..Settings::default() };
    assert_eq!(Menu::with_arenas(chosen, TWO).settings(), chosen);
}

#[test]
fn behind_the_title_screen_the_menu_starts_rolled_up_and_receives_no_keys() {
    let mut menu = Menu::closed(Settings::default());
    assert!(!menu.is_open());
    menu.advance(Duration::from_secs(1));
    assert_eq!(menu.view(), None, "nothing hangs in front of the pond");
    assert_eq!(menu.press(Press::Down), Outcome::Nothing);
}

#[test]
fn the_settings_of_the_title_screen_open_on_the_first_row_and_close_with_back() {
    let mut menu = Menu::closed(Settings::default());
    menu.open_on(Row::Blossoms);
    assert!(menu.is_open());
    assert_eq!(menu.row(), Row::Blossoms);
    settle(&mut menu);
    assert_eq!(view(&menu).chosen, menu.sheet().y(Row::Blossoms), "the marker is already on the row");
    menu.open_on(Row::Sound);
    assert_eq!(menu.row(), Row::Blossoms, "an open menu stays on its row");
    menu.press(Press::Right);
    assert_eq!(menu.press(Press::Back), Outcome::Close(Exit::NewGame), "one more blossom: a new game");
}

#[test]
fn a_row_the_paper_does_not_show_opens_the_menu_on_play() {
    let mut menu = Menu::with_arenas(Settings::default(), &[hirahira_garden::JAPANESE_GARDEN]);
    menu.press(Press::Back);
    menu.open_on(Row::Garden);
    assert_eq!(menu.row(), Row::Play, "with one arena there is no atlas row");
}
