//! Il menu appeso davanti al gioco (piano `fiori-di-stagione.md`, sezione 6): un secondo rotolo
//! con la seta, il bastone, il rullo e il cordino del campo (ADR 0016), e al posto del campo una
//! carta washi scritta a inchiostro e dipinta a pennello.
//!
//! Il menu dice che cosa mostrare ([`MenuView`], in celle dal centro della carta con y verso
//! l'alto); qui si decide dove sta nella finestra e come si dipinge: il titolo, i nomi e i valori
//! con le lettere di EB Garamond (ADR 0021), fiori e petali con i loro rig, foglie, ramo e
//! uccellino con i tratti del pennello, il segno della riga scelta con il fiorellino della
//! stagione del divisore. Il testo della riga scelta è pieno, quello delle altre sbiadito, e solo
//! lì il valore ha ai lati i segni ‹ ›. La riga scelta ha anche una velatura appena tinta nella
//! carta, disegnata dallo shader.
//!
//! Il rotolo si srotola dall'alto: chi disegna taglia la seta, la carta e ciò che c'è sopra
//! all'altezza del rullo, che scende.
//!
//! Le celle del menu sono quelle del campo; su un telefono in verticale, dove il campo ha celle
//! piccole, crescono finché il rotolo prende quasi tutta la larghezza. [`paper_point`] fa il
//! cammino inverso, per i tocchi.
//!
//! Con più arene la carta ha anche l'atlante (ADR 0022): i continenti sono una trama di puntini
//! d'inchiostro tenue, senza bandiere né confini, e ogni arena è un punto; quella scelta è un
//! fiorellino del colore del cordino, come il segno della riga scelta.

use core::f32::consts::{PI, TAU};

use hirahira_game::{Area, Atlas, Background, Bird, Leaf, MenuView, Sheet as Plan, Sprite};

use crate::font::{CAP_HEIGHT, UNITS_PER_EM};
use crate::ink::{self, Mark};
use crate::layout::{Layout, Rect};
use crate::mount::{
    self, Brush, Colours, INK, Kind, Ornament, ROLLER_HEIGHT, ROLLER_TOP, SMALL_PAD, multiply, with,
};
use crate::text::{self, Align, Ink as Lettering, Letter};

/// Tutto ciò che il menu disegna in un frame, nell'ordine.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// La parte srotolata, in pixel: la seta, la carta e ciò che c'è sopra si tagliano qui.
    pub reveal: Rect,
    /// La seta, la carta e le due colonne incavate, da tagliare con `reveal`.
    pub behind: Vec<Ornament>,
    /// Il ramo, le foglie, l'uccellino e il segno della riga scelta, da tagliare con `reveal`.
    pub painted: Vec<Mark>,
    /// Il titolo, i nomi, i valori e i segni ‹ ›, da tagliare con `reveal`.
    pub letters: Vec<Letter>,
    /// I fiori, il petalo e la coppia: dove sta il centro in pixel, lo sprite e dove tagliarlo.
    pub sprites: Vec<([f32; 2], Sprite, Rect)>,
    /// Il bastone, il rullo e i pomoli, sopra tutto il resto.
    pub front: Vec<Ornament>,
    /// Il cordino da cui pende il rotolo.
    pub cords: Vec<Mark>,
}

