//! Il font del menu dell'Amiga: EB Garamond, solo l'ASCII stampabile, sui colori fissi 0–2.
//!
//! Il modello lo scrive l'esempio `amiga` di `hirahira_render`: una griglia di 16 × 6 celle, dallo
//! spazio alla tilde, con la copertura di ogni pixel da 0 a 255, e un testo con l'origine della
//! penna nella cella e l'avanzamento di ogni lettera. Qui la copertura diventa tre toni di
//! inchiostro, pensati per la carta washi, ognuno sul colore più vicino tra i tre fissi dello
//! schermo ([`TEXT_INKS`]: il tono a 1/3 cade sulla carta), e la maschera.
//!
//! Il file `.metrics`, tutti i numeri a 16 bit big-endian:
//!
//! | byte | contenuto |
//! |------|-----------|
//! | 0    | `HHFM` |
//! | 4    | versione, 1 |
//! | 6    | il primo carattere, 32, e quanti sono, 95 |
//! | 10   | larghezza e altezza di una cella, colonne della griglia, 16 |
//! | 16   | la x della penna nella cella e la riga della linea di base |
//! | 20   | per ogni carattere: l'avanzamento in sedicesimi di pixel e la larghezza dell'inchiostro dal bordo sinistro della cella |
//!
//! La lettera del carattere `c` sta nella cella `c − 32`, colonna `(c − 32) % 16`, riga
//! `(c − 32) / 16`; si disegna con l'angolo della cella a `penna − origine`.

use image::GrayImage;

use super::palette::TEXT_INKS;
use super::planar::Sheet;

/// Il primo carattere: lo spazio.
pub const FIRST: u8 = 0x20;
/// I caratteri: fino alla tilde.
pub const COUNT: u8 = 95;
/// Le colonne della griglia.
pub const COLUMNS: u16 = 16;
/// Le righe della griglia.
pub const ROWS: u16 = 6;
/// Le coperture da cui un pixel prende l'inchiostro pieno, a 2/3 e a 1/3; sotto l'ultima resta
/// trasparente.
pub const LEVELS: [u8; 3] = [191, 115, 51];

/// L'origine della penna nella cella e l'avanzamento di ogni carattere, in pixel.
#[derive(Clone, Debug, PartialEq)]
pub struct Metrics {
    /// La x della penna nella cella.
    pub origin: u16,
    /// La riga della linea di base nella cella.
    pub baseline: u16,
    /// L'avanzamento di ogni carattere dallo spazio alla tilde.
    pub advances: Vec<f32>,
}

/// Legge il testo del modello: una riga `origin <x> <linea di base>`, poi una riga
/// `<codice> <avanzamento>` per carattere, in ordine.
///
/// # Errors
///
/// Una riga non si legge, o mancano dei caratteri.
pub fn metrics(text: &str) -> Result<Metrics, &'static str> {
    let mut lines = text.lines();
    let origin: Vec<&str> = lines.next().unwrap_or_default().split_whitespace().collect();
    let [_, x, baseline] = origin.as_slice() else { return Err("manca la riga origin") };
    let origin = x.parse().map_err(|_| "origine non valida")?;
    let baseline = baseline.parse().map_err(|_| "linea di base non valida")?;
    let mut advances = Vec::new();
    for (line, code) in lines.zip(FIRST..FIRST + COUNT) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [number, advance] = fields.as_slice() else { return Err("riga di un carattere non valida") };
        if number.parse::<u8>() != Ok(code) {
            return Err("caratteri fuori ordine");
        }
        advances.push(advance.parse().map_err(|_| "avanzamento non valido")?);
    }
    if advances.len() != usize::from(COUNT) {
        return Err("mancano dei caratteri");
    }
    Ok(Metrics { origin, baseline, advances })
}

/// La tavola delle lettere: inchiostro in tre toni dove la copertura arriva a [`LEVELS`].
///
/// # Errors
///
/// Il modello non è una griglia di 16 × 6 celle.
pub fn sheet(master: &GrayImage) -> Result<Sheet, &'static str> {
    let (width, height) = (master.width(), master.height());
    if width == 0 || height == 0 || width % u32::from(COLUMNS) != 0 || height % u32::from(ROWS) != 0 {
        return Err("il modello non è una griglia di 16 × 6 celle");
    }
    let cell = (
        u16::try_from(width / u32::from(COLUMNS)).map_err(|_| "celle troppo grandi")?,
        u16::try_from(height / u32::from(ROWS)).map_err(|_| "celle troppo grandi")?,
    );
    let mut sheet = Sheet::new(cell, (COLUMNS, ROWS));
    for (at, pixel) in master.pixels().enumerate() {
        if let Some(level) = LEVELS.iter().position(|&level| pixel.0[0] >= level) {
            sheet.pixels[at] = TEXT_INKS[level + 1];
            sheet.mask[at] = true;
        }
    }
    Ok(sheet)
}

