//! La disposizione dello schermo dell'Amiga: il campo, il kakejiku attorno e l'ema accanto.
//!
//! Il file è uno solo per due crate: `hirahira_assets` ci disegna kakejiku ed ema nel dipinto, e
//! il gioco (`amiga/hirahira-amiga`, che lo include con `#[path]`) ci mette fiori, anteprime e
//! punteggio. Per questo usa solo `core`, e numeri interi in pixel dello schermo.
//!
//! Lo schermo è hires interlacciato PAL, 640 × 512: ha lo stesso rapporto di 320 × 256, quindi un
//! pixel è largo 16/15 della sua altezza e il dipinto riempie un monitor 4:3. Le celle sono larghe
//! 48 pixel e alte 40, e il fiore, 40 × 40, sta al centro, con 4 pixel vuoti per lato
//! ([`FLOWER_INSET`]): così tra due fiori affiancati c'è sempre spazio per un cambio di banco
//! degli sprite a metà riga, sulla griglia di 8 pixel del copper. Il campo di 6 × 12 celle misura
//! 288 × 480, con 16 righe sopra e sotto per la seta e i bastoni del kakejiku; l'ema sta a destra,
//! come nel gioco desktop. Il campo comincia a x = 128, su una parola, e ogni cella sta in tre
//! parole intere ([`FIELD`]).
//!
//! Le misure della lores 320 × 256 con le celle di 20 pixel, del 15 dicembre 2026, si ritrovano
//! raddoppiate: i filetti sono di due pixel, così in interlacciato una riga sola non sfarfalla.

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
pub const SCREEN_WIDTH: i16 = 640;
/// L'altezza dello schermo PAL interlacciato.
pub const SCREEN_HEIGHT: i16 = 512;

/// Lo spessore dei filetti e degli orli: due pixel, due righe di quadro, una per semiquadro.
pub const LINE: i16 = 2;
/// La larghezza di una cella del campo: tre parole.
pub const CELL_WIDTH: i16 = 48;
/// L'altezza di una cella del campo.
pub const CELL_HEIGHT: i16 = 40;
/// Il lato di un fiore, nelle celle, negli sprite e nelle anteprime.
pub const FLOWER: i16 = 40;
/// Di quanti pixel il fiore sta a destra dell'orlo sinistro della sua cella: al centro.
pub const FLOWER_INSET: i16 = (CELL_WIDTH - FLOWER) / 2;
/// Il campo: 6 × 12 celle, con 16 righe sopra e sotto.
pub const FIELD: Rect = Rect { x: 128, y: 16, width: 6 * CELL_WIDTH, height: 12 * CELL_HEIGHT };

/// Il filetto d'oro attorno al campo, largo due pixel: il bordo esterno.
pub const HAIRLINE: Rect = grow(FIELD, LINE, LINE);
/// La seta del kakejiku: il bordo esterno. Tra il filetto e il bordo, 10 pixel ai lati e 6 sopra
/// e sotto.
pub const SILK: Rect = grow(HAIRLINE, 10, 6);
/// Il bastone in alto, laccato: sporge di due pixel dalla seta e arriva in cima allo schermo.
pub const ROD: Rect = Rect { x: SILK.x - LINE, y: 0, width: SILK.width + 2 * LINE, height: SILK.y };
/// Il rullo in basso, laccato come il bastone, fino in fondo allo schermo.
pub const ROLLER: Rect = Rect {
    x: SILK.x - LINE,
    y: SILK.bottom(),
    width: SILK.width + 2 * LINE,
    height: SCREEN_HEIGHT - SILK.bottom(),
};
/// I pomoli alle estremità del rullo.
pub const KNOBS: [Rect; 2] = [
    Rect { x: ROLLER.x - 8, y: ROLLER.y, width: 8, height: ROLLER.height },
    Rect { x: ROLLER.right(), y: ROLLER.y, width: 8, height: ROLLER.height },
];

/// L'ema, dalla punta del tetto al fondo, come sul desktop.
pub const EMA: Rect = Rect { x: FIELD.right() + 26, y: FIELD.y, width: 140, height: 188 };
/// L'altezza del tetto a due falde, dalla punta alla gronda.
pub const EMA_ROOF: i16 = 22;
/// Il foro del cordino: il centro.
pub const EMA_HOLE: (i16, i16) = (EMA.x + EMA.width / 2, EMA.y + 14);
/// Le nicchie incise per le prossime due coppie: la prima più in alto, la seconda più in basso,
/// come le sedi del desktop. Ognuna ha due celle e quattro pixel d'orlo per lato, due d'ombra e
/// due di luce. Le anteprime cominciano a 8 e a 0 bit da una parola: la riga di un fiore sta in tre
/// parole, come nel campo.
pub const NICHES: [Rect; 2] = [
    Rect { x: EMA.x + 10, y: EMA.y + EMA_ROOF + 8, width: FLOWER + 4 * LINE, height: 2 * FLOWER + 4 * LINE },
    Rect { x: EMA.x + 82, y: EMA.y + EMA_ROOF + 16, width: FLOWER + 4 * LINE, height: 2 * FLOWER + 4 * LINE },
];
/// Dove sta la cella del fiore di sopra di ogni anteprima; quello di sotto è una cella più giù.
pub const PREVIEWS: [(i16, i16); 2] =
    [(NICHES[0].x + 2 * LINE, NICHES[0].y + 2 * LINE), (NICHES[1].x + 2 * LINE, NICHES[1].y + 2 * LINE)];
