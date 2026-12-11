#![allow(clippy::float_cmp, reason = "i valori attesi sono esatti")]

use core::f32::consts::FRAC_PI_2;

use super::*;

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-5
}

fn close_point(left: [f32; 2], right: [f32; 2]) -> bool {
    close(left[0], right[0]) && close(left[1], right[1])
}

fn petal_count(rig: &Rig) -> usize {
    rig.whorls.iter().filter(|whorl| whorl.fill == Fill::Petal).map(|whorl| usize::from(whorl.count)).sum()
}

fn element_count(rig: &Rig) -> usize {
    rig.whorls.iter().map(|whorl| usize::from(whorl.count)).sum()
}

fn end(segment: Segment) -> [f32; 2] {
    match segment {
        Segment::Line(end) | Segment::Cubic(_, _, end) => end,
    }
}

#[test]
fn every_blossom_has_from_four_to_seventeen_petals_around_its_centre() {
    let counts: Vec<usize> = Blossom::ALL.iter().map(|blossom| petal_count(rig(*blossom))).collect();
    assert_eq!(counts, [5, 15, 17, 4, 17]);
    assert!(Blossom::ALL.iter().all(|blossom| (4..=17).contains(&petal_count(rig(*blossom)))));
    assert!(Blossom::ALL.iter().all(|blossom| element_count(rig(*blossom)) <= MAX_ELEMENTS));
}

#[test]
fn every_blossom_has_its_own_colours() {
    let palettes: Vec<Palette> = Blossom::ALL.iter().map(|blossom| rig(*blossom).palette).collect();
    for (index, palette) in palettes.iter().enumerate() {
        assert!(palettes[index + 1..].iter().all(|other| other != palette));
        let brightness = |rgb: Rgb| rgb.iter().map(|value| u32::from(*value)).sum::<u32>();
        assert!(brightness(palette.base) < brightness(palette.middle), "la base è la più scura");
        assert!(brightness(palette.middle) < brightness(palette.tip), "la punta è la più chiara");
    }
}

#[test]
fn petals_come_before_the_parts_of_the_centre() {
    for blossom in Blossom::ALL {
        let fills: Vec<Fill> = rig(blossom).whorls.iter().map(|whorl| whorl.fill).collect();
        let first_plain = fills.iter().position(|fill| *fill != Fill::Petal).unwrap_or(fills.len());
        assert!(fills[first_plain..].iter().all(|fill| *fill != Fill::Petal), "{blossom:?}");
    }
}

#[test]
fn every_outline_closes_where_it_starts_and_is_seen_whole_from_its_kernel() {
    for (index, shape) in Shape::ALL.iter().enumerate() {
        assert_eq!(shape.index(), index);
        let outline = shape.outline();
        assert_eq!(outline.segments.last().map(|segment| end(*segment)), Some(outline.start));
        let points = outline.flatten();
        let kernel = outline.kernel;
        let turns: Vec<f32> = points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(a, b)| (a[0] - kernel[0]) * (b[1] - kernel[1]) - (a[1] - kernel[1]) * (b[0] - kernel[0]))
            .collect();
        let positive = turns.iter().filter(|turn| **turn > 0.0).count();
        let negative = turns.iter().filter(|turn| **turn < 0.0).count();
        assert!(positive == 0 || negative == 0, "{shape:?}: il contorno gira sempre nello stesso verso");
        assert_eq!(positive + negative, turns.len(), "{shape:?}: nessun tratto punta al nucleo");
    }
}

#[test]
fn affine_transformations_compose_inner_first() {
    assert_eq!(Affine::IDENTITY.apply([2.0, 3.0]), [2.0, 3.0]);
    let moved = Affine::translation(1.0, 2.0).then(Affine::scale(2.0, 3.0));
    assert_eq!(moved.apply([1.0, 1.0]), [3.0, 5.0]);
    let turned = Affine::rotation(FRAC_PI_2);
    assert!(close_point(turned.apply([1.0, 0.0]), [0.0, 1.0]), "antiorario");
    let both = turned.then(Affine::translation(1.0, 0.0));
    assert!(close_point(both.apply([0.0, 0.0]), [0.0, 1.0]));
}

