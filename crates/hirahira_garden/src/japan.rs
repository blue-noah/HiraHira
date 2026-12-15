//! Il giardino giapponese: 4 stagioni × 6 fiori, nell'ordine dei posti (giallo, blu, cremisi,
//! bianco, rosa, viola). Fiori, sagome e fonti vengono dal piano `fiori-di-stagione.md`; i disegni
//! sono stilizzati, ma stagione, colore e forma dei petali sono quelli veri.

use crate::catalogue::{Backdrop, Dress, Flower, Motif, SeasonSet, Silhouette, Sound};
use crate::rig::{Fill, Palette, Rig, Whorl};
use crate::shape::Shape;

/// Un petalo solo, con i colori del fiore.
const fn one(shape: Shape, at: [f32; 2], turn: f32, length: f32, width: f32) -> Whorl {
    Whorl::single(shape, at, turn, length, width, Fill::Petal)
}

/// Un elemento solo, dipinto con colori suoi: foglie, sepali, coppe.
const fn painted(shape: Shape, at: [f32; 2], turn: f32, length: f32, width: f32, palette: Palette) -> Whorl {
    Whorl::single(shape, at, turn, length, width, Fill::Painted(palette))
}

/// Un puntino liscio di raggio `radius`: polline, riflessi, gemme.
const fn dot(at: [f32; 2], radius: f32, palette: Palette) -> Whorl {
    Whorl::single(Shape::Dot, at, 0.0, radius, 1.0, Fill::Plain(palette))
}

/// Una corona di petali lontana `distance` dal centro.
const fn ring(shape: Shape, count: u8, offset: f32, distance: f32, length: f32, width: f32) -> Whorl {
    Whorl { distance, ..Whorl::petals(shape, count, offset, length, width) }
}

/// Una corona di parti lisce del centro, girata di `offset` passi.
const fn specks(
    shape: Shape,
    count: u8,
    offset: f32,
    distance: f32,
    length: f32,
    width: f32,
    palette: Palette,
) -> Whorl {
    Whorl { offset, ..Whorl::centre(shape, count, distance, length, width, palette) }
}

const LEAF: Palette = Palette { base: [46, 100, 44], middle: [88, 150, 70], tip: [150, 196, 112] };
const DEEP_LEAF: Palette = Palette { base: [20, 52, 32], middle: [40, 86, 52], tip: [88, 136, 92] };
const POLLEN: Palette = Palette::plain([242, 193, 78], [250, 214, 120]);
const GOLD: Palette = Palette::plain([200, 138, 26], [214, 156, 40]);
const GLINT: Palette = Palette::plain([228, 238, 255], [255, 255, 255]);

// --- Primavera -----------------------------------------------------------------------------

