#![allow(clippy::float_cmp, reason = "the expected values are computed with the same operations")]

use super::*;

/// A phone held upright, 390 × 844 points at 3 pixels per point.
const PHONE: Stage = Stage { width: 1170.0, height: 2532.0, insets: Insets::NONE };

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-3
}

/// Lets `seconds` pass at 60 frames per second.
fn run(title: &mut Title, seconds: f32) -> bool {
    let mut ended = false;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a few seconds of frames")]
    let frames = (seconds * 60.0).round() as u32;
    for _ in 0..frames {
        ended |= title.advance(Duration::from_secs_f32(1.0 / 60.0));
    }
    ended
}

fn view(title: &Title) -> PondView {
    title.view().expect("the pond is shown")
}

/// The points along the body of a koi, from the head to the tail.
fn body(fish: &Fish) -> Vec<(f32, f32)> {
    let (sin, cos) = fish.heading.sin_cos();
    (0..=20_u8)
        .map(|step| {
            let u = f32::from(step) / 20.0;
            let side = fish.spine(u) * fish.length;
            (fish.x - u * fish.length * cos - side * sin, fish.y - u * fish.length * sin + side * cos)
        })
        .collect()
}

/// How far the head of the guide is from the slot of `choice`.
fn guide_from(title: &Title, choice: Choice) -> f32 {
    let guide = view(title).koi[0];
    let slot = title.plan().slots[choice.index()];
    (guide.x - slot.x).hypot(guide.y - slot.y)
}

#[test]
fn the_pond_opens_with_play_chosen_and_comes_out_of_the_dark() {
    let mut title = Title::new(Stage::WIDE);
    assert_eq!(title.choice(), Choice::Play);
    assert!(title.is_shown() && title.is_listening() && !title.is_leaving());
    assert_eq!(view(&title).veil, 1.0, "at first it is dark");
    run(&mut title, 0.7);
    let dawn = view(&title).veil;
    assert!(dawn > 0.0 && dawn < 1.0, "halfway through the dawn: {dawn}");
    run(&mut title, 1.0);
    let pond = view(&title);
    assert_eq!(pond.veil, 0.0);
    assert_eq!(pond.words, 1.0);
    assert!(pond.covers(), "the pond hides the garden");
    assert_eq!(pond.koi.len(), 4, "the guide and three koi that wander");
    assert_eq!(pond.koi[0].breed, Breed::Kohaku, "the guide comes first");
    assert_eq!(pond.koi.iter().map(|fish| fish.breed.index()).collect::<Vec<_>>(), [0, 1, 2, 3]);
    assert_eq!(
        pond.floaters.iter().map(|floater| floater.label).collect::<Vec<_>>(),
        ["Play", "Today", "Settings", "Scores", "Quit"]
    );
}

#[test]
fn the_arrows_choose_the_petal_and_stop_at_the_ends() {
    let mut title = Title::new(Stage::WIDE);
    assert_eq!(title.press(Press::Up), None);
    assert_eq!(title.choice(), Choice::Play, "the first petal is the end");
    assert_eq!(title.press(Press::Down), None);
    assert_eq!(title.choice(), Choice::Today);
    title.press(Press::Down);
    assert_eq!(title.choice(), Choice::Settings);
    title.press(Press::Right);
    assert_eq!(title.choice(), Choice::Scores);
    title.press(Press::Down);
    assert_eq!(title.choice(), Choice::Quit);
    title.press(Press::Down);
    assert_eq!(title.choice(), Choice::Quit, "the last petal is the end");
    title.press(Press::Left);
    assert_eq!(title.choice(), Choice::Scores);
    title.press(Press::Back);
    assert_eq!(title.choice(), Choice::Scores, "back does nothing on the pond");
    assert!(title.is_listening());
}

#[test]
fn the_chosen_petal_brightens_inside_rings_that_glide_to_it() {
    let mut title = Title::new(Stage::WIDE);
    run(&mut title, 3.0);
    let glows = |title: &Title| view(title).floaters.iter().map(|floater| floater.glow).collect::<Vec<_>>();
    assert!(glows(&title)[0] > 0.99 && glows(&title)[1] < 0.01);
    title.press(Press::Down);
    run(&mut title, 0.2);
    let halfway = glows(&title);
    assert!(
        halfway[0] < 1.0 && halfway[1] > 0.0,
        "the light passes from one petal to the other: {halfway:?}"
    );
    run(&mut title, 3.0);
    assert!(glows(&title)[1] > 0.99 && glows(&title)[0] < 0.01);
    let today = title.plan().slots[1];
    let rings = &view(&title).rings[..3];
    assert!(rings.iter().all(|ring| close(ring.x, today.x) && close(ring.y, today.y)));
    assert!(rings.iter().all(|ring| ring.radius > PETAL_WIDTH * title.plan().petal), "around the petal");
    assert!(rings.iter().any(|ring| ring.opacity > 0.1));
}

