//! Il menu (piano `fiori-di-stagione.md`, sezione 6): ogni riga ha il suo nome e il suo valore
//! scritti in inglese, e sotto un'immagine che lo illustra (ADR 0021). Si usa con la tastiera, con
//! il mouse o toccandolo.
//!
//! In alto il titolo; poi le righe, dall'alto:
//!
//! - **Blossoms**: quanti fiori sono in gioco; sotto, i sei fiori della stagione, aperti quelli in
//!   gioco e chiusi a bocciolo gli altri;
//! - **Pace**: il nome della velocità; sotto, un petalo che cade lungo una colonna, più o meno in
//!   fretta, e da una a cinque foglie;
//! - **Garden**: l'arena, solo quando il catalogo ne ha più di una; sotto, l'atlante a punti, con
//!   un punto per arena e quello scelto acceso (ADR 0022);
//! - **Ambience**: i suoni d'ambiente accesi o spenti; sotto, un uccellino sul ramo, che si
//!   addormenta quando sono spenti (ADR 0014);
//! - **Sound**: il suono acceso o spento;
//! - **Play**: comincia o riprende la partita; accanto, una coppia di fiori che scende.
//!
//! Qui stanno le scelte, la riga scelta e le transizioni; il menu dice cosa disegnare in
//! [`MenuView`], in celle dal centro della carta con y verso l'alto. Dove e come lo dice il
//! renderer, che non sa niente di tasti; l'app collega i tasti, il mouse e i tocchi e salva le
//! scelte (ADR 0013, ADR 0020). Un tocco, o un clic, arriva già in celle della carta: quale riga e
//! quale parola o immagine tocca si decide qui, con le stesse misure con cui il menu dice dove
//! disegnarle.

use core::f32::consts::TAU;
use core::time::Duration;

use hirahira_core::{Rules, Variety};
use hirahira_garden::{ARENAS, Arena};

use crate::motion::{between, ease_out, smoothstep};
use crate::scene::{Bloom, Image, Sprite, Tint};
use crate::session::TICK;
use crate::settings::{Pace, Settings};

/// Un tasto del menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Press {
    /// La riga sopra.
    Up,
    /// La riga sotto.
    Down,
    /// Meno: meno fiori, più piano, l'arena più a ovest, l'ambiente o il suono acceso o spento.
    Left,
    /// Di più: più fiori, più in fretta, l'arena più a est, l'ambiente o il suono acceso o spento.
    Right,
    /// Invio o spazio: sulla riga "Play" avvia, sull'ambiente o sul suono lo accende o lo spegne.
    Confirm,
    /// Esc: torna alla partita.
    Back,
}

/// Una riga del menu, dall'alto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    /// Quanti fiori sono in gioco.
    Blossoms,
    /// Quanto in fretta scendono.
    Pace,
    /// L'arena: c'è solo se il catalogo ne ha più di una.
    Garden,
    /// I suoni d'ambiente.
    Ambience,
    /// Il suono.
    Sound,
    /// Comincia o riprende la partita.
    Play,
}

impl Row {
    /// Tutte le righe, dall'alto. Con una sola arena la riga [`Row::Garden`] non si vede.
    pub const ALL: [Self; 6] =
        [Self::Blossoms, Self::Pace, Self::Garden, Self::Ambience, Self::Sound, Self::Play];

    /// La posizione della riga in [`Row::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Il nome della riga, scritto a sinistra.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Blossoms => "Blossoms",
            Self::Pace => "Pace",
            Self::Garden => "Garden",
            Self::Ambience => "Ambience",
            Self::Sound => "Sound",
            Self::Play => "Play",
        }
    }
}

/// Un valore di una delle righe `rows`, anche a metà strada tra due: `index` 0 è la prima in alto.
fn between_rows(rows: &[Row], index: f32, value: impl Fn(Row) -> f32) -> f32 {
    let last = rows.len() - 1;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "tra 0 e l'ultima riga")]
    let low = (index.max(0.0).floor() as usize).min(last);
    let high = (low + 1).min(last);
    let t = (index - f32::from(u8::try_from(low).unwrap_or(0))).clamp(0.0, 1.0);
    between((value(rows[low]), value(rows[high])), t)
}