/// La carta: avorio caldo, quasi opaca. Prende la luce della stagione come il legno.
const PAPER: [f32; 3] = [0.95, 0.92, 0.85];
const PAPER_OPACITY: f32 = 0.97;
/// La velatura della riga scelta: il colore del cordino, appena accennato, alta poco meno della
/// riga.
const WASH_OPACITY: f32 = 0.13;
const WASH_SHARE: f32 = 0.8;
/// Il testo: quanto è alto un em, in celle; quanto è pieno l'inchiostro nella riga scelta e nelle
/// altre.
const TEXT_SIZE: f32 = 0.46;
const TEXT_FULL: f32 = 0.92;
const TEXT_FADED: f32 = 0.4;
/// I segni ‹ › della riga scelta, un po' più grandi del testo: pieni dove il valore può ancora
/// cambiare, appena accennati alla fine della scala.
const SIGN_SIZE: f32 = 0.54;
const SIGN_OPEN: f32 = 0.85;
const SIGN_SHUT: f32 = 0.18;
/// Il titolo: più grande, con le lettere un po' distanziate, tenue.
const TITLE_SIZE: f32 = 0.64;
const TITLE_TRACKING: f32 = 0.06;
const TITLE_OPACITY: f32 = 0.5;
/// Le colonne incavate nella carta: la carta in ombra.
const SHADE: [f32; 3] = [0.7, 0.64, 0.55];
const SHADE_OPACITY: f32 = 0.42;
const COLUMN_RADIUS: f32 = 0.16;
/// Le foglie: lunghe e larghe, in celle; verdi da accese, appena accennate da spente.
const LEAF_WIDTH: f32 = 0.15;
/// Le foglie hanno meno pennellate dell'inchiostro: non sembrino rigate.
const LEAF_GRAIN: f32 = 0.25;
const LEAF_GREEN: [f32; 3] = [0.38, 0.55, 0.27];
const LEAF_DARK: [f32; 3] = [0.15, 0.29, 0.13];
const LEAF_OPACITY: (f32, f32) = (0.4, 0.92);
/// Il legno del ramo e dei rametti.
const BARK: [f32; 3] = [0.33, 0.24, 0.17];
const BARK_DARK: [f32; 3] = [0.14, 0.1, 0.07];
/// L'uccellino è un mejiro: verde oliva, il petto chiaro, l'anello bianco attorno all'occhio.
const OLIVE: [f32; 3] = [0.57, 0.61, 0.27];
const OLIVE_DARK: [f32; 3] = [0.29, 0.33, 0.12];
const WING: [f32; 3] = [0.43, 0.48, 0.2];
const BELLY: [f32; 3] = [0.93, 0.89, 0.75];
const BELLY_DARK: [f32; 3] = [0.74, 0.69, 0.53];
const EYE_RING: [f32; 3] = [0.98, 0.97, 0.93];
/// Addormentato il mejiro si fa più grigio, come una palla di piume nella sera.
const SLEEP_GREY: [f32; 3] = [0.52, 0.53, 0.5];
const SLEEP_GREYING: f32 = 0.55;
/// Il canto: quanto è scuro nel punto più forte.
const SONG_OPACITY: f32 = 0.55;
/// Quanto è grande l'uccellino rispetto alle misure del disegno.
const BIRD_SCALE: f32 = 1.3;
/// La luna di chi dorme: oro chiaro, tenue.
const MOON: [f32; 3] = [0.86, 0.74, 0.45];
const MOON_OPACITY: f32 = 0.8;
/// La falce: da dove a dove gira, in radianti in senso orario sullo schermo, e in quanti pezzi.
const MOON_ARC: (f32, f32) = (-0.4 * PI, 0.6 * PI);
const MOON_PIECES: u8 = 8;
/// I pezzi di cordino di un arco.
const ARC_PIECES: u16 = 10;
/// Il fiorellino che segna la riga scelta, più grande di quello del divisore.
const MARKER_SIZE: f32 = 1.35;

/// Quanto è largo il rotolo del menu, in celle, con il rullo e i pomoli; e quanto è alto, con il
/// bastone e il cordino, quando la carta non ha l'atlante.
const SCROLL_COLUMNS: f32 = 6.8;
const SCROLL_ROWS: f32 = 10.4;
/// L'atlante: i puntini della terra, tenui; il punto di un'arena, d'inchiostro; il fiorellino
/// dell'arena scelta.
const LAND_DOT: f32 = 0.017;
const LAND_OPACITY: f32 = 0.4;
const ARENA_DOT: f32 = 0.055;
const ARENA_OPACITY: f32 = 0.75;
const ARENA_FLOWER: f32 = 1.05;
/// La terra dell'atlante, in celle di 5 gradi: da 180° ovest a 180° est, da 75° nord a 60° sud.
/// Disegnata a mano dalle coste, stilizzata: si riconoscono i continenti, non i paesi.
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
/// Il lato di una cella della terra, in gradi.
const LAND_STEP: f32 = 5.0;
/// Su un telefono in verticale il rotolo prende fino a questa parte della finestra.
const NARROW_SHARE: f32 = 0.9;

/// La disposizione con le celle del menu: quelle del campo, o più grandi quando la tavoletta sta
/// sopra il campo e il rotolo, con le celle del campo, lascerebbe molto vuoto ai lati. La carta
/// `plan` è più alta se ha l'atlante.
pub(crate) fn menu_layout(layout: &Layout, plan: Plan) -> Layout {
    if !layout.is_stacked() {
        return *layout;
    }
    let window = layout.window;
    // L'atlante allunga la carta, e il rotolo, sopra e sotto.
    let rows = SCROLL_ROWS + 2.0 * (plan.paper().half_height - Plan::PLAIN.paper().half_height);
    let fits = (window.width * NARROW_SHARE / SCROLL_COLUMNS).min(window.height * NARROW_SHARE / rows);
    Layout { cell: layout.cell.max(fits), ..*layout }
}

