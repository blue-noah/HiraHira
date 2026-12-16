//! I modelli dei fiori in massima qualità, la sorgente di fiori e brina: li disegna l'esempio
//! `amiga` di `hirahira_render` in `<art>/amiga/masters`, e qui si leggono e si riducono alla cella.
//!
//! La cartella ha un'intestazione, `masters.txt` ([`Manifest`]), e una tessera quadrata per file,
//! tonda (non stretta per i pixel PAL), in PNG RGBA a 16 bit in luce lineare con l'alfa
//! premoltiplicata:
//!
//! - `<stagione>/<fotogramma>-<posto>.png`: i sei posti nei sei fotogrammi della tavola (0 aperto,
//!   1 aperto per 2/3, 2 per 1/3, 3 bocciolo, 4 girato di 30°, 5 di 60°);
//! - `frost.png`: il bocciolo con la brina, uguale in tutte le stagioni;
//! - `frost-simple.png`: la brina semplice, se la si sceglie ([`Frost::Simple`]).
//!
//! Una tessera rappresenta una cella dello schermo: la sua altezza va nelle 40 righe della cella,
//! la sua larghezza in 40 pixel larghi 16/15 ([`mapping`]). Così la riduzione stringe il fiore di
//! 15/16 in orizzontale nella stessa passata, lungo l'orizzontale dello schermo anche nei
//! fotogrammi girati.

use std::path::{Path, PathBuf};

use super::backdrop::PIXEL_ASPECT;
use super::blossoms::{FRAMES, SLOTS, Shrunk};
use super::resample::{Filter, Linear, Mapping, resample};
use super::{Error, seasons};

/// Il nome del formato, nella prima riga utile di `masters.txt`.
pub const FORMAT: &str = "hirahira-amiga-masters";
/// La versione del formato che si sa leggere.
pub const VERSION: u32 = 1;
/// La codifica dei pixel che si sa leggere.
pub const PIXELS: &str = "png rgba16 linear premultiplied";
/// Il nome dell'intestazione nella cartella dei modelli.
pub const MANIFEST: &str = "masters.txt";

/// L'intestazione dei modelli: il lato delle tessere e di quanto si sono disegnate più grandi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Manifest {
    /// Il lato di una tessera, in pixel.
    pub tile: u32,
    /// Di quanto si è disegnato più grande prima di ridurre alla tessera.
    pub supersampling: u32,
}

impl Manifest {
    /// L'intestazione dal testo di `masters.txt`: righe `<chiave> <valore>`, con `#` per i
    /// commenti. Servono `format`, `tile`, `supersampling` e `pixels`.
    ///
    /// # Errors
    ///
    /// Il formato non è [`FORMAT`] alla versione [`VERSION`], i pixel non sono [`PIXELS`], o una
    /// misura manca o non è un numero positivo.
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        let value = |key: &str| {
            text.lines()
                .map(str::trim)
                .filter(|line| !line.starts_with('#'))
                .find_map(|line| line.strip_prefix(key).and_then(|rest| rest.strip_prefix(' ')))
                .map(str::trim)
        };
        if value("format") != Some(&format!("{FORMAT} {VERSION}")) {
            return Err("non è l'intestazione dei modelli alla versione 1: rifalli con `make masters`");
        }
        if value("pixels") != Some(PIXELS) {
            return Err("i pixel non sono in PNG RGBA a 16 bit in luce lineare premoltiplicata");
        }
        let number =
            |key: &str| value(key).and_then(|text| text.parse::<u32>().ok()).filter(|&value| value > 0);
        let (Some(tile), Some(supersampling)) = (number("tile"), number("supersampling")) else {
            return Err("mancano il lato della tessera o il supercampionamento");
        };
        Ok(Self { tile, supersampling })
    }
}

/// Quale brina va nella tavola.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Frost {
    /// La brina del gioco, `Image::Frost`, ritoccata perché si legga in una cella piccola
    /// ([`retouch`](super::blossoms::retouch)).
    #[default]
    Retouched,
    /// La brina semplice, `FROST_SIMPLE` dell'esempio `amiga`: pochi toni piatti, già quelli del
    /// ghiaccio, e niente ritocco.
    Simple,
}

