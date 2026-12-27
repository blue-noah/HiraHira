//! The menu hung in front of the game (plan `seasonal-blossoms.md`, section 6): a second scroll
//! with the silk, the rod, the roller and the cord of the field (ADR 0016), and in place of the
//! field a washi paper written in ink and painted with a brush.
//!
//! The menu says what to show ([`MenuView`], in cells from the centre of the paper with y
//! upwards); here it is decided where it sits in the window and how it is painted: the title, the
//! names and the values with EB Garamond letters (ADR 0021), blossoms and petals with their rigs,
//! leaves, branch and little bird with brush strokes, the marker of the chosen row with the
//! divider's little seasonal flower. The text of the chosen row is full, that of the others faded,
//! and only there does the value have the ‹ › signs at its sides. The chosen row also has a faintly
//! tinted wash in the paper, drawn by the shader.
//!
//! The scroll unrolls from the top: whoever draws clips the silk, the paper and what is on it at
//! the height of the roller, which descends.
//!
//! The menu cells are those of the field; on a phone in portrait, where the field has small cells,
//! they grow until the scroll takes almost the whole width. [`paper_point`] goes the opposite way,
//! for touches.
//!
//! With more arenas the paper also has the atlas (ADR 0022): the continents are a texture of faint
//! ink dots, with no flags or borders, and every arena is a dot; the chosen one is a little flower
//! in the colour of the cord, like the marker of the chosen row.
//!
//! The question before quitting (ADR 0026) is a smaller scroll of the same kind, hung in front of
//! the game or of the menu: the question at the top, and the "Yes" and "No" rows with the marker and
//! the wash of the menu's rows. The tables of the high scores (ADR 0027, [`crate::scores`]) are
//! written on a paper as large as the menu's.

use core::f32::consts::{PI, TAU};

use hirahira_game::{
    Answer, Area, Atlas, Background, Bird, Leaf, MenuView, PauseView, QuestionView, Sheet as Plan, Sprite,
};

use crate::blend::{between, multiply};
use crate::font::{CAP_HEIGHT, UNITS_PER_EM};
use crate::ink::{self, Mark};
use crate::layout::{Layout, Rect};
use crate::mount::{self, Brush, Colours, INK, Kind, Ornament, ROLLER_HEIGHT, ROLLER_TOP, SMALL_PAD, with};
use crate::text::{self, Align, Ink as Lettering, Letter};

/// Everything the menu draws in a frame, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// The unrolled part, in pixels: the silk, the paper and what is on it are clipped here.
    pub reveal: Rect,
    /// The silk, the paper and the two recessed columns, to clip with `reveal`.
    pub behind: Vec<Ornament>,
    /// The branch, the leaves, the little bird and the marker of the chosen row, to clip with `reveal`.
    pub painted: Vec<Mark>,
    /// The title, the names, the values and the ‹ › signs, to clip with `reveal`.
    pub letters: Vec<Letter>,
    /// The blossoms, the petal and the pair: where the centre is in pixels, the sprite and where to
    /// clip it.
    pub sprites: Vec<([f32; 2], Sprite, Rect)>,
    /// The rod, the roller and the knobs, above everything else.
    pub front: Vec<Ornament>,
    /// The cord the scroll hangs from.
    pub cords: Vec<Mark>,
}

impl Drawing {
    /// The hanging scroll of `sheet`, empty: the silk around the paper `paper`, with the wash at
    /// `wash`; the rod, the roller and the knobs; the cord. The menu, the question and the scores
    /// write and paint on it.
    pub(crate) fn scroll(
        layout: &Layout,
        sheet: &Sheet,
        colours: &Colours,
        (paper, wash): (Area, Area),
    ) -> Self {
        let cell = layout.cell;
        let paper_rect = sheet.rect(paper);
        let [silk, rod, roller, left, right] = mount::scroll(layout, colours, paper_rect, sheet.roller);
        let outer = mount::around(paper_rect, cell);
        Self {
            reveal: sheet.reveal,
            behind: vec![silk, sheet.paper(layout, colours, paper, wash)],
            painted: Vec::new(),
            letters: Vec::new(),
            sprites: Vec::new(),
            front: vec![rod, roller, left, right],
            cords: mount::hanging_cord(layout, outer, -mount::CORD_TOP * cell, colours.cord).collect(),
        }
    }
}