/// La disposizione della carta: le righe che si vedono e dove stanno. Senza atlante è quella di
/// sempre; con l'atlante, quando le arene sono più di una, la riga [`Row::Garden`] entra sotto la
/// velocità e la carta si allunga: le righe sopra salgono, quelle sotto scendono.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sheet {
    atlas: bool,
}

impl Sheet {
    /// La carta con una sola arena: cinque righe, senza atlante.
    pub const PLAIN: Self = Self { atlas: false };
    /// La carta con più arene: sei righe, con l'atlante.
    pub const ATLAS: Self = Self { atlas: true };

    /// La carta per un catalogo con `arenas` arene.
    #[must_use]
    pub const fn for_arenas(arenas: usize) -> Self {
        Self { atlas: arenas > 1 }
    }

    /// La carta ha la riga dell'atlante.
    #[must_use]
    pub const fn has_atlas(self) -> bool {
        self.atlas
    }

    /// Le righe che si vedono, dall'alto.
    #[must_use]
    pub const fn rows(self) -> &'static [Row] {
        if self.atlas { &Row::ALL } else { &PLAIN_ROWS }
    }

    /// La carta: un rotolo alto, con il titolo e le righe una sotto l'altra.
    #[must_use]
    pub const fn paper(self) -> Area {
        Area { half_height: PAPER_HALF_HEIGHT + self.lift(), ..PAPER }
    }

    /// Il centro della riga del titolo, in verticale.
    #[must_use]
    pub const fn title_y(self) -> f32 {
        TITLE_Y + self.lift()
    }

    /// Il centro della riga di testo, in celle dal centro della carta.
    #[must_use]
    pub const fn y(self, row: Row) -> f32 {
        PLACES[row.index()].0 + self.shift(row)
    }

    /// Tutta la riga, con la sua immagine: dove la sceglie il mouse o un tocco. Le righe si
    /// toccano una con l'altra e vanno da un bordo all'altro della carta.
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

    /// La colonna lungo cui cade il petalo della velocità.
    #[must_use]
    pub const fn pace_column(self) -> Area {
        Area { y: PACE_Y + self.shift(Row::Pace), ..PACE_COLUMN }
    }

    /// La colonna dove scende la coppia di "Play", al posto del valore.
    #[must_use]
    pub const fn play_column(self) -> Area {
        Area { y: self.y(Row::Play), ..PLAY_COLUMN }
    }

    /// Dove sta l'atlante, sotto le parole della riga [`Row::Garden`].
    #[must_use]
    pub const fn atlas(self) -> Area {
        ATLAS
    }

    /// Quanto la carta con l'atlante si allunga sopra e sotto.
    const fn lift(self) -> f32 {
        if self.atlas { GARDEN_HALF } else { 0.0 }
    }

    /// Quanto sale o scende una riga per far posto all'atlante.
    const fn shift(self, row: Row) -> f32 {
        let garden = Row::Garden.index();
        if !self.atlas || row.index() == garden {
            0.0
        } else if row.index() < garden {
            GARDEN_HALF
        } else {
            -GARDEN_HALF
        }
    }

    /// La riga sopra `row`, ferma alla prima.
    fn above(self, row: Row) -> Row {
        let rows = self.rows();
        rows[self.position(row).saturating_sub(1)]
    }

    /// La riga sotto `row`, ferma all'ultima.
    fn below(self, row: Row) -> Row {
        let rows = self.rows();
        rows[(self.position(row) + 1).min(rows.len() - 1)]
    }

    /// Dove sta `row` tra le righe che si vedono, dall'alto.
    fn position(self, row: Row) -> usize {
        self.rows().iter().position(|other| *other == row).unwrap_or(0)
    }
}

