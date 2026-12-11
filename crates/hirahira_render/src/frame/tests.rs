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

use core::f32::consts::FRAC_PI_2;
use hirahira_core::Blossom;
use hirahira_game::{Background, Tint};

const SAKURA_PAIR: PairKinds = PairKinds { pivot: Blossom::Sakura, satellite: Blossom::Jade };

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

fn textures(frame: &Frame) -> Vec<(Texture, bool)> {
    frame.batches.iter().map(|batch| (batch.texture, batch.clip.is_some())).collect()
}

#[test]
fn a_settled_season_draws_one_background_then_panels_board_and_overlay() {
    let frame = Frame::new(&scene(vec![sprite(Image::Bridge, 1.0, 0.5)]), &layout());
    assert_eq!(
        textures(&frame),
        [
            (Texture::Background(Season::Summer), false),
            (Texture::White, false),
            (Texture::Atlas, true),
            (Texture::Atlas, false)
        ]
    );
    assert_eq!(frame.batches[2].clip, Some(layout().board));
    let total: usize = frame.batches.iter().map(|batch| batch.instances.len()).sum();
    assert_eq!(total, frame.instances.len());
    // Due pannelli e i sette segmenti dell'otto.
    assert_eq!(frame.batches[1].instances.len(), 2 + 7);
    // Quattro fiori di anteprima.
    assert_eq!(frame.batches[3].instances.len(), 4);
}

#[test]
fn a_changing_season_fades_the_new_garden_over_the_old() {
    let mut changing = scene(Vec::new());
    changing.background.mix = 0.25;
    let frame = Frame::new(&changing, &layout());
    assert_eq!(frame.batches[0].texture, Texture::Background(Season::Spring));
    assert_eq!(frame.batches[1].texture, Texture::Background(Season::Summer));
    assert_eq!(frame.instances[0].colour, [1.0; 4]);
    assert_eq!(frame.instances[1].colour, [0.25; 4]);
    assert!(!textures(&frame).contains(&(Texture::Atlas, true)), "nessuno sprite, nessun gruppo del campo");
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
    let frame =
        Frame::new(&scene(vec![sprite(Image::Blossom(Blossom::Camellia, Pose::Idle), 0.5, 0.5)]), &layout);
    let board = &frame.instances[frame.batches[2].instances.start as usize];
    let (x, y) = layout.on_board(0.5, 0.5);
    assert!(close(board.centre[0], x / 1600.0 * 2.0 - 1.0));
    assert!(close(board.centre[1], 1.0 - y / 900.0 * 2.0));
    let half = TILE_SPAN * layout.cell / 2.0;
    assert!(close(board.axis_x[0], half * 2.0 / 1600.0) && close(board.axis_x[1], 0.0));
    assert!(close(board.axis_y[0], 0.0) && close(board.axis_y[1], half * 2.0 / 900.0));
    assert_eq!(board.colour, [1.0; 4]);
    assert_eq!((board.uv_min, board.uv_max), atlas::uv(Image::Blossom(Blossom::Camellia, Pose::Idle)));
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
    let mut petal = sprite(Image::Petal(1, Tint::Blossom(Blossom::Wisteria)), 7.0, 3.0);
    petal.opacity = 0.5;
    let frame = Frame::new(&scene(vec![sprite(Image::Ghost(Blossom::Sakura), 2.5, 0.5), petal]), &layout());
    let ghost = frame.instances[frame.batches[2].instances.start as usize];
    assert_eq!(ghost.colour, [GHOST_OPACITY; 4]);
    let overlay = &frame.batches[3];
    assert_eq!(overlay.instances.len(), 5);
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
    let preview = &frame.instances[frame.batches.last().unwrap().instances.start as usize..];
    let size = |instance: &Instance| instance.axis_x[0];
    assert!(close(size(&preview[0]), size(&preview[1])));
    assert!(size(&preview[0]) > size(&preview[2]));
    assert_eq!(
        (preview[0].uv_min, preview[0].uv_max),
        atlas::uv(Image::Blossom(Blossom::Sakura, Pose::Idle))
    );
    assert_eq!((preview[1].uv_min, preview[1].uv_max), atlas::uv(Image::Blossom(Blossom::Jade, Pose::Idle)));
    assert!(preview[1].centre[1] > preview[0].centre[1], "il secondo fiore sta sopra");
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
    let glowing =
        Sprite { light: 0.5, opacity: 0.5, ..sprite(Image::Blossom(Blossom::Sakura, Pose::Idle), 1.0, 1.0) };
    let frame = Frame::new(&scene(vec![glowing]), &layout());
    assert_eq!(board_instance(&frame).light, LIGHT.map(|value| value * 0.25));
    assert!(close(board_instance(&frame).light[0], 0.25) && board_instance(&frame).light[2] < 0.25);
    let unlit = frame.batches.iter().filter(|batch| batch.texture != Texture::Atlas || batch.clip.is_none());
    for batch in unlit {
        let range = batch.instances.start as usize..batch.instances.end as usize;
        assert!(frame.instances[range].iter().all(|instance| instance.light == [0.0; 3]));
    }
}

#[test]
fn a_tint_multiplies_the_colour_of_the_image() {
    let warm = [1.0, 0.8, 0.5];
    let sprites = vec![
        Sprite { tint: warm, ..sprite(Image::Bridge, 1.0, 1.0) },
        Sprite {
            tint: warm,
            opacity: 0.5,
            ..sprite(Image::Petal(0, Tint::Blossom(Blossom::Jade)), 1.0, 1.0)
        },
    ];
    let frame = Frame::new(&scene(sprites), &layout());
    assert_eq!(board_instance(&frame).colour, [1.0, 0.8, 0.5, 1.0]);
    let petal = frame.instances[frame.batches[3].instances.end as usize - 1];
    let [red, green, blue] = atlas::tint(Image::Petal(0, Tint::Blossom(Blossom::Jade)));
    assert_eq!(petal.colour, [red * 0.5, green * 0.8 * 0.5, blue * 0.5 * 0.5, 0.5]);
}
