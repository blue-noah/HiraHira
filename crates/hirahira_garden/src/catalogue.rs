//! Il catalogo: arene, stagioni e fiori, con le regole di leggibilità del piano
//! `fiori-di-stagione.md` verificate nei test (ADR 0012).

use hirahira_core::{Season, Variety};

use crate::japan;
use crate::rig::Rig;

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

/// Una stagione di un'arena: i sei fiori nell'ordine dei posti e la luce.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeasonSet {
    /// La stagione.
    pub season: Season,
    /// I fiori, uno per posto, nell'ordine di [`Variety::ALL`].
    pub flowers: [Flower; 6],
    /// La luce della stagione, per cui moltiplicare il colore di fiori, petali e anteprime.
    pub light: [f32; 3],
}

impl SeasonSet {
    /// Il fiore che occupa il posto.
    #[must_use]
    pub const fn flower(&self, variety: Variety) -> &Flower {
        &self.flowers[variety.index() as usize]
    }
}

/// Un luogo del mondo con le sue stagioni e i suoi fiori.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arena {
    /// Il nome.
    pub name: &'static str,
    /// Le stagioni, nell'ordine in cui si susseguono a partire dalla primavera.
    pub seasons: [SeasonSet; 4],
}

impl Arena {
    /// Le stagioni dell'arena.
    #[must_use]
    pub const fn season(&self, season: Season) -> &SeasonSet {
        &self.seasons[match season {
            Season::Spring => 0,
            Season::Summer => 1,
            Season::Autumn => 2,
            Season::Winter => 3,
        }]
    }
}

/// La prima arena: il giardino giapponese, con il clima di Kyoto e Tokyo.
pub const JAPANESE_GARDEN: Arena = Arena {
    name: "giardino giapponese",
    seasons: [japan::SPRING, japan::SUMMER, japan::AUTUMN, japan::WINTER],
};

/// Un fiore del catalogo, per nome: il posto che occupa in una stagione. È quello che la scena
/// chiede di disegnare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Blossom {
    /// La stagione mostrata.
    pub season: Season,
    /// Il posto.
    pub variety: Variety,
}

impl Blossom {
    /// Quanti fiori ha il catalogo.
    pub const COUNT: usize = 4 * Variety::ALL.len();

    /// Il fiore del posto nella stagione.
    #[must_use]
    pub const fn new(season: Season, variety: Variety) -> Self {
        Self { season, variety }
    }

    /// Tutti i fiori del catalogo, stagione per stagione, nell'ordine dei posti.
    pub fn all() -> impl Iterator<Item = Self> {
        [Season::Spring, Season::Summer, Season::Autumn, Season::Winter]
            .into_iter()
            .flat_map(|season| Variety::ALL.into_iter().map(move |variety| Self { season, variety }))
    }

    /// La posizione del fiore in [`Blossom::all`].
    #[must_use]
    pub const fn index(self) -> usize {
        let season = match self.season {
            Season::Spring => 0,
            Season::Summer => 1,
            Season::Autumn => 2,
            Season::Winter => 3,
        };
        season * Variety::ALL.len() + self.variety.index() as usize
    }

    /// I dati del fiore.
    #[must_use]
    pub const fn flower(self) -> &'static Flower {
        JAPANESE_GARDEN.season(self.season).flower(self.variety)
    }
}

#[cfg(test)]
mod tests;
