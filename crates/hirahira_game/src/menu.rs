//! The menu (plan `seasonal-blossoms.md`, section 6): every row has its name and its value written in
//! English, and below them a picture that illustrates it (ADR 0021). It is used with the keyboard, with
//! the mouse or by touching it.
//!
//! At the top the title; then the rows, from the top:
//!
//! - **Blossoms**: how many blossoms are in play; below, the season's six blossoms, open those in
//!   play and the others closed as buds;
//! - **Pace**: the name of the speed; below, a petal falling along a column, more or less quickly,
//!   and from one to five leaves;
//! - **Garden**: the arena, only when the catalogue has more than one; below, the dotted atlas, with
//!   one dot per arena and the chosen one lit (ADR 0022);
//! - **Ambience**: the ambient sounds on or off; below, a little bird on the branch, which falls
//!   asleep when they are off (ADR 0014);
//! - **Sound**: the sound on or off;
//! - **Statistics**: anonymous statistics on or off, only in the desktop app (ADR 0034);
//! - **Play**: starts or resumes the game; beside it, a pair of blossoms coming down.
//!
//! Here live the choices, the chosen row and the transitions; the menu says what to draw in
//! [`MenuView`], in cells from the centre of the paper with y upwards. Where and how is up to the
//! renderer, which knows nothing about keys; the app wires up the keys, the mouse and the touches and
//! saves the choices (ADR 0013, ADR 0020). A touch, or a click, already arrives in cells of the paper:
//! which row and which word or picture it touches is decided here, with the same measurements the
//! menu uses to say where to draw them.

use core::f32::consts::TAU;
use core::time::Duration;

use hirahira_core::{Rules, Variety};
use hirahira_garden::{ARENAS, Arena};

use crate::motion::{between, ease_out, smoothstep};
use crate::scene::{Bloom, Image, Sprite, Tint};
use crate::session::TICK;
use crate::settings::{Pace, Settings};

/// A menu key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Press {
    /// The row above.
    Up,
    /// The row below.
    Down,
    /// Less: fewer blossoms, slower, the arena further west, the ambience or the sound on or off.
    Left,
    /// More: more blossoms, faster, the arena further east, the ambience or the sound on or off.
    Right,
    /// Enter or space: on the "Play" row it starts, on the ambience or the sound it turns it on or off.
    Confirm,
    /// Esc: goes back to the game.
    Back,
}

/// A menu row, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    /// How many blossoms are in play.
    Blossoms,
    /// How quickly they come down.
    Pace,
    /// The arena: present only if the catalogue has more than one.
    Garden,
    /// The ambient sounds.
    Ambience,
    /// The sound.
    Sound,
    /// Anonymous statistics: present only in the desktop app (ADR 0034).
    Statistics,
    /// Starts or resumes the game.
    Play,
}

impl Row {
    /// All the rows, from the top. With a single arena the [`Row::Garden`] row is not shown, and
    /// the [`Row::Statistics`] row only in the desktop app.
    pub const ALL: [Self; 7] =
        [Self::Blossoms, Self::Pace, Self::Garden, Self::Ambience, Self::Sound, Self::Statistics, Self::Play];

    /// The position of the row in [`Row::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The name of the row, written on the left.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Blossoms => "Blossoms",
            Self::Pace => "Pace",
            Self::Garden => "Garden",
            Self::Ambience => "Ambience",
            Self::Sound => "Sound",
            Self::Statistics => "Statistics",
            Self::Play => "Play",
        }
    }
}

/// A value of one of the rows `rows`, also halfway between two: `index` 0 is the first at the top.
fn between_rows(rows: &[Row], index: f32, value: impl Fn(Row) -> f32) -> f32 {
    let last = rows.len() - 1;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "between 0 and the last row")]
    let low = (index.max(0.0).floor() as usize).min(last);
    let high = (low + 1).min(last);
    let t = (index - f32::from(u8::try_from(low).unwrap_or(0))).clamp(0.0, 1.0);
    between((value(rows[low]), value(rows[high])), t)
}

/// The layout of the paper: the rows that are shown and where they are. Without the atlas it is the
/// usual one; with the atlas, when there is more than one arena, the [`Row::Garden`] row goes in below
/// the speed and the paper grows longer: the rows above move up, those below move down. The
/// [`Row::Statistics`] row of the desktop app goes in above "Play" in the same way (ADR 0034).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sheet {
    atlas: bool,
    statistics: bool,
}

impl Sheet {
    /// The paper with a single arena: five rows, without the atlas.
    pub const PLAIN: Self = Self { atlas: false, statistics: false };
    /// The paper with several arenas: six rows, with the atlas.
    pub const ATLAS: Self = Self { atlas: true, statistics: false };

    /// The paper for a catalogue with `arenas` arenas.
    #[must_use]
    pub const fn for_arenas(arenas: usize) -> Self {
        Self { atlas: arenas > 1, statistics: false }
    }

    /// The same paper with the [`Row::Statistics`] row, as the desktop app shows it.
    #[must_use]
    pub const fn with_statistics(self) -> Self {
        Self { statistics: true, ..self }
    }

    /// The paper has the atlas row.
    #[must_use]
    pub const fn has_atlas(self) -> bool {
        self.atlas
    }

    /// The paper has the statistics row.
    #[must_use]
    pub const fn has_statistics(self) -> bool {
        self.statistics
    }