/// Le righe della carta senza atlante.
const PLAIN_ROWS: [Row; 5] = [Row::Blossoms, Row::Pace, Row::Ambience, Row::Sound, Row::Play];

/// Un punto dell'atlante: un'arena.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    /// Il centro, in celle dal centro della carta.
    pub x: f32,
    /// Il centro, in verticale.
    pub y: f32,
    /// Quanto è acceso, da 0, un punto d'inchiostro tenue, a 1, l'arena scelta.
    pub lit: f32,
}

/// L'atlante a punti della riga [`Row::Garden`]: i continenti stilizzati, senza bandiere né
/// confini, e un punto per arena. È una carta equirettangolare tagliata ai poli.
#[derive(Clone, Debug, PartialEq)]
pub struct Atlas {
    /// Dove sta, in celle dal centro della carta: da [`Atlas::WEST`] a [`Atlas::EAST`] in
    /// orizzontale, da [`Atlas::NORTH`] a [`Atlas::SOUTH`] in verticale.
    pub area: Area,
    /// Un punto per arena, nell'ordine del catalogo.
    pub dots: Vec<Dot>,
}

impl Atlas {
    /// La longitudine del bordo sinistro.
    pub const WEST: f32 = -180.0;
    /// La longitudine del bordo destro.
    pub const EAST: f32 = 180.0;
    /// La latitudine del bordo in alto: sopra ci sono solo ghiacci.
    pub const NORTH: f32 = 75.0;
    /// La latitudine del bordo in basso: sotto c'è solo l'oceano australe.
    pub const SOUTH: f32 = -60.0;

    /// Il punto della carta, in celle dal suo centro, che sta a quella longitudine e latitudine
    /// nell'atlante che occupa `area`.
    #[must_use]
    pub fn at(area: Area, longitude: f32, latitude: f32) -> (f32, f32) {
        let x = (longitude - Self::WEST) / (Self::EAST - Self::WEST);
        let y = (latitude - Self::SOUTH) / (Self::NORTH - Self::SOUTH);
        (area.x + (2.0 * x - 1.0) * area.half_width, area.y + (2.0 * y - 1.0) * area.half_height)
    }
}

/// Che cosa chiede il menu dopo un tasto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// Niente da fare fuori dal menu: è cambiata solo la riga scelta, o nulla.
    Nothing,
    /// Le scelte sono cambiate: vanno salvate subito.
    Changed(Settings),
    /// Il menu si chiude.
    Close(Exit),
}

/// Come si torna al gioco quando il menu si chiude.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Exit {
    /// Le regole sono quelle di prima: la partita riprende da dove era.
    Resume,
    /// Le scelte hanno cambiato le regole: comincia una partita nuova.
    NewGame,
}

/// Un rettangolo nella carta del menu, in celle dal suo centro, y verso l'alto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    /// Il centro, in orizzontale.
    pub x: f32,
    /// Il centro, in verticale.
    pub y: f32,
    /// Metà della larghezza.
    pub half_width: f32,
    /// Metà dell'altezza.
    pub half_height: f32,
}

impl Area {
    /// Vero se il punto (x, y) sta nell'area, bordo compreso.
    #[must_use]
    pub fn contains(self, x: f32, y: f32) -> bool {
        (x - self.x).abs() <= self.half_width && (y - self.y).abs() <= self.half_height
    }
}

/// Una foglia della velocità: un tratto di pennello dalla base verso la punta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaf {
    /// La base, in celle dal centro della carta.
    pub x: f32,
    /// La base, in verticale.
    pub y: f32,
    /// La direzione della punta, in radianti in senso antiorario da destra.
    pub angle: f32,
    /// Quanto è accesa, da 0, appena accennata, a 1, verde pieno.
    pub lit: f32,
}

/// L'uccellino dei suoni d'ambiente, sul suo ramo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bird {
    /// Dove poggia le zampe sul ramo, in celle dal centro della carta.
    pub x: f32,
    /// Dove poggia le zampe, in verticale.
    pub y: f32,
    /// Quanto è sveglio, da 0, addormentato con la testa tra le piume, a 1, sveglio.
    pub awake: f32,
    /// Il respiro: quanto si gonfiano le piume, attorno a 1.
    pub breath: f32,
    /// Il canto: quanto si vedono le linee del canto vicino al becco, da 0 a 1.
    pub song: f32,
}

