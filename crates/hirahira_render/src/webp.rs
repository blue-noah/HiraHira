//! The WebP files of the backgrounds included in the program (ADR 0050), decoded with `image-webp`: the
//! browser decodes its own.

use std::io::Cursor;

pub use image_webp::DecodingError as Error;
use image_webp::WebPDecoder;

use crate::painting::Image;

/// Decodes a WebP file.
///
/// # Errors
///
/// The file is not WebP, is damaged or ends too early.
pub fn decode(data: &[u8]) -> Result<Image, Error> {
    let mut decoder = WebPDecoder::new(Cursor::new(data))?;
    let (width, height) = decoder.dimensions();
    // Too large a picture has no size, and the decoder refuses an empty buffer.
    let mut colours = vec![0; decoder.output_buffer_size().unwrap_or(0)];
    decoder.read_image(&mut colours)?;
    let pixels = if decoder.has_alpha() {
        colours
    } else {
        colours.as_chunks::<3>().0.iter().flat_map(|colour| [colour[0], colour[1], colour[2], 255]).collect()
    };
    Ok(Image { width, height, pixels })
}

#[cfg(test)]
mod tests {
    use image_webp::{ColorType, WebPEncoder};

    use super::*;

    /// Encodes without loss.
    fn encode(pixels: &[u8], width: u32, height: u32, colour: ColorType) -> Vec<u8> {
        let mut out = Vec::new();
        WebPEncoder::new(&mut out).encode(pixels, width, height, colour).unwrap();
        out
    }

    #[test]
    fn an_opaque_picture_gets_its_fourth_channel() {
        let image = decode(&encode(&[1, 2, 3, 40, 50, 60], 2, 1, ColorType::Rgb8)).unwrap();
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.pixels, [1, 2, 3, 255, 40, 50, 60, 255]);
    }

    #[test]
    fn transparency_is_kept() {
        let pixels = [1, 2, 3, 4, 40, 50, 60, 70];
        assert_eq!(decode(&encode(&pixels, 1, 2, ColorType::Rgba8)).unwrap().pixels, pixels);
    }

    #[test]
    fn broken_files_are_refused() {
        assert!(decode(b"qoif").is_err());
        let whole = encode(&[7; 3 * 64], 8, 8, ColorType::Rgb8);
        assert!(decode(&whole[..whole.len() - 6]).is_err());
    }
}
