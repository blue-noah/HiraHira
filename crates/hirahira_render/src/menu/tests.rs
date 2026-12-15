#![allow(clippy::float_cmp, reason = "i valori attesi sono calcolati con le stesse operazioni")]

use core::time::Duration;

use hirahira_game::{Menu, Press, Row, Settings};
use hirahira_garden::Season;

use super::*;
use crate::font::GLYPHS;
use crate::ink::Stroke;
use crate::text::Line;

/// Le stagioni del giardino giapponese.
const SPRING: Season = japan(0);
const SUMMER: Season = japan(1);
const AUTUMN: Season = japan(2);
const WINTER: Season = japan(3);

/// La stagione `index` del giardino giapponese.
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
    let drawing = draw(&layout(), &settled(SPRING), &view(&[]));
    assert_eq!(kinds(&drawing.behind), [Kind::Silk, Kind::Paper, Kind::Niche, Kind::Niche]);
    assert_eq!(kinds(&drawing.front), [Kind::Rod, Kind::Rod, Kind::Knob, Kind::Knob]);
    assert!(drawing.cords.iter().all(|mark| mark.stroke == Stroke::Cord));
    assert!(drawing.cords.iter().any(|mark| mark.to[1] < 0.0), "appeso a un chiodo sopra la finestra");
}

#[test]
fn the_paper_hangs_in_the_middle_of_the_window_inside_the_silk() {
    let layout = layout();
    let drawing = draw(&layout, &settled(SUMMER), &view(&[]));
    let (silk, paper) = (drawing.behind[0], shape(&layout, &drawing.behind[1]));
    assert!(close(paper.x + paper.width / 2.0, 600.0) && close(paper.y + paper.height / 2.0, 400.0));
    assert!(close(paper.width, 2.0 * Plan::PLAIN.paper().half_width * layout.cell));
    assert!(close(paper.height, 2.0 * Plan::PLAIN.paper().half_height * layout.cell));
    assert_eq!(silk.shape[2..], [paper.width / 2.0, paper.height / 2.0], "il buco della seta è la carta");
    let outer = shape(&layout, &silk);
    assert!(outer.x < paper.x && outer.y < paper.y && outer.width > paper.width);
    assert!(outer.y > 0.0 && outer.y + outer.height < layout.window.height, "sta nella finestra");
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
    assert!(close(paper.extra[0], -band.y * layout.cell), "verso il basso dal centro della carta");
    assert!(close(paper.extra[1], WASH_SHARE * band.half_height * layout.cell));
    assert!(paper.extra[1] < band.half_height * layout.cell, "più bassa della riga");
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
    assert!(close(clip.y, fall.y) && close(clip.height, fall.height), "sopra e sotto, la sua colonna");
    assert!(clip.x == drawing.reveal.x && clip.width == drawing.reveal.width, "ai lati, niente");
    let column = shape(&layout, &drawing.behind[3]);
    for ((position, sprite, clip), expected) in drawing.sprites[7..].iter().zip(open.pair) {
        assert_eq!(*sprite, expected);
        assert_eq!(*position, at(expected.x, expected.y));
        assert!(close(clip.y, column.y) && close(clip.height, column.height) && close(clip.x, column.x));
    }
    let rolled = draw(&layout, &settled(SPRING), &MenuView { unrolled: 0.2, ..open });
    assert_eq!(rolled.sprites[8].2.height, 0.0, "finché il rullo non arriva alla colonna non si vede");
}

#[test]
fn as_many_leaves_as_the_pace_are_green_the_others_barely_there() {
    let layout = layout();
    let drawing = draw(&layout, &settled(SPRING), &view(&[]));
    let leaves = &drawing.painted[1..6];
    assert!(drawing.painted[0].body == BARK, "prima il rametto");
    let lit: Vec<bool> = leaves.iter().map(|leaf| leaf.body == LEAF_GREEN).collect();
    assert_eq!(lit, [true, true, true, false, false], "la velocità di sempre ha tre foglie");
    assert!(leaves[0].opacity > leaves[4].opacity);
    assert_eq!(leaves[4].body, SHADE);
    for leaf in leaves {
        assert_eq!(leaf.grain, LEAF_GRAIN);
        let length = (leaf.to[0] - leaf.from[0]).hypot(leaf.to[1] - leaf.from[1]);
        assert!(close(length, MenuView::LEAF_LENGTH * layout.cell));
    }
}