/// Il testo di una riga.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// Il nome della riga, scritto a sinistra da [`MenuView::LABEL_X`].
    pub label: &'static str,
    /// Il valore, centrato su [`MenuView::VALUE_X`]; "Play" non ne ha.
    pub value: Option<&'static str>,
    /// Il valore può scendere: a sinistra c'è il segno ‹.
    pub less: bool,
    /// Il valore può salire: a destra c'è il segno ›.
    pub more: bool,
}

/// Che cosa disegnare del menu in un frame. Le misure sono celle del campo dal centro della carta,
/// con y verso l'alto.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuView {
    /// La disposizione della carta: quali righe si vedono e dove stanno.
    pub sheet: Sheet,
    /// Quanto è srotolato, da 0, arrotolato sotto il bastone, a 1, aperto.
    pub unrolled: f32,
    /// Dove sta il segno della riga scelta, in verticale: scorre da una riga di testo all'altra.
    pub chosen: f32,
    /// La velatura della riga scelta: scorre e si allarga da una riga all'altra.
    pub wash: Area,
    /// Quanto ogni riga è quella scelta, da 0 a 1, nell'ordine di [`Row::ALL`]: il suo testo è
    /// pieno, quello delle altre sbiadito, e i segni ‹ › si vedono solo lì.
    pub focus: [f32; 6],
    /// Il testo di ogni riga, nell'ordine di [`Row::ALL`].
    pub lines: [Line; 6],
    /// I sei fiori della stagione, nell'ordine dei posti.
    pub flowers: [Sprite; 6],
    /// Il petalo che cade lungo la colonna della velocità.
    pub petal: Sprite,
    /// La coppia che scende nella colonna di "gioca", satellite e perno: entra dall'orlo in alto
    /// della colonna, e chi disegna la taglia lì.
    pub pair: [Sprite; 2],
    /// Le cinque foglie della velocità.
    pub leaves: [Leaf; 5],
    /// L'uccellino.
    pub bird: Bird,
    /// L'atlante delle arene, se ce n'è più di una.
    pub atlas: Option<Atlas>,
    /// I secondi passati, per ciò che si muove da solo: il ramo, il segno della riga scelta.
    pub time: f32,
}

impl MenuView {
    /// Il titolo, in alto al centro.
    pub const TITLE: &'static str = "HiraHira";
    /// Il segno della riga scelta, in orizzontale.
    pub const MARKER_X: f32 = -2.42;
    /// Dove comincia il nome di ogni riga.
    pub const LABEL_X: f32 = -2.08;
    /// Il centro del valore di ogni riga.
    pub const VALUE_X: f32 = 1.45;
    /// Il centro del segno ‹, a sinistra del valore.
    pub const LESS_X: f32 = 0.5;
    /// Il centro del segno ›, a destra del valore.
    pub const MORE_X: f32 = 2.4;
    /// La lunghezza di una foglia della velocità.
    pub const LEAF_LENGTH: f32 = 0.55;
}

