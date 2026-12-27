#![allow(clippy::float_cmp, reason = "the expected values are exact")]

use core::f32::consts::FRAC_PI_2;

use hirahira_core::Variety;

use super::*;

/// The seasons of the Japanese garden.
const SPRING: Season = japan(0);
const SUMMER: Season = japan(1);
const AUTUMN: Season = japan(2);
const WINTER: Season = japan(3);

/// Season `index` of the Japanese garden.
const fn japan(index: usize) -> Season {
    Season::new(0, index).unwrap()
}

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-5
}

fn close_point(left: [f32; 2], right: [f32; 2]) -> bool {
    close(left[0], right[0]) && close(left[1], right[1])
}

/// The catalogue's sakura: five notched petals and the stamens, 24 elements.
fn sakura() -> &'static Rig {
    &Blossom::new(SPRING, Variety::Fifth).flower().rig
}

/// The catalogue's forsythia: four long ribbons.
fn forsythia() -> &'static Rig {
    &Blossom::new(SPRING, Variety::First).flower().rig
}

/// A wisteria seen from above: two rings of florets away from the centre and one at the centre.
static WISTERIA: Rig = Rig {
    palette: Palette { base: [91, 58, 156], middle: [154, 114, 217], tip: [216, 200, 246] },
    whorls: &[
        Whorl { distance: 0.66, ..Whorl::petals(Shape::Quatrefoil, 10, 0.0, 0.52, 1.0) },
        Whorl { distance: 0.32, ..Whorl::petals(Shape::Quatrefoil, 6, 0.29, 0.52, 1.0) },
        Whorl::petals(Shape::Quatrefoil, 1, 0.0, 0.52, 1.0),
    ],
};

/// A leaf with colours of its own, which the wind carries away like a petal.
static PAINTED: Rig = Rig {
    palette: Palette { base: [0; 3], middle: [1; 3], tip: [2; 3] },
    whorls: &[
        Whorl::single(Shape::Leaf, [0.0, 0.0], 0.25, 1.0, 1.0, Fill::Painted(Palette::plain([3; 3], [4; 3]))),
        Whorl::centre(Shape::Dot, 1, 0.0, 0.2, 1.0, Palette::plain([5; 3], [6; 3])),
    ],
};

#[test]
fn affine_transformations_compose_inner_first() {
    assert_eq!(Affine::IDENTITY.apply([2.0, 3.0]), [2.0, 3.0]);
    let moved = Affine::translation(1.0, 2.0).then(Affine::scale(2.0, 3.0));
    assert_eq!(moved.apply([1.0, 1.0]), [3.0, 5.0]);
    let turned = Affine::rotation(FRAC_PI_2);
    assert!(close_point(turned.apply([1.0, 0.0]), [0.0, 1.0]), "anticlockwise");
    let both = turned.then(Affine::translation(1.0, 0.0));
    assert!(close_point(both.apply([0.0, 0.0]), [0.0, 1.0]));
}

#[test]
fn at_rest_the_first_petal_points_up_and_the_others_follow_clockwise() {
    let petals: Vec<Placed> = petals(sakura(), Bloom::OPEN).collect();
    assert_eq!(petals.len(), sakura().elements());
    assert!(petals.iter().all(|petal| petal.opacity == 1.0));
    assert_eq!(petals[0].shape, Shape::Notched);
    assert!(close_point(petals[0].transform.apply([0.0, 1.0]), [0.0, 1.0]));
    let second = petals[1].transform.apply([0.0, 1.0]);
    assert!(second[0] > 0.9 && second[1] > 0.3, "the second petal is on the right, turned by 72°");
    assert!(close(petals[0].transform.x_axis[0], 0.74), "the width in parts of the length");
    let seeds: Vec<u16> = petals.iter().map(|petal| petal.seed).collect();
    assert_eq!(seeds, (0..24).collect::<Vec<_>>());
}

#[test]
fn whorls_sit_at_their_distance_from_the_centre() {
    let petals: Vec<Placed> = petals(&WISTERIA, Bloom::OPEN).collect();
    assert!(close_point(petals[0].transform.origin, [0.0, 0.66]));
    assert!(close_point(petals[16].transform.origin, [0.0, 0.0]));
    assert!(close(petals[0].transform.y_axis[1], 0.52));
}

#[test]
fn the_wind_takes_the_rightmost_petals_first_and_fades_the_centre() {
    let peeled = |peel| petals(sakura(), Bloom { peel, ..Bloom::OPEN }).collect::<Vec<_>>();
    let rest = peeled(0.0);
    let early = peeled(0.3);
    // The second petal is the rightmost: it leaves first; the fifth, on the left, waits.
    assert!(early[1].transform.origin[0] > rest[1].transform.origin[0] + 0.5);
    assert!(early[1].opacity < 1.0);
    assert_eq!(early[4], rest[4]);
    let centre = early.iter().find(|petal| petal.fill != Fill::Petal).unwrap();
    assert!(close(centre.opacity, 1.0 - 0.3 * 1.8));
    let gone = peeled(1.0);
    assert!(gone.iter().all(|petal| petal.opacity == 0.0), "nothing is left once fully stripped");
}