/// I tratti dell'uccellino: dopo il rametto, le foglie, il ramo con i rametti e le gemme.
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
    assert!(branch[0].width > branch[1].width, "il ramo è più grosso dei rametti");
}

#[test]
fn an_awake_bird_opens_its_eye_and_sings_while_a_sleeping_one_hides_its_head_under_the_moon() {
    let layout = layout();
    let awake = view(&[]);
    let asleep = view(&[Press::Up, Press::Up, Press::Left]);
    let [open, closed] = [&awake, &asleep].map(|view| draw(&layout, &settled(AUTUMN), view));
    let [open, closed] = [bird(&open), bird(&closed)];
    assert_eq!(open.len(), closed.len(), "gli stessi tratti, accesi o spenti");
    let opacity = |marks: &[Mark], colour: [f32; 3]| -> f32 {
        marks.iter().filter(|mark| mark.body == colour).map(|mark| mark.opacity).sum()
    };
    assert!(opacity(open, MOON) < 1e-3 && opacity(closed, MOON) > 1.0, "la luna sorge su chi dorme");
    let ring = |marks: &[Mark]| marks.iter().filter(|mark| mark.body == EYE_RING).count();
    assert_eq!(ring(open), ARC_PIECES as usize, "l'anello bianco del mejiro");
    assert_eq!(ring(closed), ARC_PIECES as usize);
    assert!(
        opacity(open, EYE_RING) > 1.0 && opacity(closed, EYE_RING) < 0.05,
        "nel sonno l'occhio è nascosto"
    );
    assert!(opacity(open, INK) > opacity(closed, INK), "occhio, becco e canto si spengono nel sonno");
    // Sveglio è verde oliva; addormentato le stesse piume sono più grigie, in una palla.
    assert!(opacity(open, OLIVE) > 1.0 && opacity(closed, OLIVE) < 0.05);
    let olive_grey = mix(OLIVE, SLEEP_GREY, SLEEP_GREYING);
    assert!(opacity(closed, olive_grey) > 1.0 && opacity(open, olive_grey) < 0.05, "dormendo si fa grigio");
    let ball: Vec<&Mark> = closed
        .iter()
        .filter(|mark| mark.body == olive_grey && mark.stroke == Stroke::Cord && mark.opacity > 0.5)
        .collect();
    let widest = ball.iter().map(|mark| mark.width).fold(0.0, f32::max);
    assert!(widest > 0.5 * BIRD_SCALE * layout.cell, "una palla di piume larga mezza cella");
    for mark in ball.iter().filter(|mark| mark.width == widest) {
        let length = (mark.to[0] - mark.from[0]).hypot(mark.to[1] - mark.from[1]);
        assert!((length - mark.width).abs() < 1e-3, "tonda: lunga quanto è larga");
    }
    let moon: Vec<&Mark> = closed.iter().filter(|mark| mark.body == MOON).collect();
    assert_eq!(moon.len(), usize::from(MOON_PIECES) * ARC_PIECES as usize);
    let widest = moon.iter().map(|mark| mark.width).fold(0.0, f32::max);
    assert!(moon[0].width < widest, "la falce si assottiglia alle punte");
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
        assert!(reach < 0.1 * layout.cell, "ogni petalo finisce al cuore del fiorellino");
    }
    assert!(close(flower[5].from[0], centre[0]), "il bottone d'oro sta al centro");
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
    // Un iPhone in verticale: 390 × 844 punti, 3 pixel per punto.
    let layout = Layout::new(390 * 3, 844 * 3);
    assert!(layout.is_stacked());
    let grown = menu_layout(&layout, Plan::PLAIN);
    assert!(grown.cell > 1.15 * layout.cell, "più grande delle celle del campo");
    let drawing = draw(&layout, &settled(SPRING), &view(&[]));
    let window = layout.window;
    let paper = shape(&layout, &drawing.behind[1]);
    let centre = [paper.x + paper.width / 2.0, paper.y + paper.height / 2.0];
    assert!(close(centre[0], window.width / 2.0) && close(centre[1], window.height / 2.0), "al centro");
    let outer = shape(&layout, &drawing.behind[0]);
    assert!(outer.width < NARROW_SHARE * window.width, "ci sta, con un margine ai lati");
    assert!(outer.width > 0.75 * window.width, "e prende quasi tutta la larghezza");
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
    let sheet = Sheet::new(&layout, &view(&[]));
    let marks = sheet.disk([0.0, 0.0], 0.5, (MOON, 0.7));
    assert_eq!(marks.len(), 2);
    let centre = sheet.at(0.0, 0.0);
    for mark in &marks {
        assert_eq!((mark.stroke, mark.body, mark.opacity), (Stroke::Cord, MOON, 0.7));
        assert!(close(mark.width, layout.cell), "largo quanto il diametro");
        let middle = [f32::midpoint(mark.from[0], mark.to[0]), f32::midpoint(mark.from[1], mark.to[1])];
        assert!(close(middle[0], centre[0]) && close(middle[1], centre[1]));
        let length = (mark.to[0] - mark.from[0]).hypot(mark.to[1] - mark.from[1]);
        assert!(close(length, layout.cell), "lungo quanto è largo");
    }
    let turn = |mark: &Mark| (mark.to[1] - mark.from[1]).atan2(mark.to[0] - mark.from[0]);
    assert!(close(turn(&marks[1]) - turn(&marks[0]), PI / 4.0));
}

