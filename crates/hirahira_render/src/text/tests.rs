#![allow(clippy::float_cmp, reason = "i valori attesi sono calcolati con le stesse operazioni")]

use super::*;
use crate::font::CAP_HEIGHT;

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-4
}

fn advance(code: char) -> f32 {
    f32::from(GLYPHS[glyph(code).unwrap()].advance) / UNITS_PER_EM
}

#[test]
fn the_font_knows_printable_ascii_and_the_two_angle_quotes_in_order() {
    let codes: Vec<char> = GLYPHS.iter().map(|glyph| glyph.code).collect();
    let mut expected: Vec<char> = (' '..='~').collect();
    expected.extend(['\u{2039}', '\u{203a}']);
    assert_eq!(codes, expected);
    assert_eq!(glyph('A'), Some(33));
    assert_eq!(glyph('é'), None);
    assert!(KERNING.windows(2).all(|pair| (pair[0].0, pair[0].1) < (pair[1].0, pair[1].1)), "in ordine");
    assert!(close(CAP_HEIGHT / UNITS_PER_EM, 0.65));
}

/// L'area con segno dei contorni orientati: i pieni contano, i buchi tolgono.
fn filled_area(contours: &[Vec<Point>]) -> f32 {
    contours.iter().map(|contour| fill::area(contour)).sum()
}

#[test]
fn every_letter_is_filled_exactly_with_triangles_turning_left_and_a_fringe_around_each_contour() {
    let letters = Letters::new();
    assert_eq!(letters.ranges.len(), GLYPHS.len());
    for (glyph, range) in GLYPHS.iter().zip(&letters.ranges) {
        let contours: Vec<Vec<Point>> = glyph.contours.iter().map(|contour| outline(contour)).collect();
        let filled = fill::fill(&contours);
        let points: usize = filled.contours.iter().map(Vec::len).sum();
        let (vertices, indices) = mesh(glyph);
        assert_eq!(vertices.len(), 2 * points, "{:?}: un vertice dentro e uno fuori", glyph.code);
        assert_eq!(indices.len(), filled.triangles.len() + 6 * points, "{:?}", glyph.code);
        assert_eq!(range.len(), indices.len());
        let area: f32 = indices[..filled.triangles.len()]
            .chunks(3)
            .map(|corners| {
                let [a, b, c] = [0, 1, 2].map(|at| vertices[corners[at] as usize].position);
                let turn = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                assert!(turn >= -1e-7, "{:?}: un triangolo rovesciato", glyph.code);
                turn / 2.0
            })
            .sum();
        let expected = filled_area(&filled.contours);
        assert!(expected >= 0.0);
        assert!(
            (area - expected).abs() <= 1e-3 * expected.max(1e-3),
            "{:?}: {area} invece di {expected}",
            glyph.code
        );
        assert!(vertices[..points].iter().all(|vertex| vertex.coverage == 1.0));
        assert!(vertices[points..].iter().all(|vertex| vertex.coverage == 0.0));
    }
    assert!(letters.ranges[0].is_empty(), "lo spazio non ha forma");
    assert!(letters.indices.iter().all(|index| (*index as usize) < letters.vertices.len()));
    let o = &letters.ranges[glyph('o').unwrap()];
    assert!(o.start >= letters.ranges[glyph('n').unwrap()].end, "ogni lettera dopo quelle prima");
}

#[test]
fn the_fringe_points_away_from_the_ink() {
    // La "o": un pieno e un buco. Fuori dal pieno è fuori dall'anello, fuori dal buco è dentro.
    let o = &GLYPHS[glyph('o').unwrap()];
    let (vertices, _) = mesh(o);
    let filled = fill::fill(&o.contours.iter().map(|contour| outline(contour)).collect::<Vec<_>>());
    let centre = |contour: &[Point]| {
        let count = f32::from(u16::try_from(contour.len()).unwrap());
        [
            contour.iter().map(|point| point[0]).sum::<f32>() / count,
            contour.iter().map(|point| point[1]).sum::<f32>() / count,
        ]
    };
    let (outer, hole) = (&filled.contours[0], &filled.contours[1]);
    let middle = centre(outer);
    let away = |vertex: &GlyphVertex| {
        let from = [vertex.position[0] - middle[0], vertex.position[1] - middle[1]];
        from[0] * vertex.outward[0] + from[1] * vertex.outward[1]
    };
    assert!(vertices[..outer.len()].iter().all(|vertex| away(vertex) > 0.0), "fuori dal pieno");
    let hole_vertices = &vertices[outer.len()..outer.len() + hole.len()];
    assert!(hole_vertices.iter().all(|vertex| away(vertex) < 0.0), "dentro il buco");
}

#[test]
fn a_corner_moves_along_its_bisector_far_enough_to_shift_both_sides_by_one() {
    let straight = miter([0.0, 0.0], [1.0, 0.0], [2.0, 0.0]);
    assert!(close(straight[0], 0.0) && close(straight[1], -1.0), "a destra di chi va verso destra");
    let corner = miter([0.0, 0.0], [1.0, 0.0], [1.0, 1.0]);
    assert!(close(corner[0], 1.0) && close(corner[1], -1.0), "in un angolo retto è lunga √2");
    let sharp = miter([0.0, 0.0], [1.0, 0.0], [0.0, 0.05]);
    assert!(close(sharp[0].hypot(sharp[1]), MITER_LIMIT), "in un angolo acuto non diventa una spina");
    let back = miter([0.0, 0.0], [1.0, 0.0], [0.0, 0.0]);
    assert!(close(back[0], 0.0) && close(back[1], -1.0), "tornando indietro resta la normale del primo lato");
}

