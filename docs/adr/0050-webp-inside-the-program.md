# 0050. The backgrounds inside the program are WebP

## Status

Accepted on 27 December 2026. Supersedes ADR 0007 for the backgrounds of the Mac and the phones.

## Context

The Mac app weighed 12 MB, and 7 of them were the four backgrounds in QOI, which hardly compresses a painting. The game's own code is 0.4 MB.

## Decision

- **Lossy WebP, 1920 × 1080 at quality 90**, 1.75 MB for the four. The first version kept 1280 × 720, at quality 95, in 1.4 MB: on a Retina window of 2560 × 1600 the larger ones have visibly cleaner outlines. The originals' 2720 × 1530 look almost the same as these and take 3.1 MB.
- **The browser keeps 1280 × 720** at quality 82: there the size is a download.
- **Decoded by `image-webp`**, from the image-rs project: Rust only, `unsafe` forbidden in it, MIT or Apache 2.0. The system's decoder would weigh nothing, but it takes `unsafe` code, which this workspace forbids, and exists only on Apple's systems.
- **The browser decodes its own files** (ADR 0017): the crate is not compiled in the wasm.
- **One script makes both sets**, `scripts/build-backgrounds.sh`, from the names in the catalogue. `hirahira-assets` no longer makes backgrounds, and our QOI decoder is gone.
- **The Mac's icon has each size once, with 8 bits per channel** instead of the 16 that ImageMagick wrote: 0.3 MB instead of 1.2, in the same colours. With a palette of 256 the petals' shades showed steps.

## Consequences

- The app goes from 12 to 6.2 MB.
- The start takes as long as before: the four paintings are decoded each on its own thread while the GPU gets ready. The Mac's memory at the first frame goes from 124 to 197 MB, 18 of them on the GPU; in the iPhone simulator the app's peak grows by 21 MB from the 1280 × 720 ones.
- What is left is mostly wgpu with its shader compiler, 2.1 MB.
