//! Il catalogo: arene, stagioni e fiori, con le regole di leggibilità del piano
//! `fiori-di-stagione.md` verificate nei test (ADR 0012).

use hirahira_core::Variety;

use crate::japan;
use crate::rig::{Rgb, Rig};

/// Le sagome della tassonomia fissa: in ogni stagione i sei fiori ne hanno sei diverse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Silhouette {
    /// Stella tonda: cinque petali larghi, piatta. Ciliegio, susino.
    RoundStar,
    /// Rosetta piena: petali a strati. Camelia, peonia.
    Rosette,
    /// Grappolo o spiga. Glicine, lavanda.
    Cluster,
    /// Stella appuntita: petali stretti. Forsizia.
    PointedStar,
    /// Campana, pendula o rivolta in alto. Mughetto, genziana.
    Bell,
    /// Trombetta: corona al centro di una stella. Narciso.
    Trumpet,
    /// Coppa: petali raccolti. Loto, tulipano.
    Cup,
    /// Disco raggiato: cuore grande e raggi. Girasole, cosmo.
    Rayed,
    /// Pompon: sfera di fiorellini o di petali. Ortensia, crisantemo a pompon.
    Pompon,
    /// Forma unica: al massimo una per stagione. Higanbana, iris.
    Unique,
    /// Pezzo di stagione: foglie o bacche. Acero, nanten.
    SeasonPiece,
}

/// La famiglia di colore di un posto: uguale in tutte le stagioni e in tutte le arene. Il colore
/// dice quali fiori si uniscono; la forma racconta la stagione.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    /// Giallo: chiaro e caldo.
    Yellow,
    /// Blu: opposto al giallo per tinta e luminosità.
    Blue,
    /// Cremisi: scuro e caldo.
    Crimson,
    /// Bianco: il più chiaro, neutro.
    White,
    /// Rosa: tra il bianco e il cremisi.
    Pink,
    /// Viola: il più vicino agli altri, entra per ultimo.
    Violet,
}

impl Family {
    /// La famiglia di colore del posto, nell'ordine di entrata: giallo, blu, cremisi, bianco,
    /// rosa, viola.
    #[must_use]
    pub const fn of(variety: Variety) -> Self {
        match variety {
            Variety::First => Self::Yellow,
            Variety::Second => Self::Blue,
            Variety::Third => Self::Crimson,
            Variety::Fourth => Self::White,
            Variety::Fifth => Self::Pink,
            Variety::Sixth => Self::Violet,
        }
    }
}

/// Un fiore, o un pezzo di stagione, del catalogo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flower {
    /// Il nome giapponese, traslitterato.
    pub name: &'static str,
    /// Il nome italiano.
    pub common: &'static str,
    /// La specie botanica.
    pub species: &'static str,
    /// La sagoma nella tassonomia.
    pub silhouette: Silhouette,
    /// La forma e i colori: il colore del posto è il corpo dei petali, `rig.palette.middle`.
    pub rig: Rig,
    /// Dove si verificano stagione di fioritura e colore.
    pub source: &'static str,
}

/// Lo sfondo dipinto di una stagione (ADR 0017, ADR 0022): il nome del file, senza estensione,
/// e il colore medio del dipinto, che si vede mentre il dipinto arriva. Su macOS il file è un
/// QOI in `assets/build`, incluso nel programma; nel browser un WebP in `assets/build/web`,
/// scaricato a parte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    /// Il nome del file, senza estensione: per esempio `garden-spring`.
    pub file: &'static str,
    /// Il colore medio del dipinto, in sRGB da 0 a 1. Un test controlla che resti quello dei
    /// pixel.
    pub tone: [f32; 3],
}

/// Il motivo tessuto nella seta del rotolo (ADR 0016). Il numero è quello che legge lo shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Motif {
    /// Foglie di canapa: triangoli divisi dai raggi verso il centro.
    Asanoha = 0,
    /// Onde del mare azzurro: archi concentrici a scaglie.
    Seigaiha = 1,
    /// I sette tesori: cerchi che si intrecciano.
    Shippo = 2,
    /// Il guscio della tartaruga: esagoni con un esagono dentro.
    Kikko = 3,
}

