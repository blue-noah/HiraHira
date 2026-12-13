//! Il campo montato come un rotolo da appendere (kakejiku) e il pannello come una tavoletta votiva
//! (ema), tutto disegnato dal codice (ADR 0016).
//!
//! Le superfici (seta con il motivo della stagione, strisce dorate, bastone, rullo e pomoli,
//! velo del campo, tavoletta, sedi delle anteprime, foschia) sono quadrilateri riempiti da uno
//! shader a campi di distanza, `mount.wgsl`: qui si decidono soltanto dove stanno, i colori e i
//! parametri. I segni a mano (cordini, nodo, divisore, cifre) sono tratti di [`ink`].
//!
//! Tutto è tenue di proposito: i fiori restano la cosa più contrastata dello schermo. Le misure
//! sono in celle del campo.

use hirahira_core::Season;
use hirahira_game::Background;

use crate::digits;
use crate::ink::{self, Mark, Stroke};
use crate::layout::{Layout, Rect};
use hirahira_garden::Rgb;

/// Un quadrilatero della montatura, riempito dallo shader secondo il suo [`Kind`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ornament {
    /// Il centro, in coordinate normalizzate del dispositivo.
    pub centre: [f32; 2],
    /// Metà dei lati, in coordinate normalizzate del dispositivo.
    pub half: [f32; 2],
    /// Metà dei lati, in pixel: lo shader lavora in pixel dal centro, y verso il basso.
    pub size: [f32; 2],
    /// Che cosa disegna.
    pub kind: Kind,
    /// Il lato di una cella, in pixel: la scala dei motivi e delle ombre.
    pub cell: f32,
    /// Metà dei lati della forma, in pixel, e due misure che dipendono dal genere.
    pub shape: [f32; 4],
    /// Altre misure che dipendono dal genere.
    pub extra: [f32; 4],
    /// Il colore principale in sRGB e la sua opacità.
    pub colour: [f32; 4],
    /// Il colore secondario e la sua opacità.
    pub accent: [f32; 4],
    /// Quanto spegnere il colore verso i grigi, da 0 a 1: in pausa.
    pub grey: f32,
    /// Quanto si vede, da 0 a 1: la tavoletta quasi svanisce mentre il menu è aperto.
    pub opacity: f32,
}

/// Che cosa disegna un [`Ornament`]. Il numero è quello che legge lo shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// La seta attorno al campo, con il motivo, il cielo, le strisce e i filetti dorati.
    /// `shape.zw`: metà dei lati del campo; `extra`: lo scarto verticale del campo dal centro,
    /// i due motivi e quanto si vede il secondo.
    Silk = 0,
    /// Il velo dentro il campo, con i fili delle colonne. `extra.x`: le colonne.
    Veil = 1,
    /// Il bastone in alto e il rullo in basso, laccati.
    Rod = 2,
    /// Un pomolo del rullo.
    Knob = 3,
    /// La tavoletta: `shape.zw` il tettuccio e il raggio degli angoli in basso; `extra.xy` il foro
    /// dall'alto e lo spessore del tettuccio.
    Ema = 4,
    /// Una sede incavata nel legno. `shape.z`: il raggio degli angoli.
    Niche = 5,
    /// La foschia che sfuma la riga nascosta, sopra i fiori.
    Mist = 6,
    /// La carta del menu (washi), con una velatura del colore della stagione sulla riga scelta.
    /// `extra.xy`: il centro della velatura dal centro della carta, verso il basso, e metà della sua
    /// altezza.
    Paper = 7,
}

impl Ornament {
    /// La dimensione di un ornamento nel buffer della GPU.
    pub const SIZE: usize = 26 * 4;

