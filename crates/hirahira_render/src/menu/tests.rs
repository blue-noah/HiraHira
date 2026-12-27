#![allow(clippy::float_cmp, reason = "the expected values are computed with the same operations")]

use core::time::Duration;

use hirahira_game::{Answer, Menu, Press, Row, Settings};
use hirahira_garden::Season;

use super::*;
use crate::font::GLYPHS;
use crate::ink::Stroke;
use crate::text::Line;

/// The seasons of the Japanese garden.
const SPRING: Season = japan(0);
const SUMMER: Season = japan(1);
const AUTUMN: Season = japan(2);
const WINTER: Season = japan(3);

/// The season `index` of the Japanese garden.
const fn japan(index: usize) -> Season {
    Season::new(0, index).unwrap()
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

/// The start-up menu, unrolled, after these keys and the time to get where they lead.
fn view(presses: &[Press]) -> MenuView {
    let mut menu = Menu::new(Settings::default());
    menu.advance(Duration::from_secs(1));
    for press in presses {
        menu.press(*press);
    }
    for _ in 0..60 {
        menu.advance(Duration::from_millis(50));
    }
    menu.view().expect("the menu is visible")
}

/// The shape of an ornament in pixels, without the margin.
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
    let drawing = draw(&layout(), &settled(SPRING), &view(&[]));
    assert_eq!(kinds(&drawing.behind), [Kind::Silk, Kind::Paper, Kind::Niche, Kind::Niche]);
    assert_eq!(kinds(&drawing.front), [Kind::Rod, Kind::Rod, Kind::Knob, Kind::Knob]);
    assert!(drawing.cords.iter().all(|mark| mark.stroke == Stroke::Cord));
    assert!(drawing.cords.iter().any(|mark| mark.to[1] < 0.0), "hung on a nail above the window");
}

#[test]
fn the_paper_hangs_in_the_middle_of_the_window_inside_the_silk() {
    let layout = layout();
    let drawing = draw(&layout, &settled(SUMMER), &view(&[]));
    let (silk, paper) = (drawing.behind[0], shape(&layout, &drawing.behind[1]));
    assert!(close(paper.x + paper.width / 2.0, 600.0) && close(paper.y + paper.height / 2.0, 400.0));
    assert!(close(paper.width, 2.0 * Plan::PLAIN.paper().half_width * layout.cell));
    assert!(close(paper.height, 2.0 * Plan::PLAIN.paper().half_height * layout.cell));
    assert_eq!(silk.shape[2..], [paper.width / 2.0, paper.height / 2.0], "the silk's hole is the paper");
    let outer = shape(&layout, &silk);
    assert!(outer.x < paper.x && outer.y < paper.y && outer.width > paper.width);
    assert!(outer.y > 0.0 && outer.y + outer.height < layout.window.height, "it fits in the window");
}

#[test]
fn the_paper_takes_the_light_of_the_season_and_a_wash_marks_the_chosen_row() {
    let layout = layout();
    let warm = Background { tint: [1.0, 0.9, 0.8], ..settled(AUTUMN) };
    let chosen = view(&[Press::Up, Press::Up, Press::Up]);
    let paper = draw(&layout, &warm, &chosen).behind[1];
    assert_eq!(paper.colour, [PAPER[0], PAPER[1] * 0.9, PAPER[2] * 0.8, PAPER_OPACITY]);
    let [red, green, blue] = cord(AUTUMN);
    assert_eq!(paper.accent, [red, green, blue, WASH_OPACITY]);
    let band = Plan::PLAIN.band(Row::Pace);
    assert!(close(paper.extra[0], -band.y * layout.cell), "downwards from the centre of the paper");
    assert!(close(paper.extra[1], WASH_SHARE * band.half_height * layout.cell));
    assert!(paper.extra[1] < band.half_height * layout.cell, "lower than the row");
}

