#![allow(clippy::float_cmp, reason = "the expected values are computed with the same operations")]

use super::*;

#[test]
fn an_instance_fills_exactly_its_slot_in_the_gpu_buffer() {
    let instance = Instance {
        centre: [1.0, 2.0],
        axis_x: [3.0, 4.0],
        axis_y: [5.0, 6.0],
        uv_min: [7.0, 8.0],
        uv_max: [9.0, 10.0],
        colour: [11.0, 12.0, 13.0, 14.0],
        grey: 15.0,
        water: [16.0, 17.0, 18.0, 19.0],
        time: 20.0,
    };
    let mut bytes = Vec::new();
    instance.write(&mut bytes);
    assert_eq!(bytes.len(), Instance::SIZE);
    let floats: Vec<f32> =
        bytes.chunks(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap())).collect();
    assert_eq!(floats, (1..=20).map(|value| f32::from(u8::try_from(value).unwrap())).collect::<Vec<_>>());
}

#[test]
fn a_petal_fills_exactly_its_slot_in_the_gpu_buffer() {
    let petal = Petal {
        x_axis: [1.0, 2.0],
        y_axis: [3.0, 4.0],
        origin: [5.0, 6.0],
        centre: [7.0, 8.0],
        radius: [9.0, 10.0],
        base: [11.0, 12.0, 13.0, 14.0],
        middle: [15.0, 16.0, 17.0, 18.0],
        tip: [19.0, 20.0, 21.0, 22.0],
        light: [23.0, 24.0, 25.0],
        brush: [26.0, 27.0],
        shine: 28.0,
    };
    let mut bytes = Vec::new();
    petal.write(&mut bytes);
    assert_eq!(bytes.len(), Petal::SIZE);
    let floats: Vec<f32> =
        bytes.chunks(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap())).collect();
    assert_eq!(floats, (1..=28).map(|value| f32::from(u8::try_from(value).unwrap())).collect::<Vec<_>>());
}

#[test]
fn a_print_fills_exactly_its_slot_in_the_gpu_buffer() {
    let print = Print {
        origin: [1.0, 2.0],
        em: [3.0, 4.0],
        pixel: [5.0, 6.0],
        ink: [7.0, 8.0, 9.0, 10.0],
        grain: [11.0, 12.0, 13.0],
    };
    let mut bytes = Vec::new();
    print.write(&mut bytes);
    assert_eq!(bytes.len(), Print::SIZE);
    let floats: Vec<f32> =
        bytes.chunks(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap())).collect();
    assert_eq!(floats, (1..=13).map(|value| f32::from(u8::try_from(value).unwrap())).collect::<Vec<_>>());
}

use core::f32::consts::FRAC_PI_2;
use hirahira_core::{PairKinds, Variety};
use hirahira_game::{Background, Bloom, Morph, Tint};

use crate::rig::Shape;

/// The seasons of the Japanese garden.
const SPRING: Season = japan(0);
const AUTUMN: Season = japan(2);
const WINTER: Season = japan(3);

/// Season `index` of the Japanese garden.
const fn japan(index: usize) -> Season {
    Season::new(0, index).unwrap()
}

/// In spring: the forsythia below and the sakura above.
const SAKURA_PAIR: PairKinds = PairKinds { pivot: Variety::First, satellite: Variety::Fifth };

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-4
}

fn sprite(image: Image, x: f32, y: f32) -> Sprite {
    Sprite::new(image, x, y)
}

fn scene(sprites: Vec<Sprite>) -> Scene {
    Scene {
        pause: None,
        background: Background { season: SPRING, previous: WINTER, mix: 1.0, tint: [1.0; 3] },
        sprites,
        preview: [SAKURA_PAIR, SAKURA_PAIR],
        wind: None,
        garden: [None; hirahira_game::PLANTS],
        preview_morph: [Morph::DONE; 2],
        score: 8,
        best: None,
        left: None,
        chain: 0,
        grey: 0.0,
    }
}

fn layout() -> Layout {
    Layout::new(1600, 900)
}

fn draws(frame: &Frame) -> Vec<(Draw, bool)> {
    frame.batches.iter().map(|batch| (batch.draw, batch.clip.is_some())).collect()
}

fn petals_of(frame: &Frame, batch: &Batch) -> Vec<Petal> {
    frame.petals[batch.instances.start as usize..batch.instances.end as usize].to_vec()
}

/// The petals drawn with the field's clip.
fn board_petals(frame: &Frame) -> Vec<Petal> {
    let board =
        frame.batches.iter().filter(|batch| matches!(batch.draw, Draw::Petals(_)) && batch.clip.is_some());
    board.flat_map(|batch| petals_of(frame, batch)).collect()
}

fn blossom(blossom: Variety, x: f32, y: f32) -> Sprite {
    sprite(Image::Blossom(blossom), x, y)
}

fn elements(blossom: Variety) -> usize {
    rig_elements(image_rig(Image::Blossom(blossom)))
}

fn rig_elements(rig: &Rig) -> usize {
    rig.elements()
}

/// The image's rig in spring, the season of the scenes in these tests.
fn image_rig(image: Image) -> &'static Rig {
    match rig::look(image, SPRING, rig::catalogue) {
        Look::Rig(rig, _) => rig,
        Look::Silhouette(_) => panic!("a silhouette has no rig"),
    }
}

/// The petals drawn without a clip, above everything.
fn loose_petals(frame: &Frame) -> Vec<Petal> {
    let loose =
        frame.batches.iter().filter(|batch| matches!(batch.draw, Draw::Petals(_)) && batch.clip.is_none());
    loose.flat_map(|batch| petals_of(frame, batch)).collect()
}

fn petal(shape: Shape) -> Draw {
    Draw::Petals(Form::Shape(shape))
}

fn rgb(colour: Rgb) -> [f32; 3] {
    colour.map(|value| f32::from(value) / 255.0)
}

