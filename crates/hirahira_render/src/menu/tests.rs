#![allow(clippy::float_cmp, reason = "i valori attesi sono calcolati con le stesse operazioni")]

use core::time::Duration;

use hirahira_core::Season;
use hirahira_game::{Menu, Press, Row, Settings};

use super::*;
use crate::ink::Stroke;

fn close(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-3
}

fn settled(season: Season) -> Background {
    Background { season, previous: season, mix: 1.0, tint: [1.0; 3] }
}

fn layout() -> Layout {
    Layout::new(1200, 800)
}

/// Il menu dell'avvio, srotolato, dopo questi tasti e il tempo di arrivare dove vanno.
fn view(presses: &[Press]) -> MenuView {
    let mut menu = Menu::new(Settings::default());
    menu.advance(Duration::from_secs(1));
    for press in presses {
        menu.press(*press);
    }
    for _ in 0..60 {
        menu.advance(Duration::from_millis(50));
    }
    menu.view().expect("il menu si vede")
}

/// La forma di un ornamento in pixel, senza il margine.
fn shape(layout: &Layout, ornament: &Ornament) -> Rect {
    let window = layout.window;
    let x = (ornament.centre[0] + 1.0) * window.width / 2.0;
    let y = (1.0 - ornament.centre[1]) * window.height / 2.0;
    let [half_width, half_height] = [ornament.shape[0], ornament.shape[1]];
    Rect { x: x - half_width, y: y - half_height, width: 2.0 * half_width, height: 2.0 * half_height }
}

fn kinds(ornaments: &[Ornament]) -> Vec<Kind> {
    ornaments.iter().map(|ornament| ornament.kind).collect()
}

fn cord(season: Season) -> [f32; 3] {
    Colours::of(&settled(season)).cord
}

#[test]
fn the_menu_is_a_scroll_with_paper_two_columns_and_its_rod_roller_and_knobs_in_front() {
    let drawing = draw(&layout(), &settled(Season::Spring), &view(&[]));
    assert_eq!(kinds(&drawing.behind), [Kind::Silk, Kind::Paper, Kind::Niche, Kind::Niche]);
    assert_eq!(kinds(&drawing.front), [Kind::Rod, Kind::Rod, Kind::Knob, Kind::Knob]);
    assert!(drawing.cords.iter().all(|mark| mark.stroke == Stroke::Cord));
    assert!(drawing.cords.iter().any(|mark| mark.to[1] < 0.0), "appeso a un chiodo sopra la finestra");
}

#[test]
fn the_paper_hangs_in_the_middle_of_the_window_inside_the_silk() {
    let layout = layout();
    let drawing = draw(&layout, &settled(Season::Summer), &view(&[]));
    let (silk, paper) = (drawing.behind[0], shape(&layout, &drawing.behind[1]));
    assert!(close(paper.x + paper.width / 2.0, 600.0) && close(paper.y + paper.height / 2.0, 400.0));
    assert!(close(paper.width, 2.0 * MenuView::PAPER.half_width * layout.cell));
    assert!(close(paper.height, 2.0 * MenuView::PAPER.half_height * layout.cell));
    assert_eq!(silk.shape[2..], [paper.width / 2.0, paper.height / 2.0], "il buco della seta è la carta");
    let outer = shape(&layout, &silk);
    assert!(outer.x < paper.x && outer.y < paper.y && outer.width > paper.width);
    assert!(outer.y > 0.0 && outer.y + outer.height < layout.window.height, "sta nella finestra");
}

#[test]
fn the_paper_takes_the_light_of_the_season_and_a_wash_marks_the_chosen_row() {
    let layout = layout();
    let warm = Background { tint: [1.0, 0.9, 0.8], ..settled(Season::Autumn) };
    let chosen = view(&[Press::Up, Press::Up]);
    let paper = draw(&layout, &warm, &chosen).behind[1];
    assert_eq!(paper.colour, [PAPER[0], PAPER[1] * 0.9, PAPER[2] * 0.8, PAPER_OPACITY]);
    let [red, green, blue] = cord(Season::Autumn);
    assert_eq!(paper.accent, [red, green, blue, WASH_OPACITY]);
    assert!(close(paper.extra[0], -Row::Pace.y() * layout.cell), "verso il basso dal centro della carta");
    assert!(close(paper.extra[1], WASH_HALF * layout.cell));
    assert!(paper.extra[1] < 0.5 * 1.3 * layout.cell, "più bassa di una riga");
}

