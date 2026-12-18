//! IFF ILBM, il formato delle immagini dell'Amiga, che `datatypes.library` sa leggere.
//!
//! Si scrivono i chunk `BMHD`, `CMAP`, `CAMG` e `BODY`, con il `BODY` compresso in `ByteRun1` riga
//! per riga e piano per piano. La lettura serve ai test e alle anteprime: capisce quello che si
//! scrive, e `ByteRun1` o niente compressione.

use std::fmt;

use super::colour::Rgb;
use super::planar::{row_bytes, to_chunky, to_planes};

/// Il modo video dell'Amiga: `PAL_MONITOR_ID | LORES_KEY`. Lo schermo a 256 colori in lowres è
/// AGA per via degli 8 piani, senza bit in più.
pub const PAL_LORES: u32 = 0x0002_1000;
/// Il rapporto tra larghezza e altezza di un pixel PAL lowres su uno schermo 4:3: 16/15.
pub const PIXEL_ASPECT: (u8, u8) = (16, 15);

/// Un'immagine a colori indicizzati.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// La larghezza in pixel.
    pub width: u16,
    /// L'altezza in pixel.
    pub height: u16,
    /// I piani: da 1 a 8.
    pub depth: u8,
    /// La tavolozza.
    pub colours: Vec<Rgb>,
    /// Gli indici dei pixel, riga per riga dall'alto.
    pub pixels: Vec<u8>,
    /// L'indice trasparente, se c'è.
    pub transparent: Option<u8>,
    /// Il modo video.
    pub mode: u32,
}

/// Un ILBM che non si legge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Malformed(pub &'static str);

impl fmt::Display for Malformed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ILBM non valido: {}", self.0)
    }
}

impl std::error::Error for Malformed {}

/// Il file ILBM dell'immagine.
///
/// # Panics
///
/// Se i pixel non sono `width × height`.
#[must_use]
pub fn encode(picture: &Picture) -> Vec<u8> {
    let (width, height) = (usize::from(picture.width), usize::from(picture.height));
    assert_eq!(picture.pixels.len(), width * height, "i pixel sono larghezza × altezza");
    let mut header = Vec::with_capacity(20);
    header.extend_from_slice(&picture.width.to_be_bytes());
    header.extend_from_slice(&picture.height.to_be_bytes());
    header.extend_from_slice(&[0; 4]);
    header.push(picture.depth);
    header.push(if picture.transparent.is_some() { 2 } else { 0 });
    // `ByteRun1`, e il byte di riempimento.
    header.extend_from_slice(&[1, 0]);
    header.extend_from_slice(&u16::from(picture.transparent.unwrap_or(0)).to_be_bytes());
    header.extend_from_slice(&[PIXEL_ASPECT.0, PIXEL_ASPECT.1]);
    header.extend_from_slice(&picture.width.to_be_bytes());
    header.extend_from_slice(&picture.height.to_be_bytes());

    let palette: Vec<u8> = picture.colours.iter().flatten().copied().collect();
    let planes = to_planes(&picture.pixels, width, height, picture.depth);
    let stride = row_bytes(width);
    let plane_size = stride * height;
    let mut body = Vec::new();
    for row in 0..height {
        for plane in 0..usize::from(picture.depth) {
            let start = plane * plane_size + row * stride;
            pack(&planes[start..start + stride], &mut body);
        }
    }

    let mut form = b"ILBM".to_vec();
    chunk(&mut form, *b"BMHD", &header);
    chunk(&mut form, *b"CMAP", &palette);
    chunk(&mut form, *b"CAMG", &picture.mode.to_be_bytes());
    chunk(&mut form, *b"BODY", &body);
    let mut file = b"FORM".to_vec();
    file.extend_from_slice(&length(form.len()).to_be_bytes());
    file.extend_from_slice(&form);
    file
}

fn length(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// Aggiunge un chunk, con il byte di riempimento se è dispari.
fn chunk(out: &mut Vec<u8>, id: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&id);
    out.extend_from_slice(&length(data.len()).to_be_bytes());
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
}

/// Comprime una riga in `ByteRun1`: tre o più byte uguali diventano una ripetizione, il resto si
/// copia così com'è, al più 128 byte per volta.
pub fn pack(row: &[u8], out: &mut Vec<u8>) {
    let mut at = 0;
    while at < row.len() {
        let run = repeats(row, at);
        if run >= 3 {
            out.extend_from_slice(&[u8::try_from(257 - run).unwrap_or(129), row[at]]);
            at += run;
            continue;
        }
        let start = at;
        while at < row.len() && at - start < 128 && repeats(row, at) < 3 {
            at += 1;
        }
        out.push(u8::try_from(at - start - 1).unwrap_or(127));
        out.extend_from_slice(&row[start..at]);
    }
}

/// Quante volte si ripete il byte in `at`, al più 128.
fn repeats(row: &[u8], at: usize) -> usize {
    row[at..].iter().take(128).take_while(|&&byte| byte == row[at]).count()
}