/// I colori e il motivo del rotolo in una stagione (ADR 0016).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dress {
    /// La seta della montatura.
    pub silk: Rgb,
    /// La luce del cielo del rotolo e della foschia.
    pub glow: Rgb,
    /// Il cordino, il nodo e il fiorellino del divisore.
    pub cord: Rgb,
    /// Il velo dentro il campo: un'ombra appena tinta.
    pub veil: Rgb,
    /// Il motivo della seta.
    pub motif: Motif,
}

/// Come suona una stagione (ADR 0008, ADR 0014): tonalità, timbri e suoni d'ambiente. Per ora
/// i suoni sono i quattro delle stagioni temperate; un'arena con stagioni diverse, come quella
/// dei monsoni, ne aggiungerà di suoi.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    /// Koto e uccellini, in maggiore.
    Spring,
    /// Flauto, fūrin e cicale, in maggiore.
    Summer,
    /// Legni e grilli, in minore.
    Autumn,
    /// Celesta, sonagli e neve, in minore.
    Winter,
}

/// Una stagione di un'arena: il mese in cui comincia, i sei fiori nell'ordine dei posti, la luce,
/// lo sfondo, il rotolo e il suono. I petali che volano sono quelli dei suoi fiori.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeasonSet {
    /// Il nome della stagione, in inglese.
    pub name: &'static str,
    /// Il mese in cui comincia nel luogo dell'arena, da 1, gennaio, a 12, dicembre: finisce
    /// quando comincia la stagione dopo (ADR 0022).
    pub begins: u8,
    /// I fiori, uno per posto, nell'ordine di [`Variety::ALL`].
    pub flowers: [Flower; 6],
    /// La luce della stagione, per cui moltiplicare il colore di fiori, petali e anteprime.
    pub light: [f32; 3],
    /// Lo sfondo dipinto.
    pub backdrop: Backdrop,
    /// I colori e il motivo del rotolo.
    pub dress: Dress,
    /// La musica e i suoni d'ambiente.
    pub sound: Sound,
}

impl SeasonSet {
    /// Il fiore che occupa il posto.
    #[must_use]
    pub const fn flower(&self, variety: Variety) -> &Flower {
        &self.flowers[variety.index() as usize]
    }
}

/// Un punto sull'atlante, in gradi: dove sta l'arena, all'incirca.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// La longitudine, da -180 a ovest a 180 a est.
    pub longitude: f32,
    /// La latitudine, da -90 al polo sud a 90 al polo nord: sotto zero è l'emisfero australe.
    pub latitude: f32,
}

/// Un luogo del mondo con le sue stagioni e i suoi fiori.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arena {
    /// Il nome con cui si salva nelle impostazioni: non cambia mai.
    pub key: &'static str,
    /// Il nome scritto nel menu, in inglese e breve.
    pub name: &'static str,
    /// Dove sta sull'atlante del menu.
    pub place: Place,
    /// Le stagioni, da 2 a 6, nell'ordine in cui si susseguono nell'anno.
    pub seasons: &'static [SeasonSet],
}

/// La prima arena: il giardino giapponese, con il clima di Kyoto e Tokyo. Le stagioni sono quelle
/// meteorologiche dell'emisfero boreale: la primavera comincia a marzo, l'inverno a dicembre.
pub const JAPANESE_GARDEN: Arena = Arena {
    key: "japanese-garden",
    name: "Japan",
    place: Place { longitude: 135.8, latitude: 35.0 },
    seasons: &[japan::SPRING, japan::SUMMER, japan::AUTUMN, japan::WINTER],
};

/// Tutte le arene del catalogo; la prima è quella predefinita.
pub const ARENAS: &[Arena] = &[JAPANESE_GARDEN];

#[cfg(test)]
mod tests;