#[test]
fn a_settled_season_draws_the_garden_the_scroll_its_ink_the_board_the_mist_and_the_overlay() {
    let frame = Frame::new(&scene(vec![sprite(Image::Bridge, 1.0, 0.5)]), &layout());
    assert_eq!(
        draws(&frame)[..8],
        [
            (Draw::Sprites(Texture::Background(SPRING)), false),
            (Draw::Ornaments, false),
            (Draw::Ink(Stroke::Cord), false),
            (Draw::Ink(Stroke::Brush), false),
            (petal(Shape::Filament), true),
            (petal(Shape::Leaf), true),
            (Draw::Ornaments, false),
            (petal(Shape::Ribbon), false),
        ]
    );
    assert_eq!(frame.batches[4].clip, Some(layout().board));
    let total = |kind: fn(&Draw) -> bool| -> usize {
        let chosen = frame.batches.iter().filter(|batch| kind(&batch.draw));
        chosen.map(|batch| batch.instances.len()).sum()
    };
    assert_eq!(total(|draw| matches!(draw, Draw::Sprites(_))), frame.instances.len());
    assert_eq!(total(|draw| matches!(draw, Draw::Petals(_) | Draw::Ink(_))), frame.petals.len());
    assert_eq!(total(|draw| matches!(draw, Draw::Ornaments)), frame.ornaments.len());
    // The scroll and the tablet under the flowers, the mist above.
    let background = scene(Vec::new()).background;
    assert_eq!(frame.ornaments.len(), mount::behind(&layout(), &background).len() + 1);
    assert_eq!(frame.ornaments.last(), Some(&mount::mist(&layout(), &background)));
    // The hand-drawn marks, the stem and the previews: two vector forsythias and two vector sakura.
    let mut tablet = 0;
    mount::tablet_marks(&layout(), &background, 8, |_| tablet += 1);
    let marks = mount::scroll_marks(&layout(), &background).count() + tablet;
    let preview = 2 * elements(Variety::First) + 2 * elements(Variety::Fifth);
    assert_eq!(frame.petals.len(), marks + rig_elements(image_rig(Image::Bridge)) + preview);
    assert!(frame.batches[6..].iter().all(|batch| batch.clip.is_none()));
}

#[test]
fn a_changing_season_fades_the_new_garden_over_the_old() {
    let mut changing = scene(Vec::new());
    changing.background.mix = 0.25;
    let frame = Frame::new(&changing, &layout());
    assert_eq!(frame.batches[0].draw, Draw::Sprites(Texture::Background(WINTER)));
    assert_eq!(frame.batches[1].draw, Draw::Sprites(Texture::Background(SPRING)));
    assert_eq!(frame.instances[0].colour, [1.0; 4]);
    assert_eq!(frame.instances[1].colour, [0.25; 4]);
    assert!(draws(&frame).iter().all(|(_, clipped)| !clipped), "no sprites, no field batch");
}

#[test]
fn the_background_covers_the_window_cropping_what_is_left_over() {
    let wide = Frame::new(&scene(Vec::new()), &Layout::new(3200, 900)).instances[0];
    assert_eq!(wide.centre, [0.0, 0.0]);
    assert!(close(wide.axis_x[0], 1.0) && close(wide.axis_y[1], 1.0));
    assert!(close(wide.uv_min[0], 0.0) && close(wide.uv_max[0], 1.0));
    assert!(close(wide.uv_min[1], 0.5 - 0.5 * (16.0 / 9.0) / (32.0 / 9.0)));
    let tall = Frame::new(&scene(Vec::new()), &Layout::new(900, 900)).instances[0];
    assert!(close(tall.uv_min[1], 0.0) && close(tall.uv_max[1], 1.0));
    assert!(close(tall.uv_min[0], 0.5 - 0.5 * 9.0 / 16.0));
}

#[test]
fn every_image_sits_on_the_board_with_the_radius_of_a_blossom() {
    let layout = layout();
    let frame = Frame::new(&scene(vec![sprite(Image::Frost, 0.5, 0.5)]), &layout);
    let frost = board_petals(&frame);
    assert_eq!(frost.len(), rig_elements(image_rig(Image::Frost)));
    let (x, y) = layout.on_board(0.5, 0.5);
    let radius = FLOWER_RADIUS * layout.cell;
    assert!(close(frost[0].centre[0], x / 1600.0 * 2.0 - 1.0));
    assert!(close(frost[0].centre[1], 1.0 - y / 900.0 * 2.0));
    assert!(
        close(frost[0].radius[0], radius * 2.0 / 1600.0) && close(frost[0].radius[1], radius * 2.0 / 900.0)
    );
    assert_eq!(frost[0].base[..3], rgb(image_rig(Image::Frost).palette.base));
}

#[test]
fn a_quarter_turn_swaps_the_axes() {
    let mut turned = sprite(Image::Bridge, 1.0, 1.0);
    let flat = board_petals(&Frame::new(&scene(vec![turned]), &layout()))[0];
    turned.rotation = FRAC_PI_2;
    let stem = board_petals(&Frame::new(&scene(vec![turned]), &layout()))[0];
    // The stem points right; turned a quarter it points up.
    assert!(flat.y_axis[0] > 0.0 && close(flat.y_axis[1], 0.0));
    assert!(close(stem.y_axis[0], 0.0) && close(stem.y_axis[1], flat.y_axis[0]));
}

#[test]
fn a_ghost_is_one_faint_silhouette_as_large_as_its_blossom() {
    let layout = layout();
    let ghost = Sprite { opacity: 0.5, ..sprite(Image::Ghost(Variety::Second), 2.5, 0.5) };
    let frame = Frame::new(&scene(vec![ghost, blossom(Variety::Second, 3.5, 0.5)]), &layout);
    let board = frame.batches.iter().find(|batch| batch.clip.is_some()).unwrap();
    let nemophila = Blossom::new(SPRING, Variety::Second);
    assert_eq!((board.draw, board.instances.len()), (Draw::Petals(Form::Silhouette(nemophila)), 1));
    let silhouette = frame.petals[board.instances.start as usize];
    let flower = board_petals(&frame)[1];
    assert_eq!(silhouette.radius, flower.radius, "as big as the flower");
    assert_eq!(
        (silhouette.x_axis, silhouette.y_axis, silhouette.origin),
        ([1.0, 0.0], [0.0, 1.0], [0.0, 0.0])
    );
    let palette = image_rig(Image::Blossom(Variety::Second)).palette;
    assert_eq!(
        silhouette.base,
        [rgb(palette.base)[0], rgb(palette.base)[1], rgb(palette.base)[2], GHOST_OPACITY * 0.5]
    );
    assert_eq!(silhouette.middle[..3], rgb(palette.middle));
    assert_eq!(silhouette.tip[..3], rgb(palette.middle), "a single colour, with the edge of the base");
    assert_eq!(
        (silhouette.middle[3], silhouette.tip[3], silhouette.shine),
        (GHOST_BRUSH, EDGE_STRENGTH, NO_SHINE)
    );
}