const RENGYO: Flower = Flower {
    name: "rengyō",
    common: "forsizia",
    species: "Forsythia suspensa",
    silhouette: Silhouette::PointedStar,
    rig: Rig {
        palette: Palette { base: [201, 150, 0], middle: [255, 205, 52], tip: [255, 246, 157] },
        whorls: &[
            Whorl::petals(Shape::Ribbon, 4, 0.44, 1.15, 0.6),
            Whorl::centre(Shape::Dot, 1, 0.0, 0.14, 1.0, Palette::plain([236, 146, 24], [255, 186, 80])),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/レンギョウ",
};

const NEMOPHILA: Flower = Flower {
    name: "nemofila",
    common: "nemofila",
    species: "Nemophila menziesii",
    silhouette: Silhouette::Cup,
    rig: Rig {
        palette: Palette { base: [31, 106, 167], middle: [87, 158, 223], tip: [147, 195, 242] },
        whorls: &[
            Whorl::petals(Shape::Fan, 5, 0.0, 1.0, 1.0),
            // L'occhio bianco, punteggiato di blu scuro, e gli stami.
            Whorl::centre(Shape::Dot, 1, 0.0, 0.42, 1.0, Palette::plain([214, 230, 246], [255, 255, 255])),
            specks(Shape::Dot, 10, 0.5, 0.31, 0.035, 1.0, Palette::plain([36, 50, 96], [56, 70, 120])),
            specks(Shape::Dot, 5, 0.0, 0.12, 0.05, 1.0, Palette::plain([66, 78, 112], [98, 110, 140])),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/ネモフィラ",
};

const BOTAN: Flower = Flower {
    name: "botan",
    common: "peonia arborea",
    species: "Paeonia suffruticosa",
    silhouette: Silhouette::Rosette,
    rig: Rig {
        palette: Palette { base: [114, 0, 29], middle: [173, 5, 73], tip: [214, 104, 134] },
        whorls: &[
            Whorl::petals(Shape::Ruffle, 7, 0.0, 1.0, 1.0),
            Whorl::petals(Shape::Ruffle, 7, 0.5, 0.8, 0.95),
            Whorl::petals(Shape::Ruffle, 6, 0.25, 0.6, 0.9),
            Whorl::petals(Shape::Ruffle, 5, 0.7, 0.42, 0.9),
            Whorl::petals(Shape::Ruffle, 3, 0.1, 0.26, 0.9),
            specks(Shape::Dot, 6, 0.2, 0.12, 0.04, 1.0, POLLEN),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/ボタン_(植物)",
};

/// Il ramo arcuato dell'asebi, rossiccio.
const ASEBI_STEM: Palette = Palette::plain([150, 74, 62], [176, 100, 84]);

const ASEBI: Flower = Flower {
    name: "asebi",
    common: "andromeda giapponese",
    species: "Pieris japonica",
    silhouette: Silhouette::Bell,
    rig: Rig {
        palette: Palette { base: [176, 176, 170], middle: [246, 244, 235], tip: [255, 255, 250] },
        whorls: &[
            painted(Shape::Leaf, [-0.06, 0.56], -0.16, 0.5, 0.42, LEAF),
            painted(Shape::Leaf, [0.06, 0.56], 0.12, 0.46, 0.42, LEAF),
            painted(Shape::Leaf, [0.0, 0.58], 0.02, 0.4, 0.4, LEAF),
            Whorl::single(Shape::Filament, [-0.92, 0.4], 0.22, 0.98, 0.04, Fill::Plain(ASEBI_STEM)),
            Whorl::single(Shape::Filament, [-0.02, 0.58], 0.28, 0.98, 0.04, Fill::Plain(ASEBI_STEM)),
            // Un grappolo pendulo di campanelle a urna, quattro in alto e tre sotto, sfalsate, ognuna
            // con il suo calice rossiccio.
            one(Shape::Urn, [-0.68, 0.4], 0.51, 0.62, 0.74),
            one(Shape::Urn, [-0.23, 0.5], 0.5, 0.64, 0.74),
            one(Shape::Urn, [0.23, 0.5], 0.5, 0.64, 0.74),
            one(Shape::Urn, [0.68, 0.4], 0.49, 0.62, 0.74),
            one(Shape::Urn, [-0.46, -0.2], 0.5, 0.62, 0.74),
            one(Shape::Urn, [0.0, -0.14], 0.5, 0.66, 0.74),
            one(Shape::Urn, [0.46, -0.2], 0.5, 0.62, 0.74),
            dot([-0.68, 0.4], 0.065, ASEBI_STEM),
            dot([-0.23, 0.5], 0.065, ASEBI_STEM),
            dot([0.23, 0.5], 0.065, ASEBI_STEM),
            dot([0.68, 0.4], 0.065, ASEBI_STEM),
            dot([-0.46, -0.2], 0.065, ASEBI_STEM),
            dot([0.0, -0.14], 0.065, ASEBI_STEM),
            dot([0.46, -0.2], 0.065, ASEBI_STEM),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/アセビ",
};

const SAKURA_STAMEN: Palette = Palette::plain([206, 92, 132], [226, 118, 156]);

const SAKURA: Flower = Flower {
    name: "sakura",
    common: "ciliegio Somei-yoshino",
    species: "Prunus × yedoensis",
    silhouette: Silhouette::RoundStar,
    rig: Rig {
        palette: Palette { base: [206, 92, 138], middle: [232, 152, 186], tip: [255, 206, 226] },
        whorls: &[
            Whorl::petals(Shape::Notched, 5, 0.0, 1.0, 0.74),
            specks(Shape::Filament, 5, 0.16, 0.0, 0.32, 0.11, SAKURA_STAMEN),
            specks(Shape::Filament, 4, 0.66, 0.0, 0.25, 0.14, SAKURA_STAMEN),
            specks(Shape::Dot, 5, 0.16, 0.32, 0.045, 1.0, SAKURA_STAMEN),
            specks(Shape::Dot, 4, 0.66, 0.25, 0.045, 1.0, SAKURA_STAMEN),
            Whorl::centre(Shape::Dot, 1, 0.0, 0.08, 1.0, SAKURA_STAMEN),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/ソメイヨシノ",
};

/// L'asse del grappolo del glicine.
const FUJI_STEM: Palette = Palette::plain([96, 112, 70], [116, 132, 84]);

const FUJI: Flower = Flower {
    name: "fuji",
    common: "glicine",
    species: "Wisteria floribunda",
    silhouette: Silhouette::Cluster,
    rig: Rig {
        palette: Palette { base: [86, 44, 139], middle: [134, 95, 193], tip: [200, 182, 238] },
        whorls: &[
            Whorl::single(Shape::Filament, [0.0, 1.0], 0.5, 0.3, 0.06, Fill::Plain(FUJI_STEM)),
            // Il grappolo pende: a ogni nodo tre fiorellini a ventaglio, uno giù e due appena aperti
            // ai lati, sempre più piccoli verso la punta; si disegna dal basso.
            one(Shape::Fan, [-0.124, -0.6], 0.56, 0.2, 0.95),
            one(Shape::Fan, [0.124, -0.6], 0.44, 0.2, 0.95),
            one(Shape::Fan, [0.0, -0.63], 0.5, 0.2, 0.95),
            one(Shape::Fan, [-0.149, -0.42], 0.56, 0.24, 0.95),
            one(Shape::Fan, [0.149, -0.42], 0.44, 0.24, 0.95),
            one(Shape::Fan, [0.0, -0.45], 0.5, 0.24, 0.95),
            one(Shape::Fan, [-0.174, -0.22], 0.56, 0.28, 0.95),
            one(Shape::Fan, [0.174, -0.22], 0.44, 0.28, 0.95),
            one(Shape::Fan, [0.0, -0.25], 0.5, 0.28, 0.95),
            one(Shape::Fan, [-0.198, 0.0], 0.56, 0.32, 0.95),
            one(Shape::Fan, [0.198, 0.0], 0.44, 0.32, 0.95),
            one(Shape::Fan, [0.0, -0.03], 0.5, 0.32, 0.95),
            one(Shape::Fan, [-0.223, 0.24], 0.56, 0.36, 0.95),
            one(Shape::Fan, [0.223, 0.24], 0.44, 0.36, 0.95),
            one(Shape::Fan, [0.0, 0.21], 0.5, 0.36, 0.95),
            one(Shape::Fan, [-0.248, 0.5], 0.56, 0.4, 0.95),
            one(Shape::Fan, [0.248, 0.5], 0.44, 0.4, 0.95),
            one(Shape::Fan, [0.0, 0.47], 0.5, 0.4, 0.95),
            one(Shape::Fan, [-0.26, 0.78], 0.56, 0.42, 0.95),
            one(Shape::Fan, [0.26, 0.78], 0.44, 0.42, 0.95),
            one(Shape::Fan, [0.0, 0.75], 0.5, 0.42, 0.95),
            one(Shape::Fan, [0.0, -0.78], 0.5, 0.16, 0.95),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/フジ_(植物)",
};

/// La primavera: forsizia, nemofila, peonia arborea, asebi, sakura, glicine.
pub const SPRING: SeasonSet = SeasonSet {
    name: "Spring",
    begins: 3,
    flowers: [RENGYO, NEMOPHILA, BOTAN, ASEBI, SAKURA, FUJI],
    light: [1.0, 0.97, 0.98],
    backdrop: Backdrop { file: "garden-spring", tone: [0.740, 0.662, 0.578] },
    dress: Dress {
        silk: [224, 189, 192],
        glow: [255, 223, 224],
        cord: [211, 109, 134],
        veil: [38, 25, 25],
        motif: Motif::Asanoha,
    },
    sound: Sound::Spring,
};

// --- Estate --------------------------------------------------------------------------------

const HIMAWARI: Flower = Flower {
    name: "himawari",
    common: "girasole",
    species: "Helianthus annuus",
    silhouette: Silhouette::Rayed,
    rig: Rig {
        palette: Palette { base: [209, 140, 0], middle: [255, 194, 39], tip: [255, 240, 153] },
        whorls: &[
            ring(Shape::Pointed, 12, 0.5, 0.28, 0.66, 0.42),
            ring(Shape::Pointed, 12, 0.0, 0.3, 0.72, 0.42),
            Whorl::centre(Shape::Dot, 1, 0.0, 0.44, 1.0, Palette::plain([110, 66, 22], [150, 98, 40])),
            specks(Shape::Dot, 10, 0.0, 0.36, 0.035, 1.0, Palette::plain([196, 146, 40], [214, 170, 60])),
            Whorl::centre(Shape::Dot, 1, 0.0, 0.28, 1.0, Palette::plain([66, 38, 14], [98, 60, 24])),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/ヒマワリ",
};

const AJISAI_EYE: Palette = Palette::plain([206, 220, 248], [236, 242, 255]);

const AJISAI: Flower = Flower {
    name: "ajisai",
    common: "ortensia",
    species: "Hydrangea macrophylla",
    silhouette: Silhouette::Pompon,
    rig: Rig {
        palette: Palette { base: [43, 94, 167], middle: [92, 145, 223], tip: [146, 184, 240] },
        whorls: &[
            // Una cupola di fiorellini a quattro lobi, ognuno con il suo occhio chiaro.
            ring(Shape::Quatrefoil, 7, 0.0, 0.62, 0.38, 1.0),
            ring(Shape::Quatrefoil, 4, 0.4, 0.25, 0.37, 1.0),
            specks(Shape::Dot, 7, 0.0, 0.62, 0.07, 1.0, AJISAI_EYE),
            specks(Shape::Dot, 4, 0.4, 0.25, 0.07, 1.0, AJISAI_EYE),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/アジサイ",
};

const SARUSUBERI: Flower = Flower {
    name: "sarusuberi",
    common: "lagerstroemia",
    species: "Lagerstroemia indica",
    silhouette: Silhouette::Cluster,
    rig: Rig {
        palette: Palette { base: [107, 0, 42], middle: [166, 1, 86], tip: [222, 112, 156] },
        whorls: &[
            painted(Shape::Leaf, [-0.05, -0.78], -0.2, 0.56, 0.5, LEAF),
            painted(Shape::Leaf, [0.05, -0.78], 0.2, 0.5, 0.5, LEAF),
            // Una pannocchia ritta: in cima le gemme, poi fiorellini increspati sempre più larghi.
            one(Shape::Dot, [0.0, 0.92], 0.0, 0.07, 1.0),
            one(Shape::Dot, [-0.25, 0.64], 0.0, 0.06, 1.0),
            one(Shape::Dot, [0.27, 0.62], 0.0, 0.06, 1.0),
            one(Shape::Crinkle, [0.0, 0.72], 0.1, 0.2, 1.0),
            one(Shape::Crinkle, [-0.16, 0.44], 0.3, 0.23, 1.0),
            one(Shape::Crinkle, [0.16, 0.44], 0.7, 0.23, 1.0),
            one(Shape::Crinkle, [-0.28, 0.14], 0.5, 0.25, 1.0),
            one(Shape::Crinkle, [0.0, 0.14], 0.2, 0.25, 1.0),
            one(Shape::Crinkle, [0.28, 0.14], 0.9, 0.25, 1.0),
            one(Shape::Crinkle, [-0.4, -0.18], 0.4, 0.26, 1.0),
            one(Shape::Crinkle, [-0.13, -0.18], 0.1, 0.26, 1.0),
            one(Shape::Crinkle, [0.13, -0.18], 0.6, 0.26, 1.0),
            one(Shape::Crinkle, [0.4, -0.18], 0.3, 0.26, 1.0),
            one(Shape::Crinkle, [-0.48, -0.5], 0.8, 0.27, 1.0),
            one(Shape::Crinkle, [-0.16, -0.5], 0.0, 0.27, 1.0),
            one(Shape::Crinkle, [0.16, -0.5], 0.5, 0.27, 1.0),
            one(Shape::Crinkle, [0.48, -0.5], 0.2, 0.27, 1.0),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/サルスベリ",
};

const KUCHINASHI: Flower = Flower {
    name: "kuchinashi",
    common: "gardenia",
    species: "Gardenia jasminoides",
    silhouette: Silhouette::Rosette,
    rig: Rig {
        palette: Palette { base: [194, 188, 170], middle: [249, 243, 225], tip: [254, 250, 237] },
        whorls: &[
            // La forma doppia (yae): sei punte fuori, poi giri sempre più stretti.
            Whorl::petals(Shape::Pointed, 6, 0.0, 1.0, 0.75),
            Whorl::petals(Shape::Pointed, 6, 0.5, 0.78, 0.8),
            Whorl::petals(Shape::Round, 5, 0.2, 0.55, 0.85),
            Whorl::petals(Shape::Round, 4, 0.65, 0.36, 0.85),
            Whorl::petals(Shape::Scale, 3, 0.1, 0.2, 1.0),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/クチナシ",
};

const HASU: Flower = Flower {
    name: "hasu",
    common: "loto",
    species: "Nelumbo nucifera",
    silhouette: Silhouette::Cup,
    rig: Rig {
        palette: Palette { base: [172, 97, 137], middle: [229, 148, 189], tip: [255, 195, 224] },
        whorls: &[
            // Visto di fianco: una coppa di petali a punta che si apre dal basso.
            one(Shape::Pointed, [0.0, -0.75], 0.0, 1.6, 0.6),
            one(Shape::Pointed, [-0.12, -0.72], -0.1, 1.4, 0.62),
            one(Shape::Pointed, [0.12, -0.72], 0.1, 1.4, 0.62),
            one(Shape::Pointed, [-0.18, -0.78], -0.17, 1.0, 0.6),
            one(Shape::Pointed, [0.18, -0.78], 0.17, 1.0, 0.6),
            one(Shape::Pointed, [-0.08, -0.8], -0.045, 1.2, 0.66),
            one(Shape::Pointed, [0.08, -0.8], 0.045, 1.2, 0.66),
            one(Shape::Pointed, [0.0, -0.84], 0.0, 1.0, 0.72),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/ハス",
};

const HANASHOBU: Flower = Flower {
    name: "hanashōbu",
    common: "iris giapponese",
    species: "Iris ensata",
    silhouette: Silhouette::Unique,
    rig: Rig {
        palette: Palette { base: [94, 30, 135], middle: [143, 84, 189], tip: [204, 172, 234] },
        whorls: &[
            // Tre sepali larghi e ondulati con la macchia gialla, tra loro tre stendardi stretti e
            // scuri, e al centro gli stili chiari.
            Whorl::petals(Shape::Ruffle, 3, 0.5, 1.0, 0.86),
            specks(Shape::Leaf, 3, 0.5, 0.14, 0.44, 0.28, Palette::plain([250, 204, 52], [255, 232, 130])),
            Whorl {
                fill: Fill::Painted(Palette {
                    base: [70, 20, 110],
                    middle: [112, 60, 168],
                    tip: [176, 140, 218],
                }),
                ..Whorl::petals(Shape::Pointed, 3, 0.0, 0.56, 0.42)
            },
            Whorl {
                fill: Fill::Painted(Palette {
                    base: [150, 110, 196],
                    middle: [206, 186, 236],
                    tip: [240, 230, 250],
                }),
                ..Whorl::petals(Shape::Leaf, 3, 0.5, 0.26, 0.5)
            },
        ],
    },
    source: "https://ja.wikipedia.org/wiki/ハナショウブ",
};

/// L'estate: girasole, ortensia, lagerstroemia, gardenia, loto, iris giapponese.
pub const SUMMER: SeasonSet = SeasonSet {
    name: "Summer",
    begins: 6,
    flowers: [HIMAWARI, AJISAI, SARUSUBERI, KUCHINASHI, HASU, HANASHOBU],
    light: [1.0, 0.99, 0.92],
    backdrop: Backdrop { file: "garden-summer", tone: [0.461, 0.522, 0.362] },
    dress: Dress {
        silk: [145, 184, 172],
        glow: [214, 240, 214],
        cord: [42, 127, 136],
        veil: [22, 32, 24],
        motif: Motif::Seigaiha,
    },
    sound: Sound::Summer,
};

// --- Autunno -------------------------------------------------------------------------------

const KIKU: Flower = Flower {
    name: "kiku",
    common: "crisantemo",
    species: "Chrysanthemum × morifolium",
    silhouette: Silhouette::Pompon,
    rig: Rig {
        palette: Palette { base: [209, 134, 0], middle: [255, 189, 51], tip: [255, 235, 154] },
        whorls: &[
            ring(Shape::Scale, 16, 0.0, 0.36, 0.64, 0.55),
            ring(Shape::Scale, 13, 0.5, 0.24, 0.54, 0.6),
            ring(Shape::Scale, 9, 0.25, 0.1, 0.44, 0.65),
            ring(Shape::Scale, 5, 0.6, 0.0, 0.3, 0.7),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/キク",
};

const RINDO: Flower = Flower {
    name: "rindō",
    common: "genziana",
    species: "Gentiana scabra",
    silhouette: Silhouette::Bell,
    rig: Rig {
        palette: Palette { base: [44, 86, 168], middle: [92, 138, 225], tip: [143, 177, 240] },
        whorls: &[
            painted(Shape::Leaf, [-0.04, -0.95], -0.16, 0.8, 0.36, LEAF),
            painted(Shape::Leaf, [0.04, -0.95], 0.16, 0.75, 0.36, LEAF),
            // Campane ritte: due ai lati, aperte verso fuori, una grande al centro.
            one(Shape::Bell, [-0.36, -0.62], -0.08, 1.05, 0.56),
            one(Shape::Bell, [0.38, -0.66], 0.08, 1.0, 0.56),
            one(Shape::Bell, [0.0, -0.86], 0.0, 1.66, 0.55),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/リンドウ",
};

const HIGANBANA_STAMEN: Palette = Palette::plain([186, 26, 30], [210, 50, 50]);

const HIGANBANA: Flower = Flower {
    name: "higanbana",
    common: "giglio ragno rosso",
    species: "Lycoris radiata",
    silhouette: Silhouette::Unique,
    rig: Rig {
        palette: Palette { base: [123, 0, 0], middle: [183, 25, 28], tip: [226, 104, 92] },
        whorls: &[
            // Petali stretti e arricciati, e stami lunghissimi che escono dalla corona.
            Whorl::petals(Shape::Ribbon, 6, 0.5, 0.74, 0.26),
            Whorl::petals(Shape::Ribbon, 6, 0.0, 0.84, 0.27),
            specks(Shape::Filament, 6, 0.25, 0.0, 1.02, 0.03, HIGANBANA_STAMEN),
            specks(Shape::Filament, 6, 0.75, 0.0, 0.94, 0.03, HIGANBANA_STAMEN),
            specks(Shape::Dot, 6, 0.25, 1.02, 0.05, 1.0, Palette::plain([120, 20, 24], [150, 40, 40])),
            specks(Shape::Dot, 6, 0.75, 0.94, 0.05, 1.0, Palette::plain([120, 20, 24], [150, 40, 40])),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/ヒガンバナ",
};

const SHUMEIGIKU: Flower = Flower {
    name: "shūmeigiku",
    common: "anemone giapponese",
    species: "Anemone hupehensis var. japonica",
    silhouette: Silhouette::RoundStar,
    rig: Rig {
        palette: Palette { base: [192, 186, 191], middle: [248, 241, 247], tip: [253, 248, 252] },
        whorls: &[
            Whorl::petals(Shape::Fan, 5, 0.0, 0.95, 0.95),
            specks(Shape::Dot, 16, 0.0, 0.27, 0.045, 1.0, Palette::plain([238, 188, 40], [255, 214, 90])),
            specks(Shape::Dot, 12, 0.5, 0.2, 0.04, 1.0, Palette::plain([238, 188, 40], [255, 214, 90])),
            Whorl::centre(Shape::Dot, 1, 0.0, 0.16, 1.0, Palette::plain([150, 180, 60], [196, 214, 96])),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/シュウメイギク",
};

const KOSUMOSU: Flower = Flower {
    name: "kosumosu",
    common: "cosmo",
    species: "Cosmos bipinnatus",
    silhouette: Silhouette::Rayed,
    rig: Rig {
        palette: Palette { base: [177, 89, 125], middle: [234, 141, 176], tip: [255, 190, 214] },
        whorls: &[
            Whorl::petals(Shape::Toothed, 8, 0.0, 0.98, 0.6),
            Whorl::centre(Shape::Dot, 1, 0.0, 0.2, 1.0, Palette::plain([226, 170, 30], [250, 204, 70])),
            specks(Shape::Dot, 10, 0.0, 0.15, 0.03, 1.0, Palette::plain([186, 120, 20], [206, 140, 30])),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/コスモス",
};

const HAGI_STEM: Palette = Palette::plain([110, 92, 56], [130, 112, 70]);

const HAGI: Flower = Flower {
    name: "hagi",
    common: "lespedeza",
    species: "Lespedeza",
    silhouette: Silhouette::Cluster,
    rig: Rig {
        palette: Palette { base: [109, 32, 115], middle: [162, 84, 167], tip: [200, 136, 204] },
        whorls: &[
            // Un ramo arcuato con foglioline tonde e piccoli fiori a fiamma lungo tutto l'arco,
            // a destra e a sinistra, inclinati verso la punta.
            Whorl::single(Shape::Filament, [-0.8, -0.95], 0.039, 0.697, 0.05, Fill::Plain(HAGI_STEM)),
            Whorl::single(Shape::Filament, [-0.63, -0.274], 0.089, 0.488, 0.05, Fill::Plain(HAGI_STEM)),
            Whorl::single(Shape::Filament, [-0.37, 0.139], 0.158, 0.381, 0.05, Fill::Plain(HAGI_STEM)),
            Whorl::single(Shape::Filament, [-0.05, 0.346], 0.23, 0.404, 0.05, Fill::Plain(HAGI_STEM)),
            Whorl::single(Shape::Filament, [0.351, 0.398], 0.288, 0.617, 0.05, Fill::Plain(HAGI_STEM)),
            painted(Shape::Round, [-0.722, -0.553], 0.241, 0.42, 0.66, LEAF),
            painted(Shape::Round, [-0.537, -0.086], -0.117, 0.42, 0.66, LEAF),
            painted(Shape::Round, [-0.272, 0.225], 0.346, 0.4, 0.66, LEAF),
            painted(Shape::Round, [0.118, 0.388], 0.026, 0.36, 0.66, LEAF),
            painted(Shape::Round, [0.554, 0.371], 0.481, 0.32, 0.66, LEAF),
            one(Shape::Pointed, [-0.765, -0.743], 0.161, 0.319, 0.66),
            one(Shape::Pointed, [-0.765, -0.743], -0.099, 0.319, 0.66),
            one(Shape::Pointed, [-0.67, -0.38], 0.233, 0.354, 0.66),
            one(Shape::Pointed, [-0.67, -0.38], -0.127, 0.354, 0.66),
            one(Shape::Pointed, [-0.537, -0.086], 0.313, 0.381, 0.66),
            one(Shape::Pointed, [-0.537, -0.086], -0.147, 0.381, 0.66),
            one(Shape::Pointed, [-0.385, 0.123], 0.25, 0.396, 0.66),
            one(Shape::Pointed, [-0.385, 0.123], -0.01, 0.396, 0.66),
            one(Shape::Pointed, [-0.202, 0.273], 0.342, 0.4, 0.66),
            one(Shape::Pointed, [-0.202, 0.273], -0.018, 0.4, 0.66),
            one(Shape::Pointed, [-0.01, 0.359], 0.433, 0.393, 0.66),
            one(Shape::Pointed, [-0.01, 0.359], -0.027, 0.393, 0.66),
            one(Shape::Pointed, [0.208, 0.398], 0.37, 0.377, 0.66),
            one(Shape::Pointed, [0.208, 0.398], 0.11, 0.377, 0.66),
            one(Shape::Pointed, [0.45, 0.388], 0.451, 0.354, 0.66),
            one(Shape::Pointed, [0.45, 0.388], 0.091, 0.354, 0.66),
            one(Shape::Pointed, [0.69, 0.339], 0.523, 0.328, 0.66),
            one(Shape::Pointed, [0.69, 0.339], 0.063, 0.328, 0.66),
            one(Shape::Pointed, [0.95, 0.25], 0.441, 0.3, 0.66),
            one(Shape::Pointed, [0.95, 0.25], 0.181, 0.3, 0.66),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/ハギ",
};

/// L'autunno: crisantemo, genziana, higanbana, anemone giapponese, cosmo, lespedeza.
pub const AUTUMN: SeasonSet = SeasonSet {
    name: "Autumn",
    begins: 9,
    flowers: [KIKU, RINDO, HIGANBANA, SHUMEIGIKU, KOSUMOSU, HAGI],
    light: [1.0, 0.9, 0.78],
    backdrop: Backdrop { file: "garden-autumn", tone: [0.593, 0.438, 0.304] },
    dress: Dress {
        silk: [200, 157, 129],
        glow: [251, 220, 182],
        cord: [195, 82, 57],
        veil: [36, 27, 19],
        motif: Motif::Shippo,
    },
    sound: Sound::Autumn,
};

// --- Inverno -------------------------------------------------------------------------------

/// Il calendario dei fiori d'inverno dell'orto botanico di Nishinomiya.
const WINTER_CALENDAR: &str = "https://www.nishi.or.jp/kotsu/kankyo/hanatomidori/shokubutsuen/hanadayori/2018hanadayori/hanagoyomi-winter.html";

const FUKUJUSO: Flower = Flower {
    name: "fukujusō",
    common: "adonide",
    species: "Adonis ramosa",
    silhouette: Silhouette::Cup,
    rig: Rig {
        palette: Palette { base: [195, 153, 0], middle: [251, 208, 52], tip: [255, 248, 157] },
        whorls: &[
            painted(Shape::Leaf, [-0.1, -0.72], -0.32, 0.5, 0.3, LEAF),
            painted(Shape::Leaf, [0.1, -0.72], 0.32, 0.5, 0.3, LEAF),
            // Una coppa lucida di molti petali: dietro un ventaglio alto, davanti un giro più basso,
            // e in mezzo il cuore verde-oro.
            one(Shape::Round, [-0.04, -0.55], -0.15, 1.15, 0.55),
            one(Shape::Round, [0.04, -0.55], 0.15, 1.15, 0.55),
            one(Shape::Round, [-0.03, -0.55], -0.1, 1.22, 0.55),
            one(Shape::Round, [0.03, -0.55], 0.1, 1.22, 0.55),
            one(Shape::Round, [-0.02, -0.55], -0.05, 1.28, 0.55),
            one(Shape::Round, [0.02, -0.55], 0.05, 1.28, 0.55),
            one(Shape::Round, [0.0, -0.55], 0.0, 1.3, 0.55),
            dot([0.0, 0.08], 0.26, Palette::plain([190, 160, 40], [222, 198, 70])),
            one(Shape::Round, [-0.06, -0.62], -0.1, 0.92, 0.6),
            one(Shape::Round, [0.06, -0.62], 0.1, 0.92, 0.6),
            one(Shape::Round, [-0.03, -0.64], -0.04, 0.98, 0.6),
            one(Shape::Round, [0.03, -0.64], 0.04, 0.98, 0.6),
        ],
    },
    source: WINTER_CALENDAR,
};

const RYU_NO_TAMA: Flower = Flower {
    name: "ryū no tama",
    common: "bacche di ofiopogon",
    species: "Ophiopogon japonicus",
    silhouette: Silhouette::SeasonPiece,
    rig: Rig {
        palette: Palette { base: [22, 52, 128], middle: [77, 134, 217], tip: [150, 190, 245] },
        whorls: &[
            // Fili d'erba scura e, in mezzo, le bacche lucide color cobalto.
            painted(Shape::Leaf, [0.0, -0.95], -0.14, 1.6, 0.12, DEEP_LEAF),
            painted(Shape::Leaf, [0.0, -0.95], -0.07, 1.75, 0.12, DEEP_LEAF),
            painted(Shape::Leaf, [0.0, -0.95], 0.0, 1.85, 0.12, DEEP_LEAF),
            painted(Shape::Leaf, [0.0, -0.95], 0.08, 1.7, 0.12, DEEP_LEAF),
            painted(Shape::Leaf, [0.0, -0.95], 0.15, 1.55, 0.12, DEEP_LEAF),
            one(Shape::Dot, [-0.12, 0.44], 0.0, 0.26, 1.0),
            one(Shape::Dot, [-0.34, 0.04], 0.0, 0.31, 1.0),
            one(Shape::Dot, [0.24, 0.16], 0.0, 0.33, 1.0),
            one(Shape::Dot, [0.42, -0.26], 0.0, 0.27, 1.0),
            one(Shape::Dot, [-0.02, -0.3], 0.0, 0.32, 1.0),
            dot([-0.22, 0.54], 0.06, GLINT),
            dot([-0.46, 0.16], 0.07, GLINT),
            dot([0.11, 0.29], 0.075, GLINT),
            dot([0.32, -0.16], 0.06, GLINT),
            dot([-0.14, -0.18], 0.07, GLINT),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/ジャノヒゲ",
};

const KANTSUBAKI: Flower = Flower {
    name: "kantsubaki",
    common: "camelia d'inverno",
    species: "Camellia sasanqua × japonica",
    silhouette: Silhouette::Rosette,
    rig: Rig {
        palette: Palette { base: [112, 0, 0], middle: [172, 0, 47], tip: [222, 96, 110] },
        whorls: &[
            Whorl::petals(Shape::Round, 7, 0.0, 1.0, 0.95),
            Whorl::petals(Shape::Round, 5, 0.3, 0.72, 0.82),
            Whorl::petals(Shape::Round, 3, 0.5, 0.46, 0.72),
            Whorl::centre(Shape::Dot, 1, 0.0, 0.2, 1.0, GOLD),
            Whorl::centre(Shape::Dot, 8, 0.12, 0.055, 1.0, POLLEN),
            Whorl::centre(Shape::Dot, 1, 0.0, 0.055, 1.0, POLLEN),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/サザンカ",
};

const SUISEN: Flower = Flower {
    name: "suisen",
    common: "narciso",
    species: "Narcissus tazetta var. chinensis",
    silhouette: Silhouette::Trumpet,
    rig: Rig {
        palette: Palette { base: [191, 190, 181], middle: [247, 245, 236], tip: [255, 255, 250] },
        whorls: &[
            Whorl::petals(Shape::Pointed, 3, 0.5, 0.9, 0.7),
            Whorl::petals(Shape::Pointed, 3, 0.0, 0.95, 0.7),
            // La piccola corona gialla al centro della stella bianca.
            painted(
                Shape::Dot,
                [0.0, 0.0],
                0.0,
                0.3,
                1.0,
                Palette { base: [226, 150, 20], middle: [250, 196, 48], tip: [255, 226, 120] },
            ),
            dot([0.0, 0.0], 0.17, Palette::plain([232, 132, 22], [244, 160, 40])),
            specks(Shape::Dot, 3, 0.0, 0.07, 0.035, 1.0, Palette::plain([250, 214, 90], [255, 232, 140])),
        ],
    },
    source: WINTER_CALENDAR,
};

const UME_STAMEN: Palette = Palette::plain([246, 226, 212], [255, 244, 236]);

const UME: Flower = Flower {
    name: "ume",
    common: "susino giapponese",
    species: "Prunus mume",
    silhouette: Silhouette::RoundStar,
    rig: Rig {
        palette: Palette { base: [200, 90, 124], middle: [230, 150, 172], tip: [255, 197, 212] },
        whorls: &[
            Whorl::petals(Shape::Round, 5, 0.0, 0.88, 0.98),
            specks(Shape::Filament, 12, 0.0, 0.0, 0.42, 0.07, UME_STAMEN),
            specks(Shape::Dot, 12, 0.0, 0.42, 0.03, 1.0, Palette::plain([236, 192, 52], [250, 214, 90])),
            Whorl::centre(Shape::Dot, 1, 0.0, 0.07, 1.0, Palette::plain([176, 196, 80], [200, 214, 100])),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/ウメ",
};

const HABOTAN: Flower = Flower {
    name: "habotan",
    common: "cavolo ornamentale",
    species: "Brassica oleracea var. acephala",
    silhouette: Silhouette::Unique,
    rig: Rig {
        palette: Palette { base: [99, 30, 118], middle: [150, 82, 171], tip: [208, 162, 216] },
        whorls: &[
            // Una rosetta di foglie increspate: verdi fuori, viola verso il centro.
            Whorl {
                fill: Fill::Painted(Palette {
                    base: [52, 92, 80],
                    middle: [96, 140, 118],
                    tip: [172, 200, 182],
                }),
                ..Whorl::petals(Shape::Ruffle, 8, 0.0, 1.0, 1.0)
            },
            Whorl::petals(Shape::Ruffle, 8, 0.5, 0.78, 0.95),
            Whorl::petals(Shape::Ruffle, 6, 0.25, 0.56, 0.95),
            Whorl::petals(Shape::Ruffle, 5, 0.7, 0.38, 0.95),
            Whorl::petals(Shape::Ruffle, 3, 0.0, 0.22, 1.0),
        ],
    },
    source: "https://ja.wikipedia.org/wiki/ハボタン",
};

/// L'inverno: adonide, bacche di ofiopogon, camelia d'inverno, narciso, susino, cavolo
/// ornamentale.
pub const WINTER: SeasonSet = SeasonSet {
    name: "Winter",
    begins: 12,
    flowers: [FUKUJUSO, RYU_NO_TAMA, KANTSUBAKI, SUISEN, UME, HABOTAN],
    light: [0.88, 0.94, 1.0],
    backdrop: Backdrop { file: "garden-winter", tone: [0.654, 0.702, 0.751] },
    dress: Dress {
        silk: [191, 204, 216],
        glow: [219, 243, 255],
        cord: [174, 59, 75],
        veil: [21, 30, 38],
        motif: Motif::Kikko,
    },
    sound: Sound::Winter,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shorthands_of_the_garden_place_one_element_or_a_ring() {
        let petal = one(Shape::Urn, [0.2, 0.4], 0.5, 0.6, 0.7);
        assert_eq!((petal.at, petal.count, petal.offset, petal.fill), ([0.2, 0.4], 1, 0.5, Fill::Petal));
        assert_eq!(painted(Shape::Leaf, [0.0, 0.0], 0.1, 1.0, 0.4, LEAF).fill, Fill::Painted(LEAF));
        let berry = dot([0.1, 0.2], 0.05, GLINT);
        assert_eq!(
            (berry.shape, berry.length, berry.width, berry.fill),
            (Shape::Dot, 0.05, 1.0, Fill::Plain(GLINT))
        );
        let rays = ring(Shape::Pointed, 12, 0.5, 0.3, 0.7, 0.4);
        assert_eq!((rays.count, rays.offset, rays.distance), (12, 0.5, 0.3));
        let seeds = specks(Shape::Dot, 10, 0.25, 0.36, 0.035, 1.0, POLLEN);
        assert_eq!((seeds.offset, seeds.distance, seeds.fill), (0.25, 0.36, Fill::Plain(POLLEN)));
    }
}
