#!/usr/bin/env python3
"""Draws the three layers of the Amiga's title screen for its site (ADR 0053), from the game's own file,
assets/build/amiga/pond.hhw: the water, with the colours the copper gives each line; the koi with their
shadows, where they are at one moment; the pads, the title and the menu, with Play chosen. The numbers
are read from the game's code, amiga/hirahira-amiga/src/pond.rs.

The pictures are committed in web/amiga/img, with the fingerprint of the two files they come from in
site/data/pond.json, which the pages' tests compare: run it again when they change.

Usage: uv run --no-project --with pillow==11.3.0 scripts/site-pond.py
"""
import hashlib
import json
import re
from pathlib import Path

from PIL import Image

from amiga_files import planar, sections

root = Path(__file__).resolve().parent.parent
source = root / "amiga/hirahira-amiga/src/pond.rs"
file = root / "assets/build/amiga/pond.hhw"
code = source.read_text("utf-8")
palettes, water, front, rings, koi, _ = sections(file.read_bytes())


def number(name: str) -> int:
    return int(re.search(rf"const {name}: \w+ = (\d+)", code)[1])


def pairs(pattern: str) -> list[tuple[int, int]]:
    return [(int(a), int(b)) for a, b in re.findall(r"\((\d+), (\d+)\)", re.search(pattern, code, re.S)[1])]


WIDTH, HEIGHT, PLANES = number("WIDTH"), number("HEIGHT"), number("PLANES")
KOI_WIDTH, KOI_HEIGHT, POSES, KOI = number("KOI_WIDTH"), number("KOI_HEIGHT"), number("POSES"), number("KOI")
colour = [tuple(palettes[3 * at : 3 * at + 3]) for at in range(len(palettes) // 3)]
waters, fronts, scales = colour[:16], [None, *colour[16:31]], [None, *colour[31:46]]

# The water: 320 × 256, and the 16 colours lose light every 8 lines, two of them on each line.
BAND = number("BAND")
top, fall = number("TOP_LIGHT"), int(re.search(r"let share = TOP_LIGHT - low_long\(line / BAND\) \* (\d+)", code)[1])
light = list(range(16))
for at in range(1, 16):
    light[at] = top
light[0] = top
picture = Image.new("RGB", (WIDTH // 2, HEIGHT // 2))
for line, row in enumerate(planar(water, WIDTH // 2, HEIGHT // 2, PLANES, False)):
    share = top - line // BAND * fall // (HEIGHT // 2 // BAND)
    for at in (line % BAND * 2, line % BAND * 2 + 1):
        light[at] = share
    for x, at in enumerate(row):
        picture.putpixel((x, line), tuple(min(255, part * light[at] // 256) for part in waters[at]))
layers = {"water": picture}

# The koi at one moment, each a picture of 128 × 80, and its shadow, the same outline in one colour.
swim = WIDTH + KOI_WIDTH
starts = [int(one) for one in re.search(r"/ SLOW \+ \[(.*?)\]", code)[1].split(",")]
first = [int(one) for one in re.search(r"const FIRST: \[usize; KOI\] = \[(.*?)\]", code)[1].split(",")]
right, down = pairs(r"pub const SHADOW: \(i32, i32\) = (\(.*?\));")[0]
poses = planar(koi, KOI_WIDTH, KOI_HEIGHT * POSES, PLANES, False)
MOMENT = 1340
picture = Image.new("RGBA", (WIDTH, HEIGHT))
places = []
for index in range(KOI):
    far = (MOMENT // number("SLOW") + starts[index]) % (swim + number("REST"))
    if far >= swim:
        raise SystemExit("a koi is resting out of sight: choose another moment")
    left = index == 1
    x = WIDTH - far if left else far - KOI_WIDTH
    y = number("TOP") + number("LANE") * index + far * number("FALL") // swim
    pose = first[index] + (MOMENT + 7 * index) // number("STROKE") % (4 if left else 2)
    places.append((x, y, poses[pose * KOI_HEIGHT : (pose + 1) * KOI_HEIGHT]))
for shadow in (True, False):
    for x, y, rows in places:
        for dy, row in enumerate(rows):
            for dx, at in enumerate(row):
                spot = (x + dx + right * shadow, y + dy + down * shadow)
                if at and 0 <= spot[0] < WIDTH and 0 <= spot[1] < HEIGHT:
                    picture.putpixel(spot, (*scales[15 if shadow else at], 255))
layers["koi"] = picture

# What is in front, with Play lit: its three tones one step lighter, and the rings around it.
rows = planar(front, WIDTH, HEIGHT, PLANES, False)
box, ring = pairs(r"fn corner.*?\[(.*?)\]")[0], pairs(r"fn rings.*?\[(.*?)\]")[0]
wide, tall = pairs(r"pub const BOX: \(usize, usize\) = (\(.*?\));")[0]
for y in range(box[1], box[1] + tall):
    for x in range(8 * box[0], 8 * (box[0] + wide)):
        if rows[y][x] in (2, 3, 4):
            rows[y][x] -= 1
wide, tall = pairs(r"pub const RINGS: \(usize, usize\) = (\(.*?\));")[0]
for dy, row in enumerate(planar(rings, 8 * wide, tall, 1, False)):
    for dx, at in enumerate(row):
        if at and rows[ring[1] + dy][8 * ring[0] + dx] % 8 == 0:
            rows[ring[1] + dy][8 * ring[0] + dx] = 8
picture = Image.new("RGBA", (WIDTH, HEIGHT))
picture.putdata([(*fronts[at], 255) if at else (0, 0, 0, 0) for row in rows for at in row])
layers["front"] = picture

for name, picture in layers.items():
    path = root / f"web/amiga/img/pond-{name}.webp"
    picture.save(path, lossless=True, quality=100, method=6)
    print(f"{path.name}: {path.stat().st_size} bytes, {picture.width} × {picture.height}")
(root / "site/data/pond.json").write_text(json.dumps({
    "from": {str(one.relative_to(root)): hashlib.sha256(one.read_bytes()).hexdigest() for one in (file, source)},
    "colours": {"water": 15, "front": len(set(at for row in rows for at in row) - {0}), "koi": len({at for row in poses for at in row} - {0})},
    "share": [round(100 * top / 256), round(100 * (top - (HEIGHT // 2 // BAND - 1) * fall // (HEIGHT // 2 // BAND)) / 256)],
}, indent=1) + "\n", "utf-8")