#[test]
fn the_columns_of_pace_and_play_are_hollows_in_the_paper() {
    let layout = layout();
    let drawing = draw(&layout, &settled(Season::Winter), &view(&[]));
    let paper = shape(&layout, &drawing.behind[1]);
    for (niche, area) in drawing.behind[2..].iter().zip([MenuView::PACE_COLUMN, MenuView::PLAY_COLUMN]) {
        let rect = shape(&layout, niche);
        assert!(close(rect.width, 2.0 * area.half_width * layout.cell));
        assert!(close(rect.y + rect.height / 2.0, 400.0 - area.y * layout.cell));
        assert!(rect.x > paper.x && rect.x + rect.width < paper.x + paper.width);
        assert_eq!(niche.shape[2], COLUMN_RADIUS * layout.cell);
        assert_eq!(niche.colour[3], SHADE_OPACITY);
    }
}

#[test]
fn the_scroll_unrolls_from_under_its_rod_and_everything_is_cut_where_the_roller_is() {
    let layout = layout();
    let open = view(&[]);
    let half = MenuView { unrolled: 0.5, ..open.clone() };
    let closed = MenuView { unrolled: 0.0, ..open.clone() };
    let [full, middle, none] =
        [&open, &half, &closed].map(|view| draw(&layout, &settled(Season::Spring), view));
    let roller = |drawing: &Drawing| shape(&layout, &drawing.front[1]);
    let rod = shape(&layout, &full.front[0]);
    assert_eq!(rod, shape(&layout, &none.front[0]), "il bastone resta dov'è");
    assert!(close(roller(&none).y, rod.y + rod.height), "arrotolato, il rullo sta sotto il bastone");
    assert!(roller(&none).y < roller(&middle).y && roller(&middle).y < roller(&full).y);
    let paper = shape(&layout, &full.behind[1]);
    assert!(close(roller(&full).y, paper.y + paper.height + ROLLER_TOP * layout.cell));
    for drawing in [&full, &middle, &none] {
        assert!(close(drawing.reveal.height, roller(drawing).y + roller(drawing).height / 2.0));
        assert_eq!(drawing.reveal.width, layout.window.width);
    }
    let knobs = [2, 3].map(|index| shape(&layout, &middle.front[index]));
    assert!(
        knobs
            .iter()
            .all(|knob| close(knob.y + knob.height / 2.0, roller(&middle).y + roller(&middle).height / 2.0))
    );
}

#[test]
fn flowers_and_the_petal_are_cut_by_the_roller_and_the_pair_by_its_column_too() {
    let layout = layout();
    let open = view(&[]);
    let drawing = draw(&layout, &settled(Season::Spring), &open);
    assert_eq!(drawing.sprites.len(), 9);
    let at = |x: f32, y: f32| [600.0 + x * layout.cell, 400.0 - y * layout.cell];
    for ((position, sprite, clip), expected) in
        drawing.sprites.iter().zip(open.flowers.iter().chain([&open.petal]))
    {
        assert_eq!(sprite, expected);
        assert_eq!(*position, at(expected.x, expected.y));
        assert_eq!(*clip, drawing.reveal);
    }
    let column = shape(&layout, &drawing.behind[3]);
    for ((position, sprite, clip), expected) in drawing.sprites[7..].iter().zip(open.pair) {
        assert_eq!(*sprite, expected);
        assert_eq!(*position, at(expected.x, expected.y));
        assert!(close(clip.y, column.y) && close(clip.height, column.height) && close(clip.x, column.x));
    }
    let rolled = draw(&layout, &settled(Season::Spring), &MenuView { unrolled: 0.2, ..open });
    assert_eq!(rolled.sprites[8].2.height, 0.0, "finché il rullo non arriva alla colonna non si vede");
}

#[test]
fn as_many_leaves_as_the_pace_are_green_the_others_barely_there() {
    let layout = layout();
    let drawing = draw(&layout, &settled(Season::Spring), &view(&[]));
    let leaves = &drawing.painted[1..6];
    assert!(drawing.painted[0].body == BARK, "prima il rametto");
    let lit: Vec<bool> = leaves.iter().map(|leaf| leaf.body == LEAF_GREEN).collect();
    assert_eq!(lit, [true, true, true, false, false], "la velocità di sempre ha tre foglie");
    assert!(leaves[0].opacity > leaves[4].opacity);
    assert_eq!(leaves[4].body, SHADE);
    for leaf in leaves {
        assert_eq!(leaf.grain, LEAF_GRAIN);
        let length = (leaf.to[0] - leaf.from[0]).hypot(leaf.to[1] - leaf.from[1]);
        assert!(close(length, LEAF_LENGTH * layout.cell));
    }
}

