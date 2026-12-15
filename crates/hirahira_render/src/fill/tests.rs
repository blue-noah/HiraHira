#![allow(clippy::float_cmp, reason = "i valori attesi sono calcolati con le stesse operazioni")]

use super::*;

/// L'area coperta dai triangoli, sommando quelle con segno.
fn covered(filled: &Filled) -> f32 {
    let points: Vec<Point> = filled.contours.iter().flatten().copied().collect();
    filled
        .triangles
        .chunks(3)
        .map(|corners| {
            let [a, b, c] = [0, 1, 2].map(|at| points[corners[at] as usize]);
            cross(a, b, c) / 2.0
        })
        .sum()
}

/// Vero se un triangolo copre il punto.
fn painted(filled: &Filled, point: Point) -> bool {
    let points: Vec<Point> = filled.contours.iter().flatten().copied().collect();
    filled.triangles.chunks(3).any(|corners| {
        let [a, b, c] = [0, 1, 2].map(|at| points[corners[at] as usize]);
        inside_triangle(point, (a, b, c))
    })
}

fn square(x: f32, y: f32, side: f32) -> Vec<Point> {
    vec![[x, y], [x + side, y], [x + side, y + side], [x, y + side]]
}

fn clockwise(mut contour: Vec<Point>) -> Vec<Point> {
    contour.reverse();
    contour
}

#[test]
fn a_square_is_two_triangles_turning_left() {
    let filled = fill(&[square(0.0, 0.0, 1.0)]);
    assert_eq!(filled.triangles.len(), 6);
    assert!((covered(&filled) - 1.0).abs() < 1e-6);
    let points: Vec<Point> = filled.contours.iter().flatten().copied().collect();
    for corners in filled.triangles.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|at| points[corners[at] as usize]);
        assert!(cross(a, b, c) > 0.0, "in senso antiorario");
    }
}

#[test]
fn a_filled_contour_turns_counter_clockwise_and_a_hole_clockwise_whatever_their_order() {
    let filled = fill(&[clockwise(square(0.0, 0.0, 4.0)), square(1.0, 1.0, 2.0)]);
    assert!(area(&filled.contours[0]) > 0.0, "il pieno gira a sinistra");
    assert!(area(&filled.contours[1]) < 0.0, "il buco a destra");
    assert!((covered(&filled) - 12.0).abs() < 1e-4, "il buco non si riempie");
    assert!(!painted(&filled, [2.0, 2.0]) && painted(&filled, [0.5, 2.0]));
}

#[test]
fn an_island_inside_a_hole_is_filled_again() {
    let filled = fill(&[square(0.0, 0.0, 6.0), square(1.0, 1.0, 4.0), square(2.0, 2.0, 2.0)]);
    assert!((covered(&filled) - (36.0 - 16.0 + 4.0)).abs() < 1e-3);
    assert!(painted(&filled, [3.0, 3.0]) && !painted(&filled, [1.5, 3.0]) && painted(&filled, [0.5, 3.0]));
}

#[test]
fn two_holes_side_by_side_are_bridged_one_after_the_other() {
    let filled = fill(&[square(0.0, 0.0, 10.0), square(1.0, 1.0, 3.0), square(6.0, 1.0, 3.0)]);
    assert!((covered(&filled) - (100.0 - 18.0)).abs() < 1e-3);
    assert!(!painted(&filled, [2.5, 2.5]) && !painted(&filled, [7.5, 2.5]));
    assert!(painted(&filled, [5.0, 2.5]) && painted(&filled, [5.0, 8.0]));
}

#[test]
fn a_notched_shape_keeps_its_notch_empty() {
    // Una "C": il taglio a destra non si riempie.
    let c =
        vec![[0.0, 0.0], [3.0, 0.0], [3.0, 1.0], [1.0, 1.0], [1.0, 2.0], [3.0, 2.0], [3.0, 3.0], [0.0, 3.0]];
    let filled = fill(&[c]);
    assert!((covered(&filled) - 7.0).abs() < 1e-4);
    assert!(!painted(&filled, [2.0, 1.5]));
}

#[test]
fn points_in_a_row_leave_no_empty_triangles_and_open_contours_are_left_out() {
    let filled = fill(&[
        vec![[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]],
        vec![[5.0, 5.0], [6.0, 6.0]],
    ]);
    assert_eq!(filled.contours.len(), 1, "due punti non chiudono niente");
    assert_eq!(filled.triangles.len(), 3 * 3, "il punto in mezzo al lato non fa un triangolo vuoto");
    assert!((covered(&filled) - 4.0).abs() < 1e-5);
}

#[test]
fn a_contour_that_crosses_itself_still_comes_to_an_end() {
    // Un nastro annodato: non è un poligono semplice, ma il taglio finisce lo stesso.
    let bow = vec![[0.0, 0.0], [2.0, 2.0], [2.0, 0.0], [0.0, 2.0], [1.0, 3.0], [-1.0, 1.0]];
    let filled = fill(&[bow]);
    assert!(filled.triangles.len() <= 3 * 4);
}

#[test]
fn a_hole_bridges_to_the_nearest_corner_it_can_see() {
    let points = [square(0.0, 0.0, 10.0), clockwise(square(6.0, 4.0, 2.0))].concat();
    let polygon: Vec<u32> = (0..4).collect();
    let hole: Vec<u32> = (4..8).collect();
    let merged = bridge(&points, &polygon, &hole, &[]);
    assert_eq!(merged.len(), 4 + 4 + 2);
    // Dal vertice più a destra del buco al vertice più vicino del quadrato, e ritorno.
    let corner = merged.iter().position(|index| merged.iter().filter(|other| *other == index).count() == 2);
    let corner = merged[corner.unwrap()];
    assert_eq!(points[corner as usize], [10.0, 0.0]);
}

#[test]
fn a_bridge_never_passes_through_another_hole() {
    let points =
        [square(0.0, 0.0, 10.0), clockwise(square(7.0, 4.0, 1.0)), clockwise(square(8.5, 0.5, 1.0))].concat();
    let polygon: Vec<u32> = (0..4).collect();
    let first: Vec<u32> = (4..8).collect();
    let second: Vec<u32> = (8..12).collect();
    let merged = bridge(&points, &polygon, &first, &[second]);
    let corner = merged
        .iter()
        .copied()
        .find(|index| *index < 4 && merged.iter().filter(|other| **other == *index).count() == 2);
    assert_ne!(points[corner.unwrap() as usize], [10.0, 0.0], "verso l'angolo in basso c'è l'altro buco");
}

#[test]
fn crossing_segments_cross_and_touching_ones_do_not() {
    assert!(crosses(([0.0, 0.0], [2.0, 2.0]), ([0.0, 2.0], [2.0, 0.0])));
    assert!(!crosses(([0.0, 0.0], [2.0, 2.0]), ([2.0, 2.0], [3.0, 0.0])), "solo un capo in comune");
    assert!(!crosses(([0.0, 0.0], [1.0, 0.0]), ([0.0, 1.0], [1.0, 1.0])));
}