    /// The rows that are shown, from the top.
    #[must_use]
    pub const fn rows(self) -> &'static [Row] {
        match (self.atlas, self.statistics) {
            (false, false) => &PLAIN_ROWS,
            (true, false) => &ATLAS_ROWS,
            (false, true) => &STATISTICS_ROWS,
            (true, true) => &Row::ALL,
        }
    }

    /// The paper: a tall scroll, with the title and the rows one below the other.
    #[must_use]
    pub const fn paper(self) -> Area {
        Area { half_height: PAPER_HALF_HEIGHT + self.lift(), ..PAPER }
    }

    /// The vertical centre of the title row.
    #[must_use]
    pub const fn title_y(self) -> f32 {
        TITLE_Y + self.lift()
    }

    /// The centre of the text row, in cells from the centre of the paper.
    #[must_use]
    pub const fn y(self, row: Row) -> f32 {
        PLACES[row.index()].0 + self.shift(row)
    }

    /// The whole row, with its picture: where the mouse or a touch chooses it. The rows touch one
    /// another and run from one edge of the paper to the other.
    #[must_use]
    pub const fn band(self, row: Row) -> Area {
        let (_, top, bottom) = PLACES[row.index()];
        let paper = PAPER;
        Area {
            x: paper.x,
            y: f32::midpoint(top, bottom) + self.shift(row),
            half_width: paper.half_width,
            half_height: (top - bottom) / 2.0,
        }
    }

    /// The column along which the speed petal falls.
    #[must_use]
    pub const fn pace_column(self) -> Area {
        Area { y: PACE_Y + self.shift(Row::Pace), ..PACE_COLUMN }
    }

    /// The column where the "Play" pair comes down, in place of the value.
    #[must_use]
    pub const fn play_column(self) -> Area {
        Area { y: self.y(Row::Play), ..PLAY_COLUMN }
    }

    /// Where the atlas is, below the words of the [`Row::Garden`] row.
    #[must_use]
    pub const fn atlas(self) -> Area {
        Area { y: ATLAS.y + self.shift(Row::Garden), ..ATLAS }
    }

    /// How much the paper with the atlas, or with the statistics, grows above and below.
    const fn lift(self) -> f32 {
        let garden = if self.atlas { GARDEN_HALF } else { 0.0 };
        let statistics = if self.statistics { STATISTICS_HALF } else { 0.0 };
        garden + statistics
    }

    /// How much a row moves up or down to make room for the atlas and for the statistics.
    const fn shift(self, row: Row) -> f32 {
        make_room(self.atlas, Row::Garden, GARDEN_HALF, row)
            + make_room(self.statistics, Row::Statistics, STATISTICS_HALF, row)
    }

    /// The row above `row`, stopping at the first.
    fn above(self, row: Row) -> Row {
        let rows = self.rows();
        rows[self.position(row).saturating_sub(1)]
    }

    /// The row below `row`, stopping at the last.
    fn below(self, row: Row) -> Row {
        let rows = self.rows();
        rows[(self.position(row) + 1).min(rows.len() - 1)]
    }

    /// Where `row` is among the rows that are shown, from the top.
    fn position(self, row: Row) -> usize {
        self.rows().iter().position(|other| *other == row).unwrap_or(0)
    }
}

/// How much a row moves to make room for the row `room`, `half` above and below it, if it is
/// `shown`: the rows above move up, those below move down, the row itself stays.
const fn make_room(shown: bool, room: Row, half: f32, row: Row) -> f32 {
    if !shown || row.index() == room.index() {
        0.0
    } else if row.index() < room.index() {
        half
    } else {
        -half
    }
}

/// The rows of the paper without the atlas, with the atlas, and with the statistics.
const PLAIN_ROWS: [Row; 5] = [Row::Blossoms, Row::Pace, Row::Ambience, Row::Sound, Row::Play];
const ATLAS_ROWS: [Row; 6] = [Row::Blossoms, Row::Pace, Row::Garden, Row::Ambience, Row::Sound, Row::Play];
const STATISTICS_ROWS: [Row; 6] =
    [Row::Blossoms, Row::Pace, Row::Ambience, Row::Sound, Row::Statistics, Row::Play];

/// An atlas dot: an arena.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    /// The centre, in cells from the centre of the paper.
    pub x: f32,
    /// The centre, vertically.
    pub y: f32,
    /// How lit it is, from 0, a faint ink dot, to 1, the chosen arena.
    pub lit: f32,
}

/// The dotted atlas of the [`Row::Garden`] row: the stylised continents, without flags or borders,
/// and one dot per arena. It is an equirectangular map cut off at the poles.
#[derive(Clone, Debug, PartialEq)]
pub struct Atlas {
    /// Where it is, in cells from the centre of the paper: from [`Atlas::WEST`] to [`Atlas::EAST`]
    /// horizontally, from [`Atlas::NORTH`] to [`Atlas::SOUTH`] vertically.
    pub area: Area,
    /// One dot per arena, in catalogue order.
    pub dots: Vec<Dot>,
}

impl Atlas {
    /// The longitude of the left edge.
    pub const WEST: f32 = -180.0;
    /// The longitude of the right edge.
    pub const EAST: f32 = 180.0;
    /// The latitude of the top edge: above it there is only ice.
    pub const NORTH: f32 = 75.0;
    /// The latitude of the bottom edge: below it there is only the Southern Ocean.
    pub const SOUTH: f32 = -60.0;

    /// The point of the paper, in cells from its centre, that lies at that longitude and latitude
    /// in the atlas that occupies `area`.
    #[must_use]
    pub fn at(area: Area, longitude: f32, latitude: f32) -> (f32, f32) {
        let x = (longitude - Self::WEST) / (Self::EAST - Self::WEST);
        let y = (latitude - Self::SOUTH) / (Self::NORTH - Self::SOUTH);
        (area.x + (2.0 * x - 1.0) * area.half_width, area.y + (2.0 * y - 1.0) * area.half_height)
    }
}