/// Decomprime `ByteRun1` finché la riga è piena.
///
/// # Errors
///
/// I dati finiscono prima.
pub fn unpack(data: &[u8], at: &mut usize, row: &mut [u8]) -> Result<(), Malformed> {
    let short = Malformed("BODY troncato");
    let mut filled = 0;
    while filled < row.len() {
        let code = *data.get(*at).ok_or(short.clone())?;
        *at += 1;
        match code {
            0..=127 => {
                let count = usize::from(code) + 1;
                let bytes = data.get(*at..*at + count).ok_or(short.clone())?;
                row.get_mut(filled..filled + count).ok_or(short.clone())?.copy_from_slice(bytes);
                *at += count;
                filled += count;
            }
            128 => {}
            _ => {
                let count = 257 - usize::from(code);
                let byte = *data.get(*at).ok_or(short.clone())?;
                row.get_mut(filled..filled + count).ok_or(short.clone())?.fill(byte);
                *at += 1;
                filled += count;
            }
        }
    }
    Ok(())
}

/// Legge un ILBM.
///
/// # Errors
///
/// Il file non è un ILBM, manca un chunk che serve, o i dati finiscono prima.
pub fn decode(file: &[u8]) -> Result<Picture, Malformed> {
    if file.get(0..4) != Some(b"FORM") || file.get(8..12) != Some(b"ILBM") {
        return Err(Malformed("non è un FORM ILBM"));
    }
    let mut header = None;
    let mut colours = Vec::new();
    let mut mode = 0;
    let mut body = None;
    let mut at = 12;
    while at + 8 <= file.len() {
        let id = &file[at..at + 4];
        let size = u32::from_be_bytes([file[at + 4], file[at + 5], file[at + 6], file[at + 7]]) as usize;
        let data = file.get(at + 8..at + 8 + size).ok_or(Malformed("chunk troncato"))?;
        match id {
            b"BMHD" => header = Some(data),
            b"CMAP" => colours = data.chunks_exact(3).map(|rgb| [rgb[0], rgb[1], rgb[2]]).collect(),
            b"CAMG" => mode = u32::from_be_bytes(data.try_into().map_err(|_| Malformed("CAMG corto"))?),
            b"BODY" => body = Some(data),
            _ => {}
        }
        at += 8 + size + size % 2;
    }
    let header = header.filter(|header| header.len() >= 20).ok_or(Malformed("manca BMHD"))?;
    let body = body.ok_or(Malformed("manca BODY"))?;
    let width = u16::from_be_bytes([header[0], header[1]]);
    let height = u16::from_be_bytes([header[2], header[3]]);
    let depth = header[8];
    let transparent = (header[9] == 2).then_some(header[13]);
    let (columns, rows) = (usize::from(width), usize::from(height));
    let stride = row_bytes(columns);
    let mut planes = vec![0_u8; stride * rows * usize::from(depth)];
    let mut cursor = 0;
    for row in 0..rows {
        for plane in 0..usize::from(depth) {
            let start = (plane * rows + row) * stride;
            let line = &mut planes[start..start + stride];
            match header[10] {
                0 => {
                    line.copy_from_slice(
                        body.get(cursor..cursor + stride).ok_or(Malformed("BODY troncato"))?,
                    );
                    cursor += stride;
                }
                1 => unpack(body, &mut cursor, line)?,
                _ => return Err(Malformed("compressione sconosciuta")),
            }
        }
    }
    let pixels = to_chunky(&planes, columns, rows, depth);
    Ok(Picture { width, height, depth, colours, pixels, transparent, mode })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture() -> Picture {
        let pixels = (0..21 * 3).map(|index: u16| u8::try_from(index % 5).unwrap()).collect();
        Picture {
            width: 21,
            height: 3,
            depth: 3,
            colours: vec![[0, 0, 0], [255, 0, 0], [0, 255, 0], [0, 0, 255], [9, 9, 9]],
            pixels,
            transparent: Some(0),
            mode: PAL_LORES,
        }
    }

    #[test]
    fn an_encoded_picture_reads_back_the_same() {
        let picture = picture();
        assert_eq!(decode(&encode(&picture)), Ok(picture));
        let opaque = Picture { transparent: None, ..self::picture() };
        assert_eq!(decode(&encode(&opaque)), Ok(opaque));
    }

    #[test]
    fn the_header_says_size_depth_compression_and_pixel_aspect() {
        let file = encode(&picture());
        assert_eq!(&file[0..4], b"FORM");
        assert_eq!(u32::from_be_bytes(file[4..8].try_into().unwrap()) as usize, file.len() - 8);
        assert_eq!(&file[8..16], b"ILBMBMHD");
        let header = &file[20..40];
        assert_eq!(header[0..4], [0, 21, 0, 3]);
        assert_eq!(header[8..11], [3, 2, 1], "3 piani, colore trasparente, `ByteRun1`");
        assert_eq!(header[14..16], [16, 15]);
    }

    #[test]
    fn an_odd_chunk_is_padded_to_an_even_length() {
        let mut out = Vec::new();
        chunk(&mut out, *b"TEST", &[1, 2, 3]);
        assert_eq!(out, [b'T', b'E', b'S', b'T', 0, 0, 0, 3, 1, 2, 3, 0]);
    }

    #[test]
    fn byte_run_packs_runs_and_copies_the_rest() {
        let mut out = Vec::new();
        pack(&[7, 7, 7, 7, 1, 2, 2, 3], &mut out);
        assert_eq!(out, [253, 7, 3, 1, 2, 2, 3]);
        let mut row = [0; 8];
        unpack(&out, &mut 0, &mut row).unwrap();
        assert_eq!(row, [7, 7, 7, 7, 1, 2, 2, 3]);
    }

    #[test]
    fn byte_run_splits_long_rows_in_pieces_of_128() {
        let same = [5_u8; 300];
        let varied: Vec<u8> = (0..300_u16).map(|value| u8::try_from(value % 2).unwrap()).collect();
        for row in [same.to_vec(), varied] {
            let mut out = Vec::new();
            pack(&row, &mut out);
            let mut back = vec![0; row.len()];
            unpack(&out, &mut 0, &mut back).unwrap();
            assert_eq!(back, row);
        }
    }

    #[test]
    fn byte_run_skips_the_no_op_code() {
        let mut row = [0; 2];
        unpack(&[128, 1, 4, 5], &mut 0, &mut row).unwrap();
        assert_eq!(row, [4, 5]);
    }

    #[test]
    fn byte_run_reports_data_that_ends_early_or_overflows_the_row() {
        let short = Err(Malformed("BODY troncato"));
        for data in [&[][..], &[3, 1], &[254], &[5, 1, 1, 1, 1, 1, 1], &[250, 1]] {
            let mut row = [0; 2];
            assert_eq!(unpack(data, &mut 0, &mut row), short, "{data:?}");
        }
    }

    #[test]
    fn a_file_that_is_not_an_ilbm_is_refused() {
        assert_eq!(decode(b"FORM\0\0\0\x04ACBM"), Err(Malformed("non è un FORM ILBM")));
        assert_eq!(decode(b"LIST"), Err(Malformed("non è un FORM ILBM")));
    }

    fn with_chunks(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut form = b"ILBM".to_vec();
        for (id, data) in chunks {
            chunk(&mut form, **id, data);
        }
        let mut file = b"FORM".to_vec();
        file.extend_from_slice(&length(form.len()).to_be_bytes());
        file.extend_from_slice(&form);
        file
    }

    /// Un'immagine 16 × 1 a un piano, con la compressione data.
    fn header(compression: u8) -> [u8; 20] {
        let mut header = [0; 20];
        header[1] = 16;
        header[3] = 1;
        header[8] = 1;
        header[10] = compression;
        header
    }

    #[test]
    fn a_missing_or_broken_chunk_is_reported() {
        let header = header(0);
        assert_eq!(decode(&with_chunks(&[(b"BODY", &[0, 0])])), Err(Malformed("manca BMHD")));
        assert_eq!(decode(&with_chunks(&[(b"BMHD", &header)])), Err(Malformed("manca BODY")));
        assert_eq!(
            decode(&with_chunks(&[(b"BMHD", &header), (b"CAMG", &[1])])),
            Err(Malformed("CAMG corto"))
        );
        let mut truncated = with_chunks(&[(b"BMHD", &header)]);
        truncated.truncate(truncated.len() - 1);
        assert_eq!(decode(&truncated), Err(Malformed("chunk troncato")));
    }

    #[test]
    fn an_uncompressed_body_is_read_and_unknown_chunks_are_skipped() {
        let file = with_chunks(&[(b"BMHD", &header(0)), (b"ANNO", b"hi!"), (b"BODY", &[0b1000_0000, 1])]);
        let picture = decode(&file).unwrap();
        assert_eq!(picture.pixels[0], 1);
        assert_eq!(picture.pixels[15], 1);
        assert_eq!(picture.pixels.iter().map(|&pixel| usize::from(pixel)).sum::<usize>(), 2);
        assert_eq!(picture.mode, 0);
        assert!(picture.colours.is_empty());
    }

    #[test]
    fn a_short_body_or_an_unknown_compression_is_reported() {
        let short = with_chunks(&[(b"BMHD", &header(0)), (b"BODY", &[0])]);
        assert_eq!(decode(&short), Err(Malformed("BODY troncato")));
        let packed = with_chunks(&[(b"BMHD", &header(1)), (b"BODY", &[3, 1])]);
        assert_eq!(decode(&packed), Err(Malformed("BODY troncato")));
        let unknown = with_chunks(&[(b"BMHD", &header(2)), (b"BODY", &[0, 0])]);
        assert_eq!(decode(&unknown), Err(Malformed("compressione sconosciuta")));
        assert_eq!(Malformed("x").to_string(), "ILBM non valido: x");
    }

    #[test]
    #[should_panic(expected = "i pixel sono larghezza × altezza")]
    fn pixels_that_do_not_fill_the_picture_are_refused() {
        let _ = encode(&Picture { pixels: vec![0], ..picture() });
    }
}