    /// I byte da copiare nel buffer della GPU, nell'ordine dello shader.
    pub fn write(&self, out: &mut Vec<u8>) {
        let floats = [self.centre, self.half, self.size, [f32::from(self.kind as u8), self.cell]]
            .into_iter()
            .flatten()
            .chain(self.shape)
            .chain(self.extra)
            .chain(self.colour)
            .chain(self.accent)
            .chain([self.grey, self.opacity]);
        for value in floats {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }

    /// Un ornamento di genere `kind` per la forma `rect`, con un margine `pad` per ombre e sbavature.
    pub(crate) fn new(layout: &Layout, kind: Kind, rect: Rect, pad: f32) -> Self {
        let window = layout.window;
        let (half_width, half_height) = (rect.width / 2.0, rect.height / 2.0);
        let size = [half_width + pad, half_height + pad];
        let (x, y) = (rect.x + half_width, rect.y + half_height);
        Self {
            centre: [x * 2.0 / window.width - 1.0, 1.0 - y * 2.0 / window.height],
            half: [size[0] * 2.0 / window.width, size[1] * 2.0 / window.height],
            size,
            kind,
            cell: layout.cell,
            shape: [half_width, half_height, 0.0, 0.0],
            extra: [0.0; 4],
            colour: [0.0; 4],
            accent: [0.0; 4],
            grey: 0.0,
            opacity: 1.0,
        }
    }
}

/// Il motivo tessuto nella seta. Il numero è quello che legge lo shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motif {
    /// Foglie di canapa: triangoli divisi dai raggi verso il centro. Primavera.
    Asanoha = 0,
    /// Onde del mare azzurro: archi concentrici a scaglie. Estate.
    Seigaiha = 1,
    /// I sette tesori: cerchi che si intrecciano. Autunno.
    Shippo = 2,
    /// Il guscio della tartaruga: esagoni con un esagono dentro. Inverno.
    Kikko = 3,
}

/// I colori e il motivo di una stagione.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Dress {
    /// La seta della montatura.
    silk: Rgb,
    /// La luce del cielo del rotolo e della foschia.
    glow: Rgb,
    /// Il cordino, il nodo e il fiorellino del divisore.
    cord: Rgb,
    /// Il velo dentro il campo: un'ombra appena tinta.
    veil: Rgb,
    motif: Motif,
}

/// Primavera rosa, estate verde acqua, autunno kaki, inverno argento.
const fn dress(season: Season) -> Dress {
    match season {
        Season::Spring => Dress {
            silk: [224, 189, 192],
            glow: [255, 223, 224],
            cord: [211, 109, 134],
            veil: [38, 25, 25],
            motif: Motif::Asanoha,
        },
        Season::Summer => Dress {
            silk: [145, 184, 172],
            glow: [214, 240, 214],
            cord: [42, 127, 136],
            veil: [22, 32, 24],
            motif: Motif::Seigaiha,
        },
        Season::Autumn => Dress {
            silk: [200, 157, 129],
            glow: [251, 220, 182],
            cord: [195, 82, 57],
            veil: [36, 27, 19],
            motif: Motif::Shippo,
        },
        Season::Winter => Dress {
            silk: [191, 204, 216],
            glow: [219, 243, 255],
            cord: [174, 59, 75],
            veil: [21, 30, 38],
            motif: Motif::Kikko,
        },
    }
}

/// I colori della scena: quelli della stagione, sfumati da quella prima durante il cambio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Colours {
    pub(crate) silk: [f32; 3],
    pub(crate) glow: [f32; 3],
    pub(crate) cord: [f32; 3],
    pub(crate) veil: [f32; 3],
    /// Il motivo di prima, quello nuovo e quanto si vede il nuovo.
    pub(crate) motifs: [f32; 3],
    /// La luce della stagione, che scalda o raffredda il legno come i fiori.
    pub(crate) tint: [f32; 3],
}

impl Colours {
    pub(crate) fn of(background: &Background) -> Self {
        let (before, after, mix) = (dress(background.previous), dress(background.season), background.mix);
        let blend = |from: Rgb, to: Rgb| {
            core::array::from_fn(|channel| {
                let (from, to) = (f32::from(from[channel]), f32::from(to[channel]));
                (from + (to - from) * mix) / 255.0
            })
        };
        Self {
            silk: blend(before.silk, after.silk),
            glow: blend(before.glow, after.glow),
            cord: blend(before.cord, after.cord),
            veil: blend(before.veil, after.veil),
            motifs: [f32::from(before.motif as u8), f32::from(after.motif as u8), mix],
            tint: background.tint,
        }
    }
}

