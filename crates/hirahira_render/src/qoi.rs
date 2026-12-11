//! Decodifica del formato QOI (<https://qoiformat.org>), in cui sono salvati atlante e sfondi.

use core::fmt;

/// Un'immagine RGBA a 8 bit per canale, riga per riga dall'alto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// Larghezza in pixel.
    pub width: u32,
    /// Altezza in pixel.
    pub height: u32,
    /// I pixel, quattro byte ciascuno.
    pub pixels: Vec<u8>,
}

/// Il file non è un QOI valido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// L'intestazione manca o non è QOI.
    Header,
    /// I dati finiscono prima dei pixel.
    Truncated,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Header => "intestazione QOI non valida",
            Self::Truncated => "dati QOI troncati",
        })
    }
}

impl std::error::Error for Error {}

const MAGIC: &[u8; 4] = b"qoif";
const HEADER: usize = 14;
const MAX_RESERVED: u64 = 4096 * 4096;
const RGB: u8 = 0xFE;
const RGBA: u8 = 0xFF;
const TAG: u8 = 0b1100_0000;
const INDEX: u8 = 0b0000_0000;
const DIFF: u8 = 0b0100_0000;
const LUMA: u8 = 0b1000_0000;

/// Decodifica un file QOI.
///
/// # Errors
///
/// [`Error::Header`] se il file non è QOI, [`Error::Truncated`] se finisce troppo presto.
pub fn decode(data: &[u8]) -> Result<Image, Error> {
    let header = data.get(..HEADER).ok_or(Error::Header)?;
    if &header[..4] != MAGIC {
        return Err(Error::Header);
    }
    let width = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
    let height = u32::from_be_bytes([header[8], header[9], header[10], header[11]]);
    let count = u64::from(width) * u64::from(height);
    // Un'intestazione falsa non fa riservare più memoria di quanta ne servirebbe all'atlante.
    let mut pixels = Vec::with_capacity(usize::try_from(count.min(MAX_RESERVED)).unwrap_or(0) * 4);
    let mut bytes = data[HEADER..].iter().copied();
    let mut next = || bytes.next().ok_or(Error::Truncated);
    let mut seen = [[0_u8; 4]; 64];
    let mut pixel = [0, 0, 0, 255];
    let mut run = 0_u8;
    for _ in 0..count {
        if run > 0 {
            run -= 1;
        } else {
            let byte = next()?;
            match byte {
                RGB => pixel = [next()?, next()?, next()?, pixel[3]],
                RGBA => pixel = [next()?, next()?, next()?, next()?],
                _ => match byte & TAG {
                    INDEX => pixel = seen[usize::from(byte)],
                    DIFF => {
                        pixel[0] = pixel[0].wrapping_add((byte >> 4) & 3).wrapping_sub(2);
                        pixel[1] = pixel[1].wrapping_add((byte >> 2) & 3).wrapping_sub(2);
                        pixel[2] = pixel[2].wrapping_add(byte & 3).wrapping_sub(2);
                    }
                    LUMA => {
                        let green = (byte & 0x3F).wrapping_sub(32);
                        let other = next()?;
                        pixel[0] = pixel[0].wrapping_add(green.wrapping_sub(8).wrapping_add(other >> 4));
                        pixel[1] = pixel[1].wrapping_add(green);
                        pixel[2] = pixel[2].wrapping_add(green.wrapping_sub(8).wrapping_add(other & 0x0F));
                    }
                    _ => run = byte & 0x3F, // blocco RUN
                },
            }
            seen[hash(pixel)] = pixel;
        }
        pixels.extend_from_slice(&pixel);
    }
    Ok(Image { width, height, pixels })
}

fn hash([red, green, blue, alpha]: [u8; 4]) -> usize {
    let sum = u32::from(red) * 3 + u32::from(green) * 5 + u32::from(blue) * 7 + u32::from(alpha) * 11;
    usize::try_from(sum % 64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Codifica con la libreria di riferimento, solo nei test.
    fn encode(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        image::ImageEncoder::write_image(
            image::codecs::qoi::QoiEncoder::new(&mut out),
            pixels,
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
        out
    }

    /// Pixel che usano ogni tipo di blocco: ripetizioni, piccole differenze, luma, indice, RGB, RGBA.
    fn varied(width: u32, height: u32) -> Vec<u8> {
        let mut state = 0x1234_5678_u32;
        let mut pixels = Vec::new();
        for index in 0..width * height {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let [a, b, c, d] = state.to_le_bytes();
            let pixel = match index % 7 {
                0 | 1 | 6 => [10, 20, 30, 255],
                2 => [11, 19, 31, 255],
                3 => [11 + (a & 15), 30, 41 + (b & 7), 255],
                4 => [a, b, c, 255],
                _ => [a, b, c, d],
            };
            pixels.extend_from_slice(&pixel);
        }
        pixels
    }

    #[test]
    fn it_decodes_what_the_reference_encoder_wrote() {
        let pixels = varied(37, 23);
        let image = decode(&encode(37, 23, &pixels)).unwrap();
        assert_eq!((image.width, image.height), (37, 23));
        assert_eq!(image.pixels, pixels);
    }

    #[test]
    fn long_runs_and_a_transparent_start_round_trip() {
        let mut pixels = vec![0; 4 * 200];
        pixels.extend_from_slice(&[0, 0, 0, 255].repeat(100));
        let image = decode(&encode(30, 10, &pixels)).unwrap();
        assert_eq!(image.pixels, pixels);
    }

    #[test]
    fn the_backgrounds_of_the_game_decode() {
        let image = decode(include_bytes!("../../../assets/build/garden-winter.qoi")).unwrap();
        assert_eq!((image.width, image.height), (1280, 720));
        assert_eq!(image.pixels.len(), 4 * 1280 * 720);
        assert!(image.pixels.chunks(4).all(|pixel| pixel[3] == 255), "uno sfondo è tutto opaco");
    }

    #[test]
    fn broken_files_are_refused() {
        assert_eq!(decode(b"qoif"), Err(Error::Header));
        assert_eq!(decode(b"png!0000000000"), Err(Error::Header));
        let mut file = encode(4, 4, &varied(4, 4));
        file.truncate(file.len() - 12);
        assert_eq!(decode(&file), Err(Error::Truncated));
        let whole = encode(37, 23, &varied(37, 23));
        for end in HEADER..whole.len() - 8 {
            assert_eq!(decode(&whole[..end]), Err(Error::Truncated), "tagliato a {end}");
        }
        assert_eq!(Error::Header.to_string(), "intestazione QOI non valida");
        assert_eq!(Error::Truncated.to_string(), "dati QOI troncati");
    }
}