#[test]
fn the_columns_of_pace_and_play_are_hollows_in_the_paper() {
    let layout = layout();
    let drawing = draw(&layout, &settled(WINTER), &view(&[]));
    let paper = shape(&layout, &drawing.behind[1]);
    for (niche, area) in
        drawing.behind[2..].iter().zip([Plan::PLAIN.pace_column(), Plan::PLAIN.play_column()])
    {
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
    let [full, middle, none] = [&open, &half, &closed].map(|view| draw(&layout, &settled(SPRING), view));
    let roller = |drawing: &Drawing| shape(&layout, &drawing.front[1]);
    let rod = shape(&layout, &full.front[0]);
    assert_eq!(rod, shape(&layout, &none.front[0]), "the rod stays where it is");
    assert!(close(roller(&none).y, rod.y + rod.height), "rolled up, the roller sits below the rod");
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
fn flowers_are_cut_by_the_roller_and_the_petal_and_the_pair_by_their_columns_too() {
    let layout = layout();
    let open = view(&[]);
    let drawing = draw(&layout, &settled(SPRING), &open);
    assert_eq!(drawing.sprites.len(), 9);
    let at = |x: f32, y: f32| [600.0 + x * layout.cell, 400.0 - y * layout.cell];
    for ((position, sprite, clip), expected) in drawing.sprites.iter().zip(open.flowers.iter()) {
        assert_eq!(sprite, expected);
        assert_eq!(*position, at(expected.x, expected.y));
        assert_eq!(*clip, drawing.reveal);
    }
    let (position, petal, clip) = drawing.sprites[6];
    assert_eq!(petal, open.petal);
    assert_eq!(position, at(open.petal.x, open.petal.y));
    let fall = shape(&layout, &drawing.behind[2]);
    assert!(close(clip.y, fall.y) && close(clip.height, fall.height), "above and below, its column");
    assert!(clip.x == drawing.reveal.x && clip.width == drawing.reveal.width, "at the sides, nothing");
    let column = shape(&layout, &drawing.behind[3]);
    for ((position, sprite, clip), expected) in drawing.sprites[7..].iter().zip(open.pair) {
        assert_eq!(*sprite, expected);
        assert_eq!(*position, at(expected.x, expected.y));
        assert!(close(clip.y, column.y) && close(clip.height, column.height) && close(clip.x, column.x));
    }
    let rolled = draw(&layout, &settled(SPRING), &MenuView { unrolled: 0.2, ..open });
    assert_eq!(rolled.sprites[8].2.height, 0.0, "until the roller reaches the column it is not visible");
}

#[test]
fn as_many_leaves_as_the_pace_are_green_the_others_barely_there() {
    let layout = layout();
    let drawing = draw(&layout, &settled(SPRING), &view(&[]));
    let leaves = &drawing.painted[1..6];
    assert!(drawing.painted[0].body == BARK, "the twig first");
    let lit: Vec<bool> = leaves.iter().map(|leaf| leaf.body == LEAF_GREEN).collect();
    assert_eq!(lit, [true, true, true, false, false], "the usual speed has three leaves");
    assert!(leaves[0].opacity > leaves[4].opacity);
    assert_eq!(leaves[4].body, SHADE);
    for leaf in leaves {
        assert_eq!(leaf.grain, LEAF_GRAIN);
        let length = (leaf.to[0] - leaf.from[0]).hypot(leaf.to[1] - leaf.from[1]);
        assert!(close(length, MenuView::LEAF_LENGTH * layout.cell));
    }
}

/// The little bird's strokes: after the twig, the leaves, the branch with the twigs and the buds.
fn bird(drawing: &Drawing) -> &[Mark] {
    let flower = 6;
    &drawing.painted[6 + 5..drawing.painted.len() - flower]
}

#[test]
fn the_branch_has_two_twigs_with_buds_in_the_colour_of_the_season() {
    let drawing = draw(&layout(), &settled(WINTER), &view(&[]));
    let branch = &drawing.painted[6..11];
    assert!(branch[..3].iter().all(|mark| mark.body == BARK));
    assert!(branch[3..].iter().all(|mark| mark.body == cord(WINTER)));
    assert!(branch[0].width > branch[1].width, "the branch is thicker than the twigs");
}

#[test]
fn an_awake_bird_opens_its_eye_and_sings_while_a_sleeping_one_hides_its_head_under_the_moon() {
    let layout = layout();
    let awake = view(&[]);
    let asleep = view(&[Press::Up, Press::Up, Press::Left]);
    let [open, closed] = [&awake, &asleep].map(|view| draw(&layout, &settled(AUTUMN), view));
    let [open, closed] = [bird(&open), bird(&closed)];
    assert_eq!(open.len(), closed.len(), "the same strokes, on or off");
    let opacity = |marks: &[Mark], colour: [f32; 3]| -> f32 {
        marks.iter().filter(|mark| mark.body == colour).map(|mark| mark.opacity).sum()
    };
    assert!(opacity(open, MOON) < 1e-3 && opacity(closed, MOON) > 1.0, "the moon rises over the sleeper");
    let ring = |marks: &[Mark]| marks.iter().filter(|mark| mark.body == EYE_RING).count();
    assert_eq!(ring(open), ARC_PIECES as usize, "the mejiro's white ring");
    assert_eq!(ring(closed), ARC_PIECES as usize);
    assert!(opacity(open, EYE_RING) > 1.0 && opacity(closed, EYE_RING) < 0.05, "in sleep the eye is hidden");
    assert!(opacity(open, INK) > opacity(closed, INK), "eye, beak and song fade out in sleep");
    // Awake it is olive green; asleep the same feathers are greyer, in a ball.
    assert!(opacity(open, OLIVE) > 1.0 && opacity(closed, OLIVE) < 0.05);
    let olive_grey = mix(OLIVE, SLEEP_GREY, SLEEP_GREYING);
    assert!(opacity(closed, olive_grey) > 1.0 && opacity(open, olive_grey) < 0.05, "sleeping it turns grey");
    let ball: Vec<&Mark> = closed
        .iter()
        .filter(|mark| mark.body == olive_grey && mark.stroke == Stroke::Cord && mark.opacity > 0.5)
        .collect();
    let widest = ball.iter().map(|mark| mark.width).fold(0.0, f32::max);
    assert!(widest > 0.5 * BIRD_SCALE * layout.cell, "a ball of feathers half a cell wide");
    for mark in ball.iter().filter(|mark| mark.width == widest) {
        let length = (mark.to[0] - mark.from[0]).hypot(mark.to[1] - mark.from[1]);
        assert!((length - mark.width).abs() < 1e-3, "round: as long as it is wide");
    }
    let moon: Vec<&Mark> = closed.iter().filter(|mark| mark.body == MOON).collect();
    assert_eq!(moon.len(), usize::from(MOON_PIECES) * ARC_PIECES as usize);
    let widest = moon.iter().map(|mark| mark.width).fold(0.0, f32::max);
    assert!(moon[0].width < widest, "the crescent thins at the tips");
}

#[test]
fn a_small_flower_in_the_colour_of_the_season_marks_the_chosen_row_from_the_left() {
    let layout = layout();
    let drawing = draw(&layout, &settled(SUMMER), &view(&[Press::Up, Press::Up, Press::Up, Press::Up]));
    let flower = &drawing.painted[drawing.painted.len() - 6..];
    let centre =
        [600.0 + MenuView::MARKER_X * layout.cell, 400.0 - Plan::PLAIN.y(Row::Blossoms) * layout.cell];
    assert!(flower[..5].iter().all(|petal| petal.body == cord(SUMMER)));
    for petal in &flower[..5] {
        let reach = (petal.to[0] - centre[0]).hypot(petal.to[1] - centre[1]);
        assert!(reach < 0.1 * layout.cell, "every petal ends at the heart of the little flower");
    }
    assert!(close(flower[5].from[0], centre[0]), "the golden button sits at the centre");
}

#[test]
fn every_stroke_on_the_paper_stays_on_the_paper() {
    let layout = layout();
    let drawing = draw(&layout, &settled(SPRING), &view(&[Press::Up, Press::Up, Press::Left]));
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

#[test]
fn on_a_wide_window_the_menu_has_the_cells_of_the_board() {
    let layout = layout();
    assert_eq!(menu_layout(&layout, Plan::PLAIN), layout);
}

#[test]
fn on_a_phone_held_upright_the_menu_grows_to_fill_most_of_the_width_and_stays_centred() {
    // An iPhone in portrait: 390 × 844 points, 3 pixels per point.
    let layout = Layout::new(390 * 3, 844 * 3);
    assert!(layout.is_stacked());
    let grown = menu_layout(&layout, Plan::PLAIN);
    assert!(grown.cell > 1.15 * layout.cell, "larger than the field's cells");
    let drawing = draw(&layout, &settled(SPRING), &view(&[]));
    let window = layout.window;
    let paper = shape(&layout, &drawing.behind[1]);
    let centre = [paper.x + paper.width / 2.0, paper.y + paper.height / 2.0];
    assert!(close(centre[0], window.width / 2.0) && close(centre[1], window.height / 2.0), "at the centre");
    let outer = shape(&layout, &drawing.behind[0]);
    assert!(outer.width < NARROW_SHARE * window.width, "it fits, with a margin at the sides");
    assert!(outer.width > 0.75 * window.width, "and takes almost the whole width");
    assert!(outer.y > 0.0 && outer.y + outer.height < window.height);
}

#[test]
fn a_touch_lands_on_the_paper_where_its_image_is_drawn() {
    for layout in [layout(), Layout::new(390 * 3, 844 * 3)] {
        let drawing = draw(&layout, &settled(SPRING), &view(&[]));
        for ([x, y], sprite, _) in &drawing.sprites {
            let (paper_x, paper_y) = paper_point(&layout, Plan::PLAIN, *x, *y);
            assert!(close(paper_x, sprite.x) && close(paper_y, sprite.y), "{sprite:?}");
        }
    }
}

#[test]
fn a_disk_is_two_round_squares_turned_by_an_eighth() {
    let layout = layout();
    let open = view(&[]);
    let sheet = Sheet::new(&layout, open.sheet.paper(), open.unrolled);
    let marks = sheet.disk([0.0, 0.0], 0.5, (MOON, 0.7));
    assert_eq!(marks.len(), 2);
    let centre = sheet.at(0.0, 0.0);
    for mark in &marks {
        assert_eq!((mark.stroke, mark.body, mark.opacity), (Stroke::Cord, MOON, 0.7));
        assert!(close(mark.width, layout.cell), "as wide as the diameter");
        let middle = [f32::midpoint(mark.from[0], mark.to[0]), f32::midpoint(mark.from[1], mark.to[1])];
        assert!(close(middle[0], centre[0]) && close(middle[1], centre[1]));
        let length = (mark.to[0] - mark.from[0]).hypot(mark.to[1] - mark.from[1]);
        assert!(close(length, layout.cell), "as long as it is wide");
    }
    let turn = |mark: &Mark| (mark.to[1] - mark.from[1]).atan2(mark.to[0] - mark.from[0]);
    assert!(close(turn(&marks[1]) - turn(&marks[0]), PI / 4.0));
}

/// The letters the menu writes, with the character of each.
fn written(drawing: &Drawing) -> Vec<(char, Letter)> {
    drawing.letters.iter().map(|letter| (GLYPHS[letter.glyph].code, *letter)).collect()
}

/// The text written on the baseline `y`, from left to right, with the opacity of every letter: the
/// ‹ › signs, a little larger, have their baseline slightly lower.
fn line_at(drawing: &Drawing, y: f32) -> Vec<(char, f32)> {
    let mut letters: Vec<(char, Letter)> =
        written(drawing).into_iter().filter(|(_, letter)| (letter.origin[1] - y).abs() < 4.0).collect();
    letters.sort_by(|left, right| left.1.origin[0].total_cmp(&right.1.origin[0]));
    letters.into_iter().map(|(code, letter)| (code, letter.opacity)).collect()
}

fn text_of(letters: &[(char, f32)]) -> String {
    letters.iter().map(|(code, _)| code).collect()
}

/// The baseline, in pixels, of a line of text `size` cells tall centred on `y` of the paper.
fn baseline(layout: &Layout, y: f32, size: f32) -> f32 {
    400.0 - y * layout.cell + CAP_HEIGHT / UNITS_PER_EM / 2.0 * size * layout.cell
}

#[test]
fn the_title_is_written_faintly_in_the_middle_above_the_rows() {
    let layout = layout();
    let drawing = draw(&layout, &settled(SPRING), &view(&[]));
    let title: Vec<Letter> = written(&drawing).into_iter().take(8).map(|(_, letter)| letter).collect();
    let codes: String = written(&drawing).iter().take(8).map(|(code, _)| code).collect();
    assert_eq!(codes, MenuView::TITLE);
    let size = TITLE_SIZE * layout.cell;
    let width = Line::new(MenuView::TITLE, TITLE_TRACKING).width * size;
    assert!(close(title[0].origin[0], 600.0 - width / 2.0), "centred");
    assert!(
        title
            .iter()
            .all(|letter| close(letter.origin[1], baseline(&layout, Plan::PLAIN.title_y(), TITLE_SIZE)))
    );
    assert!(
        title
            .iter()
            .all(|letter| letter.opacity == TITLE_OPACITY && letter.size == size && letter.colour == INK)
    );
}

#[test]
fn every_row_writes_its_name_on_the_left_and_its_value_in_the_middle_of_the_signs() {
    let layout = layout();
    let drawing = draw(&layout, &settled(SPRING), &view(&[Press::Up, Press::Up, Press::Up]));
    let expected = ["Blossoms4", "Pace\u{2039}Steady\u{203a}", "AmbienceOn", "SoundOn", "Play"];
    for (row, expected) in Plan::PLAIN.rows().iter().zip(expected) {
        let line = line_at(&drawing, baseline(&layout, Plan::PLAIN.y(*row), TEXT_SIZE));
        assert_eq!(text_of(&line), expected, "{row:?}");
    }
    let letters = written(&drawing);
    let first =
        |code: char| letters.iter().find(|(other, _)| *other == code).map(|(_, letter)| *letter).unwrap();
    assert!(close(first('B').origin[0], 600.0 + MenuView::LABEL_X * layout.cell), "the name starts there");
    let size = TEXT_SIZE * layout.cell;
    let steady = Line::new("Steady", 0.0).width * size;
    assert!(close(first('S').origin[0], 600.0 + MenuView::VALUE_X * layout.cell - steady / 2.0));
    let sign = Line::new("\u{2039}", 0.0).width * SIGN_SIZE * layout.cell;
    assert!(close(first('\u{2039}').origin[0], 600.0 + MenuView::LESS_X * layout.cell - sign / 2.0));
    assert!(close(first('\u{203a}').origin[0], 600.0 + MenuView::MORE_X * layout.cell - sign / 2.0));
}

#[test]
fn the_chosen_row_is_written_in_full_ink_and_the_others_fade() {
    let layout = layout();
    let drawing = draw(&layout, &settled(WINTER), &view(&[Press::Up, Press::Up, Press::Up]));
    for &row in Plan::PLAIN.rows() {
        let line = line_at(&drawing, baseline(&layout, Plan::PLAIN.y(row), TEXT_SIZE));
        let words: Vec<f32> =
            line.iter().filter(|(code, _)| code.is_ascii()).map(|(_, opacity)| *opacity).collect();
        let expected = if row == Row::Pace { TEXT_FULL } else { TEXT_FADED };
        assert!(words.iter().all(|opacity| close(*opacity, expected)), "{row:?}: {words:?}");
    }
    assert!(drawing.letters.iter().all(|letter| letter.colour == INK), "ink");
}

#[test]
fn the_signs_frame_only_the_chosen_value_and_barely_show_at_the_end_of_the_scale() {
    let layout = layout();
    let six = [Press::Up, Press::Up, Press::Up, Press::Up, Press::Right, Press::Right];
    let drawing = draw(&layout, &settled(SPRING), &view(&six));
    let signs: Vec<(char, f32)> = written(&drawing)
        .into_iter()
        .filter(|(code, _)| !code.is_ascii())
        .map(|(code, letter)| (code, letter.opacity))
        .collect();
    assert_eq!(signs.len(), 2, "only around the value of the chosen row");
    assert!(close(signs[0].1, SIGN_OPEN), "less than six is allowed");
    assert!(close(signs[1].1, SIGN_SHUT), "more than six is not");
    let play = draw(&layout, &settled(SPRING), &view(&[]));
    assert!(written(&play).iter().all(|(code, _)| code.is_ascii()), "\"Play\" has no value or signs");
}

#[test]
fn every_letter_stays_on_the_paper_and_is_cut_by_the_roller() {
    for layout in [layout(), Layout::new(390 * 3, 844 * 3)] {
        let drawing = draw(&layout, &settled(SPRING), &view(&[Press::Up]));
        let paper = shape(&layout, &drawing.behind[1]);
        for letter in &drawing.letters {
            let advance = f32::from(GLYPHS[letter.glyph].advance) / UNITS_PER_EM * letter.size;
            let [x, y] = letter.origin;
            assert!(x > paper.x && x + advance < paper.x + paper.width, "{letter:?}");
            assert!(y - letter.size > paper.y && y < paper.y + paper.height, "{letter:?}");
        }
    }
}

/// The distance in pixels between a point and a box: zero if it lies inside.
fn distance([x, y]: [f32; 2], rect: Rect) -> f32 {
    let dx = (rect.x - x).max(x - rect.x - rect.width).max(0.0);
    let dy = (rect.y - y).max(y - rect.y - rect.height).max(0.0);
    dx.hypot(dy)
}

/// How far the ink of a stroke stays from a box, in pixels: its shape goes from `from` to `to`
/// along the stroke and `width` across. Both the outline and the middle line count, because a box
/// entirely inside the shape touches it too.
fn gap(mark: &Mark, rect: Rect) -> f32 {
    let along = [mark.to[0] - mark.from[0], mark.to[1] - mark.from[1]];
    let length = along[0].hypot(along[1]).max(1e-6);
    let across = [-along[1] / length * mark.width, along[0] / length * mark.width];
    let place = |[x, y]: [f32; 2]| [0, 1].map(|axis| mark.from[axis] + y * along[axis] + x * across[axis]);
    let middle = (0..=16_u8).map(|step| [0.0, f32::from(step) / 16.0]);
    mark.stroke
        .polygon()
        .points
        .into_iter()
        .chain(middle)
        .map(|point| distance(place(point), rect))
        .fold(f32::MAX, f32::min)
}

/// The box in pixels of a letter's ink, from the points of its contour.
fn letter_box(letter: &Letter) -> Option<Rect> {
    let points = GLYPHS[letter.glyph].contours.iter().flat_map(|contour| contour.iter());
    let points: Vec<[f32; 2]> = points
        .map(|node| match *node {
            crate::text::Node::On(x, y) | crate::text::Node::Off(x, y) => [f32::from(x), f32::from(y)],
        })
        .collect();
    let scale = letter.size / UNITS_PER_EM;
    let low = |axis: usize| points.iter().map(|point| point[axis]).fold(f32::MAX, f32::min);
    let high = |axis: usize| points.iter().map(|point| point[axis]).fold(f32::MIN, f32::max);
    (!points.is_empty()).then(|| {
        let [x, y] = letter.origin;
        Rect {
            x: x + low(0) * scale,
            y: y - high(1) * scale,
            width: (high(0) - low(0)) * scale,
            height: (high(1) - low(1)) * scale,
        }
    })
}

fn overlap(left: Rect, right: Rect, air: f32) -> bool {
    left.x < right.x + right.width + air
        && right.x < left.x + left.width + air
        && left.y < right.y + right.height + air
        && right.y < left.y + left.height + air
}

#[test]
fn no_picture_touches_the_words_or_the_signs_awake_or_asleep_wide_or_upright() {
    let up = Press::Up;
    let cases: [&[Press]; 9] = [
        &[],
        &[up],
        &[up, Press::Left],
        &[up, up],
        &[up, up, Press::Left],
        &[up, up, up],
        &[up, up, up, Press::Right, Press::Right],
        &[up, up, up, up],
        &[up, up, up, up, Press::Right, Press::Right],
    ];
    let mut touching = Vec::new();
    for layout in [layout(), Layout::new(390 * 3, 844 * 3)] {
        let cell = menu_layout(&layout, Plan::PLAIN).cell;
        // A little air between the ink of the words and that of the pictures.
        let air = 0.06 * cell;
        // At several moments: the leaves sway, the little bird breathes, the petal and the pair fall.
        for (presses, moment) in
            cases.iter().flat_map(|presses| (0..12_u64).map(move |moment| (presses, moment)))
        {
            let mut menu = Menu::new(Settings::default());
            menu.advance(Duration::from_secs(1));
            for press in *presses {
                menu.press(*press);
            }
            menu.advance(Duration::from_secs(3));
            for _ in 0..moment {
                menu.advance(Duration::from_millis(230));
            }
            let drawing = draw(&layout, &settled(WINTER), &menu.view().expect("the menu is visible"));
            let words: Vec<Rect> = drawing.letters.iter().filter_map(letter_box).collect();
            for mark in drawing.painted.iter().filter(|mark| mark.opacity > 0.02) {
                for word in &words {
                    if gap(mark, *word) <= air {
                        touching.push(format!("{presses:?}: {mark:?} touches {word:?}"));
                    }
                }
            }
            let mut pictures: Vec<Rect> = drawing
                .sprites
                .iter()
                .map(|([x, y], sprite, clip)| {
                    // The sprite, clipped where the drawing clips it.
                    let half = sprite.scale_x.max(sprite.scale_y) * cell / 2.0;
                    let (left, top) = ((x - half).max(clip.x), (y - half).max(clip.y));
                    let right = (x + half).min(clip.x + clip.width);
                    let bottom = (y + half).min(clip.y + clip.height);
                    Rect { x: left, y: top, width: right - left, height: bottom - top }
                })
                .filter(|rect| rect.width > 0.0 && rect.height > 0.0)
                .collect();
            pictures.extend(drawing.behind[2..].iter().map(|niche| shape(&layout, niche)));
            for picture in &pictures {
                for word in &words {
                    if overlap(*picture, *word, air) {
                        touching.push(format!("{presses:?}: {picture:?} touches {word:?}"));
                    }
                }
            }
        }
    }
    assert!(touching.is_empty(), "{}", touching.join("\n"));
}

// --- The atlas, with a test catalogue of two arenas ----------------------------------------------

/// A test arena in the Mediterranean, with the seasons of the Japanese garden.
const MEDITERRANEAN: hirahira_garden::Arena = hirahira_garden::Arena {
    key: "test-mediterranean",
    name: "Sicily",
    place: hirahira_garden::Place { longitude: 14.0, latitude: 37.5 },
    ..hirahira_garden::JAPANESE_GARDEN
};
const TWO: &[hirahira_garden::Arena] = &[hirahira_garden::JAPANESE_GARDEN, MEDITERRANEAN];

/// The menu with two arenas, unrolled and still.
fn atlas_view(settings: Settings) -> MenuView {
    let mut menu = Menu::with_arenas(settings, TWO);
    for _ in 0..60 {
        menu.advance(Duration::from_millis(50));
    }
    menu.view().expect("the menu is visible")
}

/// The land dots of the atlas.
fn land() -> usize {
    LAND.iter().map(|row| row.bytes().filter(|cell| *cell == b'#').count()).sum()
}

#[test]
fn the_land_of_the_atlas_covers_the_world_from_the_arctic_to_the_southern_ocean_in_five_degrees() {
    // 135 degrees of latitude and 360 of longitude, in cells of 5 degrees.
    assert_eq!(
        (Atlas::NORTH - Atlas::SOUTH, Atlas::EAST - Atlas::WEST),
        (27.0 * LAND_STEP, 72.0 * LAND_STEP)
    );
    assert_eq!(LAND.len(), 27);
    assert!(LAND.iter().all(|row| row.len() == 72));
    assert!(LAND.iter().all(|row| row.bytes().all(|cell| cell == b'#' || cell == b'.')));
    let share = land() * 100 / (27 * 72);
    assert!((25..45).contains(&share), "more sea than land: {share}%");
    // Kyoto, at 35° north and 135.8° east, is on land; the Pacific at the equator, at 150° west, is not.
    assert_eq!(LAND[(75 - 35) / 5].as_bytes()[(180 + 135) / 5], b'#');
    assert_eq!(LAND[75 / 5].as_bytes()[(180 - 150) / 5], b'.');
}

#[test]
fn with_a_single_arena_the_menu_paints_no_atlas() {
    let plain = draw(&layout(), &settled(WINTER), &view(&[]));
    let atlas = draw(&layout(), &settled(WINTER), &atlas_view(Settings::default()));
    let tiny = |drawing: &Drawing| {
        let width = 2.0 * LAND_DOT * layout().cell;
        drawing.painted.iter().filter(|mark| mark.body == SHADE && close(mark.width, width)).count()
    };
    assert_eq!(tiny(&plain), 0, "no land dots");
    assert_eq!(tiny(&atlas), 2 * land(), "one disc, of two marks, for every land cell");
}

#[test]
fn the_atlas_lights_the_chosen_arena_as_a_little_flower_of_the_cord_colour() {
    let layout = layout();
    let view = atlas_view(Settings::default());
    let drawing = draw(&layout, &settled(WINTER), &view);
    let dots = &view.atlas.as_ref().unwrap().dots;
    let sheet = Sheet::new(&layout, view.sheet.paper(), view.unrolled);
    let near = |dot: &hirahira_game::Dot, mark: &Mark| {
        let centre = sheet.at(dot.x, dot.y);
        let middle = [f32::midpoint(mark.from[0], mark.to[0]), f32::midpoint(mark.from[1], mark.to[1])];
        (middle[0] - centre[0]).hypot(middle[1] - centre[1]) < 0.2 * layout.cell
    };
    let flower = |dot| {
        drawing
            .painted
            .iter()
            .filter(|mark| near(dot, mark) && mark.body == cord(WINTER) && mark.opacity > 0.0)
            .count()
    };
    let ink = |dot| {
        drawing
            .painted
            .iter()
            .filter(|mark| near(dot, mark) && mark.body == INK && mark.opacity > 0.0)
            .count()
    };
    assert_eq!(flower(&dots[0]), 5, "Japan, chosen, is a little five-petalled flower");
    assert_eq!(ink(&dots[0]), 0);
    assert_eq!(flower(&dots[1]), 0, "the Mediterranean is an ink dot");
    assert_eq!(ink(&dots[1]), 2, "a disc of two marks");
}

#[test]
fn with_the_atlas_the_paper_is_taller_and_the_words_follow_their_rows() {
    let layout = layout();
    let view = atlas_view(Settings::default());
    let plain = draw(&layout, &settled(SPRING), &self::view(&[]));
    let drawing = draw(&layout, &settled(SPRING), &view);
    let (short, tall) = (shape(&layout, &plain.behind[1]), shape(&layout, &drawing.behind[1]));
    let lift = Plan::ATLAS.paper().half_height - Plan::PLAIN.paper().half_height;
    assert!(close(tall.height - short.height, 2.0 * lift * layout.cell));
    let expected = ["Blossoms4", "Pace6", "Garden\u{2039}Japan", "AmbienceOn", "SoundOn", "Play"];
    for (row, expected) in Plan::ATLAS.rows().iter().zip(expected) {
        let line = line_at(&drawing, baseline(&layout, Plan::ATLAS.y(*row), TEXT_SIZE));
        let text = text_of(&line);
        assert!(text.starts_with(&expected[..4]), "{row:?}: {text}");
    }
    // On a phone in portrait the taller paper still fits, with the same cells; on a short, narrow
    // screen the cells get smaller so that it fits.
    let phone = Layout::new(390 * 3, 844 * 3);
    let tall = draw(&phone, &settled(SPRING), &view);
    let scroll = shape(&phone, &tall.behind[0]);
    assert!(scroll.y > 0.0 && scroll.y + scroll.height < phone.window.height);
    let squat = Layout::new(700, 1300);
    assert!(squat.is_stacked());
    assert!(menu_layout(&squat, Plan::ATLAS).cell < menu_layout(&squat, Plan::PLAIN).cell);
    for ([x, y], sprite, _) in &tall.sprites {
        let (paper_x, paper_y) = paper_point(&phone, Plan::ATLAS, *x, *y);
        assert!(close(paper_x, sprite.x) && close(paper_y, sprite.y), "{sprite:?}");
    }
}

#[test]
fn the_desktop_menu_writes_the_statistics_row_above_play_on_a_taller_paper() {
    // Given the desktop app's menu, with the statistics row chosen
    let layout = layout();
    let mut menu = Menu::new(Settings::default()).with_statistics();
    menu.advance(Duration::from_secs(1));
    menu.press(Press::Up);
    for _ in 0..60 {
        menu.advance(Duration::from_millis(50));
    }
    let view = menu.view().expect("the menu is visible");
    let sheet = Plan::PLAIN.with_statistics();
    assert_eq!(view.sheet, sheet);
    // When it is drawn
    let drawing = draw(&layout, &settled(SPRING), &view);
    let plain = draw(&layout, &settled(SPRING), &self::view(&[]));
    // Then the paper is taller by the room of the row
    let (short, tall) = (shape(&layout, &plain.behind[1]), shape(&layout, &drawing.behind[1]));
    let lift = sheet.paper().half_height - Plan::PLAIN.paper().half_height;
    assert!(close(tall.height - short.height, 2.0 * lift * layout.cell));
    // And every row writes its words where it is, the statistics with their value between the signs
    let expected = ["Blossoms4", "Pace", "AmbienceOn", "SoundOn", "Statistics\u{2039}Off\u{203a}", "Play"];
    for (row, expected) in sheet.rows().iter().zip(expected) {
        let line = line_at(&drawing, baseline(&layout, sheet.y(*row), TEXT_SIZE));
        assert!(text_of(&line).starts_with(expected), "{row:?}: {}", text_of(&line));
    }
    // And the name ends before the sign of the value
    let name = Line::new(Row::Statistics.label(), 0.0).width * TEXT_SIZE;
    let sign = Line::new("\u{2039}", 0.0).width * SIGN_SIZE;
    assert!(MenuView::LABEL_X + name < MenuView::LESS_X - sign / 2.0, "{name}");
}

#[test]
fn every_arena_name_fits_between_the_signs_of_its_value() {
    let room = (MenuView::MORE_X - MenuView::LESS_X) - Line::new("\u{203a}", 0.0).width * SIGN_SIZE;
    for arena in hirahira_garden::ARENAS.iter().chain(TWO) {
        let width = Line::new(arena.name, 0.0).width * TEXT_SIZE;
        assert!(width < room, "{}: {width} of {room}", arena.name);
    }
}

/// The question before quitting, asked and unrolled, with the marker on `answer`.
fn question(answer: Answer) -> QuestionView {
    let mut question = hirahira_game::Question::default();
    question.ask();
    if answer == Answer::No {
        question.press(Press::Down);
    }
    for _ in 0..60 {
        question.advance(Duration::from_millis(50));
    }
    question.view().expect("the question is visible")
}

#[test]
fn the_question_is_a_small_scroll_of_the_menu_kind_without_columns_or_pictures() {
    let layout = layout();
    let drawing = draw_question(&layout, &settled(SPRING), &question(Answer::Yes));
    assert_eq!(kinds(&drawing.behind), [Kind::Silk, Kind::Paper]);
    assert_eq!(kinds(&drawing.front), [Kind::Rod, Kind::Rod, Kind::Knob, Kind::Knob]);
    assert!(drawing.sprites.is_empty());
    assert_eq!(drawing.painted.len(), 6, "only the little flower of the marker");
    assert!(drawing.cords.iter().any(|mark| mark.to[1] < 0.0), "hung on a nail above the window");
    let menu = shape(&layout, &draw(&layout, &settled(SPRING), &view(&[])).behind[1]);
    let paper = shape(&layout, &drawing.behind[1]);
    assert!(close(paper.x + paper.width / 2.0, 600.0) && close(paper.y + paper.height / 2.0, 400.0));
    assert!(close(paper.width, 2.0 * QuestionView::PAPER.half_width * layout.cell));
    assert!(paper.width < menu.width && paper.height < menu.height / 2.0, "smaller than the menu");
}

#[test]
fn the_question_is_written_in_full_ink_above_yes_and_no_and_the_chosen_answer_is_marked() {
    let layout = layout();
    for (answer, other) in [(Answer::Yes, Answer::No), (Answer::No, Answer::Yes)] {
        let view = question(answer);
        let drawing = draw_question(&layout, &settled(AUTUMN), &view);
        let title = line_at(&drawing, baseline(&layout, QuestionView::TITLE_Y, QUESTION_SIZE));
        assert_eq!(text_of(&title), "QuitHiraHira?", "a space has no letter");
        assert!(title.iter().all(|(_, opacity)| *opacity == TEXT_FULL));
        let row = |answer: Answer| line_at(&drawing, baseline(&layout, answer.y(), TEXT_SIZE));
        assert_eq!(text_of(&row(answer)), answer.label());
        assert!(row(answer).iter().all(|(_, opacity)| close(*opacity, TEXT_FULL)), "the chosen in full");
        assert!(row(other).iter().all(|(_, opacity)| close(*opacity, TEXT_FADED)), "the other faded");
        let first =
            written(&drawing).into_iter().find(|(code, _)| *code == answer.label().chars().next().unwrap());
        assert!(
            first.is_some_and(
                |(_, letter)| letter.origin[0] >= 600.0 + QuestionView::LABEL_X * layout.cell - 1.0
            )
        );
        let heart = drawing.painted[5].from;
        assert!(close(heart[0], 600.0 + QuestionView::MARKER_X * layout.cell));
        assert!(
            (heart[1] - (400.0 - answer.y() * layout.cell)).abs() < 0.05 * layout.cell,
            "on the chosen row"
        );
        let paper = drawing.behind[1];
        assert!(close(paper.extra[0], -answer.y() * layout.cell), "the wash on the chosen row");
        let [red, green, blue] = cord(AUTUMN);
        assert_eq!(paper.accent, [red, green, blue, WASH_OPACITY]);
    }
}

#[test]
fn the_question_unrolls_from_under_its_rod_and_every_letter_stays_on_its_paper() {
    let layout = layout();
    let open = question(Answer::Yes);
    let half = QuestionView { unrolled: 0.5, ..open };
    let [half, open] = [half, open].map(|view| draw_question(&layout, &settled(WINTER), &view));
    assert!(half.reveal.height < open.reveal.height, "the roller is still on its way down");
    let paper = shape(&layout, &open.behind[1]);
    for letter in &open.letters {
        let [x, y] = letter.origin;
        assert!(x > paper.x && x < paper.x + paper.width && y > paper.y && y < paper.y + paper.height);
    }
    assert!(open.reveal.height > paper.y + paper.height, "fully open, nothing is cut");
}

#[test]
fn on_a_phone_held_upright_the_question_has_the_cells_of_the_menu_and_a_touch_lands_on_its_rows() {
    for layout in [layout(), Layout::new(390 * 3, 844 * 3)] {
        let drawing = draw_question(&layout, &settled(SPRING), &question(Answer::No));
        let paper = shape(&layout, &drawing.behind[1]);
        let cell = menu_layout(&layout, Plan::PLAIN).cell;
        assert!(close(paper.width, 2.0 * QuestionView::PAPER.half_width * cell));
        let heart = drawing.painted[5].from;
        let (x, y) = question_point(&layout, heart[0], heart[1]);
        assert!(close(x, QuestionView::MARKER_X) && (y - Answer::No.y()).abs() < 0.05, "{x} {y}");
    }
}

#[test]
fn the_sign_of_the_pause_says_what_happened_and_how_to_resume_inside_its_paper() {
    let layout = layout();
    for resume in [hirahira_game::Resume::Key("P"), hirahira_game::Resume::Tap] {
        let drawing = draw_pause(&layout, &settled(SPRING), &PauseView { unrolled: 1.0, resume });
        let title = line_at(&drawing, baseline(&layout, PauseView::TITLE_Y, TITLE_SIZE));
        assert_eq!(text_of(&title), "Paused");
        let how = line_at(&drawing, baseline(&layout, PauseView::RESUME_Y, QUESTION_SIZE));
        assert_eq!(text_of(&how), resume.words().replace(' ', ""));
        assert!(title.iter().chain(&how).all(|(_, opacity)| close(*opacity, TEXT_FULL)), "in full ink");
        let half = PauseView::PAPER.half_width * layout.cell;
        for (_, letter) in written(&drawing) {
            assert!((letter.origin[0] - 600.0).abs() < half - 0.3 * layout.cell, "{resume:?}");
        }
        assert!(drawing.sprites.is_empty() && drawing.painted.is_empty());
    }
}

#[test]
fn inside_the_insets_the_scrolls_are_centred_in_what_is_free_and_a_touch_lands_on_them() {
    let insets = hirahira_game::Insets { left: 0.0, top: 186.0, right: 0.0, bottom: 102.0 };
    let layout = Layout::within(1206, 2622, insets);
    let middle = (603.0, 186.0 + (2622.0 - 186.0 - 102.0) / 2.0);
    let resume = hirahira_game::Resume::Tap;
    let sign = draw_pause(&layout, &settled(SPRING), &PauseView { unrolled: 1.0, resume });
    for drawing in [draw(&layout, &settled(SPRING), &view(&[])), sign] {
        let paper = shape(&layout, &drawing.behind[1]);
        assert!(close(paper.x + paper.width / 2.0, middle.0), "{paper:?}");
        assert!(close(paper.y + paper.height / 2.0, middle.1), "{paper:?}");
        assert!(paper.y > insets.top && paper.y + paper.height < 2622.0 - insets.bottom, "{paper:?}");
    }
    let (x, y) = question_point(&layout, middle.0, middle.1);
    assert!(close(x, 0.0) && close(y, 0.0), "the middle of the paper: {x} {y}");
}
