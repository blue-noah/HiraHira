#!/usr/bin/env python3
"""Draws the nemophila of the atlas as the two ports show it (ADR 0051), one SVG square for each dot, in
web/site/img/nemofira-amiga.svg and nemofira-msx.svg: the Amiga's from the blossoms its game is built
with, in 15 colours, the MSX's cut from the capture of its site.

Usage: uv run --no-project --with pillow==11.3.0 scripts/site-pixels.py
"""
from pathlib import Path

from PIL import Image

root = Path(__file__).resolve().parent.parent


def write(image, name):
    """The runs of dots of one colour, a path for each colour; transparent dots are left out."""
    paths = {}
    for y in range(image.height):
        x = 0
        while x < image.width:
            colour, start = image.getpixel((x, y)), x
            while x < image.width and image.getpixel((x, y)) == colour:
                x += 1
            if colour[3]:
                paths.setdefault("#%02x%02x%02x" % colour[:3], []).append(f"M{start} {y}h{x - start}v1h{start - x}z")
    drawn = "".join(f'<path fill="{colour}" d="{"".join(runs)}"/>' for colour, runs in paths.items())
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {image.width} {image.height}" shape-rendering="crispEdges">{drawn}</svg>'
    (root / f"web/site/img/{name}.svg").write_text(svg, "utf-8")
    print(f"{name}.svg: {len(svg)} bytes, {len(paths)} colours")


# The second of the six blossoms of spring, 40 × 40.
blossom = Image.open(root / "assets/build/amiga/cells/blossoms-spring.png").convert("RGBA").crop((40, 0, 80, 40))
solid = blossom.getchannel("A").point(lambda alpha: 255 if alpha == 255 else 0)
blossom = blossom.convert("RGB").quantize(15, Image.Quantize.MEDIANCUT, kmeans=4).convert("RGB")
blossom.putalpha(solid)
write(blossom, "nemofira-amiga")

# The capture has every dot doubled. The blossom is in a cell of 16 × 16; what is not blue or white is
# the painting behind it.
screen = Image.open(root / "web/msx/img/msx-spring.webp").convert("RGB").resize((320, 240), Image.Resampling.NEAREST)
cell = screen.crop((64, 152, 80, 168)).convert("RGBA")
for y in range(16):
    for x in range(16):
        red, green, blue, _ = cell.getpixel((x, y))
        if blue - red <= 12 and min(red, green, blue) <= 205:
            cell.putpixel((x, y), (0, 0, 0, 0))
write(cell, "nemofira-msx")