/// The paper: warm ivory, almost opaque. It takes the season's light like the wood.
const PAPER: [f32; 3] = [0.95, 0.92, 0.85];
const PAPER_OPACITY: f32 = 0.97;
/// The wash of the chosen row: the colour of the cord, barely hinted, a little less tall than the
/// row.
const WASH_OPACITY: f32 = 0.13;
const WASH_SHARE: f32 = 0.8;
/// The text: how tall an em is, in cells; how full the ink is in the chosen row and in the
/// others.
pub(crate) const TEXT_SIZE: f32 = 0.46;
pub(crate) const TEXT_FULL: f32 = 0.92;
pub(crate) const TEXT_FADED: f32 = 0.4;
/// The ‹ › signs of the chosen row, a little larger than the text: full where the value can still
/// change, barely hinted at the end of the scale.
pub(crate) const SIGN_SIZE: f32 = 0.54;
pub(crate) const SIGN_OPEN: f32 = 0.85;
const SIGN_SHUT: f32 = 0.18;
/// The title: larger, with the letters slightly spaced out, faint.
pub(crate) const TITLE_SIZE: f32 = 0.64;
pub(crate) const TITLE_TRACKING: f32 = 0.06;
pub(crate) const TITLE_OPACITY: f32 = 0.5;
/// The question: as large as the menu's text, a little larger, in full ink.
const QUESTION_SIZE: f32 = 0.54;
/// The columns recessed into the paper: the paper in shade.
const SHADE: [f32; 3] = [0.7, 0.64, 0.55];
const SHADE_OPACITY: f32 = 0.42;
const COLUMN_RADIUS: f32 = 0.16;
/// The leaves: long and wide, in cells; green when lit, barely hinted when unlit.
const LEAF_WIDTH: f32 = 0.15;
/// The leaves have fewer brush strokes than the ink: they must not look striped.
const LEAF_GRAIN: f32 = 0.25;
const LEAF_GREEN: [f32; 3] = [0.38, 0.55, 0.27];
const LEAF_DARK: [f32; 3] = [0.15, 0.29, 0.13];
const LEAF_OPACITY: (f32, f32) = (0.4, 0.92);
/// The wood of the branch and the twigs.
const BARK: [f32; 3] = [0.33, 0.24, 0.17];
const BARK_DARK: [f32; 3] = [0.14, 0.1, 0.07];
/// The little bird is a mejiro: olive green, a light breast, the white ring around the eye.
const OLIVE: [f32; 3] = [0.57, 0.61, 0.27];
const OLIVE_DARK: [f32; 3] = [0.29, 0.33, 0.12];
const WING: [f32; 3] = [0.43, 0.48, 0.2];
const BELLY: [f32; 3] = [0.93, 0.89, 0.75];
const BELLY_DARK: [f32; 3] = [0.74, 0.69, 0.53];
const EYE_RING: [f32; 3] = [0.98, 0.97, 0.93];
/// Asleep, the mejiro turns greyer, like a ball of feathers in the evening.
const SLEEP_GREY: [f32; 3] = [0.52, 0.53, 0.5];
const SLEEP_GREYING: f32 = 0.55;
/// The song: how dark it is at its loudest point.
const SONG_OPACITY: f32 = 0.55;
/// How large the little bird is relative to the measures of the drawing.
const BIRD_SCALE: f32 = 1.3;
/// The sleeper's moon: light gold, faint.
const MOON: [f32; 3] = [0.86, 0.74, 0.45];
const MOON_OPACITY: f32 = 0.8;
/// The crescent: from where to where it turns, in radians clockwise on the screen, and in how many
/// pieces.
const MOON_ARC: (f32, f32) = (-0.4 * PI, 0.6 * PI);
const MOON_PIECES: u8 = 8;
/// The cord pieces of an arc.
const ARC_PIECES: u16 = 10;
/// The little flower that marks the chosen row, larger than the divider's.
pub(crate) const MARKER_SIZE: f32 = 1.35;

