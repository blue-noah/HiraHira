#![allow(clippy::float_cmp, reason = "the expected values are computed with the same operations")]

use core::time::Duration;

use hirahira_game::{Choice, Press, Title};

use super::*;

const WINDOW: Rect = Rect { x: 0.0, y: 0.0, width: 1920.0, height: 1080.0 };

/// The pond after `seconds`, at 60 frames per second.
fn pond(stage: Stage, seconds: f32) -> PondView {
    let mut title = Title::new(stage);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a few seconds of frames")]
    let frames = (seconds * 60.0).round() as u32;
    for _ in 0..frames {
        title.advance(Duration::from_secs_f32(1.0 / 60.0));
    }
    title.view().expect("the pond is shown")
}

fn motifs(figures: &[Figure]) -> Vec<Motif> {
    figures.iter().map(|figure| figure.motif).collect()
}

#[test]
fn a_figure_fills_exactly_its_slot_in_the_gpu_buffer_with_the_motif_last() {
    let figure = Figure {
        centre: [1.0, 2.0],
        axis_x: [3.0, 4.0],
        axis_y: [5.0, 6.0],
        low: [7.0, 8.0],
        high: [9.0, 10.0],
        motif: Motif::Seal,
        a: [11.0, 12.0, 13.0, 14.0],
        b: [15.0, 16.0, 17.0, 18.0],
        c: [19.0, 20.0, 21.0, 22.0],
    };
    let mut bytes = Vec::new();
    figure.write(&mut bytes);
    assert_eq!(bytes.len(), Figure::SIZE);
    let floats: Vec<f32> =
        bytes[..22 * 4].chunks(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap())).collect();
    assert_eq!(floats, (1..=22).map(|value| f32::from(u8::try_from(value).unwrap())).collect::<Vec<_>>());
    assert_eq!(u32::from_le_bytes(bytes[22 * 4..].try_into().unwrap()), 8);
}

#[test]
fn the_shader_knows_every_motif_by_the_same_number() {
    let shader = include_str!("../pond.wgsl");
    let motifs = [
        (Motif::Water, "WATER"),
        (Motif::Shadow, "SHADOW"),
        (Motif::Koi, "KOI"),
        (Motif::Ring, "RING"),
        (Motif::Pad, "PAD"),
        (Motif::Lotus, "LOTUS"),
        (Motif::Petal, "PETAL"),
        (Motif::Shade, "SHADE"),
        (Motif::Seal, "SEAL"),
        (Motif::Veil, "VEIL"),
    ];
    for (motif, name) in motifs {
        let line = format!("const {name}: u32 = {}u;", motif.code());
        assert!(shader.contains(&line), "{line}");
    }
}

#[test]
fn the_pond_is_drawn_in_layers_from_the_water_up() {
    let view = pond(Stage::WIDE, 6.0);
    let drawing = draw(WINDOW, &view);
    let koi = view.koi.len();
    let mut expected = vec![Motif::Water];
    expected.extend([Motif::Shadow].repeat(koi));
    expected.extend([Motif::Koi].repeat(koi));
    expected.extend([Motif::Ring].repeat(view.rings.len()));
    expected.push(Motif::Shade);
    expected.extend([Motif::Shade, Motif::Pad].repeat(view.plan.pads.len()));
    expected.push(Motif::Lotus);
    expected.extend([Motif::Shade, Motif::Petal].repeat(view.drifts.len() + view.floaters.len()));
    assert_eq!(motifs(&drawing.under), expected);
    assert_eq!(motifs(&drawing.over), [Motif::Seal], "after the dawn there is no veil");
    let water = drawing.under[0];
    assert_eq!((water.low, water.high), ([-1.0, -1.0], [1.0, 1.0]), "the water covers the window");
    assert_eq!(water.a[..2], [Stage::WIDE.half_width(), 1.0]);
}

#[test]
fn a_figure_is_placed_from_pond_units_to_the_window() {
    let view = pond(Stage::WIDE, 6.0);
    let drawing = draw(WINDOW, &view);
    let lotus = drawing.under.iter().find(|figure| figure.motif == Motif::Lotus).unwrap();
    let unit = Stage::WIDE.unit();
    let (x, y) = (view.plan.lotus.x * 2.0 * unit / 1920.0, view.plan.lotus.y * 2.0 * unit / 1080.0);
    assert!((lotus.centre[0] - x).abs() < 1e-6 && (lotus.centre[1] - y).abs() < 1e-6);
    let (sin, cos) = view.plan.lotus.angle.sin_cos();
    let radius = view.plan.lotus.radius;
    assert!((lotus.axis_x[0] - cos * radius * 2.0 * unit / 1920.0).abs() < 1e-6);
    assert!((lotus.axis_y[1] - cos * radius * 2.0 * unit / 1080.0).abs() < 1e-6);
    assert!((lotus.axis_y[0] + sin * radius * 2.0 * unit / 1920.0).abs() < 1e-6, "turned anticlockwise");
}