/// La carta senza atlante, e il titolo.
const PAPER: Area = Area { x: 0.0, y: 0.0, half_width: 2.8, half_height: PAPER_HALF_HEIGHT };
const PAPER_HALF_HEIGHT: f32 = 4.1;
const TITLE_Y: f32 = 3.5;
/// Quanto la riga dell'atlante allunga la carta, sopra e sotto il suo centro.
const GARDEN_HALF: f32 = 1.15;
/// Per ogni riga, nell'ordine di [`Row::ALL`]: il centro della riga di testo, e dove comincia e
/// finisce tutta la riga, con l'immagine sotto il testo. In celle dal centro della carta senza
/// atlante; la riga dell'atlante in quella con l'atlante, tra la velocità e l'ambiente.
const PLACES: [(f32, f32, f32); 6] = [
    (2.6, 3.0, 1.35),
    (1.05, 1.35, -0.27),
    (-0.27 + GARDEN_HALF - 0.4, -0.27 + GARDEN_HALF, -0.27 - GARDEN_HALF),
    (-0.5, -0.27, -1.95),
    (-2.25, -1.95, -2.7),
    (-3.15, -2.7, -3.9),
];
/// Le colonne della velocità e di "Play", nella carta senza atlante.
const PACE_COLUMN: Area = Area { x: -1.62, y: PACE_Y, half_width: 0.25, half_height: 0.48 };
const PLAY_COLUMN: Area = Area { x: MenuView::VALUE_X, y: PLACES[5].0, half_width: 0.34, half_height: 0.5 };
/// L'atlante: largo quasi quanto la carta, alto quanto la sua parte di mondo, sotto le parole
/// della sua riga.
const ATLAS_HALF_WIDTH: f32 = 2.05;
const ATLAS: Area = Area {
    x: 0.0,
    y: -0.27 - GARDEN_HALF + 0.08 + ATLAS_HALF_HEIGHT,
    half_width: ATLAS_HALF_WIDTH,
    half_height: ATLAS_HALF_HEIGHT,
};
const ATLAS_HALF_HEIGHT: f32 = ATLAS_HALF_WIDTH * (Atlas::NORTH - Atlas::SOUTH) / (Atlas::EAST - Atlas::WEST);
/// Quanto vicino a un punto dell'atlante si tocca per sceglierlo: un dito è grosso.
const DOT_REACH: f32 = 0.4;
/// Il punto dell'arena scelta si accende piano.
const DOT_RATE: f32 = 8.0;
/// Le immagini sotto il testo: i fiori, la velocità e i piedi dell'uccellino.
const FLOWERS_Y: f32 = 1.88;
const PACE_Y: f32 = 0.22;
const BIRD_Y: f32 = -1.62;
/// Quanto è alta, dal suo centro, la parte di una riga dove stanno le parole.
const WORDS_HALF: f32 = 0.32;
/// Le aree dei segni ‹ ›, del valore tra i due e del nome: metà della larghezza.
const ARROW_HALF: f32 = 0.3;
const VALUE_HALF: f32 = 0.65;
/// Il centro delle immagini dell'uccellino, in orizzontale.
const CONTENT_X: f32 = 0.3;
/// I valori scritti: quanti fiori, e acceso o spento.
const COUNTS: [&str; 7] = ["0", "1", "2", "3", "4", "5", "6"];
const ON: &str = "On";
const OFF: &str = "Off";
/// I sei fiori: il primo, la distanza tra due e la scala.
const FLOWERS_X: f32 = -1.9;
const FLOWERS_STEP: f32 = 0.76;
const FLOWER_SCALE: f32 = 0.74;
/// Un bocciolo è più piccolo e più spento di un fiore in gioco.
const BUD_SCALE: f32 = 0.9;
const BUD_OPACITY: f32 = 0.62;
/// Quanto restano aperti i petali di un bocciolo: chiusi a coppa, ma si riconosce il fiore.
const BUD_OPEN: f32 = 0.3;
/// La luce dei fiori in gioco quando la loro riga è scelta.
const FOCUS_LIGHT: f32 = 0.1;
/// Il respiro dei fiori e delle piume.
const BREATH: f32 = 0.025;
const BREATH_HZ: f32 = 0.35;
/// Le foglie della velocità: la prima, la distanza tra due e l'inclinazione, alternata sopra e
/// sotto il rametto.
const LEAVES_X: f32 = -0.95;
const LEAVES_STEP: f32 = 0.62;
const LEAF_ANGLE: f32 = 0.75;
/// Le foglie della riga scelta ondeggiano appena.
const LEAF_SWAY: f32 = 0.08;
/// Il petalo della velocità: cade come cadrebbe una coppia per questo numero di righe, poi
/// ricomincia; la sua scala, e quanto ondeggia.
const FALL_ROWS: f32 = 2.5;
const PETAL_SCALE: f32 = 0.55;
const PETAL_SWING: f32 = 0.09;
/// Il petalo ha il colore del quinto posto: il rosa.
const PETAL_TINT: Variety = Variety::Fifth;
/// L'uccellino: dove poggia sul ramo.
const BIRD_X: f32 = CONTENT_X;
/// Il canto: quante volte al secondo torna.
const SONG_HZ: f32 = 0.6;
/// La coppia di "gioca": quanto ci mette a scendere e a posarsi, quanto resta posata, la scala.
const DROP_SECONDS: f32 = 2.4;
const DROP_FALL: f32 = 0.7;
const PAIR_SCALE: f32 = 0.5;
/// Quanto il menu ci mette a srotolarsi, o ad arrotolarsi.
const UNROLL_SECONDS: f32 = 0.55;
/// Quanto in fretta le transizioni raggiungono la meta: la frazione per secondo, come una molla
/// smorzata senza rimbalzo.
const MARKER_RATE: f32 = 14.0;
const WASH_RATE: f32 = 14.0;
const FOCUS_RATE: f32 = 10.0;
const BLOOM_RATE: f32 = 7.0;
const LEAF_RATE: f32 = 9.0;
/// L'uccellino si addormenta piano e si sveglia un po' più in fretta.
const SLEEP_RATE: f32 = 2.5;
/// Dove si tocca l'uccellino, con il suo ramo vicino, e la coppia di "Play": un po' più larghi
/// delle immagini, perché un dito è grosso.
const BIRD_AREA: Area = Area { x: BIRD_X + 0.15, y: BIRD_Y + 0.35, half_width: 0.9, half_height: 0.65 };
const PLAY_AREA: Area = Area { x: MenuView::VALUE_X, y: PLACES[5].0, half_width: 0.8, half_height: 0.65 };
/// Il tempo delle animazioni ricomincia dopo un minuto, come quello della partita.
const TIME_WRAP: f32 = 60.0;

