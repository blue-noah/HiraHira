#![allow(clippy::float_cmp, reason = "i valori attesi sono calcolati con le stesse operazioni")]

use hirahira_garden::{Dress, Motif, Season};

use super::*;

const SPRING: Season = japan(0);
const SUMMER: Season = japan(1);
const AUTUMN: Season = japan(2);
const WINTER: Season = japan(3);
const SEASONS: [Season; 4] = [SPRING, SUMMER, AUTUMN, WINTER];

/// La stagione `index` del giardino giapponese.
const fn japan(index: usize) -> Season {
    Season::new(0, index).unwrap()
}

/// I colori e il motivo del rotolo nella stagione, dal catalogo.
const fn dress(season: Season) -> Dress {
    season.set().dress
}

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-3
}

fn settled(season: Season) -> Background {
    Background { season, previous: season, mix: 1.0, tint: [1.0; 3] }
}

fn layout() -> Layout {
    Layout::new(1200, 800)
}

/// La forma di un ornamento in pixel, senza il margine.
fn shape(layout: &Layout, ornament: &Ornament) -> Rect {
    let window = layout.window;
    let x = (ornament.centre[0] + 1.0) * window.width / 2.0;
    let y = (1.0 - ornament.centre[1]) * window.height / 2.0;
    let [half_width, half_height] = [ornament.shape[0], ornament.shape[1]];
    Rect { x: x - half_width, y: y - half_height, width: 2.0 * half_width, height: 2.0 * half_height }
}

fn contains(outer: Rect, inner: Rect) -> bool {
    let tolerance = 1e-3;
    inner.x >= outer.x - tolerance
        && inner.y >= outer.y - tolerance
        && inner.x + inner.width <= outer.x + outer.width + tolerance
        && inner.y + inner.height <= outer.y + outer.height + tolerance
}

fn same(left: Rect, right: Rect) -> bool {
    close(left.x, right.x)
        && close(left.y, right.y)
        && close(left.width, right.width)
        && close(left.height, right.height)
}

fn kinds(ornaments: &[Ornament]) -> Vec<Kind> {
    ornaments.iter().map(|ornament| ornament.kind).collect()
}

#[test]
fn an_ornament_fills_exactly_its_slot_in_the_gpu_buffer() {
    let ornament = Ornament {
        centre: [1.0, 2.0],
        half: [3.0, 4.0],
        size: [5.0, 6.0],
        kind: Kind::Mist,
        cell: 8.0,
        shape: [9.0, 10.0, 11.0, 12.0],
        extra: [13.0, 14.0, 15.0, 16.0],
        colour: [17.0, 18.0, 19.0, 20.0],
        accent: [21.0, 22.0, 23.0, 24.0],
        grey: 25.0,
        opacity: 26.0,
    };
    let mut bytes = Vec::new();
    ornament.write(&mut bytes);
    assert_eq!(bytes.len(), Ornament::SIZE);
    let floats: Vec<f32> =
        bytes.chunks(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap())).collect();
    // Il genere arriva allo shader come il suo numero: la foschia è il 6.
    let mut expected: Vec<f32> = (1..=26_u8).map(f32::from).collect();
    expected[6] = 6.0;
    assert_eq!(floats, expected);
}

#[test]
fn an_ornament_covers_its_shape_and_a_margin_for_the_shadow() {
    let layout = layout();
    let rect = Rect { x: 100.0, y: 200.0, width: 300.0, height: 100.0 };
    let ornament = Ornament::new(&layout, Kind::Rod, rect, 10.0);
    assert_eq!(ornament.size, [160.0, 60.0]);
    assert_eq!(ornament.shape, [150.0, 50.0, 0.0, 0.0]);
    assert!(close(ornament.centre[0], 250.0 / 600.0 - 1.0) && close(ornament.centre[1], 1.0 - 250.0 / 400.0));
    assert!(close(ornament.half[0], 160.0 / 600.0) && close(ornament.half[1], 60.0 / 400.0));
    assert_eq!(ornament.cell, layout.cell);
    assert_eq!(ornament.grey, 0.0, "a colori finché non c'è la pausa");
    assert_eq!(ornament.opacity, 1.0, "e si vede tutto");
    assert!(same(shape(&layout, &ornament), rect));
}