impl Frost {
    /// Il filtro con cui il suo modello si riduce alla cella: quello che misura meglio per lei
    /// (`amiga_choice`). La brina ritoccata perde meno con Lanczos, quella semplice, a toni piatti,
    /// con l'area esatta e poco contrasto.
    #[must_use]
    pub const fn filter(self) -> Filter {
        match self {
            Self::Retouched => Filter::Lanczos3,
            Self::Simple => Filter::Sharpened(0.25),
        }
    }

    /// La brina da un nome: `retouched` o `simple`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "retouched" => Some(Self::Retouched),
            "simple" => Some(Self::Simple),
            _ => None,
        }
    }
}

/// La cartella dei modelli, con la sua intestazione già letta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Masters {
    folder: PathBuf,
    /// L'intestazione.
    pub manifest: Manifest,
}

impl Masters {
    /// Apre la cartella dei modelli `folder` e ne legge l'intestazione.
    ///
    /// # Errors
    ///
    /// L'intestazione manca (i modelli non ci sono: si fanno con `make masters`) o non è valida.
    pub fn open(folder: &Path) -> Result<Self, Error> {
        let path = folder.join(MANIFEST);
        if !path.exists() {
            return Err(Error::Data(path, "mancano i modelli dei fiori: falli con `make masters`"));
        }
        let text = std::fs::read_to_string(&path).map_err(|source| Error::Io(path.clone(), source))?;
        let manifest = Manifest::parse(&text).map_err(|problem| Error::Data(path, problem))?;
        Ok(Self { folder: folder.to_path_buf(), manifest })
    }

    /// Il percorso della tessera del posto `slot` nel fotogramma `frame` della stagione `season`.
    #[must_use]
    pub fn blossom_path(&self, season: &str, frame: u16, slot: u16) -> PathBuf {
        self.folder.join(season).join(format!("{frame}-{slot}.png"))
    }

    /// Il percorso della tessera della brina scelta.
    #[must_use]
    pub fn frost_path(&self, frost: Frost) -> PathBuf {
        self.folder.join(match frost {
            Frost::Retouched => "frost.png",
            Frost::Simple => "frost-simple.png",
        })
    }

    /// Una tessera, in luce lineare con l'alfa premoltiplicata.
    ///
    /// # Errors
    ///
    /// La tessera manca, non si decodifica, non è a 16 bit o non è del lato dell'intestazione.
    pub fn tile(&self, path: &Path) -> Result<Vec<Linear>, Error> {
        let image = image::open(path).map_err(|source| Error::Image(path.into(), source))?;
        let image::DynamicImage::ImageRgba16(image) = image else {
            return Err(Error::Data(path.into(), "la tessera non è RGBA a 16 bit"));
        };
        if image.width() != self.manifest.tile || image.height() != self.manifest.tile {
            return Err(Error::Data(path.into(), "la tessera non è del lato scritto in masters.txt"));
        }
        Ok(image.pixels().map(|pixel| pixel.0.map(|channel| f32::from(channel) / 65535.0)).collect())
    }

    /// I modelli di ogni stagione ridotti a celle di `cell` pixel con il filtro `filter`, nella
    /// disposizione di [`Shrunk`]: una colonna per posto, una riga per fotogramma, e nell'ultima
    /// riga, nella prima colonna, la brina `frost` ridotta con il suo filtro ([`Frost::filter`]).
    ///
    /// # Errors
    ///
    /// Una tessera manca o non è come deve essere.
    pub fn shrink(&self, cell: u16, filter: Filter, frost: Frost) -> Result<Vec<(String, Shrunk)>, Error> {
        let reduced_frost =
            shrink_tile(&self.tile(&self.frost_path(frost))?, self.manifest.tile, cell, frost.filter());
        let mut all = Vec::new();
        for season in seasons() {
            let side = usize::from(cell);
            let width = side * usize::from(SLOTS);
            let mut pixels = vec![[0.0; 4]; width * side * usize::from(FRAMES)];
            let mut put = |slot: u16, frame: u16, cell_pixels: &[Linear]| {
                for (at, pixel) in cell_pixels.iter().enumerate() {
                    let (x, y) =
                        (usize::from(slot) * side + at % side, usize::from(frame) * side + at / side);
                    pixels[y * width + x] = *pixel;
                }
            };
            for frame in 0..FRAMES - 1 {
                for slot in 0..SLOTS {
                    let tile = self.tile(&self.blossom_path(&season, frame, slot))?;
                    put(slot, frame, &shrink_tile(&tile, self.manifest.tile, cell, filter));
                }
            }
            put(0, FRAMES - 1, &reduced_frost);
            all.push((season, Shrunk { cell, pixels }));
        }
        Ok(all)
    }
}