#[test]
fn the_guide_swims_to_the_chosen_petal_and_nudges_it_so_it_bobs() {
    let mut title = Title::new(Stage::WIDE);
    let still = view(&title).floaters[0];
    let mut nearest = f32::MAX;
    let mut bobbed = false;
    for _ in 0..(8 * 60) {
        run(&mut title, 1.0 / 60.0);
        nearest = nearest.min(guide_from(&title, Choice::Play));
        let floater = view(&title).floaters[0];
        let slot = title.plan().slots[0];
        bobbed |= (floater.x - slot.x).hypot(floater.y - slot.y) > 0.005 && floater.x != still.x;
    }
    assert!(nearest <= BUMP * title.plan().scale, "the guide's head reaches the petal: {nearest}");
    assert!(bobbed, "the nudged petal moves");
    let others = &view(&title).floaters[1..];
    for (floater, slot) in others.iter().zip(&title.plan().slots[1..]) {
        assert!(close(floater.x, slot.x) && close(floater.y, slot.y), "the others only sway in place");
    }
}

#[test]
fn when_the_choice_changes_the_guide_turns_and_swims_to_the_new_petal() {
    let mut title = Title::new(Stage::WIDE);
    run(&mut title, 10.0);
    for _ in 0..3 {
        title.press(Press::Down);
    }
    let target = title.plan().slots[3];
    let aim = |title: &Title| {
        let guide = view(title).koi[0];
        shortest_turn(guide.heading, (target.y - guide.y).atan2(target.x - guide.x)).abs()
    };
    let mut aimed = f32::MAX;
    for _ in 0..(3 * 60) {
        run(&mut title, 1.0 / 60.0);
        aimed = aimed.min(aim(&title));
    }
    assert!(aimed < 0.4, "within three seconds it heads for Scores: {aimed}");
    let mut nearest = f32::MAX;
    for _ in 0..(10 * 60) {
        run(&mut title, 1.0 / 60.0);
        nearest = nearest.min(guide_from(&title, Choice::Scores));
    }
    assert!(nearest <= BUMP * title.plan().scale, "and reaches it: {nearest}");
}

#[test]
fn between_nudges_the_guide_circles_the_chosen_petal() {
    let mut title = Title::new(Stage::WIDE);
    run(&mut title, 6.0);
    let mut farthest = 0.0_f32;
    for _ in 0..(20 * 60) {
        run(&mut title, 1.0 / 60.0);
        farthest = farthest.max(guide_from(&title, Choice::Play));
    }
    let scale = title.plan().scale;
    assert!(farthest > ORBIT * scale * 0.8, "it swims away between nudges: {farthest}");
    assert!(farthest < 1.2 * scale, "but stays around its petal: {farthest}");
}

#[test]
fn the_koi_bend_into_their_turns_and_their_tails_beat() {
    let mut title = Title::new(Stage::WIDE);
    let mut bends = (0.0_f32, 0.0_f32);
    let mut phases = Vec::new();
    for _ in 0..(40 * 4) {
        run(&mut title, 0.25);
        let pond = view(&title);
        for fish in &pond.koi {
            bends = (bends.0.min(fish.bend), bends.1.max(fish.bend));
            assert!(fish.bend.abs() <= MOST_BEND && fish.amplitude > 0.0);
            assert_eq!(fish.spine(0.0), 0.0, "the head stays steady");
        }
        phases.push(pond.koi[0].phase);
    }
    assert!(bends.0 < -0.01 && bends.1 > 0.01, "they turn both ways: {bends:?}");
    assert!(phases.windows(2).any(|pair| pair[0] != pair[1]), "the tail beats");
    let turning = Fish { bend: 0.2, amplitude: 0.0, ..view(&title).koi[0] };
    assert!(turning.spine(1.0) > turning.spine(0.5), "turning left, the tail swings to the left");
}

#[test]
fn no_koi_ever_swims_under_the_title_or_the_hint() {
    for stage in [Stage::WIDE, PHONE, Stage::new(1200, 1200), Stage::new(640, 400)] {
        let mut title = Title::new(stage);
        for step in 0..(120 * 4) {
            run(&mut title, 0.25);
            if step % 40 == 0 {
                title.press(if step % 80 == 0 { Press::Down } else { Press::Up });
            }
            let pond = view(&title);
            let (calm, band) = (pond.plan.calm, pond.plan.hint_band);
            for fish in &pond.koi {
                for (x, y) in body(fish) {
                    assert!(
                        !calm.contains(x, y),
                        "{:?} under the title at ({x}, {y}) in {stage:?}",
                        fish.breed
                    );
                    assert!(
                        !band.contains(x, y),
                        "{:?} under the hint at ({x}, {y}) in {stage:?}",
                        fish.breed
                    );
                }
            }
        }
    }
}

