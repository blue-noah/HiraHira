#!/usr/bin/env python3
"""Writes the drawings of the atlas that are data of the game (ADR 0051): the triangles of the cherry's
petal, cut as `hirahira_render::tessellate` cuts them, and the colours the Amiga's copper loads for each
band of the spring painting. With the standard library only.

Usage: site-plates.py <game.json> <repository>
"""
import json
import re
import sys
from pathlib import Path

game, root = json.loads(Path(sys.argv[1]).read_text("utf-8")), Path(sys.argv[2])

# The petal: the outline in the game's data, broken into as many pieces as its shape says, and the
# rings of vertices that shrink it towards the point it is seen from.
code = (root / "crates/hirahira_render/src/tessellate.rs").read_text("utf-8")
rings = [float(one) for one in re.search(r"const RINGS: \[f32; \d+\] = \[(.*?)\]", code)[1].split(",")]
shapes = (root / "crates/hirahira_garden/src/shape.rs").read_text("utf-8")
steps = int(re.search(r"const NOTCHED: Outline = petal\(.*?\],\s*(\d+),?\s*\);", shapes, re.S)[1])
kernel = [100 * float(one) for one in re.search(r"const fn petal.*?kernel: \[(.*?)\]", shapes, re.S)[1].split(",")]
kernel[1] = -kernel[1]
sakura = next(flower for season in game["seasons"] for flower in season["flowers"] if flower["slug"] == "sakura")
numbers = [float(one) for one in re.findall(r"-?\d+", sakura["drawing"]["path"])]
pen, outline = numbers[:2], []
for start in range(2, len(numbers), 6):
    curve = [pen, *(numbers[start + step : start + step + 2] for step in (0, 2, 4))]
    for step in range(steps):
        t = step / steps
        weights = ((1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t**3)
        outline.append([sum(weight * point[axis] for weight, point in zip(weights, curve)) for axis in (0, 1)])
    pen = curve[3]
place = lambda ring, at: [k + (p - k) * rings[ring] for k, p in zip(kernel, outline[at % len(outline)])]
triangles = []
for at in range(len(outline)):
    for ring in range(len(rings) - 1):
        outer, after = place(ring, at), place(ring, at + 1)
        inner, inner_after = place(ring + 1, at), place(ring + 1, at + 1)
        triangles += [(outer, after, inner), (inner, after, inner_after)]
    triangles.append((place(-1, at), place(-1, at + 1), kernel))
mesh = "".join("M" + "L".join(f"{x:.1f} {y:.1f}" for x, y in triangle) + "Z" for triangle in triangles)

# The painting: its header says how many sets of colours it has, and where (assets/build/amiga/README.md).
painting = (root / "assets/build/amiga/garden-spring.hhp").read_bytes()
assert painting[:4] == b"HHPN", "not a painting"
word = lambda at: int.from_bytes(painting[at : at + 2], "big")
sets, colours = word(14), word(18)
colour = lambda at: "#" + painting[at : at + 3].hex()
light = lambda text: sum(share * int(text[at : at + 2], 16) for share, at in ((0.3, 1), (0.59, 3), (0.11, 5)))
copper = [sorted((colour(96 + 3 * (one * colours + at)) for at in range(colours)), key=light) for one in range(sets)]

# The bars of the calendar: the middle colour of each flower, made darker on the light page and lighter on
# the dark one until it stands out by 3 to 1, as WCAG asks of a drawing that says something.
tokens = (root / "site/styles/atlas/tokens.css").read_text("utf-8")
day, night = re.findall(r"--page: (#\w{6})", tokens)


def luminance(text: str) -> float:
    parts = [int(text[at : at + 2], 16) / 255 for at in (1, 3, 5)]
    red, green, blue = (part / 12.92 if part <= 0.04045 else ((part + 0.055) / 1.055) ** 2.4 for part in parts)
    return 0.2126 * red + 0.7152 * green + 0.0722 * blue


def contrast(one: str, two: str) -> float:
    dark, light = sorted((luminance(one), luminance(two)))
    return (light + 0.05) / (dark + 0.05)


def seen(text: str, page: str, towards: int) -> str:
    parts = [int(text[at : at + 2], 16) for at in (1, 3, 5)]
    for step in range(101):
        found = "#" + "".join(f"{round(part + (towards - part) * step / 100):02x}" for part in parts)
        if contrast(found, page) >= 3.1:
            return found
    raise SystemExit(f"no colour of {text} stands out on {page}")


bars = {flower["slug"]: [seen(flower["drawing"]["colours"][1], day, 0), seen(flower["drawing"]["colours"][1], night, 255)]
        for season in game["seasons"] for flower in season["flowers"]}

print(json.dumps({"bars": bars, "triangles": len(triangles), "rings": len(rings), "mesh": mesh, "rows": word(10), "copper": copper}, indent=1))