/// Come una tessera di lato `tile` va in una cella di `cell` righe: in verticale `tile / cell`
/// pixel della tessera per riga, in orizzontale 16/15 di più, perché i pixel PAL sono larghi.
#[must_use]
#[allow(clippy::cast_precision_loss, reason = "misure di immagini")]
pub fn mapping(tile: u32, cell: u16) -> Mapping {
    let step = tile as f32 / f32::from(cell);
    Mapping { step: [step * PIXEL_ASPECT, step], shift: [0.0, 0.0] }
}

/// Una tessera di lato `tile` ridotta a una cella di `cell` pixel con il filtro `filter`.
#[must_use]
pub fn shrink_tile(pixels: &[Linear], tile: u32, cell: u16, filter: Filter) -> Vec<Linear> {
    let side = usize::from(cell);
    resample(pixels, tile as usize, (side, side), mapping(tile, cell), filter)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "# commento\nformat hirahira-amiga-masters 1\ntile 80\nsupersampling 2\n\
                        pixels png rgba16 linear premultiplied\n";

    #[test]
    fn the_manifest_reads_and_refuses_what_it_does_not_know() {
        assert_eq!(Manifest::parse(GOOD), Ok(Manifest { tile: 80, supersampling: 2 }));
        assert!(Manifest::parse(&GOOD.replace("masters 1", "masters 2")).unwrap_err().contains("versione"));
        assert!(Manifest::parse(&GOOD.replace("rgba16", "rgba8")).unwrap_err().contains("16 bit"));
        assert!(Manifest::parse(&GOOD.replace("tile 80", "tile 0")).unwrap_err().contains("lato"));
        assert!(Manifest::parse(&GOOD.replace("supersampling 2", "")).unwrap_err().contains("lato"));
        assert!(Manifest::parse("# format hirahira-amiga-masters 1\n").is_err(), "un commento non conta");
    }

    #[test]
    fn frost_names() {
        assert_eq!(Frost::named("simple"), Some(Frost::Simple));
        assert_eq!(Frost::named("retouched"), Some(Frost::Retouched));
        assert_eq!(Frost::named("altro"), None);
        assert_eq!(Frost::default(), Frost::Retouched);
    }

    #[test]
    #[allow(clippy::cast_precision_loss, reason = "pixel di una tessera piccola")]
    fn a_round_disc_becomes_fifteen_sixteenths_as_wide_as_it_is_tall() {
        // Un disco pieno di raggio 32 in una tessera di 80, ridotto a una cella di 20.
        let tile = 80_u32;
        let pixels: Vec<Linear> = (0..tile * tile)
            .map(|at| {
                let (x, y) = ((at % tile) as f32 + 0.5 - 40.0, (at / tile) as f32 + 0.5 - 40.0);
                if x.hypot(y) < 32.0 { [1.0; 4] } else { [0.0; 4] }
            })
            .collect();
        let cell = shrink_tile(&pixels, tile, 20, Filter::Area);
        let row: f32 = (0..20).map(|x| cell[10 * 20 + x][3]).sum();
        let column: f32 = (0..20).map(|y| cell[y * 20 + 10][3]).sum();
        assert!((row / column - 15.0 / 16.0).abs() < 0.02, "{row} {column}");
        assert_eq!(mapping(1280, 40), Mapping { step: [32.0 * 16.0 / 15.0, 32.0], shift: [0.0, 0.0] });
    }
}