#[test]
fn the_koi_do_not_depend_on_the_frame_rate() {
    let mut smooth = Title::new(Stage::WIDE);
    let mut jerky = Title::new(Stage::WIDE);
    run(&mut smooth, 5.0);
    for _ in 0..10 {
        jerky.advance(Duration::from_millis(500));
    }
    for (one, other) in view(&smooth).koi.iter().zip(&view(&jerky).koi) {
        assert!((one.x - other.x).abs() < 0.01 && (one.y - other.y).abs() < 0.01, "{one:?} {other:?}");
    }
    assert_eq!(Title::new(Stage::WIDE), Title::new(Stage::WIDE), "the same start every time");
}

#[test]
fn days_away_do_not_come_back_all_at_once() {
    let (mut away, mut short) = (Title::new(Stage::WIDE), Title::new(Stage::WIDE));
    away.advance(Duration::from_hours(24 * 30));
    short.advance(MAX_LAG);
    assert_eq!(away, short, "a month hidden is a second of the pond");
}

#[test]
fn small_petals_fall_with_a_splash_of_rings_onto_free_water_and_drift() {
    let mut title = Title::new(Stage::WIDE);
    let mut splashes = 0;
    let mut falling = 0;
    for _ in 0..(90 * 4) {
        run(&mut title, 0.25);
        let pond = view(&title);
        assert_eq!(pond.drifts.len(), usize::from(DRIFTS));
        falling += pond.drifts.iter().filter(|drift| drift.height > 0.0 && drift.opacity > 0.0).count();
        splashes += pond.rings.len() - 3 - pond.drifts.len();
        for drift in pond.drifts.iter().filter(|drift| drift.opacity > 0.5) {
            let room = 0.05 * pond.plan.scale;
            assert!(
                pond.plan.is_free(pond.stage, drift.x, drift.y, room),
                "a petal on busy water: {drift:?}"
            );
        }
    }
    assert!(falling > 0, "now and then a petal falls");
    assert!(splashes > 0, "and the water rings");
}

#[test]
fn a_petal_that_finds_no_free_water_does_not_fall() {
    let mut title = Title::new(Stage::WIDE);
    title.plan.calm = Area { x: 0.0, y: 0.0, half_width: 10.0, half_height: 10.0 };
    let pond = view(&title);
    assert!(pond.drifts.iter().all(|drift| drift.opacity == 0.0));
    assert!(pond.rings[3..].iter().all(|ring| ring.opacity == 0.0));
}

#[test]
fn enter_on_play_starts_the_transition_and_the_game_starts_when_it_ends() {
    let mut title = Title::new(Stage::WIDE);
    run(&mut title, 3.0);
    assert_eq!(title.press(Press::Confirm), Some(Choice::Play));
    assert!(title.is_leaving() && title.is_shown() && !title.is_listening());
    assert_eq!(title.press(Press::Down), None, "while leaving the keys do not count");
    assert_eq!(title.choice(), Choice::Play);
    assert!(!run(&mut title, 0.25));
    let early = view(&title);
    assert!(early.words < 1.0 && early.presence == 1.0, "the words fade first");
    assert!(!run(&mut title, 0.75));
    let middle = view(&title);
    assert!(middle.presence < 1.0 && !middle.covers(), "then the water fades into the garden");
    assert!(
        middle.floaters.iter().all(|floater| floater.opacity < 1.0 && floater.ink == 0.0),
        "the petals sink"
    );
    assert!(middle.koi.iter().all(|fish| fish.opacity < 1.0), "the koi dive");
    assert!(run(&mut title, 1.0), "the moment it ends");
    assert!(!title.is_shown() && !title.is_leaving());
    assert_eq!(title.view(), None);
    assert!(!run(&mut title, 1.0), "it ends once");
    title.leave();
    assert!(!title.is_shown(), "gone is gone");
}

#[test]
fn settings_dims_the_pond_behind_the_menu_and_back_brings_it_back() {
    let mut title = Title::new(Stage::WIDE);
    run(&mut title, 3.0);
    title.press(Press::Down);
    title.press(Press::Down);
    assert_eq!(title.press(Press::Confirm), Some(Choice::Settings));
    assert!(title.is_shown() && !title.is_listening() && !title.is_leaving());
    run(&mut title, 2.0);
    let behind = view(&title);
    assert!(close(behind.veil, SETTINGS_VEIL), "it dims: {}", behind.veil);
    assert!(behind.words < 0.01 && behind.floaters.iter().all(|floater| floater.opacity < 0.6));
    assert_eq!(title.press(Press::Up), None);
    assert_eq!(title.choice(), Choice::Settings, "the menu has the keys");
    title.back();
    assert!(title.is_listening());
    run(&mut title, 2.0);
    assert!(view(&title).veil < 0.01);
    title.back();
    assert!(title.is_listening(), "back on the pond changes nothing");
}