/// La seta è velata: lascia passare un po' di giardino.
const SILK_OPACITY: f32 = 0.62;
/// Il velo del campo: scurisce il giardino come il pannello di prima, con la tinta della stagione.
const VEIL_OPACITY: f32 = 0.38;
/// La luce del cielo del rotolo.
const GLOW_OPACITY: f32 = 0.3;
/// La foschia sulla riga nascosta, nel punto più denso.
const MIST_OPACITY: f32 = 0.42;
/// Il legno della tavoletta: chiaro ma non bianco, appena velato.
const WOOD: [f32; 3] = [0.7, 0.62, 0.52];
const WOOD_OPACITY: f32 = 0.95;
/// Il tettuccio, più scuro.
const ROOF: [f32; 3] = [0.45, 0.32, 0.25];
/// Le sedi delle anteprime, incavate: il legno in ombra.
const NICHE: [f32; 3] = [0.46, 0.37, 0.3];
const NICHE_OPACITY: f32 = 0.55;
/// L'inchiostro sumi delle cifre e del divisore: un nero caldo, più denso all'attacco.
pub(crate) const INK: [f32; 3] = [0.15, 0.11, 0.09];
pub(crate) const INK_DARK: [f32; 3] = [0.07, 0.05, 0.04];
const INK_OPACITY: f32 = 0.88;
pub(crate) const INK_GRAIN: f32 = 0.55;
pub(crate) const INK_RIM: f32 = 0.5;
/// L'oro opaco del bottone del fiorellino.
const GOLD: [f32; 3] = [0.82, 0.71, 0.45];

/// Quanto la seta sporge attorno al campo: ai lati, in alto (il cielo) e in basso.
const MOUNT_SIDE: f32 = 0.28;
const MOUNT_TOP: f32 = 0.62;
const MOUNT_BOTTOM: f32 = 0.3;
/// Il margine dei quadrilateri della seta, per l'ombra.
const SILK_PAD: f32 = 0.3;
/// Il bastone in alto: quanto sporge dalla seta, quanto è alto e dove sta sopra la seta.
const ROD_OVERHANG: f32 = 0.06;
pub(crate) const ROD_HEIGHT: f32 = 0.11;
/// Il rullo in basso: dove sta sotto il campo, quanto è alto e quanto sporge.
pub(crate) const ROLLER_TOP: f32 = 0.25;
pub(crate) const ROLLER_HEIGHT: f32 = 0.15;
const ROLLER_OVERHANG: f32 = 0.02;
/// I pomoli alle estremità del rullo.
const KNOB_WIDTH: f32 = 0.19;
const KNOB_HEIGHT: f32 = 0.26;
/// Il margine dei quadrilateri piccoli, per l'ombra.
pub(crate) const SMALL_PAD: f32 = 0.08;
/// La foschia scende per questa altezza dentro il campo.
const MIST_DEPTH: f32 = 0.3;

/// La tavoletta: quanto sporge ai lati del pannello, il tettuccio, il raggio degli angoli in basso,
/// il foro dall'alto e lo spessore del tettuccio.
const EMA_SIDE: f32 = 0.14;
const EMA_ROOF: f32 = 0.55;
const EMA_RADIUS: f32 = 0.08;
const EMA_HOLE: f32 = 0.4;
const EMA_BAND: f32 = 0.15;
const EMA_PAD: f32 = 0.25;
/// Dove cominciano le sedi, dall'alto del pannello.
const SLOTS_TOP: f32 = 0.35;
/// Le sedi: il centro dei fiori, il centro del perno e del satellite, la scala, e il riquadro
/// incavato (x, y, larghezza, altezza), tutto dall'alto a sinistra delle sedi.
const SLOTS: [([f32; 4], [f32; 4]); 2] =
    [([0.99, 1.95, 1.05, 0.9], [0.42, 0.42, 1.14, 2.16]), ([2.28, 2.09, 1.39, 0.7], [1.8, 0.9, 0.96, 1.68])];
const NICHE_RADIUS: f32 = 0.2;
/// Il divisore e il punteggio, dall'alto del pannello.
const DIVIDER: f32 = 3.2;
const SCORE_TOP: f32 = 3.45;
const SCORE_HEIGHT: f32 = 0.62;

/// I cordini: spessore, e quanto sopra la finestra si annodano.
const CORD_WIDTH: f32 = 0.028;
const KNOT_WIDTH: f32 = 0.034;
pub(crate) const CORD_TOP: f32 = 0.2;
/// Quanto sopra il fondo della tavoletta si lega il cordino del rotolo, quando ne pende.
const HOOK_DEPTH: f32 = 0.05;

