"""Subsets the fonts of the three sites, the atlas (ADR 0051) and its supplements (ADR 0053), into small WOFF2 files: Newsreader for the
text, the headings and the italics, Hanken Grotesk for the labels, Shippori Mincho for the Japanese
characters the pages use, read from the site's own words. The title of Shippori Antique that the game's
page keeps (play.html) is made here too. Called by site-fonts.sh, with fonttools.

Newsreader and Hanken Grotesk are variable fonts: each cut keeps only the size and the weights the
site uses, which makes a file a third of the whole axis. Shippori Antique has no o and u with a macron:
they are drawn here, the letter with a bar as thick as the hyphen above it.

Usage: site-fonts.py <folder with the fonts> <repository>
"""
import re
import sys
from pathlib import Path

from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

# Must match the unicode-range of the @font-face rules in site/styles/atlas/tokens.css.
LATIN = {*range(0x20, 0x7F), *map(ord, "\u00a0©·×éōūŌŪ–—‘’“”…−")}
MACRONS = {"ō": "o", "ū": "u", "Ō": "O", "Ū": "U"}
# The file, the font, the axes it keeps and where.
CUTS = [
    ("newsreader-text", "Newsreader", {"opsz": 18, "wght": 400}),
    ("newsreader-display", "Newsreader", {"opsz": 72, "wght": 350}),
    ("newsreader-italic", "Newsreader-Italic", {"opsz": 18, "wght": 400}),
    ("hanken-grotesk", "HankenGrotesk", {"wght": (400, 600)}),
]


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


def cut(font: TTFont, unicodes: set, axes: dict, out: Path) -> None:
    features = ["kern", "liga", "vert"]
    options = Options(hinting=False, layout_features=features, flavor="woff2", drop_tables=["DSIG", "GDEF"] if not axes else ["DSIG"])
    subsetter = Subsetter(options)
    subsetter.populate(unicodes=unicodes)
    subsetter.subset(font)
    missing = "".join(chr(one) for one in unicodes - set(font.getBestCmap()))
    if missing:
        sys.exit(f"error: {out.name} has no {missing}")
    if axes:
        font = instantiateVariableFont(font, axes)
    font.flavor = "woff2"
    font.save(out)
    print(f"{out}: {out.stat().st_size / 1024:.1f} KiB, {len(unicodes)} characters")


def main() -> None:
    fonts, root = Path(sys.argv[1]), Path(sys.argv[2])
    out = root / "web/site/fonts"
    words = [*(root / "site/data").glob("*.toml"), *(root / "site/templates").glob("*.html")]
    japanese = {ord(one) for file in words for one in re.findall(r"[\u3040-\u30ff\u4e00-\u9fff]", file.read_text("utf-8"))}
    for name, font, axes in CUTS:
        cut(TTFont(fonts / f"{font}.ttf", recalcTimestamp=False), LATIN, axes, out / f"{name}.woff2")
    cut(TTFont(fonts / "ShipporiMincho-Regular.ttf", recalcTimestamp=False), japanese, {}, out / "shippori-mincho.woff2")
    antique = TTFont(fonts / "ShipporiAntique-Regular.ttf", recalcTimestamp=False)
    add_macrons(antique)
    cut(antique, LATIN, {}, out / "shippori-antique-latin.woff2")


main()
