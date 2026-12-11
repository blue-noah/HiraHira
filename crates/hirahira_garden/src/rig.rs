//! Un fiore come dati: un rig, cioè corone di petali attorno a un centro (ADR 0010).
//!
//! Un rig non contiene codice: forme, numero e disposizione dei petali, colori. Il renderer lo
//! espande nei petali da disegnare, ciascuno con la sua posa, e li tassella e colora lui.
//!
//! Le unità sono quelle del fiore: un petalo lungo 1 arriva al bordo del fiore; y va verso l'alto.
//! Gli angoli delle corone girano in senso orario da mezzogiorno, come i petali sul quadrante.

use crate::shape::{Point, Shape};

/// Un colore in sRGB a 8 bit per canale.
pub type Rgb = [u8; 3];

/// I tre colori di una sfumatura: la base, il corpo a poco meno di metà, la punta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Il colore della base, il più scuro: scurisce anche il bordo.
    pub base: Rgb,
    /// Il colore del corpo: il colore che si vede da lontano.
    pub middle: Rgb,
    /// Il colore della punta, il più chiaro.
    pub tip: Rgb,
}

impl Palette {
    /// Un colore quasi uniforme che schiarisce appena verso la punta.
    #[must_use]
    pub const fn plain(colour: Rgb, lighter: Rgb) -> Self {
        Self { base: colour, middle: colour, tip: lighter }
    }
}

/// Come si colora una corona.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// Con i colori del fiore, le pennellate e il bordo da acquerello: sono i petali che il
    /// vento porta via.
    Petal,
    /// Come un petalo, ma con colori suoi: foglie, sepali, bacche.
    Painted(Palette),
    /// Con colori suoi, lisci: stami, pistilli, dischi del centro. Restano al centro e svaniscono
    /// mentre il vento sfoglia il fiore.
    Plain(Palette),
}

impl Fill {
    /// Il vento la porta via come un petalo.
    #[must_use]
    pub const fn is_petal(self) -> bool {
        !matches!(self, Self::Plain(_))
    }
}

/// Una corona: petali uguali, alla stessa distanza dal suo centro, distribuiti su un giro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whorl {
    /// La forma dei petali.
    pub shape: Shape,
    /// Il centro della corona, dal centro del fiore: quasi sempre il centro stesso; altrove per
    /// le campanelle di un ramo, le bacche di un grappolo, le foglie di uno stelo.
    pub at: Point,
    /// Quanti petali.
    pub count: u8,
    /// Di quanto la corona è girata, in parti del passo tra due petali.
    pub offset: f32,
    /// Dove sta la base dei petali, dal centro della corona.
    pub distance: f32,
    /// La lunghezza dei petali.
    pub length: f32,
    /// La larghezza dei petali, in parti della lunghezza.
    pub width: f32,
    /// Il colore.
    pub fill: Fill,
}

impl Whorl {
    /// Petali con i colori del fiore, attaccati al centro: si spostano con `distance` e `at`.
    #[must_use]
    pub const fn petals(shape: Shape, count: u8, offset: f32, length: f32, width: f32) -> Self {
        Self { shape, at: [0.0, 0.0], count, offset, distance: 0.0, length, width, fill: Fill::Petal }
    }

    /// Una parte del centro con colori suoi, lisci.
    #[must_use]
    pub const fn centre(
        shape: Shape,
        count: u8,
        distance: f32,
        length: f32,
        width: f32,
        palette: Palette,
    ) -> Self {
        Self {
            shape,
            at: [0.0, 0.0],
            count,
            offset: 0.0,
            distance,
            length,
            width,
            fill: Fill::Plain(palette),
        }
    }

    /// Un elemento solo, con la base in `at`, girato di `turn` giri in senso orario da
    /// mezzogiorno.
    #[must_use]
    pub const fn single(shape: Shape, at: Point, turn: f32, length: f32, width: f32, fill: Fill) -> Self {
        Self { shape, at, count: 1, offset: turn, distance: 0.0, length, width, fill }
    }
}

/// Un fiore: le corone, dalla più lontana, disegnata per prima, alla più vicina.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig {
    /// I colori dei petali.
    pub palette: Palette,
    /// Le corone, nell'ordine in cui si disegnano.
    pub whorls: &'static [Whorl],
}

impl Rig {
    /// Gli elementi più numerosi che un rig può avere.
    pub const MAX_ELEMENTS: usize = 48;

    /// Quanti elementi ha il rig, in tutte le corone.
    #[must_use]
    pub fn elements(&self) -> usize {
        self.whorls.iter().map(|whorl| usize::from(whorl.count)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shorthands_build_whorls_and_palettes() {
        let petals = Whorl::petals(Shape::Round, 7, 0.3, 0.72, 0.82);
        assert_eq!((petals.at, petals.distance, petals.fill), ([0.0, 0.0], 0.0, Fill::Petal));
        let pollen = Palette::plain([1, 2, 3], [4, 5, 6]);
        assert_eq!(pollen, Palette { base: [1, 2, 3], middle: [1, 2, 3], tip: [4, 5, 6] });
        let dots = Whorl::centre(Shape::Dot, 8, 0.12, 0.055, 1.0, pollen);
        assert_eq!((dots.offset, dots.distance, dots.fill), (0.0, 0.12, Fill::Plain(pollen)));
        let leaf = Whorl::single(Shape::Leaf, [0.3, -0.1], 0.25, 0.5, 0.6, Fill::Painted(pollen));
        assert_eq!((leaf.at, leaf.count, leaf.offset, leaf.distance), ([0.3, -0.1], 1, 0.25, 0.0));
        let rig = Rig { palette: pollen, whorls: &[] };
        assert_eq!(rig.elements(), 0);
    }
}
