//! La scena: cosa disegnare in un frame, in coordinate del campo.
//!
//! L'unità è la cella: il campo va da (0, 0) in basso a sinistra a ([`COLUMNS`], [`ROWS`]) in
//! alto a destra; il centro della cella (c, r) è (c + 0.5, r + 0.5). La riga [`ROWS`] - 1 è
//! nascosta: chi disegna la taglia.
//!
//! [`COLUMNS`]: hirahira_core::COLUMNS
//! [`ROWS`]: hirahira_core::ROWS

use hirahira_core::{Blossom, PairKinds, Season};

/// Tutto ciò che serve per disegnare un frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// Lo sfondo del giardino.
    pub background: Background,
    /// Gli sprite, nell'ordine in cui disegnarli.
    pub sprites: Vec<Sprite>,
    /// Le prossime due coppie.
    pub preview: [PairKinds; 2],
    /// Il punteggio.
    pub score: u32,
    /// L'anello della catena in corso, zero se non c'è catena.
    pub chain: u8,
}

/// Lo sfondo: durante un cambio di stagione la nuova si sovrappone alla precedente.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Background {
    /// La stagione in corso.
    pub season: Season,
    /// La stagione precedente, ancora visibile durante il cambio.
    pub previous: Season,
    /// Quanto è visibile la stagione in corso, da 0 a 1.
    pub mix: f32,
    /// La luce della stagione, per cui moltiplicare il colore di fiori, petali e anteprime.
    pub tint: [f32; 3],
}

/// Un'immagine del gioco in una posizione.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// L'immagine.
    pub image: Image,
    /// Il centro, in celle da sinistra.
    pub x: f32,
    /// Il centro, in celle dal basso.
    pub y: f32,
    /// La larghezza, 1 = una cella.
    pub scale_x: f32,
    /// L'altezza, 1 = una cella.
    pub scale_y: f32,
    /// La rotazione in radianti, in senso antiorario.
    pub rotation: f32,
    /// L'opacità, da 0 a 1.
    pub opacity: f32,
    /// La luce che si somma all'immagine dove è opaca, da 0 a 1.
    pub light: f32,
    /// Il colore per cui moltiplicare l'immagine: il bianco la lascia com'è.
    pub tint: [f32; 3],
}

impl Sprite {
    /// L'immagine con il centro in (x, y): grande una cella, dritta, opaca, senza luce né tinta.
    #[must_use]
    pub const fn new(image: Image, x: f32, y: f32) -> Self {
        Self {
            image,
            x,
            y,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation: 0.0,
            opacity: 1.0,
            light: 0.0,
            tint: [1.0; 3],
        }
    }

    /// La stessa immagine, ingrandita di `scale` in larghezza e in altezza.
    #[must_use]
    pub const fn scaled(self, scale: f32) -> Self {
        Self { scale_x: scale, scale_y: scale, ..self }
    }
}

/// Le immagini del gioco.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Image {
    /// Un fiore in una posa.
    Blossom(Blossom, Pose),
    /// La sagoma di dove atterrerà un fiore della coppia.
    Ghost(Blossom),
    /// Lo stelo che collega due fiori uguali vicini: orizzontale, centrato tra i due.
    Bridge,
    /// Un bocciolo con la brina.
    Frost(FrostPose),
    /// Un petalo che vola, con una delle tre forme.
    Petal(u8, Tint),
    /// Un piccolo scoppio di stelline.
    Sparkle,
}

/// La posa di un fiore.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pose {
    /// Fermo, o schiacciato da un atterraggio con la scala.
    Idle,
    /// Portato via dal vento: frame da 0 a 4.
    Wind(u8),
}

/// La posa di un bocciolo con la brina.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FrostPose {
    /// Intatto.
    Idle,
    /// Si scioglie: frame da 0 a 2.
    Melting(u8),
}

/// Il colore di un petalo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tint {
    /// Il colore di un fiore.
    Blossom(Blossom),
    /// Il bianco della brina.
    Frost,
}
