# /// script
# requires-python = ">=3.11"
# dependencies = ["fonttools==4.60.2"]
# ///
"""Regenerates the outlines of the Amiga loader's Japanese (ADR 0036): `assets/fonts/loader-glyphs.txt`.

The Amiga's Hana-fubuki loader shows Japanese in Shippori Mincho: ひらひら under the title, the
vertical inscription (花吹雪, 紫陽花, 紅葉, 吹雪), the seasons' kanji (春 夏 秋 冬) and the
character of the red seal. Its Latin text, "HiraHira", the seasons' names and the status line, is
drawn from the EB Garamond in the repository by the fonts' rasteriser
(`crates/hirahira_assets/src/amiga/font.rs`). Shippori Mincho is under the SIL Open Font License
1.1, and is not in the repository: this script downloads it from Google Fonts at a pinned commit,
checks its SHA-256 and writes only the outlines of the characters the loader needs, a few
kilobytes, with their advances. `hirahira-assets amiga` rasterises them
(`crates/hirahira_assets/src/amiga/loader.rs`): the game never reads a font.

Usage, from the repository root:

    uv run scripts/loader-glyphs.py

The result does not depend on the machine: regenerating it from the same fonts gives the same file.
"""

from __future__ import annotations

import hashlib
import sys
import urllib.request
from pathlib import Path

from fontTools.pens.basePen import BasePen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets/fonts/loader-glyphs.txt"
CACHE = Path.home() / ".cache/hirahira/fonts"
# google/fonts on 20 December 2026.
COMMIT = "ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9"
FONTS = {
    "ShipporiMincho-Regular.ttf": (
        "shipporimincho/ShipporiMincho-Regular.ttf",
        "769b5269f0f9bc6534b352c0e6bd856a566e03ff788f107191c2d835863570b2",
    ),
    "ShipporiMincho-SemiBold.ttf": (
        "shipporimincho/ShipporiMincho-SemiBold.ttf",
        "bc7925544894a91466449adb73c6d943f50c3e53eb1c74d0673fe2dbafcd4d2d",
    ),
    "ShipporiMincho-Bold.ttf": (
        "shipporimincho/ShipporiMincho-Bold.ttf",
        "63bc4eddc74793f671c3ab827c5175e773ffbe569d0bf50ee65375ea9e3bc286",
    ),
}
# The faces: name, file, characters. Weight by size, as the rest of the Amiga's text: Regular for
# the large kanji, SemiBold for the characters at 13 and 14 pixels, whose strokes are finer.
FACES = [
    ("kanji", "ShipporiMincho-Regular.ttf", "春夏秋冬"),
    ("small", "ShipporiMincho-SemiBold.ttf", "ひら花吹雪紫陽紅葉"),
    ("seal", "ShipporiMincho-Bold.ttf", "花葉雪"),
]


def fetch(name: str) -> Path:
    """The font `name`, downloaded once into the cache and checked."""
    path, digest = FONTS[name]
    target = CACHE / name
    if not target.exists():
        CACHE.mkdir(parents=True, exist_ok=True)
        url = f"https://raw.githubusercontent.com/google/fonts/{COMMIT}/ofl/{path}"
        with urllib.request.urlopen(url) as response:
            target.write_bytes(response.read())
    if hashlib.sha256(target.read_bytes()).hexdigest() != digest:
        sys.exit(f"{target}: unexpected SHA-256")
    return target


class Recorder(BasePen):
    """The outline as commands: M, L, Q (one control point) and C, in font units."""

    def __init__(self, glyph_set):
        super().__init__(glyph_set)
        self.commands: list[str] = []

    def _moveTo(self, point):
        self.commands.append("M %d %d" % tuple(round(v) for v in point))

    def _lineTo(self, point):
        self.commands.append("L %d %d" % tuple(round(v) for v in point))

    def _qCurveToOne(self, control, point):
        self.commands.append("Q %d %d %d %d" % tuple(round(v) for v in (*control, *point)))

    def _curveToOne(self, first, second, point):
        self.commands.append("C %d %d %d %d %d %d" % tuple(round(v) for v in (*first, *second, *point)))

    def _closePath(self):
        self.commands.append("Z")

    _endPath = _closePath


def kerning(font: TTFont, names: dict[str, str]) -> list[tuple[str, str, int]]:
    """The kerned pairs among the face's characters, as a text engine applies them: in each lookup
    of the `kern` feature the first subtable that applies wins, and the lookups add up."""
    if "GPOS" not in font:
        return []
    gpos = font["GPOS"].table
    indices = sorted({index for record in gpos.FeatureList.FeatureRecord if record.FeatureTag == "kern"
                      for index in record.Feature.LookupListIndex})
    lookups = [gpos.LookupList.Lookup[index] for index in indices]
    result = []
    for first in names:
        for second in names:
            total = 0
            for lookup in lookups:
                for subtable in lookup.SubTable:
                    subtable = getattr(subtable, "ExtSubTable", subtable)
                    value = pair_value(subtable, names[first], names[second])
                    if value is not None:
                        total += value
                        break
            if total:
                result.append((first, second, total))
    return result


def pair_value(subtable, first: str, second: str) -> int | None:
    if subtable.LookupType != 2 or first not in subtable.Coverage.glyphs:
        return None
    if subtable.Format == 1:
        pairs = subtable.PairSet[subtable.Coverage.glyphs.index(first)]
        for record in pairs.PairValueRecord:
            if record.SecondGlyph == second:
                return getattr(record.Value1, "XAdvance", 0) or 0
        return None
    first_class = subtable.ClassDef1.classDefs.get(first, 0)
    second_class = subtable.ClassDef2.classDefs.get(second, 0)
    value = subtable.Class1Record[first_class].Class2Record[second_class].Value1
    return (getattr(value, "XAdvance", 0) or 0) if value is not None else 0


def main() -> int:
    lines = [
        "# The outlines of the Amiga loader's Japanese, written by scripts/loader-glyphs.py: do not edit.",
        "# Shippori Mincho: Copyright 2021 The Shippori Mincho Project Authors, SIL Open Font License",
        "# 1.1 (assets/fonts/OFL-ShipporiMincho.txt).",
        "# face <name> <units per em> <ascender> <descender>; glyph <code point> <advance>, then its",
        "# commands M x y, L x y, Q cx cy x y, C c1x c1y c2x c2y x y, Z; kern <first> <second> <units>.",
    ]
    for face, file, text in FACES:
        font = TTFont(fetch(file))
        cmap = font.getBestCmap()
        characters = list(dict.fromkeys(character for character in text if character != " "))
        if " " in text:
            characters.insert(0, " ")
        names = {character: cmap[ord(character)] for character in characters}
        glyph_set = font.getGlyphSet()
        hhea = font["hhea"]
        lines.append(f"face {face} {font['head'].unitsPerEm} {hhea.ascent} {hhea.descent}")
        for character in characters:
            pen = Recorder(glyph_set)
            glyph_set[names[character]].draw(pen)
            lines.append(f"glyph {ord(character)} {font['hmtx'][names[character]][0]}")
            lines.extend(pen.commands)
        for first, second, value in kerning(font, names):
            lines.append(f"kern {ord(first)} {ord(second)} {value}")
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{OUT.relative_to(ROOT)}: {OUT.stat().st_size} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