#[test]
fn flying_petals_take_the_colours_of_their_blossom_outside_the_board_clip() {
    let mut flying = sprite(Image::Petal(1, Tint::Blossom(Variety::Third)), 7.0, 3.0);
    flying.opacity = 0.5;
    let frost = sprite(Image::Petal(9, Tint::Frost), 7.0, 2.0);
    let frame = Frame::new(&scene(vec![flying, frost]), &layout());
    let overlay = &frame.batches[frame.batches.len() - 2..];
    assert_eq!(
        overlay.iter().map(|batch| (batch.draw, batch.clip, batch.instances.len())).collect::<Vec<_>>(),
        [(petal(Shape::Leaf), None, 1), (petal(Shape::Round), None, 1)],
        "shapes past the last one keep the last one"
    );
    let [blossom, frost] = [0, 1].map(|batch| frame.petals[overlay[batch].instances.start as usize]);
    let palette = image_rig(Image::Blossom(Variety::Third)).palette;
    assert_eq!(blossom.base, [rgb(palette.base)[0], rgb(palette.base)[1], rgb(palette.base)[2], 0.5]);
    assert_eq!(blossom.tip[..3], rgb(palette.tip));
    assert_eq!(frost.middle[..3], rgb(image_rig(Image::Frost).palette.middle));
    // The petal is centred on its sprite: its middle is at the centre.
    let middle =
        Affine { x_axis: blossom.x_axis, y_axis: blossom.y_axis, origin: blossom.origin }.apply([0.0, 0.5]);
    assert!(close(middle[0], 0.0) && close(middle[1], 0.0));
}

#[test]
fn a_sparkle_is_a_burst_of_plain_stars_over_everything() {
    let frame = Frame::new(&scene(vec![sprite(Image::Sparkle, 2.0, 2.0)]), &layout());
    let stars = loose_petals(&frame);
    let sparkle = rig_elements(image_rig(Image::Sparkle));
    let preview = 2 * elements(Variety::First) + 2 * elements(Variety::Fifth);
    assert_eq!(stars.len(), preview + sparkle);
    let stars = &stars[preview..];
    assert!(stars.iter().all(|star| star.middle[3] == 0.0 && star.tip[3] == 0.0), "smooth, without an edge");
    assert!(frame.batches.iter().any(|batch| batch.draw == petal(Shape::Star) && batch.clip.is_none()));
}

#[test]
fn the_wind_peels_frost_like_a_blossom() {
    let still = board_petals(&Frame::new(&scene(vec![sprite(Image::Frost, 2.5, 2.5)]), &layout()));
    let peeled = Sprite { bloom: Bloom { peel: 0.3, ..Bloom::OPEN }, ..sprite(Image::Frost, 2.5, 2.5) };
    let frame = Frame::new(&scene(vec![peeled]), &layout());
    assert!(board_petals(&frame).is_empty(), "while it is stripped it flies above everything");
    let preview = 2 * elements(Variety::First) + 2 * elements(Variety::Fifth);
    let flying = &loose_petals(&frame)[preview..];
    assert!(flying.iter().zip(&still).any(|(petal, rest)| petal.origin[0] > rest.origin[0] + 0.5));
}

#[test]
fn the_score_is_written_in_the_panel_one_brush_stroke_per_segment() {
    let brushes = |score: u32| {
        let frame = Frame::new(&Scene { score, ..scene(Vec::new()) }, &layout());
        let ink = frame.batches.iter().filter(|batch| batch.draw == Draw::Ink(Stroke::Brush));
        ink.map(|batch| batch.instances.len()).sum::<usize>()
    };
    assert_eq!(brushes(1111), brushes(8) - 7 + 4 * 2);
    assert_eq!(brushes(88), brushes(8) + 7);
}

#[test]
fn the_preview_shows_the_next_pair_larger_than_the_one_after() {
    let frame = Frame::new(&scene(Vec::new()), &layout());
    let forsythia = elements(Variety::First);
    let flower = forsythia + elements(Variety::Fifth);
    let petals = &loose_petals(&frame);
    let size = |petal: &Petal| petal.x_axis[0];
    assert_eq!(petals.len(), 2 * flower);
    assert!(size(&petals[flower]) > 0.0);
    assert!(close(size(&petals[0]) * 0.7 / 0.9, size(&petals[flower])), "the pair after it is smaller");
    assert_eq!(
        petals[0].base[..3],
        image_rig(Image::Blossom(Variety::First)).palette.base.map(|value| f32::from(value) / 255.0)
    );
    assert_eq!(
        petals[forsythia].base[..3],
        image_rig(Image::Blossom(Variety::Fifth)).palette.base.map(|value| f32::from(value) / 255.0)
    );
    assert!(petals[forsythia].centre[1] > petals[0].centre[1], "the second flower is above");
}

#[test]
fn light_is_a_warm_glow_that_fades_with_the_image() {
    let glowing = Sprite { light: 0.5, opacity: 0.5, ..sprite(Image::Frost, 1.0, 1.0) };
    let frame = Frame::new(&scene(vec![glowing]), &layout());
    let body = board_petals(&frame)[0];
    assert_eq!(body.light, LIGHT.map(|value| value * 0.25));
    assert!(close(body.light[0], 0.25) && body.light[2] < 0.25);
    let unlit = frame.batches.iter().filter(|batch| batch.clip.is_none());
    for batch in unlit.filter(|batch| matches!(batch.draw, Draw::Petals(_))) {
        let range = batch.instances.start as usize..batch.instances.end as usize;
        assert!(frame.petals[range].iter().all(|petal| petal.light == [0.0; 3]));
    }
}

#[test]
fn a_glowing_blossom_lights_every_petal() {
    let glowing = Sprite { light: 0.5, opacity: 0.5, ..blossom(Variety::First, 1.0, 1.0) };
    let petals = board_petals(&Frame::new(&scene(vec![glowing]), &layout()));
    assert_eq!(petals.len(), elements(Variety::First));
    assert!(petals.iter().all(|petal| petal.light == LIGHT.map(|value| value * 0.25)));
    assert!(petals.iter().all(|petal| petal.base[3] == 0.5));
}

#[test]
fn a_tint_multiplies_the_colour_of_the_image() {
    let warm = [1.0, 0.8, 0.5];
    let flying = Sprite { tint: warm, ..sprite(Image::Petal(0, Tint::Blossom(Variety::Fifth)), 1.0, 1.0) };
    let frame = Frame::new(&scene(vec![flying]), &layout());
    let drawn = frame.petals[frame.batches.last().unwrap().instances.start as usize];
    let [red, green, blue] = rgb(image_rig(Image::Blossom(Variety::Fifth)).palette.middle);
    assert_eq!(drawn.middle[..3], [red, green * 0.8, blue * 0.5]);
}