/// Il menu: le scelte, la riga scelta e le transizioni.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    settings: Settings,
    /// Le arene tra cui scegliere: il catalogo, o uno di prova.
    arenas: &'static [Arena],
    sheet: Sheet,
    /// Le regole e l'arena della partita in corso: se all'uscita sono cambiate, ne comincia una
    /// nuova.
    playing: (Rules, usize),
    row: Row,
    open: bool,
    /// Quanto è srotolato, da 0 a 1, senza la curva.
    shown: f32,
    /// La riga del segno, contata dall'alto, anche a metà strada.
    marker: f32,
    /// La riga della velatura, contata dall'alto, anche a metà strada.
    wash: f32,
    focus: [f32; 6],
    blossoms: [f32; 6],
    leaves: [f32; 5],
    awake: f32,
    /// Quanto è acceso il punto di ogni arena.
    dots: Vec<f32>,
    /// A che punto della sua caduta è il petalo, da 0 a 1.
    fall: f32,
    /// A che punto della sua discesa è la coppia, da 0 a 1, e quante ne sono scese.
    drop: f32,
    drops: u8,
    time: f32,
}

impl Menu {
    /// Il menu dell'avvio, aperto sulla riga "gioca", per una partita con queste scelte, tra le
    /// arene del catalogo [`ARENAS`].
    #[must_use]
    pub fn new(settings: Settings) -> Self {
        Self::with_arenas(settings, ARENAS)
    }

    /// Il menu dell'avvio tra le arene `arenas`: con più di una c'è la riga dell'atlante. Un'arena
    /// che non c'è diventa la prima.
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
            focus: [0.0; 6],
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