/// Il punto della carta `plan` del menu, in celle dal suo centro con y verso l'alto, che sta nel
/// pixel (x, y) della finestra di `layout`: dove il menu riceve un tocco.
#[must_use]
pub fn paper_point(layout: &Layout, plan: Plan, x: f32, y: f32) -> (f32, f32) {
    let layout = menu_layout(layout, plan);
    let [centre_x, centre_y] = Sheet::centre(&layout);
    ((x - centre_x) / layout.cell, (centre_y - y) / layout.cell)
}

/// Che cosa disegna il menu `view` nella finestra di `layout`, con i colori della stagione.
#[must_use]
pub fn draw(layout: &Layout, background: &Background, view: &MenuView) -> Drawing {
    let layout = &menu_layout(layout, view.sheet);
    let sheet = Sheet::new(layout, view);
    let colours = Colours::of(background);
    let cell = layout.cell;
    let plan = view.sheet;
    let paper_rect = sheet.rect(plan.paper());
    let outer = mount::around(paper_rect, cell);
    let [silk, rod, roller, left, right] = mount::scroll(layout, &colours, paper_rect, sheet.roller);

    let mut paper = Ornament::new(layout, Kind::Paper, paper_rect, 0.0);
    paper.colour = with(multiply(PAPER, colours.tint), PAPER_OPACITY);
    paper.accent = with(colours.cord, WASH_OPACITY);
    paper.extra =
        [(plan.paper().y - view.wash.y) * cell, WASH_SHARE * view.wash.half_height * cell, 0.0, 0.0];
    let mut behind = vec![silk, paper];
    for column in [plan.pace_column(), plan.play_column()] {
        let mut niche = Ornament::new(layout, Kind::Niche, sheet.rect(column), SMALL_PAD * cell);
        niche.shape[2] = COLUMN_RADIUS * cell;
        niche.colour = with(multiply(SHADE, colours.tint), SHADE_OPACITY);
        behind.push(niche);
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

    // Il petalo e la coppia si vedono solo dentro la loro colonna, e solo dove il rotolo è aperto.
    let hollow = |area| {
        let column = sheet.rect(area);
        Rect { height: (sheet.reveal.height - column.y).clamp(0.0, column.height), ..column }
    };
    // Il petalo oscilla un poco: la colonna lo taglia sopra e sotto, non ai lati.
    let fall = Rect { x: sheet.reveal.x, width: sheet.reveal.width, ..hollow(plan.pace_column()) };
    let mut sprites: Vec<([f32; 2], Sprite, Rect)> =
        view.flowers.iter().map(|sprite| (sheet.at(sprite.x, sprite.y), *sprite, sheet.reveal)).collect();
    sprites.push((sheet.at(view.petal.x, view.petal.y), view.petal, fall));
    let column = hollow(plan.play_column());
    sprites.extend(view.pair.iter().map(|sprite| (sheet.at(sprite.x, sprite.y), *sprite, column)));

    Drawing {
        reveal: sheet.reveal,
        behind,
        painted,
        letters: sheet.words(view),
        sprites,
        front: vec![rod, roller, left, right],
        cords: mount::hanging_cord(layout, outer, -mount::CORD_TOP * cell, colours.cord),
    }
}

/// Dove sta la carta nella finestra e quanto è srotolata.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sheet {
    /// Il centro della carta, in pixel.
    centre: [f32; 2],
    cell: f32,
    /// Il bordo superiore del rullo, in pixel: scende mentre il rotolo si srotola.
    roller: f32,
    reveal: Rect,
}

impl Sheet {
    /// La carta al centro della finestra; il rullo parte da sotto il bastone e scende fino a sotto
    /// la carta.
    fn new(layout: &Layout, view: &MenuView) -> Self {
        let window = layout.window;
        let cell = layout.cell;
        let centre = Self::centre(layout);
        let paper = view.sheet.paper();
        let bottom = centre[1] + paper.half_height * cell + ROLLER_TOP * cell;
        let top = mount::around(rect_at(centre, cell, paper), cell).y;
        let roller = top + (bottom - top) * view.unrolled.clamp(0.0, 1.0);
        let reveal =
            Rect { x: 0.0, y: 0.0, width: window.width, height: roller + ROLLER_HEIGHT * cell / 2.0 };
        Self { centre, cell, roller, reveal }
    }