#[test]
fn every_season_dresses_the_scroll_in_its_own_silk_motif_and_cord() {
    let dresses = SEASONS.map(dress);
    let motifs = dresses.map(|dress| dress.motif);
    assert_eq!(motifs, [Motif::Asanoha, Motif::Seigaiha, Motif::Shippo, Motif::Kikko]);
    for (index, dress) in dresses.iter().enumerate() {
        for other in &dresses[index + 1..] {
            assert_ne!(dress.silk, other.silk);
            assert_ne!(dress.cord, other.cord);
        }
        // La seta è più scura della luce del cielo, il velo è quasi nero.
        let sum = |rgb: Rgb| rgb.iter().map(|&value| u16::from(value)).sum::<u16>();
        assert!(sum(dress.silk) < sum(dress.glow));
        assert!(sum(dress.veil) < 120);
    }
}

#[test]
fn a_changing_season_blends_the_silk_and_its_motif_from_the_old_to_the_new() {
    let changing = Background { season: SUMMER, previous: SPRING, mix: 0.25, tint: [0.5; 3] };
    let colours = Colours::of(&changing);
    let (spring, summer) = (dress(SPRING), dress(SUMMER));
    let expected = |from: u8, to: u8| (f32::from(from) * 0.75 + f32::from(to) * 0.25) / 255.0;
    assert!(close(colours.silk[0], expected(spring.silk[0], summer.silk[0])));
    assert!(close(colours.glow[1], expected(spring.glow[1], summer.glow[1])));
    assert!(close(colours.cord[2], expected(spring.cord[2], summer.cord[2])));
    assert!(close(colours.veil[0], expected(spring.veil[0], summer.veil[0])));
    assert_eq!(colours.motifs, [0.0, 1.0, 0.25]);
    assert_eq!(colours.tint, [0.5; 3]);
}

#[test]
fn the_scroll_and_the_tablet_are_drawn_from_the_back_to_the_front() {
    let ornaments = behind(&layout(), &settled(SPRING));
    assert_eq!(
        kinds(&ornaments),
        [
            Kind::Silk,
            Kind::Veil,
            Kind::Rod,
            Kind::Rod,
            Kind::Knob,
            Kind::Knob,
            Kind::Ema,
            Kind::Niche,
            Kind::Niche
        ]
    );
}

#[test]
fn the_silk_frames_the_board_with_a_sky_above_and_a_hem_below() {
    let layout = layout();
    let ornaments = behind(&layout, &settled(AUTUMN));
    let silk = ornaments[0];
    let (board, cell) = (layout.board, layout.cell);
    let outer = shape(&layout, &silk);
    assert!(close(board.x - outer.x, MOUNT_SIDE * cell));
    assert!(close(board.y - outer.y, MOUNT_TOP * cell));
    assert!(close(outer.y + outer.height - board.y - board.height, MOUNT_BOTTOM * cell));
    // Il buco della seta è il campo: stessa misura, spostato in basso perché il cielo è più alto.
    assert_eq!(silk.shape[2..], [board.width / 2.0, board.height / 2.0]);
    assert!(close(silk.extra[0], (MOUNT_TOP - MOUNT_BOTTOM) / 2.0 * cell));
    assert_eq!(silk.extra[1..], [2.0, 2.0, 1.0]);
    assert!(silk.size[0] > silk.shape[0], "c'è posto per l'ombra");
    assert_eq!(silk.colour[3], SILK_OPACITY);
    assert_eq!(silk.colour[..3], dress(AUTUMN).silk.map(|value| f32::from(value) / 255.0));
}

#[test]
fn the_veil_covers_the_board_and_knows_its_columns() {
    let layout = layout();
    let veil = behind(&layout, &settled(WINTER))[1];
    assert!(same(shape(&layout, &veil), layout.board));
    assert_eq!(veil.extra[0], 6.0);
    assert_eq!(veil.colour[3], VEIL_OPACITY);
    assert_eq!(veil.accent[..3], dress(WINTER).glow.map(|value| f32::from(value) / 255.0));
}

#[test]
fn the_rod_hangs_above_the_silk_and_the_roller_with_its_knobs_weighs_below() {
    let layout = layout();
    let ornaments = behind(&layout, &settled(SPRING));
    let [silk, rod, roller, left, right] = [0, 2, 3, 4, 5].map(|index| shape(&layout, &ornaments[index]));
    assert!(close(rod.y + rod.height, silk.y), "il bastone tiene la seta in alto");
    assert!(rod.x < silk.x && rod.x + rod.width > silk.x + silk.width);
    let board_bottom = layout.board.y + layout.board.height;
    assert!(roller.y > board_bottom && roller.y < silk.y + silk.height, "il rullo tiene il fondo della seta");
    assert!(close(left.x + left.width, roller.x) && close(right.x, roller.x + roller.width));
    assert!(close(left.y + left.height / 2.0, roller.y + roller.height / 2.0));
    // Tutto il rotolo sta nella finestra, anche quando la finestra è stretta.
    for layout in [Layout::new(1200, 800), Layout::new(600, 1200), Layout::new(600, 400)] {
        let ornaments = behind(&layout, &settled(SPRING));
        let knobs = [4, 5].map(|index| shape(&layout, &ornaments[index]));
        assert!(knobs[0].x >= 0.0 && knobs[1].x + knobs[1].width <= layout.window.width, "{layout:?}");
        assert!(shape(&layout, &ornaments[2]).y >= 0.0);
    }
}