/// How wide the menu scroll is, in cells, with the roller and the knobs; and how tall it is, with
/// the rod and the cord, when the paper has no atlas.
const SCROLL_COLUMNS: f32 = 6.8;
const SCROLL_ROWS: f32 = 10.4;
/// The atlas: the land dots, faint; the dot of an arena, in ink; the little flower of the chosen
/// arena.
const LAND_DOT: f32 = 0.017;
const LAND_OPACITY: f32 = 0.4;
const ARENA_DOT: f32 = 0.055;
const ARENA_OPACITY: f32 = 0.75;
const ARENA_FLOWER: f32 = 1.05;
/// The land of the atlas, in cells of 5 degrees: from 180° west to 180° east, from 75° north to
/// 60° south. Drawn by hand from the coasts, stylised: the continents are recognisable, not the
/// countries.
const LAND: [&str; 27] = [
    "....####...###########..########...............#.##.#######.###..####.##",
    "########################.#########....##################################",
    "##.##############...###...##...###...###################################",
    "...##############...####..........##.###########################...##...",
    "..........###############.........###############################..##...",
    "...........###############.........##############################.......",
    "...........############...........########.####################.#.......",
    "...........##########.............############.#################........",
    "............########..............###########################.##........",
    ".............####..#.............############################...........",
    "..............###..##...........################.###########............",
    "...............####..##.........###############...###..###..#...........",
    ".................###.###........##############.....#...###..#...........",
    "...................#######.......#############......#..###..#...........",
    "....................######............#######..........##.###...........",
    "....................#########.........######............#####.####......",
    "....................#########.........######.............##.....##......",
    "....................#########.........######.#................###.......",
    ".....................#######..........######.#..............######......",
    "......................######..........#####.##.............########.....",
    "......................#####............####...............#########.....",
    ".....................#####.............###.................##..####.....",
    ".....................####.......................................##....##",
    ".....................###.........................................#...##.",
    ".....................##..............................................#..",
    ".....................####...............................................",
    "........................................................................",
];
/// The side of a land cell, in degrees.
const LAND_STEP: f32 = 5.0;
/// On a phone in portrait the scroll takes up to this share of the window.
const NARROW_SHARE: f32 = 0.9;

/// The layout with the menu cells: those of the field, or larger when the tablet sits above the
/// field and the scroll, with the field's cells, would leave a lot of empty space at the sides. The
/// paper `plan` is taller if it has the atlas.
pub(crate) fn menu_layout(layout: &Layout, plan: Plan) -> Layout {
    if !layout.is_stacked() {
        return *layout;
    }
    let window = layout.clear;
    // The atlas lengthens the paper, and the scroll, above and below.
    let rows = SCROLL_ROWS + 2.0 * (plan.paper().half_height - Plan::PLAIN.paper().half_height);
    let fits = (window.width * NARROW_SHARE / SCROLL_COLUMNS).min(window.height * NARROW_SHARE / rows);
    Layout { cell: layout.cell.max(fits), ..*layout }
}

/// The layout with the cells of the question: those of the menu without the atlas.
pub(crate) fn question_layout(layout: &Layout) -> Layout {
    menu_layout(layout, Plan::PLAIN)
}

/// The point of the menu paper `plan`, in cells from its centre with y upwards, that lies at the
/// pixel (x, y) of the window of `layout`: where the menu receives a touch.
#[must_use]
pub fn paper_point(layout: &Layout, plan: Plan, x: f32, y: f32) -> (f32, f32) {
    let layout = menu_layout(layout, plan);
    let [centre_x, centre_y] = Sheet::centre(&layout);
    ((x - centre_x) / layout.cell, (centre_y - y) / layout.cell)
}

/// The point of the paper of the question, in cells from its centre with y upwards, that lies at the
/// pixel (x, y) of the window of `layout`: where the question receives a touch or a click.
#[must_use]
pub fn question_point(layout: &Layout, x: f32, y: f32) -> (f32, f32) {
    paper_point(layout, Plan::PLAIN, x, y)
}