    /// Le scelte del giocatore.
    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }

    /// Il menu è aperto e riceve i tasti.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// La riga scelta.
    #[must_use]
    pub const fn row(&self) -> Row {
        self.row
    }

    /// La disposizione della carta: dove il menu riceve i tocchi.
    #[must_use]
    pub const fn sheet(&self) -> Sheet {
        self.sheet
    }

    /// Apre il menu durante la partita, sulla riga "gioca": si srotola da capo.
    pub fn open(&mut self) {
        if !self.open {
            self.open = true;
            self.row = Row::Play;
            self.settle();
        }
    }

    /// Accende o spegne il suono, anche a menu chiuso: è la scorciatoia M. Le regole non cambiano.
    pub fn toggle_sound(&mut self) -> Settings {
        self.settings.sound = !self.settings.sound;
        self.settings
    }

    /// Un tasto premuto: cambia la riga o una scelta, o chiude il menu. A menu chiuso non fa niente.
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
            (Press::Left | Press::Right | Press::Confirm, _) => settings,
        };
        if changed == settings {
            return Outcome::Nothing;
        }
        self.settings = changed;
        Outcome::Changed(changed)
    }

    /// Un tocco o un clic nella carta, in celle dal suo centro con y verso l'alto. Sceglie la riga
    /// toccata e, se tocca una parola o un'immagine, fa ciò che vuol dire:
    ///
    /// - i segni ‹ › fanno scendere o salire il valore, come le frecce;
    /// - il valore accende o spegne l'ambiente o il suono; il nome o la coppia di "Play" avviano;
    /// - un fiore diventa l'ultimo in gioco (almeno due), una foglia dà la sua velocità, un punto
    ///   dell'atlante dà la sua arena, l'uccellino si sveglia o si addormenta.
    ///
    /// Fuori dalle righe, o a menu chiuso, non fa niente.
    pub fn tap(&mut self, x: f32, y: f32) -> Outcome {
        let Some(row) = self.row_at(x, y) else { return Outcome::Nothing };
        self.row = row;
        if (y - self.sheet.y(row)).abs() <= WORDS_HALF {
            return words(row, x).map_or(Outcome::Nothing, |press| self.press(press));
        }
        let settings = self.settings;
        // Le immagini delle righe sotto l'atlante scendono con loro.
        let y = y - self.sheet.shift(row);
        let changed = match row {
            Row::Blossoms => nearest(x, FLOWERS_X, FLOWERS_STEP, 6)
                .map_or(settings, |index| settings.with_blossoms(index + 1)),
            Row::Pace => {
                // Una foglia si tocca a metà, non alla base.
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
            Row::Ambience | Row::Sound | Row::Play => settings,
        };
        if changed == settings {
            return Outcome::Nothing;
        }
        self.settings = changed;
        Outcome::Changed(changed)
    }

    /// Il mouse passa sopra la carta, in celle dal suo centro: la riga sotto il puntatore diventa
    /// quella scelta. Fuori dalle righe, o a menu chiuso, non cambia niente.
    pub fn hover(&mut self, x: f32, y: f32) {
        if let Some(row) = self.row_at(x, y) {
            self.row = row;
        }
    }

    /// La riga nel punto (x, y) della carta, se il menu è aperto.
    fn row_at(&self, x: f32, y: f32) -> Option<Row> {
        if !self.open || !self.sheet.paper().contains(x, y) {
            return None;
        }
        self.sheet.rows().iter().copied().find(|row| self.sheet.band(*row).contains(x, y))
    }

    /// L'arena più vicina a ovest (`step` -1) o a est (1) di quella scelta, senza fare il giro
    /// del mondo: le arene si ordinano per longitudine, e a parità per posizione nel catalogo.
    fn neighbour(&self, step: isize) -> Option<usize> {
        let mut order: Vec<usize> = (0..self.arenas.len()).collect();
        order.sort_by(|&a, &b| {
            let (west, east) = (self.arenas[a].place.longitude, self.arenas[b].place.longitude);
            west.total_cmp(&east).then(a.cmp(&b))
        });
        // L'arena scelta è sempre nel catalogo: `with_arenas` la riporta dentro.
        let here = order.iter().position(|&arena| arena == self.settings.arena).unwrap_or_default();
        order.get(here.checked_add_signed(step)?).copied()
    }

    /// L'arena il cui punto sull'atlante è il più vicino a (x, y), se è a portata di dito.
    fn dot_at(&self, x: f32, y: f32) -> Option<usize> {
        let map = self.sheet.atlas();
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

    /// Fa passare `elapsed` di tempo reale: il menu si srotola o si arrotola, il segno scorre, i
    /// fiori si aprono o si chiudono, le foglie si accendono, l'uccellino si sveglia o si addormenta,
    /// il petalo cade e la coppia scende.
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

    /// Che cosa disegnare: niente se il menu è arrotolato del tutto.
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

    /// Chiude il menu: la partita riprende, o ne comincia una nuova se le regole sono cambiate.
    fn close(&mut self) -> Outcome {
        self.open = false;
        let playing = (self.settings.rules(), self.settings.arena);
        let exit = if playing == self.playing { Exit::Resume } else { Exit::NewGame };
        self.playing = playing;
        Outcome::Close(exit)
    }

    /// Porta subito ogni transizione alla sua meta: il menu che si apre non ha niente a metà.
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

    /// Il testo di una riga: il nome, il valore scritto e i segni ‹ › dove il valore può
    /// cambiare.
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
            Row::Play => (None, false, false),
        };
        Line { label: row.label(), value, less, more }
    }

    /// I sei fiori della stagione in fila: aperti quelli in gioco, chiusi a bocciolo gli altri.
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

    /// Il petalo che cade lungo la colonna, svanendo all'inizio e alla fine della caduta.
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

    /// La coppia di "Play": entra dall'alto della sua colonna, scende, si posa e svanisce; la volta
    /// dopo sono altri due fiori tra quelli in gioco.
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

    /// Le cinque foglie lungo il ramo, alternate sopra e sotto: accese quante il livello.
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

    /// L'uccellino: respira sempre, canta solo da sveglio.
    fn bird(&self) -> Bird {
        let breath = 1.0 + BREATH * 1.5 * (TAU * BREATH_HZ * self.time).sin();
        let song = self.awake * smoothstep(2.0 * (TAU * SONG_HZ * self.time).sin());
        Bird { x: BIRD_X, y: BIRD_Y + self.sheet.shift(Row::Ambience), awake: self.awake, breath, song }
    }

    /// L'atlante, con il punto di ogni arena acceso quanto è scelta: solo se le arene sono più di
    /// una.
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