/// I tratti dell'uccellino: dopo il rametto, le foglie, il ramo con i rametti e le gemme.
fn bird(drawing: &Drawing) -> &[Mark] {
    let flower = 6;
    &drawing.painted[6 + 5..drawing.painted.len() - flower]
}

#[test]
fn the_branch_has_two_twigs_with_buds_in_the_colour_of_the_season() {
    let drawing = draw(&layout(), &settled(Season::Winter), &view(&[]));
    let branch = &drawing.painted[6..11];
    assert!(branch[..3].iter().all(|mark| mark.body == BARK));
    assert!(branch[3..].iter().all(|mark| mark.body == cord(Season::Winter)));
    assert!(branch[0].width > branch[1].width, "il ramo è più grosso dei rametti");
}

#[test]
fn an_awake_bird_opens_its_eye_and_sings_while_a_sleeping_one_closes_it_under_the_moon() {
    let layout = layout();
    let awake = view(&[]);
    let asleep = view(&[Press::Up, Press::Left]);
    let [open, closed] = [&awake, &asleep].map(|view| draw(&layout, &settled(Season::Autumn), view));
    let [open, closed] = [bird(&open), bird(&closed)];
    assert_eq!(open.len(), closed.len(), "gli stessi tratti, accesi o spenti");
    let opacity = |marks: &[Mark], colour: [f32; 3]| -> f32 {
        marks.iter().filter(|mark| mark.body == colour).map(|mark| mark.opacity).sum()
    };
    assert!(opacity(open, MOON) < 1e-3 && opacity(closed, MOON) > 1.0, "la luna sorge su chi dorme");
    let ring = |marks: &[Mark]| marks.iter().filter(|mark| mark.body == EYE_RING).count();
    assert_eq!(ring(open), ARC_PIECES as usize, "l'anello bianco del mejiro");
    assert_eq!(ring(closed), ARC_PIECES as usize);
    let ink = |marks: &[Mark], stroke: Stroke| -> f32 {
        let inked = marks.iter().filter(|mark| mark.body == INK && mark.stroke == stroke);
        inked.map(|mark| mark.opacity).sum()
    };
    assert!(
        ink(open, Stroke::Brush) > ink(closed, Stroke::Brush),
        "occhio, becco e canto si spengono nel sonno"
    );
    assert!(ink(closed, Stroke::Cord) > ink(open, Stroke::Cord), "e la palpebra si chiude");
    let olive = |marks: &[Mark]| {
        marks.iter().find(|mark| mark.body == OLIVE && mark.width > 0.3 * layout.cell).map(|mark| mark.width)
    };
    assert!(olive(closed) > olive(open), "dormendo si gonfia");
    let moon: Vec<&Mark> = closed.iter().filter(|mark| mark.body == MOON).collect();
    assert_eq!(moon.len(), usize::from(MOON_PIECES) * ARC_PIECES as usize);
    let widest = moon.iter().map(|mark| mark.width).fold(0.0, f32::max);
    assert!(moon[0].width < widest, "la falce si assottiglia alle punte");
}

#[test]
fn a_small_flower_in_the_colour_of_the_season_marks_the_chosen_row_from_the_left() {
    let layout = layout();
    let drawing = draw(&layout, &settled(Season::Summer), &view(&[Press::Up, Press::Up, Press::Up]));
    let flower = &drawing.painted[drawing.painted.len() - 6..];
    let centre = [600.0 + MenuView::MARKER_X * layout.cell, 400.0 - Row::Blossoms.y() * layout.cell];
    assert!(flower[..5].iter().all(|petal| petal.body == cord(Season::Summer)));
    for petal in &flower[..5] {
        let reach = (petal.to[0] - centre[0]).hypot(petal.to[1] - centre[1]);
        assert!(reach < 0.1 * layout.cell, "ogni petalo finisce al cuore del fiorellino");
    }
    assert!(close(flower[5].from[0], centre[0]), "il bottone d'oro sta al centro");
}

#[test]
fn every_stroke_on_the_paper_stays_on_the_paper() {
    let layout = layout();
    let drawing = draw(&layout, &settled(Season::Spring), &view(&[Press::Up, Press::Left]));
    let paper = shape(&layout, &drawing.behind[1]);
    for mark in &drawing.painted {
        for [x, y] in [mark.from, mark.to] {
            assert!(
                x > paper.x && x < paper.x + paper.width && y > paper.y && y < paper.y + paper.height,
                "{mark:?}"
            );
        }
    }
}