/// Le parti del rotolo e della tavoletta sotto i fiori, nell'ordine in cui disegnarle.
#[must_use]
pub fn behind(layout: &Layout, background: &Background) -> Vec<Ornament> {
    let colours = Colours::of(background);
    let cell = layout.cell;
    let board = layout.board;

    let mut veil = Ornament::new(layout, Kind::Veil, board, 0.0);
    veil.extra[0] = f32::from(hirahira_core::COLUMNS);
    veil.colour = with(colours.veil, VEIL_OPACITY);
    veil.accent = with(colours.glow, 1.0);

    let roller_top = board.y + board.height + ROLLER_TOP * cell;
    let [silk, rod, roller, left, right] = scroll(layout, &colours, board, roller_top);
    let small = SMALL_PAD * cell;
    let mut ornaments = vec![silk, veil, rod, roller, left, right];

    let tint = colours.tint;
    let mut ema = Ornament::new(layout, Kind::Ema, ema(layout), EMA_PAD * cell);
    ema.shape[2..].copy_from_slice(&[EMA_ROOF * cell, EMA_RADIUS * cell]);
    ema.extra = [EMA_HOLE * cell, EMA_BAND * cell, 0.0, 0.0];
    ema.colour = with(multiply(WOOD, tint), WOOD_OPACITY);
    ema.accent = with(multiply(ROOF, tint), 1.0);
    ornaments.push(ema);
    for (_, [x, y, width, height]) in SLOTS {
        let (left, top) = slots_origin(layout);
        let rect = Rect { x: left + x * cell, y: top + y * cell, width: width * cell, height: height * cell };
        let mut niche = Ornament::new(layout, Kind::Niche, rect, small);
        niche.shape[2] = NICHE_RADIUS * cell;
        niche.colour = with(multiply(NICHE, tint), NICHE_OPACITY);
        ornaments.push(niche);
    }
    ornaments
}

/// Un rotolo appeso attorno a `hole`: la seta con il motivo, il cielo e le strisce dorate, il
/// bastone in alto, il rullo con il bordo superiore a `roller_top` e i suoi due pomoli.
pub(crate) fn scroll(layout: &Layout, colours: &Colours, hole: Rect, roller_top: f32) -> [Ornament; 5] {
    let cell = layout.cell;
    let outer = around(hole, cell);
    let mut silk = Ornament::new(layout, Kind::Silk, outer, SILK_PAD * cell);
    let hole_offset = (hole.y + hole.height / 2.0) - (outer.y + outer.height / 2.0);
    silk.shape[2..].copy_from_slice(&[hole.width / 2.0, hole.height / 2.0]);
    silk.extra = [hole_offset, colours.motifs[0], colours.motifs[1], colours.motifs[2]];
    silk.colour = with(colours.silk, SILK_OPACITY);
    silk.accent = with(colours.glow, GLOW_OPACITY);

    let rod = Rect {
        x: outer.x - ROD_OVERHANG * cell,
        y: outer.y - ROD_HEIGHT * cell,
        width: outer.width + 2.0 * ROD_OVERHANG * cell,
        height: ROD_HEIGHT * cell,
    };
    let roller = Rect {
        x: outer.x - ROLLER_OVERHANG * cell,
        y: roller_top,
        width: outer.width + 2.0 * ROLLER_OVERHANG * cell,
        height: ROLLER_HEIGHT * cell,
    };
    let knob = |x: f32| Rect {
        x,
        y: roller.y + (roller.height - KNOB_HEIGHT * cell) / 2.0,
        width: KNOB_WIDTH * cell,
        height: KNOB_HEIGHT * cell,
    };
    let small = SMALL_PAD * cell;
    [
        silk,
        Ornament::new(layout, Kind::Rod, rod, small),
        Ornament::new(layout, Kind::Rod, roller, small),
        Ornament::new(layout, Kind::Knob, knob(roller.x - KNOB_WIDTH * cell), small),
        Ornament::new(layout, Kind::Knob, knob(roller.x + roller.width), small),
    ]
}

/// La foschia che sfuma la riga nascosta: i fiori che entrano emergono dalla seta invece di
/// spuntare da una riga dritta. Va sopra i fiori del campo.
#[must_use]
pub fn mist(layout: &Layout, background: &Background) -> Ornament {
    let board = layout.board;
    let rect = Rect { x: board.x, y: board.y, width: board.width, height: MIST_DEPTH * layout.cell };
    let mut mist = Ornament::new(layout, Kind::Mist, rect, 0.0);
    mist.colour = with(Colours::of(background).glow, MIST_OPACITY);
    mist
}