/// What the menu asks for after a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// Nothing to do outside the menu: only the chosen row changed, or nothing.
    Nothing,
    /// The choices changed: they must be saved straight away.
    Changed(Settings),
    /// The menu closes.
    Close(Exit),
}

/// How the game resumes when the menu closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Exit {
    /// The rules are the same as before: the game resumes from where it was.
    Resume,
    /// The choices changed the rules: a new game starts.
    NewGame,
}

/// A rectangle in the menu paper, in cells from its centre, y upwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    /// The centre, horizontally.
    pub x: f32,
    /// The centre, vertically.
    pub y: f32,
    /// Half the width.
    pub half_width: f32,
    /// Half the height.
    pub half_height: f32,
}

impl Area {
    /// True if the point (x, y) is in the area, edge included.
    #[must_use]
    pub fn contains(self, x: f32, y: f32) -> bool {
        (x - self.x).abs() <= self.half_width && (y - self.y).abs() <= self.half_height
    }
}

/// A speed leaf: a brush stroke from the base towards the tip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaf {
    /// The base, in cells from the centre of the paper.
    pub x: f32,
    /// The base, vertically.
    pub y: f32,
    /// The direction of the tip, in radians anticlockwise from the right.
    pub angle: f32,
    /// How lit it is, from 0, barely sketched, to 1, full green.
    pub lit: f32,
}

/// The little bird of the ambient sounds, on its branch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bird {
    /// Where it rests its feet on the branch, in cells from the centre of the paper.
    pub x: f32,
    /// Where it rests its feet, vertically.
    pub y: f32,
    /// How awake it is, from 0, asleep with its head in its feathers, to 1, awake.
    pub awake: f32,
    /// The breath: how much the feathers puff up, around 1.
    pub breath: f32,
    /// The song: how visible the song lines near the beak are, from 0 to 1.
    pub song: f32,
}

/// The text of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// The name of the row, written on the left starting at [`MenuView::LABEL_X`].
    pub label: &'static str,
    /// The value, centred on [`MenuView::VALUE_X`]; "Play" has none.
    pub value: Option<&'static str>,
    /// The value can go down: on the left there is the ‹ sign.
    pub less: bool,
    /// The value can go up: on the right there is the › sign.
    pub more: bool,
}

/// What to draw of the menu in a frame. Measurements are field cells from the centre of the paper,
/// with y upwards.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuView {
    /// The layout of the paper: which rows are shown and where they are.
    pub sheet: Sheet,
    /// How unrolled it is, from 0, rolled up under the rod, to 1, open.
    pub unrolled: f32,
    /// Where the chosen-row marker is, vertically: it slides from one text row to the next.
    pub chosen: f32,
    /// The wash of the chosen row: it slides and widens from one row to the next.
    pub wash: Area,
    /// How much each row is the chosen one, from 0 to 1, in the order of [`Row::ALL`]: its text is
    /// full, that of the others faded, and the ‹ › signs show only there.
    pub focus: [f32; 7],
    /// The text of every row, in the order of [`Row::ALL`].
    pub lines: [Line; 7],
    /// The season's six blossoms, in slot order.
    pub flowers: [Sprite; 6],
    /// The petal falling along the speed column.
    pub petal: Sprite,
    /// The pair coming down in the "Play" column, satellite and pivot: it enters from the top edge
    /// of the column, and whoever draws it clips it there.
    pub pair: [Sprite; 2],
    /// The five speed leaves.
    pub leaves: [Leaf; 5],
    /// The little bird.
    pub bird: Bird,
    /// The atlas of the arenas, if there is more than one.
    pub atlas: Option<Atlas>,
    /// The seconds elapsed, for what moves on its own: the branch, the chosen-row marker.
    pub time: f32,
}

impl MenuView {
    /// The title, at the top in the centre.
    pub const TITLE: &'static str = "HiraHira";
    /// The chosen-row marker, horizontally.
    pub const MARKER_X: f32 = -2.42;
    /// Where the name of every row starts.
    pub const LABEL_X: f32 = -2.08;
    /// The centre of the value of every row.
    pub const VALUE_X: f32 = 1.45;
    /// The centre of the ‹ sign, to the left of the value.
    pub const LESS_X: f32 = 0.5;
    /// The centre of the › sign, to the right of the value.
    pub const MORE_X: f32 = 2.4;
    /// The length of a speed leaf.
    pub const LEAF_LENGTH: f32 = 0.55;
}

/// The paper without the atlas, and the title.
const PAPER: Area = Area { x: 0.0, y: 0.0, half_width: 2.8, half_height: PAPER_HALF_HEIGHT };
const PAPER_HALF_HEIGHT: f32 = 4.1;
const TITLE_Y: f32 = 3.5;
/// How much the atlas row lengthens the paper, above and below its centre.
const GARDEN_HALF: f32 = 1.15;
/// How much the statistics row lengthens the paper, above and below its centre: it has only words,
/// like the sound's.
const STATISTICS_HALF: f32 = 0.375;
/// For every row, in the order of [`Row::ALL`]: the centre of the text row, and where the whole row
/// starts and ends, with the picture below the text. In cells from the centre of the paper without
/// the atlas and the statistics; the atlas row in the one with the atlas, between the speed and the
/// ambience, and the statistics row in the one with the statistics, between the sound and "Play".
const PLACES: [(f32, f32, f32); 7] = [
    (2.6, 3.0, 1.35),
    (1.05, 1.35, -0.27),
    (-0.27 + GARDEN_HALF - 0.4, -0.27 + GARDEN_HALF, -0.27 - GARDEN_HALF),
    (-0.5, -0.27, -1.95),
    (-2.25, -1.95, -2.7),
    (-2.7 + STATISTICS_HALF - 0.3, -2.7 + STATISTICS_HALF, -2.7 - STATISTICS_HALF),
    (-3.15, -2.7, -3.9),
];
/// The speed and "Play" columns, in the paper without the atlas.
const PACE_COLUMN: Area = Area { x: -1.62, y: PACE_Y, half_width: 0.25, half_height: 0.48 };
const PLAY_COLUMN: Area =
    Area { x: MenuView::VALUE_X, y: PLACES[Row::Play.index()].0, half_width: 0.34, half_height: 0.5 };