#[test]
fn a_blossom_becomes_the_petals_of_its_rig_in_order_inside_the_board() {
    let layout = layout();
    let frame = Frame::new(&scene(vec![blossom(Variety::Fifth, 0.5, 0.5)]), &layout);
    let board: Vec<(Draw, usize)> = frame
        .batches
        .iter()
        .filter(|batch| batch.clip == Some(layout.board))
        .map(|batch| (batch.draw, batch.instances.len()))
        .collect();
    assert_eq!(board, [(petal(Shape::Notched), 5), (petal(Shape::Filament), 9), (petal(Shape::Dot), 10)]);
    let petals = board_petals(&frame);
    let (x, y) = layout.on_board(0.5, 0.5);
    let radius = FLOWER_RADIUS * layout.cell;
    assert!(
        close(petals[0].centre[0], x / 1600.0 * 2.0 - 1.0)
            && close(petals[0].centre[1], 1.0 - y / 900.0 * 2.0)
    );
    assert!(
        close(petals[0].radius[0], radius * 2.0 / 1600.0) && close(petals[0].radius[1], radius * 2.0 / 900.0)
    );
    // The first petal points up.
    assert!(close(petals[0].y_axis[0], 0.0) && close(petals[0].y_axis[1], 1.0));
    let seeds: Vec<[f32; 2]> = petals.iter().map(|petal| petal.brush).collect();
    assert_ne!(seeds[0], seeds[1], "each petal has its own brush strokes");
}

#[test]
fn petals_get_the_brush_and_the_rim_while_the_centre_stays_smooth() {
    let petals = board_petals(&Frame::new(&scene(vec![blossom(Variety::First, 1.0, 1.0)]), &layout()));
    assert_eq!((petals[0].middle[3], petals[0].tip[3]), (BRUSH_STRENGTH, EDGE_STRENGTH));
    let centre = petals.last().unwrap();
    assert_eq!((centre.middle[3], centre.tip[3]), (0.0, 0.0));
    assert_eq!(centre.tip[..3], [1.0, 186.0 / 255.0, 80.0 / 255.0]);
}

#[test]
fn painted_leaves_get_the_brush_and_the_rim_in_their_own_colours() {
    // The asebi has painted leaves, green, above the white bells.
    let petals = board_petals(&Frame::new(&scene(vec![blossom(Variety::Fourth, 1.0, 1.0)]), &layout()));
    let Fill::Painted(leaf) = image_rig(Image::Blossom(Variety::Fourth)).whorls[0].fill else { panic!() };
    assert_eq!(petals[0].middle[..3], rgb(leaf.middle));
    assert_eq!((petals[0].middle[3], petals[0].tip[3]), (BRUSH_STRENGTH, EDGE_STRENGTH));
}

#[test]
fn a_blossom_turns_stretches_and_takes_the_tint_of_its_sprite_and_season() {
    let warm = [1.0, 0.8, 0.5];
    let turned = Sprite {
        rotation: FRAC_PI_2,
        scale_x: 1.0,
        scale_y: 0.5,
        tint: warm,
        ..blossom(Variety::Second, 1.0, 1.0)
    };
    let mut autumn = scene(vec![turned]);
    autumn.background.tint = [0.5, 1.0, 1.0];
    let petals = board_petals(&Frame::new(&autumn, &layout()));
    // Squashed to half height, then turned a quarter: the tip of the first petal goes left.
    assert!(close(petals[0].y_axis[0], -0.5) && close(petals[0].y_axis[1], 0.0));
    let [red, green, blue] =
        image_rig(Image::Blossom(Variety::Second)).palette.tip.map(|value| f32::from(value) / 255.0);
    assert_eq!(petals[0].tip[..3], [red * 0.5, green * 0.8, blue * 0.5]);
}

#[test]
fn a_blossom_the_wind_peels_flies_over_everything_outside_the_board() {
    let layout = layout();
    let peeled = |peel| Sprite { bloom: Bloom { peel, ..Bloom::OPEN }, ..blossom(Variety::Fifth, 5.5, 1.0) };
    let frame = Frame::new(&scene(vec![peeled(0.0), peeled(0.3), peeled(1.0)]), &layout);
    let whole = elements(Variety::Fifth);
    assert_eq!(board_petals(&frame).len(), whole, "the intact flower stays in the field");
    let loose: Vec<Petal> = frame
        .batches
        .iter()
        .filter(|batch| matches!(batch.draw, Draw::Petals(_)) && batch.clip.is_none())
        .flat_map(|batch| petals_of(&frame, batch))
        .collect();
    let preview = 2 * elements(Variety::First) + 2 * elements(Variety::Fifth);
    assert_eq!(
        loose.len(),
        preview + whole,
        "the preview, the flower being stripped and nothing of the flower that flew away"
    );
    assert!(loose.iter().all(|petal| petal.base[3] > 0.0), "faded petals are not drawn");
    let right_edge = (layout.board.x + layout.board.width) / layout.window.width * 2.0 - 1.0;
    let beyond = |petal: &Petal| petal.centre[0] + petal.origin[0] * petal.radius[0] > right_edge;
    assert!(loose.iter().any(beyond), "flying petals leave the field without being clipped");
}

#[test]
fn a_shine_crosses_only_the_petals_of_its_blossom() {
    let shine = |shine| {
        let shining = Sprite { bloom: Bloom { shine, ..Bloom::OPEN }, ..blossom(Variety::Fifth, 1.0, 1.0) };
        board_petals(&Frame::new(&scene(vec![shining]), &layout()))
    };
    assert!(shine(None).iter().all(|petal| petal.shine == NO_SHINE));
    let start = shine(Some(0.0));
    assert!(start[..5].iter().all(|petal| close(petal.shine, SHINE_PATH.0)));
    assert!(start[5..].iter().all(|petal| petal.shine == NO_SHINE), "the centre stays in shadow");
    assert!(shine(Some(1.0))[..5].iter().all(|petal| close(petal.shine, SHINE_PATH.1)));
    assert!(shine(Some(0.5))[..5].iter().all(|petal| close(petal.shine, 0.5)));
}

#[test]
fn neighbouring_blossoms_of_the_same_shape_share_one_draw() {
    // The autumn chrysanthemum is made only of scales.
    let sprites = vec![blossom(Variety::First, 0.5, 0.5), blossom(Variety::First, 1.5, 0.5)];
    let mut autumn = scene(sprites);
    autumn.background.season = AUTUMN;
    let frame = Frame::new(&autumn, &layout());
    let board: Vec<(Draw, usize)> = frame
        .batches
        .iter()
        .filter(|batch| batch.clip.is_some())
        .map(|batch| (batch.draw, batch.instances.len()))
        .collect();
    let kiku = Blossom::new(AUTUMN, Variety::First).flower().rig.elements();
    assert_eq!(board, [(petal(Shape::Scale), 2 * kiku)]);
}