#[test]
fn a_petal_waits_for_its_turn_then_flies_right_turning_and_fading() {
    assert_eq!(PetalPose::peeled(0.2, 0.5, 3), PetalPose::REST);
    let flying = PetalPose::peeled(0.3, 0.0, 3);
    assert!(flying.offset[0] > 1.0 && flying.turn > 0.0);
    assert!(flying.opacity > 0.0 && flying.opacity < 1.0);
    assert_eq!(PetalPose::peeled(1.0, 0.0, 3).opacity, 0.0);
}

#[test]
fn a_closed_bud_draws_its_petals_short_narrow_and_close_to_a_smaller_centre() {
    let bud = Bloom { open: 0.0, ..Bloom::OPEN };
    let closed: Vec<Placed> = petals(&WISTERIA, bud).collect();
    let open: Vec<Placed> = petals(&WISTERIA, Bloom::OPEN).collect();
    // The outer floret: 45% long, 75% wide, at 70% of the distance.
    assert!(close(closed[0].transform.y_axis[1], 0.45 * open[0].transform.y_axis[1]));
    assert!(close(closed[0].transform.x_axis[0], 0.75 * open[0].transform.x_axis[0]));
    assert!(close_point(closed[0].transform.origin, [0.0, 0.7 * 0.66]));
    let half: Vec<Placed> = petals(&WISTERIA, Bloom { open: 0.5, ..Bloom::OPEN }).collect();
    assert!(close(half[0].transform.y_axis[1], 0.725 * 0.52));
    let past = petals(&WISTERIA, Bloom { open: 3.0, ..Bloom::OPEN }).next();
    assert_eq!(past, Some(open[0]), "it does not open more than open");

    let centre = |bloom| petals(sakura(), bloom).last().unwrap();
    let (small, whole) = (centre(bud), centre(Bloom::OPEN));
    assert!(close(small.transform.x_axis[0], 0.6 * whole.transform.x_axis[0]));
    assert!(close(small.opacity, 1.0));
    let stamens: Vec<Placed> = petals(sakura(), bud).filter(|petal| petal.shape == Shape::Dot).collect();
    let [x, y] = stamens[0].transform.origin;
    assert!(close(x.hypot(y), 0.6 * 0.32), "the anthers move closer to the centre");
}

#[test]
fn quivering_petals_turn_and_stretch_each_on_its_own() {
    let still: Vec<Placed> = petals(sakura(), Bloom::OPEN).collect();
    let quivering: Vec<Placed> = petals(sakura(), Bloom { flutter: Some(1.3), ..Bloom::OPEN }).collect();
    let turn = |petal: &Placed| petal.transform.y_axis[0].atan2(petal.transform.y_axis[1]);
    let length = |petal: &Placed| petal.transform.y_axis[0].hypot(petal.transform.y_axis[1]);
    let turns: Vec<f32> = still.iter().zip(&quivering).take(5).map(|(a, b)| turn(b) - turn(a)).collect();
    assert!(turns.iter().all(|turn| turn.abs() <= QUIVER + 1e-5), "a light quiver: {turns:?}");
    assert!(turns.iter().any(|turn| turn.abs() > 0.01));
    assert!(turns.windows(2).all(|pair| !close(pair[0], pair[1])), "each petal has its own phase");
    let stretch = length(&quivering[0]) / length(&still[0]);
    assert!((stretch - 1.0).abs() <= QUIVER_STRETCH + 1e-5 && !close(stretch, 1.0));
    assert_eq!(quivering[5..], still[5..], "the centre does not quiver");
}

#[test]
fn a_centre_fades_while_the_wind_peels_the_blossom() {
    let peeled = |peel| PetalPose::centre(Bloom { peel, ..Bloom::OPEN });
    assert_eq!(peeled(0.0), PetalPose::REST);
    assert!(close(peeled(0.3).opacity, 1.0 - 0.3 * 1.8));
    assert_eq!(peeled(Bloom::DETACHED + 0.2).opacity, 0.0);
}

#[test]
fn ranks_follow_how_far_right_a_petal_points() {
    static CROSS: Rig = Rig {
        palette: Palette { base: [0; 3], middle: [1; 3], tip: [2; 3] },
        whorls: &[Whorl::petals(Shape::Ribbon, 4, 0.0, 1.0, 1.0)],
    };
    let ranks = ranks(&CROSS);
    // Up, right, down, left: right first, then up and down in order, left last.
    assert_eq!([0, 1, 2, 3].map(|seed| ranks.rank(seed)), [1.0 / 3.0, 0.0, 2.0 / 3.0, 1.0]);
}