/// The atlas: almost as wide as the paper, as tall as its part of the world, below the words of its
/// row.
const ATLAS_HALF_WIDTH: f32 = 2.05;
const ATLAS: Area = Area {
    x: 0.0,
    y: -0.27 - GARDEN_HALF + 0.08 + ATLAS_HALF_HEIGHT,
    half_width: ATLAS_HALF_WIDTH,
    half_height: ATLAS_HALF_HEIGHT,
};
const ATLAS_HALF_HEIGHT: f32 = ATLAS_HALF_WIDTH * (Atlas::NORTH - Atlas::SOUTH) / (Atlas::EAST - Atlas::WEST);
/// How close to an atlas dot a touch must be to choose it: a finger is fat.
const DOT_REACH: f32 = 0.4;
/// The dot of the chosen arena lights up slowly.
const DOT_RATE: f32 = 8.0;
/// The pictures below the text: the blossoms, the speed and the little bird's feet.
const FLOWERS_Y: f32 = 1.88;
const PACE_Y: f32 = 0.22;
const BIRD_Y: f32 = -1.62;
/// How tall, from its centre, the part of a row holding the words is.
const WORDS_HALF: f32 = 0.32;
/// The areas of the ‹ › signs, of the value between them and of the name: half the width.
const ARROW_HALF: f32 = 0.3;
const VALUE_HALF: f32 = 0.65;
/// The horizontal centre of the little bird's pictures.
const CONTENT_X: f32 = 0.3;
/// The written values: how many blossoms, and on or off.
const COUNTS: [&str; 7] = ["0", "1", "2", "3", "4", "5", "6"];
const ON: &str = "On";
const OFF: &str = "Off";
/// The six blossoms: the first, the distance between two and the scale.
const FLOWERS_X: f32 = -1.9;
const FLOWERS_STEP: f32 = 0.76;
const FLOWER_SCALE: f32 = 0.74;
/// A bud is smaller and duller than a blossom in play.
const BUD_SCALE: f32 = 0.9;
const BUD_OPACITY: f32 = 0.62;
/// How open the petals of a bud stay: closed into a cup, but the blossom is recognisable.
const BUD_OPEN: f32 = 0.3;
/// The light of the blossoms in play when their row is chosen.
const FOCUS_LIGHT: f32 = 0.1;
/// The breath of the blossoms and of the feathers.
const BREATH: f32 = 0.025;
const BREATH_HZ: f32 = 0.35;
/// The speed leaves: the first, the distance between two and the tilt, alternating above and below
/// the twig.
const LEAVES_X: f32 = -0.95;
const LEAVES_STEP: f32 = 0.62;
const LEAF_ANGLE: f32 = 0.75;
/// The leaves of the chosen row sway slightly.
const LEAF_SWAY: f32 = 0.08;
/// The speed petal: it falls as a pair would fall over this number of rows, then starts again; its
/// scale, and how much it sways.
const FALL_ROWS: f32 = 2.5;
const PETAL_SCALE: f32 = 0.55;
const PETAL_SWING: f32 = 0.09;
/// The petal has the colour of the fifth slot: pink.
const PETAL_TINT: Variety = Variety::Fifth;
/// The little bird: where it rests on the branch.
const BIRD_X: f32 = CONTENT_X;
/// The song: how many times per second it comes back.
const SONG_HZ: f32 = 0.6;
/// The "Play" pair: how long it takes to come down and land, how long it stays landed, the scale.
const DROP_SECONDS: f32 = 2.4;
const DROP_FALL: f32 = 0.7;
const PAIR_SCALE: f32 = 0.5;
/// How long the menu takes to unroll, or to roll up.
const UNROLL_SECONDS: f32 = 0.55;
/// How quickly the transitions reach their target: the fraction per second, like a damped spring
/// without bounce.
const MARKER_RATE: f32 = 14.0;
const WASH_RATE: f32 = 14.0;
const FOCUS_RATE: f32 = 10.0;
const BLOOM_RATE: f32 = 7.0;
const LEAF_RATE: f32 = 9.0;
/// The little bird falls asleep slowly and wakes up a little more quickly.
const SLEEP_RATE: f32 = 2.5;
/// Where the little bird, with its nearby branch, and the "Play" pair are touched: a little wider
/// than the pictures, because a finger is fat.
const BIRD_AREA: Area = Area { x: BIRD_X + 0.15, y: BIRD_Y + 0.35, half_width: 0.9, half_height: 0.65 };
const PLAY_AREA: Area =
    Area { x: MenuView::VALUE_X, y: PLACES[Row::Play.index()].0, half_width: 0.8, half_height: 0.65 };
/// The animation time starts over after a minute, like the game's.
const TIME_WRAP: f32 = 60.0;