/// What the question `view` draws in the window of `layout`, with the season's colours: the small
/// scroll with its paper, the question, the two rows and the marker of the chosen one. No sprites.
#[must_use]
pub fn draw_question(layout: &Layout, background: &Background, view: &QuestionView) -> Drawing {
    let layout = &question_layout(layout);
    let sheet = Sheet::new(layout, QuestionView::PAPER, view.unrolled);
    let colours = Colours::of(background);
    let cell = layout.cell;
    let mut brush = Brush::default();
    let painted = mount::little_flower(
        &mut brush,
        sheet.at(QuestionView::MARKER_X, view.chosen),
        MARKER_SIZE * cell,
        colours.cord,
    )
    .to_vec();
    let ink = |size: f32, opacity: f32| Lettering { size: size * cell, tracking: 0.0, colour: INK, opacity };
    let mut letters = text::write(
        QuestionView::TITLE,
        sheet.baseline(0.0, QuestionView::TITLE_Y, QUESTION_SIZE),
        Align::Centre,
        ink(QUESTION_SIZE, TEXT_FULL),
    );
    for answer in Answer::ALL {
        let focus = view.focus[answer.index()].clamp(0.0, 1.0);
        letters.extend(text::write(
            answer.label(),
            sheet.baseline(QuestionView::LABEL_X, answer.y(), TEXT_SIZE),
            Align::Start,
            ink(TEXT_SIZE, between((TEXT_FADED, TEXT_FULL), focus)),
        ));
    }
    Drawing {
        painted,
        letters,
        ..Drawing::scroll(layout, &sheet, &colours, (QuestionView::PAPER, view.wash))
    }
}

/// What the sign of the pause `view` draws in the window of `layout`, with the season's colours: the
/// small scroll with its paper, that the game is paused and how to resume. No sprites.
#[must_use]
pub fn draw_pause(layout: &Layout, background: &Background, view: &PauseView) -> Drawing {
    let layout = &question_layout(layout);
    let sheet = Sheet::new(layout, PauseView::PAPER, view.unrolled);
    let colours = Colours::of(background);
    let ink =
        |size: f32| Lettering { size: size * layout.cell, tracking: 0.0, colour: INK, opacity: TEXT_FULL };
    let line = |words: &str, y: f32, size: f32| {
        text::write(words, sheet.baseline(0.0, y, size), Align::Centre, ink(size))
    };
    let mut letters = line(PauseView::TITLE, PauseView::TITLE_Y, TITLE_SIZE);
    letters.extend(line(&view.resume.words(), PauseView::RESUME_Y, QUESTION_SIZE));
    // The wash marks what to do, as it marks the chosen row of the menu.
    let wash = Area { y: PauseView::RESUME_Y, half_height: 0.45, ..PauseView::PAPER };
    Drawing { letters, ..Drawing::scroll(layout, &sheet, &colours, (PauseView::PAPER, wash)) }
}

/// What the menu `view` draws in the window of `layout`, with the season's colours.
#[must_use]
pub fn draw(layout: &Layout, background: &Background, view: &MenuView) -> Drawing {
    let layout = &menu_layout(layout, view.sheet);
    let sheet = Sheet::new(layout, view.sheet.paper(), view.unrolled);
    let colours = Colours::of(background);
    let cell = layout.cell;
    let plan = view.sheet;
    let mut scroll = Drawing::scroll(layout, &sheet, &colours, (plan.paper(), view.wash));
    for column in [plan.pace_column(), plan.play_column()] {
        let mut niche = Ornament::new(layout, Kind::Niche, sheet.rect(column), SMALL_PAD * cell);
        niche.shape[2] = COLUMN_RADIUS * cell;
        niche.colour = with(multiply(SHADE, colours.tint), SHADE_OPACITY);
        scroll.behind.push(niche);
    }

    let mut brush = Brush::default();
    let mut painted = sheet.leaves(&mut brush, &view.leaves);
    painted.extend(sheet.branch(&mut brush, view.bird, colours.cord));
    painted.extend(sheet.bird(&mut brush, view.bird, MOON));
    if let Some(atlas) = &view.atlas {
        painted.extend(sheet.atlas(&mut brush, atlas, colours.cord));
    }
    painted.extend(mount::little_flower(
        &mut brush,
        sheet.at(MenuView::MARKER_X, view.chosen),
        MARKER_SIZE * cell,
        colours.cord,
    ));

    // The petal and the pair are visible only inside their column, and only where the scroll is open.
    let hollow = |area| {
        let column = sheet.rect(area);
        Rect { height: (sheet.reveal.height - column.y).clamp(0.0, column.height), ..column }
    };
    // The petal sways a little: the column clips it above and below, not at the sides.
    let fall = Rect { x: sheet.reveal.x, width: sheet.reveal.width, ..hollow(plan.pace_column()) };
    let mut sprites: Vec<([f32; 2], Sprite, Rect)> =
        view.flowers.iter().map(|sprite| (sheet.at(sprite.x, sprite.y), *sprite, sheet.reveal)).collect();
    sprites.push((sheet.at(view.petal.x, view.petal.y), view.petal, fall));
    let column = hollow(plan.play_column());
    sprites.extend(view.pair.iter().map(|sprite| (sheet.at(sprite.x, sprite.y), *sprite, column)));

    Drawing { painted, letters: sheet.words(view), sprites, ..scroll }
}