/// Le lettere che il menu scrive, con il carattere di ognuna.
fn written(drawing: &Drawing) -> Vec<(char, Letter)> {
    drawing.letters.iter().map(|letter| (GLYPHS[letter.glyph].code, *letter)).collect()
}

/// Il testo scritto sulla linea di base `y`, da sinistra a destra, con l'opacità di ogni lettera: i
/// segni ‹ ›, un po' più grandi, hanno la linea di base appena più in basso.
fn line_at(drawing: &Drawing, y: f32) -> Vec<(char, f32)> {
    let mut letters: Vec<(char, Letter)> =
        written(drawing).into_iter().filter(|(_, letter)| (letter.origin[1] - y).abs() < 4.0).collect();
    letters.sort_by(|left, right| left.1.origin[0].total_cmp(&right.1.origin[0]));
    letters.into_iter().map(|(code, letter)| (code, letter.opacity)).collect()
}

fn text_of(letters: &[(char, f32)]) -> String {
    letters.iter().map(|(code, _)| code).collect()
}

/// La linea di base, in pixel, di una riga di testo alto `size` celle centrata su `y` della carta.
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
    assert!(close(title[0].origin[0], 600.0 - width / 2.0), "centrato");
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
    assert!(close(first('B').origin[0], 600.0 + MenuView::LABEL_X * layout.cell), "il nome comincia lì");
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
    assert!(drawing.letters.iter().all(|letter| letter.colour == INK), "inchiostro");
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
    assert_eq!(signs.len(), 2, "solo attorno al valore della riga scelta");
    assert!(close(signs[0].1, SIGN_OPEN), "meno di sei si può");
    assert!(close(signs[1].1, SIGN_SHUT), "più di sei no");
    let play = draw(&layout, &settled(SPRING), &view(&[]));
    assert!(written(&play).iter().all(|(code, _)| code.is_ascii()), "\"Play\" non ha valore né segni");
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

/// La distanza in pixel tra un punto e un riquadro: zero se ci sta dentro.
fn distance([x, y]: [f32; 2], rect: Rect) -> f32 {
    let dx = (rect.x - x).max(x - rect.x - rect.width).max(0.0);
    let dy = (rect.y - y).max(y - rect.y - rect.height).max(0.0);
    dx.hypot(dy)
}

/// Quanto l'inchiostro di un tratto resta lontano da un riquadro, in pixel: la sua forma va da
/// `from` a `to` lungo il tratto e per `width` di traverso. Conta il contorno e la linea di mezzo,
/// perché anche un riquadro tutto dentro la forma la tocca.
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