/// The menu: the choices, the chosen row and the transitions.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    settings: Settings,
    /// The arenas to choose from: the catalogue, or a test one.
    arenas: &'static [Arena],
    sheet: Sheet,
    /// The rules and the arena of the game in progress: if they have changed on exit, a new one
    /// starts.
    playing: (Rules, usize),
    row: Row,
    open: bool,
    /// How unrolled it is, from 0 to 1, without the curve.
    shown: f32,
    /// The row of the marker, counted from the top, also halfway.
    marker: f32,
    /// The row of the wash, counted from the top, also halfway.
    wash: f32,
    focus: [f32; 7],
    blossoms: [f32; 6],
    leaves: [f32; 5],
    awake: f32,
    /// How lit the dot of every arena is.
    dots: Vec<f32>,
    /// How far along its fall the petal is, from 0 to 1.
    fall: f32,
    /// How far along its descent the pair is, from 0 to 1, and how many have come down.
    drop: f32,
    drops: u8,
    time: f32,
}

impl Menu {
    /// The menu, open on the "Play" row, for a game with these choices, among the arenas
    /// of the [`ARENAS`] catalogue.
    #[must_use]
    pub fn new(settings: Settings) -> Self {
        Self::with_arenas(settings, ARENAS)
    }

    /// The menu, open, among the arenas `arenas`: with more than one there is the atlas row. An
    /// arena that does not exist becomes the first.
    #[must_use]
    pub fn with_arenas(settings: Settings, arenas: &'static [Arena]) -> Self {
        let arena = if settings.arena < arenas.len() { settings.arena } else { 0 };
        let settings = Settings { arena, ..settings };
        let mut menu = Self {
            settings,
            arenas,
            sheet: Sheet::for_arenas(arenas.len()),
            playing: (settings.rules(), arena),
            row: Row::Play,
            open: true,
            shown: 0.0,
            marker: 0.0,
            wash: 0.0,
            focus: [0.0; 7],
            blossoms: [0.0; 6],
            leaves: [0.0; 5],
            awake: 0.0,
            dots: vec![0.0; arenas.len()],
            fall: 0.0,
            drop: 0.0,
            drops: 0,
            time: 0.0,
        };
        menu.settle();
        menu
    }

    /// The menu closed and rolled up, for a game with these choices: the game opens on the title
    /// screen (ADR 0028), and the menu unrolls only when the settings are asked for.
    #[must_use]
    pub fn closed(settings: Settings) -> Self {
        Self { open: false, ..Self::new(settings) }
    }

    /// The same menu with the [`Row::Statistics`] row, as the desktop app shows it (ADR 0034).
    #[must_use]
    pub fn with_statistics(self) -> Self {
        let mut menu = Self { sheet: self.sheet.with_statistics(), ..self };
        menu.settle();
        menu
    }