#[test]
fn a_paused_scene_fades_every_colour_towards_its_grey() {
    let layout = Layout::new(1200, 800);
    let sprites = vec![Sprite::new(Image::Blossom(Variety::Second), 2.5, 3.5)];
    let coloured = Frame::new(&scene(sprites.clone()), &layout);
    let grey = Frame::new(&Scene { grey: 1.0, ..scene(sprites.clone()) }, &layout);
    let half = Frame::new(&Scene { grey: 0.5, ..scene(sprites) }, &layout);
    assert!(coloured.instances.iter().all(|instance| instance.grey == 0.0));
    assert!(grey.instances.iter().all(|instance| instance.grey == 1.0), "the backdrop fades in the shader");
    assert!(coloured.ornaments.iter().all(|ornament| ornament.grey == 0.0));
    assert!(grey.ornaments.iter().all(|ornament| ornament.grey == 1.0), "the scroll too, in its shader");
    let spread = |colour: [f32; 4]| {
        let [red, green, blue, _] = colour;
        red.max(green).max(blue) - red.min(green).min(blue)
    };
    let colourful = coloured.petals.iter().map(|petal| spread(petal.middle)).fold(0.0, f32::max);
    assert!(colourful > 0.2, "the flower has colour");
    for petal in &grey.petals {
        for colour in
            [petal.base, petal.middle, petal.tip, [petal.light[0], petal.light[1], petal.light[2], 0.0]]
        {
            assert!(spread(colour) < 1e-5, "when paused everything is grey");
        }
    }
    let halfway = half.petals.iter().map(|petal| spread(petal.middle)).fold(0.0, f32::max);
    assert!((halfway - colourful / 2.0).abs() < 1e-4, "halfway the colour is halved");
    let alpha = |frame: &Frame| frame.petals.iter().map(|petal| petal.base[3]).collect::<Vec<_>>();
    assert_eq!(alpha(&coloured), alpha(&grey), "the opacity does not change");
}

/// The start menu, fully unrolled.
fn menu_view() -> hirahira_game::MenuView {
    let mut menu = hirahira_game::Menu::new(hirahira_game::Settings::default());
    menu.advance(core::time::Duration::from_secs(1));
    menu.view().expect("the menu is visible")
}

#[test]
fn without_a_menu_the_frame_is_just_the_scene() {
    let scene = scene(vec![blossom(Variety::First, 0.5, 0.5)]);
    let layout = layout();
    let backdrops = Backdrops::HUNG;
    assert_eq!(
        Frame::with_menu(&scene, &layout, &backdrops, None),
        Frame::with_backdrops(&scene, &layout, &backdrops)
    );
}

#[test]
fn the_menu_hangs_in_front_of_the_paused_scene_in_full_colour() {
    let layout = layout();
    let paused = Scene { grey: 1.0, ..scene(vec![blossom(Variety::First, 0.5, 0.5)]) };
    let view = menu_view();
    let alone = Frame::new(&paused, &layout);
    let frame = Frame::with_menu(&paused, &layout, &Backdrops::HUNG, Some(&view));
    assert_eq!(frame.batches[..alone.batches.len()], alone.batches[..], "first the scene, as it was");
    let drawing = menu::draw(&layout, &paused.background, &view);
    let menu_batches = &frame.batches[alone.batches.len()..];
    let start = u32::try_from(alone.ornaments.len()).unwrap();
    let behind = u32::try_from(drawing.behind.len()).unwrap();
    let expected =
        Batch { draw: Draw::Ornaments, clip: Some(drawing.reveal), instances: start..start + behind };
    assert_eq!(menu_batches[0], expected, "silk, paper and columns, cut by the roller");
    let ornaments = &frame.ornaments[alone.ornaments.len()..];
    assert_eq!(ornaments.len(), drawing.behind.len() + drawing.front.len());
    assert!(ornaments.iter().all(|ornament| ornament.grey == 0.0), "the menu is not paused");
    let last = menu_batches.last().unwrap();
    assert_eq!((last.draw, last.clip), (Draw::Ink(Stroke::Cord), None), "the cord last, whole");
    let front = menu_batches.iter().rev().find(|batch| batch.draw == Draw::Ornaments).unwrap();
    assert_eq!(front.clip, None, "rod and roller are not clipped");
    let flowers: Vec<&Batch> =
        menu_batches.iter().filter(|batch| matches!(batch.draw, Draw::Petals(_))).collect();
    assert!(flowers.iter().all(|batch| batch.clip.is_some()), "flowers, petal and pair are clipped");
    let menu_petals = &frame.petals[alone.petals.len()..];
    let tinted = menu_petals.iter().filter(|petal| petal.base[0] != petal.base[1]).count();
    assert!(tinted > 0, "in colour");
}

#[test]
fn the_flowers_of_the_menu_take_the_light_of_the_season() {
    let layout = layout();
    let view = menu_view();
    let plain = scene(Vec::new());
    let warm =
        Scene { background: Background { tint: [1.0, 0.5, 0.25], ..plain.background }, ..plain.clone() };
    let [white, tinted] =
        [&plain, &warm].map(|scene| Frame::with_menu(scene, &layout, &Backdrops::HUNG, Some(&view)));
    let first = |frame: &Frame| {
        let batch = frame.batches.iter().rev().find(|batch| matches!(batch.draw, Draw::Petals(_))).unwrap();
        petals_of(frame, batch)[0]
    };
    let (white, tinted) = (first(&white), first(&tinted));
    assert!(
        close(tinted.middle[1], white.middle[1] * 0.5) && close(tinted.middle[2], white.middle[2] * 0.25)
    );
}

/// A flower's rig in a season.
fn rig_in(blossom: Variety, season: Season) -> &'static Rig {
    match rig::look(Image::Blossom(blossom), season, rig::catalogue) {
        Look::Rig(rig, _) => rig,
        Look::Silhouette(_) => panic!("a flower has a rig"),
    }
}

/// A scene halfway through the change from winter to spring.
fn changing(sprites: Vec<Sprite>) -> Scene {
    let background = Background { mix: 0.3, ..scene(Vec::new()).background };
    Scene { background, ..scene(sprites) }
}

#[test]
fn during_the_wave_what_the_wind_has_not_reached_is_drawn_in_the_previous_season() {
    let old = Sprite { previous: true, ..blossom(Variety::Second, 1.5, 0.5) };
    let frame = Frame::new(&changing(vec![old]), &layout());
    let petals = board_petals(&frame);
    let winter = rig_in(Variety::Second, WINTER);
    assert_ne!(winter.elements(), rig_in(Variety::Second, SPRING).elements());
    assert_eq!(petals.len(), winter.elements());
    assert!(petals.iter().any(|petal| petal.middle[..3] == rgb(winter.palette.middle)));

    let new = blossom(Variety::Second, 1.5, 0.5);
    let petals = board_petals(&Frame::new(&changing(vec![new]), &layout()));
    assert_eq!(petals.len(), rig_in(Variety::Second, SPRING).elements());
}