/// Where the paper sits in the window and how far it is unrolled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sheet {
    /// The centre of the paper, in pixels.
    centre: [f32; 2],
    cell: f32,
    /// The upper edge of the roller, in pixels: it descends while the scroll unrolls.
    pub(crate) roller: f32,
    pub(crate) reveal: Rect,
}

impl Sheet {
    /// The paper at the centre of the window, `unrolled` from 0 to 1; the roller starts from below
    /// the rod and descends to below the paper.
    pub(crate) fn new(layout: &Layout, paper: Area, unrolled: f32) -> Self {
        let window = layout.window;
        let cell = layout.cell;
        let centre = Self::centre(layout);
        let bottom = centre[1] + paper.half_height * cell + ROLLER_TOP * cell;
        let top = mount::around(rect_at(centre, cell, paper), cell).y;
        let roller = top + (bottom - top) * unrolled.clamp(0.0, 1.0);
        let reveal =
            Rect { x: 0.0, y: 0.0, width: window.width, height: roller + ROLLER_HEIGHT * cell / 2.0 };
        Self { centre, cell, roller, reveal }
    }

    /// The centre of the paper: the centre of the window, inside its insets.
    fn centre(layout: &Layout) -> [f32; 2] {
        let clear = layout.clear;
        [clear.x + clear.width / 2.0, clear.y + clear.height / 2.0]
    }

    /// The washi paper `paper`, with the faint wash of the chosen row `wash` in the colour of the
    /// cord.
    pub(crate) fn paper(&self, layout: &Layout, colours: &Colours, paper: Area, wash: Area) -> Ornament {
        let mut ornament = Ornament::new(layout, Kind::Paper, self.rect(paper), 0.0);
        ornament.colour = with(multiply(PAPER, colours.tint), PAPER_OPACITY);
        ornament.accent = with(colours.cord, WASH_OPACITY);
        ornament.extra =
            [(paper.y - wash.y) * self.cell, WASH_SHARE * wash.half_height * self.cell, 0.0, 0.0];
        ornament
    }

    /// The point of the window, in pixels, that corresponds to (x, y) of the paper.
    pub(crate) fn at(&self, x: f32, y: f32) -> [f32; 2] {
        [self.centre[0] + x * self.cell, self.centre[1] - y * self.cell]
    }

    /// The rectangle of the window, in pixels, that corresponds to an area of the paper.
    pub(crate) fn rect(&self, area: Area) -> Rect {
        rect_at(self.centre, self.cell, area)
    }

    /// A stroke from (x, y) to (x, y) of the paper, `width` cells wide, with the body `body`
    /// and the start `dark`.
    fn stroke(&self, brush: &mut Brush, from: [f32; 2], to: [f32; 2], width: f32, colours: Ink) -> Mark {
        let (body, dark, opacity) = colours;
        let mark =
            brush.stroke(self.at(from[0], from[1]), self.at(to[0], to[1]), width * self.cell, body, opacity);
        Mark { dark, ..mark }
    }

    /// The baseline of a line of text `size` cells per em tall, centred vertically on (x, y) of the
    /// paper: halfway up the capitals.
    pub(crate) fn baseline(&self, x: f32, y: f32, size: f32) -> [f32; 2] {
        let [x, y] = self.at(x, y);
        [x, y + CAP_HEIGHT / UNITS_PER_EM / 2.0 * size * self.cell]
    }