#[test]
fn at_rest_the_first_petal_points_up_and_the_others_follow_clockwise() {
    let petals: Vec<Placed> = rig(Blossom::Sakura).petals(Bloom::default()).collect();
    assert_eq!(petals.len(), element_count(rig(Blossom::Sakura)));
    assert!(petals.iter().all(|petal| petal.opacity == 1.0));
    assert_eq!(petals[0].shape, Shape::Notched);
    assert!(close_point(petals[0].transform.apply([0.0, 1.0]), [0.0, 1.0]));
    let second = petals[1].transform.apply([0.0, 1.0]);
    assert!(second[0] > 0.9 && second[1] > 0.3, "il secondo petalo sta a destra, girato di 72°");
    assert!(close(petals[0].transform.x_axis[0], 0.74), "la larghezza in parti della lunghezza");
    let seeds: Vec<u16> = petals.iter().map(|petal| petal.seed).collect();
    assert_eq!(seeds, (0..24).collect::<Vec<_>>());
}

#[test]
fn whorls_sit_at_their_distance_from_the_centre() {
    let petals: Vec<Placed> = rig(Blossom::Wisteria).petals(Bloom::default()).collect();
    assert!(close_point(petals[0].transform.origin, [0.0, 0.66]));
    assert!(close_point(petals[16].transform.origin, [0.0, 0.0]));
    assert!(close(petals[0].transform.y_axis[1], 0.52));
}

#[test]
fn the_wind_takes_the_rightmost_petals_first_and_fades_the_centre() {
    let petals = |peel| rig(Blossom::Sakura).petals(Bloom { peel }).collect::<Vec<_>>();
    let rest = petals(0.0);
    let early = petals(0.3);
    // Il secondo petalo è il più a destra: parte per primo; il quinto, a sinistra, aspetta.
    assert!(early[1].transform.origin[0] > rest[1].transform.origin[0] + 0.5);
    assert!(early[1].opacity < 1.0);
    assert_eq!(early[4], rest[4]);
    let centre = early.iter().find(|petal| petal.fill != Fill::Petal).unwrap();
    assert!(close(centre.opacity, 1.0 - 0.3 * 1.8));
    let gone = petals(1.0);
    assert!(gone.iter().all(|petal| petal.opacity == 0.0), "a sfoglia piena non resta niente");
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
fn ranks_follow_how_far_right_a_petal_points() {
    static CROSS: Rig = Rig {
        palette: Palette { base: [0; 3], middle: [1; 3], tip: [2; 3] },
        whorls: &[whorl(Shape::Ribbon, 4, 0.0, 1.0, 1.0)],
    };
    let ranks = CROSS.ranks();
    // Su, destra, giù, sinistra: prima destra, poi su e giù nell'ordine, infine sinistra.
    assert_eq!([0, 1, 2, 3].map(|seed| ranks.rank(seed)), [1.0 / 3.0, 0.0, 2.0 / 3.0, 1.0]);
    assert_eq!(direction(Affine::scale(0.0, 0.0)), 0.0);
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
fn the_shorthands_of_the_catalogue_build_whorls_and_palettes() {
    let petals = whorl(Shape::Round, 7, 0.3, 0.72, 0.82);
    assert_eq!((petals.distance, petals.fill), (0.0, Fill::Petal));
    let pollen = plain([1, 2, 3], [4, 5, 6]);
    assert_eq!(pollen, Palette { base: [1, 2, 3], middle: [1, 2, 3], tip: [4, 5, 6] });
    let dots = centre(Shape::Dot, 8, 0.12, 0.055, 1.0, pollen);
    assert_eq!((dots.offset, dots.distance, dots.fill), (0.0, 0.12, Fill::Plain(pollen)));
}