#[test]
fn the_hash_spreads_seeds_between_zero_and_one() {
    let values: Vec<f32> = (0..64).map(hash).collect();
    assert!(values.iter().all(|value| (0.0..1.0).contains(value)));
    assert!(values.iter().any(|value| *value < 0.25) && values.iter().any(|value| *value > 0.75));
    assert_eq!(hash(5), hash(5));
    assert_ne!(hash(5), hash(6));
}

#[test]
fn a_whorl_can_sit_away_from_the_centre_and_be_taken_by_the_wind_from_there() {
    static TWO: Rig = Rig {
        palette: Palette { base: [0; 3], middle: [1; 3], tip: [2; 3] },
        whorls: &[
            Whorl::single(Shape::Leaf, [-0.5, 0.0], 0.25, 1.0, 1.0, Fill::Petal),
            Whorl::single(Shape::Leaf, [0.2, 0.1], 0.75, 1.0, 1.0, Fill::Petal),
        ],
    };
    let placed: Vec<Placed> = petals(&TWO, Bloom::OPEN).collect();
    assert!(close_point(placed[0].transform.origin, [-0.5, 0.0]));
    assert!(close_point(placed[0].transform.apply([0.0, 1.0]), [0.5, 0.0]), "turned a quarter, to the right");
    let closed: Vec<Placed> = petals(&TWO, Bloom { open: 0.0, ..Bloom::OPEN }).collect();
    assert!(close_point(closed[1].transform.origin, [0.2 * 0.7, 0.1 * 0.7]), "it shrinks with the flower");
    // The first points further right, but its whorl sits further left: 0.5 against -0.8.
    let ranks = ranks(&TWO);
    assert_eq!([ranks.rank(0), ranks.rank(1)], [0.0, 1.0]);
}

#[test]
fn every_image_of_the_scene_has_a_look_in_the_season_shown() {
    for season in [SPRING, SUMMER, AUTUMN, WINTER] {
        for variety in Variety::ALL {
            let blossom = Blossom::new(season, variety);
            let flower = &blossom.flower().rig;
            assert_eq!(look(Image::Blossom(variety), season, catalogue), Look::Rig(flower, flower.palette));
            assert_eq!(look(Image::Ghost(variety), season, catalogue), Look::Silhouette(blossom));
            let Look::Rig(petal, palette) = look(Image::Petal(0, Tint::Blossom(variety)), season, catalogue)
            else {
                panic!()
            };
            assert_eq!(
                (petal.whorls.len(), palette),
                (1, flower.palette),
                "the petal has the flower's colours"
            );
        }
        for (image, rig) in [
            (Image::Bridge, &BRIDGE),
            (Image::Frost, &FROST),
            (Image::Rare, &RARE),
            (Image::Sparkle, &SPARKLE),
        ] {
            assert_eq!(look(image, season, catalogue), Look::Rig(rig, rig.palette));
        }
        assert_eq!(
            look(Image::Petal(2, Tint::Frost), season, catalogue),
            Look::Rig(&PETALS[2], FROST.palette)
        );
        assert_eq!(look(Image::Petal(2, Tint::Rare), season, catalogue), Look::Rig(&PETALS[2], RARE.palette));
        assert_eq!(
            look(Image::Petal(7, Tint::Frost), season, catalogue),
            look(Image::Petal(2, Tint::Frost), season, catalogue)
        );
    }
    let summer = look(Image::Blossom(Variety::Fifth), SUMMER, catalogue);
    assert_ne!(
        look(Image::Blossom(Variety::Fifth), SPRING, catalogue),
        summer,
        "a place changes flower with the season"
    );
}

#[test]
fn flying_petals_are_centred_on_their_sprite() {
    for petal in &PETALS {
        let placed = petals(petal, Bloom::OPEN).next().unwrap();
        assert!(close_point(placed.transform.apply([0.0, 0.5]), [0.0, 0.0]), "{petal:?}");
    }
}

#[test]
fn forms_list_the_shapes_then_one_silhouette_for_every_flower_of_the_catalogue() {
    let forms: Vec<Form> = Form::all().collect();
    assert_eq!(forms.len(), Shape::ALL.len() + Blossom::COUNT);
    assert!(forms.iter().enumerate().all(|(index, form)| form.index() == index));
    let first = Blossom::new(SPRING, Variety::First);
    assert_eq!(forms[Shape::ALL.len()], Form::Silhouette(first));
    assert_eq!(Form::Shape(Shape::Star).polygon(catalogue), polygon(Shape::Star.outline()));
    assert_eq!(Form::Silhouette(first).polygon(catalogue), silhouette(forsythia()));
}