    /// The text: the title at the top, faint; for every row the name and the value, full in the
    /// chosen row and faded in the others; around the value of the chosen row the ‹ › signs, barely
    /// hinted where the value is at the end of the scale.
    fn words(&self, view: &MenuView) -> Vec<Letter> {
        let ink = |size: f32, opacity: f32| Lettering {
            size: size * self.cell,
            tracking: 0.0,
            colour: INK,
            opacity,
        };
        let title = Lettering { tracking: TITLE_TRACKING, ..ink(TITLE_SIZE, TITLE_OPACITY) };
        let mut letters = text::write(
            MenuView::TITLE,
            self.baseline(0.0, view.sheet.title_y(), TITLE_SIZE),
            Align::Centre,
            title,
        );
        for &row in view.sheet.rows() {
            let (line, focus) = (view.lines[row.index()], view.focus[row.index()].clamp(0.0, 1.0));
            let y = view.sheet.y(row);
            let words = ink(TEXT_SIZE, between((TEXT_FADED, TEXT_FULL), focus));
            let at = |x: f32| self.baseline(x, y, TEXT_SIZE);
            letters.extend(text::write(line.label, at(MenuView::LABEL_X), Align::Start, words));
            let Some(value) = line.value else { continue };
            letters.extend(text::write(value, at(MenuView::VALUE_X), Align::Centre, words));
            for (sign, x, open) in
                [("\u{2039}", MenuView::LESS_X, line.less), ("\u{203a}", MenuView::MORE_X, line.more)]
            {
                let opacity = focus * if open { SIGN_OPEN } else { SIGN_SHUT };
                if opacity > 0.0 {
                    let place = self.baseline(x, y, SIGN_SIZE);
                    letters.extend(text::write(sign, place, Align::Centre, ink(SIGN_SIZE, opacity)));
                }
            }
        }
        letters
    }

    /// The speed leaves along their twig.
    fn leaves(&self, brush: &mut Brush, leaves: &[Leaf; 5]) -> Vec<Mark> {
        let (first, last) = (leaves[0], leaves[4]);
        let y = f32::midpoint(leaves[0].y, leaves[1].y);
        let mut marks = vec![self.stroke(
            brush,
            [first.x - 0.45, y - 0.02],
            [last.x + 0.55, y + 0.03],
            0.05,
            (BARK, BARK_DARK, 0.8),
        )];
        marks.extend(leaves.iter().map(|leaf| {
            let lit = leaf.lit.clamp(0.0, 1.0);
            let tip = [
                leaf.x + MenuView::LEAF_LENGTH * leaf.angle.cos(),
                leaf.y + MenuView::LEAF_LENGTH * leaf.angle.sin(),
            ];
            let body = mix(SHADE, LEAF_GREEN, lit);
            let dark = mix(SHADE, LEAF_DARK, lit);
            let opacity = LEAF_OPACITY.0 + (LEAF_OPACITY.1 - LEAF_OPACITY.0) * lit;
            let mark = self.stroke(brush, [leaf.x, leaf.y], tip, LEAF_WIDTH, (body, dark, opacity));
            Mark { grain: LEAF_GRAIN, ..mark }
        }));
        marks
    }

    /// The little bird's branch, with two twigs and two buds in the season's colour.
    fn branch(&self, brush: &mut Brush, bird: Bird, bud: [f32; 3]) -> Vec<Mark> {
        let (x, y) = (bird.x, bird.y);
        let bark = (BARK, BARK_DARK, 0.85);
        let twigs =
            [([x + 1.1, y + 0.04], [x + 1.6, y + 0.34]), ([x - 1.15, y - 0.04], [x - 1.55, y - 0.28])];
        let mut marks = vec![self.stroke(brush, [x - 2.15, y - 0.07], [x + 2.0, y + 0.06], 0.09, bark)];
        for (from, to) in twigs {
            marks.push(self.stroke(brush, from, to, 0.05, bark));
        }
        for (_, [tip_x, tip_y]) in twigs {
            marks.push(self.stroke(
                brush,
                [tip_x, tip_y],
                [tip_x + 0.02, tip_y + 0.05],
                0.11,
                (bud, bud, 0.85),
            ));
        }
        marks
    }

