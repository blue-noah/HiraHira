//! La disposizione dello schermo dell'Amiga: il campo, il kakejiku attorno e l'ema accanto.
//!
//! Il file è uno solo per due crate: `hirahira_assets` ci disegna kakejiku ed ema nel dipinto, e
//! il gioco (`amiga/hirahira-amiga`, che lo include con `#[path]`) ci mette fiori, anteprime e
//! punteggio. Per questo usa solo `core`, e numeri interi in pixel dello schermo 320 × 256.
//!
//! Il dipinto riempie lo schermo. Le celle sono di 20 pixel: il campo di 6 × 12 celle misura
//! 120 × 240, con 8 righe sopra e sotto per la seta e i bastoni del kakejiku. Campo ed ema stanno
//! come nel gioco desktop: 10 celle in tutto, il campo di 6, uno spazio di 0,8 e il pannello di
//! 3,2, centrati. Il campo comincia a x = 64, su una parola: la CPU compone le celle più in fretta.

/// Un rettangolo in pixel dello schermo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    /// La x a sinistra.
    pub x: i16,
    /// La y in alto.
    pub y: i16,
    /// Larghezza.
    pub width: i16,
    /// Altezza.
    pub height: i16,
}

impl Rect {
    /// La x subito dopo il bordo destro.
    #[must_use]
    pub const fn right(&self) -> i16 {
        self.x + self.width
    }

    /// La y subito sotto il bordo inferiore.
    #[must_use]
    pub const fn bottom(&self) -> i16 {
        self.y + self.height
    }

