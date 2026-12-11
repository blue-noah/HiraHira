#![allow(clippy::float_cmp, reason = "i valori attesi sono calcolati con le stesse operazioni")]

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
        light: [15.0, 16.0, 17.0],
    };
    let mut bytes = Vec::new();
    instance.write(&mut bytes);
    assert_eq!(bytes.len(), Instance::SIZE);
    let floats: Vec<f32> =
        bytes.chunks(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap())).collect();
    assert_eq!(floats, (1..=17).map(|value| f32::from(u8::try_from(value).unwrap())).collect::<Vec<_>>());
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

use core::f32::consts::FRAC_PI_2;
use hirahira_core::Variety;
use hirahira_game::{Background, Bloom, FrostPose, Tint};

const SAKURA_PAIR: PairKinds = PairKinds { pivot: Variety::First, satellite: Variety::Fifth };

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-4
}

fn sprite(image: Image, x: f32, y: f32) -> Sprite {
    Sprite::new(image, x, y)
}

fn board_instance(frame: &Frame) -> Instance {
    frame.instances[frame.batches[2].instances.start as usize]
}

fn scene(sprites: Vec<Sprite>) -> Scene {
    Scene {
        background: Background { season: Season::Summer, previous: Season::Spring, mix: 1.0, tint: [1.0; 3] },
        sprites,
        preview: [SAKURA_PAIR, SAKURA_PAIR],
        score: 8,
        chain: 0,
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

/// I petali disegnati con il ritaglio del campo.
fn board_petals(frame: &Frame) -> Vec<Petal> {
    let board =
        frame.batches.iter().filter(|batch| matches!(batch.draw, Draw::Petals(_)) && batch.clip.is_some());
    board.flat_map(|batch| petals_of(frame, batch)).collect()
}

fn blossom(blossom: Variety, x: f32, y: f32) -> Sprite {
    sprite(Image::Blossom(blossom), x, y)
}

fn elements(blossom: Variety) -> usize {
    rig::rig(blossom).whorls.iter().map(|whorl| usize::from(whorl.count)).sum()
}

#[test]
fn a_settled_season_draws_one_background_then_panels_board_and_overlay() {
    let frame = Frame::new(&scene(vec![sprite(Image::Bridge, 1.0, 0.5)]), &layout());
    assert_eq!(
        draws(&frame)[..4],
        [
            (Draw::Sprites(Texture::Background(Season::Summer)), false),
            (Draw::Sprites(Texture::White), false),
            (Draw::Sprites(Texture::Atlas), true),
            (Draw::Petals(Shape::Notched), false),
        ]
    );
    assert_eq!(frame.batches[2].clip, Some(layout().board));
    let total = |petals: bool| -> usize {
        let chosen = frame.batches.iter().filter(|batch| matches!(batch.draw, Draw::Petals(_)) == petals);
        chosen.map(|batch| batch.instances.len()).sum()
    };
    assert_eq!(total(false), frame.instances.len());
    assert_eq!(total(true), frame.petals.len());
    // Due pannelli e i sette segmenti dell'otto.
    assert_eq!(frame.batches[1].instances.len(), 2 + 7);
    // Le anteprime sono due sakura e due giade vettoriali.
    let preview = 2 * elements(Variety::First) + 2 * elements(Variety::Fifth);
    assert_eq!(frame.petals.len(), preview);
    assert!(frame.batches[3..].iter().all(|batch| batch.clip.is_none()));
}

#[test]
fn a_changing_season_fades_the_new_garden_over_the_old() {
    let mut changing = scene(Vec::new());
    changing.background.mix = 0.25;
    let frame = Frame::new(&changing, &layout());
    assert_eq!(frame.batches[0].draw, Draw::Sprites(Texture::Background(Season::Spring)));
    assert_eq!(frame.batches[1].draw, Draw::Sprites(Texture::Background(Season::Summer)));
    assert_eq!(frame.instances[0].colour, [1.0; 4]);
    assert_eq!(frame.instances[1].colour, [0.25; 4]);
    assert!(draws(&frame).iter().all(|(_, clipped)| !clipped), "nessuno sprite, nessun gruppo del campo");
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
fn sprites_sit_on_the_board_at_their_scale() {
    let layout = layout();
    let frost = Image::Frost(FrostPose::Idle);
    let frame = Frame::new(&scene(vec![sprite(frost, 0.5, 0.5)]), &layout);
    let board = &frame.instances[frame.batches[2].instances.start as usize];
    let (x, y) = layout.on_board(0.5, 0.5);
    assert!(close(board.centre[0], x / 1600.0 * 2.0 - 1.0));
    assert!(close(board.centre[1], 1.0 - y / 900.0 * 2.0));
    let half = TILE_SPAN * layout.cell / 2.0;
    assert!(close(board.axis_x[0], half * 2.0 / 1600.0) && close(board.axis_x[1], 0.0));
    assert!(close(board.axis_y[0], 0.0) && close(board.axis_y[1], half * 2.0 / 900.0));
    assert_eq!(board.colour, [1.0; 4]);
    assert_eq!((board.uv_min, board.uv_max), atlas::uv(frost));
}

#[test]
fn a_quarter_turn_swaps_the_axes() {
    let mut turned = sprite(Image::Bridge, 1.0, 1.0);
    turned.rotation = FRAC_PI_2;
    let frame = Frame::new(&scene(vec![turned]), &layout());
    let stem = &frame.instances[frame.batches[2].instances.start as usize];
    assert!(close(stem.axis_x[0], 0.0) && stem.axis_x[1] > 0.0);
    assert!(stem.axis_y[0] < 0.0 && close(stem.axis_y[1], 0.0));
}

#[test]
fn ghosts_are_faint_and_petals_take_their_colour_outside_the_board_clip() {
    let mut petal = sprite(Image::Petal(1, Tint::Blossom(Variety::Third)), 7.0, 3.0);
    petal.opacity = 0.5;
    let frame = Frame::new(&scene(vec![sprite(Image::Ghost(Variety::First), 2.5, 0.5), petal]), &layout());
    let ghost = frame.instances[frame.batches[2].instances.start as usize];
    assert_eq!(ghost.colour, [GHOST_OPACITY; 4]);
    let overlay = frame.batches.last().unwrap();
    assert_eq!(
        (overlay.draw, overlay.clip, overlay.instances.len()),
        (Draw::Sprites(Texture::Atlas), None, 1)
    );
    let drawn = frame.instances[overlay.instances.end as usize - 1];
    let [red, green, blue] = atlas::tint(petal.image);
    assert_eq!(drawn.colour, [red * 0.5, green * 0.5, blue * 0.5, 0.5]);
}

#[test]
fn the_score_is_written_in_the_panel() {
    let mut scored = scene(Vec::new());
    scored.score = 1111;
    let frame = Frame::new(&scored, &layout());
    assert_eq!(frame.batches[1].instances.len(), 2 + 4 * 2);
}

#[test]
fn the_preview_shows_the_next_pair_larger_than_the_one_after() {
    let frame = Frame::new(&scene(Vec::new()), &layout());
    let sakura = elements(Variety::First);
    let flower = sakura + elements(Variety::Fifth);
    let petals = &frame.petals;
    let size = |petal: &Petal| petal.x_axis[0];
    assert_eq!(petals.len(), 2 * flower);
    assert!(size(&petals[flower]) > 0.0);
    assert!(close(size(&petals[0]) * 0.7 / 0.9, size(&petals[flower])), "la coppia dopo è più piccola");
    assert_eq!(
        petals[0].base[..3],
        rig::rig(Variety::First).palette.base.map(|value| f32::from(value) / 255.0)
    );
    assert_eq!(
        petals[sakura].base[..3],
        rig::rig(Variety::Fifth).palette.base.map(|value| f32::from(value) / 255.0)
    );
    assert!(petals[sakura].centre[1] > petals[0].centre[1], "il secondo fiore sta sopra");
}

#[test]
fn a_squashed_sprite_is_wider_than_it_is_tall() {
    let layout = layout();
    let squashed = Sprite { scale_x: 1.2, scale_y: 0.8, ..sprite(Image::Bridge, 1.0, 1.0) };
    let drawn = board_instance(&Frame::new(&scene(vec![squashed]), &layout));
    let half = TILE_SPAN * layout.cell / 2.0;
    assert!(close(drawn.axis_x[0], half * 1.2 * 2.0 / 1600.0) && close(drawn.axis_x[1], 0.0));
    assert!(close(drawn.axis_y[0], 0.0) && close(drawn.axis_y[1], half * 0.8 * 2.0 / 900.0));
}

#[test]
fn light_is_a_warm_glow_that_fades_with_the_sprite() {
    let glowing = Sprite { light: 0.5, opacity: 0.5, ..sprite(Image::Bridge, 1.0, 1.0) };
    let frame = Frame::new(&scene(vec![glowing]), &layout());
    assert_eq!(board_instance(&frame).light, LIGHT.map(|value| value * 0.25));
    assert!(close(board_instance(&frame).light[0], 0.25) && board_instance(&frame).light[2] < 0.25);
    let unlit = frame.batches.iter().filter(|batch| batch.clip.is_none());
    for batch in unlit {
        let range = batch.instances.start as usize..batch.instances.end as usize;
        match batch.draw {
            Draw::Sprites(_) => {
                assert!(frame.instances[range].iter().all(|instance| instance.light == [0.0; 3]));
            }
            Draw::Petals(_) => assert!(frame.petals[range].iter().all(|petal| petal.light == [0.0; 3])),
        }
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
    let sprites = vec![
        Sprite { tint: warm, ..sprite(Image::Bridge, 1.0, 1.0) },
        Sprite {
            tint: warm,
            opacity: 0.5,
            ..sprite(Image::Petal(0, Tint::Blossom(Variety::Fifth)), 1.0, 1.0)
        },
    ];
    let frame = Frame::new(&scene(sprites), &layout());
    assert_eq!(board_instance(&frame).colour, [1.0, 0.8, 0.5, 1.0]);
    let petal = frame.instances[frame.batches.last().unwrap().instances.end as usize - 1];
    let [red, green, blue] = atlas::tint(Image::Petal(0, Tint::Blossom(Variety::Fifth)));
    assert_eq!(petal.colour, [red * 0.5, green * 0.8 * 0.5, blue * 0.5 * 0.5, 0.5]);
}

#[test]
fn a_blossom_becomes_the_petals_of_its_rig_in_order_inside_the_board() {
    let layout = layout();
    let frame = Frame::new(&scene(vec![blossom(Variety::First, 0.5, 0.5)]), &layout);
    let board: Vec<(Draw, usize)> = frame
        .batches
        .iter()
        .filter(|batch| batch.clip == Some(layout.board))
        .map(|batch| (batch.draw, batch.instances.len()))
        .collect();
    assert_eq!(
        board,
        [
            (Draw::Petals(Shape::Notched), 5),
            (Draw::Petals(Shape::Filament), 9),
            (Draw::Petals(Shape::Dot), 10)
        ]
    );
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
    // Il primo petalo punta in alto.
    assert!(close(petals[0].y_axis[0], 0.0) && close(petals[0].y_axis[1], 1.0));
    let seeds: Vec<[f32; 2]> = petals.iter().map(|petal| petal.brush).collect();
    assert_ne!(seeds[0], seeds[1], "ogni petalo ha le sue pennellate");
}

#[test]
fn petals_get_the_brush_and_the_rim_while_the_centre_stays_smooth() {
    let petals = board_petals(&Frame::new(&scene(vec![blossom(Variety::Fourth, 1.0, 1.0)]), &layout()));
    assert_eq!((petals[0].middle[3], petals[0].tip[3]), (BRUSH_STRENGTH, EDGE_STRENGTH));
    let centre = petals.last().unwrap();
    assert_eq!((centre.middle[3], centre.tip[3]), (0.0, 0.0));
    assert_eq!(centre.tip[..3], [1.0, 179.0 / 255.0, 71.0 / 255.0]);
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
    // Schiacciato a metà altezza, poi girato di un quarto: la punta del primo petalo va a sinistra.
    assert!(close(petals[0].y_axis[0], -0.5) && close(petals[0].y_axis[1], 0.0));
    let [red, green, blue] = rig::rig(Variety::Second).palette.tip.map(|value| f32::from(value) / 255.0);
    assert_eq!(petals[0].tip[..3], [red * 0.5, green * 0.8, blue * 0.5]);
}

#[test]
fn a_blossom_the_wind_peels_flies_over_everything_outside_the_board() {
    let layout = layout();
    let peeled = |peel| Sprite { bloom: Bloom { peel, ..Bloom::OPEN }, ..blossom(Variety::Fifth, 5.5, 1.0) };
    let frame = Frame::new(&scene(vec![peeled(0.0), peeled(0.3), peeled(1.0)]), &layout);
    let whole = elements(Variety::Fifth);
    assert_eq!(board_petals(&frame).len(), whole, "il fiore intatto resta nel campo");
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
        "l'anteprima, il fiore che si sfoglia e niente del fiore volato via"
    );
    assert!(loose.iter().all(|petal| petal.base[3] > 0.0), "i petali svaniti non si disegnano");
    let right_edge = (layout.board.x + layout.board.width) / layout.window.width * 2.0 - 1.0;
    let beyond = |petal: &Petal| petal.centre[0] + petal.origin[0] * petal.radius[0] > right_edge;
    assert!(loose.iter().any(beyond), "i petali in volo escono dal campo senza essere tagliati");
}

#[test]
fn a_shine_crosses_only_the_petals_of_its_blossom() {
    let shine = |shine| {
        let shining = Sprite { bloom: Bloom { shine, ..Bloom::OPEN }, ..blossom(Variety::First, 1.0, 1.0) };
        board_petals(&Frame::new(&scene(vec![shining]), &layout()))
    };
    assert!(shine(None).iter().all(|petal| petal.shine == NO_SHINE));
    let start = shine(Some(0.0));
    assert!(start[..5].iter().all(|petal| close(petal.shine, SHINE_PATH.0)));
    assert!(start[5..].iter().all(|petal| petal.shine == NO_SHINE), "il centro resta in ombra");
    assert!(shine(Some(1.0))[..5].iter().all(|petal| close(petal.shine, SHINE_PATH.1)));
    assert!(shine(Some(0.5))[..5].iter().all(|petal| close(petal.shine, 0.5)));
}

#[test]
fn neighbouring_blossoms_of_the_same_shape_share_one_draw() {
    let sprites = vec![blossom(Variety::Third, 0.5, 0.5), blossom(Variety::Third, 1.5, 0.5)];
    let frame = Frame::new(&scene(sprites), &layout());
    let board: Vec<(Draw, usize)> = frame
        .batches
        .iter()
        .filter(|batch| batch.clip.is_some())
        .map(|batch| (batch.draw, batch.instances.len()))
        .collect();
    assert_eq!(board, [(Draw::Petals(Shape::Floret), 2 * elements(Variety::Third))]);
}