/// Dove vanno le transizioni con queste scelte e questa riga.
struct Targets {
    marker: f32,
    focus: [f32; 6],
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

/// Quanto ci mette il petalo a cadere lungo la colonna: come una coppia di questo livello per
/// [`FALL_ROWS`] righe, all'inizio della partita.
fn fall_seconds(pace: Pace) -> f32 {
    f32::from(pace.speed().start_ticks_per_row) * FALL_ROWS * TICK.as_secs_f32()
}

/// Quale di `count` immagini in fila, la prima in `first` e le altre ogni `step`, è la più vicina a
/// `x`: nessuna se `x` è oltre metà passo dalle due estreme.
fn nearest(x: f32, first: f32, step: f32, count: u8) -> Option<u8> {
    let index = ((x - first) / step).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "controllato prima")]
    (0.0..f32::from(count)).contains(&index).then_some(index as u8)
}

/// Che cosa vuol dire un tocco sulle parole di una riga, nel punto `x`: i segni ‹ › scendono e
/// salgono, il valore conferma (accende o spegne); tutta la riga di "Play" avvia. Il nome delle
/// altre righe la sceglie soltanto.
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

/// Il livello più lento di questo, fermo alla brezza.
fn slower(pace: Pace) -> Pace {
    Pace::from_level(pace.level() - 1).unwrap_or(pace)
}

/// Il livello più veloce di questo, fermo alla tempesta.
fn faster(pace: Pace) -> Pace {
    Pace::from_level(pace.level() + 1).unwrap_or(pace)
}

#[cfg(test)]
mod tests;