#[test]
fn the_shadow_of_a_koi_falls_further_and_softer_the_deeper_it_swims() {
    let view = pond(Stage::WIDE, 6.0);
    let fish = view.koi[0];
    let place = Place { stage: Stage::WIDE };
    let shallow = koi(&place, &Fish { depth: 0.0, ..fish }, 0, 1.0, true);
    let deep = koi(&place, &Fish { depth: 1.0, ..fish }, 0, 1.0, true);
    let body = koi(&place, &fish, 0, 1.0, false);
    assert_eq!(body.motif, Motif::Koi);
    assert_eq!(shallow.motif, Motif::Shadow);
    let offset = |figure: &Figure| figure.centre[0] - body.centre[0];
    assert!(offset(&deep) > offset(&shallow) && offset(&shallow) > 0.0, "towards the bottom right");
    assert!(deep.b[2] > shallow.b[2], "softer");
    assert!(deep.high[1] > shallow.high[1], "room for the blur");
}

#[test]
fn a_falling_petal_is_larger_and_its_shadow_further_away() {
    let place = Place { stage: Stage::WIDE };
    let resting = Drift { x: 0.5, y: -0.5, angle: 0.3, size: 0.05, opacity: 1.0, height: 0.0 };
    let falling = Drift { height: 1.0, ..resting };
    let [rest_shadow, rest_petal] = small_petal(&place, &resting, 0, 1.0);
    let [fall_shadow, fall_petal] = small_petal(&place, &falling, 0, 1.0);
    assert!(
        fall_petal.axis_x[0].hypot(fall_petal.axis_x[1]) > rest_petal.axis_x[0].hypot(rest_petal.axis_x[1])
    );
    assert!(fall_shadow.centre[0] - fall_petal.centre[0] > rest_shadow.centre[0] - rest_petal.centre[0]);
    assert!(fall_shadow.c[3] < rest_shadow.c[3], "a fainter shadow from higher up");
    assert_eq!(fall_petal.a[3], 1.0, "the shader knows it is in the air");
}

#[test]
fn the_chosen_petal_of_the_menu_is_drawn_brighter_with_darker_ink() {
    let view = pond(Stage::WIDE, 6.0);
    let drawing = draw(WINDOW, &view);
    let petals: Vec<&Figure> =
        drawing.under.iter().filter(|figure| figure.motif == Motif::Petal && figure.a[1] == 1.0).collect();
    assert_eq!(petals.len(), 3, "the three large petals");
    assert!(petals[0].a[0] > 0.99 && petals[1].a[0] < 0.01, "Play glows");
    let ink = |label: &str| {
        let first = text::write(
            label,
            [0.0, 0.0],
            Align::Start,
            Ink { size: 1.0, tracking: 0.0, colour: PLUM, opacity: 1.0 },
        )[0]
        .glyph;
        drawing.letters.iter().find(|letter| letter.glyph == first && letter.colour == PLUM).unwrap().opacity
    };
    assert!(ink("Play") > ink("Settings"));
}

#[test]
fn every_word_fits_its_petal_even_high_scores() {
    let plan = Plan::new(Stage::WIDE, 4);
    for label in [Choice::Play.label(), Choice::Settings.label(), Choice::Quit.label(), "High scores"] {
        let width = text::Line::new(label, LABEL_TRACKING).width * plan.label;
        assert!(width < 1.5 * plan.petal, "{label} is {width} wide on a petal {} long", 2.0 * plan.petal);
    }
}

#[test]
fn the_title_its_line_and_the_hint_are_written_in_paper_colour_in_the_middle() {
    let view = pond(Stage::WIDE, 6.0);
    let letters = draw(WINDOW, &view).letters;
    let paper: Vec<&Letter> = letters.iter().filter(|letter| letter.colour == PAPER).collect();
    let count = |line: &str| line.chars().filter(|letter| *letter != ' ').count();
    assert_eq!(paper.len(), count(Plan::TITLE) + count(Plan::SUBTITLE) + count(Plan::HINT));
    let title: Vec<&&Letter> = paper.iter().filter(|letter| letter.opacity == 1.0).collect();
    assert_eq!(title.len(), count(Plan::TITLE), "the title is the most visible");
    let middle = f32::midpoint(title[0].origin[0], title.last().unwrap().origin[0]);
    assert!((middle - 960.0).abs() < 80.0, "centred: {middle}");
    assert!(paper.iter().any(|letter| (letter.opacity - HINT_OPACITY).abs() < 1e-6), "the faint hint");
}