#[test]
fn the_tablet_hangs_where_the_panel_is_with_two_niches_inside() {
    let layout = layout();
    let ornaments = behind(&layout, &settled(SUMMER));
    let ema = ornaments[6];
    let tablet = shape(&layout, &ema);
    let panel = layout.panel;
    assert!(close(tablet.y, panel.y) && close(tablet.height, panel.height));
    assert!(close(panel.x - tablet.x, EMA_SIDE * layout.cell));
    assert_eq!(ema.shape[2..], [EMA_ROOF * layout.cell, EMA_RADIUS * layout.cell]);
    assert_eq!(ema.extra[..2], [EMA_HOLE * layout.cell, EMA_BAND * layout.cell]);
    let niches = [7, 8].map(|index| shape(&layout, &ornaments[index]));
    for niche in niches {
        assert!(contains(tablet, niche));
        assert!(niche.y > tablet.y + EMA_ROOF * layout.cell, "sotto il tettuccio");
    }
    assert!(niches[0].height > niches[1].height, "la sede della prossima coppia è più grande");
    assert!(close(niches[0].y + niches[0].height, niches[1].y + niches[1].height), "allineate in basso");
    assert!(niches[0].x + niches[0].width < niches[1].x);
}

#[test]
fn the_wood_takes_the_light_of_the_season() {
    let warm = Background { tint: [1.0, 0.9, 0.78], ..settled(AUTUMN) };
    let ornaments = behind(&layout(), &warm);
    assert_eq!(ornaments[6].colour, [WOOD[0], WOOD[1] * 0.9, WOOD[2] * 0.78, WOOD_OPACITY]);
    assert_eq!(ornaments[7].colour, [NICHE[0], NICHE[1] * 0.9, NICHE[2] * 0.78, NICHE_OPACITY]);
}

#[test]
fn each_pair_sits_in_its_niche_and_the_next_one_is_larger() {
    let layout = layout();
    let ornaments = behind(&layout, &settled(SPRING));
    let slots = slots(&layout);
    assert!(slots[0].scale > slots[1].scale);
    for (slot, niche) in slots.iter().zip([7, 8].map(|index| shape(&layout, &ornaments[index]))) {
        assert!(slot.satellite < slot.pivot, "il satellite sta sopra il perno");
        assert!(close(slot.pivot - slot.satellite, slot.scale * layout.cell), "una cella della sua scala");
        let radius = 0.5 * slot.scale * layout.cell;
        let flowers = Rect {
            x: slot.x - radius,
            y: slot.satellite - radius,
            width: 2.0 * radius,
            height: slot.pivot - slot.satellite + 2.0 * radius,
        };
        assert!(contains(niche, flowers), "{flowers:?} fuori da {niche:?}");
        assert!(close(slot.x, niche.x + niche.width / 2.0));
    }
}

#[test]
fn the_mist_lies_on_the_top_of_the_board_in_the_light_of_the_season() {
    let layout = layout();
    let mist = mist(&layout, &settled(WINTER));
    assert_eq!(mist.kind, Kind::Mist);
    let area = shape(&layout, &mist);
    let board = layout.board;
    assert!(close(area.x, board.x) && close(area.y, board.y) && close(area.width, board.width));
    assert!(close(area.height, MIST_DEPTH * layout.cell));
    assert!(area.height < 0.5 * layout.cell, "non arriva al centro dei fiori della riga in alto");
    assert_eq!(mist.colour[..3], dress(WINTER).glow.map(|value| f32::from(value) / 255.0));
    assert_eq!(mist.colour[3], MIST_OPACITY);
}

#[test]
fn the_cords_come_first_then_the_brush_strokes() {
    let marks = marks(&layout(), &settled(SPRING), 120);
    let first_brush = marks.iter().position(|mark| mark.stroke == Stroke::Brush).unwrap();
    assert!(first_brush > 0);
    assert!(marks[first_brush..].iter().all(|mark| mark.stroke == Stroke::Brush));
}