    /// Il centro della carta: il centro della finestra.
    fn centre(layout: &Layout) -> [f32; 2] {
        [layout.window.width / 2.0, layout.window.height / 2.0]
    }

    /// Il punto della finestra, in pixel, che corrisponde a (x, y) della carta.
    fn at(&self, x: f32, y: f32) -> [f32; 2] {
        [self.centre[0] + x * self.cell, self.centre[1] - y * self.cell]
    }

    /// Il rettangolo della finestra, in pixel, che corrisponde a un'area della carta.
    fn rect(&self, area: Area) -> Rect {
        rect_at(self.centre, self.cell, area)
    }

    /// Un tratto da (x, y) a (x, y) della carta, largo `width` celle, con il corpo `body`
    /// e l'attacco `dark`.
    fn stroke(&self, brush: &mut Brush, from: [f32; 2], to: [f32; 2], width: f32, colours: Ink) -> Mark {
        let (body, dark, opacity) = colours;
        let mark =
            brush.stroke(self.at(from[0], from[1]), self.at(to[0], to[1]), width * self.cell, body, opacity);
        Mark { dark, ..mark }
    }

    /// La linea di base di una riga di testo alto `size` celle per em, centrata in altezza su (x, y)
    /// della carta: a metà delle maiuscole.
    fn baseline(&self, x: f32, y: f32, size: f32) -> [f32; 2] {
        let [x, y] = self.at(x, y);
        [x, y + CAP_HEIGHT / UNITS_PER_EM / 2.0 * size * self.cell]
    }

    /// Il testo: il titolo in alto, tenue; per ogni riga il nome e il valore, pieni nella riga
    /// scelta e sbiaditi nelle altre; attorno al valore della riga scelta i segni ‹ ›, accennati
    /// appena dove il valore è alla fine della scala.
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

    /// Le foglie della velocità lungo il loro rametto.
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

    /// Il ramo dell'uccellino, con due rametti e due gemme del colore della stagione.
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

    /// L'uccellino, rivolto a sinistra: zampe, coda, corpo, petto, testa, ala, becco e occhio. Da
    /// sveglio tiene la testa alta, ha l'occhio aperto e ogni tanto canta. Addormentato si fa una
    /// palla di piume più grigia, con la testa girata sotto l'ala e la coda bassa, e sopra di lui
    /// sorge una falce di luna.
    fn bird(&self, brush: &mut Brush, bird: Bird, moon: [f32; 3]) -> Vec<Mark> {
        let (x, y) = (bird.x, bird.y);
        let size = BIRD_SCALE;
        let at = |dx: f32, dy: f32| [x + dx * size, y + dy * size];
        let awake = bird.awake.clamp(0.0, 1.0);
        let asleep = 1.0 - awake;
        let puff = bird.breath;
        let ink = (INK, INK, 0.9);
        // Le parti di chi è sveglio si vedono quanto è sveglio, quelle di chi dorme il resto: il
        // passaggio è una dissolvenza lenta tra le due sagome.
        let fade = |(body, dark, opacity): Ink, amount: f32| (body, dark, opacity * amount);
        let olive = (OLIVE, OLIVE_DARK, 0.95);
        let wing = (WING, OLIVE_DARK, 0.95);
        let belly = (BELLY, BELLY_DARK, 0.95);
        // Chi dorme perde un po' del suo verde.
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
            // Sveglio: affusolato, la testa alta davanti.
            line(at(0.27, 0.24), at(0.62, 0.15), 0.11, fade(wing, awake)),
            line(at(-0.17, 0.27), at(0.43, 0.2), 0.36 * puff, fade(olive, awake)),
            line(at(-0.13, 0.2), at(0.22, 0.13), 0.2 * puff, fade(belly, awake)),
            line(at(hx + 0.09, hy + 0.01), at(hx - 0.15, hy - 0.02), 0.25, fade(olive, awake)),
            line(at(-0.01, 0.33), at(0.39, 0.24), 0.17, fade(wing, awake)),
            // Addormentato: la coda bassa, e una palla di piume con la testa girata sul dorso,
            // nascosta sotto l'ala.
            line(at(0.3, 0.17), at(0.6, 0.04), 0.1, grey(wing)),
        ];
        let (body, dark, opacity) = grey(olive);
        // La testa resta sotto il colmo della palla, perché la palla non salga fino alle parole.
        marks.extend(self.disk(at(0.19, 0.46), 0.14 * size, (mix(body, dark, 0.3), opacity)));
        marks.extend(self.disk(at(0.13, 0.33), 0.26 * size * puff, (body, opacity)));
        let (light, _, _) = grey(belly);
        marks.extend(self.disk(at(0.0, 0.25), 0.14 * size * puff, (light, opacity)));
        marks.push(line(at(-0.04, 0.42), at(0.42, 0.27), 0.2, grey(wing)));
        // Il becco infilato tra le piume del dorso: ne spunta la punta, verso la coda.
        marks.push(line(at(0.22, 0.52), at(0.33, 0.48), 0.04, (dark, dark, 0.9 * asleep)));
        // Il becco e l'occhio si vedono solo da sveglio.
        let beak = (INK, INK, 0.9 * awake);
        marks.push(line(at(hx - 0.12, hy - 0.01), at(hx - 0.23, hy - 0.03), 0.045, beak));
        let [ex, ey] = at(hx - 0.04, hy + 0.02);
        marks.extend(self.arc([ex, ey], 0.045 * size, (0.0, TAU), 0.022 * size, (EYE_RING, awake)));
        marks.push(line([ex + 0.013, ey], [ex - 0.013, ey], 0.05, (INK, INK, awake)));