    /// Vero se il punto sta dentro.
    #[must_use]
    pub const fn contains(&self, x: i16, y: i16) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

/// La larghezza dello schermo.
pub const SCREEN_WIDTH: i16 = 320;
/// L'altezza dello schermo PAL.
pub const SCREEN_HEIGHT: i16 = 256;

/// Il lato di una cella del campo.
pub const CELL: i16 = 20;
/// Il campo: 6 × 12 celle, con 8 righe sopra e sotto.
pub const FIELD: Rect = Rect { x: 64, y: 8, width: 6 * CELL, height: 12 * CELL };

/// Il filetto d'oro attorno al campo, largo un pixel: il bordo esterno.
pub const HAIRLINE: Rect = grow(FIELD, 1, 1);
/// La seta del kakejiku: il bordo esterno. Tra il filetto e il bordo, 5 pixel ai lati e 3 sopra
/// e sotto.
pub const SILK: Rect = grow(HAIRLINE, 5, 3);
/// Il bastone in alto, laccato: sporge di un pixel dalla seta e arriva in cima allo schermo.
pub const ROD: Rect = Rect { x: SILK.x - 1, y: 0, width: SILK.width + 2, height: SILK.y };
/// Il rullo in basso, laccato come il bastone, fino in fondo allo schermo.
pub const ROLLER: Rect =
    Rect { x: SILK.x - 1, y: SILK.bottom(), width: SILK.width + 2, height: SCREEN_HEIGHT - SILK.bottom() };
/// I pomoli alle estremità del rullo.
pub const KNOBS: [Rect; 2] = [
    Rect { x: ROLLER.x - 4, y: ROLLER.y, width: 4, height: ROLLER.height },
    Rect { x: ROLLER.right(), y: ROLLER.y, width: 4, height: ROLLER.height },
];

/// L'ema, dalla punta del tetto al fondo: 0,14 celle più largo del pannello per lato, come sul
/// desktop.
pub const EMA: Rect = Rect { x: FIELD.right() + 13, y: FIELD.y, width: 70, height: 94 };
/// L'altezza del tetto a due falde, dalla punta alla gronda.
pub const EMA_ROOF: i16 = 11;
/// Il foro del cordino: il centro.
pub const EMA_HOLE: (i16, i16) = (EMA.x + EMA.width / 2, EMA.y + 7);
/// Le nicchie incise per le prossime due coppie: la prima più in alto, la seconda più in basso,
/// come le sedi del desktop. Ognuna ha due celle e un pixel d'orlo con uno di luce per lato. Le
/// anteprime cominciano a 12 e a 0 bit da una parola: la riga di un fiore sta in una parola lunga.
pub const NICHES: [Rect; 2] = [
    Rect { x: EMA.x + 5, y: EMA.y + EMA_ROOF + 4, width: CELL + 4, height: 2 * CELL + 4 },
    Rect { x: EMA.x + 41, y: EMA.y + EMA_ROOF + 8, width: CELL + 4, height: 2 * CELL + 4 },
];
/// Dove sta la cella del fiore di sopra di ogni anteprima; quello di sotto è una cella più giù.
pub const PREVIEWS: [(i16, i16); 2] =
    [(NICHES[0].x + 2, NICHES[0].y + 2), (NICHES[1].x + 2, NICHES[1].y + 2)];
/// La carta washi del punteggio.
pub const LABEL: Rect = Rect { x: EMA.x + 4, y: NICHES[1].bottom() + 4, width: EMA.width - 8, height: 18 };
/// L'altezza delle cifre del punteggio, a pennello.
pub const DIGIT_HEIGHT: i16 = 14;
/// Il punteggio: il centro della riga e la cima delle cifre.
pub const SCORE: (i16, i16) = (LABEL.x + LABEL.width / 2, LABEL.y + (LABEL.height - DIGIT_HEIGHT) / 2);
/// Le parti dell'ema che cambiano, le nicchie e la carta, da ricomporre quando cambiano anteprime o
/// punteggio: allargate a parole lunghe, dalla x = 192 alla 288.
pub const EMA_CHANGING: Rect = Rect {
    x: EMA.x / 32 * 32,
    y: NICHES[0].y,
    width: (EMA.right() + 31) / 32 * 32 - EMA.x / 32 * 32,
    height: LABEL.bottom() - NICHES[0].y,
};

/// Il rettangolo allargato di `side` pixel a sinistra e a destra e di `end` sopra e sotto.
#[must_use]
pub const fn grow(rect: Rect, side: i16, end: i16) -> Rect {
    Rect { x: rect.x - side, y: rect.y - end, width: rect.width + 2 * side, height: rect.height + 2 * end }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn inside(inner: Rect, outer: Rect) -> bool {
        inner.x >= outer.x
            && inner.y >= outer.y
            && inner.right() <= outer.right()
            && inner.bottom() <= outer.bottom()
    }

    #[test]
    fn the_field_has_eight_rows_above_and_below_and_starts_on_a_word() {
        assert_eq!((FIELD.width, FIELD.height), (120, 240));
        assert_eq!(FIELD.y, 8);
        assert_eq!(SCREEN_HEIGHT - FIELD.bottom(), 8);
        assert_eq!(FIELD.x % 16, 0);
    }

    #[test]
    fn the_scroll_fills_the_rows_above_and_below_the_field() {
        assert_eq!((ROD.y, ROD.bottom()), (0, SILK.y));
        assert_eq!((ROLLER.y, ROLLER.bottom()), (SILK.bottom(), SCREEN_HEIGHT));
        assert_eq!(HAIRLINE.bottom(), FIELD.bottom() + 1);
        assert_eq!((FIELD.x - SILK.x, SILK.right() - FIELD.right()), (6, 6));
        assert!(KNOBS[0].x >= 0 && KNOBS[1].right() < EMA.x);
    }

    #[test]
    fn the_ema_holds_its_niches_the_paper_and_the_score() {
        assert!(EMA.x > SILK.right() && EMA.right() <= SCREEN_WIDTH);
        for niche in NICHES {
            assert!(inside(niche, EMA));
            assert!(niche.y >= EMA.y + EMA_ROOF);
            assert!(inside(niche, EMA_CHANGING));
        }
        for (x, y) in PREVIEWS {
            let pair = Rect { x, y, width: CELL, height: 2 * CELL };
            assert!(NICHES.iter().any(|niche| inside(pair, *niche)));
            assert!((x - EMA_CHANGING.x) % 16 + CELL <= 32, "la riga sta in una parola lunga");
        }
        assert_eq!((EMA_CHANGING.x, EMA_CHANGING.right()), (192, 288));
        assert!(inside(EMA, Rect { y: EMA.y, height: EMA.height, ..EMA_CHANGING }));
        assert!(inside(LABEL, EMA) && inside(LABEL, EMA_CHANGING));
        assert!(SCORE.1 >= LABEL.y && SCORE.1 + DIGIT_HEIGHT <= LABEL.bottom());
        assert!(LABEL.contains(SCORE.0, SCORE.1));
        assert!(!LABEL.contains(LABEL.right(), LABEL.y) && !LABEL.contains(LABEL.x, LABEL.y - 1));
        assert!(EMA.contains(EMA_HOLE.0, EMA_HOLE.1));
    }
}