#[test]
fn both_cords_hang_from_a_nail_above_the_window_in_the_colour_of_the_season() {
    let layout = layout();
    let marks = marks(&layout, &settled(AUTUMN), 0);
    let cord = dress(AUTUMN).cord.map(|value| f32::from(value) / 255.0);
    let cords: Vec<&Mark> = marks.iter().filter(|mark| mark.stroke == Stroke::Cord).collect();
    assert!(cords.iter().all(|mark| mark.body == cord));
    let nails = |left: f32, right: f32| {
        let above = cords.iter().filter(|mark| mark.to[1] < 0.0 && (left..right).contains(&mark.to[0]));
        above.count()
    };
    let panel = layout.panel;
    assert!(nails(layout.board.x, layout.board.x + layout.board.width) > 0, "il rotolo è appeso");
    assert!(nails(panel.x, panel.x + panel.width) > 0, "la tavoletta è appesa");
}

#[test]
fn on_an_upright_phone_the_scroll_hangs_from_the_bottom_of_the_tablet() {
    let layout = Layout::new(390, 844);
    assert!(layout.is_stacked());
    let marks = marks(&layout, &settled(SPRING), 0);
    let tablet = ema(&layout);
    let hook = [tablet.x + tablet.width / 2.0, tablet.y + tablet.height - HOOK_DEPTH * layout.cell];
    let cords = marks.iter().filter(|mark| mark.stroke == Stroke::Cord);
    // Un pezzo di cordino sporge di mezzo passo oltre i suoi punti: il punto d'arrivo è a tre quarti.
    let end = |mark: &Mark, axis: usize| (3.0 * mark.to[axis] + mark.from[axis]) / 4.0;
    let hanging = cords.filter(|mark| close(end(mark, 0), hook[0]) && close(end(mark, 1), hook[1]));
    assert_eq!(hanging.count(), 2, "i due capi del cordino del rotolo arrivano al fondo della tavoletta");
    // Il cordino della tavoletta va ancora sopra la finestra.
    let above = marks.iter().filter(|mark| mark.stroke == Stroke::Cord && mark.to[1] < 0.0);
    assert!(above.count() > 0);
}

#[test]
fn the_score_is_written_in_ink_inside_the_tablet_under_the_divider() {
    let layout = layout();
    let count = |score| marks(&layout, &settled(SPRING), score).len();
    assert_eq!(count(88) - count(8), 7);
    let marks = marks(&layout, &settled(SPRING), 2026);
    // Due, zero, due, sei: 5 + 6 + 5 + 6 tratti, gli ultimi.
    let digits = &marks[marks.len() - 22..];
    let tablet = ema(&layout);
    let divider = layout.panel.y + DIVIDER * layout.cell;
    for mark in digits {
        assert_eq!(mark.stroke, Stroke::Brush);
        assert_eq!(mark.body, INK);
        assert_eq!(mark.opacity, INK_OPACITY);
        for [x, y] in [mark.from, mark.to] {
            assert!(
                x > tablet.x && x < tablet.x + tablet.width && y > divider && y < tablet.y + tablet.height
            );
        }
    }
    let seeds: Vec<f32> = digits.iter().map(|mark| mark.seed).collect();
    assert!(seeds.windows(2).all(|pair| pair[0] != pair[1]), "ogni tratto ha le sue pennellate");
}

#[test]
fn the_divider_carries_a_small_flower_in_the_colour_of_the_season() {
    let layout = layout();
    let marks = marks(&layout, &settled(SUMMER), 0);
    let cord = dress(SUMMER).cord.map(|value| f32::from(value) / 255.0);
    let petals: Vec<&Mark> =
        marks.iter().filter(|mark| mark.stroke == Stroke::Brush && mark.body == cord).collect();
    assert_eq!(petals.len(), 5);
    let centre = [layout.panel.x + layout.panel.width / 2.0, layout.panel.y + DIVIDER * layout.cell];
    for petal in petals {
        let reach = |[x, y]: [f32; 2]| (x - centre[0]).hypot(y - centre[1]);
        assert!(reach(petal.from) > reach(petal.to), "il pennello parte dalla punta del petalo");
    }
    assert!(marks.iter().any(|mark| mark.body == GOLD), "con il bottone d'oro");
}

/// Tutti i segni a mano, come li disegna il frame: prima il cordino del rotolo, poi quelli della
/// tavoletta.
fn marks(layout: &Layout, background: &Background, score: u32) -> Vec<Mark> {
    let mut marks = scroll_marks(layout, background);
    marks.extend(tablet_marks(layout, background, score));
    marks
}
