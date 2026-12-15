# /// script
# requires-python = ">=3.11"
# dependencies = ["fonttools==4.60.2"]
# ///
"""Rigenera i glifi del testo del gioco dal font (ADR 0021).

Legge `assets/fonts/EBGaramond-Regular.ttf` e scrive `crates/hirahira_render/src/font.rs`: per
ogni carattere dell'ASCII stampabile, più i due segni ‹ ›, l'avanzamento e i contorni come punti
TrueType (sulla curva o di controllo), in unità del font; poi le coppie di crenatura della
funzione `kern` di GPOS tra questi caratteri. Il gioco non legge il font: tassella i contorni
all'avvio.

Uso, dalla radice del repository:

    uv run scripts/glyphs.py

Il risultato non dipende dalla macchina: rigenerarlo senza cambiare il font non cambia il file.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
FONT = ROOT / "assets/fonts/EBGaramond-Regular.ttf"
OUT = ROOT / "crates/hirahira_render/src/font.rs"
# L'ASCII stampabile e le due virgolette singole ad angolo, per le frecce del menu.
CHARACTERS = [chr(code) for code in range(0x20, 0x7F)] + ["‹", "›"]


def contours(font: TTFont, name: str) -> list[list[tuple[bool, int, int]]]:
    """I contorni del glifo, anche composto, come punti (sulla curva, x, y)."""
    glyf = font["glyf"]
    coordinates, ends, flags = glyf[name].getCoordinates(glyf)
    result = []
    start = 0
    for end in ends:
        result.append(
            [(bool(flags[index] & 1), int(coordinates[index][0]), int(coordinates[index][1])) for index in range(start, end + 1)]
        )
        start = end + 1
    return result


def kern_lookups(font: TTFont) -> list[int]:
    gpos = font["GPOS"].table
    lookups = set()
    for record in gpos.FeatureList.FeatureRecord:
        if record.FeatureTag == "kern":
            lookups.update(record.Feature.LookupListIndex)
    return sorted(lookups)


def subtables(lookup):
    for subtable in lookup.SubTable:
        # Un sottotavola può essere un rimando (tipo 9) a quella vera.
        yield getattr(subtable, "ExtSubTable", subtable)


def pair_value(subtable, first: str, second: str) -> int | None:
    """Lo spostamento dell'avanzamento di `first` davanti a `second`, se la sottotavola si applica."""
    if subtable.LookupType != 2 or first not in subtable.Coverage.glyphs:
        return None
    if subtable.Format == 1:
        pairs = subtable.PairSet[subtable.Coverage.glyphs.index(first)]
        for record in pairs.PairValueRecord:
            if record.SecondGlyph == second:
                return x_advance(record.Value1)
        return None
    first_class = subtable.ClassDef1.classDefs.get(first, 0)
    second_class = subtable.ClassDef2.classDefs.get(second, 0)
    return x_advance(subtable.Class1Record[first_class].Class2Record[second_class].Value1)


def x_advance(value) -> int:
    """Lo spostamento dell'avanzamento di un ValueRecord, 0 se non c'è."""
    return (getattr(value, "XAdvance", None) or 0) if value is not None else 0


def kerning(font: TTFont, names: dict[str, str]) -> list[tuple[str, str, int]]:
    """Le coppie con crenatura, come le applica un motore di testo: in ogni lookup vale la prima
    sottotavola che si applica, e i lookup si sommano."""
    lookups = [font["GPOS"].table.LookupList.Lookup[index] for index in kern_lookups(font)]
    result = []
    for first in CHARACTERS:
        for second in CHARACTERS:
            total = 0
            for lookup in lookups:
                for subtable in subtables(lookup):
                    value = pair_value(subtable, names[first], names[second])
                    if value is not None:
                        total += value
                        break
            if total != 0:
                result.append((first, second, total))
    return result


def rust_char(character: str) -> str:
    escapes = {"'": "\\'", "\\": "\\\\"}
    if character in escapes:
        return f"'{escapes[character]}'"
    if ord(character) > 0x7E:
        return f"'\\u{{{ord(character):04x}}}'"
    return f"'{character}'"


def main() -> int:
    font = TTFont(FONT)
    cmap = font.getBestCmap()
    names = {character: cmap[ord(character)] for character in CHARACTERS}
    hmtx = font["hmtx"]
    head = font["head"]
    hhea = font["hhea"]
    os2 = font["OS/2"]
    # Gli indirizzi tra parentesi angolate, come li vuole rustdoc.
    copyright = re.sub(r"(https?://[^\s)]+)", r"<\1>", font["name"].getDebugName(0))

    lines = [
        "//! I glifi di EB Garamond per il testo del gioco (ADR 0021). Generato da `scripts/glyphs.py`",
        "//! da `assets/fonts/EBGaramond-Regular.ttf`: non modificare a mano.",
        "//!",
        f"//! {copyright}",
        "//! Distribuito con la SIL Open Font License 1.1: `assets/fonts/OFL.txt`.",
        "",
        "use crate::text::Glyph;",
        "use crate::text::Node::{Off, On};",
        "",
        "/// Le unità del font in un em.",
        f"pub(crate) const UNITS_PER_EM: f32 = {head.unitsPerEm}.0;",
        "/// L'altezza delle maiuscole, in unità del font.",
        f"pub(crate) const CAP_HEIGHT: f32 = {os2.sCapHeight}.0;",
        "",
        "/// I glifi, in ordine di carattere.",
        f"pub(crate) static GLYPHS: [Glyph; {len(CHARACTERS)}] = [",
    ]
    for character in CHARACTERS:
        name = names[character]
        advance = hmtx[name][0]
        parts = []
        for contour in contours(font, name):
            nodes = ", ".join(f"{'On' if on else 'Off'}({x}, {y})" for on, x, y in contour)
            parts.append(f"&[{nodes}]")
        lines.append(f"    Glyph {{ code: {rust_char(character)}, advance: {advance}, contours: &[{', '.join(parts)}] }},")
    lines.append("];")
    pairs = kerning(font, names)
    lines += [
        "",
        "/// La crenatura: quanto cambia l'avanzamento del primo carattere davanti al secondo, in unità",
        "/// del font, in ordine di coppia.",
        f"pub(crate) static KERNING: [(char, char, i16); {len(pairs)}] = [",
    ]
    for first, second, value in pairs:
        lines.append(f"    ({rust_char(first)}, {rust_char(second)}, {value}),")
    lines.append("];")
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{OUT.relative_to(ROOT)}: {len(CHARACTERS)} glifi, {len(pairs)} coppie di crenatura (ascesa {hhea.ascent})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