#[test]
fn the_tables_that_open_by_themselves_dim_the_pond_too() {
    // Given the pond that has come back after today's garden
    let mut title = Title::new(Stage::WIDE);
    // When the tables open in front of it
    title.show_scores();
    // Then it dims behind them, as when they are chosen, until they close
    assert_eq!(title.take_events(), [TitleEvent::ScoresOpened]);
    run(&mut title, 3.0);
    assert!(!title.is_listening());
    assert!(close(view(&title).veil, SETTINGS_VEIL) && view(&title).words < 0.01);
    title.back();
    assert!(title.is_listening());
}

#[test]
fn the_scores_petal_dims_the_pond_behind_the_tables_and_back_brings_it_back() {
    // Given the pond, with the Scores petal chosen
    let mut title = Title::new(Stage::WIDE);
    run(&mut title, 3.0);
    title.press(Press::Down);
    title.press(Press::Down);
    title.press(Press::Down);
    title.take_events();
    // When it is confirmed
    assert_eq!(title.press(Press::Confirm), Some(Choice::Scores));
    // Then the pond dims behind the tables, as behind the settings, and the keys do not reach it
    assert!(title.is_shown() && !title.is_listening() && !title.is_leaving());
    run(&mut title, 2.0);
    let behind = view(&title);
    assert!(close(behind.veil, SETTINGS_VEIL), "it dims: {}", behind.veil);
    assert!(behind.words < 0.01);
    assert_eq!(title.press(Press::Up), None);
    let play = title.plan().slots[Choice::Play.index()];
    assert_eq!(title.tap(play.x, play.y), None, "nor the taps");
    title.leave();
    assert!(!title.is_leaving(), "the game does not start from the tables");
    // And back brings the pond back, with each step told for the sounds
    title.back();
    assert!(title.is_listening());
    assert_eq!(title.choice(), Choice::Scores, "the petal stays chosen");
    run(&mut title, 2.0);
    assert!(view(&title).veil < 0.01);
    let events: Vec<TitleEvent> =
        title.take_events().into_iter().filter(|event| !matches!(event, TitleEvent::Splash { .. })).collect();
    assert_eq!(
        events,
        [TitleEvent::Confirmed(Choice::Scores), TitleEvent::ScoresOpened, TitleEvent::ScoresClosed]
    );
}

#[test]
fn back_does_nothing_once_the_pond_is_leaving_or_gone() {
    let mut title = Title::new(Stage::WIDE);
    title.leave();
    title.take_events();
    title.back();
    assert!(title.is_leaving());
    run(&mut title, LEAVE_SECONDS + 0.1);
    title.back();
    assert!(!title.is_shown());
    assert!(title.take_events().iter().all(|event| matches!(event, TitleEvent::Splash { .. })));
}

#[test]
fn the_game_can_start_from_the_settings() {
    let mut title = Title::new(Stage::WIDE);
    title.press(Press::Down);
    title.press(Press::Confirm);
    title.leave();
    assert!(title.is_leaving());
    title.leave();
    assert!(title.is_leaving(), "leaving twice is leaving once");
    assert!(run(&mut title, LEAVE_SECONDS + 0.1));
}

#[test]
fn quit_is_confirmed_and_the_pond_stays_for_the_question() {
    let mut title = Title::new(Stage::WIDE);
    title.press(Press::Down);
    title.press(Press::Down);
    title.press(Press::Down);
    title.press(Press::Down);
    assert_eq!(title.press(Press::Confirm), Some(Choice::Quit));
    assert!(title.is_listening(), "the app asks the question; if the answer is no, the pond goes on");
}

#[test]
fn a_tap_on_a_petal_chooses_and_confirms_it_and_the_pointer_chooses_it() {
    let mut title = Title::new(Stage::WIDE);
    let slot = |choice: Choice, title: &Title| title.plan().slots[choice.index()];
    let quit = slot(Choice::Quit, &title);
    title.hover(quit.x, quit.y);
    assert_eq!(title.choice(), Choice::Quit);
    title.hover(0.0, 0.95);
    assert_eq!(title.choice(), Choice::Quit, "away from the petals the choice stays");
    assert_eq!(title.tap(0.0, 0.95), None, "a tap on the water does nothing");
    let settings = slot(Choice::Settings, &title);
    assert_eq!(title.tap(settings.x, settings.y), Some(Choice::Settings));
    assert_eq!(title.choice(), Choice::Settings);
    assert_eq!(title.tap(quit.x, quit.y), None, "behind the menu the taps do not reach the pond");
    title.hover(quit.x, quit.y);
    assert_eq!(title.choice(), Choice::Settings, "nor does the pointer");
}

