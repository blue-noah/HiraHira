# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==12.0.0"]
# ///
"""Scales down a garden painting for the Amiga's AGA screen (plan `porting-amiga.md`).

Temporary tool of step 2: the real asset exporter arrives in step 3, in
`hirahira_assets`. It takes the centre of the painting at a 5:4 ratio, scales it down to 320×256,
brings it to 192 colours with Floyd–Steinberg error diffusion and writes:

- 256 palette colours, 3 bytes each (red, green, blue). The first 192 belong to the painting;
  the last 64 stay black, reserved for blossoms and interface;
- 8 bitplanes of 256 rows of 40 bytes, one after the other: the highest bit of each byte is the
  leftmost pixel, as in the chipset.

With a third argument it also saves the 320×256 PNG image the screen must show:
`make check` compares it pixel by pixel with what Copperline sees, and it helps to judge
the quality at 192 colours.

Usage, from the repository root:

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
    """The centre of the painting at 5:4, scaled down to 320×256."""
    image = Image.open(source).convert("RGB")
    width, height = image.size
    crop = min(width, height * WIDTH // HEIGHT)
    crop_height = crop * HEIGHT // WIDTH
    left = (width - crop) // 2
    top = (height - crop_height) // 2
    box = (left, top, left + crop, top + crop_height)
    return image.resize((WIDTH, HEIGHT), Image.Resampling.LANCZOS, box=box)


def quantize(image: Image.Image) -> Image.Image:
    """192 colours chosen from the painting, then error diffusion towards those colours."""
    palette = image.quantize(PAINTING_COLOURS, method=Image.Quantize.MEDIANCUT)
    return image.quantize(palette=palette, dither=Image.Dither.FLOYDSTEINBERG)


def planar(image: Image.Image) -> bytes:
    """The 256-colour palette and the 8 bitplanes, as `hello.c` reads them."""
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