/// La carta washi del punteggio.
pub const LABEL: Rect = Rect { x: EMA.x + 8, y: NICHES[1].bottom() + 8, width: EMA.width - 16, height: 36 };
/// L'altezza delle cifre del punteggio, a pennello.
pub const DIGIT_HEIGHT: i16 = 28;
/// Il punteggio: il centro della riga e la cima delle cifre.
pub const SCORE: (i16, i16) = (LABEL.x + LABEL.width / 2, LABEL.y + (LABEL.height - DIGIT_HEIGHT) / 2);
/// Le parti dell'ema che cambiano, le nicchie e la carta, da ricomporre quando cambiano anteprime o
/// punteggio: allargate a parole, dalla x = 448 alla 576, otto parole che sono quattro parole
/// lunghe.
pub const EMA_CHANGING: Rect = Rect {
    x: LABEL.x / 16 * 16,
    y: NICHES[0].y,
    width: (LABEL.right() + 15) / 16 * 16 - LABEL.x / 16 * 16,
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
    fn the_field_has_sixteen_rows_above_and_below_and_starts_on_a_word() {
        assert_eq!((FIELD.x, FIELD.y, FIELD.width, FIELD.height), (128, 16, 288, 480));
        assert_eq!(SCREEN_HEIGHT - FIELD.bottom(), 16);
        assert_eq!(FIELD.x % 16, 0);
        // Ogni colonna comincia su una parola, e il fiore 4 pixel più in là.
        assert!((0..6).all(|column| (FIELD.x + column * CELL_WIDTH) % 16 == 0));
        assert_eq!((FLOWER, FLOWER_INSET, CELL_HEIGHT), (40, 4, 40));
    }

    #[test]
    fn the_scroll_fills_the_rows_above_and_below_the_field() {
        assert_eq!((ROD.y, ROD.bottom()), (0, SILK.y));
        assert_eq!((ROLLER.y, ROLLER.bottom()), (SILK.bottom(), SCREEN_HEIGHT));
        assert_eq!(HAIRLINE.bottom(), FIELD.bottom() + LINE);
        assert_eq!((FIELD.x - SILK.x, SILK.right() - FIELD.right()), (12, 12));
        assert_eq!((SILK.x, SILK.y, SILK.width, SILK.height), (116, 8, 312, 496));
        assert!(KNOBS[0].x >= 0 && KNOBS[1].right() < EMA.x);
    }

    #[test]
    fn the_ema_holds_its_niches_the_paper_and_the_score() {
        assert_eq!((EMA.x, EMA.y, EMA.width, EMA.height), (442, 16, 140, 188));
        assert!(EMA.x > SILK.right() && EMA.right() <= SCREEN_WIDTH);
        assert_eq!(PREVIEWS, [(456, 50), (528, 58)]);
        assert_eq!((LABEL.x, LABEL.y, LABEL.width, LABEL.height), (450, 150, 124, 36));
        assert_eq!(SCORE, (512, 154));
        for niche in NICHES {
            assert!(inside(niche, EMA));
            assert!(niche.y >= EMA.y + EMA_ROOF);
            assert!(inside(niche, EMA_CHANGING));
        }
        for (x, y) in PREVIEWS {
            let pair = Rect { x, y, width: FLOWER, height: 2 * FLOWER };
            assert!(NICHES.iter().any(|niche| inside(pair, *niche)));
            assert!((x - EMA_CHANGING.x) % 16 + FLOWER <= 48, "la riga sta in tre parole");
        }
        assert_eq!((EMA_CHANGING.x, EMA_CHANGING.right()), (448, 576));
        assert_eq!(EMA_CHANGING.width % 32, 0, "parole lunghe intere");
        assert!(inside(LABEL, EMA) && inside(LABEL, EMA_CHANGING));
        assert!(SCORE.1 >= LABEL.y && SCORE.1 + DIGIT_HEIGHT <= LABEL.bottom());
        assert!(LABEL.contains(SCORE.0, SCORE.1));
        assert!(!LABEL.contains(LABEL.right(), LABEL.y) && !LABEL.contains(LABEL.x, LABEL.y - 1));
        assert!(EMA.contains(EMA_HOLE.0, EMA_HOLE.1));
    }
}