/// Dove sta una delle prossime coppie, in pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// Il centro dei due fiori, in orizzontale.
    pub x: f32,
    /// Il centro del perno.
    pub pivot: f32,
    /// Il centro del satellite, sopra il perno.
    pub satellite: f32,
    /// La scala dei fiori: la coppia dopo è più piccola.
    pub scale: f32,
}

/// Le sedi delle prossime due coppie, ognuna nel suo incavo della tavoletta.
#[must_use]
pub fn slots(layout: &Layout) -> [Slot; 2] {
    let (left, top) = slots_origin(layout);
    let cell = layout.cell;
    SLOTS.map(|([x, pivot, satellite, scale], _)| Slot {
        x: left + x * cell,
        pivot: top + pivot * cell,
        satellite: top + satellite * cell,
        scale,
    })
}

/// Il cordino del rotolo: a un chiodo sopra la finestra. Quando la tavoletta sta sopra il campo,
/// il rotolo pende dal fondo della tavoletta.
#[must_use]
pub fn scroll_marks(layout: &Layout, background: &Background) -> Vec<Mark> {
    let cell = layout.cell;
    let tablet = ema(layout);
    let hook =
        if layout.is_stacked() { tablet.y + tablet.height - HOOK_DEPTH * cell } else { -CORD_TOP * cell };
    hanging_cord(layout, around(layout.board, cell), hook, Colours::of(background).cord)
}

/// I segni a mano della tavoletta: il cordino e il nodo, il divisore con il fiorellino della
/// stagione e il punteggio. Prima i cordini, poi i tratti di pennello.
#[must_use]
pub fn tablet_marks(layout: &Layout, background: &Background, score: u32) -> Vec<Mark> {
    let colours = Colours::of(background);
    let cell = layout.cell;
    let mut marks = Vec::new();
    let tablet = ema(layout);

    // Il cordino della tavoletta, dal foro allo stesso modo.
    let hole = [tablet.x + tablet.width / 2.0, tablet.y + EMA_HOLE * cell];
    for side in [-1.0, 1.0] {
        let start = [hole[0] + side * 0.03 * cell, hole[1]];
        let control = [hole[0] + side * 0.1 * cell, tablet.y - 0.2 * cell];
        let end = [hole[0] + side * 0.04 * cell, -CORD_TOP * cell];
        marks.extend(ink::cord(
            |t| ink::quadratic(start, control, end, t),
            16,
            CORD_WIDTH * cell,
            colours.cord,
        ));
    }

    // Il nodo: due anelli, due code e il nodo stretto in mezzo.
    let width = KNOT_WIDTH * cell;
    for side in [-1.0_f32, 1.0] {
        let centre = [hole[0] + side * 0.2 * cell, hole[1] + 0.02 * cell];
        let (sin, cos) = (side * 0.25).sin_cos();
        let loop_at = |t: f32| {
            let (y, x) = (t * core::f32::consts::TAU).sin_cos();
            let (x, y) = (x * 0.17 * cell, y * 0.08 * cell);
            [centre[0] + x * cos - y * sin, centre[1] + x * sin + y * cos]
        };
        marks.extend(ink::cord(loop_at, 20, width, colours.cord));
        let start = [hole[0] + side * 0.04 * cell, hole[1] + 0.06 * cell];
        let control = [hole[0] + side * 0.1 * cell, hole[1] + 0.18 * cell];
        let end = [hole[0] + side * 0.16 * cell, hole[1] + 0.28 * cell];
        marks.extend(ink::cord(|t| ink::quadratic(start, control, end, t), 8, width, colours.cord));
    }
    let knot = [hole[0], hole[1] - 0.05 * cell];
    marks.extend(ink::cord(|t| [knot[0], knot[1] + t * 0.11 * cell], 1, 0.1 * cell, colours.cord));

    // Il divisore: due pennellate che si allontanano da un fiorellino della stagione.
    let panel = layout.panel;
    let (x, y) = (panel.x + panel.width / 2.0, panel.y + DIVIDER * cell);
    let mut brush = Brush::default();
    marks.push(brush.stroke([x - 0.95 * cell, y + 0.02 * cell], [x - 0.27 * cell, y], 0.05 * cell, INK, 0.7));
    marks.push(brush.stroke([x + 0.27 * cell, y], [x + 0.95 * cell, y - 0.02 * cell], 0.05 * cell, INK, 0.7));
    marks.extend(little_flower(&mut brush, [x, y], cell, colours.cord));

    // Il punteggio, a pennello.
    let height = SCORE_HEIGHT * cell;
    for line in digits::lines(score, (x, panel.y + SCORE_TOP * cell), height) {
        let width = if line.across { 0.15 } else { 0.2 } * height;
        marks.push(brush.stroke(line.from, line.to, width, INK, INK_OPACITY));
    }
    marks
}