#[test]
fn ghosts_and_petals_of_the_previous_season_keep_its_shape_and_colours() {
    let ghost = Sprite { previous: true, ..sprite(Image::Ghost(Variety::Third), 2.5, 0.5) };
    let petal = Sprite { previous: true, ..sprite(Image::Petal(0, Tint::Blossom(Variety::Third)), 7.0, 3.0) };
    let frame = Frame::new(&changing(vec![ghost, petal]), &layout());
    let winter = Blossom::new(WINTER, Variety::Third);
    assert!(frame.batches.iter().any(|batch| batch.draw == Draw::Petals(Form::Silhouette(winter))));
    let flying = frame.petals[frame.batches.last().unwrap().instances.start as usize];
    assert_eq!(flying.middle[..3], rgb(winter.flower().rig.palette.middle));
}

#[test]
fn the_ema_closes_and_changes_its_flowers_with_the_wave() {
    let closing = Morph { previous: true, open: 0.0, scale: 0.6 };
    let frame =
        Frame::new(&Scene { preview_morph: [closing, Morph::DONE], ..changing(Vec::new()) }, &layout());
    let petals = loose_petals(&frame);
    let old = rig_in(Variety::First, WINTER).elements() + rig_in(Variety::Fifth, WINTER).elements();
    let new = elements(Variety::First) + elements(Variety::Fifth);
    assert_eq!(petals.len(), old + new, "the first slot is still winter, the second already spring");
    let still = loose_petals(&Frame::new(&scene(Vec::new()), &layout()));
    let centre = |petal: &Petal| petal.centre;
    assert_eq!(centre(&petals[0]), centre(&still[0]), "the bud stays in its slot");
    let ema = |morph: Morph| {
        loose_petals(&Frame::new(
            &Scene { preview_morph: [morph, Morph::DONE], ..scene(Vec::new()) },
            &layout(),
        ))
    };
    let small = ema(Morph { scale: 0.6, ..Morph::DONE });
    assert!(close(small[0].x_axis[0], 0.6 * still[0].x_axis[0]), "smaller");
    assert!(close(small[0].y_axis[1], 0.6 * still[0].y_axis[1]));
    assert_ne!(ema(Morph { open: 0.0, ..Morph::DONE }), still, "closed into a bud");
}

#[test]
fn the_tablet_almost_vanishes_while_the_menu_unrolls_and_comes_back_as_it_rolls_up() {
    let layout = layout();
    let scene = scene(Vec::new());
    let backdrops = Backdrops::HUNG;
    let open = menu_view();
    let half = hirahira_game::MenuView { unrolled: 0.5, ..open.clone() };
    let frames =
        [None, Some(&half), Some(&open)].map(|view| Frame::with_menu(&scene, &layout, &backdrops, view));
    // The tablet's ornaments: the wood and the two slots, before the menu's.
    let tablet = |frame: &Frame| -> Vec<f32> {
        frame
            .ornaments
            .iter()
            .take(mount::behind(&layout, &scene.background).len())
            .filter(|ornament| matches!(ornament.kind, Kind::Ema | Kind::Niche))
            .map(|ornament| ornament.opacity)
            .collect()
    };
    let [whole, halfway, gone] = frames.each_ref().map(tablet);
    assert!(whole.iter().all(|opacity| *opacity == 1.0), "without a menu the tablet shows fully");
    assert!(halfway.iter().all(|opacity| close(*opacity, 1.0 - (1.0 - TABLET_UNDER_MENU) / 2.0)));
    assert!(gone.iter().all(|opacity| close(*opacity, TABLET_UNDER_MENU)), "almost faded");
    let silk =
        |frame: &Frame| frame.ornaments.iter().find(|ornament| ornament.kind == Kind::Silk).unwrap().opacity;
    assert_eq!(silk(&frames[2]), 1.0, "the field scroll stays");
    // The previews and the score fade with it; the scroll's cord does not.
    let petals = |frame: &Frame, draw: Draw| -> Vec<f32> {
        let batch = frame.batches.iter().find(|batch| batch.draw == draw).unwrap();
        petals_of(frame, batch).iter().map(|petal| petal.base[3]).collect()
    };
    let (cords, brush) =
        (petals(&frames[0], Draw::Ink(Stroke::Cord)), petals(&frames[2], Draw::Ink(Stroke::Cord)));
    let scroll = mount::scroll_marks(&layout, &scene.background).count();
    assert_eq!(cords[..scroll], brush[..scroll], "the scroll's cord does not fade");
    assert!(
        brush[scroll..]
            .iter()
            .zip(&cords[scroll..])
            .all(|(faded, whole)| close(*faded, whole * TABLET_UNDER_MENU))
    );
    let preview = |frame: &Frame| -> f32 {
        let batch = frame.batches.iter().rev().find(|batch| matches!(batch.draw, Draw::Petals(_))).unwrap();
        petals_of(frame, batch).iter().map(|petal| petal.base[3]).sum()
    };
    let alone = Frame::with_backdrops(&scene, &layout, &backdrops);
    assert!(close(preview(&alone) * TABLET_UNDER_MENU, {
        let mut only_scene = Frame::default();
        only_scene.scene(&scene, &layout, &backdrops, TABLET_UNDER_MENU, rig::catalogue);
        preview(&only_scene)
    }));
}

#[test]
fn the_words_of_the_menu_are_letters_in_ink_cut_by_the_roller() {
    let layout = layout();
    let view = menu_view();
    let scene = scene(Vec::new());
    let frame = Frame::with_menu(&scene, &layout, &Backdrops::HUNG, Some(&view));
    let drawing = menu::draw(&layout, &scene.background, &view);
    assert_eq!(frame.prints.len(), drawing.letters.len());
    let letters: Vec<&Batch> =
        frame.batches.iter().filter(|batch| matches!(batch.draw, Draw::Letter(_))).collect();
    assert_eq!(letters.iter().map(|batch| batch.instances.len()).sum::<usize>(), frame.prints.len());
    assert!(letters.iter().all(|batch| batch.clip == Some(drawing.reveal)), "cut by the roller");
    assert_eq!(letters[0].draw, Draw::Letter(drawing.letters[0].glyph), "each letter with its glyph");
    let window = layout.window;
    let (x, y) = (2.0 / window.width, 2.0 / window.height);
    for (print, letter) in frame.prints.iter().zip(&drawing.letters) {
        assert!(close(print.origin[0], letter.origin[0] * x - 1.0));
        assert!(close(print.origin[1], 1.0 - letter.origin[1] * y));
        assert!(close(print.em[0], letter.size * x) && close(print.em[1], letter.size * y));
        assert_eq!(print.pixel, [x, y], "the fringe is one pixel wide");
        let [red, green, blue] = letter.colour;
        assert_eq!(print.ink, [red, green, blue, letter.opacity]);
        assert_eq!(print.grain[0], LETTER_GRAIN);
    }
    let seeds: Vec<[f32; 2]> = frame.prints.iter().map(|print| [print.grain[1], print.grain[2]]).collect();
    assert_ne!(seeds[0], seeds[1], "each letter has its own grain");
    // The letters sit on the paper and under the menu's flowers.
    let first_letter = frame.batches.iter().position(|batch| matches!(batch.draw, Draw::Letter(_))).unwrap();
    let first_flower = frame.batches.iter().rposition(|batch| matches!(batch.draw, Draw::Petals(_))).unwrap();
    assert!(first_letter < first_flower);
}