    /// The player's choices.
    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }

    /// The menu is open and receives the keys.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// The chosen row.
    #[must_use]
    pub const fn row(&self) -> Row {
        self.row
    }

    /// The layout of the paper: where the menu receives the touches.
    #[must_use]
    pub const fn sheet(&self) -> Sheet {
        self.sheet
    }

    /// Opens the menu during the game, on the "Play" row: it unrolls from the start.
    pub fn open(&mut self) {
        self.open_on(Row::Play);
    }

    /// Opens the menu on `row`, or on "Play" if the paper does not show that row: it unrolls from
    /// the start. From the title screen the settings open on the first row (ADR 0028).
    pub fn open_on(&mut self, row: Row) {
        if !self.open {
            self.open = true;
            self.row = if self.sheet.rows().contains(&row) { row } else { Row::Play };
            self.settle();
        }
    }

    /// Turns the sound on or off, even with the menu closed: it is the M shortcut. The rules do not change.
    pub fn toggle_sound(&mut self) -> Settings {
        self.settings.sound = !self.settings.sound;
        self.settings
    }

    /// A key pressed: changes the row or a choice, or closes the menu. With the menu closed it does nothing.
    pub fn press(&mut self, press: Press) -> Outcome {
        if !self.open {
            return Outcome::Nothing;
        }
        let settings = self.settings;
        let changed = match (press, self.row) {
            (Press::Up, row) => {
                self.row = self.sheet.above(row);
                settings
            }
            (Press::Down, row) => {
                self.row = self.sheet.below(row);
                settings
            }
            (Press::Back, _) | (Press::Confirm, Row::Play) => return self.close(),
            (Press::Left, Row::Blossoms) => settings.with_blossoms(settings.blossoms.saturating_sub(1)),
            (Press::Right, Row::Blossoms) => settings.with_blossoms(settings.blossoms.saturating_add(1)),
            (Press::Left, Row::Pace) => Settings { pace: slower(settings.pace), ..settings },
            (Press::Right, Row::Pace) => Settings { pace: faster(settings.pace), ..settings },
            (Press::Left, Row::Garden) => {
                self.neighbour(-1).map_or(settings, |arena| Settings { arena, ..settings })
            }
            (Press::Right, Row::Garden) => {
                self.neighbour(1).map_or(settings, |arena| Settings { arena, ..settings })
            }
            (Press::Left | Press::Right | Press::Confirm, Row::Ambience) => {
                Settings { ambience: !settings.ambience, ..settings }
            }
            (Press::Left | Press::Right | Press::Confirm, Row::Sound) => {
                Settings { sound: !settings.sound, ..settings }
            }
            (Press::Left | Press::Right | Press::Confirm, Row::Statistics) => {
                Settings { statistics: !settings.statistics, ..settings }
            }
            (Press::Left | Press::Right | Press::Confirm, _) => settings,
        };
        if changed == settings {
            return Outcome::Nothing;
        }
        self.settings = changed;
        Outcome::Changed(changed)
    }

    /// A touch or a click in the paper, in cells from its centre with y upwards. Chooses the touched
    /// row and, if it touches a word or a picture, does what it means:
    ///
    /// - the ‹ › signs make the value go down or up, like the arrows;
    /// - the value turns the ambience or the sound on or off; the name or the "Play" pair start;
    /// - a blossom becomes the last in play (at least two), a leaf gives its speed, an atlas dot
    ///   gives its arena, the little bird wakes up or falls asleep.
    ///
    /// Outside the rows, or with the menu closed, it does nothing.
    pub fn tap(&mut self, x: f32, y: f32) -> Outcome {
        let Some(row) = self.row_at(x, y) else { return Outcome::Nothing };
        self.row = row;
        if (y - self.sheet.y(row)).abs() <= WORDS_HALF {
            return words(row, x).map_or(Outcome::Nothing, |press| self.press(press));
        }
        let settings = self.settings;
        // The pictures of the rows below the atlas move down with them.
        let y = y - self.sheet.shift(row);
        let changed = match row {
            Row::Blossoms => nearest(x, FLOWERS_X, FLOWERS_STEP, 6)
                .map_or(settings, |index| settings.with_blossoms(index + 1)),
            Row::Pace => {
                // A leaf is touched in the middle, not at the base.
                let middle = LEAVES_X + MenuView::LEAF_LENGTH / 2.0 * LEAF_ANGLE.cos();
                nearest(x, middle, LEAVES_STEP, 5)
                    .and_then(|index| Pace::from_level(index + 1))
                    .map_or(settings, |pace| Settings { pace, ..settings })
            }
            Row::Garden => self.dot_at(x, y).map_or(settings, |arena| Settings { arena, ..settings }),
            Row::Ambience if BIRD_AREA.contains(x, y) => {
                Settings { ambience: !settings.ambience, ..settings }
            }
            Row::Play if PLAY_AREA.contains(x, y) => return self.close(),
            Row::Ambience | Row::Sound | Row::Statistics | Row::Play => settings,
        };
        if changed == settings {
            return Outcome::Nothing;
        }
        self.settings = changed;
        Outcome::Changed(changed)
    }

    /// The mouse passes over the paper, in cells from its centre: the row under the pointer becomes
    /// the chosen one. Outside the rows, or with the menu closed, nothing changes.
    pub fn hover(&mut self, x: f32, y: f32) {
        if let Some(row) = self.row_at(x, y) {
            self.row = row;
        }
    }

    /// The row at the point (x, y) of the paper, if the menu is open.
    fn row_at(&self, x: f32, y: f32) -> Option<Row> {
        if !self.open || !self.sheet.paper().contains(x, y) {
            return None;
        }
        self.sheet.rows().iter().copied().find(|row| self.sheet.band(*row).contains(x, y))
    }

    /// The nearest arena to the west (`step` -1) or to the east (1) of the chosen one, without going
    /// round the world: the arenas are ordered by longitude, and on a tie by catalogue position.
    fn neighbour(&self, step: isize) -> Option<usize> {
        let mut order: Vec<usize> = (0..self.arenas.len()).collect();
        order.sort_by(|&a, &b| {
            let (west, east) = (self.arenas[a].place.longitude, self.arenas[b].place.longitude);
            west.total_cmp(&east).then(a.cmp(&b))
        });
        // The chosen arena is always in the catalogue: `with_arenas` brings it back inside.
        let here = order.iter().position(|&arena| arena == self.settings.arena).unwrap_or_default();
        order.get(here.checked_add_signed(step)?).copied()
    }

    /// The arena whose atlas dot is nearest to (x, y), if it is within a finger's reach: the point
    /// is already brought back to where the row would be without the others' room.
    fn dot_at(&self, x: f32, y: f32) -> Option<usize> {
        let map = ATLAS;
        let distance = |arena: &Arena| {
            let (dot_x, dot_y) = Atlas::at(map, arena.place.longitude, arena.place.latitude);
            (dot_x - x).hypot(dot_y - y)
        };
        self.arenas
            .iter()
            .map(distance)
            .enumerate()
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .filter(|(_, nearest)| *nearest <= DOT_REACH)
            .map(|(index, _)| index)
    }

    /// Lets `elapsed` of real time pass: the menu unrolls or rolls up, the marker slides, the
    /// blossoms open or close, the leaves light up, the little bird wakes up or falls asleep, the
    /// petal falls and the pair comes down.
    pub fn advance(&mut self, elapsed: Duration) {
        let seconds = elapsed.as_secs_f32();
        let step = seconds / UNROLL_SECONDS;
        self.shown = if self.open { (self.shown + step).min(1.0) } else { (self.shown - step).max(0.0) };
        let targets = Targets::of(self.settings, self.sheet, self.row, self.arenas.len());
        let approach = |value: &mut f32, target: f32, rate: f32| {
            *value += (target - *value) * (1.0 - (-rate * seconds).exp());
        };
        approach(&mut self.marker, targets.marker, MARKER_RATE);
        approach(&mut self.wash, targets.marker, WASH_RATE);
        for (focus, target) in self.focus.iter_mut().zip(targets.focus) {
            approach(focus, target, FOCUS_RATE);
        }
        for (open, target) in self.blossoms.iter_mut().zip(targets.blossoms) {
            approach(open, target, BLOOM_RATE);
        }
        for (lit, target) in self.leaves.iter_mut().zip(targets.leaves) {
            approach(lit, target, LEAF_RATE);
        }
        approach(&mut self.awake, targets.awake, SLEEP_RATE);
        for (lit, target) in self.dots.iter_mut().zip(targets.dots) {
            approach(lit, target, DOT_RATE);
        }
        self.fall = (self.fall + seconds / fall_seconds(self.settings.pace)).fract();
        let drop = self.drop + seconds / DROP_SECONDS;
        if drop >= 1.0 {
            self.drops = self.drops.wrapping_add(1);
        }
        self.drop = drop.fract();
        self.time = (self.time + seconds) % TIME_WRAP;
    }

    /// What to draw: nothing if the menu is fully rolled up.
    #[must_use]
    pub fn view(&self) -> Option<MenuView> {
        if self.shown <= 0.0 {
            return None;
        }
        let sheet = self.sheet;
        let rows = sheet.rows();
        Some(MenuView {
            sheet,
            unrolled: smoothstep(self.shown),
            chosen: between_rows(rows, self.marker, |row| sheet.y(row)),
            wash: Area {
                y: between_rows(rows, self.wash, |row| sheet.band(row).y),
                half_height: between_rows(rows, self.wash, |row| sheet.band(row).half_height),
                ..sheet.paper()
            },
            focus: self.focus,
            lines: Row::ALL.map(|row| self.line(row)),
            flowers: self.flowers(),
            petal: self.petal(),
            pair: self.pair(),
            leaves: self.leaf_row(),
            bird: self.bird(),
            atlas: self.atlas(),
            time: self.time,
        })
    }

    /// Closes the menu: the game resumes, or a new one starts if the rules have changed.
    fn close(&mut self) -> Outcome {
        self.open = false;
        let playing = (self.settings.rules(), self.settings.arena);
        let exit = if playing == self.playing { Exit::Resume } else { Exit::NewGame };
        self.playing = playing;
        Outcome::Close(exit)
    }

    /// Brings every transition to its target at once: the menu that opens has nothing halfway.
    fn settle(&mut self) {
        let targets = Targets::of(self.settings, self.sheet, self.row, self.arenas.len());
        self.marker = targets.marker;
        self.wash = targets.marker;
        self.focus = targets.focus;
        self.blossoms = targets.blossoms;
        self.leaves = targets.leaves;
        self.awake = targets.awake;
        self.dots = targets.dots;
    }

    /// The text of a row: the name, the written value and the ‹ › signs where the value can
    /// change.
    fn line(&self, row: Row) -> Line {
        let settings = self.settings;
        let switch = |on: bool| Some(if on { ON } else { OFF });
        let (value, less, more) = match row {
            Row::Blossoms => {
                let count = settings.blossoms.clamp(Settings::FEWEST, Settings::MOST);
                (Some(COUNTS[usize::from(count)]), count > Settings::FEWEST, count < Settings::MOST)
            }
            Row::Pace => {
                let level = settings.pace.level();
                (Some(settings.pace.name()), level > 1, usize::from(level) < Pace::ALL.len())
            }
            Row::Garden => {
                let name = self.arenas.get(settings.arena).map(|arena| arena.name);
                (name, self.neighbour(-1).is_some(), self.neighbour(1).is_some())
            }
            Row::Ambience => (switch(settings.ambience), true, true),
            Row::Sound => (switch(settings.sound), true, true),
            Row::Statistics => (switch(settings.statistics), true, true),
            Row::Play => (None, false, false),
        };
        Line { label: row.label(), value, less, more }
    }

    /// The season's six blossoms in a line: open those in play, the others closed as buds.
    fn flowers(&self) -> [Sprite; 6] {
        let focus = self.focus[Row::Blossoms.index()];
        let y = FLOWERS_Y + self.sheet.shift(Row::Blossoms);
        Variety::ALL.map(|variety| {
            let index = variety.index();
            let open = self.blossoms[usize::from(index)];
            let phase = f32::from(index) * 0.9;
            let size = FLOWER_SCALE
                * between((BUD_SCALE, 1.0), open)
                * (1.0 + BREATH * (TAU * BREATH_HZ * self.time + phase).sin());
            let x = FLOWERS_X + f32::from(index) * FLOWERS_STEP;
            let flutter = (focus > 0.5 && open > 0.5).then_some(self.time + phase);
            Sprite {
                opacity: between((BUD_OPACITY, 1.0), open),
                light: FOCUS_LIGHT * focus * open,
                bloom: Bloom { open: between((BUD_OPEN, 1.0), open), flutter, ..Bloom::OPEN },
                ..Sprite::new(Image::Blossom(variety), x, y).scaled(size)
            }
        })
    }

    /// The petal falling along the column, fading at the start and at the end of the fall.
    fn petal(&self) -> Sprite {
        let column = self.sheet.pace_column();
        let top = column.y + column.half_height;
        let y = top - self.fall * 2.0 * column.half_height;
        let swing = (TAU * self.fall + self.time).sin();
        let fade = smoothstep(self.fall / 0.15) * smoothstep((1.0 - self.fall) / 0.15);
        Sprite {
            rotation: 0.6 * swing,
            opacity: fade,
            ..Sprite::new(Image::Petal(0, Tint::Blossom(PETAL_TINT)), column.x + PETAL_SWING * swing, y)
                .scaled(PETAL_SCALE)
        }
    }

    /// The "Play" pair: it enters from the top of its column, comes down, lands and fades; the next
    /// time it is two other blossoms among those in play.
    fn pair(&self) -> [Sprite; 2] {
        let column = self.sheet.play_column();
        let count = self.settings.blossoms.clamp(Settings::FEWEST, Settings::MOST);
        let variety = |offset: u8| {
            Variety::from_index((self.drops.wrapping_add(offset)) % count).unwrap_or(Variety::First)
        };
        let fall = ease_out(self.drop / DROP_FALL);
        let landed = column.y - column.half_height + PAIR_SCALE * 0.5;
        let start = column.y + column.half_height + PAIR_SCALE * 0.5;
        let pivot = between((start, landed), fall);
        let opacity = smoothstep(self.drop / 0.1) * smoothstep((1.0 - self.drop) / 0.15);
        let flower = |variety, y| Sprite {
            opacity,
            bloom: Bloom { flutter: Some(self.time), ..Bloom::OPEN },
            ..Sprite::new(Image::Blossom(variety), column.x, y).scaled(PAIR_SCALE)
        };
        [flower(variety(1), pivot + PAIR_SCALE), flower(variety(0), pivot)]
    }

    /// The five leaves along the branch, alternating above and below: as many lit as the level.
    fn leaf_row(&self) -> [Leaf; 5] {
        let focus = self.focus[Row::Pace.index()];
        let y = PACE_Y + self.sheet.shift(Row::Pace);
        core::array::from_fn(|index| {
            let step = f32::from(u8::try_from(index).unwrap_or(0));
            let side = if index % 2 == 0 { 1.0 } else { -1.0 };
            let sway = LEAF_SWAY * focus * (TAU * BREATH_HZ * self.time + step).sin();
            Leaf {
                x: LEAVES_X + step * LEAVES_STEP,
                y,
                angle: side * LEAF_ANGLE + sway,
                lit: self.leaves[index],
            }
        })
    }

    /// The little bird: it always breathes, it sings only when awake.
    fn bird(&self) -> Bird {
        let breath = 1.0 + BREATH * 1.5 * (TAU * BREATH_HZ * self.time).sin();
        let song = self.awake * smoothstep(2.0 * (TAU * SONG_HZ * self.time).sin());
        Bird { x: BIRD_X, y: BIRD_Y + self.sheet.shift(Row::Ambience), awake: self.awake, breath, song }
    }

    /// The atlas, with the dot of every arena lit as much as it is chosen: only if there is more
    /// than one arena.
    fn atlas(&self) -> Option<Atlas> {
        if !self.sheet.has_atlas() {
            return None;
        }
        let area = self.sheet.atlas();
        let dots = self
            .arenas
            .iter()
            .zip(&self.dots)
            .map(|(arena, &lit)| {
                let (x, y) = Atlas::at(area, arena.place.longitude, arena.place.latitude);
                Dot { x, y, lit }
            })
            .collect();
        Some(Atlas { area, dots })
    }
}