/// Il pennello dei segni a inchiostro: ogni tratto ha le sue pennellate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Brush {
    seed: f32,
}

impl Brush {
    /// Un tratto da `from` a `to`, largo `width` pixel, con l'attacco d'inchiostro scuro.
    pub(crate) fn stroke(
        &mut self,
        from: [f32; 2],
        to: [f32; 2],
        width: f32,
        colour: [f32; 3],
        opacity: f32,
    ) -> Mark {
        self.seed = (self.seed + 0.618_034).fract();
        Mark {
            stroke: Stroke::Brush,
            from,
            to,
            width,
            dark: INK_DARK,
            body: colour,
            opacity,
            grain: INK_GRAIN,
            rim: INK_RIM,
            seed: self.seed,
        }
    }
}

/// Un fiorellino a cinque petali del colore `colour`, con il bottone d'oro, centrato in `centre`:
/// ogni petalo è un tratto che parte dalla punta.
pub(crate) fn little_flower(brush: &mut Brush, [x, y]: [f32; 2], cell: f32, colour: [f32; 3]) -> Vec<Mark> {
    let mut marks: Vec<Mark> = (0..5_u8)
        .map(|petal| {
            let angle = f32::from(petal) * core::f32::consts::TAU / 5.0;
            let (dx, dy) = (angle.sin(), -angle.cos());
            let tip = [x + dx * 0.14 * cell, y + dy * 0.14 * cell];
            let heart = [x + dx * 0.035 * cell, y + dy * 0.035 * cell];
            Mark { dark: colour, ..brush.stroke(tip, heart, 0.11 * cell, colour, 0.85) }
        })
        .collect();
    let button = brush.stroke([x, y - 0.02 * cell], [x, y + 0.02 * cell], 0.04 * cell, GOLD, 0.95);
    marks.push(Mark { dark: GOLD, ..button });
    marks
}

/// Il cordino di un rotolo che ha la seta in `outer`: due capi dal bastone a un chiodo all'altezza
/// `hook`, in pixel.
pub(crate) fn hanging_cord(layout: &Layout, outer: Rect, hook: f32, colour: [f32; 3]) -> Vec<Mark> {
    let cell = layout.cell;
    let rod_top = outer.y - ROD_HEIGHT * cell;
    let nail = [outer.x + outer.width / 2.0, hook];
    [0.22, 0.78]
        .into_iter()
        .flat_map(|share| {
            let start = [outer.x + outer.width * share, rod_top];
            let control = [start[0] + (nail[0] - start[0]) * 0.55, rod_top + (nail[1] - rod_top) * 0.35];
            ink::cord(|t| ink::quadratic(start, control, nail, t), 24, CORD_WIDTH * cell, colour)
        })
        .collect()
}

/// La seta attorno a `hole`, senza l'ombra: più alta sopra, dove fa da cielo.
pub(crate) fn around(hole: Rect, cell: f32) -> Rect {
    Rect {
        x: hole.x - MOUNT_SIDE * cell,
        y: hole.y - MOUNT_TOP * cell,
        width: hole.width + 2.0 * MOUNT_SIDE * cell,
        height: hole.height + (MOUNT_TOP + MOUNT_BOTTOM) * cell,
    }
}

/// La tavoletta: sporge appena ai lati del pannello, dalla punta del tettuccio al fondo.
fn ema(layout: &Layout) -> Rect {
    let panel = layout.panel;
    let side = EMA_SIDE * layout.cell;
    Rect { x: panel.x - side, y: panel.y, width: panel.width + 2.0 * side, height: panel.height }
}

/// L'angolo in alto a sinistra delle sedi.
fn slots_origin(layout: &Layout) -> (f32, f32) {
    (layout.panel.x, layout.panel.y + SLOTS_TOP * layout.cell)
}

pub(crate) fn with([red, green, blue]: [f32; 3], alpha: f32) -> [f32; 4] {
    [red, green, blue, alpha]
}

pub(crate) fn multiply(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] * right[0], left[1] * right[1], left[2] * right[2]]
}

#[cfg(test)]
mod tests;