fn on(x: i16, y: i16) -> Node {
    Node::On(x, y)
}

fn off(x: i16, y: i16) -> Node {
    Node::Off(x, y)
}

#[test]
fn straight_contours_keep_their_points_in_em_without_repeating_any() {
    let square = [on(0, 0), on(1000, 0), on(1000, 0), on(1000, 1000), on(0, 1000), on(0, 0)];
    assert_eq!(outline(&square), [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    assert!(outline(&[]).is_empty());
    let rotated = [off(500, 1500), on(0, 0), on(1000, 0)];
    let points = outline(&rotated);
    assert_eq!(points[0], [0.0, 0.0], "si parte dal primo punto sulla curva");
}

#[test]
fn a_curve_breaks_into_more_pieces_the_more_it_bends() {
    let gentle = outline(&[on(0, 0), off(500, 20), on(1000, 0)]);
    let sharp = outline(&[on(0, 0), off(500, 1000), on(1000, 0)]);
    assert!(sharp.len() > gentle.len());
    // Il punto a metà della curva sta a metà tra la corda e il controllo.
    let middle = sharp.iter().copied().find(|point| close(point[0], 0.5)).unwrap();
    assert!(close(middle[1], 0.5));
    assert!(f32::from(u16::try_from(sharp.len()).unwrap()) <= MOST_STEPS + 1.0);
}

#[test]
fn between_two_controls_the_curve_passes_halfway() {
    let points = outline(&[on(0, 0), off(0, 1000), off(1000, 1000), on(1000, 0)]);
    assert!(points.iter().any(|point| close(point[0], 0.5) && close(point[1], 1.0)), "{points:?}");
    // Un contorno di soli controlli comincia a metà tra i primi due: un cerchio senza punti sulla curva.
    let ring = outline(&[off(0, 1000), off(1000, 1000), off(1000, 0), off(0, 0)]);
    assert_eq!(ring[0], [0.5, 1.0]);
    assert!(ring.iter().all(|point| (0.0..=1.0).contains(&point[0]) && (0.0..=1.0).contains(&point[1])));
    assert!(ring.len() > 8);
}

#[test]
fn a_line_follows_the_advances_the_kerning_and_the_tracking() {
    let av = Line::new("AV", 0.0);
    assert!(close(av.width, advance('A') - 0.14 + advance('V')), "la crenatura di AV");
    assert_eq!(
        av.letters.iter().map(|(glyph, _)| *glyph).collect::<Vec<_>>(),
        [glyph('A').unwrap(), glyph('V').unwrap()]
    );
    assert!(close(av.letters[1].1, advance('A') - 0.14));
    let spaced = Line::new("AV", 0.1);
    assert!(close(spaced.width, av.width + 0.1), "lo spazio in più va tra le lettere, non dopo l'ultima");
    let words = Line::new("a b", 0.0);
    assert_eq!(words.letters.len(), 2, "lo spazio non ha forma");
    assert!(close(words.letters[1].1, advance('a') + advance(' ') + kerning('a', ' ') + kerning(' ', 'b')));
    assert_eq!(Line::new("aéb", 0.0), Line::new("ab", 0.0), "ciò che il font non conosce si salta");
    assert_eq!(Line::new("", 0.0).width, 0.0);
}

#[test]
fn writing_places_the_letters_on_the_baseline_from_the_start_or_around_the_centre() {
    let ink = Ink { size: 20.0, tracking: 0.0, colour: [0.1, 0.2, 0.3], opacity: 0.5 };
    let start = write("Pace", [100.0, 50.0], Align::Start, ink);
    assert_eq!(start.len(), 4);
    assert_eq!(start[0].origin, [100.0, 50.0]);
    assert!(
        start
            .iter()
            .all(|letter| letter.size == 20.0 && letter.colour == ink.colour && letter.opacity == 0.5)
    );
    assert!(start.iter().all(|letter| letter.origin[1] == 50.0));
    let width = Line::new("Pace", 0.0).width * 20.0;
    let centred = write("Pace", [100.0, 50.0], Align::Centre, ink);
    assert!(close(centred[0].origin[0], 100.0 - width / 2.0));
    assert_eq!(centred[2].glyph, glyph('c').unwrap());
}

#[test]
fn a_vertex_writes_its_five_floats_in_the_order_of_the_shader() {
    let vertex = GlyphVertex { position: [1.0, 2.0], outward: [3.0, 4.0], coverage: 5.0 };
    let mut bytes = Vec::new();
    vertex.write(&mut bytes);
    assert_eq!(bytes.len(), GlyphVertex::SIZE);
    let floats: Vec<f32> =
        bytes.chunks(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap())).collect();
    assert_eq!(floats, [1.0, 2.0, 3.0, 4.0, 5.0]);
}
