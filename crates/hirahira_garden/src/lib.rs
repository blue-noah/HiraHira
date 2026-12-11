//! Il catalogo dei fiori di HiraHira (ADR 0012): arene, stagioni, fiori e i loro rig.
//!
//! È l'unica fonte di verità per fiori, colori e sagome. Il core conosce solo sei posti astratti
//! (ADR 0011); il catalogo dice quale fiore occupa un posto in una stagione di un'arena. È pura
//! descrizione: dati `const`, senza libreria standard e senza allocazioni. Il renderer dipende
//! dal catalogo, non il contrario: qui ci sono le forme e i colori, là il tassellatore e lo shader.
//!
//! Le regole di leggibilità del piano `fiori-di-stagione.md` sono i test del catalogo: sagome
//! diverse e colori distinti, anche in scala di grigi e per chi vede i colori in modo diverso, in
//! ogni prefisso dei posti.

#![cfg_attr(not(test), no_std)]

mod catalogue;
mod japan;
mod rig;
mod shape;

pub use catalogue::{Arena, Blossom, Family, Flower, JAPANESE_GARDEN, SeasonSet, Silhouette};
pub use rig::{Fill, Palette, Rgb, Rig, Whorl};
pub use shape::{Outline, Point, Segment, Shape};