#[test]
fn the_seal_sits_beside_the_title_in_the_calm_water_without_touching_it() {
    for stage in [Stage::WIDE, Stage::new(1170, 2532), Stage::new(1200, 1200)] {
        let plan = Plan::new(stage, 3);
        let ([x, y], half) = seal_place(&plan);
        let title = plan.title;
        let right = title.x + text::Line::new(Plan::TITLE, TITLE_TRACKING).width * title.size / 2.0;
        assert!(x - half > right, "a gap between the title and the seal in {stage:?}");
        assert!(x - half - right < 0.5 * title.size, "but close to it");
        assert!(x + half < stage.half_width(), "inside the window");
        let calm = plan.calm;
        assert!(
            calm.contains(x - half, y - half) && calm.contains(x + half, y + half),
            "in the calm water: {stage:?}"
        );
    }
}

#[test]
fn the_veil_and_the_seal_come_and_go_with_the_dawn_and_the_words() {
    let dawn = pond(Stage::WIDE, 0.3);
    let over = draw(WINDOW, &dawn).over;
    assert_eq!(motifs(&over), [Motif::Seal, Motif::Veil]);
    assert!(over[1].c[3] > 0.5, "dark at first");
    let quiet = PondView { words: 0.0, veil: 0.0, ..pond(Stage::WIDE, 6.0) };
    let drawing = draw(WINDOW, &quiet);
    assert!(drawing.over.is_empty(), "no words, no seal");
    assert!(drawing.letters.iter().all(|letter| letter.colour == PLUM), "only the words of the petals");
}

#[test]
fn as_the_pond_fades_everything_in_it_fades_with_it() {
    let mut title = Title::new(Stage::WIDE);
    title.advance(Duration::from_secs(4));
    title.press(Press::Confirm);
    title.advance(Duration::from_secs_f32(1.0));
    let view = title.view().unwrap();
    assert!(view.presence < 1.0 && view.presence > 0.0);
    let drawing = draw(WINDOW, &view);
    assert!(drawing.under.iter().all(|figure| figure.c[3] <= view.presence + 1e-6));
    let ring = Ring { x: 0.0, y: 0.0, radius: 0.0, opacity: 1.0 };
    let tiny = ripple(&Place { stage: Stage::WIDE }, &ring, 0.5);
    assert!(tiny.a[0].is_finite() && tiny.c[3] == 0.5, "a ring just born is not infinitely thick");
}

#[test]
fn the_hint_is_written_clearly_with_its_ends_inside_its_band() {
    let line = text::Line::new(Plan::HINT, HINT_TRACKING);
    assert!(line.width <= Plan::HINT_WIDTH, "{} ems, the band allows {}", line.width, Plan::HINT_WIDTH);
    assert!(line.width > Plan::HINT_WIDTH - 0.5, "the band is not much wider than the line: {}", line.width);
    // Normal letter spacing, and nearly as clear as the title.
    const { assert!(HINT_TRACKING <= 0.02 && HINT_OPACITY >= 0.9) };
}

#[test]
fn a_soft_shade_lies_behind_the_hint_and_fades_with_the_words() {
    let view = pond(Stage::WIDE, 6.0);
    let place = Place { stage: Stage::WIDE };
    let drawing = draw(WINDOW, &view);
    let rings = view.rings.len();
    let shade = drawing.under[1 + 2 * view.koi.len() + rings];
    assert_eq!(shade, hint_shade(&place, &view.plan, 1.0), "over the ripples, under the pads and petals");
    let band = view.plan.hint_band;
    let unit = Stage::WIDE.unit();
    assert!((shade.centre[1] - band.y * 2.0 * unit / 1080.0).abs() < 1e-6, "centred on the band");
    assert!(shade.axis_x[0] * 1920.0 / 2.0 > band.half_width * unit, "wider than the line");
    assert_eq!(shade.c[3], HINT_SHADE_OPACITY);
    let quiet = PondView { words: 0.5, ..view };
    assert_eq!(draw(WINDOW, &quiet).under[1 + 2 * quiet.koi.len() + rings].c[3], HINT_SHADE_OPACITY * 0.5);
}