/// Every flower with the forsythia's rig, which has four long ribbons and a dot.
fn only_forsythia(_: Blossom) -> &'static Rig {
    &Blossom::new(SPRING, Variety::First).flower().rig
}

#[test]
fn a_tool_draws_the_board_the_tablet_and_the_ghosts_with_the_rigs_it_gives() {
    let sakura = blossom(Variety::Fifth, 1.5, 0.5);
    let ghost = sprite(Image::Ghost(Variety::Second), 2.5, 0.5);
    let scene = scene(vec![sakura, ghost]);
    let drawn = Frame::with_rigs(&scene, &layout(), &Backdrops::HUNG, (None, None, None), only_forsythia);
    let forsythia = rig_elements(only_forsythia(Blossom::new(SPRING, Variety::Fifth)));
    // On the field a flower and a silhouette.
    assert_eq!(board_petals(&drawn).len(), forsythia + 1);
    let usual = Frame::with_menu(&scene, &layout(), &Backdrops::HUNG, None);
    assert_eq!(board_petals(&usual).len(), elements(Variety::Fifth) + 1);
    // On the tablet the two pairs of forsythia and sakura become four forsythias.
    let tablet = |frame: &Frame| frame.petals.len() - board_petals(frame).len();
    assert_eq!(tablet(&drawn) + 2 * elements(Variety::Fifth), tablet(&usual) + 2 * forsythia);
    let yellow = rgb(only_forsythia(Blossom::new(SPRING, Variety::Second)).palette.middle);
    let shadow = board_petals(&drawn).into_iter().last().unwrap();
    assert_eq!(&shadow.tip[..3], &yellow[..], "the silhouette takes the colours of the given rig");
}

fn question_view() -> hirahira_game::QuestionView {
    let mut question = hirahira_game::Question::default();
    question.ask();
    question.advance(core::time::Duration::from_secs(1));
    question.view().expect("the question is visible")
}

#[test]
fn without_a_question_the_frame_is_the_one_with_the_menu() {
    let scene = scene(vec![blossom(Variety::First, 0.5, 0.5)]);
    let (layout, backdrops, menu) = (layout(), Backdrops::HUNG, menu_view());
    assert_eq!(
        Frame::with_question(&scene, &layout, &backdrops, (Some(&menu), None, None)),
        Frame::with_menu(&scene, &layout, &backdrops, Some(&menu))
    );
}

#[test]
fn the_question_rests_in_front_of_the_menu_without_its_cord() {
    let layout = layout();
    let paused = Scene { grey: 1.0, ..scene(vec![blossom(Variety::First, 0.5, 0.5)]) };
    let (menu, question) = (menu_view(), question_view());
    let behind = Frame::with_menu(&paused, &layout, &Backdrops::HUNG, Some(&menu));
    let frame =
        Frame::with_question(&paused, &layout, &Backdrops::HUNG, (Some(&menu), None, Some(&question)));
    assert_eq!(frame.batches[..behind.batches.len()], behind.batches[..], "first the menu, as it was");
    let drawing = menu::draw_question(&layout, &paused.background, &question);
    let added = &frame.batches[behind.batches.len()..];
    assert_eq!((added[0].draw, added[0].clip), (Draw::Ornaments, Some(drawing.reveal)), "silk and paper");
    assert_eq!(frame.ornaments.len() - behind.ornaments.len(), drawing.behind.len() + drawing.front.len());
    assert!(frame.ornaments.iter().skip(behind.ornaments.len()).all(|ornament| ornament.grey == 0.0));
    let letters = frame.prints.len() - behind.prints.len();
    assert_eq!(letters, drawing.letters.len(), "the question and its two answers");
    let last = added.last().unwrap();
    assert_eq!((last.draw, last.clip), (Draw::Ornaments, None), "rod and roller last, no cord");
    let alone = Frame::with_question(&paused, &layout, &Backdrops::HUNG, (None, None, Some(&question)));
    let last = alone.batches.last().unwrap();
    assert_eq!((last.draw, last.clip), (Draw::Ink(Stroke::Cord), None), "alone it hangs from its cord");
}

fn scores_view() -> hirahira_game::ScoresView {
    let mut scores = hirahira_game::Scores::new(hirahira_game::HighScores::default());
    scores.season_over(4, 1200);
    scores.advance(core::time::Duration::from_secs(1));
    scores.view().expect("the scores are visible")
}

#[test]
fn the_scores_hang_in_front_of_the_game_and_the_question_rests_on_them_without_its_cord() {
    // Given a paused game whose season has just entered its table
    let layout = layout();
    let paused = Scene { grey: 1.0, ..scene(vec![blossom(Variety::First, 0.5, 0.5)]) };
    let (scores, question) = (scores_view(), question_view());
    // When the scores are hung in front of it
    let behind = Frame::with_question(&paused, &layout, &Backdrops::HUNG, (None, None, None));
    let frame = Frame::with_question(&paused, &layout, &Backdrops::HUNG, (None, Some(&scores), None));
    // Then the game is drawn first, then the scroll, clipped where it is unrolled, with its cord
    let drawing = scores::draw_scores(&layout, &paused.background, &scores);
    let added = &frame.batches[behind.batches.len()..];
    assert_eq!((added[0].draw, added[0].clip), (Draw::Ornaments, Some(drawing.reveal)), "silk and paper");
    assert_eq!(frame.prints.len() - behind.prints.len(), drawing.letters.len());
    let last = frame.batches.last().unwrap();
    assert_eq!((last.draw, last.clip), (Draw::Ink(Stroke::Cord), None), "it hangs from its cord");
    let ema = frame.ornaments.iter().find(|ornament| ornament.kind == Kind::Ema).unwrap();
    assert!(close(ema.opacity, TABLET_UNDER_MENU), "the tablet fades behind it, as behind the menu");
    // And Q in front of them rests on their paper, without its cord
    let both =
        Frame::with_question(&paused, &layout, &Backdrops::HUNG, (None, Some(&scores), Some(&question)));
    let last = both.batches.last().unwrap();
    assert_eq!((last.draw, last.clip), (Draw::Ornaments, None), "rod and roller last, no cord");
}

