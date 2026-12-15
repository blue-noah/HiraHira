# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==12.0.0"]
# ///
"""Riduce un dipinto del giardino per lo schermo AGA dell'Amiga (piano `porting-amiga.md`).

Strumento provvisorio del passo 2: l'esportatore vero degli asset arriva al passo 3, in
`hirahira_assets`. Prende il centro del dipinto in proporzione 5:4, lo riduce a 320×256, lo porta
a 192 colori con la diffusione dell'errore di Floyd e Steinberg e scrive:

- 256 colori della palette, 3 byte ciascuno (rosso, verde, blu). I primi 192 sono del dipinto;
  gli ultimi 64 restano neri, riservati a fiori e interfaccia;
- 8 bitplane da 256 righe di 40 byte, uno dopo l'altro: il bit più alto di ogni byte è il pixel
  più a sinistra, come nel chipset.

Con un terzo argomento salva anche l'immagine PNG a 320×256 che lo schermo deve mostrare:
`make check` la confronta pixel per pixel con quello che Copperline vede, e serve a giudicare
la qualità a 192 colori.

Uso, dalla radice del repository:

    uv run amiga/tools/background.py assets/art/backgrounds/garden-spring.jpeg \
        amiga/hello/garden-spring.bin amiga/hello/garden-spring.png
"""

from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image

WIDTH = 320
HEIGHT = 256
DEPTH = 8
PAINTING_COLOURS = 192
PALETTE_SIZE = 1 << DEPTH


def reduce(source: Path) -> Image.Image:
    """Il centro del dipinto in 5:4, ridotto a 320×256."""
    image = Image.open(source).convert("RGB")
    width, height = image.size
    crop = min(width, height * WIDTH // HEIGHT)
    crop_height = crop * HEIGHT // WIDTH
    left = (width - crop) // 2
    top = (height - crop_height) // 2
    box = (left, top, left + crop, top + crop_height)
    return image.resize((WIDTH, HEIGHT), Image.Resampling.LANCZOS, box=box)


def quantize(image: Image.Image) -> Image.Image:
    """192 colori scelti dal dipinto, poi la diffusione dell'errore verso quei colori."""
    palette = image.quantize(PAINTING_COLOURS, method=Image.Quantize.MEDIANCUT)
    return image.quantize(palette=palette, dither=Image.Dither.FLOYDSTEINBERG)


def planar(image: Image.Image) -> bytes:
    """La palette di 256 colori e gli 8 bitplane, come li legge `hello.c`."""
    colours = image.getpalette()[: PAINTING_COLOURS * 3]
    colours += [0] * (PALETTE_SIZE * 3 - len(colours))
    pixels = image.tobytes()
    row_bytes = WIDTH // 8
    planes = bytearray(DEPTH * HEIGHT * row_bytes)
    for y in range(HEIGHT):
        for x in range(WIDTH):
            index = pixels[y * WIDTH + x]
            bit = 0x80 >> (x % 8)
            for plane in range(DEPTH):
                if index & (1 << plane):
                    planes[(plane * HEIGHT + y) * row_bytes + x // 8] |= bit
    return bytes(colours) + bytes(planes)


def main() -> None:
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__)
    image = quantize(reduce(Path(sys.argv[1])))
    Path(sys.argv[2]).write_bytes(planar(image))
    if len(sys.argv) == 4:
        image.convert("RGB").save(sys.argv[3])


if __name__ == "__main__":
    main()