/// Il riquadro in pixel dell'inchiostro di una lettera, dai punti del suo contorno.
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
        // Un po' d'aria tra l'inchiostro delle parole e quello delle immagini.
        let air = 0.06 * cell;
        // In più momenti: le foglie ondeggiano, l'uccellino respira, il petalo e la coppia cadono.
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
            let drawing = draw(&layout, &settled(WINTER), &menu.view().expect("il menu si vede"));
            let words: Vec<Rect> = drawing.letters.iter().filter_map(letter_box).collect();
            for mark in drawing.painted.iter().filter(|mark| mark.opacity > 0.02) {
                for word in &words {
                    if gap(mark, *word) <= air {
                        touching.push(format!("{presses:?}: {mark:?} tocca {word:?}"));
                    }
                }
            }
            let mut pictures: Vec<Rect> = drawing
                .sprites
                .iter()
                .map(|([x, y], sprite, clip)| {
                    // Lo sprite, tagliato dove lo taglia il disegno.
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
                        touching.push(format!("{presses:?}: {picture:?} tocca {word:?}"));
                    }
                }
            }
        }
    }
    assert!(touching.is_empty(), "{}", touching.join("\n"));
}

// --- L'atlante, con un catalogo di prova di due arene --------------------------------------------

/// Un'arena di prova nel Mediterraneo, con le stagioni del giardino giapponese.
const MEDITERRANEAN: hirahira_garden::Arena = hirahira_garden::Arena {
    key: "test-mediterranean",
    name: "Sicily",
    place: hirahira_garden::Place { longitude: 14.0, latitude: 37.5 },
    ..hirahira_garden::JAPANESE_GARDEN
};
const TWO: &[hirahira_garden::Arena] = &[hirahira_garden::JAPANESE_GARDEN, MEDITERRANEAN];

/// Il menu tra due arene, srotolato e fermo.
fn atlas_view(settings: Settings) -> MenuView {
    let mut menu = Menu::with_arenas(settings, TWO);
    for _ in 0..60 {
        menu.advance(Duration::from_millis(50));
    }
    menu.view().expect("il menu si vede")
}

/// I puntini della terra dell'atlante.
fn land() -> usize {
    LAND.iter().map(|row| row.bytes().filter(|cell| *cell == b'#').count()).sum()
}

#[test]
fn the_land_of_the_atlas_covers_the_world_from_the_arctic_to_the_southern_ocean_in_five_degrees() {
    // 135 gradi di latitudine e 360 di longitudine, a celle di 5 gradi.
    assert_eq!(
        (Atlas::NORTH - Atlas::SOUTH, Atlas::EAST - Atlas::WEST),
        (27.0 * LAND_STEP, 72.0 * LAND_STEP)
    );
    assert_eq!(LAND.len(), 27);
    assert!(LAND.iter().all(|row| row.len() == 72));
    assert!(LAND.iter().all(|row| row.bytes().all(|cell| cell == b'#' || cell == b'.')));
    let share = land() * 100 / (27 * 72);
    assert!((25..45).contains(&share), "più mare che terra: {share}%");
    // Kyoto, a 35° nord e 135,8° est, è sulla terra; il Pacifico all'equatore, a 150° ovest, no.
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
    assert_eq!(tiny(&plain), 0, "niente puntini di terra");
    assert_eq!(tiny(&atlas), 2 * land(), "un tondo, di due segni, per ogni cella di terra");
}

#[test]
fn the_atlas_lights_the_chosen_arena_as_a_little_flower_of_the_cord_colour() {
    let layout = layout();
    let view = atlas_view(Settings::default());
    let drawing = draw(&layout, &settled(WINTER), &view);
    let dots = &view.atlas.as_ref().unwrap().dots;
    let sheet = Sheet::new(&layout, &view);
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
    assert_eq!(flower(&dots[0]), 5, "il Giappone, scelto, è un fiorellino di cinque petali");
    assert_eq!(ink(&dots[0]), 0);
    assert_eq!(flower(&dots[1]), 0, "il Mediterraneo è un punto d'inchiostro");
    assert_eq!(ink(&dots[1]), 2, "un tondo di due segni");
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
    // Su un telefono in verticale la carta più alta ci sta ancora, con le stesse celle; su uno
    // schermo basso e stretto le celle si fanno più piccole perché ci stia.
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
fn every_arena_name_fits_between_the_signs_of_its_value() {
    let room = (MenuView::MORE_X - MenuView::LESS_X) - Line::new("\u{203a}", 0.0).width * SIGN_SIZE;
    for arena in hirahira_garden::ARENAS.iter().chain(TWO) {
        let width = Line::new(arena.name, 0.0).width * TEXT_SIZE;
        assert!(width < room, "{}: {width} su {room}", arena.name);
    }
}