    /// The little bird, facing left: legs, tail, body, breast, head, wing, beak and eye. Awake, it
    /// holds its head high, has its eye open and sings now and then. Asleep, it becomes a greyer
    /// ball of feathers, with its head turned under the wing and the tail low, and above it a
    /// crescent moon rises.
    fn bird(&self, brush: &mut Brush, bird: Bird, moon: [f32; 3]) -> Vec<Mark> {
        let (x, y) = (bird.x, bird.y);
        let size = BIRD_SCALE;
        let at = |dx: f32, dy: f32| [x + dx * size, y + dy * size];
        let awake = bird.awake.clamp(0.0, 1.0);
        let asleep = 1.0 - awake;
        let puff = bird.breath;
        let ink = (INK, INK, 0.9);
        // The awake parts are as visible as the bird is awake, the sleeping ones the rest: the
        // change is a slow cross-fade between the two silhouettes.
        let fade = |(body, dark, opacity): Ink, amount: f32| (body, dark, opacity * amount);
        let olive = (OLIVE, OLIVE_DARK, 0.95);
        let wing = (WING, OLIVE_DARK, 0.95);
        let belly = (BELLY, BELLY_DARK, 0.95);
        // The sleeper loses a little of its green.
        let grey = |(body, dark, opacity): Ink| {
            (mix(body, SLEEP_GREY, SLEEP_GREYING), mix(dark, SLEEP_GREY, SLEEP_GREYING), opacity * asleep)
        };
        let mut line = |from: [f32; 2], to: [f32; 2], width: f32, colours: Ink| {
            self.stroke(brush, from, to, width * size, colours)
        };
        let (hx, hy) = (-0.2, 0.45);
        let mut marks = vec![
            line(at(-0.03, 0.1), at(-0.05, -0.02), 0.028, ink),
            line(at(0.07, 0.1), at(0.06, -0.02), 0.028, ink),
            // Awake: slender, the head high in front.
            line(at(0.27, 0.24), at(0.62, 0.15), 0.11, fade(wing, awake)),
            line(at(-0.17, 0.27), at(0.43, 0.2), 0.36 * puff, fade(olive, awake)),
            line(at(-0.13, 0.2), at(0.22, 0.13), 0.2 * puff, fade(belly, awake)),
            line(at(hx + 0.09, hy + 0.01), at(hx - 0.15, hy - 0.02), 0.25, fade(olive, awake)),
            line(at(-0.01, 0.33), at(0.39, 0.24), 0.17, fade(wing, awake)),
            // Asleep: the tail low, and a ball of feathers with the head turned onto the back,
            // hidden under the wing.
            line(at(0.3, 0.17), at(0.6, 0.04), 0.1, grey(wing)),
        ];
        let (body, dark, opacity) = grey(olive);
        // The head stays below the top of the ball, so that the ball does not rise up to the words.
        marks.extend(self.disk(at(0.19, 0.46), 0.14 * size, (mix(body, dark, 0.3), opacity)));
        marks.extend(self.disk(at(0.13, 0.33), 0.26 * size * puff, (body, opacity)));
        let (light, _, _) = grey(belly);
        marks.extend(self.disk(at(0.0, 0.25), 0.14 * size * puff, (light, opacity)));
        marks.push(line(at(-0.04, 0.42), at(0.42, 0.27), 0.2, grey(wing)));
        // The beak tucked into the feathers of the back: its tip pokes out, towards the tail.
        marks.push(line(at(0.22, 0.52), at(0.33, 0.48), 0.04, (dark, dark, 0.9 * asleep)));
        // The beak and the eye are visible only when awake.
        let beak = (INK, INK, 0.9 * awake);
        marks.push(line(at(hx - 0.12, hy - 0.01), at(hx - 0.23, hy - 0.03), 0.045, beak));
        let [ex, ey] = at(hx - 0.04, hy + 0.02);
        marks.extend(self.arc([ex, ey], 0.045 * size, (0.0, TAU), 0.022 * size, (EYE_RING, awake)));
        marks.push(line([ex + 0.013, ey], [ex - 0.013, ey], 0.05, (INK, INK, awake)));

        // The song: three dashes in front of the beak, which come and go.
        let beak = at(hx - 0.23, hy - 0.03);
        for turn in [-0.45_f32, 0.0, 0.45] {
            let (dy, dx) = (PI + turn).sin_cos();
            let from = [beak[0] + 0.12 * size * dx, beak[1] + 0.12 * size * dy];
            let to = [beak[0] + 0.24 * size * dx, beak[1] + 0.24 * size * dy];
            marks.push(self.stroke(brush, from, to, 0.035 * size, (INK, INK, SONG_OPACITY * bird.song)));
        }

        // The sleeper's moon: a thin crescent behind the tail, thicker in the middle.
        let [mx, my] = at(1.1, 0.45);
        let glow = MOON_OPACITY * (1.0 - awake);
        for piece in 0..MOON_PIECES {
            let t = |piece: u8| f32::from(piece) / f32::from(MOON_PIECES);
            let angles = (between(MOON_ARC, t(piece)), between(MOON_ARC, t(piece + 1)));
            let width = 0.07 * (PI * (t(piece) + t(piece + 1)) / 2.0).sin();
            marks.extend(self.arc([mx, my], 0.15, angles, width, (moon, glow)));
        }
        marks
    }

