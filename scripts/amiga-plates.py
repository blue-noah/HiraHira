#!/usr/bin/env python3
"""Writes the drawings of the Amiga site's plates that are data of the game (ADR 0053): the falling pair
on its four sprites, with the points where the copper changes their colours, and the maps of the two
floppies. With the standard library only.

Usage: amiga-plates.py <game.json> <repository> [<folder of the disks>]
       amiga-plates.py --disks <repository> <folder of the disks>

The first prints the drawings. The maps are those of the disks given, or of site/data/amiga-disks.json: the
pages in the repository are written without the disks, those published with their own. The second
prints that file, from two disks built by `make -C amiga adf`: do it again when the assets change, as
the pages' tests say.
"""
import json
import re
import sys
from itertools import groupby
from pathlib import Path

from amiga_files import BLOCK, banks, big, volume

SEASONS = ("spring", "summer", "autumn", "winter")
CYLINDERS, SECTORS = 80, 22


def pieces(files: dict[str, bytes], assets: Path) -> dict[str, list[tuple[int, int, str, str]]]:
    """What is in each file: the start, the bytes, the kind and the asset it is, compared byte by byte."""
    found: dict[str, list[tuple[int, int, str, str]]] = {}

    def asset(name: str, at: int, kind: str, file: str) -> int:
        data = (assets / file).read_bytes()
        if files[name][at : at + len(data)] != data:
            raise SystemExit(f"{name}: {file} is not at {at}")
        found.setdefault(name, []).append((at, len(data), kind, file))
        return at + len(data)

    blocks = lambda at: -(-at // BLOCK) * BLOCK
    if "HiraHira" in files:
        found["HiraHira"] = [(0, len(files["HiraHira"]), "program", "")]
        found["S/Startup-Sequence"] = [(0, len(files["S/Startup-Sequence"]), "program", "")]
        parts = files["HiraHira.gme"]
        if parts[:4] != b"HHGM":
            raise SystemExit("HiraHira.gme does not start as it should")
        sounds, program, pond = (big(parts, 4 + 4 * piece, 4) for piece in range(3))
        asset("HiraHira.gme", 16, "small", "sounds.hha")
        at = blocks(16 + sounds)
        found["HiraHira.gme"].append((at, program, "program", ""))
        at = asset("HiraHira.gme", blocks(at + program), "pond", "pond.hhw")
        if (assets / "pond.hhw").stat().st_size != pond:
            raise SystemExit("the pond is not of the size HiraHira.gme says")
        # First the pictures of the season's changes; then the seasons, each from a block.
        data = files["HiraHira.dat"]
        at = blocks(data.index((assets / "garden-spring.hhp").read_bytes()[:2048]))
        found["HiraHira.dat"] = [(0, at, "small", "")]
        for season in SEASONS:
            at = blocks(at)
            at = asset("HiraHira.dat", at, "paintings", f"garden-{season}.hhp")
            for file in (f"blossoms-{season}.hhc", f"sprites-{season}.hhb", f"plants-{season}.hhg"):
                at = asset("HiraHira.dat", at, "flowers", file)
        if asset("HiraHira.dat", at, "small", "service.hhe") != len(data):
            raise SystemExit("HiraHira.dat goes on after its last piece")
    if "HiraHira.ext" in files:
        if asset("HiraHira.ext", 0, "flowers", "extras.hhx") != len(files["HiraHira.ext"]):
            raise SystemExit("HiraHira.ext goes on after its last piece")
    if set(found) != set(files):
        raise SystemExit(f"files not known: {set(files) ^ set(found)}")
    return found


def disks(folder: Path, assets: Path) -> list[dict]:
    """The two disks: how many blocks in a row are of each kind, and how much of each kind there is."""
    maps = []
    for name in ("hirahira.adf", "hirahira-extra.adf"):
        disk = volume((folder / name).read_bytes())
        inside = pieces(disk["files"], assets)

        def kind(block) -> str:
            if block is None:
                return "free"
            file, at = block
            if file in ("boot", "system"):
                return "system"
            # A block with the end of a piece and the start of the next is of the one it starts with; the
            # 16 bytes at the head of HiraHira.gme go with the piece after them.
            return next((kind for start, _, kind, _ in reversed(inside[file]) if start <= at), inside[file][0][2])

        kinds = [kind(block) for block in disk["blocks"]]
        maps.append({
            "volume": disk["name"],
            "runs": [[key, len(list(run))] for key, run in groupby(kinds)],
            "assets": {file: size for parts in inside.values() for _, size, _, file in parts if file},
            "bytes": {key: sum(size for parts in inside.values() for _, size, what, _ in parts if what == key)
                      for key in dict.fromkeys(what for parts in inside.values() for _, _, what, _ in parts)},
        })
    return maps


def drawn(disk: dict) -> dict:
    """The map of a disk, a column for each cylinder and a row for each sector of its two sides: the outline
    of the blocks of each kind, and how many they are."""
    kinds = [kind for kind, count in disk["runs"] for _ in range(count)]
    if len(kinds) != CYLINDERS * SECTORS:
        raise SystemExit(f"{disk['volume']}: {len(kinds)} blocks")
    paths: dict[str, list[str]] = {}
    for cylinder in range(CYLINDERS):
        at = 0
        for kind, run in groupby(kinds[cylinder * SECTORS : (cylinder + 1) * SECTORS]):
            count = len(list(run))
            paths.setdefault(kind, []).append(f"M{cylinder} {at}h1v{count}h-1z")
            at += count
    return {**disk, "paths": {kind: "".join(path) for kind, path in paths.items()},
            "blocks": {kind: f"{kinds.count(kind):,}" for kind in paths}}


def art(rows: list[list[int]], colours: list[str]) -> list[dict]:
    """A drawing in dots: for each colour in use, from 1, the outline of its dots."""
    paths: dict[int, list[str]] = {}
    for y, row in enumerate(rows):
        x = 0
        for value, run in groupby(row):
            count = len(list(run))
            if value:
                paths.setdefault(value, []).append(f"M{x} {y}h{count}v1h-{count}z")
            x += count
    return [{"colour": colours[value - 1], "path": "".join(paths[value])} for value in sorted(paths)]


def pair(game: dict, root: Path) -> dict:
    """The cherry and the wisteria of spring side by side, as they fall in the third and the fourth
    column, and the dot at which the copper changes the colours of the sprites on each row."""
    code = root / "amiga/hirahira-amiga/src"
    sprites, copper = ((code / file).read_text("utf-8") for file in ("sprites.rs", "copper.rs"))
    layout = (root / "crates/hirahira_assets/src/amiga/layout.rs").read_text("utf-8")
    number = lambda text, name: int(re.search(rf"const {name}: \w+ = (\d+);", text)[1])
    grid, slack = number(sprites, "GRID"), number(sprites, "SWITCH_SLACK")
    cell, first = number(layout, "CELL_WIDTH"), number(copper, "FLOWER_FIRST")
    if "const FLOWER_INSET: i16 = (CELL_WIDTH - FLOWER) / 2;" not in layout:
        raise SystemExit("the flowers have another place in their cells")
    inset = (cell - number(layout, "FLOWER")) // 2
    field = int(re.search(r"const FIELD: Rect = Rect \{ x: (\d+)", layout)[1])
    slugs = [flower["slug"] for flower in game["seasons"][0]["flowers"]]
    flowers = banks((root / "assets/build/amiga/sprites-spring.hhb").read_bytes())
    chosen = [slugs.index(slug) for slug in ("sakura", "fuji")]
    left, right = (flowers[at] for at in chosen)
    corners = [field + column * cell + inset for column in (2, 3)]
    points: list[int | None] = []
    lands: list[list[str]] = [[], []]
    wide = 2 * cell - 2 * inset
    for (first_left, last), (start, last_right) in zip(left["spans"], right["spans"]):
        if first_left > last or start > last_right:
            points.append(None)
            for land, drawn_here in zip(lands, (first_left <= last, start <= last_right)):
                if drawn_here:
                    land.append(f"M0 {len(points) - 1}h{wide}v1H0z")
            continue
        # As `switch_point` in sprites.rs: on the grid, nearest to the middle of the gap.
        low, high = corners[0] + last + 1 + slack, corners[1] + start - slack
        middle = (low + high) // 2
        below = middle // grid * grid
        near = [point for point in (below, below + grid) if low <= point <= high]
        if not near:
            raise SystemExit("a row of the pair has no point to change colours")
        points.append(min(near, key=lambda point: abs(point - middle)) - corners[0])
        lands[0].append(f"M0 {len(points) - 1}h{points[-1]}v1H0z")
        lands[1].append(f"M{points[-1]} {len(points) - 1}H{wide}v1H{points[-1]}z")
    gap = min(corners[1] + b[0] - corners[0] - a[1] - 1 for a, b, point in zip(left["spans"], right["spans"], points) if point is not None)
    greys = ["var(--one)", "var(--two)", "var(--three)"]
    return {
        "step": cell,
        "flowers": [{
            "slug": slugs[at],
            "art": art(flowers[at]["pixels"], flowers[at]["colours"]),
            "colours": flowers[at]["colours"],
            "registers": [first + 16 * at + 1, first + 16 * at + 15],
        } for at in chosen],
        # Planes 0 and 1 are the even sprite, 2 and 3 the odd one (`fill_image`).
        "halves": [art([[value >> shift & 3 for value in row] for row in left["pixels"]], greys) for shift in (0, 2)],
        # The rows where each bank is in force: whole where there is one flower, else up to the point.
        "lands": ["".join(land) for land in lands],
        "points": points,
        "rows": sum(point is not None for point in points),
        "gap": gap,
        "grid": grid,
        "slack": slack,
    }


if sys.argv[1] == "--disks":
    root, folder = Path(sys.argv[2]), Path(sys.argv[3])
    print(json.dumps(disks(folder, root / "assets/build/amiga"), separators=(",", ":")))
else:
    game, root = json.loads(Path(sys.argv[1]).read_text("utf-8")), Path(sys.argv[2])
    folder = Path(sys.argv[3]) if len(sys.argv) > 3 else None
    # The stand-ins with which CI tries the published pages are all zeros: they have no map of their own.
    if folder and any((folder / "hirahira.adf").read_bytes()):
        maps = disks(folder, root / "assets/build/amiga")
    else:
        maps = json.loads((root / "site/data/amiga-disks.json").read_text("utf-8"))
    print(json.dumps({"pair": pair(game, root), "disks": [drawn(disk) for disk in maps]}, indent=1))