/// Where the transitions go with these choices and this row.
struct Targets {
    marker: f32,
    focus: [f32; 7],
    blossoms: [f32; 6],
    leaves: [f32; 5],
    awake: f32,
    dots: Vec<f32>,
}

impl Targets {
    fn of(settings: Settings, sheet: Sheet, row: Row, arenas: usize) -> Self {
        let lit = |on: bool| if on { 1.0 } else { 0.0 };
        let blossoms = settings.blossoms.clamp(Settings::FEWEST, Settings::MOST);
        Self {
            marker: f32::from(u8::try_from(sheet.position(row)).unwrap_or(0)),
            focus: core::array::from_fn(|index| lit(index == row.index())),
            blossoms: core::array::from_fn(|index| lit(index < usize::from(blossoms))),
            leaves: core::array::from_fn(|index| lit(index < usize::from(settings.pace.level()))),
            awake: lit(settings.ambience),
            dots: (0..arenas).map(|arena| lit(arena == settings.arena)).collect(),
        }
    }
}

/// How long the petal takes to fall along the column: like a pair of this level over [`FALL_ROWS`]
/// rows, at the start of the game.
fn fall_seconds(pace: Pace) -> f32 {
    f32::from(pace.speed().start_ticks_per_row) * FALL_ROWS * TICK.as_secs_f32()
}

