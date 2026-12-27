"""Subsets Shippori Antique, the font of the main site (ADR 0047), into two WOFF2 files: the Latin
letters, which every page preloads, and the Japanese characters the pages use, read from the site's
own words. Called by site-fonts.sh, with fonttools.

The font has no o and u with a macron, which the romanised names need (rengyō, shūmeigiku): they are
drawn here, the letter with a bar as thick as the hyphen above it.

Usage: site-fonts.py <ShipporiAntique-Regular.ttf> <repository>
"""
import re
import sys
from pathlib import Path

from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont

LATIN = {*range(0x20, 0x7F), *map(ord, "\u00a0©·×éōūŌŪ–—‘’“”…←→↑↓−")}
MACRONS = {"ō": "o", "ū": "u", "Ō": "O", "Ū": "U"}


def add_macrons(font: TTFont) -> None:
    cmap, glyphs = font.getBestCmap(), font.getGlyphSet()

    def bounds(name: str) -> tuple:
        pen = BoundsPen(glyphs)
        glyphs[name].draw(pen)
        return pen.bounds

    hyphen = bounds(cmap[ord("-")])
    thick = round((hyphen[3] - hyphen[1]) * 0.8)
    for macron, letter in MACRONS.items():
        base = cmap[ord(letter)]
        left, _, right, top = bounds(base)
        pad = round((right - left) * 0.14)
        low = round(top + font["head"].unitsPerEm * 0.075)
        pen, outline = TTGlyphPen(None), DecomposingRecordingPen(glyphs)
        glyphs[base].draw(outline)
        outline.replay(pen)
        left, right, high = round(left) + pad, round(right) - pad, low + thick
        for step, point in enumerate([(left, low), (left, high), (right, high), (right, low)]):
            (pen.lineTo if step else pen.moveTo)(point)
        pen.closePath()
        name = f"{letter}macron"
        font["glyf"][name] = pen.glyph()
        font["hmtx"][name] = font["hmtx"][base]
        if "vmtx" in font:
            font["vmtx"][name] = font["vmtx"][base]
        for table in font["cmap"].tables:
            if table.isUnicode():
                table.cmap[ord(macron)] = name


def main() -> None:
    source, root = Path(sys.argv[1]), Path(sys.argv[2])
    words = [*(root / "site/data").glob("*.toml"), *(root / "site/templates").glob("*.html")]
    japanese = {ord(one) for file in words for one in re.findall(r"[\u3040-\u30ff\u4e00-\u9fff]", file.read_text("utf-8"))}
    for name, unicodes in [("latin", LATIN), ("japanese", japanese)]:
        font = TTFont(source, recalcTimestamp=False)
        if name == "latin":
            add_macrons(font)
        options = Options(hinting=False, layout_features=["kern", "vert"], flavor="woff2", drop_tables=["DSIG", "GDEF"])
        subsetter = Subsetter(options)
        subsetter.populate(unicodes=unicodes)
        subsetter.subset(font)
        font.flavor = "woff2"
        out = root / f"web/site/fonts/shippori-antique-{name}.woff2"
        font.save(out)
        print(f"{out}: {out.stat().st_size / 1024:.1f} KiB, {len(unicodes)} characters")


main()
