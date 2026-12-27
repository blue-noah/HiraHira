# 0050. The backgrounds inside the program are WebP

## Status

Accepted on 27 December 2026. Supersedes ADR 0007 for the backgrounds of the Mac and the phones.

## Context

The Mac app weighed 12 MB, and 7 of them were the four backgrounds in QOI, which hardly compresses a painting. The game's own code is 0.4 MB.

## Decision

- **Lossy WebP at quality 95**, 1280 × 720 as before, 1.4 MB for the four. Against the same paintings without loss the PSNR is between 41 and 43 dB, an error of about 2 levels in 255; the browser's files, at quality 82, stay between 35 and 38. Without loss WebP would take 4.8 MB.
- **Decoded by `image-webp`**, from the image-rs project: Rust only, `unsafe` forbidden in it, MIT or Apache 2.0. The system's decoder would weigh nothing, but it takes `unsafe` code, which this workspace forbids, and exists only on Apple's systems.
- **Nothing changes in the browser**, which decodes its own smaller files (ADR 0017): the crate is not compiled in the wasm.
- **One script makes both sets**, `scripts/build-backgrounds.sh`, from the names in the catalogue. `hirahira-assets` no longer makes backgrounds, and our QOI decoder is gone.
- **The Mac's icon has each size once, with 8 bits per channel** instead of the 16 that ImageMagick wrote: 0.3 MB instead of 1.2, in the same colours. With a palette of 256 the petals' shades showed steps.

## Consequences

- The app goes from 12 to 5.8 MB, its zip from 9.0 to 3.6.
- The start takes as long as before: the four paintings are decoded each on its own thread while the GPU gets ready. The memory at the first frame grows by about 15 MB.
- The original paintings are 2720 × 1530: sharper backgrounds for large screens are now affordable, if wanted.
- What is left is mostly wgpu with its shader compiler, 2.1 MB.