/// Which of `count` pictures in a line, the first at `first` and the others every `step`, is the
/// nearest to `x`: none if `x` is more than half a step beyond the two ends.
fn nearest(x: f32, first: f32, step: f32, count: u8) -> Option<u8> {
    let index = ((x - first) / step).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "checked before")]
    (0.0..f32::from(count)).contains(&index).then_some(index as u8)
}

/// What a touch on the words of a row means, at the point `x`: the ‹ › signs go down and up, the
/// value confirms (turns on or off); the whole "Play" row starts. The name of the other rows only
/// chooses it.
fn words(row: Row, x: f32) -> Option<Press> {
    let near = |centre: f32, half: f32| (x - centre).abs() <= half;
    if row == Row::Play || near(MenuView::VALUE_X, VALUE_HALF) {
        Some(Press::Confirm)
    } else if near(MenuView::LESS_X, ARROW_HALF) {
        Some(Press::Left)
    } else if near(MenuView::MORE_X, ARROW_HALF) {
        Some(Press::Right)
    } else {
        None
    }
}

/// The level slower than this one, stopping at the breeze.
fn slower(pace: Pace) -> Pace {
    Pace::from_level(pace.level() - 1).unwrap_or(pace)
}

/// The level faster than this one, stopping at the storm.
fn faster(pace: Pace) -> Pace {
    Pace::from_level(pace.level() + 1).unwrap_or(pace)
}

#[cfg(test)]
mod tests;