#[test]
fn a_tap_reaches_a_little_beyond_the_edge_of_the_petal() {
    let title = Title::new(Stage::WIDE);
    let plan = title.plan();
    let first = plan.slots[0];
    let (sin, cos) = first.angle.sin_cos();
    let along = |distance: f32| (first.x + distance * cos, first.y + distance * sin);
    let (x, y) = along(plan.petal * 1.05);
    assert_eq!(plan.choice_at(x, y), Some(Choice::Play));
    let (x, y) = along(plan.petal * 1.2);
    assert_eq!(plan.choice_at(x, y), None);
}

#[test]
fn the_stage_turns_pixels_into_pond_units_and_back() {
    let stage = Stage::new(1920, 1080);
    assert_eq!(stage, Stage::WIDE);
    assert_eq!(stage.unit(), 540.0);
    assert!(close(stage.half_width(), 16.0 / 9.0) && stage.half_height() == 1.0);
    assert_eq!(stage.point(960.0, 540.0), (0.0, 0.0));
    assert_eq!(stage.point(960.0, 0.0), (0.0, 1.0), "y goes upwards");
    assert_eq!(stage.pixel(1.0, -1.0), [1500.0, 1080.0]);
    assert_eq!(
        Stage::new(0, 0),
        Stage { width: 1.0, height: 1.0, insets: Insets::NONE },
        "at least one pixel"
    );
}

#[test]
fn every_window_has_the_same_composition_larger_or_smaller() {
    for stage in [
        Stage::WIDE,
        Stage::new(3840, 2160),
        Stage::new(1200, 800),
        Stage::new(2560, 1080),
        Stage::new(1200, 1200),
        PHONE,
    ] {
        let plan = Plan::new(stage, 3, Hint::Keys);
        assert!(plan.scale > 0.0 && plan.scale <= 1.0);
        assert_eq!(plan.slots.len(), 3);
        assert_eq!(plan.pads.len(), 4);
        let calm = plan.calm;
        assert!(calm.contains(plan.title.x, plan.title.y) && calm.contains(plan.subtitle.x, plan.subtitle.y));
        assert!(calm.y + calm.half_height <= stage.half_height(), "the title fits: {stage:?}");
        let lowest = plan.slots.iter().map(|slot| slot.y).fold(f32::MAX, f32::min);
        assert!(plan.hint.y > -stage.half_height() && plan.hint.y < lowest - PETAL_WIDTH * plan.petal);
        for (index, slot) in plan.slots.iter().enumerate() {
            assert!(slot.x.abs() + plan.petal <= stage.half_width() + 1e-3, "petal {index} in {stage:?}");
            assert!(
                slot.y + plan.petal < calm.y - calm.half_height,
                "petal {index} below the title in {stage:?}"
            );
            for other in &plan.slots[index + 1..] {
                assert!(
                    (slot.x - other.x).hypot(slot.y - other.y) > 1.5 * plan.petal,
                    "petals apart in {stage:?}"
                );
            }
        }
        for pad in &plan.pads {
            assert!(
                pad.x.abs() + pad.radius > stage.half_width() - 0.15 * plan.scale,
                "pads at the edges: {pad:?}"
            );
            assert!(!calm.contains(pad.x, pad.y));
        }
        let (bed, lotus) = (plan.pads[1], plan.lotus);
        assert!((lotus.x - bed.x).hypot(lotus.y - bed.y) < bed.radius, "the lotus rests on a pad");
    }
    assert_eq!(Plan::new(Stage::WIDE, 3, Hint::Keys).scale, 1.0);
    assert!(
        Plan::new(Stage::new(1200, 1000), 3, Hint::Keys).scale < 1.0,
        "a narrower window scales the pond down"
    );
    assert!(
        Plan::new(PHONE, 3, Hint::Keys).slots.iter().all(|slot| slot.x.abs() < 0.5),
        "upright, the petals form a column"
    );
}

#[test]
fn the_layout_has_room_for_a_fourth_and_a_fifth_petal() {
    for (stage, count) in [(Stage::WIDE, 4), (PHONE, 4), (Stage::WIDE, 5), (PHONE, 5)] {
        let plan = Plan::new(stage, count, Hint::Keys);
        assert_eq!(plan.slots.len(), count);
        let calm = plan.calm;
        assert!(
            plan.slots.iter().all(|slot| slot.y + plan.petal < calm.y - calm.half_height),
            "below the title"
        );
        for (index, slot) in plan.slots.iter().enumerate() {
            for other in &plan.slots[index + 1..] {
                assert!((slot.x - other.x).hypot(slot.y - other.y) > 1.5 * plan.petal, "apart in {stage:?}");
            }
            assert!(slot.y - PETAL_WIDTH * plan.petal > plan.hint.y, "above the hint in {stage:?}");
        }
    }
}

