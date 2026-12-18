#![allow(clippy::float_cmp, reason = "the expected values are exact")]

use super::*;

const SQUARE: Outline = Outline {
    start: [-1.0, 0.0],
    segments: &[
        Segment::Line([1.0, 0.0]),
        Segment::Line([1.0, 2.0]),
        Segment::Line([-1.0, 2.0]),
        Segment::Line([-1.0, 0.0]),
    ],
    kernel: [0.0, 1.0],
    gradient: (0.0, 2.0),
    steps: 1,
};

const LENS: Outline = Outline {
    start: [0.0, 0.0],
    segments: &[
        Segment::Cubic([-0.5, 0.25], [-0.5, 0.75], [0.0, 1.0]),
        Segment::Cubic([0.5, 0.75], [0.5, 0.25], [0.0, 0.0]),
    ],
    kernel: [0.0, 0.5],
    gradient: (0.0, 1.0),
    steps: 4,
};

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-5
}

/// Twice the signed area of the triangle: positive if it turns anticlockwise.
fn signed_area(mesh: &Mesh, triangle: &[u16]) -> f32 {
    let [a, b, c] = [0, 1, 2].map(|corner| mesh.vertices[usize::from(triangle[corner])].position);
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

#[test]
fn straight_sides_split_in_two_and_the_outline_does_not_repeat_its_start() {
    let points = flatten(&SQUARE);
    assert_eq!(points.len(), 8);
    assert_eq!(points[0], [-1.0, 0.0]);
    assert_eq!(points[1], [0.0, 0.0]);
    assert_eq!(points[7], [-1.0, 1.0]);
}

#[test]
fn curves_split_into_the_steps_of_their_outline_and_pass_through_their_ends() {
    let points = flatten(&LENS);
    assert_eq!(points.len(), 8);
    assert_eq!(points[4], [0.0, 1.0]);
    // Halfway along the curve the Bézier lies at three quarters of the distance towards the control points.
    assert!(close(points[2][0], -0.375) && close(points[2][1], 0.5));
}

#[test]
fn rings_shrink_the_outline_towards_the_kernel_and_end_in_a_fan() {
    let mesh = polygon(&SQUARE).tessellate();
    assert_eq!(mesh.vertices.len(), RINGS.len() * 8 + 1);
    assert_eq!(mesh.vertices.last().map(|vertex| vertex.position), Some([0.0, 1.0]));
    assert!(close(mesh.vertices[8].position[0], -0.9) && close(mesh.vertices[8].position[1], 0.1));
    assert_eq!(mesh.indices.len(), 3 * 8 * (2 * RINGS.len() - 1));
    let last = u16::try_from(mesh.vertices.len() - 1).unwrap();
    assert!(mesh.indices.iter().all(|index| *index <= last));
    assert_eq!(mesh.indices.iter().filter(|index| **index == last).count(), 8);
}

#[test]
fn every_vertex_knows_its_distance_from_the_edge_and_its_height_in_the_gradient() {
    let mesh = polygon(&SQUARE).tessellate();
    let outer = &mesh.vertices[..8];
    assert!(outer.iter().all(|vertex| vertex.edge == 0.0));
    assert!(close(mesh.vertices[9].edge, 0.1), "the point halfway along the side sits a tenth inside");
    let centre = mesh.vertices.last().unwrap();
    assert!(close(centre.edge, 1.0) && close(centre.along, 0.5));
    assert_eq!(mesh.vertices[0].along, 0.0);
    assert_eq!(mesh.vertices[4].along, 1.0);
}

#[test]
fn heights_outside_the_gradient_hold_its_ends() {
    let short = Outline { gradient: (0.5, 1.5), ..SQUARE };
    let mesh = polygon(&short).tessellate();
    assert_eq!(mesh.vertices[0].along, 0.0);
    assert_eq!(mesh.vertices[4].along, 1.0);
}

#[test]
fn triangles_of_a_star_shaped_outline_never_fold_over() {
    for outline in [SQUARE, LENS] {
        let mesh = polygon(&outline).tessellate();
        let areas: Vec<f32> = mesh.indices.chunks(3).map(|triangle| signed_area(&mesh, triangle)).collect();
        let positive = areas.iter().filter(|area| **area > 0.0).count();
        assert!(positive == 0 || positive == areas.len(), "all the triangles turn the same way");
    }
}

#[test]
fn a_point_on_a_vanishing_segment_measures_from_its_only_point() {
    assert!(close(segment_distance([1.0, 1.0], [1.0, 1.0], [4.0, 5.0]), 5.0));
    assert!(close(segment_distance([0.0, 0.0], [2.0, 0.0], [3.0, 0.0]), 1.0));
}

#[test]
fn a_vertex_fills_exactly_its_slot_in_the_gpu_buffer() {
    let vertex = Vertex { position: [1.0, 2.0], edge: 3.0, along: 4.0 };
    let mut bytes = Vec::new();
    vertex.write(&mut bytes);
    assert_eq!(bytes.len(), Vertex::SIZE);
    let floats: Vec<f32> =
        bytes.chunks(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap())).collect();
    assert_eq!(floats, [1.0, 2.0, 3.0, 4.0]);
}

#[test]
fn the_library_counts_the_vertices_of_the_shapes_before() {
    let library = Library::new([polygon(&SQUARE).tessellate(), polygon(&LENS).tessellate()]);
    let square = polygon(&SQUARE).tessellate();
    let lens = polygon(&LENS).tessellate();
    assert_eq!(library.vertices.len(), square.vertices.len() + lens.vertices.len());
    let split = u32::try_from(square.indices.len()).unwrap();
    assert_eq!(library.ranges, [0..split, split..split + u32::try_from(lens.indices.len()).unwrap()]);
    let offset = u16::try_from(square.vertices.len()).unwrap();
    assert_eq!(library.indices[split as usize], lens.indices[0] + offset);
}

#[test]
fn indices_too_large_for_the_buffer_saturate() {
    assert_eq!(index(70_000), u16::MAX);
    assert_eq!(count(5), 5);
}