/// Il file `.metrics` del font.
#[must_use]
pub fn encode(metrics: &Metrics, sheet: &Sheet) -> Vec<u8> {
    let mut file = b"HHFM".to_vec();
    let header = [
        1,
        u16::from(FIRST),
        u16::from(COUNT),
        sheet.cell.0,
        sheet.cell.1,
        COLUMNS,
        metrics.origin,
        metrics.baseline,
    ];
    for value in header {
        file.extend_from_slice(&value.to_be_bytes());
    }
    let width = usize::from(sheet.width());
    let (cell_width, cell_height) = (usize::from(sheet.cell.0), usize::from(sheet.cell.1));
    for (index, advance) in metrics.advances.iter().enumerate() {
        let (left, top) = ((index % 16) * cell_width, (index / 16) * cell_height);
        let ink = (0..cell_width)
            .filter(|x| (0..cell_height).any(|y| sheet.mask[(top + y) * width + left + x]))
            .max()
            .map_or(0, |x| x + 1);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "avanzamenti piccoli")]
        let sixteenths = (advance * 16.0).round().clamp(0.0, f32::from(u16::MAX)) as u16;
        file.extend_from_slice(&sixteenths.to_be_bytes());
        file.extend_from_slice(&u16::try_from(ink).unwrap_or(u16::MAX).to_be_bytes());
    }
    file
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    fn text() -> String {
        let mut text = String::from("origin 2 17\n");
        for code in FIRST..FIRST + COUNT {
            writeln!(text, "{code} {}.5", code % 7).unwrap();
        }
        text
    }

    #[test]
    fn the_metrics_text_gives_origin_baseline_and_advances() {
        let metrics = metrics(&text()).unwrap();
        assert_eq!((metrics.origin, metrics.baseline), (2, 17));
        assert_eq!(metrics.advances.len(), 95);
        assert!((metrics.advances[0] - 4.5).abs() < f32::EPSILON, "32 % 7 = 4");
    }

    #[test]
    fn a_broken_metrics_text_is_reported() {
        let cases = [
            ("", "manca la riga origin"),
            ("origin x 1", "origine non valida"),
            ("origin 1 y", "linea di base non valida"),
            ("origin 1 1\n32", "riga di un carattere non valida"),
            ("origin 1 1\n33 1", "caratteri fuori ordine"),
            ("origin 1 1\n32 z", "avanzamento non valido"),
            ("origin 1 1\n32 1", "mancano dei caratteri"),
        ];
        for (text, error) in cases {
            assert_eq!(metrics(text), Err(error), "{text:?}");
        }
    }

    #[test]
    fn coverage_becomes_three_inks_and_the_mask() {
        let master = GrayImage::from_fn(32, 12, |x, _| image::Luma([[255, 150, 80, 20][(x % 4) as usize]]));
        let sheet = sheet(&master).unwrap();
        assert_eq!((sheet.cell, sheet.grid), ((2, 2), (16, 6)));
        assert_eq!(&sheet.pixels[0..4], &[0, 1, 2, 0], "il tono a 1/3 cade sulla carta");
        assert_eq!(&sheet.mask[0..4], &[true, true, true, false]);
    }

    #[test]
    fn a_master_that_is_not_a_grid_is_refused() {
        let error = Err("il modello non è una griglia di 16 × 6 celle");
        assert_eq!(sheet(&GrayImage::new(30, 12)), error);
        assert_eq!(sheet(&GrayImage::new(32, 13)), error);
        assert_eq!(sheet(&GrayImage::new(0, 0)), error);
        assert_eq!(sheet(&GrayImage::new(16 * 70_000, 6)), Err("celle troppo grandi"));
        assert_eq!(sheet(&GrayImage::new(16, 6 * 70_000)), Err("celle troppo grandi"));
    }

    #[test]
    fn the_metrics_file_has_the_header_and_advance_and_ink_width_of_each_letter() {
        let master = GrayImage::from_fn(64, 24, |x, y| image::Luma([if x == 1 && y < 4 { 255 } else { 0 }]));
        let sheet = sheet(&master).unwrap();
        let metrics = metrics(&text()).unwrap();
        let file = encode(&metrics, &sheet);
        let words: Vec<u16> =
            file[4..].chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
        assert_eq!(&file[0..4], b"HHFM");
        assert_eq!(&words[0..8], &[1, 32, 95, 4, 4, 16, 2, 17]);
        assert_eq!(words.len(), 8 + 2 * 95);
        assert_eq!(&words[8..10], &[72, 2], "lo spazio avanza 4,5 pixel; l'inchiostro arriva alla colonna 1");
        assert_eq!(words[11], 0, "la seconda cella è vuota");
    }
}