#[test]
fn free_water_is_away_from_the_title_the_petals_the_pads_and_the_hint() {
    let stage = Stage::WIDE;
    let plan = Plan::new(stage, 3, Hint::Keys);
    let (pad, slot) = (plan.pads[0], plan.slots[0]);
    assert!(plan.is_free(stage, 0.9, 0.0, 0.0));
    assert!(!plan.is_free(stage, plan.title.x, plan.title.y, 0.0), "the calm water");
    assert!(!plan.is_free(stage, slot.x, slot.y, 0.0), "a petal");
    assert!(!plan.is_free(stage, pad.x, pad.y, 0.0), "a pad");
    assert!(!plan.is_free(stage, 0.0, plan.hint.y, 0.0), "the hint");
    assert!(!plan.is_free(stage, 5.0, 0.0, 0.0), "outside the window");
    assert!(!plan.is_free(stage, 0.9, 0.0, 2.0), "with too much room to spare");
}

#[test]
fn the_ceiling_keeps_the_koi_below_the_calm_water_and_rises_beside_it() {
    let stage = Stage::WIDE;
    let plan = Plan::new(stage, 3, Hint::Keys);
    let calm = plan.calm;
    let under = plan.ceiling(stage, 0.0, 0.2);
    assert!(close(under, calm.y - calm.half_height - CALM_MARGIN - 0.2));
    let beside = plan.ceiling(stage, calm.half_width + 0.2 + CALM_MARGIN + CEILING_BLEND, 0.2);
    assert!(close(beside, stage.half_height() + 0.2), "beside the title up to the top");
    let passing = plan.ceiling(stage, calm.half_width + 0.2 + CALM_MARGIN + CEILING_BLEND / 2.0, 0.2);
    assert!(passing > under && passing < beside, "a smooth passage");
}

#[test]
fn a_new_window_size_moves_the_layout_and_keeps_the_koi() {
    let mut title = Title::new(Stage::WIDE);
    run(&mut title, 4.0);
    let before = view(&title).koi[0];
    title.set_stage(Stage::WIDE);
    assert_eq!(title.plan(), &Plan::new(Stage::WIDE, 5, Hint::Keys), "the same size changes nothing");
    title.set_stage(PHONE);
    assert_eq!(title.stage(), PHONE);
    assert_eq!(title.plan(), &Plan::new(PHONE, 5, Hint::Keys));
    let after = view(&title).koi[0];
    assert_eq!((before.x, before.y), (after.x, after.y), "the guide is where it was");
    run(&mut title, 1.0);
}

#[test]
fn the_choices_have_their_order_and_their_words() {
    assert_eq!(Choice::ALL.map(Choice::index), [0, 1, 2, 3, 4]);
    assert_eq!(Choice::ALL.map(Choice::label), ["Play", "Today", "Settings", "Scores", "Quit"]);
    assert_eq!(Breed::Showa.index(), 3);
}

#[test]
fn soft_min_is_never_larger_than_either_and_smooth_where_they_meet() {
    assert!(close(soft_min(0.0, 5.0, 0.1), 0.0));
    assert!(close(soft_min(5.0, 0.0, 0.1), 0.0));
    let meet = soft_min(1.0, 1.0, 0.1);
    assert!(meet < 1.0 && close(meet, 1.0 - 0.1 * 2.0_f32.ln()));
}

#[test]
fn the_hash_spreads_its_seeds_between_zero_and_one() {
    let values: Vec<f32> = (0..1000).map(hash).collect();
    assert!(values.iter().all(|value| (0.0..1.0).contains(value)));
    let mean = values.iter().sum::<f32>() / 1000.0;
    assert!((mean - 0.5).abs() < 0.05, "{mean}");
    assert_eq!(hash(42), hash(42));
}

#[test]
fn the_hint_is_large_enough_to_read_in_every_window_and_clear_of_the_pads() {
    for stage in [Stage::WIDE, Stage::new(2880, 1800), PHONE, Stage::new(1200, 1200), Stage::new(1200, 1000)]
    {
        let plan = Plan::new(stage, 3, Hint::Keys);
        let (hint, band) = (plan.hint, plan.hint_band);
        assert!(hint.size >= HINT_SMALLEST, "{} in {stage:?}", hint.size);
        assert!(hint.size * stage.unit() >= 0.02 * stage.width.min(stage.height) - 1e-3, "{stage:?}");
        assert!(band.y - band.half_height > -stage.half_height(), "inside the window: {stage:?}");
        assert!(band.half_width < stage.half_width(), "the line fits across: {stage:?}");
        assert!(band.contains(hint.x, hint.y), "the band holds the baseline");
        for pad in &plan.pads {
            let (dx, dy) =
                ((pad.x.abs() - band.half_width).max(0.0), (pad.y - band.y).abs() - band.half_height);
            assert!(dx.hypot(dy.max(0.0)) > pad.radius, "{pad:?} over the hint in {stage:?}");
        }
    }
    assert!(
        Plan::new(PHONE, 3, Hint::Keys).hint.size > Plan::new(Stage::WIDE, 3, Hint::Keys).hint.size,
        "larger on a phone"
    );
    assert_eq!(
        Plan::new(Stage::new(1200, 1200), 3, Hint::Keys).hint.size,
        HINT_SMALLEST,
        "never smaller than this"
    );
}