        // Il canto: tre trattini davanti al becco, che vanno e vengono.
        let beak = at(hx - 0.23, hy - 0.03);
        for turn in [-0.45_f32, 0.0, 0.45] {
            let (dy, dx) = (PI + turn).sin_cos();
            let from = [beak[0] + 0.12 * size * dx, beak[1] + 0.12 * size * dy];
            let to = [beak[0] + 0.24 * size * dx, beak[1] + 0.24 * size * dy];
            marks.push(self.stroke(brush, from, to, 0.035 * size, (INK, INK, SONG_OPACITY * bird.song)));
        }

        // La luna di chi dorme: una falce sottile dietro la coda, più spessa a metà.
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

    /// L'atlante: la terra a puntini tenui, poi un punto d'inchiostro per ogni arena, che si fa
    /// fiorellino del colore del cordino quanto più è l'arena scelta.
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

    /// Un tondo pieno con centro in (x, y) della carta e raggio in celle. Un pezzo di cordino lungo
    /// quanto è largo è un quadrato dagli angoli molto tondi: due, uno girato di un ottavo di giro
    /// sull'altro, fanno un tondo appena mosso, come le piume.
    fn disk(&self, centre: [f32; 2], radius: f32, (colour, opacity): ([f32; 3], f32)) -> Vec<Mark> {
        let [cx, cy] = self.at(centre[0], centre[1]);
        let radius = radius * self.cell;
        [0.0, PI / 4.0]
            .into_iter()
            .flat_map(|turn: f32| {
                // Un pezzo di cordino è lungo il doppio del passo tra i suoi due punti.
                let (dy, dx) = turn.sin_cos();
                let along = |t: f32| [cx + radius * (t - 0.5) * dx, cy + radius * (t - 0.5) * dy];
                ink::cord(along, 1, 2.0 * radius, colour)
            })
            .map(|mark| Mark { opacity, ..mark })
            .collect()
    }

    /// Un filo lungo un arco di cerchio con centro in (x, y) della carta: raggio e spessore in
    /// celle, angoli in radianti in senso orario sullo schermo.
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
        pieces.into_iter().map(|mark| Mark { opacity, ..mark }).collect()
    }
}

/// Il colore del corpo, quello dell'attacco e l'opacità di un tratto.
type Ink = ([f32; 3], [f32; 3], f32);

/// L'area della carta con centro in `centre` pixel, in pixel.
fn rect_at(centre: [f32; 2], cell: f32, area: Area) -> Rect {
    Rect {
        x: centre[0] + (area.x - area.half_width) * cell,
        y: centre[1] - (area.y + area.half_height) * cell,
        width: 2.0 * area.half_width * cell,
        height: 2.0 * area.half_height * cell,
    }
}

/// Un valore tra `low` e `high`: `t` va da 0 a 1.
fn between((low, high): (f32, f32), t: f32) -> f32 {
    low + (high - low) * t
}

/// Un colore tra `from` e `to`: `t` va da 0 a 1.
fn mix(from: [f32; 3], to: [f32; 3], t: f32) -> [f32; 3] {
    core::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * t)
}

#[cfg(test)]
mod tests;