    /// The atlas: the land in faint dots, then an ink dot for every arena, which turns into a little
    /// flower in the colour of the cord the more it is the chosen arena.
    fn atlas(&self, brush: &mut Brush, atlas: &Atlas, cord: [f32; 3]) -> Vec<Mark> {
        let mut marks: Vec<Mark> = LAND
            .iter()
            .zip(0_u8..)
            .flat_map(|(row, index)| {
                let latitude = Atlas::NORTH - (f32::from(index) + 0.5) * LAND_STEP;
                row.bytes().zip(0_u8..).filter(|(cell, _)| *cell == b'#').map(move |(_, column)| {
                    let longitude = Atlas::WEST + (f32::from(column) + 0.5) * LAND_STEP;
                    (longitude, latitude)
                })
            })
            .flat_map(|(longitude, latitude)| {
                let (x, y) = Atlas::at(atlas.area, longitude, latitude);
                self.disk([x, y], LAND_DOT, (SHADE, LAND_OPACITY))
            })
            .collect();
        for dot in &atlas.dots {
            let lit = dot.lit.clamp(0.0, 1.0);
            marks.extend(self.disk([dot.x, dot.y], ARENA_DOT, (INK, ARENA_OPACITY * (1.0 - lit))));
            let flower = mount::little_flower(brush, self.at(dot.x, dot.y), ARENA_FLOWER * self.cell, cord);
            marks.extend(flower.into_iter().map(|mark| Mark { opacity: mark.opacity * lit, ..mark }));
        }
        marks
    }

    /// A filled disc with its centre at (x, y) of the paper and radius in cells. A cord piece as long
    /// as it is wide is a square with very round corners: two, one turned an eighth of a turn on the
    /// other, make a slightly ruffled disc, like feathers.
    fn disk(&self, centre: [f32; 2], radius: f32, (colour, opacity): ([f32; 3], f32)) -> Vec<Mark> {
        let [cx, cy] = self.at(centre[0], centre[1]);
        let radius = radius * self.cell;
        [0.0, PI / 4.0]
            .into_iter()
            .flat_map(|turn: f32| {
                // A cord piece is twice as long as the step between its two points.
                let (dy, dx) = turn.sin_cos();
                let along = move |t: f32| [cx + radius * (t - 0.5) * dx, cy + radius * (t - 0.5) * dy];
                ink::cord(along, 1, 2.0 * radius, colour)
            })
            .map(|mark| Mark { opacity, ..mark })
            .collect()
    }

    /// A thread along a circular arc with its centre at (x, y) of the paper: radius and thickness in
    /// cells, angles in radians clockwise on the screen.
    fn arc(
        &self,
        centre: [f32; 2],
        radius: f32,
        (from, to): (f32, f32),
        width: f32,
        (colour, opacity): ([f32; 3], f32),
    ) -> Vec<Mark> {
        let [cx, cy] = self.at(centre[0], centre[1]);
        let radius = radius * self.cell;
        let pieces = ink::cord(
            |t| {
                let angle = from + (to - from) * t;
                [cx + radius * angle.cos(), cy + radius * angle.sin()]
            },
            ARC_PIECES,
            width * self.cell,
            colour,
        );
        pieces.map(|mark| Mark { opacity, ..mark }).collect()
    }
}

/// The body colour, the start colour and the opacity of a stroke.
type Ink = ([f32; 3], [f32; 3], f32);

/// The area of the paper with its centre at `centre` pixels, in pixels.
fn rect_at(centre: [f32; 2], cell: f32, area: Area) -> Rect {
    Rect {
        x: centre[0] + (area.x - area.half_width) * cell,
        y: centre[1] - (area.y + area.half_height) * cell,
        width: 2.0 * area.half_width * cell,
        height: 2.0 * area.half_height * cell,
    }
}

/// A colour between `from` and `to`: `t` goes from 0 to 1.
fn mix(from: [f32; 3], to: [f32; 3], t: f32) -> [f32; 3] {
    core::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * t)
}

#[cfg(test)]
mod tests;