#[test]
fn a_silhouette_follows_the_outermost_edge_of_its_blossom_in_every_direction() {
    let sakura = silhouette(sakura());
    assert_eq!(sakura.points.len(), usize::from(RAYS));
    assert_eq!((sakura.kernel, sakura.gradient), ([0.0, 0.0], FLAT));
    let reach = |point: &Point| point[0].hypot(point[1]);
    // At the top is the notch of the first petal: its tip is at 0.86, the lobes beside it almost
    // at 1.
    assert!(close(reach(&sakura.points[0]), 0.86));
    assert!(sakura.points.iter().all(|point| reach(point) <= 1.0 + 1e-3));
    assert!(sakura.points.iter().map(reach).fold(0.0, f32::max) > 0.95);
    // Between two petals the silhouette comes back in towards the centre.
    let between = usize::from(RAYS) / 10;
    assert!(reach(&sakura.points[between]) < 0.7, "{}", reach(&sakura.points[between]));
    let forsythia = silhouette(forsythia());
    let reaches: Vec<f32> = forsythia.points.iter().map(reach).collect();
    assert!(reaches.iter().fold(0.0, |most: f32, value| most.max(*value)) > 1.1, "the long ribbons");
    assert!(reaches.iter().all(|value| *value >= SILHOUETTE_CORE));
}

#[test]
fn a_ray_crosses_a_segment_only_ahead_of_the_centre_and_within_its_ends() {
    assert_eq!(crossing([1.0, 0.0], [2.0, -1.0], [2.0, 1.0]), Some(2.0));
    assert_eq!(crossing([-1.0, 0.0], [2.0, -1.0], [2.0, 1.0]), None, "behind the centre");
    assert_eq!(crossing([1.0, 0.0], [2.0, 1.0], [2.0, 3.0]), None, "past the end");
    assert_eq!(crossing([1.0, 0.0], [2.0, 0.0], [3.0, 0.0]), None, "parallel");
}

#[test]
fn an_empty_direction_keeps_the_silhouette_around_the_centre() {
    static PETAL: Rig = Rig {
        palette: Palette { base: [0; 3], middle: [1; 3], tip: [2; 3] },
        whorls: &[Whorl { distance: 0.5, ..Whorl::petals(Shape::Leaf, 1, 0.0, 0.5, 1.0) }],
    };
    let lonely = silhouette(&PETAL);
    let half = usize::from(RAYS) / 2;
    assert!(close(lonely.points[half][0].hypot(lonely.points[half][1]), SILHOUETTE_CORE));
    assert!(close(lonely.points[0][1], 1.0));
}

#[test]
fn a_painted_leaf_flies_away_like_a_petal_while_a_plain_centre_fades() {
    let peeled: Vec<Placed> = petals(&PAINTED, Bloom { peel: 0.6, ..Bloom::OPEN }).collect();
    assert!(peeled[0].transform.origin[0] > 0.5, "the leaf flies away");
    assert_eq!(peeled[1].opacity, 0.0, "the centre has already faded");
    assert_eq!(ranks(&PAINTED).petals, 1);
}

#[test]
fn petals_attached_to_the_centre_take_their_turn_as_if_they_reached_the_edge() {
    static CENTRED: Rig = Rig {
        palette: Palette { base: [0; 3], middle: [1; 3], tip: [2; 3] },
        whorls: &[Whorl::petals(Shape::Quatrefoil, 3, 0.0, 0.52, 1.0)],
    };
    static EDGE: Rig = Rig {
        palette: Palette { base: [0; 3], middle: [1; 3], tip: [2; 3] },
        whorls: &[Whorl { distance: 1.0, ..Whorl::petals(Shape::Quatrefoil, 3, 0.0, 0.52, 1.0) }],
    };
    assert_eq!(ranks(&CENTRED).keys, ranks(&EDGE).keys);
    assert_eq!(ranks(&CENTRED).petals, 3);
}

/// Every flower with a single rig: the forsythia.
fn only_forsythia(_: Blossom) -> &'static Rig {
    forsythia()
}

#[test]
fn a_tool_can_draw_every_flower_with_a_rig_of_its_own() {
    let sakura = Blossom::new(SPRING, Variety::Fifth);
    assert_eq!(catalogue(sakura), &sakura.flower().rig);
    let rig = forsythia();
    assert_eq!(look(Image::Blossom(Variety::Fifth), SPRING, only_forsythia), Look::Rig(rig, rig.palette));
    let Look::Rig(_, palette) = look(Image::Petal(0, Tint::Blossom(Variety::Fifth)), SPRING, only_forsythia)
    else {
        panic!("a flying petal has a rig")
    };
    assert_eq!(palette, rig.palette, "the flying petal has the colours of the given rig");
    assert_eq!(
        Form::Silhouette(sakura).polygon(only_forsythia),
        silhouette(rig),
        "and the silhouette is its own"
    );
}