#[test]
fn the_floor_keeps_the_koi_above_the_hint_and_falls_beside_it() {
    let stage = Stage::WIDE;
    let plan = Plan::new(stage, 3, Hint::Keys);
    let band = plan.hint_band;
    let over = plan.floor(stage, 0.0, 0.2);
    assert!(close(over, band.y + band.half_height + CALM_MARGIN + 0.2));
    let beside = plan.floor(stage, band.half_width + 0.2 + CALM_MARGIN + CEILING_BLEND, 0.2);
    assert!(close(beside, -stage.half_height() - 0.2), "beside the hint down to the bottom");
    let passing = plan.floor(stage, band.half_width + 0.2 + CALM_MARGIN + CEILING_BLEND / 2.0, 0.2);
    assert!(passing < over && passing > beside, "a smooth passage");
    assert!(plan.floor(stage, 0.0, 0.5) < plan.ceiling(stage, 0.0, 0.5), "room to swim between the two");
}

#[test]
fn choosing_and_confirming_petals_are_told_as_events() {
    // Given the pond, with Play chosen
    let mut title = Title::new(Stage::WIDE);
    // When the arrows go down twice, up once, and again up against the end
    title.press(Press::Down);
    title.press(Press::Down);
    title.press(Press::Up);
    title.press(Press::Up);
    title.press(Press::Up);
    // Then every change of choice is an event, and pressing against the end is not
    assert_eq!(
        title.take_events(),
        [
            TitleEvent::Chosen(Choice::Today),
            TitleEvent::Chosen(Choice::Settings),
            TitleEvent::Chosen(Choice::Today),
            TitleEvent::Chosen(Choice::Play),
        ]
    );
    assert!(title.take_events().is_empty(), "taken once");
    // And confirming Quit says only that it was confirmed: the app asks the question
    let quit = title.plan().slots[Choice::Quit.index()];
    title.hover(quit.x, quit.y);
    title.hover(quit.x, quit.y);
    title.press(Press::Confirm);
    assert_eq!(title.take_events(), [TitleEvent::Chosen(Choice::Quit), TitleEvent::Confirmed(Choice::Quit)]);
}

#[test]
fn the_settings_opening_and_closing_and_the_game_starting_are_events() {
    // Given the pond
    let mut title = Title::new(Stage::WIDE);
    // When Settings is tapped, Esc goes back, and Enter on Play starts the game
    let settings = title.plan().slots[Choice::Settings.index()];
    title.tap(settings.x, settings.y);
    title.back();
    title.back();
    title.press(Press::Up);
    title.press(Press::Up);
    title.press(Press::Confirm);
    title.leave();
    // Then each is told once, in order
    assert_eq!(
        title.take_events(),
        [
            TitleEvent::Chosen(Choice::Settings),
            TitleEvent::Confirmed(Choice::Settings),
            TitleEvent::SettingsOpened,
            TitleEvent::SettingsClosed,
            TitleEvent::Chosen(Choice::Today),
            TitleEvent::Chosen(Choice::Play),
            TitleEvent::Confirmed(Choice::Play),
            TitleEvent::Leaving,
        ]
    );
    // And the Play row of the settings starts the game too
    let mut title = Title::new(Stage::WIDE);
    title.press(Press::Down);
    title.press(Press::Down);
    title.press(Press::Confirm);
    title.take_events();
    title.leave();
    assert_eq!(title.take_events(), [TitleEvent::Leaving]);
}

/// The splashes told in `seconds` seconds at 60 frames per second, each with the moment it was
/// told, and whether in that frame a fresh splash ring had just appeared at the same place.
fn splashes(title: &mut Title, seconds: f32) -> Vec<(f32, f32, bool)> {
    let mut told = Vec::new();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a few minutes of frames")]
    let frames = (seconds * 60.0).round() as u32;
    for frame in 0..frames {
        run(title, 1.0 / 60.0);
        let pond = view(title);
        for event in title.take_events() {
            if let TitleEvent::Splash { pan } = event {
                let x = pan * pond.stage.half_width();
                // Only a splash ring just born is this opaque: those of the small petals are fainter.
                let fresh = pond.rings.iter().any(|ring| close(ring.x, x) && ring.opacity > 0.44);
                told.push((f32::from(u16::try_from(frame).unwrap()) / 60.0, pan, fresh));
            }
        }
    }
    told
}

