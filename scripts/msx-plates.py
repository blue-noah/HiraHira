#!/usr/bin/env python3
"""Writes the drawings of the MSX site's plates that are data of the game (ADR 0053): the palettes of the
four seasons, a blossom of the sprites dot by dot, and the map of the cartridge. With the standard
library only.

Usage: msx-plates.py <game.json> <repository> <assets> [<folder of the ROM>]

The assets are those `hirahira-assets msx` writes for the ROM, data.bin and assets.rs. If a ROM is
given it must hold the same data, or the page would draw another game.
"""
import json
import re
import sys
from itertools import groupby
from pathlib import Path

BANK, KIB, BANKS = 16 * 1024, 1024, 64
ENTRIES, SET = 256, 16

game, root, assets = json.loads(Path(sys.argv[1]).read_text("utf-8")), Path(sys.argv[2]), Path(sys.argv[3])
data, constants = (assets / "data.bin").read_bytes(), (assets / "assets.rs").read_text("utf-8")
sources = root / "crates/hirahira_assets/src/msx"
makefile = (root / "msx/Makefile").read_text("utf-8")


def number(name: str) -> int:
    return int(re.search(rf"pub const {name}: u16 = (\d+);", constants)[1])


def part(name: str) -> tuple[int, int]:
    """The first bank of a part of the data, and its place in the ROM."""
    bank, address = map(int, re.search(rf"pub const {name}: Part = Part {{ bank: (\d+), address: (\d+),", constants).groups())
    return bank, bank * BANK + address - 0x8000


FIRST = part("PAGES")[0]
if len(sys.argv) > 4:
    rom = (Path(sys.argv[4]) / "hirahira.rom").read_bytes()
    # The stand-in with which CI tries the published pages is all zeros.
    if any(rom) and rom[FIRST * BANK : FIRST * BANK + len(data)] != data:
        raise SystemExit("the ROM has other data than the assets of this repository")

read = lambda place, size: data[place - FIRST * BANK : place - FIRST * BANK + size]
seasons = number("SEASONS")
first_set, sets = number("FIRST_SET"), ENTRIES // SET - number("FIRST_SET")

# The palettes: 5 bits a channel. Entry 0, and the first of each set of the sprites, are what you see
# through. The sets are drawn half a square under the painting's rows.
shown = lambda channels: "#" + "".join(f"{channel * 255 // 31:02x}" for channel in channels)


def grid(colours: list[str], split: int) -> list[dict]:
    """The squares of a palette, sixteen a row, those of a colour together; the sprites' sets from `split`, if
    it has them."""
    paths: dict[str, str] = {}
    for at, colour in enumerate(colours):
        if not split or at and not (at >= split and at % SET == 0):
            row = f"{at // SET}.5" if split and at >= split else str(at // SET)
            paths[colour] = paths.get(colour, "") + f"M{at % SET} {row}h1v1h-1z"
    return [{"colour": colour, "path": path} for colour, path in paths.items()]


fades = part("FADES")[1]
steps = number("FADE_STEPS")
palettes = []
for season in range(seasons):
    entries = read(fades + season * steps * ENTRIES * 3, ENTRIES * 3)
    palettes.append([shown(entries[3 * at : 3 * at + 3]) for at in range(ENTRIES)])
# SCREEN 8 of the MSX2: three bits of green, three of red, two of blue, on the eight levels of the V9938.
level = lambda value: value * 255 // 7
fixed = [f"#{level(at >> 2 & 7):02x}{level(at >> 5):02x}{level((0, 2, 4, 7)[at & 3]):02x}" for at in range(ENTRIES)]

# The cherry among the sprites: 16 × 16 dots of 4 bits in a sheet of 128 bytes a line.
slugs = [flower["slug"] for flower in game["seasons"][0]["flowers"]]
tile = slugs.index("sakura")
CELL, LINE = 16, 128
sheet = part("SPRITES")[1]
rows = [read(sheet + y * LINE + tile * CELL // 2, CELL // 2) for y in range(CELL)]
dots = [[value for byte in row for value in (byte >> 4, byte & 15)] for row in rows]
own = palettes[0][(first_set + tile) * SET : (first_set + tile + 1) * SET]
paths: dict[int, str] = {}
for y, row in enumerate(dots):
    x = 0
    for value, run in groupby(row):
        count = len(list(run))
        if value:
            paths[value] = paths.get(value, "") + f"M{x} {y}h{count}v1h-{count}z"
        x += count
line = max(range(CELL), key=lambda y: (len(set(dots[y])), -y))

# The cartridge, a column a bank and a square a KiB. The code has its two banks at the start and two more.
kinds = ["free"] * (BANKS * BANK // KIB)


def fill(kind: str, start: int, size: int) -> None:
    """A square with the end of a part and the start of the next is of the one that has its first byte."""
    for at in range(-(-start // KIB), -(-(start + size) // KIB)):
        if kinds[at] != "free":
            raise SystemExit(f"two things at {at} KiB")
        kinds[at] = kind


length = lambda name: int(re.search(rf"pub const {name}: Part = .*length: (\d+) }}", constants)[1])
painting = length("SPLASH")
fill("program", 0, FIRST * BANK)
for season in range(seasons):
    start = part("PAGES")[1] + season * 4 * BANK
    fill("paintings", start, painting)
    fill("flowers", start + painting, 4 * BANK - painting)
fill("small", fades, part("LIVING")[1] + seasons * length("LIVING") - fades)
fill("flowers", sheet, seasons * length("SPRITES"))
fill("air", part("AIR")[1], 2 * seasons * length("AIR"))
fill("paintings", part("SPLASH")[1], painting)
fill("small", part("SPLASH_FADES")[1], part("DAYS")[1] + length("DAYS") - part("SPLASH_FADES")[1])
code = int(re.search(r"^RAM_BANK := (\d+)$", makefile, re.M)[1])
fill("program", code * BANK, 2 * BANK)
kept = int(re.search(r"\$\(call blank,(\d+)\); \} >> \$\(GAME\)\.rom", makefile)[1])
if (code + 2) * BANK + kept != BANKS * BANK:
    raise SystemExit("the cartridge does not end after the banks of the scores")
fill("system", (code + 2) * BANK, kept)
drawn: dict[str, str] = {}
for bank in range(BANKS):
    at = 0
    for kind, run in groupby(kinds[bank * BANK // KIB : (bank + 1) * BANK // KIB]):
        count = len(list(run))
        drawn[kind] = drawn.get(kind, "") + f"M{bank} {at}h1v{count}h-1z"
        at += count

print(json.dumps({
    "fixed": grid(fixed, 0),
    "palettes": [grid(palette, first_set * SET) for palette in palettes],
    "sets": sets,
    "painting": first_set * SET,
    "sprite": {
        "art": [{"colour": own[value], "path": paths[value]} for value in sorted(paths)],
        "colours": own[1:],
        "entries": [(first_set + tile) * SET + 1, (first_set + tile) * SET + 15],
        "set": first_set + tile,
        "line": line,
        "bytes": [{"digits": f"{byte:02X}", "dots": [own[value] if value else "transparent" for value in (byte >> 4, byte & 15)]}
                  for byte in rows[line]],
    },
    "map": {"paths": drawn, "sizes": {kind: kinds.count(kind) for kind in drawn}},
}, indent=1))