#[test]
fn the_hi_is_written_below_the_score_and_fades_with_the_tablet() {
    // Given a scene with a best of 12840
    let layout = layout();
    let with_best = Scene { best: Some(12_840), ..scene(Vec::new()) };
    // Then "HI 12840" is written on the tablet, in ink, below the score
    let frame = Frame::new(&with_best, &layout);
    let plain = Frame::new(&scene(Vec::new()), &layout);
    assert_eq!(frame.prints.len() - plain.prints.len(), "HI12840".len(), "a space has no letter");
    let panel = layout.panel;
    let bottom = 1.0 - 2.0 * (panel.y + panel.height) / layout.window.height;
    let top = 1.0 - 2.0 * (panel.y + 4.0 * layout.cell) / layout.window.height;
    assert!(frame.prints.iter().all(|print| print.origin[1] > bottom && print.origin[1] < top));
    // And it fades with the tablet behind a scroll
    let menu = menu_view();
    let hidden = Frame::with_menu(&with_best, &layout, &Backdrops::HUNG, Some(&menu));
    let opacity = hidden.prints.first().unwrap().ink[3];
    assert!(opacity < 0.1, "{opacity}");
    // And in today's garden the pairs still to come take its place
    let today = Scene { left: Some(57), ..with_best };
    let prints = Frame::new(&today, &layout).prints.len();
    assert_eq!(prints - plain.prints.len(), "LEFT57".len());
}

#[test]
fn the_tablet_fades_as_much_as_the_more_unrolled_scroll() {
    let layout = layout();
    let scene = scene(Vec::new());
    let question = question_view();
    let half = hirahira_game::MenuView { unrolled: 0.5, ..menu_view() };
    let tablet = |frame: &Frame| -> f32 {
        let ema = frame.ornaments.iter().find(|ornament| ornament.kind == Kind::Ema).unwrap();
        ema.opacity
    };
    let alone = Frame::with_question(&scene, &layout, &Backdrops::HUNG, (None, None, Some(&question)));
    assert!(close(tablet(&alone), TABLET_UNDER_MENU), "the question alone fades it like the menu");
    let half_question = hirahira_game::QuestionView { unrolled: 0.25, ..question };
    let both =
        Frame::with_question(&scene, &layout, &Backdrops::HUNG, (Some(&half), None, Some(&half_question)));
    assert!(close(tablet(&both), 1.0 - (1.0 - TABLET_UNDER_MENU) / 2.0), "the menu is more unrolled");
}

#[test]
fn the_pond_covers_the_garden_until_it_fades_into_it() {
    use hirahira_game::{Press, Stage, Title};

    let layout = layout();
    let scene = scene(vec![sprite(Image::Bridge, 1.0, 0.5)]);
    let mut title = Title::new(Stage::new(1600, 900));
    title.advance(core::time::Duration::from_secs(4));
    let covering = title.view().unwrap();
    let frame = Frame::with_pond(
        &scene,
        &layout,
        &Backdrops::HUNG,
        Some(&covering),
        (None, None, None),
        rig::catalogue,
    );
    assert!(frame.instances.is_empty() && frame.petals.is_empty(), "the garden is not drawn under the pond");
    assert!(!frame.figures.is_empty());
    assert!(
        draws(&frame).iter().all(|(draw, clip)| matches!(draw, Draw::Figures | Draw::Letter(_)) && !clip)
    );
    assert!(frame.prints.iter().all(|print| print.grain[0] == POND_GRAIN));
    title.press(Press::Confirm);
    title.advance(core::time::Duration::from_secs(1));
    let fading = title.view().unwrap();
    let frame = Frame::with_pond(
        &scene,
        &layout,
        &Backdrops::HUNG,
        Some(&fading),
        (None, None, None),
        rig::catalogue,
    );
    assert!(!frame.instances.is_empty(), "the garden shows through");
    let last = frame.batches.last().unwrap();
    assert_eq!(last.draw, Draw::Figures, "the pond in front of it");
    let plain = Frame::with_pond(&scene, &layout, &Backdrops::HUNG, None, (None, None, None), rig::catalogue);
    assert_eq!(
        plain,
        Frame::with_rigs(&scene, &layout, &Backdrops::HUNG, (None, None, None), rig::catalogue)
    );
    assert!(plain.figures.is_empty());
}

#[test]
fn the_wind_brings_the_air_of_the_season_and_the_ripples_of_the_water() {
    // Given a still garden and the same one with wind
    let still = Frame::new(&scene(Vec::new()), &layout());
    let windy = Frame::new(&Scene { wind: Some(8.0), ..scene(Vec::new()) }, &layout());
    // Then the painting gets its water and the time, and the petals of the air are drawn
    assert_eq!((still.instances[0].water, still.instances[0].time), ([0.0; 4], 0.0));
    assert_eq!((windy.instances[0].water, windy.instances[0].time), (crate::weather::water(SPRING), 8.0));
    assert!(windy.petals.len() > still.petals.len());
    // And while the season changes both seasons are in the air
    let changing = Frame::new(&Scene { wind: Some(8.0), ..changing(Vec::new()) }, &layout());
    assert!(changing.petals.len() > windy.petals.len());
}

#[test]
fn the_plants_of_the_garden_are_drawn_below_the_field() {
    let mut garden = [None; hirahira_game::PLANTS];
    garden[2] = Some(blossom(Variety::First, 2.5, -0.36));
    let bare = Frame::new(&scene(Vec::new()), &layout());
    let planted = Frame::new(&Scene { garden, ..scene(Vec::new()) }, &layout());
    assert!(planted.petals.len() > bare.petals.len());
}

#[test]
fn the_sign_of_the_pause_hangs_in_front_of_the_still_game() {
    let layout = layout();
    let still = Scene { grey: 1.0, ..scene(vec![blossom(Variety::First, 0.5, 0.5)]) };
    let view = hirahira_game::PauseView { unrolled: 1.0, resume: hirahira_game::Resume::Key("P") };
    let before = Frame::with_question(&still, &layout, &Backdrops::HUNG, (None, None, None));
    let paused = Scene { pause: Some(view), ..still };
    let frame = Frame::with_question(&paused, &layout, &Backdrops::HUNG, (None, None, None));
    let drawing = menu::draw_pause(&layout, &paused.background, &view);
    assert!(frame.prints.len() >= drawing.letters.len());
    assert!(frame.ornaments.len() > before.ornaments.len(), "the scroll with its paper");
    assert!(frame.ornaments.iter().rev().take(drawing.front.len()).all(|ornament| ornament.grey == 0.0));
}