#[test]
fn a_small_petal_touching_the_water_is_an_event_in_time_with_its_rings() {
    // Given the pond for two minutes
    let mut title = Title::new(Stage::WIDE);
    let told = splashes(&mut title, 120.0);
    // Then a splash is told now and then
    assert!((8..=40).contains(&told.len()), "{} splashes in two minutes", told.len());
    // And each in the frame where its first ring appears, where the petal touched the water
    assert!(told.iter().all(|(_, _, fresh)| *fresh), "{told:?}");
    // And it says where across the window, inside it
    assert!(told.iter().all(|(_, pan, _)| (-1.0..=1.0).contains(pan)));
    assert!(told.iter().any(|(_, pan, _)| *pan < -0.2) && told.iter().any(|(_, pan, _)| *pan > 0.2));
}

#[test]
fn the_petals_already_on_the_water_and_those_with_no_free_water_make_no_splash() {
    // Given the pond as it opens: the small petals already afloat have landed before
    let mut title = Title::new(Stage::WIDE);
    run(&mut title, 0.5);
    assert!(title.take_events().is_empty());
    // Given no free water anywhere
    title.plan.calm = Area { x: 0.0, y: 0.0, half_width: 10.0, half_height: 10.0 };
    // Then no petal falls, and no splash is told
    for _ in 0..240 {
        title.advance(Duration::from_millis(250));
    }
    assert!(title.take_events().is_empty());
}

#[test]
fn today_starts_the_game_as_play_does() {
    let mut title = Title::new(Stage::WIDE);
    let today = title.plan().slots[Choice::Today.index()];
    assert_eq!(title.tap(today.x, today.y), Some(Choice::Today));
    assert!(title.is_leaving());
}

/// An iPhone held upright, with the clock above and the home bar below.
const NOTCHED: Insets = Insets { left: 0.0, top: 186.0, right: 0.0, bottom: 102.0 };

#[test]
fn inside_the_insets_the_words_and_the_petals_are_clear_of_the_edges() {
    let sideways = Insets { left: 186.0, top: 0.0, right: 60.0, bottom: 63.0 };
    for (stage, insets) in [(PHONE, NOTCHED), (Stage::new(2622, 1206), sideways)] {
        let stage = stage.within(insets);
        let plan = Plan::new(stage, 4, Hint::Tap);
        let mut boxes = vec![plan.calm, plan.hint_band];
        boxes.extend(plan.slots.iter().map(|slot| Area {
            x: slot.x,
            y: slot.y,
            half_width: plan.petal,
            half_height: PETAL_WIDTH * plan.petal,
        }));
        for area in boxes {
            let [left, top] = stage.pixel(area.x - area.half_width, area.y + area.half_height);
            let [right, bottom] = stage.pixel(area.x + area.half_width, area.y - area.half_height);
            assert!(left >= insets.left && right <= stage.width - insets.right, "{area:?} in {stage:?}");
            assert!(top >= insets.top && bottom <= stage.height - insets.bottom, "{area:?} in {stage:?}");
        }
    }
}

#[test]
fn without_quit_there_are_four_petals_and_the_last_is_the_scores() {
    let mut title = Title::new(PHONE).without_quit();
    assert_eq!(title.plan(), &Plan::new(PHONE, 4, Hint::Keys));
    for _ in 0..6 {
        title.press(Press::Down);
    }
    assert_eq!(title.choice(), Choice::Scores, "the keys stop at the last petal");
    run(&mut title, 3.0);
    assert!(view(&title).floaters.iter().all(|floater| floater.label != "Quit"));
    title.set_stage(Stage::WIDE);
    assert_eq!(title.plan().slots.len(), 4, "also in another window");
}

#[test]
fn the_hint_speaks_of_a_finger_after_a_touch_and_of_the_keys_after_a_key() {
    let mut title = Title::new(PHONE);
    let keys = title.plan().clone();
    assert!(keys.says.words().contains("Enter"));
    title.say(Hint::Tap);
    assert!(title.plan().says.words().starts_with("Tap"));
    assert!(title.plan().hint_band.half_width < keys.hint_band.half_width, "a shorter line, a shorter band");
    title.say(Hint::Tap);
    title.say(Hint::Keys);
    assert_eq!(title.plan(), &keys);
}

#[test]
fn opened_on_today_the_pond_goes_there_by_itself_once() {
    let mut title = Title::new(Stage::WIDE);
    assert_eq!(title.go(Choice::Today), Some(Choice::Today));
    assert!(title.choice() == Choice::Today && title.is_leaving());
    assert_eq!(title.go(Choice::Today), None, "the garden is already on its way");
}
