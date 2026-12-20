#![allow(clippy::float_cmp, reason = "the expected values are computed with the same operations")]

use super::*;

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-4
}

fn mark(from: [f32; 2], to: [f32; 2]) -> Mark {
    Mark {
        stroke: Stroke::Brush,
        from,
        to,
        width: 4.0,
        dark: [0.1, 0.2, 0.3],
        body: [0.4, 0.5, 0.6],
        opacity: 0.9,
        grain: 0.5,
        rim: 0.25,
        seed: 0.6,
    }
}

/// Where a point of the shape goes, in normalised device coordinates.
fn screen(petal: &Petal, [x, y]: [f32; 2]) -> [f32; 2] {
    let flower = [
        petal.origin[0] + x * petal.x_axis[0] + y * petal.y_axis[0],
        petal.origin[1] + x * petal.x_axis[1] + y * petal.y_axis[1],
    ];
    [petal.centre[0] + flower[0] * petal.radius[0], petal.centre[1] + flower[1] * petal.radius[1]]
}

#[test]
fn a_mark_puts_the_start_of_its_stroke_where_it_starts_and_the_end_where_it_ends() {
    let petal = mark([10.0, 20.0], [10.0, 40.0]).petal(&Layout::new(100, 100));
    let start = screen(&petal, [0.0, 0.0]);
    let end = screen(&petal, [0.0, 1.0]);
    assert!(close(start[0], -0.8) && close(start[1], 0.6), "{start:?}");
    assert!(close(end[0], -0.8) && close(end[1], 0.2), "{end:?}");
    // 4 pixels wide across, that is 0.08 in device coordinates.
    let side = screen(&petal, [1.0, 0.0]);
    assert!(close((side[0] - start[0]).abs(), 0.08) && close(side[1], start[1]));
}

#[test]
fn a_mark_carries_its_colours_without_light_or_shine() {
    let petal = mark([10.0, 20.0], [30.0, 20.0]).petal(&Layout::new(100, 100));
    assert_eq!(petal.base, [0.1, 0.2, 0.3, 0.9]);
    assert_eq!(petal.middle, [0.4, 0.5, 0.6, 0.5]);
    assert_eq!(petal.tip, [0.4, 0.5, 0.6, 0.25]);
    assert_eq!(petal.light, [0.0; 3]);
    assert_eq!(petal.brush, [0.6, 0.3]);
    assert!(petal.shine < -5.0, "the shine stays far away");
    // The whole stroke lies below and to the right of the blossom's origin, where the shader does not
    // lighten.
    assert!(petal.origin[0] >= 0.0 && petal.origin[1] <= 0.0);
}

#[test]
fn a_mark_of_no_length_does_not_break() {
    let petal = mark([10.0, 20.0], [10.0, 20.0]).petal(&Layout::new(100, 100));
    assert!(petal.x_axis.iter().chain(&petal.y_axis).all(|value| value.is_finite()));
}

#[test]
fn every_stroke_is_one_wide_and_one_long_in_its_own_place_in_the_buffer() {
    for (position, stroke) in Stroke::ALL.into_iter().enumerate() {
        assert_eq!(stroke.index(), position);
        let polygon = stroke.polygon();
        let (xs, ys): (Vec<f32>, Vec<f32>) = polygon.points.iter().map(|point| (point[0], point[1])).unzip();
        let span = |values: &[f32]| {
            values.iter().copied().fold(f32::MIN, f32::max) - values.iter().copied().fold(f32::MAX, f32::min)
        };
        assert!((span(&xs) - 1.0).abs() < 0.02, "{stroke:?} wide {}", span(&xs));
        assert!((span(&ys) - 1.0).abs() < 0.04, "{stroke:?} long {}", span(&ys));
        assert!(!polygon.tessellate().indices.is_empty());
    }
}

#[test]
fn the_brush_is_fuller_at_the_start_than_at_the_end() {
    let points = Stroke::Brush.polygon().points;
    let width_near = |height: f32| {
        let row = points.iter().filter(|point| (point[1] - height).abs() < 0.08);
        let (low, high) =
            row.fold((f32::MAX, f32::MIN), |(low, high), point| (low.min(point[0]), high.max(point[0])));
        high - low
    };
    assert!(width_near(0.15) > width_near(0.5));
    assert!(width_near(0.5) > width_near(0.95));
}

#[test]
fn a_cord_is_a_chain_of_round_pieces_that_overlap_along_its_curve() {
    let marks: Vec<Mark> = cord(|t| [10.0 * t, 0.0], 5, 2.0, [0.5, 0.25, 0.75]).collect();
    assert_eq!(marks.len(), 5);
    assert!(marks.iter().all(|mark| mark.stroke == Stroke::Cord && mark.opacity == 1.0 && mark.rim == 0.0));
    assert!(close(marks[0].from[0], -1.0) && close(marks[0].to[0], 3.0));
    assert!(close(marks[4].to[0], 11.0));
    for pair in marks.windows(2) {
        assert!(pair[1].from[0] < pair[0].to[0], "the pieces overlap");
    }
    assert_eq!(marks[2].body, [0.5, 0.25, 0.75]);
    assert_eq!(marks[2].width, 2.0);
}

#[test]
fn a_cord_has_at_least_one_piece() {
    assert_eq!(cord(|t| [t, t], 0, 1.0, [0.0; 3]).count(), 1);
}

#[test]
fn a_quadratic_curve_starts_and_ends_at_its_ends_and_bends_towards_its_control() {
    let (start, control, end) = ([0.0, 0.0], [5.0, 10.0], [10.0, 0.0]);
    assert_eq!(quadratic(start, control, end, 0.0), start);
    assert_eq!(quadratic(start, control, end, 1.0), end);
    assert_eq!(quadratic(start, control, end, 0.5), [5.0, 5.0]);
}
